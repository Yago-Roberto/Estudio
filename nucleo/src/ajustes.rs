use crate::apagar::Apagado;
use crate::pro::{self, CONTROLES_PRO, Mascara, Perspectiva, Texto, Valores};
use lightcraft_develop::{DevelopSettings, WbMode};
use lightcraft_geom::{CropGeometry, Orientation, crop_fit_angle};
use lightcraft_pipeline::SourceInfo;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grupo {
    Luz,
    Cor,
    Detalhes,
}

/// Um controle deslizante. Todos vão até 100; os que não têm lado negativo começam em 0.
#[derive(Clone, Copy, Debug)]
pub struct Controle {
    pub chave: &'static str,
    pub nome: &'static str,
    pub grupo: Grupo,
    pub min: f64,
}

fn sem_curva(c: &[Vec<[f64; 2]>; 4]) -> bool {
    c.iter().all(Vec::is_empty)
}

macro_rules! controles {
    ($($campo:ident, $nome:literal, $grupo:ident, $min:literal;)*) => {
        /// Os ajustes de uma foto. A foto original nunca muda: isto é tudo o que fica guardado.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Ajustes {
            $(pub $campo: f64,)*
            pub look: usize,
            pub look_forca: f64,
            /// Quartos de volta no sentido do relógio.
            pub giro: u8,
            pub espelho: bool,
            pub proporcao: usize,
            pub corte: CropGeometry,
            pub apagados: Vec<Apagado>,
            /// Controles do modo Pro fora do valor de fábrica (veja [`CONTROLES_PRO`]).
            #[serde(skip_serializing_if = "Valores::is_empty")]
            pub pro: Valores,
            /// Pontos da curva de tom, de 0 a 1: geral, vermelho, verde e azul. Vazia é a reta.
            #[serde(skip_serializing_if = "sem_curva")]
            pub curvas: [Vec<[f64; 2]>; 4],
            /// A correção que a perspectiva automática achou nesta foto.
            #[serde(skip_serializing_if = "Option::is_none")]
            pub perspectiva: Perspectiva,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            pub mascaras: Vec<Mascara>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            pub textos: Vec<Texto>,
        }

        impl Default for Ajustes {
            fn default() -> Self {
                Self {
                    $($campo: 0.0,)*
                    look: 0, look_forca: 100.0, giro: 0, espelho: false, proporcao: 0,
                    corte: CropGeometry::default(), apagados: Vec::new(),
                    pro: Valores::new(), curvas: Default::default(), perspectiva: None, mascaras: Vec::new(), textos: Vec::new(),
                }
            }
        }

        pub const CONTROLES: &[Controle] = &[
            $(Controle { chave: stringify!($campo), nome: $nome, grupo: Grupo::$grupo, min: $min },)*
        ];

        impl Ajustes {
            pub fn valor(&self, chave: &str) -> Option<f64> {
                match chave {
                    $(stringify!($campo) => Some(self.$campo),)*
                    "look_forca" => Some(self.look_forca),
                    "angulo" => Some(self.corte.angle),
                    _ => pro::ler(&self.pro, CONTROLES_PRO, chave),
                }
            }

            /// Muda um controle e diz se ele existe. O ângulo passa por [`Self::endireitar`], que precisa do tamanho da foto.
            pub fn definir(&mut self, chave: &str, v: f64) -> bool {
                if !v.is_finite() {
                    return false;
                }
                match chave {
                    $(stringify!($campo) => self.$campo = v.clamp($min, 100.0),)*
                    "look_forca" => self.look_forca = v.clamp(0.0, 100.0),
                    _ => return pro::gravar(&mut self.pro, CONTROLES_PRO, chave, v),
                }
                true
            }
        }
    };
}

controles! {
    exposicao, "Exposição", Luz, -100.0;
    contraste, "Contraste", Luz, -100.0;
    realces, "Realces", Luz, -100.0;
    sombras, "Sombras", Luz, -100.0;
    brancos, "Brancos", Luz, -100.0;
    pretos, "Pretos", Luz, -100.0;
    temperatura, "Temperatura", Cor, -100.0;
    matiz, "Matiz", Cor, -100.0;
    saturacao, "Saturação", Cor, -100.0;
    vibracao, "Vibração", Cor, -100.0;
    textura, "Textura", Detalhes, -100.0;
    claridade, "Claridade", Detalhes, -100.0;
    nevoa, "Tirar névoa", Detalhes, -100.0;
    nitidez, "Nitidez", Detalhes, 0.0;
    ruido, "Reduzir ruído", Detalhes, 0.0;
    vinheta, "Vinheta", Detalhes, -100.0;
    grao, "Grão", Detalhes, 0.0;
}

/// Os looks: nome e quanto cada um soma aos controles com a força em 100.
pub const LOOKS: &[(&str, &[(&str, f64)])] = &[
    ("Original", &[]),
    ("Dourado", &[("temperatura", 22.0), ("contraste", 8.0), ("vibracao", 14.0), ("sombras", 12.0)]),
    ("Azul frio", &[("temperatura", -24.0), ("contraste", 10.0), ("saturacao", -8.0)]),
    ("Desbotado", &[("contraste", -28.0), ("pretos", 40.0), ("saturacao", -22.0), ("realces", -15.0)]),
    ("Vívido", &[("contraste", 18.0), ("vibracao", 38.0), ("saturacao", 8.0), ("claridade", 12.0)]),
    ("Cinema", &[("contraste", 14.0), ("realces", -30.0), ("saturacao", -16.0), ("temperatura", 8.0), ("matiz", -8.0), ("vinheta", -18.0)]),
    ("P&B", &[("saturacao", -100.0), ("contraste", 14.0)]),
    ("P&B forte", &[("saturacao", -100.0), ("contraste", 42.0), ("claridade", 25.0), ("grao", 22.0)]),
];

/// Proporções do corte: nome e largura/altura (`None`: a foto toda, com as alças soltas).
pub const PROPORCOES: &[(&str, Option<f64>)] = &[
    ("Livre", None),
    ("1:1", Some(1.0)),
    ("4:5", Some(4.0 / 5.0)),
    ("9:16", Some(9.0 / 16.0)),
    ("16:9", Some(16.0 / 9.0)),
    ("4:3", Some(4.0 / 3.0)),
    ("3:2", Some(3.0 / 2.0)),
];

impl Ajustes {
    pub(crate) fn com_look(&self) -> Ajustes {
        let mut a = self.clone();
        for (chave, soma) in LOOKS.get(self.look).map_or(&[][..], |l| l.1) {
            let v = a.valor(chave).unwrap_or(0.0) + soma * self.look_forca / 100.0;
            a.definir(chave, v);
        }
        a
    }

    fn de_cabeca(&self) -> bool {
        self.pro.contains_key("espelho_v")
    }

    pub fn orientacao(&self) -> Orientation {
        match self.giro % 4 {
            1 => Orientation::Rotate90,
            2 => Orientation::Rotate180,
            3 => Orientation::Rotate270,
            _ => Orientation::Normal,
        }
    }

    /// Tamanho da foto já girada, antes do corte.
    pub fn girada(&self, w: f64, h: f64) -> (f64, f64) {
        if self.giro % 2 == 1 { (h, w) } else { (w, h) }
    }

    pub fn girar(&mut self, w: f64, h: f64) {
        self.giro = (self.giro + 1) % 4;
        self.corte.angle = 0.0;
        self.definir_proporcao(self.proporcao, w, h);
    }

    /// O maior corte nessa proporção que cabe na foto, no ângulo atual.
    pub fn definir_proporcao(&mut self, i: usize, w: f64, h: f64) {
        let Some((_, aspecto)) = PROPORCOES.get(i) else { return };
        let (w, h) = self.girada(w, h);
        self.proporcao = i;
        self.corte = crop_fit_angle(w, h, self.corte.angle, *aspecto);
    }

    pub fn endireitar(&mut self, graus: f64, w: f64, h: f64) {
        if graus.is_finite() {
            let (w, h) = self.girada(w, h);
            self.corte = self.corte.with_angle(graus.clamp(-45.0, 45.0), w, h);
        }
    }

    /// Arrasta e aproxima a foto dentro do corte. `dx` e `dy` são frações do corte; `zoom` > 1 aproxima.
    pub fn mover_corte(&mut self, dx: f64, dy: f64, zoom: f64, w: f64, h: f64) {
        if !(dx.is_finite() && dy.is_finite() && zoom.is_finite() && zoom > 0.0) {
            return;
        }
        let (w, h) = self.girada(w, h);
        let r = self.corte.rect;
        let (rw, rh) = (r.width(), r.height());
        // o corte não passa da foto inteira nem fica menor que um vigésimo dela
        let maior = crop_fit_angle(w, h, self.corte.angle, Some(rw * w / (rh * h))).rect;
        let fator = (1.0 / zoom).clamp(0.05 / rw.min(rh), (maior.width() / rw).max(1.0));
        let (nw, nh) = (rw * fator, rh * fator);
        let cx = (r.x0 + r.x1) / 2.0 - dx * rw * if self.espelho { -1.0 } else { 1.0 };
        let cy = (r.y0 + r.y1) / 2.0 - dy * rh * if self.de_cabeca() { -1.0 } else { 1.0 };
        // com a foto reta, a borda para o corte sem encolher
        let (cx, cy) = if self.corte.angle == 0.0 {
            (cx.clamp(nw / 2.0, (1.0 - nw / 2.0).max(nw / 2.0)), cy.clamp(nh / 2.0, (1.0 - nh / 2.0).max(nh / 2.0)))
        } else {
            (cx, cy)
        };
        let mut novo = self.corte;
        novo.rect.x0 = cx - nw / 2.0;
        novo.rect.x1 = cx + nw / 2.0;
        novo.rect.y0 = cy - nh / 2.0;
        novo.rect.y1 = cy + nh / 2.0;
        if novo.is_within_image(w, h) {
            self.corte = novo;
        } else if zoom != 1.0 {
            self.corte = novo.constrained(w, h);
        }
    }

    /// Puxa as alças: o corte vira o pedaço `[esquerda, topo, direita, base]` (0 a 1) do corte de agora.
    pub fn puxar_corte(&mut self, p: [f64; 4]) {
        if p.iter().any(|v| !v.is_finite()) {
            return;
        }
        let [mut x0, mut y0, mut x1, mut y1] = p.map(|v| v.clamp(0.0, 1.0));
        if self.espelho {
            (x0, x1) = (1.0 - x1, 1.0 - x0);
        }
        if self.de_cabeca() {
            (y0, y1) = (1.0 - y1, 1.0 - y0);
        }
        let r = self.corte.rect;
        let (nw, nh) = ((x1 - x0) * r.width(), (y1 - y0) * r.height());
        if nw < 0.02 || nh < 0.02 {
            return;
        }
        let novo = &mut self.corte.rect;
        novo.x0 = r.x0 + x0 * r.width();
        novo.y0 = r.y0 + y0 * r.height();
        novo.x1 = novo.x0 + nw;
        novo.y1 = novo.y0 + nh;
    }

    pub(crate) fn para_motor(&self, info: &SourceInfo) -> DevelopSettings {
        let a = self.com_look();
        let mut s = DevelopSettings::default();
        s.light.exposure = a.exposicao * 0.03;
        s.light.contrast = a.contraste;
        s.light.highlights = a.realces;
        s.light.shadows = a.sombras;
        s.light.whites = a.brancos;
        s.light.blacks = a.pretos;
        if a.temperatura != 0.0 || a.matiz != 0.0 {
            // 100 dobra a temperatura de cor da foto, -100 corta pela metade
            s.wb.mode = WbMode::Custom;
            s.wb.temp = (info.as_shot_temp * 2f64.powf(a.temperatura / 100.0)).clamp(2000.0, 50000.0);
            s.wb.tint = (info.as_shot_tint + a.matiz * 0.6).clamp(-150.0, 150.0);
        }
        s.color.saturation = a.saturacao;
        s.color.vibrance = a.vibracao;
        s.effects.texture = a.textura;
        s.effects.clarity = a.claridade;
        s.effects.dehaze = a.nevoa;
        if a.nitidez > 0.0 {
            s.detail.sharpen_amount = a.nitidez * 1.2;
        }
        if a.ruido > 0.0 {
            s.detail.nr_luminance = a.ruido;
            s.detail.nr_color = s.detail.nr_color.max(a.ruido * 0.6);
        }
        s.vignette.amount = a.vinheta;
        s.grain.amount = a.grao;
        s.orientation = self.orientacao();
        s.crop.geometry = self.corte;
        s.crop.flip_h = self.espelho;
        pro::aplicar(self, &mut s);
        s
    }
}
