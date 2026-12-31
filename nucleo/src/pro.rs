//! O modo Pro da foto: os controles avançados, as máscaras e o pedido de cada ação.
//! Só fica guardado o que saiu do valor de fábrica, então projetos do modo simples continuam iguais.
use crate::ajustes::Ajustes;
use lightcraft_develop::{BrushStroke, DevelopSettings, LocalAdjustments, Mask, MaskComponent, MaskOp, MaskShape, SegMask, Treatment, Upright};
use lightcraft_geom::{Homography, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Valores = BTreeMap<String, f64>;

/// Um controle do modo Pro. Com `opcoes`, o valor é o número da opção; senão é uma régua.
#[derive(Clone, Copy, Debug)]
pub struct ControlePro {
    pub chave: &'static str,
    pub nome: &'static str,
    pub secao: &'static str,
    pub min: f64,
    pub max: f64,
    pub padrao: f64,
    /// O valor aparece dividido por isto: 10 mostra uma casa decimal.
    pub divide: f64,
    pub opcoes: &'static [&'static str],
}

const fn c(secao: &'static str, chave: &'static str, nome: &'static str, min: f64, max: f64, padrao: f64) -> ControlePro {
    ControlePro { chave, nome, secao, min, max, padrao, divide: 1.0, opcoes: &[] }
}

const fn o(secao: &'static str, chave: &'static str, nome: &'static str, opcoes: &'static [&'static str]) -> ControlePro {
    ControlePro { chave, nome, secao, min: 0.0, max: (opcoes.len() - 1) as f64, padrao: 0.0, divide: 1.0, opcoes }
}

const SIM: &[&str] = &["Desligado", "Ligado"];

/// As partes do modo Pro, na ordem da tela, e os controles do modo simples que entram em cada uma.
pub const SECOES: &[(&str, &[&str])] = &[
    ("Luz", &["exposicao", "contraste", "realces", "sombras", "brancos", "pretos"]),
    ("Cor", &["temperatura", "matiz", "vibracao", "saturacao"]),
    ("Curva", &[]),
    ("Misturador", &[]),
    ("Gradação", &[]),
    ("Detalhe", &["textura", "claridade", "nevoa", "nitidez", "ruido"]),
    ("Lente", &[]),
    ("Efeitos", &["vinheta", "grao"]),
    ("Filme", &[]),
    ("Desfoque", &[]),
];

pub const CORES_MISTURA: &[&str] = &["Vermelho", "Laranja", "Amarelo", "Verde", "Água", "Azul", "Roxo", "Magenta"];

pub const MOLDURAS: &[&str] = &["Nenhuma", "Branca", "Preta", "Colorida", "Filme", "Instantânea", "Arredondada", "Ingresso", "Recortes", "Galeria"];
pub const FORMATOS: &[(&str, Option<f64>)] = &[("Da foto", None), ("1:1", Some(1.0)), ("4:5", Some(0.8)), ("9:16", Some(9.0 / 16.0)), ("3:2", Some(1.5))];

pub const CONTROLES_PRO: &[ControlePro] = &[
    o("Cor", "pb", "Preto e branco", SIM),
    c("Curva", "par_realces", "Realces", -100.0, 100.0, 0.0),
    c("Curva", "par_claros", "Claros", -100.0, 100.0, 0.0),
    c("Curva", "par_escuros", "Escuros", -100.0, 100.0, 0.0),
    c("Curva", "par_sombras", "Sombras", -100.0, 100.0, 0.0),
    c("Curva", "div_1", "Divisão 1", 10.0, 40.0, 25.0),
    c("Curva", "div_2", "Divisão 2", 41.0, 60.0, 50.0),
    c("Curva", "div_3", "Divisão 3", 61.0, 90.0, 75.0),
    c("Misturador", "h_0", "Vermelho", -100.0, 100.0, 0.0),
    c("Misturador", "h_1", "Laranja", -100.0, 100.0, 0.0),
    c("Misturador", "h_2", "Amarelo", -100.0, 100.0, 0.0),
    c("Misturador", "h_3", "Verde", -100.0, 100.0, 0.0),
    c("Misturador", "h_4", "Água", -100.0, 100.0, 0.0),
    c("Misturador", "h_5", "Azul", -100.0, 100.0, 0.0),
    c("Misturador", "h_6", "Roxo", -100.0, 100.0, 0.0),
    c("Misturador", "h_7", "Magenta", -100.0, 100.0, 0.0),
    c("Misturador", "s_0", "Vermelho", -100.0, 100.0, 0.0),
    c("Misturador", "s_1", "Laranja", -100.0, 100.0, 0.0),
    c("Misturador", "s_2", "Amarelo", -100.0, 100.0, 0.0),
    c("Misturador", "s_3", "Verde", -100.0, 100.0, 0.0),
    c("Misturador", "s_4", "Água", -100.0, 100.0, 0.0),
    c("Misturador", "s_5", "Azul", -100.0, 100.0, 0.0),
    c("Misturador", "s_6", "Roxo", -100.0, 100.0, 0.0),
    c("Misturador", "s_7", "Magenta", -100.0, 100.0, 0.0),
    c("Misturador", "l_0", "Vermelho", -100.0, 100.0, 0.0),
    c("Misturador", "l_1", "Laranja", -100.0, 100.0, 0.0),
    c("Misturador", "l_2", "Amarelo", -100.0, 100.0, 0.0),
    c("Misturador", "l_3", "Verde", -100.0, 100.0, 0.0),
    c("Misturador", "l_4", "Água", -100.0, 100.0, 0.0),
    c("Misturador", "l_5", "Azul", -100.0, 100.0, 0.0),
    c("Misturador", "l_6", "Roxo", -100.0, 100.0, 0.0),
    c("Misturador", "l_7", "Magenta", -100.0, 100.0, 0.0),
    c("Gradação", "gs_h", "Matiz", 0.0, 359.0, 0.0),
    c("Gradação", "gs_s", "Saturação", 0.0, 100.0, 0.0),
    c("Gradação", "gs_l", "Luminância", -100.0, 100.0, 0.0),
    c("Gradação", "gm_h", "Matiz", 0.0, 359.0, 0.0),
    c("Gradação", "gm_s", "Saturação", 0.0, 100.0, 0.0),
    c("Gradação", "gm_l", "Luminância", -100.0, 100.0, 0.0),
    c("Gradação", "gr_h", "Matiz", 0.0, 359.0, 0.0),
    c("Gradação", "gr_s", "Saturação", 0.0, 100.0, 0.0),
    c("Gradação", "gr_l", "Luminância", -100.0, 100.0, 0.0),
    c("Gradação", "gg_h", "Matiz", 0.0, 359.0, 0.0),
    c("Gradação", "gg_s", "Saturação", 0.0, 100.0, 0.0),
    c("Gradação", "gg_l", "Luminância", -100.0, 100.0, 0.0),
    c("Gradação", "g_mistura", "Mistura", 0.0, 100.0, 50.0),
    c("Gradação", "g_equilibrio", "Equilíbrio", -100.0, 100.0, 0.0),
    ControlePro { divide: 10.0, ..c("Detalhe", "nit_raio", "Nitidez: raio", 5.0, 30.0, 10.0) },
    c("Detalhe", "nit_detalhe", "Nitidez: detalhe", 0.0, 100.0, 25.0),
    c("Detalhe", "nit_mascara", "Nitidez: só nas bordas", 0.0, 100.0, 0.0),
    c("Detalhe", "rui_detalhe", "Ruído: detalhe", 0.0, 100.0, 50.0),
    c("Detalhe", "rui_contraste", "Ruído: contraste", 0.0, 100.0, 0.0),
    c("Detalhe", "rui_cor", "Ruído de cor", 0.0, 100.0, 0.0),
    c("Detalhe", "rui_cor_detalhe", "Ruído de cor: detalhe", 0.0, 100.0, 50.0),
    o("Lente", "l_ca", "Tirar franja de cor das bordas", SIM),
    c("Lente", "l_distorcao", "Distorção", -100.0, 100.0, 0.0),
    c("Lente", "l_vinheta", "Cantos escuros", -100.0, 100.0, 0.0),
    c("Lente", "l_roxo", "Franja roxa", 0.0, 20.0, 0.0),
    c("Lente", "l_verde", "Franja verde", 0.0, 20.0, 0.0),
    c("Efeitos", "v_meio", "Vinheta: ponto médio", 0.0, 100.0, 50.0),
    c("Efeitos", "v_forma", "Vinheta: forma", -100.0, 100.0, 0.0),
    c("Efeitos", "v_suave", "Vinheta: suavidade", 0.0, 100.0, 50.0),
    c("Efeitos", "gr_tamanho", "Grão: tamanho", 0.0, 100.0, 25.0),
    c("Efeitos", "gr_aspero", "Grão: aspereza", 0.0, 100.0, 50.0),
    c("Efeitos", "o_franja", "Franja colorida", 0.0, 100.0, 0.0),
    c("Efeitos", "o_halo", "Halação", 0.0, 100.0, 0.0),
    c("Efeitos", "o_bloom", "Bloom", 0.0, 100.0, 0.0),
    c("Efeitos", "o_difusao", "Difusão", 0.0, 100.0, 0.0),
    c("Efeitos", "o_brilho", "Brilho suave", 0.0, 100.0, 0.0),
    c("Filme", "f_poeira", "Poeira", 0.0, 100.0, 0.0),
    c("Filme", "f_riscos", "Riscos", 0.0, 100.0, 0.0),
    c("Filme", "z_forca", "Vazamento de luz", 0.0, 100.0, 0.0),
    o("Filme", "z_forma", "Forma da luz", &["Borda", "Canto", "Prisma", "Reflexo", "Comprida"]),
    c("Filme", "z_angulo", "Ângulo da luz", 0.0, 359.0, 0.0),
    o("Filme", "z_mistura", "Mistura da luz", &["Tela", "Somar", "Luz suave"]),
    c("Desfoque", "t_forca", "Miniatura (tilt-shift)", 0.0, 100.0, 0.0),
    c("Desfoque", "t_linha", "Linha de foco", 0.0, 100.0, 50.0),
    c("Desfoque", "t_faixa", "Faixa em foco", 0.0, 100.0, 30.0),
    c("Desfoque", "t_angulo", "Ângulo da faixa", -90.0, 90.0, 0.0),
    c("Desfoque", "mov_forca", "Movimento", 0.0, 100.0, 0.0),
    c("Desfoque", "mov_angulo", "Ângulo do movimento", -90.0, 90.0, 0.0),
    o("Perspectiva", "p_auto", "Correção automática", &["Desligada", "Equilibrada", "Nível", "Vertical", "Completa"]),
    c("Perspectiva", "p_vertical", "Vertical", -100.0, 100.0, 0.0),
    c("Perspectiva", "p_horizontal", "Horizontal", -100.0, 100.0, 0.0),
    o("Moldura", "m_tipo", "Moldura", MOLDURAS),
    o("Moldura", "m_formato", "Formato", &["Da foto", "1:1", "4:5", "9:16", "3:2"]),
    c("Moldura", "m_largura", "Largura", 0.0, 20.0, 5.0),
    o("Moldura", "m_data", "Data na foto", SIM),
    // fora das listas da tela: têm botão próprio
    o("", "espelho_v", "Virar de cabeça para baixo", SIM),
    c("", "m_cor", "Cor da moldura", 0.0, 16_777_215.0, 15_788_258.0),
    c("", "acaso", "Sorteio", 0.0, 9999.0, 0.0),
];

/// O que só muda a cor de cada ponto, sem olhar os vizinhos: pode virar tabela para o vídeo.
pub(crate) fn so_cor(v: &Valores) -> Valores {
    let cor = |k: &str| CONTROLES_PRO.iter().any(|c| c.chave == k && matches!(c.secao, "Cor" | "Curva" | "Misturador" | "Gradação"));
    v.iter().filter(|(k, _)| cor(k)).map(|(k, v)| (k.clone(), *v)).collect()
}

pub(crate) fn ler(v: &Valores, lista: &[ControlePro], chave: &str) -> Option<f64> {
    lista.iter().find(|c| c.chave == chave).map(|c| v.get(chave).copied().unwrap_or(c.padrao))
}

pub(crate) fn gravar(m: &mut Valores, lista: &[ControlePro], chave: &str, v: f64) -> bool {
    let Some(c) = lista.iter().find(|c| c.chave == chave) else { return false };
    if !v.is_finite() {
        return false;
    }
    let v = v.clamp(c.min, c.max);
    if v == c.padrao { m.remove(chave) } else { m.insert(chave.into(), v) };
    true
}

// ---- máscaras ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoMascara {
    Pincel,
    Linear,
    Radial,
    Assunto,
    Ceu,
    Objeto,
    Pele,
    Cor,
    Luz,
    Fundo,
}

impl TipoMascara {
    pub const TODOS: [(TipoMascara, &'static str, &'static str); 10] = [
        (TipoMascara::Assunto, "assunto", "Assunto"),
        (TipoMascara::Ceu, "ceu", "Céu"),
        (TipoMascara::Fundo, "fundo", "Desfocar fundo"),
        (TipoMascara::Objeto, "objeto", "Objeto"),
        (TipoMascara::Pele, "pele", "Pele"),
        (TipoMascara::Pincel, "pincel", "Pincel"),
        (TipoMascara::Linear, "linear", "Linear"),
        (TipoMascara::Radial, "radial", "Radial"),
        (TipoMascara::Cor, "cor", "Cor"),
        (TipoMascara::Luz, "luz", "Luminância"),
    ];

    pub fn chave(self) -> &'static str {
        Self::TODOS.iter().find(|t| t.0 == self).map_or("", |t| t.1)
    }

    pub fn nome(self) -> &'static str {
        Self::TODOS.iter().find(|t| t.0 == self).map_or("", |t| t.2)
    }

    /// Sai de uma procura na foto, que demora um pouco.
    pub fn procura(self) -> bool {
        matches!(self, Self::Assunto | Self::Ceu | Self::Pele | Self::Fundo)
    }

    /// Se o controle de forma serve para esse tipo.
    pub fn usa(self, chave: &str) -> bool {
        match chave {
            "suave" => self == Self::Radial,
            "p_suave" | "p_fluxo" => self == Self::Pincel,
            "borda" | "esfuma" => self.procura() || self == Self::Objeto,
            "tolerancia" => self == Self::Cor,
            "de" | "ate" | "transicao" => self == Self::Luz,
            _ => true,
        }
    }
}

pub const COMBINAR: &[&str] = &["Própria", "Somar", "Subtrair", "Cruzar"];

/// Como a máscara escolhe os pixels.
pub const FORMA_MASCARA: &[ControlePro] = &[
    o("Forma", "combinar", "Juntar com a de cima", COMBINAR),
    o("Forma", "inverter", "Inverter", SIM),
    c("Forma", "p_suave", "Suavidade do pincel", 0.0, 100.0, 60.0),
    c("Forma", "p_fluxo", "Fluxo", 1.0, 100.0, 70.0),
    c("Forma", "suave", "Suavidade", 0.0, 100.0, 60.0),
    c("Forma", "tolerancia", "Tolerância", 0.0, 100.0, 40.0),
    c("Forma", "de", "De", 0.0, 100.0, 60.0),
    c("Forma", "ate", "Até", 0.0, 100.0, 100.0),
    c("Forma", "transicao", "Transição", 0.0, 100.0, 30.0),
    c("Forma", "borda", "Mover a borda", -100.0, 100.0, 0.0),
    c("Forma", "esfuma", "Esfumar a borda", 0.0, 100.0, 0.0),
    c("Forma", "refinar", "Seguir o contorno", 0.0, 100.0, 0.0),
    c("Forma", "forca", "Força", 0.0, 100.0, 100.0),
];

/// O que muda dentro da máscara.
pub const AJUSTES_MASCARA: &[ControlePro] = &[
    c("Ajustes", "exposicao", "Exposição", -100.0, 100.0, 0.0),
    c("Ajustes", "contraste", "Contraste", -100.0, 100.0, 0.0),
    c("Ajustes", "realces", "Realces", -100.0, 100.0, 0.0),
    c("Ajustes", "sombras", "Sombras", -100.0, 100.0, 0.0),
    c("Ajustes", "brancos", "Brancos", -100.0, 100.0, 0.0),
    c("Ajustes", "pretos", "Pretos", -100.0, 100.0, 0.0),
    c("Ajustes", "temperatura", "Temperatura", -100.0, 100.0, 0.0),
    c("Ajustes", "matiz", "Matiz", -100.0, 100.0, 0.0),
    c("Ajustes", "saturacao", "Saturação", -100.0, 100.0, 0.0),
    c("Ajustes", "textura", "Textura", -100.0, 100.0, 0.0),
    c("Ajustes", "claridade", "Claridade", -100.0, 100.0, 0.0),
    c("Ajustes", "nevoa", "Tirar névoa", -100.0, 100.0, 0.0),
    c("Ajustes", "nitidez", "Nitidez", -100.0, 100.0, 0.0),
    c("Ajustes", "ruido", "Reduzir ruído", 0.0, 100.0, 0.0),
    c("Ajustes", "desfoque", "Desfoque", 0.0, 100.0, 0.0),
];

/// Um traço do pincel de máscara. Pontos em frações da foto como veio da câmera; raio em fração do lado maior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traco {
    pub pontos: Vec<[f64; 2]>,
    pub raio: f64,
    pub suave: f64,
    pub fluxo: f64,
    pub apaga: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mascara {
    pub tipo: TipoMascara,
    pub visivel: bool,
    /// Forma e ajustes, só o que mudou. As chaves de ajuste levam "a_" na frente.
    #[serde(default)]
    pub valores: Valores,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracos: Vec<Traco>,
    /// Linear: começo (efeito cheio) e fim. Radial: centro e nada.
    #[serde(default)]
    pub pontos: [[f64; 2]; 2],
    /// Radial: os dois raios, em frações do lado maior, e o ângulo em graus.
    #[serde(default)]
    pub raios: [f64; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cores: Vec<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub achado: Option<SegMask>,
}

impl Mascara {
    pub fn nova(tipo: TipoMascara) -> Mascara {
        let mut valores = Valores::new();
        if tipo == TipoMascara::Fundo {
            valores.insert("a_desfoque".into(), 55.0);
        }
        Mascara { tipo, visivel: true, valores, tracos: Vec::new(), pontos: [[0.5, 0.2], [0.5, 0.6]], raios: [0.25, 0.25, 0.0], cores: Vec::new(), achado: None }
    }

    pub fn valor(&self, chave: &str) -> Option<f64> {
        match chave.strip_prefix("a_") {
            Some(k) => AJUSTES_MASCARA.iter().find(|c| c.chave == k).map(|c| self.valores.get(chave).copied().unwrap_or(c.padrao)),
            None => ler(&self.valores, FORMA_MASCARA, chave),
        }
    }

    pub fn definir(&mut self, chave: &str, v: f64) -> bool {
        let Some(k) = chave.strip_prefix("a_") else { return gravar(&mut self.valores, FORMA_MASCARA, chave, v) };
        let mut so = Valores::new();
        if !gravar(&mut so, AJUSTES_MASCARA, k, v) {
            return false;
        }
        match so.remove(k) {
            Some(v) => self.valores.insert(chave.into(), v),
            None => self.valores.remove(chave),
        };
        true
    }

    /// Se já escolhe alguma coisa: pincel sem traço, objeto sem volta e cor sem toque ainda não escolhem.
    pub fn cheia(&self) -> bool {
        match self.tipo {
            TipoMascara::Pincel => !self.tracos.is_empty(),
            TipoMascara::Cor => !self.cores.is_empty(),
            TipoMascara::Linear | TipoMascara::Radial | TipoMascara::Luz => true,
            _ => self.achado.is_some(),
        }
    }

    fn forma(&self) -> MaskShape {
        let v = |k| self.valor(k).unwrap_or(0.0);
        let p = |p: [f64; 2]| Point::new(p[0], p[1]);
        match self.tipo {
            TipoMascara::Pincel => MaskShape::Brush {
                strokes: self
                    .tracos
                    .iter()
                    .map(|t| BrushStroke {
                        points: t.pontos.iter().map(|q| p(*q)).collect(),
                        size: t.raio,
                        feather: t.suave,
                        flow: t.fluxo,
                        density: 100.0,
                        erase: t.apaga,
                        ..Default::default()
                    })
                    .collect(),
            },
            TipoMascara::Linear => MaskShape::Linear { start: p(self.pontos[0]), end: p(self.pontos[1]) },
            TipoMascara::Radial => {
                MaskShape::Radial { center: p(self.pontos[0]), rx: self.raios[0], ry: self.raios[1], angle: self.raios[2], feather: v("suave"), invert: false }
            }
            TipoMascara::Cor => MaskShape::ColorRange { samples: self.cores.clone(), refine: v("tolerancia") },
            TipoMascara::Luz => {
                // a tela fala em claridade de 0 a 100, como o olho vê; o motor, em pontos de luz
                let luz = |v: f64| if v <= 0.0 { -1.0 } else if v >= 100.0 { 2.0 } else { (((v / 100.0).powf(2.2) / 0.18).log2() + 8.0) / 12.0 };
                let (a, b) = (v("de").min(v("ate")), v("de").max(v("ate")));
                let f = v("transicao") / 100.0 * 0.25;
                MaskShape::LuminanceRange { lo: luz(a), hi: luz(b), lo_feather: f, hi_feather: f }
            }
            _ => {
                let borda = v("borda");
                let seg = match &self.achado {
                    Some(s) if borda != 0.0 => s.logits().map(|l| {
                        let l: Vec<f32> = abre(&l, s.side as usize, (borda.abs() / 100.0 * 8.0).ceil() as usize, borda > 0.0);
                        SegMask { rect: s.rect, ..SegMask::from_logits(s.side as usize, &l) }
                    }),
                    s => s.clone(),
                };
                MaskShape::Object { hint: Vec::new(), exclude: Vec::new(), seg, detail: Vec::new(), edge: v("esfuma") }
            }
        }
    }

    fn ajuste(&self) -> LocalAdjustments {
        let v = |k: &str| self.valores.get(k).copied().unwrap_or(0.0);
        LocalAdjustments {
            exposure: v("a_exposicao") * 0.03,
            contrast: v("a_contraste"),
            highlights: v("a_realces"),
            shadows: v("a_sombras"),
            whites: v("a_brancos"),
            blacks: v("a_pretos"),
            temp: v("a_temperatura"),
            tint: v("a_matiz"),
            saturation: v("a_saturacao"),
            texture: v("a_textura"),
            clarity: v("a_claridade"),
            dehaze: v("a_nevoa"),
            sharpness: v("a_nitidez"),
            noise: v("a_ruido"),
            lens_blur: v("a_desfoque"),
            amount: self.valor("forca").unwrap_or(100.0),
            ..Default::default()
        }
    }
}

/// Cresce (ou encolhe) a área: cada ponto pega o maior (ou menor) valor em volta.
pub(crate) fn abre(l: &[f32], lado: usize, raio: usize, cresce: bool) -> Vec<f32> {
    let passa = |v: &[f32]| -> Vec<f32> {
        let mut o = vec![0f32; v.len()];
        for y in 0..lado {
            let linha = &v[y * lado..(y + 1) * lado];
            for x in 0..lado {
                let j = linha[x.saturating_sub(raio)..(x + raio + 1).min(lado)].iter().copied();
                // sai deitada, para a segunda passada fazer a outra direção
                o[x * lado + y] = if cresce { j.fold(f32::MIN, f32::max) } else { j.fold(f32::MAX, f32::min) };
            }
        }
        o
    };
    passa(&passa(l))
}

/// O número da máscara do motor em que a máscara `i` entra: as que somam, subtraem ou cruzam vão com a de cima.
pub fn dona(m: &[Mascara], i: usize) -> usize {
    (0..=i).rev().find(|&k| k == 0 || m[k].valor("combinar") == Some(0.0)).unwrap_or(0)
}

/// Passa os controles avançados para o motor.
pub(crate) fn aplicar(a: &Ajustes, s: &mut DevelopSettings) {
    let v = |k: &str| ler(&a.pro, CONTROLES_PRO, k).unwrap_or(0.0);
    let grupo = |g: &str, i: usize| v(&format!("{g}_{i}"));
    let t = &mut s.curve;
    (t.highlights, t.lights, t.darks, t.shadows) = (v("par_realces"), v("par_claros"), v("par_escuros"), v("par_sombras"));
    (t.split_shadows, t.split_mid, t.split_highlights) = (v("div_1"), v("div_2"), v("div_3"));
    for (canal, c) in [&mut t.master, &mut t.red, &mut t.green, &mut t.blue].into_iter().zip(&a.curvas) {
        *canal = c.iter().map(|p| Point::new(p[0], p[1])).collect();
    }
    let x = &mut s.mixer;
    let bandas = [&mut x.red, &mut x.orange, &mut x.yellow, &mut x.green, &mut x.aqua, &mut x.blue, &mut x.purple, &mut x.magenta];
    for (i, b) in bandas.into_iter().enumerate() {
        (b.hue, b.sat, b.lum) = (grupo("h", i), grupo("s", i), grupo("l", i));
    }
    if v("pb") > 0.5 {
        s.treatment = Treatment::Bw;
        let b = &mut s.bw_mix;
        (b.red, b.orange, b.yellow, b.green) = (grupo("l", 0), grupo("l", 1), grupo("l", 2), grupo("l", 3));
        (b.aqua, b.blue, b.purple, b.magenta) = (grupo("l", 4), grupo("l", 5), grupo("l", 6), grupo("l", 7));
    }
    let g = &mut s.grading;
    for (r, k) in [(&mut g.shadows, "gs"), (&mut g.midtones, "gm"), (&mut g.highlights, "gr"), (&mut g.global, "gg")] {
        (r.hue, r.sat, r.lum) = (v(&format!("{k}_h")) % 360.0, v(&format!("{k}_s")), v(&format!("{k}_l")));
    }
    (g.blending, g.balance) = (v("g_mistura"), v("g_equilibrio"));
    let d = &mut s.detail;
    (d.sharpen_radius, d.sharpen_detail, d.sharpen_masking) = (v("nit_raio") / 10.0, v("nit_detalhe"), v("nit_mascara"));
    (d.nr_detail, d.nr_contrast, d.nr_color_detail) = (v("rui_detalhe"), v("rui_contraste"), v("rui_cor_detalhe"));
    d.nr_color = d.nr_color.max(v("rui_cor"));
    let l = &mut s.optics;
    l.remove_ca = v("l_ca") > 0.5;
    (l.distortion, l.vignetting) = (v("l_distorcao"), v("l_vinheta"));
    (l.defringe_purple_amount, l.defringe_green_amount) = (v("l_roxo"), v("l_verde"));
    (s.vignette.midpoint, s.vignette.roundness, s.vignette.feather) = (v("v_meio"), v("v_forma"), v("v_suave"));
    (s.grain.size, s.grain.roughness) = (v("gr_tamanho"), v("gr_aspero"));
    s.grain.seed = s.grain.seed.wrapping_add(v("acaso") as u32);
    s.crop.flip_v = v("espelho_v") > 0.5;
    let g = &mut s.geometry;
    (g.vertical, g.horizontal) = (v("p_vertical"), v("p_horizontal"));
    if let Some(h) = a.perspectiva {
        g.upright = modo_perspectiva(v("p_auto"));
        g.upright_transform = Some(h);
    }
    // a correção entorta as bordas: o corte fica só onde há foto
    g.constrain_crop = g.vertical != 0.0 || g.horizontal != 0.0 || a.perspectiva.is_some() || l.distortion != 0.0;

    s.masks.clear();
    for (i, m) in a.mascaras.iter().enumerate() {
        if !m.cheia() {
            continue;
        }
        let id = dona(&a.mascaras, i) as u32 + 1;
        let parte = MaskComponent {
            name: None,
            op: match m.valor("combinar").unwrap_or(0.0) as u8 {
                2 => MaskOp::Subtract,
                3 => MaskOp::Intersect,
                _ => MaskOp::Add,
            },
            // "desfocar fundo" guarda o assunto e age no resto
            invert: (m.valor("inverter") == Some(1.0)) != (m.tipo == TipoMascara::Fundo),
            shape: m.forma(),
        };
        let dona = &a.mascaras[id as usize - 1];
        match s.masks.iter_mut().find(|k| k.id == id) {
            Some(k) if m.visivel => k.components.push(parte),
            None if m.visivel || id as usize == i + 1 => s.masks.push(Mask {
                id,
                name: m.tipo.nome().into(),
                visible: dona.visivel,
                components: vec![parte],
                adjust: dona.ajuste(),
                refine: dona.valor("refinar").unwrap_or(0.0),
                ..Default::default()
            }),
            _ => {}
        }
    }
    s.masks.iter_mut().for_each(|m| lightcraft_pipeline::mask_space::turn(m, a.orientacao()));
}

pub(crate) fn modo_perspectiva(v: f64) -> Upright {
    match v as u8 {
        1 => Upright::Auto,
        2 => Upright::Level,
        3 => Upright::Vertical,
        4 => Upright::Full,
        _ => Upright::Off,
    }
}

pub type Perspectiva = Option<Homography>;

/// Um texto por cima da foto pronta. Posição do centro e tamanho em frações dela (o tamanho, do lado menor).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texto {
    pub texto: String,
    pub x: f64,
    pub y: f64,
    pub tamanho: f64,
    pub cor: u32,
    pub fonte: usize,
}

/// O que as telas pedem no modo Pro. Pontos de 0 a 1 na prévia sem moldura (os do texto, na prévia pronta).
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "faz", rename_all = "snake_case")]
pub enum Comando {
    MascaraNova { tipo: TipoMascara },
    MascaraEscolher { i: Option<usize> },
    MascaraTirar { i: usize },
    MascaraVer { i: usize },
    /// 0 só a foto, 1 em vermelho, 2 a máscara em preto e branco, 3 só o que ela pega.
    MascaraMostrar { modo: u8 },
    MascaraTraco { pontos: Vec<[f64; 2]>, raio: f64, apaga: bool },
    MascaraPega { i: usize, x: f64, y: f64 },
    MascaraVolta { pontos: Vec<[f64; 2]> },
    MascaraCor { x: f64, y: f64 },
    Curva { canal: usize, pontos: Vec<[f64; 2]> },
    Neutro { x: f64, y: f64 },
    Nivelar,
    Sortear,
    Modelo { i: usize },
    TextoNovo { texto: String },
    TextoMudar { i: usize, texto: Texto },
    TextoTirar { i: usize },
}

/// O que um preset leva para outra foto: tudo, menos o que só vale nesta (corte, giro, perspectiva, trechos
/// apagados e as máscaras pintadas à mão). As máscaras de assunto, céu, pele e fundo são procuradas de novo.
pub(crate) fn preset(a: &Ajustes) -> Ajustes {
    let mut p = Ajustes { giro: 0, espelho: false, proporcao: 0, corte: Default::default(), apagados: Vec::new(), perspectiva: None, ..a.clone() };
    p.pro.retain(|k, _| !matches!(k.as_str(), "p_auto" | "p_vertical" | "p_horizontal" | "espelho_v"));
    p.mascaras = Vec::new();
    for (i, m) in a.mascaras.iter().enumerate() {
        // a que soma ou subtrai sai junto com a dona
        let vai = |t: TipoMascara| !matches!(t, TipoMascara::Pincel | TipoMascara::Objeto);
        if vai(m.tipo) && vai(a.mascaras[dona(&a.mascaras, i)].tipo) {
            p.mascaras.push(Mascara { achado: None, ..m.clone() });
        }
    }
    p
}

/// Molduras prontas: nome, controles e textos.
pub const MODELOS: &[(&str, &[(&str, f64)])] = &[
    ("Limpa", &[("m_tipo", 1.0), ("m_formato", 2.0), ("m_largura", 6.0)]),
    ("Instantânea", &[("m_tipo", 5.0), ("m_largura", 6.0)]),
    ("Capa", &[]),
    ("Ingresso", &[("m_tipo", 7.0), ("m_formato", 4.0), ("m_largura", 6.0)]),
    ("Recortes", &[("m_tipo", 8.0), ("m_formato", 1.0), ("m_largura", 9.0)]),
    ("Filme", &[("m_tipo", 4.0), ("m_largura", 9.0), ("m_data", 1.0)]),
];
