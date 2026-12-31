//! A moldura, os textos e a data: a última coisa que entra na foto, depois dos ajustes.
use crate::Ajustes;
use crate::pro::{FORMATOS, Texto};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use lightcraft_raster::Rgba8;
use rayon::prelude::*;
use std::sync::LazyLock;

pub const FONTES: &[&str] = &["Inter", "Serifa", "Máquina"];

static LETRAS: LazyLock<Vec<FontRef<'static>>> = LazyLock::new(|| {
    [&include_bytes!("../fontes/Inter-SemiBold.ttf")[..], include_bytes!("../fontes/NotoSerif-Regular.ttf"), include_bytes!("../fontes/JetBrainsMono-Regular.ttf")]
        .into_iter()
        .filter_map(|b| FontRef::try_from_slice(b).ok())
        .collect()
});

/// Onde a foto fica dentro da imagem pronta. Tudo na mesma escala da foto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lugar {
    pub w: f64,
    pub h: f64,
    pub x: f64,
    pub y: f64,
    pub fw: f64,
    pub fh: f64,
}

struct Tipo {
    numero: u8,
    formato: Option<f64>,
    largura: f64,
}

fn tipo(a: &Ajustes) -> Tipo {
    let v = |k: &str| a.valor(k).unwrap_or(0.0);
    Tipo { numero: v("m_tipo") as u8, formato: FORMATOS.get(v("m_formato") as usize).and_then(|f| f.1), largura: v("m_largura") / 100.0 }
}

pub(crate) fn tem(a: &Ajustes) -> bool {
    ["m_tipo", "m_formato", "m_data"].iter().any(|k| a.pro.contains_key(*k)) || !a.textos.is_empty()
}

/// Para uma foto de `fw` × `fh`, o tamanho da imagem com moldura e o lugar da foto nela.
pub(crate) fn lugar(a: &Ajustes, fw: f64, fh: f64) -> Lugar {
    let t = tipo(a);
    let m = t.largura * fw.max(fh);
    // margens: esquerda, topo, direita, base
    let [e, c, d, b] = match t.numero {
        0 => [0.0; 4],
        // tiras com furos em cima e embaixo; de pé, dos lados
        4 if fw >= fh => [m * 0.3, m * 1.3, m * 0.3, m * 1.3],
        4 => [m * 1.3, m * 0.3, m * 1.3, m * 0.3],
        5 => [m, m, m, m * 3.6],
        7 => [m, m, m, m + fw.max(fh) * 0.13],
        9 => [m * 1.8; 4],
        _ => [m; 4],
    };
    let (mut w, mut h) = (fw + e + d, fh + c + b);
    let (mut x, mut y) = (e, c);
    // o formato aumenta a moldura, nunca corta a foto
    if let Some(r) = t.formato {
        let (nw, nh) = if w / h > r { (w, w / r) } else { (h * r, h) };
        x += (nw - w) / 2.0;
        y += (nh - h) / 2.0;
        (w, h) = (nw, nh);
    }
    Lugar { w, h, x, y, fw, fh }
}

/// Distância até um retângulo de cantos redondos: negativa por dentro.
fn arredondado(px: f32, py: f32, [x, y, w, h]: [f32; 4], r: f32) -> f32 {
    let (dx, dy) = ((px - x - w / 2.0).abs() - w / 2.0 + r, (py - y - h / 2.0).abs() - h / 2.0 + r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn mistura(p: &mut [u8; 4], cor: [f32; 3], k: f32) {
    let k = k.clamp(0.0, 1.0);
    (0..3).for_each(|i| p[i] = (p[i] as f32 + (cor[i] - p[i] as f32) * k + 0.5) as u8);
}

fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|v| v as f32)
}

/// Ruído suave de 0 a 1, para a borda de papel rasgado.
fn aspero(t: f32, s: u32) -> f32 {
    let h = |i: i32| {
        let mut x = (i as u32).wrapping_mul(0x9e37_79b9) ^ s.wrapping_mul(0x85eb_ca6b);
        x ^= x >> 13;
        x = x.wrapping_mul(0xc2b2_ae35);
        ((x ^ x >> 16) & 0xffff) as f32 / 65535.0
    };
    let (i, f) = (t.floor(), t - t.floor());
    h(i as i32) * (1.0 - f) + h(i as i32 + 1) * f
}

/// Põe a moldura, os textos e a data. `data` é a da foto, já escrita.
pub(crate) fn aplicar(foto: Rgba8, a: &Ajustes, data: Option<&str>) -> Rgba8 {
    if !tem(a) {
        return foto;
    }
    let t = tipo(a);
    let l = lugar(a, foto.width as f64, foto.height as f64);
    let (w, h) = ((l.w.round() as usize).max(1), (l.h.round() as usize).max(1));
    let (x0, y0) = ((l.x.round() as usize).min(w - foto.width.min(w)), (l.y.round() as usize).min(h - foto.height.min(h)));
    let mut img = if (w, h) == (foto.width, foto.height) {
        foto
    } else {
        let fundo = match t.numero {
            2 | 4 => 0x0C0C0C,
            3 | 7 | 8 => a.valor("m_cor").unwrap_or(0.0) as u32,
            9 => 0xF4F1EA,
            _ => 0xFFFFFF,
        };
        let f = rgb(fundo).map(|v| v as u8);
        let mut o = Rgba8 { width: w, height: h, data: vec![[f[0], f[1], f[2], 255]; w * h] };
        for (y, linha) in foto.data.chunks(foto.width).enumerate() {
            o.data[(y0 + y) * w + x0..][..foto.width].copy_from_slice(linha);
        }
        enfeitar(&mut o, &t, [x0 as f32, y0 as f32, foto.width as f32, foto.height as f32], rgb(fundo));
        o
    };
    if a.pro.contains_key("m_data")
        && let Some(d) = data
    {
        // a data laranja das câmeras de filme, no canto da foto
        let tam = l.fw.min(l.fh) as f32 * 0.038;
        let (tw, _) = medir(d, 2, tam);
        let c = [x0 as f32 + l.fw as f32 - tw / 2.0 - tam * 1.2, y0 as f32 + l.fh as f32 - tam * 1.6];
        escrever(&mut img, d, 2, tam, c, rgb(0xFF9A3C), 0.95, true);
    }
    for t in &a.textos {
        let (w, h) = (img.width as f32, img.height as f32);
        escrever(&mut img, &t.texto, t.fonte, t.tamanho as f32 * w.min(h), [t.x as f32 * w, t.y as f32 * h], rgb(t.cor), 1.0, false);
    }
    img
}

/// O desenho de cada moldura em volta da foto `f` (posição e tamanho em pixels).
fn enfeitar(o: &mut Rgba8, t: &Tipo, f: [f32; 4], fundo: [f32; 3]) {
    let (w, h) = (o.width as f32, o.height as f32);
    let maior = f[2].max(f[3]);
    let m = t.largura as f32 * maior;
    let largura = o.width;
    let deitada = f[2] >= f[3];
    let numero = t.numero;
    if !matches!(numero, 4..=9) {
        return;
    }
    o.data.par_chunks_mut(largura).enumerate().for_each(|(y, linha)| {
        let y = y as f32 + 0.5;
        for (x, p) in linha.iter_mut().enumerate() {
            let x = x as f32 + 0.5;
            let d = arredondado(x, y, f, 0.0);
            match numero {
                4 => {
                    // furos do filme ao longo da tira
                    let (ao_longo, ate) = if deitada { (x, (f[1] - y).max(y - f[1] - f[3])) } else { (y, (f[0] - x).max(x - f[0] - f[2])) };
                    let passo = m * 0.95;
                    if m > 2.0 && ate > 0.0 {
                        let u = ao_longo.rem_euclid(passo);
                        let k = if deitada { arredondado(u, ate, [passo * 0.27, m * 0.42, passo * 0.46, m * 0.56], m * 0.12) } else { arredondado(ate, u, [m * 0.42, passo * 0.27, m * 0.56, passo * 0.46], m * 0.12) };
                        mistura(p, [236.0, 232.0, 224.0], 0.5 - k);
                    }
                }
                5 => {
                    // papel com um sombreado leve na beira da foto
                    if d > 0.0 {
                        mistura(p, [252.0, 251.0, 247.0], 1.0);
                        mistura(p, [120.0, 116.0, 108.0], 0.28 * (1.0 - d / (maior * 0.004).max(1.0)));
                    }
                }
                6 => mistura(p, fundo, arredondado(x, y, f, f[2].min(f[3]) * 0.06) + 0.5),
                7 => {
                    let (r, corte) = (maior * 0.03, f[1] + f[3] + maior * 0.045);
                    mistura(p, fundo, arredondado(x, y, f, maior * 0.012) + 0.5);
                    // linha picotada, os dois recortes redondos e um código de barras
                    if (y - corte).abs() < maior * 0.0018 && (x / (maior * 0.012)).fract() < 0.55 && x > r * 1.6 && x < w - r * 1.6 {
                        mistura(p, [90.0, 84.0, 76.0], 0.8);
                    }
                    mistura(p, [24.0, 24.0, 24.0], r - (x.min(w - x)).hypot(y - corte) + 0.5);
                    let (bx, by) = (x - f[0], y - corte - maior * 0.028);
                    if by > 0.0 && by < maior * 0.045 && bx > 0.0 && bx < maior * 0.26 && aspero((bx / (maior * 0.0036)).floor(), 7) > 0.5 {
                        mistura(p, [40.0, 36.0, 32.0], 0.9);
                    }
                }
                8 => {
                    // papel rasgado em volta da foto e duas fitas adesivas
                    let ao_longo = if (x - f[0]).min(f[0] + f[2] - x) < (y - f[1]).min(f[1] + f[3] - y) { y } else { x };
                    let u = ao_longo / maior;
                    let rasgo = m * (0.22 + 0.24 * aspero(u * 42.0, 3) + 0.10 * aspero(u * 170.0, 5));
                    if d > 0.0 {
                        let sombra = 0.30 * (1.0 - (d - rasgo) / (m * 0.35)).clamp(0.0, 1.0);
                        mistura(p, [30.0, 26.0, 20.0], sombra);
                        mistura(p, [250.0, 248.0, 242.0], rasgo - d + 0.5);
                    }
                    for (cx, giro) in [(f[0] + f[2] * 0.14, -0.35f32), (f[0] + f[2] * 0.86, 0.3)] {
                        let (s, c) = giro.sin_cos();
                        let (dx, dy) = (x - cx, y - f[1]);
                        let k = arredondado(dx * c + dy * s, dy * c - dx * s, [-maior * 0.065, -maior * 0.017, maior * 0.13, maior * 0.034], 0.0);
                        mistura(p, [240.0, 226.0, 176.0], (0.5 - k).min(0.72));
                    }
                }
                _ => {
                    // passe-partout: chanfro na foto e a vara escura por fora
                    let fora = x.min(y).min(w - x).min(h - y);
                    let vara = m * 0.42;
                    if d > 0.0 && d < (maior * 0.003).max(1.0) {
                        mistura(p, [176.0, 170.0, 158.0], 1.0);
                    }
                    if fora < vara {
                        let luz = 38.0 + 26.0 * (1.0 - (fora / vara - 0.35).abs() * 1.6).max(0.0);
                        mistura(p, [luz, luz * 0.94, luz * 0.86], 1.0);
                    } else if fora < vara + maior * 0.006 {
                        mistura(p, [0.0, 0.0, 0.0], 0.22 * (1.0 - (fora - vara) / (maior * 0.006)));
                    }
                }
            }
        }
    });
}

fn letra(i: usize) -> Option<&'static FontRef<'static>> {
    LETRAS.get(i).or(LETRAS.first())
}

/// Largura e altura do texto; cada linha separada por quebra.
fn medir(texto: &str, fonte: usize, tam: f32) -> (f32, f32) {
    let Some(f) = letra(fonte) else { return (0.0, 0.0) };
    let f = f.as_scaled(PxScale::from(tam));
    let linha = |l: &str| {
        let mut antes = None;
        l.chars().map(|c| f.glyph_id(c)).fold(0.0, |s, g| s + f.h_advance(g) + antes.replace(g).map_or(0.0, |a| f.kern(a, g)))
    };
    (texto.lines().map(linha).fold(0.0, f32::max), texto.lines().count().max(1) as f32 * tam * 1.2)
}

/// Escreve com o meio do texto em `centro` (pixels).
#[allow(clippy::too_many_arguments)]
fn escrever(img: &mut Rgba8, texto: &str, fonte: usize, tam: f32, centro: [f32; 2], cor: [f32; 3], opaco: f32, brilho: bool) {
    let Some(f) = letra(fonte) else { return };
    if tam < 1.0 {
        return;
    }
    let s = f.as_scaled(PxScale::from(tam));
    let (_, alto) = medir(texto, fonte, tam);
    let (w, h) = (img.width as i32, img.height as i32);
    for (n, l) in texto.lines().enumerate() {
        let (lw, _) = medir(l, fonte, tam);
        let base = centro[1] - alto / 2.0 + n as f32 * tam * 1.2 + (tam * 1.2 + s.ascent() + s.descent()) / 2.0;
        let (mut x, mut antes) = (centro[0] - lw / 2.0, None);
        for c in l.chars() {
            let g = f.glyph_id(c);
            x += antes.replace(g).map_or(0.0, |a| s.kern(a, g));
            if let Some(d) = f.outline_glyph(g.with_scale_and_position(PxScale::from(tam), point(x, base))) {
                let b = d.px_bounds();
                d.draw(|px, py, k| {
                    let (px, py) = (b.min.x as i32 + px as i32, b.min.y as i32 + py as i32);
                    if px >= 0 && py >= 0 && px < w && py < h {
                        mistura(&mut img.data[(py * w + px) as usize], if brilho { cor.map(|v| (v * 1.05).min(255.0)) } else { cor }, k * opaco);
                    }
                });
            }
            x += s.h_advance(g);
        }
    }
}

/// Onde o texto cai na imagem pronta: meia largura e meia altura, em frações dela. Serve para a tela saber onde tocar.
pub(crate) fn caixa(t: &Texto, w: f64, h: f64) -> [f64; 2] {
    let (tw, th) = medir(&t.texto, t.fonte, 100.0);
    let k = t.tamanho * w.min(h) / 100.0;
    [tw as f64 * k / w / 2.0, th as f64 * k / h / 2.0]
}
