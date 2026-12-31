//! Acha sozinho o que está na foto: o assunto, o céu, a pele ou o objeto que a pessoa circulou.
//! O assunto e o objeto saem de uma rede pequena (U²-Net "p", Apache-2.0, em `modelo/`) que roda aqui
//! mesmo, no processador, sem internet. O céu e a pele saem da cor.
use crate::{Foto, Vista};
use lightcraft_develop::SegMask;
use rayon::prelude::*;
use std::sync::OnceLock;

/// Lado da grade em que a rede trabalha; as máscaras saem desse tamanho e o motor afina a borda na foto.
pub(crate) const LADO: usize = 320;

/// Imagem quadrada de `LADO`, três planos de 0 a 1 em sRGB.
type Quadro = Vec<[f32; 3]>;

enum Op {
    Conv { k: usize, d: usize, relu: bool, pesos: Vec<f32>, vies: Vec<f32> },
    Metade,
    Estica,
    Junta,
    Soma,
    Sigmoide,
}

struct Passo {
    op: Op,
    tam: [usize; 3],
    de: Vec<usize>,
}

struct Rede {
    passos: Vec<Passo>,
    /// Depois de que passo cada resultado pode ser jogado fora.
    ultimo_uso: Vec<usize>,
}

fn meia(b: [u8; 2]) -> f32 {
    let v = u16::from_le_bytes(b) as u32;
    let (s, e, m) = ((v >> 15) << 31, (v >> 10) & 31, v & 1023);
    if e == 0 {
        // menor que o menor normal: a conta sai direto
        let x = m as f32 / 16_777_216.0;
        return if s == 0 { x } else { -x };
    }
    f32::from_bits(s | (e + 112) << 23 | m << 13)
}

impl Rede {
    fn ler(b: &[u8]) -> Rede {
        let u16_ = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
        let n = u16_(0);
        let mut p = 2;
        let mut passos: Vec<Passo> = Vec::with_capacity(n);
        for _ in 0..n {
            let tam = [u16_(p + 1), u16_(p + 3), u16_(p + 5)];
            let (tipo, relu, k, d, q) = (b[p], b[p + 7] != 0, b[p + 8] as usize, b[p + 9] as usize, b[p + 10] as usize);
            let de = (0..q).map(|i| u16_(p + 11 + i * 2)).collect();
            p += 11 + q * 2;
            let op = match tipo {
                0 => Op::Conv { k, d, relu, pesos: Vec::new(), vies: Vec::new() },
                1 => Op::Metade,
                2 => Op::Estica,
                3 => Op::Junta,
                4 => Op::Soma,
                _ => Op::Sigmoide,
            };
            passos.push(Passo { op, tam, de });
        }
        for i in 0..n {
            let ent = passos[i].de[0];
            let cin = if ent == 0 { 3 } else { passos[ent - 1].tam[0] };
            let cout = passos[i].tam[0];
            if let Op::Conv { k, pesos, vies, .. } = &mut passos[i].op {
                let mut pega = |q: usize| {
                    let v = b[p..p + q * 2].as_chunks::<2>().0.iter().map(|c| meia(*c)).collect();
                    p += q * 2;
                    v
                };
                *pesos = pega(cout * cin * *k * *k);
                *vies = pega(cout);
            }
        }
        let mut ultimo_uso = vec![0; n + 1];
        for (i, x) in passos.iter().enumerate() {
            for &e in &x.de {
                ultimo_uso[e] = i;
            }
        }
        Rede { passos, ultimo_uso }
    }

    fn rodar(&self, entrada: Vec<f32>) -> Vec<f32> {
        let mut r: Vec<Vec<f32>> = vec![entrada];
        for (i, p) in self.passos.iter().enumerate() {
            let [c, h, w] = p.tam;
            let tam = |e: usize| if e == 0 { [3, LADO, LADO] } else { self.passos[e - 1].tam };
            let x = &r[p.de[0]];
            let [cin, hin, win] = tam(p.de[0]);
            let fora = match &p.op {
                Op::Conv { k, d, relu, pesos, vies } => conv(x, [cin, h, w], c, (*k, *d), pesos, vies, *relu),
                Op::Metade => {
                    let mut o = vec![0f32; c * h * w];
                    o.par_chunks_mut(h * w).zip(x.par_chunks(hin * win)).for_each(|(o, x)| {
                        for y in 0..h {
                            for (xo, o) in o[y * w..(y + 1) * w].iter_mut().enumerate() {
                                let (x1, y1) = ((xo * 2 + 1).min(win - 1), (y * 2 + 1).min(hin - 1));
                                *o = x[y * 2 * win + xo * 2].max(x[y * 2 * win + x1]).max(x[y1 * win + xo * 2]).max(x[y1 * win + x1]);
                            }
                        }
                    });
                    o
                }
                Op::Estica => {
                    let eixo = |n: usize, m: usize| -> Vec<(usize, usize, f32)> {
                        (0..n)
                            .map(|i| {
                                let v = ((i as f32 + 0.5) * m as f32 / n as f32 - 0.5).clamp(0.0, (m - 1) as f32);
                                let a = v as usize;
                                (a, (a + 1).min(m - 1), v - a as f32)
                            })
                            .collect()
                    };
                    let (ex, ey) = (eixo(w, win), eixo(h, hin));
                    let mut o = vec![0f32; c * h * w];
                    o.par_chunks_mut(h * w).zip(x.par_chunks(hin * win)).for_each(|(o, x)| {
                        for (linha, &(a, b, f)) in o.chunks_mut(w).zip(&ey) {
                            for (o, &(l, r, g)) in linha.iter_mut().zip(&ex) {
                                let (t, u) = (x[a * win + l] * (1.0 - g) + x[a * win + r] * g, x[b * win + l] * (1.0 - g) + x[b * win + r] * g);
                                *o = t * (1.0 - f) + u * f;
                            }
                        }
                    });
                    o
                }
                Op::Junta => p.de.iter().flat_map(|e| r[*e].iter().copied()).collect(),
                Op::Soma => x.iter().zip(&r[p.de[1]]).map(|(a, b)| a + b).collect(),
                Op::Sigmoide => x.iter().map(|v| 1.0 / (1.0 + (-v).exp())).collect(),
            };
            r.push(fora);
            for &e in &p.de {
                if self.ultimo_uso[e] == i {
                    r[e] = Vec::new();
                }
            }
        }
        r.pop().unwrap_or_default()
    }
}

/// Convolução com a borda preenchida de zeros, para a saída ter o tamanho da entrada.
fn conv(x: &[f32], [cin, h, w]: [usize; 3], cout: usize, (k, d): (usize, usize), pesos: &[f32], vies: &[f32], relu: bool) -> Vec<f32> {
    let m = d * (k / 2);
    let (pw, ph) = (w + 2 * m, h + 2 * m);
    let mut cheio = vec![0f32; cin * pw * ph];
    cheio.par_chunks_mut(pw * ph).zip(x.par_chunks(w * h)).for_each(|(o, x)| {
        for y in 0..h {
            o[(y + m) * pw + m..(y + m) * pw + m + w].copy_from_slice(&x[y * w..(y + 1) * w]);
        }
    });
    let mut fora = vec![0f32; cout * h * w];
    fora.par_chunks_mut(h * w).enumerate().for_each(|(c, plano)| {
        plano.fill(vies[c]);
        for ci in 0..cin {
            let q = &pesos[(c * cin + ci) * k * k..][..k * k];
            let e = &cheio[ci * pw * ph..][..pw * ph];
            for (y, linha) in plano.chunks_mut(w).enumerate() {
                for ky in 0..k {
                    let l = &e[(y + ky * d) * pw..][..pw];
                    if k == 3 {
                        let (a, b, c) = (q[ky * 3], q[ky * 3 + 1], q[ky * 3 + 2]);
                        let (l0, l1, l2) = (&l[..w], &l[d..d + w], &l[2 * d..2 * d + w]);
                        for (((o, u), v), z) in linha.iter_mut().zip(l0).zip(l1).zip(l2) {
                            *o += a * u + b * v + c * z;
                        }
                    } else {
                        for kx in 0..k {
                            linha.iter_mut().zip(&l[kx * d..kx * d + w]).for_each(|(o, u)| *o += q[ky * k + kx] * u);
                        }
                    }
                }
            }
        }
        if relu {
            plano.iter_mut().for_each(|v| *v = v.max(0.0));
        }
    });
    fora
}

/// Quanto cada ponto da grade parece ser o assunto, de 0 a 1.
fn rede(q: &Quadro) -> Vec<f32> {
    static REDE: OnceLock<Rede> = OnceLock::new();
    let rede = REDE.get_or_init(|| Rede::ler(include_bytes!("../modelo/u2netp.bin")));
    let teto = q.iter().flatten().copied().fold(1e-3, f32::max);
    let (media, desvio) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let entrada = (0..3).flat_map(|c| q.iter().map(move |p| (p[c] / teto - media[c]) / desvio[c])).collect();
    let mut s = rede.rodar(entrada);
    let (lo, hi) = s.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    if hi > 0.3 {
        s.iter_mut().for_each(|v| *v = (*v - lo) / (hi - lo));
    }
    s
}

/// O pedaço `r` (0 a 1) da foto numa grade quadrada.
fn quadro(f: &Foto, r: [f64; 4]) -> Quadro {
    let k = (r[2] - r[0]).max(r[3] - r[1]);
    let lado = (LADO as f64 * 1.5 / k).min(1600.0) as usize;
    let p = f.previa(&Default::default(), Vista::Inteira, lado, lado, false);
    let (w, h) = (p.largura, p.altura);
    let lim = |v: f64, n: usize| (v * n as f64).clamp(0.0, n as f64);
    let (x0, y0, x1, y1) = (lim(r[0], w), lim(r[1], h), lim(r[2], w), lim(r[3], h));
    (0..LADO * LADO)
        .into_par_iter()
        .map(|i| {
            // média dos pixels que caem na casa
            let faixa = |i: usize, a: f64, b: f64, n: usize| {
                let (u, v) = (a + (b - a) * i as f64 / LADO as f64, a + (b - a) * (i + 1) as f64 / LADO as f64);
                let u = (u as usize).min(n - 1);
                u..(v.ceil() as usize).clamp(u + 1, n)
            };
            let (fx, fy) = (faixa(i % LADO, x0, x1, w), faixa(i / LADO, y0, y1, h));
            let mut s = [0f32; 3];
            for y in fy.clone() {
                for x in fx.clone() {
                    (0..3).for_each(|c| s[c] += p.pixels[y * w + x][c] as f32);
                }
            }
            let n = (fx.len() * fy.len()) as f32 * 255.0;
            s.map(|v| v / n)
        })
        .collect()
}

fn grade(p: &[f32], r: Option<[f64; 4]>) -> SegMask {
    let l: Vec<f32> = p
        .iter()
        .map(|v| {
            let v = v.clamp(0.002, 0.998);
            (v / (1.0 - v)).ln()
        })
        .collect();
    match r {
        Some(r) => SegMask { rect: Some(r), ..SegMask::from_logits(LADO, &l) },
        None => SegMask::from_logits(LADO, &l),
    }
}

/// Média de uma janela quadrada, em duas passadas.
fn borra(v: &[f32], raio: usize) -> Vec<f32> {
    let passa = |v: &[f32]| -> Vec<f32> {
        let mut o = vec![0f32; v.len()];
        for (o, l) in o.chunks_mut(LADO).zip(v.chunks(LADO)) {
            for (x, o) in o.iter_mut().enumerate() {
                let j = &l[x.saturating_sub(raio)..(x + raio + 1).min(LADO)];
                *o = j.iter().sum::<f32>() / j.len() as f32;
            }
        }
        // devolve deitada: a segunda passada faz a outra direção e põe de pé
        (0..LADO * LADO).map(|i| o[(i % LADO) * LADO + i / LADO]).collect()
    };
    passa(&passa(v))
}

pub(crate) fn assunto(f: &Foto) -> Option<SegMask> {
    let s = rede(&quadro(f, [0.0, 0.0, 1.0, 1.0]));
    (s.iter().filter(|v| **v > 0.5).count() > s.len() / 500).then(|| grade(&s, None))
}

/// Pontos da volta, de 0 a 1 na foto.
pub(crate) fn objeto(f: &Foto, volta: &[[f64; 2]]) -> Option<SegMask> {
    let lim = |c: usize| volta.iter().map(|p| p[c].clamp(0.0, 1.0)).fold((1f64, 0f64), |(a, b), v| (a.min(v), b.max(v)));
    let ((x0, x1), (y0, y1)) = (lim(0), lim(1));
    if x1 - x0 < 0.01 || y1 - y0 < 0.01 {
        return None;
    }
    let folga = 0.15;
    let (fx, fy) = ((x1 - x0) * folga, (y1 - y0) * folga);
    let r = [(x0 - fx).max(0.0), (y0 - fy).max(0.0), (x1 + fx).min(1.0), (y1 + fy).min(1.0)];
    let dentro: Vec<f32> = (0..LADO * LADO)
        .map(|i| {
            let p = [r[0] + (r[2] - r[0]) * ((i % LADO) as f64 + 0.5) / LADO as f64, r[1] + (r[3] - r[1]) * ((i / LADO) as f64 + 0.5) / LADO as f64];
            let mut d = false;
            for (a, b) in volta.iter().zip(volta.iter().cycle().skip(1)) {
                if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    d = !d;
                }
            }
            d as u8 as f32
        })
        .collect();
    // a volta costuma passar um pouco por cima do objeto
    let solta: Vec<f32> = borra(&dentro, 9).iter().map(|v| (v * 4.0).min(1.0)).collect();
    let s: Vec<f32> = rede(&quadro(f, r)).iter().zip(&solta).map(|(a, b)| a * b).collect();
    let area = |v: &[f32]| v.iter().filter(|v| **v > 0.5).count();
    // a rede não viu nada dentro da volta: fica a volta
    Some(grade(if area(&s) * 12 > area(&dentro) { &s } else { &dentro }, Some(r)))
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// Cresce a partir do topo por onde a cor muda devagar e depois aprende as cores do céu e do resto.
pub(crate) fn ceu(f: &Foto) -> Option<SegMask> {
    let q = quadro(f, [0.0, 0.0, 1.0, 1.0]);
    let n = LADO * LADO;
    let dif = |a: [f32; 3], b: [f32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>();
    // azul, claro ou cor de pôr do sol; folha não
    let pode = |p: [f32; 3]| p[2] >= p[1] * 0.80 && p[2] > p[0] * 0.55 || luma(p) > 0.62 || luma(p) > 0.2 && p[0] > p[1] * 1.05;
    let mut dentro = vec![false; n];
    let mut fila: Vec<usize> = (0..LADO * 2).filter(|i| pode(q[*i]) && (*i % LADO == 0 || dif(q[*i], q[*i - 1]) < 0.06)).collect();
    fila.iter().for_each(|i| dentro[*i] = true);
    while let Some(i) = fila.pop() {
        let (x, y) = (i % LADO, i / LADO);
        for v in [(x > 0).then(|| i - 1), (x + 1 < LADO).then(|| i + 1), (y > 0).then(|| i - LADO), (y + 1 < LADO).then(|| i + LADO)].into_iter().flatten() {
            if !dentro[v] && pode(q[v]) && dif(q[i], q[v]) < 0.045 {
                dentro[v] = true;
                fila.push(v);
            }
        }
    }
    if dentro.iter().filter(|v| **v).count() < n / 60 {
        return None;
    }
    let casa = |p: [f32; 3]| p.map(|v| (v * 11.99) as usize).iter().fold(0, |a, v| a * 12 + v);
    let mut s: Vec<f32> = dentro.iter().map(|d| *d as u8 as f32).collect();
    for _ in 0..3 {
        let (mut sim, mut nao) = (vec![0.5f32; 1728], vec![0.5f32; 1728]);
        let (mut ts, mut tn) = (864.0, 864.0);
        for (p, v) in q.iter().zip(&s) {
            sim[casa(*p)] += v;
            nao[casa(*p)] += 1.0 - v;
            ts += v;
            tn += 1.0 - v;
        }
        let voto: Vec<f32> = q.iter().zip(&s).map(|(p, v)| ((sim[casa(*p)] / ts) / (nao[casa(*p)] / tn)).ln().clamp(-3.0, 3.0) + (v - 0.5) * 3.0).collect();
        let voto = borra(&voto, 1);
        // só o que encosta no topo é céu; o reflexo na água fica de fora
        let mut ligado = vec![false; n];
        let mut fila: Vec<usize> = (0..LADO).filter(|i| voto[*i] > 0.0).collect();
        fila.iter().for_each(|i| ligado[*i] = true);
        while let Some(i) = fila.pop() {
            let (x, y) = (i % LADO, i / LADO);
            for v in [(x > 0).then(|| i - 1), (x + 1 < LADO).then(|| i + 1), (y > 0).then(|| i - LADO), (y + 1 < LADO).then(|| i + LADO)].into_iter().flatten() {
                if !ligado[v] && voto[v] > 0.0 && dif(q[i], q[v]) < 0.2 {
                    ligado[v] = true;
                    fila.push(v);
                }
            }
        }
        s = voto.iter().zip(&ligado).map(|(v, l)| if *l { 1.0 / (1.0 + (-v * 2.0).exp()) } else { 0.0 }).collect();
    }
    // a cor muda no pixel da borda, que fica sem voto: o céu avança um pouco e o motor acerta o contorno
    Some(grade(&crate::pro::abre(&s, LADO, 2, true), None))
}

pub(crate) fn pele(f: &Foto) -> Option<SegMask> {
    let q = quadro(f, [0.0, 0.0, 1.0, 1.0]);
    let s: Vec<f32> = q
        .iter()
        .map(|&p| {
            let y = luma(p);
            // a faixa em que a pele de qualquer tom cai, da clara à escura
            let (cb, cr) = ((p[2] - y) * 0.564, (p[0] - y) * 0.713);
            let d = ((cb + 0.09) / 0.075).powi(2) + ((cr - 0.095) / 0.065).powi(2);
            let luz = ((y - 0.08) / 0.08).clamp(0.0, 1.0);
            (1.6 - d).clamp(0.0, 1.0) * luz
        })
        .collect();
    let s: Vec<f32> = borra(&s, 2).iter().map(|v| ((v - 0.25) * 2.0).clamp(0.0, 1.0)).collect();
    (s.iter().filter(|v| **v > 0.5).count() > s.len() / 300).then(|| grade(&s, None))
}
