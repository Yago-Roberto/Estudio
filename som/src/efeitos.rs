//! Os efeitos que a tela oferece, com nomes e limites em português, por cima dos do craft-audio-dsp.
use crate::TAXA;
use crate::limpador::{FAIXAS, Limpador};
use craft_audio_dsp::{AudioEffect, create_effect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoEfeito {
    Ruido,
    Estalos,
    Zumbido,
    Compressor,
    Equalizador,
    Sala,
    Eco,
    Tom,
}

pub struct ControleSom {
    pub chave: &'static str,
    pub nome: &'static str,
    pub min: f32,
    pub max: f32,
    pub padrao: f32,
    pub unidade: &'static str,
    /// O menor passo que faz sentido mostrar.
    pub passo: f32,
}

const fn c(chave: &'static str, nome: &'static str, min: f32, max: f32, padrao: f32, unidade: &'static str, passo: f32) -> ControleSom {
    ControleSom { chave, nome, min, max, padrao, unidade, passo }
}

/// Quantos pontos o equalizador tem para arrastar.
pub const PONTOS: usize = 5;
/// Frequência de fábrica de cada ponto.
const LUGARES: [f32; PONTOS] = [80.0, 250.0, 1000.0, 3000.0, 9000.0];
/// A banda do motor que faz cada ponto: graves, três no meio e agudos.
const BANDAS: [usize; PONTOS] = [2, 3, 4, 5, 7];

pub const EQUALIZADOR: &[ControleSom] = &[
    c("f1", "Frequência 1", 20.0, 20_000.0, LUGARES[0], "Hz", 1.0),
    c("f2", "Frequência 2", 20.0, 20_000.0, LUGARES[1], "Hz", 1.0),
    c("f3", "Frequência 3", 20.0, 20_000.0, LUGARES[2], "Hz", 1.0),
    c("f4", "Frequência 4", 20.0, 20_000.0, LUGARES[3], "Hz", 1.0),
    c("f5", "Frequência 5", 20.0, 20_000.0, LUGARES[4], "Hz", 1.0),
    c("g1", "Ganho 1", -12.0, 12.0, 0.0, "dB", 0.5),
    c("g2", "Ganho 2", -12.0, 12.0, 0.0, "dB", 0.5),
    c("g3", "Ganho 3", -12.0, 12.0, 0.0, "dB", 0.5),
    c("g4", "Ganho 4", -12.0, 12.0, 0.0, "dB", 0.5),
    c("g5", "Ganho 5", -12.0, 12.0, 0.0, "dB", 0.5),
    c("l1", "Largura 1", 0.3, 5.0, 1.0, "", 0.1),
    c("l2", "Largura 2", 0.3, 5.0, 1.0, "", 0.1),
    c("l3", "Largura 3", 0.3, 5.0, 1.0, "", 0.1),
    c("l4", "Largura 4", 0.3, 5.0, 1.0, "", 0.1),
    c("l5", "Largura 5", 0.3, 5.0, 1.0, "", 0.1),
    c("corte", "Tirar graves abaixo de", 20.0, 400.0, 20.0, "Hz", 5.0),
    c("teto", "Tirar agudos acima de", 2000.0, 20_000.0, 20_000.0, "Hz", 100.0),
];

/// Curvas prontas do equalizador: só o que sai do valor de fábrica.
pub const CURVAS: &[(&str, &[(&str, f32)])] = &[
    ("Plano", &[]),
    ("Voz clara", &[("corte", 75.0), ("g2", -2.5), ("g4", 4.5), ("l4", 0.8), ("g5", 2.0)]),
    ("Graves", &[("g1", 6.0), ("f1", 100.0), ("g2", 1.5)]),
    ("Telefone", &[("corte", 300.0), ("teto", 3400.0), ("g3", 3.0)]),
];

impl TipoEfeito {
    pub const TODOS: [TipoEfeito; 8] =
        [TipoEfeito::Ruido, TipoEfeito::Estalos, TipoEfeito::Zumbido, TipoEfeito::Compressor, TipoEfeito::Equalizador, TipoEfeito::Sala, TipoEfeito::Eco, TipoEfeito::Tom];

    pub fn chave(self) -> &'static str {
        match self {
            TipoEfeito::Ruido => "ruido",
            TipoEfeito::Estalos => "estalos",
            TipoEfeito::Zumbido => "zumbido",
            TipoEfeito::Compressor => "compressor",
            TipoEfeito::Equalizador => "equalizador",
            TipoEfeito::Sala => "sala",
            TipoEfeito::Eco => "eco",
            TipoEfeito::Tom => "tom",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            TipoEfeito::Ruido => "Tirar ruído",
            TipoEfeito::Estalos => "Tirar estalos",
            TipoEfeito::Zumbido => "Tirar zumbido",
            TipoEfeito::Compressor => "Compressor",
            TipoEfeito::Equalizador => "Equalizador",
            TipoEfeito::Sala => "Reverb",
            TipoEfeito::Eco => "Eco",
            TipoEfeito::Tom => "Tom",
        }
    }

    pub fn controles(self) -> &'static [ControleSom] {
        match self {
            TipoEfeito::Ruido => const { &[c("quanto", "Quanto tirar", 0.0, 40.0, 12.0, "dB", 1.0), c("sensibilidade", "Sensibilidade", 0.0, 20.0, 6.0, "", 1.0), c("suavizar", "Suavizar", 0.0, 100.0, 50.0, "%", 1.0)] },
            TipoEfeito::Estalos => const { &[c("sensibilidade", "Sensibilidade", 1.0, 100.0, 70.0, "%", 1.0)] },
            // no Brasil a rede é de 60 Hz
            TipoEfeito::Zumbido => const { &[c("rede", "Rede elétrica de 50 Hz", 0.0, 1.0, 0.0, "", 1.0), c("quanto", "Quanto tirar", 0.0, 100.0, 100.0, "%", 1.0)] },
            TipoEfeito::Compressor => const { &[c("limite", "Age acima de", -60.0, 0.0, -20.0, "dB", 1.0), c("forca", "Força", 1.0, 20.0, 3.0, "para 1", 0.5), c("ganho", "Volume depois", 0.0, 24.0, 4.0, "dB", 0.5)] },
            TipoEfeito::Equalizador => EQUALIZADOR,
            TipoEfeito::Sala => const { &[c("mistura", "Quantidade", 0.0, 100.0, 25.0, "%", 1.0), c("duracao", "Duração", 0.2, 10.0, 1.8, "s", 0.1), c("tamanho", "Tamanho da sala", 0.0, 100.0, 50.0, "%", 1.0)] },
            TipoEfeito::Eco => const { &[c("mistura", "Quantidade", 0.0, 100.0, 30.0, "%", 1.0), c("intervalo", "Intervalo", 40.0, 1500.0, 300.0, "ms", 10.0), c("repete", "Repetição", 0.0, 90.0, 30.0, "%", 1.0)] },
            TipoEfeito::Tom => const { &[c("semitons", "Semitons", -12.0, 12.0, 0.0, "", 1.0)] },
        }
    }
}

/// Um efeito numa faixa ou num pedaço. Desligado, guarda os valores.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Efeito {
    pub id: u64,
    pub tipo: TipoEfeito,
    pub ligado: bool,
    /// Só o que saiu do valor de fábrica.
    #[serde(default)]
    pub valores: BTreeMap<String, f32>,
    /// Quanto ruído há em cada frequência, medido num trecho sem voz.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amostra: Vec<f32>,
}

impl Efeito {
    pub fn novo(id: u64, tipo: TipoEfeito) -> Efeito {
        Efeito { id, tipo, ligado: true, valores: BTreeMap::new(), amostra: Vec::new() }
    }

    pub fn valor(&self, chave: &str) -> f32 {
        self.valores.get(chave).copied().unwrap_or_else(|| self.tipo.controles().iter().find(|c| c.chave == chave).map_or(0.0, |c| c.padrao))
    }

    pub fn definir(&mut self, chave: &str, v: f32) {
        let Some(c) = self.tipo.controles().iter().find(|c| c.chave == chave) else { return };
        let v = if v.is_finite() { v.clamp(c.min, c.max) } else { c.padrao };
        if v == c.padrao { self.valores.remove(chave) } else { self.valores.insert(chave.into(), v) };
    }

    /// O nome da curva pronta em uso, no equalizador.
    pub fn curva_pronta(&self) -> Option<usize> {
        (0..CURVAS.len()).find(|i| Self::valores_da_curva(*i).iter().all(|(k, v)| self.valor(k) == *v))
    }

    /// Os valores que levam a uma curva pronta, com os de fábrica no resto.
    pub fn valores_da_curva(i: usize) -> BTreeMap<String, f32> {
        let v = CURVAS.get(i).map_or(&[][..], |c| c.1);
        EQUALIZADOR.iter().map(|c| (c.chave.to_string(), v.iter().find(|x| x.0 == c.chave).map_or(c.padrao, |x| x.1))).collect()
    }

    pub(crate) fn conferir(&mut self) {
        for (k, v) in std::mem::take(&mut self.valores) {
            self.definir(&k, v);
        }
        if self.amostra.len() != FAIXAS || self.amostra.iter().any(|v| !v.is_finite() || *v < 0.0) {
            self.amostra.clear();
        }
    }

    /// O efeito soa igual depois de trocar os valores ao vivo, sem montar de novo.
    pub(crate) fn mesma_peca(&self, o: &Efeito) -> bool {
        self.id == o.id && self.tipo == o.tipo && self.amostra == o.amostra
    }

    pub(crate) fn montar(&self) -> Option<Box<dyn AudioEffect>> {
        let nome = match self.tipo {
            TipoEfeito::Ruido if !self.amostra.is_empty() => {
                let mut l: Box<dyn AudioEffect> = Box::new(Limpador::novo(self.amostra.clone()));
                self.ajustar(l.as_mut());
                l.reset();
                return Some(l);
            }
            TipoEfeito::Ruido => "denoise",
            TipoEfeito::Estalos => "click_remover",
            TipoEfeito::Zumbido => "dehum",
            TipoEfeito::Compressor => "compressor",
            TipoEfeito::Equalizador => "parametric_eq",
            TipoEfeito::Sala => "reverb",
            TipoEfeito::Eco => "delay",
            TipoEfeito::Tom => "pitch_shifter",
        };
        let mut e = create_effect(nome, TAXA as f32, 2)?;
        self.ajustar(e.as_mut());
        // os valores suaves começam já no lugar
        e.reset();
        Some(e)
    }

    /// Passa os valores para o motor. Chamado a cada bloco: só mexe no que mudou.
    pub(crate) fn ajustar(&self, e: &mut dyn AudioEffect) {
        let mut p = |k: &str, v: f32| {
            if e.param(k) != Some(v) {
                e.set_param(k, v);
            }
        };
        let v = |k: &str| self.valor(k);
        match self.tipo {
            TipoEfeito::Ruido => {
                p("reduction", v("quanto"));
                p("threshold", v("sensibilidade"));
                p("smoothing", v("suavizar"));
            }
            TipoEfeito::Estalos => p("threshold", 101.0 - v("sensibilidade")),
            TipoEfeito::Zumbido => {
                p("frequency", if v("rede") >= 0.5 { 0.0 } else { 1.0 });
                p("amount", v("quanto"));
            }
            TipoEfeito::Compressor => {
                p("threshold", v("limite"));
                p("ratio", v("forca"));
                p("makeup", v("ganho"));
            }
            TipoEfeito::Equalizador => {
                for (i, b) in BANDAS.into_iter().enumerate() {
                    let i = i + 1;
                    p(&format!("b{b}.freq"), v(&format!("f{i}")));
                    p(&format!("b{b}.gain"), v(&format!("g{i}")));
                    p(&format!("b{b}.q"), v(&format!("l{i}")));
                }
                p("b1.on", (v("corte") > 20.0) as u8 as f32);
                p("b1.freq", v("corte"));
                p("b6.on", 0.0);
                p("b8.on", (v("teto") < 20_000.0) as u8 as f32);
                p("b8.freq", v("teto"));
            }
            TipoEfeito::Sala => {
                p("mix", v("mistura"));
                p("decay", v("duracao"));
                p("size", v("tamanho"));
            }
            TipoEfeito::Eco => {
                p("mix", v("mistura"));
                p("time", v("intervalo"));
                p("feedback", v("repete"));
            }
            TipoEfeito::Tom => p("semitones", v("semitons")),
        }
    }

    /// Quantos quadros o efeito precisa ouvir antes, ao começar no meio do som.
    pub(crate) fn preparo(&self) -> usize {
        match self.tipo {
            TipoEfeito::Sala | TipoEfeito::Eco | TipoEfeito::Ruido => TAXA as usize * 3 / 2,
            _ => TAXA as usize / 5,
        }
    }

    /// A curva do equalizador em decibéis, em `n` pontos de 20 Hz a 20 kHz, na escala do gráfico.
    pub fn curva(&self, n: usize) -> Vec<f32> {
        let Some(e) = self.montar() else { return vec![0.0; n] };
        (0..n).map(|i| e.response_db(20.0 * 1000f64.powf(i as f64 / (n.max(2) - 1) as f64)).unwrap_or(0.0) as f32).collect()
    }
}
