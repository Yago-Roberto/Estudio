//! Os arquivos de som de um projeto. Cada um vira uma cópia sem perda dentro da pasta dele, em 48 kHz, estéreo
//! e 32 bits, que se lê de qualquer ponto na hora. O original não é tocado, e pode até sumir depois.
use crate::mesa::{Mesa, Pedaco, esticado};
use crate::{Resultado, TAXA};
use craft_audio::{ByteSource, DecodeOptions, Decoder};
use craft_audio_dsp::{offline::resample, stretch::Wsola};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Bytes de um quadro: dois canais de 32 bits.
const QUADRO: u64 = 8;
/// Quadros resumidos em cada ponto da onda.
pub const PONTO: usize = 256;

pub type Quadro = [f32; 2];

/// Quanto já foi feito, de 0 a 1000, e o pedido de parar.
#[derive(Default)]
pub struct Progresso {
    pub feito: AtomicU32,
    pub parar: AtomicBool,
}

impl Progresso {
    pub fn em(&self, feito: u64, total: u64) -> Resultado<()> {
        self.feito.store((feito.min(total) * 1000).checked_div(total).unwrap_or(0) as u32, Ordering::Relaxed);
        if self.parar.load(Ordering::Relaxed) { Err("Cancelado".into()) } else { Ok(()) }
    }
}

/// Lê de qualquer lugar do arquivo, sem mexer numa posição compartilhada.
struct Arquivo(File, u64);

impl Arquivo {
    fn novo(f: File) -> io::Result<Arquivo> {
        let n = f.metadata()?.len();
        Ok(Arquivo(f, n))
    }
}

impl ByteSource for Arquivo {
    fn len(&self) -> u64 {
        self.1
    }
    #[cfg(unix)]
    fn read_at(&self, em: u64, b: &mut [u8]) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(&self.0, b, em)
    }
    #[cfg(windows)]
    fn read_at(&self, mut em: u64, mut b: &mut [u8]) -> io::Result<()> {
        while !b.is_empty() {
            match std::os::windows::fs::FileExt::seek_read(&self.0, b, em)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => {
                    b = &mut b[n..];
                    em += n as u64;
                }
            }
        }
        Ok(())
    }
}

/// Um som do acervo.
pub struct Fonte {
    arquivo: Arquivo,
    pub quadros: i64,
    /// Volume máximo e médio de cada [`PONTO`] quadros.
    pub picos: Vec<[u16; 2]>,
}

fn em_quadros(b: &[u8]) -> impl Iterator<Item = Quadro> {
    b.as_chunks::<8>().0.iter().map(|b| {
        let [a, c, d, e, f, g, h, i] = *b;
        [f32::from_le_bytes([a, c, d, e]), f32::from_le_bytes([f, g, h, i])]
    })
}

fn em_bytes(q: &[Quadro]) -> Vec<u8> {
    q.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

impl Fonte {
    /// Preenche `saida` a partir do quadro `de`. Fora do arquivo é silêncio.
    pub fn ler(&self, de: i64, saida: &mut [Quadro]) {
        saida.fill([0.0; 2]);
        let (a, b) = (de.max(0), (de + saida.len() as i64).min(self.quadros));
        if a >= b {
            return;
        }
        let mut dados = vec![0u8; ((b - a) as u64 * QUADRO) as usize];
        if self.arquivo.read_at(a as u64 * QUADRO, &mut dados).is_ok() {
            saida[(a - de) as usize..].iter_mut().zip(em_quadros(&dados)).for_each(|(s, q)| *s = q);
        }
    }
}

/// Lê a parte do arquivo que toca entre `de` e `de + saida.len()` da linha do tempo, sem volume nem efeito.
pub fn ler_pedaco(f: &Fonte, p: &Pedaco, de: i64, saida: &mut [Quadro]) {
    let i = p.entrada + de - p.inicio;
    if p.invertido {
        f.ler(p.total_tocado() - i - saida.len() as i64, saida);
        saida.reverse();
    } else {
        f.ler(i, saida);
    }
}

/// Vai gravando um som do acervo e resumindo a onda dele.
struct Escritor {
    arquivo: BufWriter<File>,
    picos: Vec<[u16; 2]>,
    maior: f32,
    soma: f64,
    quadros: i64,
}

impl Escritor {
    fn novo(c: &Path) -> io::Result<Escritor> {
        Ok(Escritor { arquivo: BufWriter::with_capacity(1 << 18, File::create(c)?), picos: Vec::new(), maior: 0.0, soma: 0.0, quadros: 0 })
    }

    fn por(&mut self, q: &[Quadro]) -> io::Result<()> {
        for x in q {
            let v = x.map(|v| if v.is_finite() { v } else { 0.0 });
            self.maior = self.maior.max(v[0].abs()).max(v[1].abs());
            self.soma += (v[0] * v[0] + v[1] * v[1]) as f64 / 2.0;
            self.quadros += 1;
            if self.quadros % PONTO as i64 == 0 {
                self.fechar_ponto(PONTO);
            }
            self.arquivo.write_all(&v[0].to_le_bytes())?;
            self.arquivo.write_all(&v[1].to_le_bytes())?;
        }
        Ok(())
    }

    fn fechar_ponto(&mut self, n: usize) {
        let u = |v: f32| (v.min(1.0) * 65535.0).round() as u16;
        self.picos.push([u(self.maior), u((self.soma / n as f64).sqrt() as f32)]);
        (self.maior, self.soma) = (0.0, 0.0);
    }

    fn terminar(mut self, c: &Path) -> io::Result<()> {
        let sobra = (self.quadros % PONTO as i64) as usize;
        if sobra > 0 {
            self.fechar_ponto(sobra);
        }
        self.arquivo.flush()?;
        let p: Vec<u8> = self.picos.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(c.with_extension("picos"), p)
    }
}

fn faltou(e: io::Error) -> String {
    if e.kind() == io::ErrorKind::StorageFull { "Faltou espaço no aparelho".into() } else { format!("Não deu para gravar o som: {e}") }
}

/// Junta tudo em estéreo: o centro e os canais de trás entram 3 dB mais baixos nos dois lados.
fn em_estereo(canais: &[Vec<f32>], i: usize) -> Quadro {
    let v = |c: usize| canais.get(c).and_then(|c| c.get(i)).copied().unwrap_or(0.0);
    match canais.len() {
        0 => [0.0; 2],
        1 => [v(0); 2],
        2 => [v(0), v(1)],
        4 => [v(0) + v(2), v(1) + v(3)],
        // na ordem do WAV: esquerda, direita, centro, graves e os de trás
        n => {
            let k = std::f32::consts::FRAC_1_SQRT_2;
            let (mut e, mut d) = (v(0) + k * v(2), v(1) + k * v(2));
            for c in if n > 5 { 4..n } else { 3..n } {
                if c % 2 == (if n > 5 { 0 } else { 1 }) { e += k * v(c) } else { d += k * v(c) }
            }
            [e, d]
        }
    }
}

pub struct Acervo {
    pub pasta: PathBuf,
    abertas: Mutex<HashMap<String, Arc<Fonte>>>,
}

/// Nomes de arquivo do acervo vêm do projeto guardado: só letras e números, para nunca sair da pasta.
fn nome_certo(n: &str) -> Resultado<&str> {
    if !n.is_empty() && n.len() < 64 && n.bytes().all(|b| b.is_ascii_alphanumeric()) { Ok(n) } else { Err("Som inválido no projeto".into()) }
}

fn nome_velocidade(fonte: &str, v: f64) -> String {
    if v == 1.0 { fonte.into() } else { format!("{fonte}v{}", (v * 100.0).round() as i64) }
}

impl Acervo {
    pub fn em(pasta: impl Into<PathBuf>) -> Resultado<Acervo> {
        let pasta = pasta.into();
        std::fs::create_dir_all(&pasta).map_err(faltou)?;
        Ok(Acervo { pasta, abertas: Mutex::default() })
    }

    fn caminho(&self, nome: &str) -> Resultado<PathBuf> {
        Ok(self.pasta.join(format!("{}.som", nome_certo(nome)?)))
    }

    /// Um nome que ainda não existe na pasta.
    pub fn nome_novo(&self) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
        let mut n = t;
        loop {
            let nome = format!("s{n:x}");
            // cria já, para dois arquivos abertos juntos não pegarem o mesmo nome
            if File::options().write(true).create_new(true).open(self.pasta.join(format!("{nome}.som"))).is_ok() || n > t + 1000 {
                return nome;
            }
            n += 1;
        }
    }

    pub fn fonte(&self, nome: &str) -> Resultado<Arc<Fonte>> {
        let mut m = self.abertas.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(f) = m.get(nome) {
            return Ok(f.clone());
        }
        let c = self.caminho(nome)?;
        let arquivo = File::open(&c).and_then(Arquivo::novo).map_err(|_| "Um som deste projeto sumiu")?;
        let quadros = (arquivo.1 / QUADRO) as i64;
        let picos: Vec<[u16; 2]> = std::fs::read(c.with_extension("picos")).unwrap_or_default().as_chunks::<4>().0.iter().map(|b| [u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]])]).collect();
        let f = Arc::new(Fonte { arquivo, quadros, picos });
        m.insert(nome.into(), f.clone());
        Ok(f)
    }

    /// O arquivo que um pedaço toca, na velocidade dele.
    pub fn fonte_de(&self, p: &Pedaco) -> Resultado<Arc<Fonte>> {
        self.fonte(&nome_velocidade(&p.fonte, p.velocidade))
    }

    /// Copia um arquivo de som ou de vídeo para o projeto. Devolve o nome e o tamanho dele.
    pub fn importar(&self, arquivo: File, extensao: &str, p: &Progresso) -> Resultado<(String, i64)> {
        let ruim = |e: craft_audio::AudioError| format!("Não deu para abrir esse som: {e}");
        let fonte = Arquivo::novo(arquivo).map_err(|e| format!("Não deu para abrir esse som: {e}"))?;
        let ext = extensao.to_lowercase();
        let mut d = Decoder::open(fonte, (!ext.is_empty()).then_some(&ext), &DecodeOptions::default()).map_err(ruim)?;
        let taxa = d.info().sample_rate;
        let espera = d.info().frames;
        let nome = self.nome_novo();
        let destino = self.caminho(&nome)?;
        let direto = taxa == TAXA;
        let cru = destino.with_extension("cru");
        let feito = (|| {
            let mut e = Escritor::novo(if direto { &destino } else { &cru }).map_err(faltou)?;
            while let Some(b) = d.next_block().map_err(ruim)? {
                let q: Vec<Quadro> = (0..b.frames()).map(|i| em_estereo(&b.channels, i)).collect();
                e.por(&q).map_err(faltou)?;
                p.em(e.quadros as u64, espera.max(1) * if direto { 1 } else { 2 })?;
            }
            if e.quadros == 0 {
                return Err("Esse arquivo não tem som".into());
            }
            e.terminar(if direto { &destino } else { &cru }).map_err(faltou)?;
            if direto { Ok(()) } else { reamostrar(&cru, taxa, &destino, p) }
        })();
        let _ = std::fs::remove_file(&cru);
        self.fechar_importacao(nome, feito)
    }

    fn fechar_importacao(&self, nome: String, feito: Resultado<()>) -> Resultado<(String, i64)> {
        let r = feito.and_then(|_| self.fonte(&nome));
        match r {
            Ok(f) => Ok((nome, f.quadros)),
            Err(e) => {
                self.apagar(&nome);
                Err(e)
            }
        }
    }

    fn apagar(&self, nome: &str) {
        self.abertas.lock().unwrap_or_else(PoisonError::into_inner).remove(nome);
        if let Ok(c) = self.caminho(nome) {
            let _ = std::fs::remove_file(&c);
            let _ = std::fs::remove_file(c.with_extension("picos"));
        }
    }

    /// Faz a cópia de um som em outra velocidade, com o mesmo tom, se ela ainda não existe.
    pub fn preparar(&self, fonte: &str, velocidade: f64, p: &Progresso) -> Resultado<()> {
        let nome = nome_velocidade(fonte, velocidade);
        if velocidade == 1.0 || self.fonte(&nome).is_ok() {
            return Ok(());
        }
        let f = self.fonte(fonte)?;
        let destino = self.caminho(&nome)?;
        let parcial = destino.with_extension("cru");
        let r = esticar(&f, velocidade, &parcial, p).and_then(|_| std::fs::rename(&parcial, &destino).map_err(faltou));
        let _ = std::fs::remove_file(&parcial);
        r
    }

    /// Apaga o que nenhum pedaço usa: chame ao abrir, quando o histórico ainda está vazio.
    pub fn limpar(&self, m: &Mesa) {
        let usados: std::collections::HashSet<String> = m.fontes().flat_map(|(f, v)| [f.to_string(), nome_velocidade(f, v)]).collect();
        let Ok(d) = std::fs::read_dir(&self.pasta) else { return };
        for c in d.flatten().map(|e| e.path()) {
            let ext = c.extension().and_then(|e| e.to_str()).unwrap_or_default();
            let nome = c.file_stem().and_then(|e| e.to_str()).unwrap_or_default();
            if ext == "cru" || (["som", "picos"].contains(&ext) && !usados.contains(nome)) {
                let _ = std::fs::remove_file(c);
            }
        }
    }

    /// A onda de um pedaço entre dois pontos da linha do tempo: máximo e médio de cada coluna, sem o volume dele.
    pub fn onda(&self, p: &Pedaco, de: i64, ate: i64, colunas: usize) -> Resultado<Vec<[f32; 2]>> {
        let colunas = colunas.clamp(1, 8192);
        let f = self.fonte_de(p)?;
        let passo = (ate - de).max(1) as f64 / colunas as f64;
        let mut v = Vec::with_capacity(colunas);
        // de perto, as amostras; de longe, o resumo
        let perto = if passo < 2.0 * PONTO as f64 {
            let mut b = vec![[0f32; 2]; ((ate - de) as usize).min(colunas * 2 * PONTO + 1)];
            ler_pedaco(&f, p, de, &mut b);
            Some(b)
        } else {
            None
        };
        for i in 0..colunas {
            let (a, b) = ((i as f64 * passo) as i64, (((i + 1) as f64 * passo) as i64).max((i as f64 * passo) as i64 + 1));
            v.push(match &perto {
                Some(q) => {
                    let q = &q[(a as usize).min(q.len())..(b as usize).min(q.len())];
                    let maior = q.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
                    let soma: f32 = q.iter().flatten().map(|x| x * x).sum();
                    [maior.min(1.0), (soma / (q.len() * 2).max(1) as f32).sqrt().min(1.0)]
                }
                None => resumo(&f, p, de + a, de + b),
            });
        }
        Ok(v)
    }

    /// O volume máximo de um pedaço, sem o ganho dele.
    pub fn pico(&self, p: &Pedaco) -> Resultado<f32> {
        Ok(resumo(&*self.fonte_de(p)?, p, p.inicio, p.fim())[0])
    }
}

fn resumo(f: &Fonte, p: &Pedaco, de: i64, ate: i64) -> [f32; 2] {
    let (mut a, mut b) = (p.entrada + de - p.inicio, p.entrada + ate - p.inicio);
    if p.invertido {
        (a, b) = (p.total_tocado() - b, p.total_tocado() - a);
    }
    let n = f.picos.len();
    let (a, b) = ((a.max(0) as usize / PONTO).min(n), (b.max(0) as usize).div_ceil(PONTO).min(n));
    let q = &f.picos[a..b.max(a)];
    let maior = q.iter().map(|q| q[0]).max().unwrap_or(0) as f32 / 65535.0;
    let soma: f64 = q.iter().map(|q| (q[1] as f64 / 65535.0).powi(2)).sum();
    [maior, (soma / q.len().max(1) as f64).sqrt() as f32]
}

/// Troca a taxa em partes de 10 segundos. Um segundo de cada lado entra junto e sai fora, para não haver emenda.
fn reamostrar(cru: &Path, taxa: u32, destino: &Path, p: &Progresso) -> Resultado<()> {
    let arquivo = File::open(cru).and_then(Arquivo::novo).map_err(faltou)?;
    let quadros = (arquivo.1 / QUADRO) as i64;
    let f = Fonte { arquivo, quadros, picos: Vec::new() };
    let total = (quadros as f64 * TAXA as f64 / taxa as f64).round() as i64;
    let mut e = Escritor::novo(destino).map_err(faltou)?;
    let um = taxa as i64;
    let mut s = 0;
    while e.quadros < total {
        let mut b = vec![[0f32; 2]; (um * 12) as usize];
        f.ler((s - 1) * um, &mut b);
        let canais: [Vec<f32>; 2] = [0, 1].map(|c| b.iter().map(|q| q[c]).collect());
        let r = resample(&[&canais[0], &canais[1]], taxa, TAXA).ok_or("Esse som tem uma taxa que o app não conhece")?;
        let de = TAXA as usize;
        let n = (TAXA as i64 * 10).min(total - e.quadros) as usize;
        let q: Vec<Quadro> = (de..de + n).map(|i| [r[0].get(i).copied().unwrap_or(0.0), r[1].get(i).copied().unwrap_or(0.0)]).collect();
        e.por(&q).map_err(faltou)?;
        s += 10;
        p.em((total + e.quadros) as u64, total as u64 * 2)?;
    }
    e.terminar(destino).map_err(faltou)
}

/// Muda a velocidade sem mudar o tom: pedaços curtos do som, emendados onde a onda combina.
fn esticar(f: &Fonte, v: f64, destino: &Path, p: &Progresso) -> Resultado<()> {
    let w = Wsola::new(TAXA);
    let (h, tol) = (w.hop() as i64, w.tolerance() as i64);
    let total = esticado(f.quadros, v);
    let mut e = Escritor::novo(destino).map_err(faltou)?;
    let mut antes = 0i64;
    let mut atual = vec![[0f32; 2]; h as usize];
    f.ler(0, &mut atual);
    e.por(&atual[..(h.min(total)) as usize]).map_err(faltou)?;
    let mut k = 1;
    while e.quadros < total {
        let nominal = (k as f64 * h as f64 * v).round() as i64;
        let (a, b) = ((antes + h).min(nominal - tol), (antes + 2 * h).max(nominal + tol + h));
        let mut trecho = vec![[0f32; 2]; (b - a) as usize];
        f.ler(a, &mut trecho);
        let guia: Vec<f32> = trecho.iter().map(|q| q[0] + q[1]).collect();
        let novo = a + w.align(&guia, antes + h - a, nominal - a);
        let n = h.min(total - e.quadros) as usize;
        let (x, y) = ((antes + h - a) as usize, (novo - a) as usize);
        for t in 0..n {
            let r = w.rise(t);
            let (de, para) = (trecho[x + t], trecho[y + t]);
            atual[t] = [de[0] * (1.0 - r) + para[0] * r, de[1] * (1.0 - r) + para[1] * r];
        }
        e.por(&atual[..n]).map_err(faltou)?;
        antes = novo;
        k += 1;
        if k % 256 == 0 {
            p.em(e.quadros as u64, total as u64)?;
        }
    }
    e.terminar(destino).map_err(faltou)
}

/// Uma gravação em curso. Vai direto para o disco: se o app cair, [`recuperar`] acha o que já foi gravado.
pub struct Gravacao {
    arquivo: BufWriter<File>,
    caminho: PathBuf,
    taxa: u32,
    pub quadros: i64,
    /// Máximo e médio de cada ponto da onda, `POR_SEGUNDO` por segundo.
    pub onda: Vec<[f32; 2]>,
    maior: f32,
    soma: f32,
    /// O volume mais alto desde a última leitura.
    pub nivel: f32,
}

/// Pontos da onda ao vivo por segundo.
pub const POR_SEGUNDO: u32 = 50;

impl Gravacao {
    pub fn nova(a: &Acervo, taxa: u32) -> Resultado<Gravacao> {
        let nome = a.nome_novo();
        let _ = std::fs::remove_file(a.caminho(&nome)?);
        let caminho = a.pasta.join(format!("{nome}-{taxa}.gravando"));
        let arquivo = BufWriter::new(File::create(&caminho).map_err(faltou)?);
        Ok(Gravacao { arquivo, caminho, taxa, quadros: 0, onda: Vec::new(), maior: 0.0, soma: 0.0, nivel: 0.0 })
    }

    /// `som`: os canais intercalados, como chegam do microfone.
    pub fn por(&mut self, som: &[f32], canais: usize) -> Resultado<()> {
        let ponto = (self.taxa / POR_SEGUNDO).max(1) as i64;
        let mut b = Vec::with_capacity(som.len() / canais.max(1));
        for q in som.chunks_exact(canais.max(1)) {
            let q = [q[0], if q.len() > 1 { q[1] } else { q[0] }].map(|v| if v.is_finite() { v } else { 0.0 });
            let m = q[0].abs().max(q[1].abs());
            self.nivel = self.nivel.max(m);
            self.maior = self.maior.max(m);
            self.soma += (q[0] * q[0] + q[1] * q[1]) / 2.0;
            self.quadros += 1;
            if self.quadros % ponto == 0 {
                self.onda.push([self.maior.min(1.0), (self.soma / ponto as f32).sqrt().min(1.0)]);
                (self.maior, self.soma) = (0.0, 0.0);
            }
            b.push(q);
        }
        self.arquivo.write_all(&em_bytes(&b)).map_err(faltou)
    }

    pub fn taxa(&self) -> u32 {
        self.taxa
    }

    pub fn duracao(&self) -> i64 {
        (self.quadros as f64 * TAXA as f64 / self.taxa as f64).round() as i64
    }

    pub fn descartar(self) {
        drop(self.arquivo);
        let _ = std::fs::remove_file(self.caminho);
    }

    /// Fecha e põe no acervo.
    pub fn terminar(mut self, a: &Acervo, p: &Progresso) -> Resultado<(String, i64)> {
        self.arquivo.flush().map_err(faltou)?;
        drop(self.arquivo);
        recolher(a, &self.caminho, self.taxa, p)
    }
}

fn recolher(a: &Acervo, caminho: &Path, taxa: u32, p: &Progresso) -> Resultado<(String, i64)> {
    if std::fs::metadata(caminho).map_or(0, |m| m.len()) < QUADRO {
        let _ = std::fs::remove_file(caminho);
        return Err("A gravação saiu vazia".into());
    }
    let nome = a.nome_novo();
    let r = reamostrar(caminho, taxa, &a.caminho(&nome)?, p);
    // o que foi gravado só sai do disco depois de guardado
    if r.is_ok() {
        let _ = std::fs::remove_file(caminho);
    }
    a.fechar_importacao(nome, r)
}

/// As gravações que o app não chegou a fechar.
pub fn recuperar(a: &Acervo) -> Vec<(String, i64)> {
    let Ok(d) = std::fs::read_dir(&a.pasta) else { return Vec::new() };
    let mut v: Vec<PathBuf> = d.flatten().map(|e| e.path()).filter(|c| c.extension().is_some_and(|e| e == "gravando")).collect();
    v.sort();
    v.iter()
        .filter_map(|c| {
            let taxa = c.file_stem()?.to_str()?.rsplit_once('-')?.1.parse::<u32>().ok().filter(|t| (4000..=384_000).contains(t))?;
            recolher(a, c, taxa, &Progresso::default()).ok()
        })
        .collect()
}
