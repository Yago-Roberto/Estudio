//! O histograma e a forma de onda da prévia, já desenhados: as duas telas mostram a mesma imagem.
use crate::{Ajustes, Foto, Previa, Vista};

pub const ESCOPO: [usize; 2] = [256, 96];

/// O escopo da foto, sem contar a moldura nem os textos quando a prévia tem eles.
pub fn escopo_da_foto(foto: &Foto, a: &Ajustes, p: &Previa, vista: Vista, onda: bool) -> Previa {
    let enfeitada = !a.textos.is_empty() || ["m_tipo", "m_formato"].iter().any(|k| a.valor(k).is_some_and(|v| v != 0.0));
    if enfeitada && matches!(vista, Vista::Editada) {
        return escopo(&foto.previa(a, Vista::SemMoldura, 400, 400, true), onda);
    }
    escopo(p, onda)
}

/// `onda`: a forma de onda em vez do histograma. Fundo transparente; os riscos nas pontas avisam cor estourada.
pub fn escopo(p: &Previa, onda: bool) -> Previa {
    let [w, h] = ESCOPO;
    let mut soma = vec![[0f32; 3]; w * h];
    let passo = (p.pixels.len() / 400_000).max(1) | 1;
    let mut n = [[0f32; 256]; 3];
    let mut colunas = vec![[0f32; 3]; if onda { w * h } else { 0 }];
    for (i, q) in p.pixels.iter().enumerate().step_by(passo) {
        for c in 0..3 {
            n[c][q[c] as usize] += 1.0;
            if onda {
                let x = i % p.largura * w / p.largura;
                colunas[(h - 1 - q[c] as usize * h / 256) * w + x][c] += 1.0;
            }
        }
    }
    let total = (p.pixels.len() / passo).max(1) as f32;
    if onda {
        let k = w as f32 / total * 14.0;
        soma.iter_mut().zip(&colunas).for_each(|(s, c)| *s = c.map(|v| (v * k).min(1.0).sqrt()));
    } else {
        // uma cor lisa (céu, papel) faz uma coluna enorme que achataria o resto: as poucas mais altas podem passar do teto
        let mut altas: Vec<f32> = n.iter().flat_map(|c| &c[2..254]).copied().collect();
        altas.sort_by(|a, b| b.total_cmp(a));
        let teto = altas[12].max(altas[0] * 0.05).max(1.0);
        for c in 0..3 {
            for x in 0..w {
                let alto = (n[c][x] / teto).min(1.0).sqrt() * h as f32;
                for y in 0..h {
                    soma[(h - 1 - y) * w + x][c] = (alto - y as f32).clamp(0.0, 1.0) * 0.8;
                }
            }
        }
    }
    let mut pixels: Vec<[u8; 4]> = soma.iter().map(|s| { let a = s.iter().copied().fold(0.0, f32::max); let v = |i: usize| (s[i] * 205.0 + a * 40.0) as u8; [v(0), v(1), v(2), (a * 255.0) as u8] }).collect();
    // mais de um milésimo da foto sem detalhe em algum canal
    for (ponta, x0) in [(0, 0), (255, w - 4)] {
        let fora = [0, 1, 2].map(|c| n[c][ponta] > total / 1000.0);
        if fora.contains(&true) {
            let cor = fora.map(|f| if f { 255 } else { 70 });
            for y in 0..5 {
                for x in x0..x0 + 4 {
                    pixels[y * w + x] = [cor[0], cor[1], cor[2], 255];
                }
            }
        }
    }
    Previa { largura: w, altura: h, pixels, histograma: Default::default() }
}
