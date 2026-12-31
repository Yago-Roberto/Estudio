//! Preenche o que foi apagado com textura da própria foto.
//!
//! Para cada ponto do buraco procuramos o lugar da foto com a vizinhança mais parecida (PatchMatch,
//! Barnes et al. 2009, do grosso ao fino) e copiamos de lá. Cada cópia pode clarear ou escurecer um
//! pouco, para acompanhar o degradê de um céu sem deixar emenda.
//! O que fica guardado é o mapa "copie dali", feito na cópia da tela: a foto cheia usa o mesmo mapa,
//! então o arquivo exportado mostra o mesmo remendo, com a nitidez original.
use crate::apagar::Apagado;
use lightcraft_raster::Rgb32f;
use rayon::prelude::*;

/// Meia largura do retalho comparado (7 × 7).
const R: i32 = 3;
/// Quanto uma cópia pode clarear ou escurecer (de 0 a 1), e o quanto isso pesa contra ela.
const MAX_LUZ: f32 = 0.05;
const PESO_LUZ: f32 = 0.15;
/// Quanto pesa copiar de longe. Mudar de altura custa mais: horizonte, mata e chão ficam cada um na sua faixa.
const PESO_LONGE: [f32; 2] = [0.006, 0.25];
/// Buraco máximo na conta; maior que isso, o mapa é feito numa cópia menor.
const MAX_BURACO: f64 = 36_000.0;

type Cor = [f32; 3];

/// Grade de cores do pedaço de foto em volta do buraco.
#[derive(Clone)]
struct Grade<T> {
    w: usize,
    h: usize,
    d: Vec<T>,
}

impl<T: Copy + Send + Sync> Grade<T> {
    fn de(w: usize, h: usize, f: impl Fn(usize, usize) -> T + Sync) -> Self {
        let d = (0..w * h).into_par_iter().map(|i| f(i % w, i / w)).collect();
        Grade { w, h, d }
    }
    fn em(&self, x: i32, y: i32) -> T {
        self.d[y.clamp(0, self.h as i32 - 1) as usize * self.w + x.clamp(0, self.w as i32 - 1) as usize]
    }
}

impl Grade<Cor> {
    fn suave(&self, x: f32, y: f32) -> Cor {
        let (x, y) = (x.clamp(0.0, self.w as f32 - 1.0), y.clamp(0.0, self.h as f32 - 1.0));
        let (i, j) = (x as i32, y as i32);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (a, b, c, d) = (self.em(i, j), self.em(i + 1, j), self.em(i, j + 1), self.em(i + 1, j + 1));
        [0, 1, 2].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }
}

pub(crate) struct Remendo {
    /// Canto e tamanho do pedaço, em fração da foto.
    x0: f64,
    y0: f64,
    larg: f64,
    alt: f64,
    copia: Copia,
}

enum Copia {
    /// De onde copiar, em passos da grade, e a correção de luz de cada ponto.
    Mapa(Grade<[i16; 2]>, Grade<Cor>),
    /// Não havia de onde copiar: só a emenda lisa entre as bordas.
    Lisa(Grade<Cor>),
}

fn codifica(p: Cor) -> Cor {
    p.map(|v| v.max(0.0).powf(1.0 / 2.2))
}
fn decodifica(p: Cor) -> Cor {
    p.map(|v| v.max(0.0).powf(2.2))
}

/// Distância até o traço, em raios: menor que 1 é dentro.
fn distancia(pontos: &[[f32; 2]], raio: f32, x: f32, y: f32) -> f32 {
    pontos.iter().map(|p| (p[0] - x).powi(2) + (p[1] - y).powi(2)).fold(f32::MAX, f32::min).sqrt() / raio
}

/// A borda do traço some aos poucos entre 1 e este tanto de raios (e o buraco vai até aqui).
fn borda(raio_px: f64) -> f32 {
    1.0 + (2.0 / raio_px).clamp(0.12, 0.6) as f32
}

/// Campo com a distância ao traço para cada ponto do pedaço, calculado por faixas para não comparar tudo com tudo.
fn campo(a: &Apagado, w: f64, h: f64, x0: f64, y0: f64, gw: usize, gh: usize, limite: f32) -> Vec<f32> {
    let raio = (a.raio * w.max(h)) as f32;
    let pts: Vec<[f32; 2]> = a.pontos.iter().map(|p| [(p[0] * w - x0) as f32, (p[1] * h - y0) as f32]).collect();
    let mut d = vec![f32::MAX; gw * gh];
    d.par_chunks_mut(gw).enumerate().for_each(|(y, linha)| {
        let yf = y as f32 + 0.5;
        let perto: Vec<[f32; 2]> = pts.iter().copied().filter(|p| (p[1] - yf).abs() <= raio * limite).collect();
        let Some((e, f)) = perto.iter().map(|p| p[0]).fold(None, |m: Option<(f32, f32)>, v| Some(m.map_or((v, v), |(a, b)| (a.min(v), b.max(v))))) else { return };
        let (e, f) = ((e - raio * limite).max(0.0) as usize, ((f + raio * limite).ceil().max(0.0) as usize).min(gw));
        for x in e..f {
            linha[x] = distancia(&perto, raio, x as f32 + 0.5, yf);
        }
    });
    d
}

impl Remendo {
    pub(crate) fn novo(img: &Rgb32f, a: &Apagado) -> Option<Remendo> {
        let (w, h) = (img.width as f64, img.height as f64);
        let maior = w.max(h);
        let raio = a.raio * maior;
        let lim = borda(raio) as f64;
        let ext = |c: usize, t: f64| a.pontos.iter().map(|p| p[c] * t).fold((f64::MAX, f64::MIN), |(m, n), v| (m.min(v), n.max(v)));
        let ((bx0, bx1), (by0, by1)) = (ext(0, w), ext(1, h));
        let (bx0, bx1) = ((bx0 - raio * lim).max(0.0), (bx1 + raio * lim).min(w));
        let (by0, by1) = ((by0 - raio * lim).max(0.0), (by1 + raio * lim).min(h));
        if bx1 - bx0 < 1.0 || by1 - by0 < 1.0 {
            return None;
        }
        // o que há em volta e pode servir de origem
        let folga = ((bx1 - bx0).min(by1 - by0) * 2.5).max(maior * 0.1);
        let (x0, y0) = ((bx0 - folga).max(0.0).floor(), (by0 - folga).max(0.0).floor());
        let (x1, y1) = ((bx1 + folga).min(w).ceil(), (by1 + folga).min(h).ceil());
        let (larg, alt) = (x1 - x0, y1 - y0);
        let area = campo(a, w, h, x0, y0, larg as usize, alt as usize, lim as f32).iter().filter(|d| **d < lim as f32).count();
        if area == 0 {
            return None;
        }
        let k = (MAX_BURACO / area as f64).sqrt().min(1.0).min(1400.0 / larg.max(alt));
        let (gw, gh) = (((larg * k).round() as usize).max(8), ((alt * k).round() as usize).max(8));
        let (kx, ky) = (larg / gw as f64, alt / gh as f64);
        // média da área de cada ponto da grade
        let cor = Grade::de(gw, gh, |x, y| {
            let (ax, bx) = ((x0 + x as f64 * kx) as usize, ((x0 + (x + 1) as f64 * kx).ceil() as usize).min(img.width));
            let (ay, by) = ((y0 + y as f64 * ky) as usize, ((y0 + (y + 1) as f64 * ky).ceil() as usize).min(img.height));
            let (mut s, mut n) = ([0f32; 3], 0f32);
            for j in ay..by {
                for p in &img.row(j)[ax..bx.max(ax + 1).min(img.width)] {
                    (0..3).for_each(|c| s[c] += p[c]);
                    n += 1.0;
                }
            }
            codifica(s.map(|v| v / n.max(1.0)))
        });
        let g = Apagado { pontos: a.pontos.clone(), raio: a.raio };
        let (wk, hk) = (w / kx, h / ky);
        let d = campo(&g, wk, hk, x0 / kx, y0 / ky, gw, gh, lim as f32 + 0.5);
        let extra = (1.0 / (a.raio * wk.max(hk))) as f32; // meio ponto a mais: a média da grade já traz cor do objeto
        let buraco = Grade { w: gw, h: gh, d: d.iter().map(|d| *d < lim as f32 + extra.min(0.5)).collect() };
        let mut cor = cor;
        emendar(&mut cor, &buraco.d);
        let copia = match procurar(&cor, &buraco) {
            Some((mapa, luz)) => Copia::Mapa(mapa, luz),
            None => Copia::Lisa(cor),
        };
        Some(Remendo { x0: x0 / w, y0: y0 / h, larg: larg / w, alt: alt / h, copia })
    }

    pub(crate) fn aplicar(&self, img: &mut Rgb32f, a: &Apagado) {
        let (w, h) = (img.width as f64, img.height as f64);
        let raio = a.raio * w.max(h);
        // a transição tem a mesma largura da cópia da tela, seja qual for o tamanho da foto
        let lim = borda(raio).max(1.12);
        let (x0, y0) = ((self.x0 * w).round(), (self.y0 * h).round());
        let (pw, ph) = (((self.larg * w).round() as usize).min(img.width - x0 as usize), ((self.alt * h).round() as usize).min(img.height - y0 as usize));
        let d = campo(a, w, h, x0, y0, pw, ph, lim);
        let (gw, gh) = match &self.copia {
            Copia::Mapa(m, _) => (m.w, m.h),
            Copia::Lisa(l) => (l.w, l.h),
        };
        let (gx, gy) = (gw as f32 / pw as f32, gh as f32 / ph as f32);
        let (ix, iy) = (x0 as usize, y0 as usize);
        let pedaco = |x: f32, y: f32| -> Cor {
            // ponto da foto (em pixels do pedaço), entre os quatro vizinhos
            let (x, y) = (x.clamp(0.0, pw as f32 - 1.0), y.clamp(0.0, ph as f32 - 1.0));
            let (i, j) = (x as usize, y as usize);
            let (fx, fy) = (x - i as f32, y - j as f32);
            let p = |i: usize, j: usize| codifica(img.get(ix + i.min(pw - 1), iy + j.min(ph - 1)));
            if fx < 0.01 && fy < 0.01 {
                return p(i, j);
            }
            let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1));
            [0, 1, 2].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
        };
        let novo: Vec<(usize, Cor)> = (0..pw * ph)
            .into_par_iter()
            .filter(|&i| d[i] < lim)
            .map(|i| {
                let (x, y) = ((i % pw) as f32, (i / pw) as f32);
                let (u, v) = ((x + 0.5) * gx - 0.5, (y + 0.5) * gy - 0.5);
                let mut soma = [0f32; 3];
                match &self.copia {
                    Copia::Mapa(m, luz) => {
                        let luz = luz.suave(u, v);
                        let (gu, gv) = (u.floor(), v.floor());
                        let (fu, fv) = (u - gu, v - gv);
                        for (dx, dy, p) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                            if p <= 0.0 {
                                continue;
                            }
                            let o = m.em(gu as i32 + dx, gv as i32 + dy);
                            let (ox, oy) = ((o[0] as f32 / gx).round(), (o[1] as f32 / gy).round());
                            let la = pedaco(x + ox, y + oy);
                            (0..3).for_each(|c| soma[c] += p * (la[c] + luz[c]));
                        }
                    }
                    Copia::Lisa(l) => soma = l.suave(u, v),
                }
                let t = ((lim - d[i]) / (lim - 1.0)).clamp(0.0, 1.0);
                let t = t * t * (3.0 - 2.0 * t);
                let era = codifica(img.get(ix + i % pw, iy + i / pw));
                (i, decodifica([0, 1, 2].map(|c| era[c] * (1.0 - t) + soma[c] * t)))
            })
            .collect();
        for (i, c) in novo {
            img.set(ix + i % pw, iy + i / pw, c);
        }
    }
}

/// Resolve a emenda lisa (Laplace) começando numa cópia menor, para buraco grande não demorar.
fn emendar(g: &mut Grade<Cor>, buraco: &[bool]) {
    let (w, h) = (g.w, g.h);
    let dentro: Vec<usize> = (0..w * h).filter(|&i| buraco[i]).collect();
    if dentro.is_empty() || dentro.len() == w * h {
        return;
    }
    if w > 8 && h > 8 {
        let (mw, mh) = (w.div_ceil(2), h.div_ceil(2));
        let mut m = Grade { w: mw, h: mh, d: vec![[0f32; 3]; mw * mh] };
        let mut mb = vec![true; mw * mh];
        for y in 0..mh {
            for x in 0..mw {
                let (mut s, mut n) = ([0f32; 3], 0.0);
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (i, j) = (x * 2 + a, y * 2 + b);
                    if i < w && j < h && !buraco[j * w + i] {
                        (0..3).for_each(|c| s[c] += g.d[j * w + i][c]);
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    m.d[y * mw + x] = s.map(|v| v / n);
                    mb[y * mw + x] = false;
                }
            }
        }
        emendar(&mut m, &mb);
        for &i in &dentro {
            g.d[i] = m.suave(((i % w) as f32 - 0.5) / 2.0, ((i / w) as f32 - 0.5) / 2.0);
        }
    }
    for _ in 0..24 {
        for &i in &dentro {
            let (x, y) = (i % w, i / w);
            let (mut s, mut n) = ([0f32; 3], 0.0);
            let mut soma = |j: usize| {
                (0..3).for_each(|c| s[c] += g.d[j][c]);
                n += 1.0;
            };
            if x > 0 { soma(i - 1) }
            if x + 1 < w { soma(i + 1) }
            if y > 0 { soma(i - w) }
            if y + 1 < h { soma(i + w) }
            for c in 0..3 {
                g.d[i][c] += 1.5 * (s[c] / n - g.d[i][c]);
            }
        }
    }
}

struct Nivel {
    cor: Grade<Cor>,
    buraco: Grade<bool>,
}

fn metade(n: &Nivel) -> Nivel {
    let (w, h) = (n.buraco.w.div_ceil(2), n.buraco.h.div_ceil(2));
    let q = |x: usize, y: usize| [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| (x * 2 + a, y * 2 + b)).into_iter().filter(|(a, b)| *a < n.buraco.w && *b < n.buraco.h).map(|(a, b)| b * n.buraco.w + a).collect::<Vec<_>>();
    let media = |g: &Grade<Cor>| {
        Grade::de(w, h, |x, y| {
            let v = q(x, y);
            [0, 1, 2].map(|c| v.iter().map(|&i| g.d[i][c]).sum::<f32>() / v.len() as f32)
        })
    };
    Nivel { cor: media(&n.cor), buraco: Grade::de(w, h, |x, y| q(x, y).iter().any(|&i| n.buraco.d[i])) }
}

struct Sorteio(u32);
impl Sorteio {
    fn ate(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % n.max(1) as u32) as i32
    }
}

fn procurar(cor: &Grade<Cor>, buraco: &Grade<bool>) -> Option<(Grade<[i16; 2]>, Grade<Cor>)> {
    let mut niveis = vec![Nivel { cor: cor.clone(), buraco: buraco.clone() }];
    while niveis.len() < 8 {
        let n = &niveis[niveis.len() - 1];
        let m = metade(n);
        if grossura(&n.buraco) <= 6 || m.buraco.w.min(m.buraco.h) < 20 || !m.validos().contains(&true) {
            break;
        }
        niveis.push(m);
    }
    let mut sorteio = Sorteio(0x9E37_79B9);
    let mut mapa: Option<(Grade<[i16; 2]>, Grade<Cor>)> = None;
    for (i, n) in niveis.iter_mut().enumerate().rev() {
        let validos = n.validos();
        if !validos.contains(&true) {
            continue;
        }
        let voltas = if mapa.is_none() { 10 } else if i == 0 { 3 } else { 5 };
        mapa = Some(n.resolver(&validos, mapa.as_ref().map(|m| &m.0), voltas, &mut sorteio));
    }
    let (mapa, luz) = mapa?;
    let luz = casar_borda(cor, buraco, &mapa, luz);
    Some((mapa, luz))
}

/// Mede, na borda, a diferença entre a foto e o que a cópia continuaria ali, e espalha a correção para dentro.
fn casar_borda(cor: &Grade<Cor>, buraco: &Grade<bool>, mapa: &Grade<[i16; 2]>, luz: Grade<Cor>) -> Grade<Cor> {
    const FAIXA: i32 = 2;
    let (w, h) = (cor.w, cor.h);
    let falta = Grade::de(w, h, |x, y| {
        let (x, y) = (x as i32, y as i32);
        if buraco.em(x, y) {
            return [0.0, 0.0, 0.0, 0.0];
        }
        let (mut s, mut n) = ([0f32; 3], 0f32);
        for (j, i) in (-FAIXA..=FAIXA).flat_map(|j| (-FAIXA..=FAIXA).map(move |i| (j, i))) {
            let (a, b) = (x + i, y + j);
            if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 && buraco.em(a, b) {
                let (o, l) = (mapa.em(a, b), luz.em(a, b));
                let (la, aqui) = (cor.em(x + o[0] as i32, y + o[1] as i32), cor.em(x, y));
                (0..3).for_each(|c| s[c] += (aqui[c] - la[c] - l[c]).clamp(-0.15, 0.15));
                n += 1.0;
            }
        }
        if n > 0.0 { [s[0] / n, s[1] / n, s[2] / n, 1.0] } else { [0.0; 4] }
    });
    // só o retângulo do buraco, com a faixa em volta
    let dentro = || (0..w * h).filter(|&i| buraco.d[i]);
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (dentro().map(|i| i % w).min(), dentro().map(|i| i % w).max(), dentro().map(|i| i / w).min(), dentro().map(|i| i / w).max()) else { return luz };
    let f = FAIXA as usize + 1;
    let (x0, y0, x1, y1) = (x0.saturating_sub(f), y0.saturating_sub(f), (x1 + f).min(w - 1), (y1 + f).min(h - 1));
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    // a borda também é alisada, senão a textura dela riscaria o remendo
    let mut campo = Grade::de(pw, ph, |x, y| {
        let mut s = [0f32; 4];
        for (j, i) in (-4..=4).flat_map(|j| (-4..=4).map(move |i| (j, i))) {
            let v = falta.em((x0 + x) as i32 + i, (y0 + y) as i32 + j);
            (0..4).for_each(|c| s[c] += v[c]);
        }
        if s[3] > 0.0 { [s[0] / s[3], s[1] / s[3], s[2] / s[3]] } else { [0.0; 3] }
    });
    let livre: Vec<bool> = (0..pw * ph).map(|i| falta.em((x0 + i % pw) as i32, (y0 + i / pw) as i32)[3] == 0.0).collect();
    if livre.iter().all(|l| *l) {
        return luz;
    }
    emendar(&mut campo, &livre);
    let mut luz = luz;
    for y in 0..ph {
        for x in 0..pw {
            (0..3).for_each(|c| luz.d[(y0 + y) * w + x0 + x][c] += campo.d[y * pw + x][c]);
        }
    }
    luz
}

/// Quantas camadas dá para descascar do buraco até ele acabar.
fn grossura(b: &Grade<bool>) -> usize {
    let mut b = b.clone();
    let mut n = 0;
    while n < 7 && b.d.contains(&true) {
        b = Grade::de(b.w, b.h, |x, y| {
            let (x, y) = (x as i32, y as i32);
            b.em(x, y) && b.em(x - 1, y) && b.em(x + 1, y) && b.em(x, y - 1) && b.em(x, y + 1)
        });
        n += 1;
    }
    n
}

impl Nivel {
    /// Os lugares de onde dá para copiar um retalho inteiro.
    fn validos(&self) -> Vec<bool> {
        let (w, h) = (self.buraco.w as i32, self.buraco.h as i32);
        Grade::de(self.buraco.w, self.buraco.h, |x, y| {
            let (x, y) = (x as i32, y as i32);
            x >= R && y >= R && x < w - R && y < h - R && (-R..=R).all(|j| (-R..=R).all(|i| !self.buraco.em(x + i, y + j)))
        })
        .d
    }

    /// Diferença entre o retalho daqui e o de lá, e a correção de luz que os aproxima.
    fn custo(&self, conf: &[f32], x: i32, y: i32, qx: i32, qy: i32, teto: f32) -> (f32, Cor) {
        let (w, h) = (self.buraco.w as i32, self.buraco.h as i32);
        let m = w.max(h) as f32;
        let longe = PESO_LONGE[0] * ((qx - x) as f32 / m).powi(2) + PESO_LONGE[1] * ((qy - y) as f32 / m).powi(2);
        let teto = teto - longe;
        if teto <= 0.0 {
            return (f32::MAX, [0.0; 3]);
        }
        let (mut quad, mut dif, mut p) = (0f32, [0f32; 3], 1e-6f32);
        for j in -R..=R {
            for i in -R..=R {
                let (a, b) = (x + i, y + j);
                if a < 0 || b < 0 || a >= w || b >= h {
                    continue;
                }
                let t = (b * w + a) as usize;
                let q = ((qy + j) * w + qx + i) as usize;
                let (u, v, c) = (&self.cor.d[t], &self.cor.d[q], conf[t]);
                let e = [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
                quad += c * (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]);
                (0..3).for_each(|k| dif[k] += c * e[k]);
                p += c;
            }
            // já passou do melhor, mesmo que o resto fosse perfeito
            if (quad - (dif[0] * dif[0] + dif[1] * dif[1] + dif[2] * dif[2]) / p) / 49.0 > teto {
                return (f32::MAX, [0.0; 3]);
            }
        }
        let media = dif.map(|d| d / p);
        let luz = media.map(|m| m.clamp(-MAX_LUZ, MAX_LUZ));
        let mut s = quad / p;
        for k in 0..3 {
            s += (media[k] - luz[k]).powi(2) - media[k].powi(2) + PESO_LUZ * luz[k].powi(2);
        }
        (s.max(0.0) + longe, luz)
    }

    fn resolver(&mut self, validos: &[bool], antes: Option<&Grade<[i16; 2]>>, voltas: usize, sorteio: &mut Sorteio) -> (Grade<[i16; 2]>, Grade<Cor>) {
        let (w, h) = (self.buraco.w as i32, self.buraco.h as i32);
        let origens: Vec<u32> = (0..validos.len() as u32).filter(|&i| validos[i as usize]).collect();
        let dentro: Vec<usize> = (0..validos.len()).filter(|&i| self.buraco.d[i]).collect();
        let ok = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && validos[(y * w + x) as usize];
        let mut mapa = vec![[0i16; 2]; validos.len()];
        let mut luz = vec![[0f32; 3]; validos.len()];
        for &i in &dentro {
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            let sugerido = antes.map(|a| a.em(x / 2, y / 2)).map(|o| (x + o[0] as i32 * 2, y + o[1] as i32 * 2)).filter(|q| ok(q.0, q.1));
            let q = sugerido.unwrap_or_else(|| {
                let q = origens[sorteio.ate(origens.len() as i32) as usize] as i32;
                (q % w, q / w)
            });
            mapa[i] = [(q.0 - x) as i16, (q.1 - y) as i16];
        }
        // do lado de fora vale tudo; dentro, na primeira rodada, a emenda lisa é só um palpite
        let mut conf: Vec<f32> = self.buraco.d.iter().map(|b| if *b { 0.03 } else { 1.0 }).collect();
        if antes.is_some() {
            self.votar(&dentro, &mapa, &luz, None);
            dentro.iter().for_each(|&i| conf[i] = 0.6);
        }
        let mut custos = vec![f32::MAX; validos.len()];
        for volta in 0..voltas {
            custos.par_iter_mut().zip(&mut luz).enumerate().filter(|(i, _)| self.buraco.d[*i]).for_each(|(i, (c, l))| {
                let (x, y) = ((i as i32) % w, (i as i32) / w);
                (*c, *l) = self.custo(&conf, x, y, x + mapa[i][0] as i32, y + mapa[i][1] as i32, f32::MAX);
            });
            for passo in 0..2 {
                let ida = (volta + passo) % 2 == 0;
                let s = if ida { -1 } else { 1 };
                for k in 0..dentro.len() {
                    let i = dentro[if ida { k } else { dentro.len() - 1 - k }];
                    let (x, y) = ((i as i32) % w, (i as i32) / w);
                    let mut melhor = (custos[i], mapa[i], luz[i]);
                    let mut tentar = |qx: i32, qy: i32| {
                        let o = [(qx - x) as i16, (qy - y) as i16];
                        if ok(qx, qy) && o != melhor.1 {
                            let (c, l) = self.custo(&conf, x, y, qx, qy, melhor.0);
                            if c < melhor.0 {
                                melhor = (c, o, l);
                            }
                        }
                    };
                    for (vx, vy) in [(x + s, y), (x, y + s)] {
                        if vx >= 0 && vy >= 0 && vx < w && vy < h && self.buraco.d[(vy * w + vx) as usize] {
                            let o = mapa[(vy * w + vx) as usize];
                            tentar(x + o[0] as i32, y + o[1] as i32);
                        }
                    }
                    let (cx, cy) = (x + mapa[i][0] as i32, y + mapa[i][1] as i32);
                    let mut alcance = w.max(h);
                    while alcance >= 1 {
                        tentar(cx + sorteio.ate(2 * alcance + 1) - alcance, cy + sorteio.ate(2 * alcance + 1) - alcance);
                        alcance /= 2;
                    }
                    custos[i] = melhor.0;
                    mapa[i] = melhor.1;
                    luz[i] = melhor.2;
                }
            }
            self.votar(&dentro, &mapa, &luz, Some(&custos));
            dentro.iter().for_each(|&i| conf[i] = 0.6);
        }
        let (w, h) = (w as usize, h as usize);
        // a luz muda devagar de um ponto para o outro
        let luz = Grade { w, h, d: luz };
        let luz = Grade::de(w, h, |x, y| {
            let (mut s, mut n) = ([0f32; 3], 1e-6);
            for (j, k) in (-R..=R).flat_map(|j| (-R..=R).map(move |k| (j, k))) {
                if self.buraco.em(x as i32 + k, y as i32 + j) {
                    let l = luz.em(x as i32 + k, y as i32 + j);
                    (0..3).for_each(|c| s[c] += l[c]);
                    n += 1.0;
                }
            }
            s.map(|v| v / n)
        });
        (Grade { w, h, d: mapa }, luz)
    }

    /// Refaz o buraco com a média do que os retalhos vizinhos propõem para cada ponto.
    fn votar(&mut self, dentro: &[usize], mapa: &[[i16; 2]], luz: &[Cor], custos: Option<&[f32]>) {
        let (w, h) = (self.buraco.w as i32, self.buraco.h as i32);
        let corte = custos.map(|c| {
            let mut v: Vec<f32> = dentro.iter().map(|&i| c[i]).filter(|c| c.is_finite()).collect();
            v.sort_by(f32::total_cmp);
            v.get(v.len() * 3 / 4).copied().unwrap_or(1.0).max(1e-6)
        });
        let novo: Vec<Cor> = dentro
            .par_iter()
            .map(|&i| {
                let (x, y) = ((i as i32) % w, (i as i32) / w);
                let (mut s, mut n) = ([0f32; 3], 0f32);
                for j in -R..=R {
                    for k in -R..=R {
                        let (a, b) = (x + k, y + j);
                        if a < 0 || b < 0 || a >= w || b >= h || !self.buraco.d[(b * w + a) as usize] {
                            continue;
                        }
                        let t = (b * w + a) as usize;
                        let (qx, qy) = (x + mapa[t][0] as i32, y + mapa[t][1] as i32);
                        if qx < 0 || qy < 0 || qx >= w || qy >= h {
                            continue;
                        }
                        let p = match (custos, corte) {
                            (Some(c), Some(m)) => (-c[t].min(1e6) / (m * 0.5)).exp().max(1e-6),
                            _ => 1.0,
                        };
                        let v = self.cor.d[(qy * w + qx) as usize];
                        (0..3).for_each(|c| s[c] += p * (v[c] + luz[t][c]));
                        n += p;
                    }
                }
                if n > 0.0 { s.map(|v| v / n) } else { [0.0; 3] }
            })
            .collect();
        for (&i, c) in dentro.iter().zip(novo) {
            self.cor.d[i] = c;
        }
    }
}
