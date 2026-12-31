//! O fundo dos editores: duas manchas de luz com a cor da imagem, que se mexem devagar no pé da janela.
use crate::visual::Tema;
use eframe::egui::*;
use std::f32::consts::TAU;

/// O roxo azulado de quando a imagem não tem cor, como nas telas da One UI.
pub const SEM_COR: [f32; 3] = [0.29, 0.25, 0.77];

/// A cor que mais chama atenção na imagem: as vivas pesam mais que as cinzas.
pub fn cor_de(i: &ColorImage) -> [f32; 3] {
    let (mut soma, mut peso) = ([0.0f32; 3], 0.0f32);
    for p in i.pixels.iter().step_by((i.pixels.len() / 900).max(1) | 1) {
        let c = [p.r(), p.g(), p.b()].map(|v| v as f32 / 255.0);
        let w = 0.05 + croma(c).powi(2) * 4.0;
        (0..3).for_each(|k| soma[k] += c[k] * w);
        peso += w;
    }
    if peso == 0.0 {
        return SEM_COR;
    }
    let c = soma.map(|v| v / peso);
    let k = (croma(c) / 0.12).min(1.0);
    // a média de uma foto sai apagada: a cor vai viva para o fundo, e só o tom é o dela
    let mut h = ecolor::Hsva::from(Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8));
    (h.s, h.v) = (h.s.clamp(0.75, 0.95), h.v.max(0.6));
    let viva = Color32::from(h);
    let viva = [viva.r(), viva.g(), viva.b()].map(|v| v as f32 / 255.0);
    [0, 1, 2].map(|i| SEM_COR[i] + (viva[i] - SEM_COR[i]) * k)
}

fn croma(c: [f32; 3]) -> f32 {
    c.iter().copied().fold(0.0, f32::max) - c.iter().copied().fold(1.0, f32::min)
}

fn mancha(p: &Painter, centro: Pos2, raio: f32, c: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(centro, c.gamma_multiply(0.46));
    let voltas = [(0.28, 0.35), (0.55, 0.2), (0.78, 0.08), (1.0, 0.0)];
    let n = 64u32;
    for (v, (k, alfa)) in voltas.into_iter().enumerate() {
        for i in 0..n {
            m.colored_vertex(centro + Vec2::angled(i as f32 / n as f32 * TAU) * raio * k, c.gamma_multiply(alfa));
        }
        let (aqui, antes) = (1 + v as u32 * n, 1 + (v as u32).wrapping_sub(1).wrapping_mul(n));
        for i in 0..n {
            let j = (i + 1) % n;
            if v == 0 {
                m.add_triangle(0, aqui + i, aqui + j);
            } else {
                m.add_triangle(antes + i, aqui + i, aqui + j);
                m.add_triangle(antes + i, aqui + j, antes + j);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// `cor` anda aos poucos até `alvo`, para a troca de foto não piscar.
pub fn pintar(ui: &Ui, r: Rect, cor: &mut [f32; 3], alvo: [f32; 3]) {
    let (agora, dt, foco) = ui.input(|i| (i.time, i.stable_dt.min(0.1), i.focused));
    let k = (dt * 5.0).min(1.0);
    (0..3).for_each(|i| cor[i] += (alvo[i] - cor[i]) * k);
    let c = Color32::from_rgb((cor[0] * 255.0) as u8, (cor[1] * 255.0) as u8, (cor[2] * 255.0) as u8);
    let mut v = ecolor::Hsva::from(c);
    (v.h, v.s) = ((v.h + 38.0 / 360.0) % 1.0, v.s * 0.8);
    let a = (agora / 12.0).fract() as f32 * TAU;
    let base = r.width().min(r.height() * 0.95);
    let p = ui.painter();
    let em = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + r.height() * y);
    mancha(p, em(0.74 + 0.08 * a.cos(), 0.94 + 0.02 * a.sin()), base * (0.78 + 0.05 * a.sin()), c);
    mancha(p, em(0.24 + 0.07 * a.sin(), 0.96 + 0.02 * a.cos()), base * (0.7 + 0.05 * a.cos()), v.into());
    // com a janela atrás de outra a luz fica parada, sem gastar bateria
    if foco {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(66));
    }
}

/// O tema dos editores: painéis um pouco transparentes, para a luz passar.
pub fn por_cima(t: &Tema) -> Tema {
    Tema { cartao: t.cartao.gamma_multiply(0.78), ..*t }
}
