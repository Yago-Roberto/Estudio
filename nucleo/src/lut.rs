//! Os controles de luz e cor e o look virados em tabela: é assim que um vídeo recebe, quadro a quadro,
//! a mesma cor que o motor dá a uma foto.
use crate::ajustes::Grupo;
use crate::pro::so_cor;
use crate::{Ajustes, CONTROLES};
use lightcraft_codecs::{DecodeOptions, EncodeImage, EncodeMeta, decode, encode_png};
use lightcraft_pipeline::{self as motor, RenderRequest, SourceInfo};
use lightcraft_raster::Rgba8;

/// Cubo de `lado`³ cores de 8 bits; o vermelho varia mais depressa, depois o verde, depois o azul.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    pub lado: usize,
    pub cores: Vec<[u8; 3]>,
}

impl Lut {
    /// `None` quando a cor fica como veio. O que depende dos pixels vizinhos (nitidez, claridade, vinheta…) fica de fora.
    pub fn nova(a: &Ajustes, lado: usize) -> Option<Lut> {
        let mut soma = a.com_look();
        for c in CONTROLES.iter().filter(|c| c.grupo == Grupo::Detalhes) {
            soma.definir(c.chave, 0.0);
        }
        let limpo = Ajustes { look: 0, look_forca: 100.0, giro: 0, espelho: false, proporcao: 0, corte: Default::default(), apagados: Vec::new(), pro: so_cor(&soma.pro), perspectiva: None, mascaras: Vec::new(), textos: Vec::new(), ..soma };
        if limpo == Ajustes::default() {
            return None;
        }
        let lado = lado.clamp(2, 65);
        let v = |i: usize| (i * 255 / (lado - 1)) as u8;
        let img = Rgba8 {
            width: lado,
            height: lado * lado,
            data: (0..lado * lado).flat_map(|y| (0..lado).map(move |x| [v(x), v(y % lado), v(y / lado), 255])).collect(),
        };
        let png = encode_png(&EncodeImage::rgba8(&img), &EncodeMeta::default()).ok()?;
        let entrada = decode(&png, DecodeOptions::default()).ok()?.into_working();
        let info = SourceInfo::default();
        let r = motor::render(&entrada, &info, &limpo.para_motor(&info), &RenderRequest::exact(img.width, img.height));
        let cores = r.image.data.iter().map(|p| [p[0], p[1], p[2]]).collect();
        Some(Lut { lado, cores })
    }

    /// Aplica em pixels RGBA de 8 bits, com interpolação entre as cores da tabela.
    pub fn aplicar(&self, rgba: &mut [u8]) {
        use rayon::prelude::*;
        let n = self.lado;
        let eixo: Vec<(usize, f32)> = (0..256)
            .map(|i| {
                let p = i as f32 * (n - 1) as f32 / 255.0;
                let b = (p as usize).min(n - 2);
                (b, p - b as f32)
            })
            .collect();
        let cor: Vec<[f32; 3]> = self.cores.iter().map(|c| c.map(f32::from)).collect();
        rgba.par_chunks_mut(4 * 4096).for_each(|bloco| {
            for p in bloco.chunks_exact_mut(4) {
                let ((r, fr), (g, fg), (b, fb)) = (eixo[p[0] as usize], eixo[p[1] as usize], eixo[p[2] as usize]);
                let i = r + g * n + b * n * n;
                // tetraedros: quatro leituras por pixel, e os cinzas continuam cinzas
                let (vr, vg, vb) = (1, n, n * n);
                let mut e = [(fr, vr), (fg, vg), (fb, vb)];
                e.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
                let (a0, a1, a2, a3) = (cor[i], cor[i + e[0].1], cor[i + e[0].1 + e[1].1], cor[i + vr + vg + vb]);
                for k in 0..3 {
                    let v = a0[k] * (1.0 - e[0].0) + a1[k] * (e[0].0 - e[1].0) + a2[k] * (e[1].0 - e[2].0) + a3[k] * e[2].0;
                    p[k] = (v + 0.5) as u8;
                }
            }
        });
    }
}
