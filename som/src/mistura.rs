//! Junta as faixas e os efeitos num som só, bloco a bloco. Serve para tocar e para exportar: o que se ouve é o que sai.
use crate::acervo::{Acervo, Quadro, ler_pedaco};
use crate::efeitos::Efeito;
use crate::mesa::{Faixa, Mesa, Pedaco};
use craft_audio_dsp::{AudioEffect, create_effect};
use std::collections::HashMap;
use std::sync::Arc;

/// O maior bloco que passa pelos efeitos de uma vez.
const BLOCO: usize = 4096;

fn ganho(db: f32) -> f32 {
    if db <= -60.0 { 0.0 } else { 10f32.powf(db / 20.0) }
}

/// Uma fila de efeitos com a posição em que ela está. O atraso deles é compensado lendo adiante.
struct Cadeia {
    receita: Vec<Efeito>,
    pecas: Vec<Box<dyn AudioEffect>>,
    atraso: i64,
    /// Próximo quadro que a fila devolve.
    prox: Option<i64>,
}

impl Cadeia {
    fn nova(receita: Vec<Efeito>) -> Cadeia {
        let pecas: Vec<_> = receita.iter().filter_map(Efeito::montar).collect();
        let atraso = pecas.iter().map(|p| p.latency() as i64).sum();
        Cadeia { receita, pecas, atraso, prox: None }
    }

    fn passar(&mut self, b: &mut [Quadro]) {
        let mut c: [Vec<f32>; 2] = [0, 1].map(|c| b.iter().map(|q| q[c]).collect());
        let [e, d] = &mut c;
        for p in &mut self.pecas {
            p.process(&mut [e, d]);
        }
        b.iter_mut().zip(e.iter().zip(d.iter())).for_each(|(q, (e, d))| *q = [*e, *d]);
    }

    /// Devolve os quadros a partir de `t`. `ler` dá o som sem efeito de qualquer ponto.
    fn tocar(&mut self, t: i64, saida: &mut [Quadro], mut ler: impl FnMut(i64, &mut [Quadro])) {
        for (p, r) in self.pecas.iter_mut().zip(&self.receita) {
            r.ajustar(p.as_mut());
        }
        if self.prox != Some(t) {
            self.pecas.iter_mut().for_each(|p| p.reset());
            // começa um pouco antes, para o eco e a medida do ruído já virem andando
            let antes = self.receita.iter().map(Efeito::preparo).max().unwrap_or(0) as i64;
            let mut em = t - antes;
            let mut b = vec![[0f32; 2]; BLOCO];
            while em < t + self.atraso {
                let n = ((t + self.atraso - em) as usize).min(BLOCO);
                ler(em, &mut b[..n]);
                self.passar(&mut b[..n]);
                em += n as i64;
            }
        }
        ler(t + self.atraso, saida);
        self.passar(saida);
        self.prox = Some(t + saida.len() as i64);
    }
}

/// Mantém a fila enquanto as peças forem as mesmas; os valores mudam ao vivo.
fn cadeia<'a>(m: &'a mut HashMap<u64, Cadeia>, id: u64, efeitos: &[Efeito], sem: Option<u64>) -> Option<&'a mut Cadeia> {
    let ligados: Vec<Efeito> = efeitos.iter().filter(|e| e.ligado && Some(e.id) != sem).cloned().collect();
    if ligados.is_empty() {
        m.remove(&id);
        return None;
    }
    let igual = m.get(&id).is_some_and(|c| c.receita.len() == ligados.len() && c.receita.iter().zip(&ligados).all(|(a, b)| a.mesma_peca(b)));
    if igual {
        let c = m.get_mut(&id)?;
        c.receita = ligados;
        return Some(c);
    }
    m.insert(id, Cadeia::nova(ligados));
    m.get_mut(&id)
}

/// O volume do pedaço em `t`, com a subida e a descida.
fn envelope(p: &Pedaco, t: i64) -> f32 {
    let suave = |k: f32| (k.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin().powi(2);
    let (a, b) = (t - p.inicio, p.fim() - t);
    let mut g = 1.0;
    if a < p.sobe {
        g *= suave(a as f32 / p.sobe as f32);
    }
    if b < p.desce {
        g *= suave(b as f32 / p.desce as f32);
    }
    g
}

/// Os pedaços de uma faixa entre `t` e `t + saida.len()`, com os efeitos de cada um.
fn faixa_crua(acervo: &Acervo, cadeias: &mut HashMap<u64, Cadeia>, f: &Faixa, sem: Option<u64>, t: i64, saida: &mut [Quadro]) {
    saida.fill([0.0; 2]);
    let fim = t + saida.len() as i64;
    for p in f.pedacos.iter().filter(|p| p.fim() > t && p.inicio < fim) {
        let Ok(fonte) = acervo.fonte_de(p) else { continue };
        let (a, b) = (p.inicio.max(t), p.fim().min(fim));
        let mut som = vec![[0f32; 2]; (b - a) as usize];
        match cadeia(cadeias, p.id, &p.efeitos, sem) {
            Some(c) => c.tocar(a, &mut som, |de, b| ler_pedaco(&fonte, p, de, b)),
            None => ler_pedaco(&fonte, p, a, &mut som),
        }
        let g = ganho(p.ganho);
        for (i, (s, q)) in saida[(a - t) as usize..].iter_mut().zip(&som).enumerate() {
            let k = g * envelope(p, a + i as i64);
            s[0] += q[0] * k;
            s[1] += q[1] * k;
        }
    }
}

pub struct Mistura {
    acervo: Arc<Acervo>,
    /// As filas dos pedaços e as das faixas. Os números nunca se repetem entre eles.
    pedacos: HashMap<u64, Cadeia>,
    faixas: HashMap<u64, Cadeia>,
    /// O último volume de cada faixa, para ele mudar sem estalo.
    volumes: HashMap<u64, f32>,
    limite: Option<Box<dyn AudioEffect>>,
    limite_em: Option<i64>,
    pub t: i64,
    /// Repete entre estes dois pontos.
    pub volta: Option<(i64, i64)>,
    /// Um efeito que fica de fora, para ouvir como era antes dele.
    pub sem: Option<u64>,
    /// O volume máximo de cada lado no último bloco.
    pub picos: [f32; 2],
}

impl Mistura {
    /// `limitar`: segura o que passaria do máximo. Sem ele o som sai como foi somado, para medir.
    pub fn nova(acervo: Arc<Acervo>, t: i64, limitar: bool) -> Mistura {
        let limite = limitar.then(|| create_effect("limiter", crate::TAXA as f32, 2)).flatten().map(|mut l| {
            l.set_param("ceiling", -0.1);
            l.reset();
            l
        });
        Mistura { acervo, pedacos: HashMap::new(), faixas: HashMap::new(), volumes: HashMap::new(), limite, limite_em: None, t: t.max(0), volta: None, sem: None, picos: [0.0; 2] }
    }

    pub fn ir(&mut self, t: i64) {
        self.t = t.max(0);
        self.volumes.clear();
    }

    fn soma(&mut self, m: &Mesa, t: i64, saida: &mut [Quadro]) {
        saida.fill([0.0; 2]);
        let n = saida.len();
        for f in &m.faixas {
            let alvo = if m.toca(f) { ganho(f.ganho) } else { 0.0 };
            let antes = self.volumes.insert(f.id, alvo).unwrap_or(alvo);
            if alvo == 0.0 && antes == 0.0 {
                continue;
            }
            let mut som = vec![[0f32; 2]; n];
            let (acervo, pedacos, sem) = (&self.acervo, &mut self.pedacos, self.sem);
            match cadeia(&mut self.faixas, f.id, &f.efeitos, sem) {
                Some(c) => c.tocar(t, &mut som, |de, b| faixa_crua(acervo, pedacos, f, sem, de, b)),
                None => faixa_crua(acervo, pedacos, f, sem, t, &mut som),
            }
            for (i, (s, q)) in saida.iter_mut().zip(&som).enumerate() {
                let k = antes + (alvo - antes) * (i + 1) as f32 / n as f32;
                s[0] += q[0] * k;
                s[1] += q[1] * k;
            }
        }
    }

    fn parte(&mut self, m: &Mesa, saida: &mut [Quadro]) {
        let t = self.t;
        if let Some(mut l) = self.limite.take() {
            let atraso = l.latency() as i64;
            let mut passar = |b: &mut [Quadro]| {
                let mut c: [Vec<f32>; 2] = [0, 1].map(|c| b.iter().map(|q| q[c]).collect());
                let [e, d] = &mut c;
                l.process(&mut [e, d]);
                b.iter_mut().zip(e.iter().zip(d.iter())).for_each(|(q, (e, d))| *q = [*e, *d]);
            };
            if self.limite_em != Some(t) {
                let mut b = vec![[0f32; 2]; atraso as usize];
                self.soma(m, t, &mut b);
                passar(&mut b);
            }
            self.soma(m, t + atraso, saida);
            passar(saida);
            self.limite_em = Some(t + saida.len() as i64);
            self.limite = Some(l);
        } else {
            self.soma(m, t, saida);
        }
        self.t += saida.len() as i64;
    }

    /// O próximo bloco. Devolve quantos quadros têm som: zero no fim do projeto.
    pub fn bloco(&mut self, m: &Mesa, saida: &mut [Quadro]) -> usize {
        self.ate(m, m.duracao(), saida)
    }

    pub(crate) fn ate(&mut self, m: &Mesa, fim: i64, saida: &mut [Quadro]) -> usize {
        let mut feito = 0;
        while feito < saida.len() {
            let mut fim = fim;
            if let Some((de, ate)) = self.volta.filter(|v| v.1 - v.0 >= 480) {
                if self.t >= ate.min(fim) {
                    self.t = de;
                    if de >= fim {
                        break;
                    }
                }
                fim = fim.min(ate);
            }
            let n = (saida.len() - feito).min(BLOCO).min((fim - self.t).max(0) as usize);
            if n == 0 {
                break;
            }
            self.parte(m, &mut saida[feito..feito + n]);
            feito += n;
        }
        saida[feito..].fill([0.0; 2]);
        self.picos = saida.iter().fold([0.0; 2], |p, q| [p[0].max(q[0].abs()), p[1].max(q[1].abs())]);
        feito
    }

    /// Só os pedaços de uma faixa, sem os efeitos dela: para medir ruído e mostrar o espectro.
    pub(crate) fn so_faixa(&mut self, f: &Faixa, t: i64, saida: &mut [Quadro]) {
        faixa_crua(&self.acervo, &mut self.pedacos, f, self.sem, t, saida);
    }
}
