use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoApagar {
    /// Apaga o que o dedo pintou.
    Pincel,
    /// Apaga tudo o que ficou dentro da volta desenhada.
    Contorno,
    /// Apaga em linha reta, do começo ao fim do arraste: fio, poste.
    Linha,
}

/// Um trecho apagado. Os pontos são frações da foto sem corte; o raio é fração do lado maior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Apagado {
    pub pontos: Vec<[f64; 2]>,
    pub raio: f64,
}

impl Apagado {
    /// `w` e `h`: tamanho da foto, para o preenchimento do contorno sair igual nas duas direções.
    pub fn novo(modo: ModoApagar, pontos: &[[f64; 2]], raio: f64, w: f64, h: f64) -> Option<Apagado> {
        let pontos: Vec<[f64; 2]> = pontos.iter().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        let (primeiro, ultimo) = (*pontos.first()?, *pontos.last()?);
        let raio = if raio.is_finite() { raio.clamp(0.0015, 0.2) } else { return None };
        Some(match modo {
            ModoApagar::Pincel => Apagado { pontos: ligar(&pontos, raio, w, h), raio },
            ModoApagar::Linha => Apagado { pontos: ligar(&[primeiro, ultimo], raio, w, h), raio },
            ModoApagar::Contorno => preencher(&pontos, w, h),
        })
    }
}

/// O traço é uma fila de carimbos redondos: um a cada 0,4 raio, para não ficar falha entre eles.
fn ligar(p: &[[f64; 2]], raio: f64, w: f64, h: f64) -> Vec<[f64; 2]> {
    let maior = w.max(h);
    let passo = raio * maior * 0.4;
    let mut fora = vec![p[0]];
    for q in &p[1..] {
        let u = fora[fora.len() - 1];
        let n = (((q[0] - u[0]) * w).hypot((q[1] - u[1]) * h) / passo) as usize;
        fora.extend((1..=n).map(|i| [0, 1].map(|c| u[c] + (q[c] - u[c]) * i as f64 / n as f64)));
    }
    fora
}

/// Cobre o lado de dentro da volta com um traço em ziguezague, num pincel do tamanho da área.
fn preencher(p: &[[f64; 2]], w: f64, h: f64) -> Apagado {
    let maior = w.max(h);
    let q: Vec<[f64; 2]> = p.iter().map(|a| [a[0] * w / maior, a[1] * h / maior]).collect();
    let (topo, base) = q.iter().fold((f64::MAX, f64::MIN), |(a, b), c| (a.min(c[1]), b.max(c[1])));
    let (esq, dir) = q.iter().fold((f64::MAX, f64::MIN), |(a, b), c| (a.min(c[0]), b.max(c[0])));
    let raio = ((base - topo).min(dir - esq) / 6.0).clamp(0.002, 0.03);
    let mut fora = q.clone();
    fora.push(q[0]);
    let linhas = ((base - topo) / (raio * 1.4)).ceil().max(1.0) as usize;
    for i in 0..=linhas {
        let y = topo + (base - topo) * i as f64 / linhas as f64;
        let mut xs: Vec<f64> = (0..q.len())
            .filter_map(|k| {
                let (a, b) = (q[k], q[(k + 1) % q.len()]);
                ((a[1] <= y) != (b[1] <= y)).then(|| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            })
            .collect();
        xs.sort_by(f64::total_cmp);
        if let (Some(&a), Some(&b)) = (xs.first(), xs.last()) {
            fora.extend(if i % 2 == 0 { [[a, y], [b, y]] } else { [[b, y], [a, y]] });
        }
    }
    let fora: Vec<[f64; 2]> = fora.iter().map(|a| [a[0] * maior / w, a[1] * maior / h]).collect();
    Apagado { pontos: ligar(&fora, raio, w, h), raio }
}
