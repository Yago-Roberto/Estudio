//! Tira ruído a partir de uma amostra: o que não passa do nível do ruído, em cada frequência, é abaixado.
use craft_audio_dsp::{AudioEffect, ParamSpec, Unit};
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::collections::VecDeque;
use std::sync::Arc;

const N: usize = 2048;
const PASSO: usize = N / 4;
/// Quantas frequências a amostra tem.
pub const FAIXAS: usize = N / 2 + 1;

fn janela() -> Vec<f32> {
    (0..N).map(|i| (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).sqrt()).collect()
}

struct Canal {
    /// Os últimos N quadros que entraram.
    entrou: VecDeque<f32>,
    /// A soma das janelas que ainda vão sair.
    soma: Vec<f32>,
    pronto: VecDeque<f32>,
    ganhos: Vec<f32>,
    energia: Vec<f32>,
}

impl Canal {
    fn novo() -> Canal {
        // o atraso é de exatamente N quadros
        Canal { entrou: vec![0.0; N - PASSO].into(), soma: vec![0.0; N], pronto: vec![0.0; PASSO].into(), ganhos: vec![1.0; FAIXAS], energia: vec![0.0; FAIXAS] }
    }
}

pub struct Limpador {
    amostra: Vec<f32>,
    ida: Arc<dyn Fft<f32>>,
    volta: Arc<dyn Fft<f32>>,
    janela: Vec<f32>,
    canais: [Canal; 2],
    valores: [f32; 3],
    z: Vec<Complex32>,
    resto: Vec<Complex32>,
}

const CONTROLES: &[ParamSpec] = &[
    ParamSpec::new("reduction", "Reduction", 0.0, 40.0, 12.0, Unit::Decibels),
    ParamSpec::new("threshold", "Threshold", 0.0, 20.0, 6.0, Unit::Decibels),
    ParamSpec::new("smoothing", "Smoothing", 0.0, 100.0, 50.0, Unit::Percent),
];

impl Limpador {
    pub fn novo(amostra: Vec<f32>) -> Limpador {
        let mut p = FftPlanner::new();
        let (ida, volta) = (p.plan_fft_forward(N), p.plan_fft_inverse(N));
        let resto = vec![Complex32::default(); ida.get_inplace_scratch_len().max(volta.get_inplace_scratch_len())];
        Limpador { amostra, ida, volta, janela: janela(), canais: [Canal::novo(), Canal::novo()], valores: [12.0, 6.0, 50.0], z: vec![Complex32::default(); N], resto }
    }

    fn quadro(&mut self, c: usize) {
        let piso = 10f32.powf(-self.valores[0] / 20.0);
        let limite = 10f32.powf(self.valores[1] / 10.0);
        let volta = 0.6 - 0.57 * self.valores[2] / 100.0;
        let ca = &mut self.canais[c];
        for ((z, x), j) in self.z.iter_mut().zip(&ca.entrou).zip(&self.janela) {
            *z = Complex32::new(x * j, 0.0);
        }
        self.ida.process_with_scratch(&mut self.z, &mut self.resto);
        for k in 0..FAIXAS {
            let e = &mut ca.energia[k];
            *e = 0.5 * *e + 0.5 * self.z[k].norm_sqr();
            let alvo = if *e > self.amostra[k] * limite { 1.0 } else { piso };
            let g = &mut ca.ganhos[k];
            // abre depressa e fecha devagar
            *g += (alvo - *g) * if alvo > *g { 0.7 } else { volta };
        }
        for k in 0..FAIXAS {
            // média com os vizinhos, para não sobrar um assobio
            let g = 0.25 * ca.ganhos[k.saturating_sub(1)] + 0.5 * ca.ganhos[k] + 0.25 * ca.ganhos[(k + 1).min(FAIXAS - 1)];
            self.z[k] *= g;
            if k > 0 && k < N / 2 {
                self.z[N - k] = self.z[k].conj();
            }
        }
        self.volta.process_with_scratch(&mut self.z, &mut self.resto);
        // quatro janelas em cima umas das outras somam 2
        for ((s, z), j) in ca.soma.iter_mut().zip(&self.z).zip(&self.janela) {
            *s += z.re * j / (N as f32 * 2.0);
        }
        ca.pronto.extend(&ca.soma[..PASSO]);
        ca.soma.copy_within(PASSO.., 0);
        ca.soma[N - PASSO..].fill(0.0);
        ca.entrou.drain(..PASSO);
    }
}

impl AudioEffect for Limpador {
    fn id(&self) -> &'static str {
        "limpador"
    }
    fn params(&self) -> &'static [ParamSpec] {
        CONTROLES
    }
    fn set_param(&mut self, id: &str, value: f32) -> bool {
        let Some(i) = CONTROLES.iter().position(|c| c.id == id) else { return false };
        self.valores[i] = value.clamp(CONTROLES[i].min, CONTROLES[i].max);
        true
    }
    fn param(&self, id: &str) -> Option<f32> {
        CONTROLES.iter().position(|c| c.id == id).map(|i| self.valores[i])
    }
    fn reset(&mut self) {
        self.canais = [Canal::novo(), Canal::novo()];
    }
    fn latency(&self) -> usize {
        N
    }
    fn process(&mut self, channels: &mut [&mut [f32]]) {
        for (c, x) in channels.iter_mut().enumerate().take(2) {
            for v in x.iter_mut() {
                self.canais[c].entrou.push_back(if v.is_finite() { *v } else { 0.0 });
                if self.canais[c].entrou.len() == N {
                    self.quadro(c);
                }
                *v = self.canais[c].pronto.pop_front().unwrap_or(0.0);
            }
        }
    }
}

/// Mede o ruído de um trecho. Vazio se ele for curto demais.
pub fn medir(som: &[[f32; 2]]) -> Vec<f32> {
    if som.len() < N * 2 {
        return Vec::new();
    }
    let f = FftPlanner::new().plan_fft_forward(N);
    let j = janela();
    let mut soma = vec![0f32; FAIXAS];
    let mut vezes = 0.0;
    for b in som.windows(N).step_by(N / 2) {
        for c in 0..2 {
            let mut z: Vec<Complex32> = b.iter().zip(&j).map(|(x, j)| Complex32::new(x[c] * j, 0.0)).collect();
            f.process(&mut z);
            soma.iter_mut().zip(&z).for_each(|(s, z)| *s += z.norm_sqr());
            vezes += 1.0;
        }
    }
    soma.iter_mut().for_each(|s| *s /= vezes);
    soma
}

/// A força de cada frequência em `n` faixas de 20 Hz a 20 kHz, de 0 (−90 dB) a 1.
pub fn espectro(som: &[[f32; 2]], n: usize) -> Vec<f32> {
    let m = medir(som);
    if m.is_empty() {
        return vec![0.0; n];
    }
    let faixa = |i: usize| 20.0 * 1000f32.powf(i as f32 / n as f32) / crate::TAXA as f32 * N as f32;
    (0..n)
        .map(|i| {
            let (a, b) = (faixa(i), faixa(i + 1));
            let (a, b) = (a.floor() as usize, (b.ceil() as usize).clamp(a as usize + 1, FAIXAS));
            let e = m[a.min(FAIXAS - 1)..b.max(a + 1).min(FAIXAS)].iter().copied().fold(0f32, f32::max);
            // um tom no volume máximo dá N²/16 com esta janela
            ((10.0 * (e / (N * N) as f32 * 16.0).max(1e-12).log10() + 90.0) / 90.0).clamp(0.0, 1.0)
        })
        .collect()
}
