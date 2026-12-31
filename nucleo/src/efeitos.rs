//! Os efeitos que o motor não tem: luz que vaza e espalha, filme gasto, miniatura e movimento.
//! Entram na foto já cortada. Tudo é medido em frações do lado maior, para a prévia e o arquivo saírem iguais.
use crate::Ajustes;
use lightcraft_raster::Rgba8;
use rayon::prelude::*;

type Cor = [f32; 3];

/// Sorteio que dá sempre a mesma sequência para a mesma semente.
struct Sorte(u32);

impl Sorte {
    fn proximo(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut x = self.0;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2c1b_3c6d);
        x ^= x >> 12;
        (x >> 8) as f32 / 16_777_216.0
    }
    fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.proximo()
    }
}

/// Cópia pequena da imagem, com valores de 0 a 1.
#[derive(Clone)]
struct Menor {
    w: usize,
    h: usize,
    p: Vec<Cor>,
}

impl Menor {
    /// Reduz pela média dos pixels até o lado maior ter `lado`.
    fn nova(img: &Rgba8, lado: usize, f: impl Fn(Cor) -> Cor + Sync) -> Menor {
        let k = (lado as f32 / img.width.max(img.height) as f32).min(1.0);
        let (w, h) = (((img.width as f32 * k) as usize).max(1), ((img.height as f32 * k) as usize).max(1));
        let p = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let faixa = |i: usize, n: usize, t: usize| i * t / n..((i + 1) * t / n).max(i * t / n + 1);
                let (fx, fy) = (faixa(i % w, w, img.width), faixa(i / w, h, img.height));
                let n = (fx.len() * fy.len()) as f32 * 255.0;
                let mut s = [0f32; 3];
                for y in fy {
                    for q in &img.data[y * img.width + fx.start..y * img.width + fx.end] {
                        (0..3).for_each(|c| s[c] += q[c] as f32);
                    }
                }
                f(s.map(|v| v / n))
            })
            .collect();
        Menor { w, h, p }
    }

    /// Três médias seguidas, que juntas valem um desfoque gaussiano. `raio` em pixels da cópia.
    fn borrar(mut self, raio: f32) -> Menor {
        let r = raio.round() as usize;
        if r == 0 {
            return self;
        }
        for _ in 0..3 {
            for _ in 0..2 {
                let (w, h) = (self.w, self.h);
                let mut o = vec![[0f32; 3]; w * h];
                o.par_chunks_mut(w).zip(self.p.par_chunks(w)).for_each(|(o, l)| {
                    let pega = |i: isize| l[i.clamp(0, w as isize - 1) as usize];
                    let mut s = [0f32; 3];
                    for i in -(r as isize)..=r as isize {
                        (0..3).for_each(|c| s[c] += pega(i)[c]);
                    }
                    let n = (2 * r + 1) as f32;
                    for (x, o) in o.iter_mut().enumerate() {
                        *o = s.map(|v| v / n);
                        let (sai, entra) = (pega(x as isize - r as isize), pega(x as isize + r as isize + 1));
                        (0..3).for_each(|c| s[c] += entra[c] - sai[c]);
                    }
                });
                // deitada, a próxima passada faz a outra direção
                self.p = (0..w * h).into_par_iter().map(|i| o[(i % h) * w + i / h]).collect();
                (self.w, self.h) = (h, w);
            }
        }
        self
    }

    /// Cor em `u`, `v` (0 a 1), misturando as quatro vizinhas.
    #[inline]
    fn em(&self, u: f32, v: f32) -> Cor {
        let (x, y) = ((u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0), (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (a, b, c, d) = (self.p[y0 * self.w + x0], self.p[y0 * self.w + x1], self.p[y1 * self.w + x0], self.p[y1 * self.w + x1]);
        [0, 1, 2].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    }
}

fn suave(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tela(a: f32, b: f32) -> f32 {
    1.0 - (1.0 - a) * (1.0 - b.min(1.0))
}

fn luma(c: Cor) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// Passa por todos os pixels: `f(u, v, cor)`, com a posição de 0 a 1.
fn cada(img: &mut Rgba8, f: impl Fn(f32, f32, Cor) -> Cor + Sync) {
    let (w, h) = (img.width, img.height);
    img.data.par_chunks_mut(w).enumerate().for_each(|(y, l)| {
        let v = (y as f32 + 0.5) / h as f32;
        for (x, p) in l.iter_mut().enumerate() {
            let c = f((x as f32 + 0.5) / w as f32, v, [p[0], p[1], p[2]].map(|v| v as f32 / 255.0));
            (0..3).for_each(|i| p[i] = (c[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    });
}

pub(crate) fn tem(a: &Ajustes) -> bool {
    ["o_franja", "o_halo", "o_bloom", "o_difusao", "o_brilho", "f_poeira", "f_riscos", "z_forca", "t_forca", "mov_forca"].iter().any(|k| a.pro.contains_key(*k))
}

pub(crate) fn aplicar(img: &mut Rgba8, a: &Ajustes) {
    if !tem(a) || img.width < 2 || img.height < 2 {
        return;
    }
    let v = |k: &str| a.valor(k).unwrap_or(0.0) as f32;
    let forca = |k: &str| v(k) / 100.0;
    let semente = v("acaso") as u32;
    miniatura(img, forca("t_forca"), forca("t_linha"), forca("t_faixa"), v("t_angulo"));
    movimento(img, forca("mov_forca"), v("mov_angulo"));
    franja(img, forca("o_franja"));
    espalhar(img, forca("o_halo"), forca("o_bloom"), forca("o_difusao"), forca("o_brilho"));
    vazar(img, forca("z_forca"), v("z_forma") as u8, v("z_angulo"), v("z_mistura") as u8, semente);
    gastar(img, forca("f_poeira"), forca("f_riscos"), semente);
}

/// Fora da faixa em foco, cada ponto lê de cópias cada vez mais borradas.
fn miniatura(img: &mut Rgba8, forca: f32, linha: f32, faixa: f32, angulo: f32) {
    if forca <= 0.0 {
        return;
    }
    let maior = img.width.max(img.height) as f32;
    let limite = forca * 0.02;
    // raio de cada nível, em fração do lado maior: o dobro do anterior
    let niveis: Vec<(f32, Menor)> = (0..5)
        .map(|i| {
            let r = limite / 2f32.powi(4 - i);
            // a cópia tem cerca de três pixels por raio: basta, porque ela já é borrada
            let lado = (3.0 / r).clamp(64.0, maior) as usize;
            (r, Menor::nova(img, lado, |c| c.map(|v| v * v)).borrar(r * lado as f32 * 0.6))
        })
        .collect();
    let (s, c) = angulo.to_radians().sin_cos();
    let (w, h) = (img.width as f32, img.height as f32);
    let meio = faixa * 0.5 * h;
    cada(img, |u, v, cor| {
        let d = ((v - linha) * h * c - (u - 0.5) * w * s).abs();
        let r = limite * suave(0.0, h * 0.35, d - meio);
        if r <= niveis[0].0 * 0.05 {
            return cor;
        }
        let nitida = cor.map(|v| v * v);
        let i = niveis.iter().position(|n| n.0 >= r * 0.9999).unwrap_or(4);
        let (ra, ca) = if i == 0 { (0.0, nitida) } else { (niveis[i - 1].0, niveis[i - 1].1.em(u, v)) };
        let t = (r - ra) / (niveis[i].0 - ra);
        let cb = niveis[i].1.em(u, v);
        [0, 1, 2].map(|k| (ca[k] + (cb[k] - ca[k]) * t.min(1.0)).max(0.0).sqrt())
    });
}

fn movimento(img: &mut Rgba8, forca: f32, angulo: f32) {
    if forca <= 0.0 {
        return;
    }
    let (w, h) = (img.width as f32, img.height as f32);
    let comprimento = forca * 0.08 * w.max(h);
    let n = (comprimento.ceil() as usize).clamp(3, 64);
    let (s, c) = angulo.to_radians().sin_cos();
    let antes = img.data.clone();
    let passos: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let t = (i as f32 / (n - 1) as f32 - 0.5) * comprimento;
            (t * c, t * s)
        })
        .collect();
    let largura = img.width;
    cada(img, |u, v, _| {
        let mut soma = [0f32; 3];
        for (dx, dy) in &passos {
            let (x, y) = ((u * w + dx).clamp(0.0, w - 1.0) as usize, (v * h + dy).clamp(0.0, h - 1.0) as usize);
            let q = antes[y * largura + x];
            (0..3).for_each(|k| soma[k] += (q[k] as f32 / 255.0).powi(2));
        }
        soma.map(|v| (v / n as f32).sqrt())
    });
}

/// O vermelho cresce e o azul encolhe a partir do centro, como numa lente antiga.
fn franja(img: &mut Rgba8, forca: f32) {
    if forca <= 0.0 {
        return;
    }
    let antes = img.data.clone();
    let (w, h) = (img.width, img.height);
    let k = forca * 0.012;
    let canal = |u: f32, v: f32, k: f32, c: usize| {
        let (x, y) = (((u - 0.5) * (1.0 + k) + 0.5) * w as f32 - 0.5, ((v - 0.5) * (1.0 + k) + 0.5) * h as f32 - 0.5);
        let (x, y) = (x.clamp(0.0, w as f32 - 1.0), y.clamp(0.0, h as f32 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| antes[y * w + x][c] as f32 / 255.0;
        (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
    };
    cada(img, |u, v, c| [canal(u, v, -k, 0), c[1], canal(u, v, k, 2)]);
}

/// Halação: auréola vermelha em volta da luz forte. Bloom: a luz forte transborda. Difusão: véu que
/// baixa o contraste miúdo. Brilho suave: a foto borrada somada nela mesma.
fn espalhar(img: &mut Rgba8, halo: f32, bloom: f32, difusao: f32, brilho: f32) {
    if halo.max(bloom).max(difusao).max(brilho) <= 0.0 {
        return;
    }
    let lado = 768;
    let forte = |corte: f32| move |c: Cor| {
        let k = suave(corte, 1.0, luma(c).max(c[0].max(c[1]).max(c[2]) * 0.9));
        c.map(|v| v * k)
    };
    let l = lado.min(img.width.max(img.height)) as f32;
    let halo_ = (halo > 0.0).then(|| Menor::nova(img, lado, forte(0.62)).borrar(l * 0.011));
    let bloom_ = (bloom > 0.0).then(|| (Menor::nova(img, lado, forte(0.55)).borrar(l * 0.012), Menor::nova(img, lado, forte(0.55)).borrar(l * 0.04)));
    let veu = (difusao.max(brilho) > 0.0).then(|| Menor::nova(img, lado, |c| c).borrar(l * 0.014));
    cada(img, |u, v, mut c| {
        if let Some(b) = &veu {
            let b = b.em(u, v);
            if difusao > 0.0 {
                // o claro da vizinhança passa por cima do escuro, e pouco no sentido contrário
                (0..3).for_each(|i| c[i] += (b[i] - c[i]) * difusao * if b[i] > c[i] { 0.55 } else { 0.25 });
            }
            if brilho > 0.0 {
                (0..3).for_each(|i| c[i] += (tela(c[i], b[i] * b[i]) - c[i]) * brilho * 0.6);
            }
        }
        if let Some((p, g)) = &bloom_ {
            let (p, g) = (p.em(u, v), g.em(u, v));
            (0..3).for_each(|i| c[i] = tela(c[i], (p[i] * 1.1 + g[i] * 1.7) * bloom));
        }
        if let Some(b) = &halo_ {
            let b = luma(b.em(u, v)) * halo * 1.9;
            (0..3).for_each(|i| c[i] = tela(c[i], b * [0.95, 0.26, 0.05][i]));
        }
        c
    });
}

fn vazar(img: &mut Rgba8, forca: f32, forma: u8, angulo: f32, mistura: u8, semente: u32) {
    if forca <= 0.0 {
        return;
    }
    let mut s = Sorte(semente.wrapping_mul(7919) ^ 0x51ed);
    let (sn, cs) = angulo.to_radians().sin_cos();
    let (w, h) = (img.width as f32, img.height as f32);
    let m = w.max(h);
    let (fase, onda, lado) = (s.entre(0.0, 6.3), s.entre(2.0, 5.0), s.entre(-0.18, 0.18));
    // quanto a foto alcança nessa direção: a borda da luz encosta sempre na borda da foto
    let alcance = (w * cs.abs() + h * sn.abs()) / m * 0.5;
    let quente = |t: f32| -> Cor { [t.min(1.0), (t * t * 0.62).min(1.0), (t * t * t * 0.32).min(1.0)] };
    cada(img, |u, v, c| {
        // x corre na direção da luz, y ao longo da borda
        let (px, py) = ((u - 0.5) * w / m, (v - 0.5) * h / m);
        let (x, y) = (px * cs + py * sn, -px * sn + py * cs);
        let luz = match forma {
            1 => {
                let (cx, cy) = (0.5 * w / m * cs.signum(), 0.5 * h / m * if sn.abs() < 0.01 { -1.0 } else { sn.signum() });
                quente((1.25 - ((px - cx).hypot(py - cy)) / 0.62).max(0.0).powf(1.6))
            }
            2 => {
                let t = (x - lado) / 0.34 + 0.5 + y * 0.35;
                let f = |c: f32| (1.0 - ((t - c) / 0.2).powi(2)).max(0.0);
                let k = suave(0.75, 0.1, (y + lado).abs());
                [f(0.15) + f(0.38) * 0.7, f(0.38) * 0.7 + f(0.6), f(0.85) + f(0.6) * 0.4].map(|v| v * k * 0.8)
            }
            3 => {
                let mut o = [0f32; 3];
                // uma luz forte e os reflexos dela alinhados com o centro
                for (p, r, k, cor) in [(0.42, 0.20, 1.0, [1.0, 0.72, 0.4]), (0.14, 0.05, 0.35, [0.5, 0.9, 0.6]), (-0.1, 0.09, 0.28, [1.0, 0.5, 0.3]), (-0.34, 0.15, 0.22, [0.45, 0.55, 1.0])] {
                    let d = (x - p * alcance * 2.0).hypot(y - lado * 0.4) / r;
                    let b = if p > 0.4 { (-d * d * 0.8).exp() + 0.25 / (1.0 + d * d) } else { suave(1.05, 0.9, d) * (0.45 + 0.55 * d.min(1.0)) };
                    (0..3).for_each(|i| o[i] += b * k * cor[i]);
                }
                o
            }
            4 => {
                let t = (-((x - lado) / 0.075).powi(2)).exp() + 0.45 * (-((x - lado) / 0.22).powi(2)).exp();
                quente(t * (0.75 + 0.25 * (y * onda + fase).sin()))
            }
            _ => {
                let recuo = 0.09 * (y * onda * 1.7 + fase).sin() + 0.05 * (y * onda * 4.1 + fase * 2.0).sin();
                quente(suave(alcance - 0.42, alcance + 0.02, x + recuo).powf(1.3) * 1.25)
            }
        };
        let l = luz.map(|v| v * forca);
        [0, 1, 2].map(|i| match mistura {
            1 => c[i] + l[i],
            2 => {
                let b = 0.5 + l[i] * 0.5;
                let claro = if c[i] <= 0.25 { ((16.0 * c[i] - 12.0) * c[i] + 4.0) * c[i] } else { c[i].sqrt() };
                c[i] + (2.0 * b - 1.0) * (claro - c[i])
            }
            _ => tela(c[i], l[i]),
        })
    });
}

/// Um risco de `a` até `b` (em pixels), com bordas lisas.
fn risco(img: &mut Rgba8, a: [f32; 2], b: [f32; 2], raio: f32, cor: f32, opaco: f32) {
    let (w, h) = (img.width as f32, img.height as f32);
    let folga = raio + 1.0;
    let (x0, x1) = ((a[0].min(b[0]) - folga).clamp(0.0, w) as usize, (a[0].max(b[0]) + folga).clamp(0.0, w) as usize);
    let (y0, y1) = ((a[1].min(b[1]) - folga).clamp(0.0, h) as usize, (a[1].max(b[1]) + folga).clamp(0.0, h) as usize);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let q = (dx * dx + dy * dy).max(1e-6);
    // mais fino que um pixel, o risco fica mais fraco em vez de falhar
    let (r, opaco) = (raio.max(0.5), opaco * (raio / 0.5).min(1.0));
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
            let t = ((px * dx + py * dy) / q).clamp(0.0, 1.0);
            let k = (r + 0.5 - (px - dx * t).hypot(py - dy * t)).clamp(0.0, 1.0) * opaco;
            if k > 0.0 {
                let p = &mut img.data[y * img.width + x];
                (0..3).for_each(|i| p[i] = (p[i] as f32 + (cor - p[i] as f32) * k) as u8);
            }
        }
    }
}

fn gastar(img: &mut Rgba8, poeira: f32, riscos: f32, semente: u32) {
    let (w, h) = (img.width as f32, img.height as f32);
    let m = w.max(h);
    let mut s = Sorte(semente.wrapping_mul(104_729) ^ 0x9e37);
    for i in 0..(poeira * 260.0) as usize {
        let (x, y) = (s.proximo() * w, s.proximo() * h);
        let cor = if s.proximo() < 0.75 { 238.0 } else { 18.0 };
        let (op, tam, giro) = (s.entre(0.35, 0.9), s.proximo(), s.entre(0.0, 6.3));
        if i % 14 == 0 {
            // de vez em quando, um fiapo torto
            let (mut p, mut a, passo) = ([x, y], giro, m * s.entre(0.002, 0.005));
            for _ in 0..9 {
                a += s.entre(-0.55, 0.55);
                let q = [p[0] + a.cos() * passo, p[1] + a.sin() * passo];
                risco(img, p, q, m * 0.0004, cor, op);
                p = q;
            }
        } else {
            let r = m * (0.0003 + 0.0016 * tam.powi(5));
            risco(img, [x, y], [x + giro.cos() * r, y + giro.sin() * r], r, cor, op);
        }
    }
    for _ in 0..(riscos * 34.0).ceil() as usize {
        let (mut x, y0) = (s.proximo() * w, s.entre(-0.3, 0.9) * h);
        let (comp, cor, op) = (s.entre(0.15, 1.1) * h, if s.proximo() < 0.8 { 235.0 } else { 25.0 }, s.entre(0.12, 0.6));
        let (raio, desvio) = (m * s.entre(0.00025, 0.0007), s.entre(-0.004, 0.004) * m);
        let mut y = y0;
        for _ in 0..12 {
            let q = [x + desvio / 12.0 + s.entre(-0.0004, 0.0004) * m, y + comp / 12.0];
            risco(img, [x, y], q, raio, cor, op * s.entre(0.5, 1.0));
            (x, y) = (q[0], q[1]);
        }
    }
}
