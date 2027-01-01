//! O editor de áudio do Estúdio, sem tela: os dois apps usam este mesmo motor.
//!
//! [`mesa`] guarda as faixas e as edições, [`acervo`] os arquivos, [`efeitos`] os efeitos, [`mistura`] junta tudo
//! e [`saida`] exporta. [`Aberta`] é um projeto aberto, com as travas para tela, tocador e gravador usarem juntos.
pub mod acervo;
pub mod efeitos;
mod limpador;
pub mod mesa;
pub mod mistura;
pub mod saida;

pub use acervo::{Acervo, Gravacao, POR_SEGUNDO, Progresso, Quadro};
pub use efeitos::{CURVAS, ControleSom, Efeito, TipoEfeito};
pub use mesa::{Acao, Alvo, Edicao, Faixa, Mesa, Novo, Pedaco, Ponta};
pub use mistura::Mistura;
pub use saida::{Exportar, FormatoSom};

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub type Resultado<T> = Result<T, String>;

/// Quadros por segundo de tudo dentro do editor.
pub const TAXA: u32 = 48_000;

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Um projeto de áudio aberto.
pub struct Aberta {
    pub acervo: Arc<Acervo>,
    edicao: Mutex<Edicao>,
    /// Do trabalho demorado em curso: importar, preparar ou exportar.
    pub progresso: Progresso,
}

impl Aberta {
    /// Abre a pasta de um projeto, que pode ainda não existir.
    pub fn abrir(pasta: &Path) -> Resultado<Aberta> {
        let acervo = Acervo::em(pasta)?;
        let mut guardado = match std::fs::read(pasta.join("mesa.json")) {
            Ok(b) => Some(serde_json::from_slice::<Guardado>(&b).map_err(|e| format!("Não deu para abrir o projeto: {e}"))?),
            Err(_) => None,
        };
        let mut e = Edicao::nova(guardado.as_ref().map(|g| g.mesa.clone()).unwrap_or_default());
        acervo.limpar(e.mesa());
        let achadas = acervo::recuperar(&acervo);
        if !achadas.is_empty() {
            let novos = achadas.into_iter().map(|(fonte, total)| Novo { fonte, nome: "Gravação recuperada".into(), total }).collect();
            let _ = e.fazer(&Acao::Por { novos, faixa: None, inicio: 0 });
            // o som recuperado já entra no projeto guardado: se o app cair de novo, ele continua lá
            if let Some(g) = &mut guardado {
                (g.mesa, g.duracao) = ((**e.mesa()).clone(), e.mesa().duracao());
                g.gravar(pasta)?;
            }
        }
        Ok(Aberta { acervo: acervo.into(), edicao: Mutex::new(e), progresso: Progresso::default() })
    }

    pub fn edicao(&self) -> MutexGuard<'_, Edicao> {
        trava(&self.edicao)
    }

    /// O projeto como está agora, sem segurar a trava.
    pub fn mesa(&self) -> Arc<Mesa> {
        self.edicao().mesa().clone()
    }

    fn comecar(&self) {
        self.progresso.feito.store(0, std::sync::atomic::Ordering::Relaxed);
        self.progresso.parar.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn cancelar(&self) {
        self.progresso.parar.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Copia um arquivo para o projeto. Demora: fora da tela.
    pub fn importar(&self, arquivo: File, nome: &str, extensao: &str) -> Resultado<Novo> {
        self.comecar();
        let (fonte, total) = self.acervo.importar(arquivo, extensao, &self.progresso)?;
        Ok(Novo { fonte, nome: nome.into(), total })
    }

    /// Faz os arquivos de que uma edição precisa. Só a troca de velocidade demora; as outras voltam na hora.
    pub fn preparar(&self, a: &Acao) -> Resultado<()> {
        let Acao::Velocidade { ids, valor } = a else { return Ok(()) };
        self.comecar();
        let v = (valor.clamp(0.25, 4.0) * 100.0).round() / 100.0;
        let m = self.mesa();
        for p in ids.iter().filter_map(|i| m.pedaco(*i)) {
            self.acervo.preparar(&p.fonte, v, &self.progresso)?;
        }
        Ok(())
    }

    pub fn fazer(&self, a: &Acao) -> Resultado<Vec<u64>> {
        self.edicao().fazer(a)
    }

    fn pedacos_de(m: &Mesa, a: &Alvo) -> Vec<Pedaco> {
        m.faixas.iter().filter(|f| a.faixa.is_none_or(|x| x == f.id)).flat_map(|f| &f.pedacos).filter(|p| a.faixa.is_some() || a.pedacos.contains(&p.id)).cloned().collect()
    }

    /// Sobe ou desce o volume até o ponto mais alto chegar a −1 dB.
    pub fn normalizar(&self, alvo: &Alvo) -> Resultado<Vec<u64>> {
        let mut maior = 0f32;
        for p in Self::pedacos_de(&self.mesa(), alvo) {
            maior = maior.max(self.acervo.pico(&p)? * 10f32.powf(p.ganho / 20.0));
        }
        if maior < 1e-4 {
            return Err("Esse som está em silêncio".into());
        }
        let valor = ((-1.0 - 20.0 * maior.log10()) * 10.0).round() / 10.0;
        self.fazer(&Acao::Somar { alvo: alvo.clone(), valor })
    }

    /// Como a faixa soa com os efeitos dela, menos `sem`: máximo e médio de cada coluna. Demora: fora da tela.
    pub fn onda_pronta(&self, faixa: u64, de: i64, ate: i64, colunas: usize, sem: Option<u64>) -> Resultado<Vec<[f32; 2]>> {
        let mut f = self.mesa().faixa(faixa).ok_or("Essa faixa não existe mais")?.clone();
        (f.mudo, f.solo, f.ganho) = (false, false, 0.0);
        let m = Mesa { faixas: vec![f], ..Default::default() };
        let n = (ate - de).clamp(0, TAXA as i64 * 30) as usize;
        let colunas = colunas.clamp(1, 4096);
        let mut mis = Mistura::nova(self.acervo.clone(), de, false);
        mis.sem = sem;
        let mut b = vec![[0f32; 2]; n];
        mis.bloco(&m, &mut b);
        Ok((0..colunas)
            .map(|i| {
                let q = &b[i * n / colunas..((i + 1) * n / colunas).max(i * n / colunas)];
                let soma: f32 = q.iter().flatten().map(|v| v * v).sum();
                [q.iter().flatten().fold(0f32, |m, v| m.max(v.abs())).min(1.0), (soma / (q.len() * 2).max(1) as f32).sqrt().min(1.0)]
            })
            .collect())
    }

    /// `sem`: um efeito que não deve pesar, porque é ele que está sendo ajustado.
    fn ouvir(&self, faixa: u64, de: i64, n: usize, sem: Option<u64>) -> Resultado<Vec<Quadro>> {
        let m = self.mesa();
        let f = m.faixa(faixa).ok_or("Essa faixa não existe mais")?;
        let mut b = vec![[0f32; 2]; n];
        let mut mis = Mistura::nova(self.acervo.clone(), 0, false);
        mis.sem = sem;
        mis.so_faixa(f, de, &mut b);
        Ok(b)
    }

    /// Usa o trecho como exemplo do ruído a tirar.
    pub fn amostra(&self, alvo: &Alvo, efeito: u64, faixa: u64, de: i64, ate: i64) -> Resultado<Vec<u64>> {
        let n = (ate - de).clamp(0, TAXA as i64 * 20) as usize;
        let amostra = limpador::medir(&self.ouvir(faixa, de, n, Some(efeito))?);
        if amostra.is_empty() {
            return Err("Marque pelo menos um décimo de segundo só com o ruído".into());
        }
        self.fazer(&Acao::AmostraRuido { alvo: alvo.clone(), efeito, amostra })
    }

    /// A força das frequências da faixa em volta de `t`, em `n` colunas de 20 Hz a 20 kHz.
    pub fn espectro(&self, faixa: u64, t: i64, n: usize) -> Resultado<Vec<f32>> {
        Ok(limpador::espectro(&self.ouvir(faixa, t - 6144, 12_288, None)?, n))
    }

    /// Grava num arquivo, ao lado, e troca no fim. Demora: fora da tela.
    pub fn exportar(&self, x: &Exportar, para: &Path) -> Resultado<()> {
        self.comecar();
        let parcial = para.with_extension("parcial");
        let r = File::create(&parcial).map_err(|e| format!("Não deu para criar o arquivo: {e}")).and_then(|f| saida::exportar(&self.acervo, &self.mesa(), x, std::io::BufWriter::new(f), &self.progresso));
        let r = r.and_then(|w| w.into_inner().map_err(|e| e.to_string())).and_then(|f| f.sync_all().map_err(|e| e.to_string()));
        let r = r.and_then(|_| std::fs::rename(&parcial, para).map_err(|e| format!("Não deu para salvar o arquivo: {e}")));
        if r.is_err() {
            let _ = std::fs::remove_file(&parcial);
        }
        r
    }

    /// O som pronto num WAV, para o vídeo. Devolve a duração, que com reverb ou eco passa do último pedaço.
    pub fn entregar(&self, para: &Path) -> Resultado<i64> {
        self.exportar(&Exportar { formato: FormatoSom::Wav, qualidade: 24, volume: None }, para)?;
        Ok(saida::fim(&self.mesa()))
    }

    /// A onda do projeto inteiro, somando as faixas, para o mapa e para a capa.
    pub fn mapa(&self, colunas: usize) -> Vec<[f32; 2]> {
        let m = self.mesa();
        let d = m.duracao();
        let mut v = vec![[0f32; 2]; colunas];
        if d == 0 {
            return v;
        }
        for f in m.faixas.iter().filter(|f| m.toca(f)) {
            for p in &f.pedacos {
                let g = 10f32.powf((p.ganho + f.ganho) / 20.0);
                let col = |t: i64| (t as f64 / d as f64 * colunas as f64) as usize;
                let (a, b) = (col(p.inicio), col(p.fim()).clamp(col(p.inicio) + 1, colunas.max(col(p.inicio) + 1)));
                let Ok(o) = self.acervo.onda(p, p.inicio, p.fim(), b - a) else { continue };
                for (s, o) in v.iter_mut().skip(a).zip(&o) {
                    s[0] = (s[0] + o[0] * g).min(1.0);
                    s[1] = (s[1].powi(2) + (o[1] * g).powi(2)).sqrt().min(1.0);
                }
            }
        }
        v
    }
}

/// Um projeto no disco.
#[derive(Serialize, Deserialize)]
struct Guardado {
    nome: String,
    quando: u64,
    duracao: i64,
    /// Máximo e médio de cada coluna da capa, de 0 a 255.
    #[serde(default)]
    capa: Vec<[u8; 2]>,
    mesa: Mesa,
}

impl Guardado {
    fn gravar(&self, pasta: &Path) -> Resultado<()> {
        let b = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        // grava ao lado e troca no fim: se faltar luz no meio, o arquivo antigo continua inteiro
        let novo = pasta.join("mesa.novo");
        std::fs::write(&novo, b).and_then(|_| std::fs::rename(&novo, pasta.join("mesa.json"))).map_err(|e| format!("Não deu para guardar: {e}"))
    }
}

/// Um projeto na lista do início.
#[derive(Clone, Debug, Serialize)]
pub struct Ficha {
    pub id: String,
    pub nome: String,
    /// Segundos desde 1970.
    pub quando: u64,
    pub duracao: i64,
    pub capa: Vec<[u8; 2]>,
}

/// Os projetos de áudio: uma pasta para cada, com os sons dentro.
pub struct Mesas {
    pasta: PathBuf,
}

impl Mesas {
    pub fn em(pasta: impl Into<PathBuf>) -> Mesas {
        Mesas { pasta: pasta.into() }
    }

    /// O id vem de fora: só letras e números, para nunca sair da pasta.
    pub fn pasta(&self, id: &str) -> Resultado<PathBuf> {
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric()) { Err("Projeto inválido".into()) } else { Ok(self.pasta.join(id)) }
    }

    pub fn novo_id(&self) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        (t..).map(|n| format!("{n:x}")).find(|i| !self.pasta.join(i).exists()).unwrap_or_default()
    }

    /// Do mais recente para o mais antigo. Projetos estragados ficam de fora.
    pub fn lista(&self) -> Vec<Ficha> {
        let Ok(d) = std::fs::read_dir(&self.pasta) else { return Vec::new() };
        let mut v: Vec<Ficha> = d
            .flatten()
            .filter_map(|e| {
                let g: Guardado = serde_json::from_slice(&std::fs::read(e.path().join("mesa.json")).ok()?).ok()?;
                Some(Ficha { id: e.file_name().into_string().ok()?, nome: g.nome, quando: g.quando, duracao: g.duracao, capa: g.capa })
            })
            .collect();
        v.sort_by(|a, b| (b.quando, &b.id).cmp(&(a.quando, &a.id)));
        v
    }

    pub fn nome(&self, id: &str) -> Resultado<String> {
        let b = std::fs::read(self.pasta(id)?.join("mesa.json")).map_err(|_| "Esse projeto não existe mais")?;
        serde_json::from_slice::<Guardado>(&b).map(|g| g.nome).map_err(|e| format!("Não deu para abrir o projeto: {e}"))
    }

    pub fn guardar(&self, id: &str, nome: &str, a: &Aberta) -> Resultado<()> {
        let pasta = self.pasta(id)?;
        std::fs::create_dir_all(&pasta).map_err(|e| format!("Não deu para guardar: {e}"))?;
        let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mesa = (*a.mesa()).clone();
        let capa = a.mapa(120).iter().map(|c| c.map(|v| (v * 255.0) as u8)).collect();
        let g = Guardado { nome: nome.into(), quando, duracao: mesa.duracao(), capa, mesa };
        g.gravar(&pasta)
    }

    /// Apaga o projeto e os sons dele. Os arquivos de onde eles vieram não são tocados.
    pub fn tirar(&self, id: &str) -> Resultado<()> {
        std::fs::remove_dir_all(self.pasta(id)?).map_err(|e| format!("Não deu para apagar o projeto: {e}"))
    }
}
