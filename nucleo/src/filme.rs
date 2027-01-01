//! A linha do tempo do vídeo: os clipes em fila, os sons e os textos por cima, e cada edição possível.
//! Aqui não se abre arquivo nenhum: quem toca e exporta é cada app, a partir do mesmo [`Filme`].
//! Todo tempo é em microssegundos.
use crate::{Ajustes, Resultado};
use serde::{Deserialize, Serialize};

pub const SEGUNDO: i64 = 1_000_000;
/// O menor pedaço que um corte deixa.
pub const MINIMO: i64 = SEGUNDO / 10;
const FOTO_MAXIMA: i64 = 600 * SEGUNDO;
const HISTORICO: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    #[default]
    Video,
    Foto,
}

/// Um vídeo ou uma foto na fila principal. Um começa onde o anterior acaba.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clipe {
    pub id: u64,
    pub tipo: Tipo,
    pub origem: String,
    pub nome: String,
    /// Quanto dura o arquivo.
    pub total: i64,
    pub largura: u32,
    pub altura: u32,
    pub quadros: f64,
    pub tem_som: bool,
    /// O trecho usado, no tempo do arquivo.
    pub entrada: i64,
    pub saida: i64,
    pub velocidade: f64,
    /// 100 é o som como veio.
    pub volume: f64,
    pub mudo: bool,
    /// Escurece na passagem do clipe anterior para este; metade do tempo de cada lado.
    pub passagem: i64,
    /// Enche o quadro cortando as sobras, em vez de caber com faixas pretas.
    pub preencher: bool,
    pub giro: u8,
    /// Num vídeo valem os controles de luz e cor e o look; numa foto, a edição inteira.
    pub cor: Ajustes,
}

impl Default for Clipe {
    fn default() -> Self {
        Self {
            id: 0, tipo: Tipo::Video, origem: String::new(), nome: String::new(), total: 0, largura: 0, altura: 0, quadros: 30.0, tem_som: false,
            entrada: 0, saida: 0, velocidade: 1.0, volume: 100.0, mudo: false, passagem: 0, preencher: false, giro: 0, cor: Ajustes::default(),
        }
    }
}

impl Clipe {
    pub fn duracao(&self) -> i64 {
        ((self.saida - self.entrada) as f64 / self.velocidade).round() as i64
    }
    /// Tamanho na tela, já girado.
    pub fn tamanho(&self) -> (u32, u32) {
        if self.giro % 2 == 1 { (self.altura, self.largura) } else { (self.largura, self.altura) }
    }
}

/// Música, narração ou o som tirado de um clipe, solto na linha do tempo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Som {
    pub id: u64,
    pub origem: String,
    pub nome: String,
    pub total: i64,
    pub inicio: i64,
    pub entrada: i64,
    pub saida: i64,
    pub velocidade: f64,
    pub volume: f64,
    /// Quanto tempo leva para subir no começo e descer no fim.
    pub sobe: i64,
    pub desce: i64,
}

impl Default for Som {
    fn default() -> Self {
        Self { id: 0, origem: String::new(), nome: String::new(), total: 0, inicio: 0, entrada: 0, saida: 0, velocidade: 1.0, volume: 100.0, sobe: 0, desce: 0 }
    }
}

impl Som {
    pub fn duracao(&self) -> i64 {
        ((self.saida - self.entrada) as f64 / self.velocidade).round() as i64
    }
    pub fn fim(&self) -> i64 {
        self.inicio + self.duracao()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texto {
    pub id: u64,
    pub texto: String,
    pub inicio: i64,
    pub duracao: i64,
    /// Centro do texto, de 0 a 1 do quadro.
    pub x: f64,
    pub y: f64,
    /// Altura da letra, em porcentagem do lado menor do quadro.
    pub tamanho: f64,
    /// Vermelho, verde e azul.
    pub cor: [u8; 3],
    pub fundo: bool,
}

impl Default for Texto {
    fn default() -> Self {
        Self { id: 0, texto: "Texto".into(), inicio: 0, duracao: 3 * SEGUNDO, x: 0.5, y: 0.8, tamanho: 8.0, cor: [255; 3], fundo: false }
    }
}

/// Formatos do quadro: nome e largura/altura (`None`: o do primeiro clipe).
pub const QUADROS: &[(&str, Option<f64>)] =
    &[("Original", None), ("16:9", Some(16.0 / 9.0)), ("9:16", Some(9.0 / 16.0)), ("1:1", Some(1.0)), ("4:5", Some(4.0 / 5.0)), ("21:9", Some(21.0 / 9.0))];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filme {
    pub quadro: usize,
    pub clipes: Vec<Clipe>,
    pub sons: Vec<Som>,
    pub textos: Vec<Texto>,
    proximo: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ponta {
    Inicio,
    Fim,
}

/// Tudo o que dá para fazer num filme. Os apps mandam isto em JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "acao", rename_all = "snake_case")]
pub enum Acao {
    Acrescentar { clipes: Vec<Clipe>, indice: Option<usize> },
    AcrescentarSom { som: Som },
    AcrescentarTexto { texto: Texto },
    /// Corta em `em` o item `id`; sem `id`, o clipe da fila que está ali.
    Dividir { id: Option<u64>, em: i64 },
    /// Puxa uma ponta por `delta`, no tempo do filme.
    Aparar { id: u64, ponta: Ponta, delta: i64 },
    /// Troca um clipe de lugar na fila.
    Ordenar { id: u64, indice: usize },
    /// Arrasta um som ou texto no tempo.
    Mover { id: u64, delta: i64 },
    Tirar { id: u64 },
    Duplicar { id: u64 },
    Velocidade { id: u64, valor: f64 },
    Volume { id: u64, valor: f64 },
    Mudo { id: u64, valor: bool },
    Suavizar { id: u64, sobe: i64, desce: i64 },
    Passagem { id: u64, valor: i64 },
    Preencher { id: u64, valor: bool },
    Girar { id: u64 },
    Cor { id: u64, chave: String, valor: f64 },
    Look { id: u64, valor: usize },
    /// Leva a cor de um clipe para todos os vídeos.
    CorEmTodos { id: u64 },
    /// Passa o som do clipe para a faixa de sons.
    SepararSom { id: u64 },
    /// O som volta do editor de áudio num arquivo novo, que toca inteiro.
    TrocarSom { id: u64, origem: String, total: i64 },
    Escrever { id: u64, texto: String },
    Posicionar { id: u64, x: f64, y: f64 },
    Letra { id: u64, tamanho: f64 },
    Tinta { id: u64, cor: [u8; 3], fundo: bool },
    Quadro { valor: usize },
}

fn limitar(v: f64, min: f64, max: f64) -> Resultado<f64> {
    if v.is_finite() { Ok(v.clamp(min, max)) } else { Err("Valor inválido".into()) }
}

const SUMIU: &str = "Esse item não está mais no filme";
const CURTO: &str = "Fica curto demais para cortar aí";

impl Filme {
    /// Onde começa cada clipe da fila, e onde o último acaba.
    pub fn inicios(&self) -> Vec<i64> {
        let mut t = 0;
        let mut v = vec![0];
        for c in &self.clipes {
            t += c.duracao();
            v.push(t);
        }
        v
    }

    /// O filme acaba com o último clipe; só com som, acaba com ele.
    pub fn duracao(&self) -> i64 {
        let fila = self.clipes.iter().map(Clipe::duracao).sum::<i64>();
        if fila > 0 { fila } else { self.sons.iter().map(Som::fim).chain(self.textos.iter().map(|t| t.inicio + t.duracao)).max().unwrap_or(0) }
    }

    /// O clipe à vista em `t`: posição na fila e onde ele começa.
    pub fn em(&self, t: i64) -> Option<(usize, i64)> {
        let i = self.inicios();
        (0..self.clipes.len()).find(|&n| t < i[n + 1]).map(|n| (n, i[n]))
    }

    /// 60 quadros por segundo se algum vídeo tiver, senão 30.
    pub fn quadros(&self) -> u32 {
        if self.clipes.iter().any(|c| c.tipo == Tipo::Video && c.quadros > 45.0) { 60 } else { 30 }
    }

    pub fn aspecto(&self) -> f64 {
        QUADROS.get(self.quadro).and_then(|q| q.1).unwrap_or_else(|| {
            let (w, h) = self.clipes.first().map_or((16, 9), Clipe::tamanho);
            if w > 0 && h > 0 { (w as f64 / h as f64).clamp(0.25, 4.0) } else { 16.0 / 9.0 }
        })
    }

    /// Largura e altura do quadro com esse lado menor, sempre pares.
    pub fn tamanho(&self, menor: u32) -> (u32, u32) {
        let a = self.aspecto();
        let par = |v: f64| ((v / 2.0).round() as u32 * 2).max(2);
        if a >= 1.0 { (par(menor as f64 * a), par(menor as f64)) } else { (par(menor as f64), par(menor as f64 / a)) }
    }

    /// Quanto o clipe `i` escurece no começo e no fim. Uma passagem nunca come mais que metade do clipe.
    pub fn escurece(&self, i: usize) -> (i64, i64) {
        let Some(c) = self.clipes.get(i) else { return (0, 0) };
        let teto = c.duracao() / 2;
        let antes = if i > 0 { c.passagem / 2 } else { 0 };
        let depois = self.clipes.get(i + 1).map_or(0, |p| p.passagem / 2);
        (antes.min(teto), depois.min(teto))
    }

    /// O ponto de encaixe mais perto de `t`: pontas de clipes, sons e textos, menos as do próprio `id`.
    /// Se `id` é um clipe, o fim dele e tudo o que vem depois na fila andam junto: também não contam.
    pub fn ima(&self, t: i64, id: u64, alcance: i64) -> Option<i64> {
        let mut p = self.inicios();
        if let Some(i) = self.clipes.iter().position(|c| c.id == id) { p.truncate(i + 1) }
        p.extend(self.sons.iter().filter(|s| s.id != id).flat_map(|s| [s.inicio, s.fim()]));
        p.extend(self.textos.iter().filter(|x| x.id != id).flat_map(|x| [x.inicio, x.inicio + x.duracao]));
        p.into_iter().filter(|x| (x - t).abs() <= alcance).min_by_key(|x| (x - t).abs())
    }

    fn novo_id(&mut self) -> u64 {
        let maior = self.clipes.iter().map(|c| c.id).chain(self.sons.iter().map(|s| s.id)).chain(self.textos.iter().map(|t| t.id)).max().unwrap_or(0);
        self.proximo = self.proximo.max(maior) + 1;
        self.proximo
    }

    pub fn clipe(&self, id: u64) -> Option<&Clipe> {
        self.clipes.iter().find(|c| c.id == id)
    }
    fn indice(&self, id: u64) -> Resultado<usize> {
        self.clipes.iter().position(|c| c.id == id).ok_or_else(|| SUMIU.into())
    }
    fn clipe_mut(&mut self, id: u64) -> Resultado<&mut Clipe> {
        self.clipes.iter_mut().find(|c| c.id == id).ok_or_else(|| SUMIU.into())
    }
    fn som_mut(&mut self, id: u64) -> Resultado<&mut Som> {
        self.sons.iter_mut().find(|c| c.id == id).ok_or_else(|| SUMIU.into())
    }
    fn texto_mut(&mut self, id: u64) -> Resultado<&mut Texto> {
        self.textos.iter_mut().find(|c| c.id == id).ok_or_else(|| SUMIU.into())
    }

    /// Faz a edição e devolve o item que deve ficar escolhido.
    pub fn fazer(&mut self, a: &Acao) -> Resultado<Option<u64>> {
        match a {
            Acao::Acrescentar { clipes, indice } => {
                let mut i = indice.unwrap_or(self.clipes.len()).min(self.clipes.len());
                let mut ultimo = None;
                for c in clipes {
                    let mut c = c.clone();
                    if c.tipo == Tipo::Foto {
                        c.total = FOTO_MAXIMA;
                        c.tem_som = false;
                    }
                    if c.saida <= c.entrada {
                        (c.entrada, c.saida) = (0, if c.tipo == Tipo::Foto { 3 * SEGUNDO } else { c.total });
                    }
                    if c.saida - c.entrada < MINIMO || c.entrada < 0 {
                        return Err(format!("“{}” é curto demais", c.nome));
                    }
                    c.id = self.novo_id();
                    ultimo = Some(c.id);
                    self.clipes.insert(i, c);
                    i += 1;
                }
                Ok(ultimo)
            }
            Acao::AcrescentarSom { som } => {
                let mut s = som.clone();
                if s.saida <= s.entrada {
                    (s.entrada, s.saida) = (0, s.total);
                }
                s.inicio = s.inicio.max(0);
                if s.duracao() < MINIMO {
                    return Err(format!("“{}” é curto demais", s.nome));
                }
                s.id = self.novo_id();
                self.sons.push(s);
                Ok(Some(self.proximo))
            }
            Acao::AcrescentarTexto { texto } => {
                let mut t = texto.clone();
                t.inicio = t.inicio.max(0);
                t.duracao = t.duracao.max(MINIMO);
                t.id = self.novo_id();
                self.textos.push(t);
                Ok(Some(self.proximo))
            }
            Acao::Dividir { id, em } => self.dividir(*id, *em),
            Acao::Aparar { id, ponta, delta } => self.aparar(*id, *ponta, *delta).map(|_| Some(*id)),
            Acao::Ordenar { id, indice } => {
                let i = self.indice(*id)?;
                let c = self.clipes.remove(i);
                self.clipes.insert((*indice).min(self.clipes.len()), c);
                Ok(Some(*id))
            }
            Acao::Mover { id, delta } => {
                if let Ok(s) = self.som_mut(*id) {
                    s.inicio = s.inicio.saturating_add(*delta).max(0);
                } else {
                    let t = self.texto_mut(*id)?;
                    t.inicio = t.inicio.saturating_add(*delta).max(0);
                }
                Ok(Some(*id))
            }
            Acao::Tirar { id } => {
                let antes = self.clipes.len() + self.sons.len() + self.textos.len();
                self.clipes.retain(|c| c.id != *id);
                self.sons.retain(|c| c.id != *id);
                self.textos.retain(|c| c.id != *id);
                if antes == self.clipes.len() + self.sons.len() + self.textos.len() { Err(SUMIU.into()) } else { Ok(None) }
            }
            Acao::Duplicar { id } => {
                let novo = self.novo_id();
                if let Ok(i) = self.indice(*id) {
                    let c = Clipe { id: novo, ..self.clipes[i].clone() };
                    self.clipes.insert(i + 1, c);
                } else if let Ok(s) = self.som_mut(*id) {
                    let s = Som { id: novo, inicio: s.fim(), ..s.clone() };
                    self.sons.push(s);
                } else {
                    let t = self.texto_mut(*id)?;
                    let t = Texto { id: novo, inicio: t.inicio + t.duracao, ..t.clone() };
                    self.textos.push(t);
                }
                Ok(Some(novo))
            }
            Acao::Velocidade { id, valor } => {
                let v = limitar(*valor, 0.25, 4.0)?;
                if let Ok(s) = self.som_mut(*id) {
                    s.velocidade = v;
                } else {
                    let c = self.clipe_mut(*id)?;
                    if c.tipo == Tipo::Video {
                        c.velocidade = v;
                    }
                }
                Ok(Some(*id))
            }
            Acao::Volume { id, valor } => {
                let v = limitar(*valor, 0.0, 200.0)?;
                if let Ok(s) = self.som_mut(*id) {
                    s.volume = v;
                } else {
                    let c = self.clipe_mut(*id)?;
                    c.volume = v;
                    c.mudo = false;
                }
                Ok(Some(*id))
            }
            Acao::Mudo { id, valor } => {
                self.clipe_mut(*id)?.mudo = *valor;
                Ok(Some(*id))
            }
            Acao::Suavizar { id, sobe, desce } => {
                let s = self.som_mut(*id)?;
                let d = s.duracao();
                s.sobe = (*sobe).clamp(0, d);
                s.desce = (*desce).clamp(0, d - s.sobe);
                Ok(Some(*id))
            }
            Acao::Passagem { id, valor } => {
                self.clipe_mut(*id)?.passagem = (*valor).clamp(0, 4 * SEGUNDO);
                Ok(Some(*id))
            }
            Acao::Preencher { id, valor } => {
                self.clipe_mut(*id)?.preencher = *valor;
                Ok(Some(*id))
            }
            Acao::Girar { id } => {
                let c = self.clipe_mut(*id)?;
                c.giro = (c.giro + 1) % 4;
                Ok(Some(*id))
            }
            Acao::Cor { id, chave, valor } => {
                if !self.clipe_mut(*id)?.cor.definir(chave, *valor) {
                    return Err("Esse controle não existe".into());
                }
                Ok(Some(*id))
            }
            Acao::Look { id, valor } => {
                let c = &mut self.clipe_mut(*id)?.cor;
                c.look = (*valor).min(crate::LOOKS.len() - 1);
                c.look_forca = 100.0;
                Ok(Some(*id))
            }
            Acao::CorEmTodos { id } => {
                let cor = self.clipe_mut(*id)?.cor.clone();
                for c in self.clipes.iter_mut().filter(|c| c.tipo == Tipo::Video) {
                    c.cor = cor.clone();
                }
                Ok(Some(*id))
            }
            Acao::SepararSom { id } => {
                let inicio = self.inicios()[self.indice(*id)?];
                let novo = self.novo_id();
                let c = self.clipe_mut(*id)?;
                if !c.tem_som || c.mudo {
                    return Err("Esse clipe está sem som".into());
                }
                c.mudo = true;
                let s = Som {
                    id: novo, origem: c.origem.clone(), nome: c.nome.clone(), total: c.total, inicio, entrada: c.entrada, saida: c.saida,
                    velocidade: c.velocidade, volume: c.volume, sobe: 0, desce: 0,
                };
                self.sons.push(s);
                Ok(Some(novo))
            }
            Acao::TrocarSom { id, origem, total } => {
                if *total <= 0 {
                    return Err("Esse som está vazio".into());
                }
                let s = self.som_mut(*id)?;
                (s.origem, s.total, s.entrada, s.saida) = (origem.clone(), *total, 0, *total);
                let d = s.duracao();
                s.sobe = s.sobe.clamp(0, d);
                s.desce = s.desce.clamp(0, d - s.sobe);
                Ok(Some(*id))
            }
            Acao::Escrever { id, texto } => {
                self.texto_mut(*id)?.texto = texto.chars().take(500).collect();
                Ok(Some(*id))
            }
            Acao::Posicionar { id, x, y } => {
                let (x, y) = (limitar(*x, 0.0, 1.0)?, limitar(*y, 0.0, 1.0)?);
                let t = self.texto_mut(*id)?;
                (t.x, t.y) = (x, y);
                Ok(Some(*id))
            }
            Acao::Letra { id, tamanho } => {
                self.texto_mut(*id)?.tamanho = limitar(*tamanho, 2.0, 40.0)?;
                Ok(Some(*id))
            }
            Acao::Tinta { id, cor, fundo } => {
                let t = self.texto_mut(*id)?;
                (t.cor, t.fundo) = (*cor, *fundo);
                Ok(Some(*id))
            }
            Acao::Quadro { valor } => {
                self.quadro = (*valor).min(QUADROS.len() - 1);
                Ok(None)
            }
        }
    }

    fn dividir(&mut self, id: Option<u64>, em: i64) -> Resultado<Option<u64>> {
        let id = match id {
            Some(id) => id,
            None => self.em(em).map(|(i, _)| self.clipes[i].id).ok_or(CURTO)?,
        };
        let novo = self.novo_id();
        if let Ok(i) = self.indice(id) {
            let antes = em - self.inicios()[i];
            let c = &mut self.clipes[i];
            if antes < MINIMO || c.duracao() - antes < MINIMO {
                return Err(CURTO.into());
            }
            let meio = c.entrada + (antes as f64 * c.velocidade).round() as i64;
            let mut depois = Clipe { id: novo, entrada: meio, passagem: 0, ..c.clone() };
            if c.tipo == Tipo::Foto {
                (depois.entrada, depois.saida) = (0, c.saida - meio);
            }
            c.saida = meio;
            self.clipes.insert(i + 1, depois);
        } else if let Ok(s) = self.som_mut(id) {
            let antes = em - s.inicio;
            if antes < MINIMO || s.duracao() - antes < MINIMO {
                return Err(CURTO.into());
            }
            let meio = s.entrada + (antes as f64 * s.velocidade).round() as i64;
            let mut depois = Som { id: novo, inicio: em, entrada: meio, sobe: 0, ..s.clone() };
            depois.desce = depois.desce.min(depois.duracao());
            s.saida = meio;
            s.desce = 0;
            s.sobe = s.sobe.min(s.duracao());
            self.sons.push(depois);
        } else {
            let t = self.texto_mut(id)?;
            let antes = em - t.inicio;
            if antes < MINIMO || t.duracao - antes < MINIMO {
                return Err(CURTO.into());
            }
            let depois = Texto { id: novo, inicio: em, duracao: t.duracao - antes, ..t.clone() };
            t.duracao = antes;
            self.textos.push(depois);
        }
        Ok(Some(novo))
    }

    fn aparar(&mut self, id: u64, ponta: Ponta, delta: i64) -> Resultado<()> {
        // do tempo do filme para o do arquivo, sem passar das bordas dele
        let puxa = |entrada: &mut i64, saida: &mut i64, total: i64, vel: f64| {
            let d = (delta as f64 * vel).round() as i64;
            let min = (MINIMO as f64 * vel).ceil() as i64;
            match ponta {
                Ponta::Inicio => *entrada = (*entrada + d).clamp(0, (*saida - min).max(0)),
                Ponta::Fim => *saida = (*saida + d).clamp((*entrada + min).min(total), total),
            }
        };
        if let Ok(c) = self.clipe_mut(id) {
            if c.tipo == Tipo::Foto {
                // numa foto as duas pontas só mudam quanto ela dura
                let d = if ponta == Ponta::Inicio { -delta } else { delta };
                (c.entrada, c.saida) = (0, (c.duracao() + d).clamp(MINIMO, FOTO_MAXIMA));
            } else {
                puxa(&mut c.entrada, &mut c.saida, c.total, c.velocidade);
            }
        } else if let Ok(s) = self.som_mut(id) {
            let antes = s.entrada;
            // para trás, o som não começa antes do filme
            let delta = if ponta == Ponta::Inicio { delta.max(-s.inicio) } else { delta };
            let d = (delta as f64 * s.velocidade).round() as i64;
            let min = (MINIMO as f64 * s.velocidade).ceil() as i64;
            match ponta {
                Ponta::Inicio => {
                    s.entrada = (s.entrada + d).clamp(0, (s.saida - min).max(0));
                    s.inicio = (s.inicio + ((s.entrada - antes) as f64 / s.velocidade).round() as i64).max(0);
                }
                Ponta::Fim => s.saida = (s.saida + d).clamp((s.entrada + min).min(s.total), s.total),
            }
            let dur = s.duracao();
            s.sobe = s.sobe.min(dur);
            s.desce = s.desce.min(dur - s.sobe);
        } else {
            let t = self.texto_mut(id)?;
            match ponta {
                Ponta::Inicio => {
                    let fim = t.inicio + t.duracao;
                    t.inicio = (t.inicio + delta).clamp(0, fim - MINIMO);
                    t.duracao = fim - t.inicio;
                }
                Ponta::Fim => t.duracao = (t.duracao + delta).max(MINIMO),
            }
        }
        Ok(())
    }
}

/// Um filme aberto, com desfazer e refazer.
pub struct Montagem {
    filme: Filme,
    /// Como estava quando o dedo começou a arrastar.
    base: Option<Filme>,
    antes: Vec<Filme>,
    depois: Vec<Filme>,
}

impl Montagem {
    pub fn nova(filme: Filme) -> Self {
        Self { filme, base: None, antes: Vec::new(), depois: Vec::new() }
    }

    pub fn abrir(json: &str) -> Resultado<Self> {
        if json.trim().is_empty() {
            return Ok(Self::nova(Filme::default()));
        }
        serde_json::from_str(json).map(Self::nova).map_err(|e| format!("Não deu para abrir o projeto: {e}"))
    }

    pub fn filme(&self) -> &Filme {
        &self.filme
    }

    pub fn json(&self) -> String {
        serde_json::to_string(&self.filme).unwrap_or_default()
    }

    pub fn fazer(&mut self, a: &Acao) -> Resultado<Option<u64>> {
        self.soltar();
        let mut novo = self.filme.clone();
        let id = novo.fazer(a)?;
        self.trocar(novo);
        Ok(id)
    }

    /// Enquanto o dedo arrasta: cada passo parte de como estava no começo do gesto. [`Self::soltar`] guarda no histórico.
    pub fn arrastar(&mut self, a: &Acao) -> Resultado<()> {
        let base = self.base.get_or_insert_with(|| self.filme.clone());
        let mut novo = base.clone();
        novo.fazer(a)?;
        self.filme = novo;
        Ok(())
    }

    pub fn soltar(&mut self) {
        if let Some(b) = self.base.take() {
            let novo = std::mem::replace(&mut self.filme, b);
            self.trocar(novo);
        }
    }

    fn trocar(&mut self, novo: Filme) {
        if novo == self.filme {
            return;
        }
        self.antes.push(std::mem::replace(&mut self.filme, novo));
        if self.antes.len() > HISTORICO {
            self.antes.remove(0);
        }
        self.depois.clear();
    }

    pub fn desfaz(&self) -> bool {
        !self.antes.is_empty() || self.base.is_some()
    }
    pub fn refaz(&self) -> bool {
        !self.depois.is_empty()
    }

    pub fn desfazer(&mut self) {
        self.soltar();
        if let Some(f) = self.antes.pop() {
            self.depois.push(std::mem::replace(&mut self.filme, f));
        }
    }
    pub fn refazer(&mut self) {
        self.soltar();
        if let Some(f) = self.depois.pop() {
            self.antes.push(std::mem::replace(&mut self.filme, f));
        }
    }
}
