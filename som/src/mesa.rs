//! As faixas e os pedaços de som, e as edições que os dois apps pedem. Nada aqui toca nos arquivos:
//! cada pedaço só diz que parte de qual arquivo toca, e quando. Tudo em quadros de [`TAXA`] por segundo.
use crate::efeitos::{Efeito, TipoEfeito};
use crate::{Resultado, TAXA};
use serde::{Deserialize, Serialize};

const SUMIU: &str = "Esse som não existe mais";
const SUMIU_FAIXA: &str = "Essa faixa não existe mais";
/// O menor pedaço que dá para aparar com o dedo: 10 ms.
pub const MINIMO: i64 = TAXA as i64 / 100;

fn um() -> f64 {
    1.0
}

/// Um trecho de um arquivo, tocado a partir de `inicio`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pedaco {
    pub id: u64,
    /// Nome do arquivo no acervo do projeto.
    pub fonte: String,
    pub nome: String,
    /// Tamanho do arquivo inteiro, na velocidade normal.
    pub total: i64,
    #[serde(default = "um")]
    pub velocidade: f64,
    #[serde(default)]
    pub invertido: bool,
    /// Onde o trecho começa no arquivo, já na velocidade e no sentido em que toca.
    pub entrada: i64,
    pub duracao: i64,
    pub inicio: i64,
    /// Em decibéis.
    #[serde(default)]
    pub ganho: f32,
    #[serde(default)]
    pub sobe: i64,
    #[serde(default)]
    pub desce: i64,
    #[serde(default)]
    pub efeitos: Vec<Efeito>,
}

impl Pedaco {
    pub fn fim(&self) -> i64 {
        self.inicio + self.duracao
    }

    /// Tamanho do arquivo na velocidade em que toca.
    pub fn total_tocado(&self) -> i64 {
        esticado(self.total, self.velocidade)
    }

    /// A parte entre `de` e `ate`, que precisam estar dentro do pedaço.
    fn parte(&self, id: u64, de: i64, ate: i64) -> Pedaco {
        let mut p = self.clone();
        p.id = id;
        p.entrada += de - self.inicio;
        p.inicio = de;
        p.duracao = ate - de;
        // a subida e a descida ficam só nas pontas de verdade
        p.sobe = if de == self.inicio { self.sobe.min(p.duracao) } else { 0 };
        p.desce = if ate == self.fim() { self.desce.min(p.duracao - p.sobe) } else { 0 };
        p
    }
}

/// Quantos quadros um arquivo tem depois de mudar a velocidade.
pub fn esticado(total: i64, velocidade: f64) -> i64 {
    if velocidade == 1.0 { total } else { (total as f64 / velocidade).round() as i64 }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Faixa {
    pub id: u64,
    pub nome: String,
    /// Qual das cores da tela.
    #[serde(default)]
    pub cor: usize,
    #[serde(default)]
    pub ganho: f32,
    #[serde(default)]
    pub mudo: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub efeitos: Vec<Efeito>,
    /// Em ordem, sem um cobrir o outro.
    #[serde(default)]
    pub pedacos: Vec<Pedaco>,
}

/// O projeto inteiro.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesa {
    pub faixas: Vec<Faixa>,
    #[serde(default)]
    pub(crate) proximo: u64,
}

/// Um arquivo que acabou de entrar no acervo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Novo {
    pub fonte: String,
    pub nome: String,
    pub total: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ponta {
    Inicio,
    Fim,
}

/// Quem recebe um efeito: a faixa inteira ou alguns pedaços.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Alvo {
    #[serde(default)]
    pub faixa: Option<u64>,
    #[serde(default)]
    pub pedacos: Vec<u64>,
}

/// Uma edição pedida pela tela.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "acao", rename_all = "snake_case")]
pub enum Acao {
    /// Cada arquivo numa faixa nova, ou todos em `faixa`, um atrás do outro.
    Por { novos: Vec<Novo>, #[serde(default)] faixa: Option<u64>, #[serde(default)] inicio: i64 },
    /// Uma faixa vazia.
    NovaFaixa { nome: String },
    TirarFaixa { id: u64 },
    NomeFaixa { id: u64, nome: String },
    GanhoFaixa { id: u64, valor: f32 },
    Mudo { id: u64, valor: bool },
    Solo { id: u64, valor: bool },

    /// Leva o pedaço para o lugar vago mais perto de `inicio`, nesta ou em outra faixa.
    Mover { id: u64, faixa: u64, inicio: i64 },
    Aparar { id: u64, ponta: Ponta, em: i64 },
    Dividir { faixa: u64, em: i64 },
    /// Corta nas duas pontas do trecho e escolhe o que ficou dentro.
    Separar { faixa: u64, de: i64, ate: i64 },
    /// Tira o trecho e fecha o buraco. `Cortar` também copia.
    Cortar { faixa: u64, de: i64, ate: i64 },
    Apagar { faixa: u64, de: i64, ate: i64 },
    /// Tira o trecho e deixa o silêncio no lugar.
    Silenciar { faixa: u64, de: i64, ate: i64 },
    /// Deixa na faixa só o trecho.
    Manter { faixa: u64, de: i64, ate: i64 },
    /// Só copia: não muda nada.
    Copiar { faixa: u64, de: i64, ate: i64 },
    /// O que foi copiado entra em `em` e empurra o resto.
    Colar { faixa: u64, em: i64 },
    Tirar { ids: Vec<u64> },
    Duplicar { ids: Vec<u64> },

    Ganho { ids: Vec<u64>, valor: f32 },
    Fade { ids: Vec<u64>, sobe: i64, desce: i64 },
    Velocidade { ids: Vec<u64>, valor: f64 },
    Inverter { ids: Vec<u64> },
    /// Soma `valor` ao ganho de cada pedaço do alvo. Quem calcula é [`crate::Aberta::normalizar`].
    Somar { alvo: Alvo, valor: f32 },

    PorEfeito { alvo: Alvo, tipo: TipoEfeito },
    TirarEfeito { alvo: Alvo, efeito: u64 },
    LigarEfeito { alvo: Alvo, efeito: u64, valor: bool },
    ValorEfeito { alvo: Alvo, efeito: u64, valores: std::collections::BTreeMap<String, f32> },
    /// O ruído de um trecho sem voz, para o efeito saber o que tirar. Vazio volta a procurar sozinho.
    AmostraRuido { alvo: Alvo, efeito: u64, amostra: Vec<f32> },
}

fn limitar(v: f64, min: f64, max: f64) -> Resultado<f64> {
    if v.is_finite() { Ok(v.clamp(min, max)) } else { Err("Valor inválido".into()) }
}

fn db(v: f32) -> Resultado<f32> {
    limitar(v as f64, -60.0, 24.0).map(|v| v as f32)
}

impl Mesa {
    fn novo_id(&mut self) -> u64 {
        self.proximo += 1;
        self.proximo
    }

    fn nova_faixa(&mut self, nome: &str) -> u64 {
        let id = self.novo_id();
        // a primeira cor que ninguém usa
        let cor = (0..).find(|c| self.faixas.iter().all(|f| f.cor != *c)).unwrap_or(0);
        self.faixas.push(Faixa { id, nome: nome.chars().take(60).collect(), cor, ..Default::default() });
        id
    }

    pub fn duracao(&self) -> i64 {
        self.faixas.iter().filter_map(|f| f.pedacos.last()).map(Pedaco::fim).max().unwrap_or(0)
    }

    pub fn pedaco(&self, id: u64) -> Option<&Pedaco> {
        self.faixas.iter().flat_map(|f| &f.pedacos).find(|p| p.id == id)
    }

    pub fn faixa(&self, id: u64) -> Option<&Faixa> {
        self.faixas.iter().find(|f| f.id == id)
    }

    fn faixa_mut(&mut self, id: u64) -> Resultado<&mut Faixa> {
        self.faixas.iter_mut().find(|f| f.id == id).ok_or_else(|| SUMIU_FAIXA.into())
    }

    /// A faixa toca: não está muda, e nenhuma outra está sozinha no lugar dela.
    pub fn toca(&self, f: &Faixa) -> bool {
        !f.mudo && (f.solo || !self.faixas.iter().any(|f| f.solo))
    }

    /// Pontas dos pedaços perto de `t`, para o arrasto encaixar. `sem`: o que está sendo arrastado.
    pub fn ima(&self, t: i64, sem: u64, alcance: i64) -> Option<i64> {
        let pontas = self.faixas.iter().flat_map(|f| &f.pedacos).filter(|p| p.id != sem).flat_map(|p| [p.inicio, p.fim()]);
        pontas.chain([0]).filter(|p| (p - t).abs() <= alcance).min_by_key(|p| (p - t).abs())
    }

    /// Confere um projeto lido do disco: números estragados não podem travar a tela.
    pub fn conferir(&mut self) {
        let mut maior = self.proximo;
        for f in &mut self.faixas {
            maior = maior.max(f.id);
            f.ganho = db(f.ganho).unwrap_or(0.0);
            f.efeitos.iter_mut().for_each(Efeito::conferir);
            f.pedacos.retain_mut(|p| {
                p.velocidade = limitar(p.velocidade, 0.25, 4.0).unwrap_or(1.0);
                p.ganho = db(p.ganho).unwrap_or(0.0);
                p.efeitos.iter_mut().for_each(Efeito::conferir);
                (0..i64::MAX / 16).contains(&p.total) && p.duracao > 0 && p.inicio >= 0 && p.inicio < i64::MAX / 4 && p.entrada >= 0 && p.entrada.saturating_add(p.duracao) <= p.total_tocado()
            });
            f.pedacos.sort_by_key(|p| p.inicio);
            let mut fim = 0;
            for p in &mut f.pedacos {
                maior = maior.max(p.id);
                p.inicio = p.inicio.max(fim);
                p.sobe = p.sobe.clamp(0, p.duracao);
                p.desce = p.desce.clamp(0, p.duracao - p.sobe);
                fim = p.fim();
            }
        }
        for e in self.faixas.iter().flat_map(|f| f.efeitos.iter().chain(f.pedacos.iter().flat_map(|p| &p.efeitos))) {
            maior = maior.max(e.id);
        }
        self.proximo = maior;
    }

    /// Todos os arquivos em uso, com a velocidade em que tocam.
    pub fn fontes(&self) -> impl Iterator<Item = (&str, f64)> {
        self.faixas.iter().flat_map(|f| &f.pedacos).map(|p| (p.fonte.as_str(), p.velocidade))
    }

    fn cortar_em(&mut self, faixa: u64, em: i64) -> Resultado<bool> {
        let id = self.novo_id();
        let f = self.faixa_mut(faixa)?;
        let Some(i) = f.pedacos.iter().position(|p| p.inicio < em && em < p.fim()) else { return Ok(false) };
        let p = f.pedacos[i].clone();
        f.pedacos[i] = p.parte(p.id, p.inicio, em);
        f.pedacos.insert(i + 1, p.parte(id, em, p.fim()));
        Ok(true)
    }

    /// Corta nas pontas e devolve os que ficaram dentro.
    fn separar(&mut self, faixa: u64, de: i64, ate: i64) -> Resultado<Vec<u64>> {
        if ate <= de {
            return Err("Marque um trecho primeiro".into());
        }
        self.cortar_em(faixa, de)?;
        self.cortar_em(faixa, ate)?;
        Ok(self.faixa_mut(faixa)?.pedacos.iter().filter(|p| p.inicio >= de && p.fim() <= ate).map(|p| p.id).collect())
    }

    fn empurrar(f: &mut Faixa, desde: i64, quanto: i64) {
        f.pedacos.iter_mut().filter(|p| p.inicio >= desde).for_each(|p| p.inicio += quanto);
    }

    /// O que há no trecho, contado a partir de zero.
    pub fn copiar(&self, faixa: u64, de: i64, ate: i64) -> Resultado<Copia> {
        let f = self.faixa(faixa).ok_or(SUMIU_FAIXA)?;
        let pedacos: Vec<Pedaco> = f
            .pedacos
            .iter()
            .filter(|p| p.fim() > de && p.inicio < ate)
            .map(|p| {
                let mut p = p.parte(0, p.inicio.max(de), p.fim().min(ate));
                p.inicio -= de;
                p
            })
            .collect();
        if pedacos.is_empty() { Err("Não há som nesse trecho".into()) } else { Ok(Copia { duracao: ate - de, pedacos }) }
    }

    /// O lugar vago mais perto de `inicio` em que cabem `duracao` quadros.
    fn vaga(f: &Faixa, inicio: i64, duracao: i64) -> i64 {
        let mut melhor: Option<i64> = None;
        let mut livre = 0;
        for fim in f.pedacos.iter().map(|p| (p.inicio, p.fim())).chain([(i64::MAX / 2, 0)]) {
            if fim.0 - livre >= duracao {
                let aqui = inicio.clamp(livre, fim.0 - duracao);
                if melhor.is_none_or(|m| (aqui - inicio).abs() < (m - inicio).abs()) {
                    melhor = Some(aqui);
                }
            }
            livre = fim.1;
        }
        melhor.unwrap_or(0)
    }

    fn por_pedaco(f: &mut Faixa, p: Pedaco) {
        let i = f.pedacos.partition_point(|x| x.inicio < p.inicio);
        f.pedacos.insert(i, p);
    }

    fn em_cada(&mut self, ids: &[u64], mut m: impl FnMut(&mut Pedaco) -> Resultado<()>) -> Resultado<Vec<u64>> {
        let mut achou = false;
        for p in self.faixas.iter_mut().flat_map(|f| &mut f.pedacos).filter(|p| ids.contains(&p.id)) {
            m(p)?;
            achou = true;
        }
        if achou { Ok(ids.to_vec()) } else { Err(SUMIU.into()) }
    }

    fn efeitos_de(&mut self, a: &Alvo, mut m: impl FnMut(&mut Vec<Efeito>)) -> Resultado<Vec<u64>> {
        match a.faixa {
            Some(f) => {
                m(&mut self.faixa_mut(f)?.efeitos);
                Ok(Vec::new())
            }
            None => self.em_cada(&a.pedacos, |p| {
                m(&mut p.efeitos);
                Ok(())
            }),
        }
    }

    /// Faz uma edição. Devolve os pedaços que devem ficar escolhidos; vazio não muda a escolha.
    fn fazer(&mut self, a: &Acao, copia: &mut Option<Copia>) -> Resultado<Vec<u64>> {
        match a {
            Acao::Por { novos, faixa, inicio } => {
                let mut ids = Vec::new();
                for n in novos.iter().filter(|n| n.total > 0) {
                    let f = match faixa {
                        Some(f) => *f,
                        None => self.nova_faixa(&n.nome),
                    };
                    let id = self.novo_id();
                    let f = self.faixa_mut(f)?;
                    let p = Pedaco {
                        id, fonte: n.fonte.clone(), nome: n.nome.clone(), total: n.total, velocidade: 1.0, invertido: false, entrada: 0, duracao: n.total,
                        inicio: Self::vaga(f, (*inicio).max(0), n.total), ganho: 0.0, sobe: 0, desce: 0, efeitos: Vec::new(),
                    };
                    Self::por_pedaco(f, p);
                    ids.push(id);
                }
                Ok(ids)
            }
            Acao::NovaFaixa { nome } => {
                self.nova_faixa(nome);
                Ok(Vec::new())
            }
            Acao::TirarFaixa { id } => {
                self.faixa_mut(*id)?;
                self.faixas.retain(|f| f.id != *id);
                Ok(Vec::new())
            }
            Acao::NomeFaixa { id, nome } => {
                let nome: String = nome.trim().chars().take(60).collect();
                if nome.is_empty() {
                    return Err("Escreva um nome".into());
                }
                self.faixa_mut(*id)?.nome = nome;
                Ok(Vec::new())
            }
            Acao::GanhoFaixa { id, valor } => {
                self.faixa_mut(*id)?.ganho = db(*valor)?;
                Ok(Vec::new())
            }
            Acao::Mudo { id, valor } => {
                self.faixa_mut(*id)?.mudo = *valor;
                Ok(Vec::new())
            }
            Acao::Solo { id, valor } => {
                self.faixa_mut(*id)?.solo = *valor;
                Ok(Vec::new())
            }
            Acao::Mover { id, faixa, inicio } => {
                self.faixa_mut(*faixa)?;
                let mut p = self.pedaco(*id).ok_or(SUMIU)?.clone();
                self.faixas.iter_mut().for_each(|f| f.pedacos.retain(|p| p.id != *id));
                let f = self.faixa_mut(*faixa)?;
                p.inicio = Self::vaga(f, (*inicio).clamp(0, i64::MAX / 8), p.duracao);
                Self::por_pedaco(f, p);
                Ok(vec![*id])
            }
            Acao::Aparar { id, ponta, em } => {
                let f = self.faixas.iter_mut().find(|f| f.pedacos.iter().any(|p| p.id == *id)).ok_or(SUMIU)?;
                let i = f.pedacos.iter().position(|p| p.id == *id).ok_or(SUMIU)?;
                let antes = if i > 0 { f.pedacos[i - 1].fim() } else { 0 };
                let depois = f.pedacos.get(i + 1).map_or(i64::MAX / 4, |p| p.inicio);
                let p = &mut f.pedacos[i];
                let minimo = MINIMO.min(p.duracao);
                match ponta {
                    Ponta::Inicio => {
                        let novo = (*em).clamp(antes.max(p.inicio - p.entrada), p.fim() - minimo);
                        p.entrada += novo - p.inicio;
                        p.duracao -= novo - p.inicio;
                        p.inicio = novo;
                    }
                    Ponta::Fim => p.duracao = (*em).clamp(p.inicio + minimo, depois.min(p.inicio + p.total_tocado() - p.entrada)) - p.inicio,
                }
                p.sobe = p.sobe.min(p.duracao);
                p.desce = p.desce.min(p.duracao - p.sobe);
                Ok(vec![*id])
            }
            Acao::Dividir { faixa, em } => {
                if !self.cortar_em(*faixa, *em)? {
                    return Err("Ponha a agulha em cima do som para dividir".into());
                }
                Ok(self.faixa_mut(*faixa)?.pedacos.iter().filter(|p| p.inicio == *em).map(|p| p.id).collect())
            }
            Acao::Separar { faixa, de, ate } => {
                let ids = self.separar(*faixa, *de, *ate)?;
                if ids.is_empty() { Err("Não há som nesse trecho".into()) } else { Ok(ids) }
            }
            Acao::Copiar { faixa, de, ate } => {
                *copia = Some(self.copiar(*faixa, *de, *ate)?);
                Ok(Vec::new())
            }
            Acao::Cortar { faixa, de, ate } | Acao::Apagar { faixa, de, ate } => {
                if matches!(a, Acao::Cortar { .. }) {
                    *copia = Some(self.copiar(*faixa, *de, *ate)?);
                }
                let ids = self.separar(*faixa, *de, *ate)?;
                let f = self.faixa_mut(*faixa)?;
                f.pedacos.retain(|p| !ids.contains(&p.id));
                Self::empurrar(f, *ate, de - ate);
                Ok(Vec::new())
            }
            Acao::Silenciar { faixa, de, ate } => {
                let ids = self.separar(*faixa, *de, *ate)?;
                self.faixa_mut(*faixa)?.pedacos.retain(|p| !ids.contains(&p.id));
                Ok(Vec::new())
            }
            Acao::Manter { faixa, de, ate } => {
                let ids = self.separar(*faixa, *de, *ate)?;
                if ids.is_empty() {
                    return Err("Não há som nesse trecho".into());
                }
                self.faixa_mut(*faixa)?.pedacos.retain(|p| ids.contains(&p.id));
                Ok(ids)
            }
            Acao::Colar { faixa, em } => {
                let c = copia.clone().ok_or("Copie um trecho primeiro")?;
                let em = (*em).max(0);
                self.cortar_em(*faixa, em)?;
                Self::empurrar(self.faixa_mut(*faixa)?, em, c.duracao);
                let mut ids = Vec::new();
                for mut p in c.pedacos {
                    p.id = self.novo_id();
                    p.inicio += em;
                    ids.push(p.id);
                    Self::por_pedaco(self.faixa_mut(*faixa)?, p);
                }
                Ok(ids)
            }
            Acao::Tirar { ids } => {
                self.em_cada(ids, |_| Ok(()))?;
                self.faixas.iter_mut().for_each(|f| f.pedacos.retain(|p| !ids.contains(&p.id)));
                Ok(Vec::new())
            }
            Acao::Duplicar { ids } => {
                let mut novos = Vec::new();
                for i in 0..self.faixas.len() {
                    let meus: Vec<Pedaco> = self.faixas[i].pedacos.iter().filter(|p| ids.contains(&p.id)).cloned().collect();
                    let (Some(a), Some(b)) = (meus.first().map(|p| p.inicio), meus.last().map(Pedaco::fim)) else { continue };
                    let espaco = b - a;
                    // só empurra se o que vem depois estiver no caminho
                    if self.faixas[i].pedacos.iter().any(|p| p.inicio >= b && p.inicio < b + espaco) {
                        Self::empurrar(&mut self.faixas[i], b, espaco);
                    }
                    for mut p in meus {
                        p.id = self.novo_id();
                        p.inicio += espaco;
                        novos.push(p.id);
                        Self::por_pedaco(&mut self.faixas[i], p);
                    }
                }
                if novos.is_empty() { Err(SUMIU.into()) } else { Ok(novos) }
            }
            Acao::Ganho { ids, valor } => {
                let v = db(*valor)?;
                self.em_cada(ids, |p| {
                    p.ganho = v;
                    Ok(())
                })
            }
            Acao::Fade { ids, sobe, desce } => self.em_cada(ids, |p| {
                p.sobe = (*sobe).clamp(0, p.duracao);
                p.desce = (*desce).clamp(0, p.duracao - p.sobe);
                Ok(())
            }),
            Acao::Velocidade { ids, valor } => {
                let v = limitar((*valor * 100.0).round() / 100.0, 0.25, 4.0)?;
                self.em_cada(ids, |p| {
                    let k = p.velocidade / v;
                    p.velocidade = v;
                    let total = p.total_tocado();
                    let novo = |x: i64| (x as f64 * k).round() as i64;
                    p.entrada = novo(p.entrada).clamp(0, (total - 1).max(0));
                    p.duracao = novo(p.duracao).clamp(1, (total - p.entrada).max(1));
                    p.sobe = novo(p.sobe).clamp(0, p.duracao);
                    p.desce = novo(p.desce).clamp(0, p.duracao - p.sobe);
                    Ok(())
                })?;
                // o que ficou mais comprido empurra quem vem depois
                for f in &mut self.faixas {
                    let mut fim = 0;
                    for p in &mut f.pedacos {
                        p.inicio = p.inicio.max(fim);
                        fim = p.fim();
                    }
                }
                Ok(ids.clone())
            }
            Acao::Inverter { ids } => self.em_cada(ids, |p| {
                p.invertido = !p.invertido;
                p.entrada = p.total_tocado() - p.entrada - p.duracao;
                Ok(())
            }),
            Acao::Somar { alvo, valor } => {
                let ids = match alvo.faixa {
                    Some(f) => self.faixa_mut(f)?.pedacos.iter().map(|p| p.id).collect(),
                    None => alvo.pedacos.clone(),
                };
                self.em_cada(&ids, |p| {
                    p.ganho = db(p.ganho + valor)?;
                    Ok(())
                })?;
                Ok(alvo.pedacos.clone())
            }
            Acao::PorEfeito { alvo, tipo } => {
                let id = self.novo_id();
                self.efeitos_de(alvo, |e| e.push(Efeito::novo(id, *tipo)))
            }
            Acao::TirarEfeito { alvo, efeito } => self.efeitos_de(alvo, |e| e.retain(|e| e.id != *efeito)),
            Acao::LigarEfeito { alvo, efeito, valor } => self.efeitos_de(alvo, |e| e.iter_mut().filter(|e| e.id == *efeito).for_each(|e| e.ligado = *valor)),
            Acao::ValorEfeito { alvo, efeito, valores } => self.efeitos_de(alvo, |e| {
                for e in e.iter_mut().filter(|e| e.id == *efeito) {
                    valores.iter().for_each(|(k, v)| e.definir(k, *v));
                }
            }),
            Acao::AmostraRuido { alvo, efeito, amostra } => self.efeitos_de(alvo, |e| {
                for e in e.iter_mut().filter(|e| e.id == *efeito) {
                    e.amostra = amostra.clone();
                    e.conferir();
                }
            }),
        }
    }
}

/// O que foi copiado, com o silêncio que havia em volta.
#[derive(Clone, Debug)]
pub struct Copia {
    pub duracao: i64,
    pub pedacos: Vec<Pedaco>,
}

/// O projeto aberto e o histórico dele.
#[derive(Default)]
pub struct Edicao {
    mesa: std::sync::Arc<Mesa>,
    antes: Vec<std::sync::Arc<Mesa>>,
    depois: Vec<std::sync::Arc<Mesa>>,
    /// Como estava quando o dedo começou a arrastar.
    base: Option<std::sync::Arc<Mesa>>,
    copia: Option<Copia>,
    /// O histórico de quando uma tela com Cancelar e Aplicar foi aberta.
    marca: Option<Marca>,
}

type Marca = (std::sync::Arc<Mesa>, Vec<std::sync::Arc<Mesa>>, Vec<std::sync::Arc<Mesa>>);

impl Edicao {
    pub fn nova(mut mesa: Mesa) -> Edicao {
        mesa.conferir();
        Edicao { mesa: mesa.into(), ..Default::default() }
    }

    pub fn mesa(&self) -> &std::sync::Arc<Mesa> {
        &self.mesa
    }

    pub fn fazer(&mut self, a: &Acao) -> Resultado<Vec<u64>> {
        self.soltar();
        let mut nova = (*self.mesa).clone();
        let ids = nova.fazer(a, &mut self.copia)?;
        if nova.faixas != self.mesa.faixas {
            self.lembrar(self.mesa.clone());
            self.mesa = nova.into();
        }
        Ok(ids)
    }

    /// Um passo do arrasto: sempre a partir de como estava no começo dele.
    pub fn arrastar(&mut self, a: &Acao) -> Resultado<()> {
        let base = self.base.get_or_insert_with(|| self.mesa.clone()).clone();
        let mut nova = (*base).clone();
        nova.fazer(a, &mut self.copia)?;
        self.mesa = nova.into();
        Ok(())
    }

    pub fn soltar(&mut self) {
        if let Some(b) = self.base.take()
            && b.faixas != self.mesa.faixas
        {
            self.lembrar(b);
        }
    }

    fn lembrar(&mut self, m: std::sync::Arc<Mesa>) {
        self.antes.push(m);
        if self.antes.len() > 200 {
            self.antes.remove(0);
        }
        self.depois.clear();
    }

    fn trocar(&mut self, volta: bool) {
        self.soltar();
        let (de, para) = if volta { (&mut self.antes, &mut self.depois) } else { (&mut self.depois, &mut self.antes) };
        if let Some(m) = de.pop() {
            para.push(std::mem::replace(&mut self.mesa, m));
        }
    }

    /// Daqui até [`Edicao::aplicar`] ou [`Edicao::cancelar`], tudo vale por um passo só.
    pub fn marcar(&mut self) {
        self.soltar();
        self.marca = Some((self.mesa.clone(), self.antes.clone(), self.depois.clone()));
    }

    pub fn aplicar(&mut self) {
        self.soltar();
        if let Some((mesa, antes, depois)) = self.marca.take() {
            (self.antes, self.depois) = (antes, depois);
            if mesa.faixas != self.mesa.faixas {
                self.lembrar(mesa);
            }
        }
    }

    pub fn cancelar(&mut self) {
        self.base = None;
        if let Some((mesa, antes, depois)) = self.marca.take() {
            (self.mesa, self.antes, self.depois) = (mesa, antes, depois);
        }
    }

    pub fn desfazer(&mut self) {
        self.trocar(true);
    }
    pub fn refazer(&mut self) {
        self.trocar(false);
    }
    pub fn desfaz(&self) -> bool {
        !self.antes.is_empty()
    }
    pub fn refaz(&self) -> bool {
        !self.depois.is_empty()
    }
    pub fn copiado(&self) -> bool {
        self.copia.is_some()
    }
}
