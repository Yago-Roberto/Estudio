//! O equalizador: cinco pontos para arrastar sobre o som da faixa, com frequência embaixo e ganho do lado.
use crate::audio::{controle, texto};
use crate::visual::*;
use eframe::egui::*;
use som::efeitos::{EQUALIZADOR, PONTOS};
use som::{CURVAS, ControleSom, Efeito};
use std::collections::BTreeMap;

/// Lugar de uma frequência no gráfico, de 0 a 1.
fn lugar(f: f32) -> f32 {
    (f / 20.0).log10() / 3.0
}
fn frequencia(p: f32) -> f32 {
    20.0 * 1000f32.powf(p)
}

fn hertz(f: f32) -> String {
    let n = f.round() as i64;
    if n >= 1000 { format!("{} {:03} Hz", n / 1000, n % 1000) } else { format!("{n} Hz") }
}

fn de(chave: &str) -> &'static ControleSom {
    EQUALIZADOR.iter().find(|c| c.chave == chave).unwrap_or(&EQUALIZADOR[0])
}

/// `ponto`: o escolhido, de 1 a 5. Devolve o que mudou e se a pessoa soltou.
pub fn equalizador(ui: &mut Ui, t: &Tema, x: &Efeito, ponto: &mut usize, espectro: &[f32], cor: Color32) -> (BTreeMap<String, f32>, bool) {
    let mut novos = BTreeMap::new();
    let mut fim = false;
    let (quadro, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::click_and_drag());
    let r = Rect::from_min_max(quadro.min + vec2(40.0, 8.0), quadro.max - vec2(10.0, 42.0));
    let onde = |i: usize| pos2(r.left() + r.width() * lugar(x.valor(&format!("f{i}"))), r.center().y - r.height() / 24.0 * x.valor(&format!("g{i}")));

    let na_mao = resp.id.with("na mao");
    if resp.is_pointer_button_down_on()
        && let Some(p) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.press_origin() } else { None })
    {
        let i = (1..=PONTOS).min_by(|a, b| onde(*a).distance(p).total_cmp(&onde(*b).distance(p))).unwrap_or(1);
        let perto = onde(i).distance(p) < 26.0;
        ui.data_mut(|d| d.insert_temp(na_mao, perto.then(|| onde(i) - p)));
        if perto {
            *ponto = i;
        }
    }
    if let (true, Some(sobra), Some(p)) = (resp.dragged(), ui.data(|d| d.get_temp::<Option<Vec2>>(na_mao)).flatten(), resp.interact_pointer_pos()) {
        let p = p + sobra;
        novos.insert(format!("f{ponto}"), frequencia(((p.x - r.left()) / r.width()).clamp(0.0, 1.0)).round());
        novos.insert(format!("g{ponto}"), (((r.center().y - p.y) / r.height() * 24.0).clamp(-12.0, 12.0) * 2.0).round() / 2.0);
    }
    fim |= resp.drag_stopped();
    if resp.double_clicked() {
        novos.insert(format!("g{ponto}"), 0.0);
        fim = true;
    }
    if resp.hover_pos().is_some_and(|h| (1..=PONTOS).any(|i| onde(i).distance(h) < 14.0)) {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, "Curva do equalizador, de 20 Hz a 20 kHz"));

    let p = ui.painter();
    let fio = Stroke::new(1.0, Color32::from_gray(0x3F));
    let dentro = ui.painter_at(r);
    if !espectro.is_empty() {
        let mut m = Mesh::default();
        let c = cor.gamma_multiply(0.22);
        for (i, v) in espectro.iter().enumerate() {
            let x = r.left() + r.width() * i as f32 / (espectro.len() - 1).max(1) as f32;
            m.colored_vertex(pos2(x, r.bottom()), c);
            m.colored_vertex(pos2(x, r.bottom() - r.height() * v.clamp(0.0, 1.0) * 0.95), c);
            if i > 0 {
                let k = i as u32 * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1);
            }
        }
        dentro.add(Shape::mesh(m));
    }
    for g in [12, 6, 0, -6, -12] {
        let y = r.center().y - r.height() / 24.0 * g as f32;
        if g == 0 {
            p.extend(Shape::dashed_line(&[pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, Color32::from_gray(0x8A)), 4.0, 4.0));
        } else {
            p.hline(r.x_range(), y, fio);
        }
        let s = if g > 0 { format!("+{g}") } else { g.to_string().replace('-', "−") };
        p.text(pos2(r.left() - 7.0, y), Align2::RIGHT_CENTER, s, normal(11.0), t.sub);
    }
    for (f, s) in [(20.0, "20"), (100.0, "100"), (1000.0, "1 k"), (10_000.0, "10 k"), (20_000.0, "")] {
        let x = r.left() + r.width() * lugar(f);
        p.vline(x, r.y_range(), fio);
        p.text(pos2(x, r.bottom() + 11.0), Align2::CENTER_CENTER, s, normal(11.0), t.sub);
    }
    p.text(pos2(r.center().x, r.bottom() + 30.0), Align2::CENTER_CENTER, "Frequência (Hz)", normal(11.0), t.sub);
    let g = p.layout_no_wrap("Ganho (dB)".into(), normal(11.0), t.sub);
    p.add(epaint::TextShape::new(pos2(quadro.left(), r.center().y + g.size().x / 2.0), g, t.sub).with_angle(-std::f32::consts::FRAC_PI_2));
    let curva = x.curva(160);
    let n = curva.len().max(2) - 1;
    dentro.add(Shape::line(curva.iter().enumerate().map(|(i, g)| pos2(r.left() + r.width() * i as f32 / n as f32, r.center().y - r.height() / 24.0 * g)).collect(), Stroke::new(2.4, Color32::WHITE)));
    for i in 1..=PONTOS {
        p.circle_filled(onde(i), 8.5, Color32::BLACK);
        p.circle_filled(onde(i), 6.5, if i == *ponto { AMARELO } else { Color32::WHITE });
    }

    let pronta = x.curva_pronta();
    ui.horizontal_wrapped(|ui| {
        for (i, (nome, _)) in CURVAS.iter().enumerate() {
            if opcao(ui, t, "", nome, vec2(0.0, 36.0), pronta == Some(i)).clicked() {
                novos = Efeito::valores_da_curva(i);
                fim = true;
            }
        }
    });
    let mut por = |chave: String, r: Option<(f32, bool, bool)>| {
        if let Some((v, mudou, solta)) = r {
            if mudou {
                novos.insert(chave, v);
            }
            fim |= solta;
        }
    };
    let k = format!("f{ponto}");
    let f = x.valor(&k);
    let c = de(&format!("g{ponto}"));
    por(c.chave.into(), controle(ui, t, &format!("Ganho em {}", hertz(f)), c, x.valor(c.chave)));
    // a frequência anda como o ouvido: cada pedaço da régua multiplica
    let mut v = lugar(f) as f64 * 200.0;
    let (mudou, solta) = deslizante(ui, t, "Frequência", &mut v, [0.0, 200.0], lugar(de(&k).padrao) as f64 * 200.0, hertz(f));
    por(k, Some((frequencia(v as f32 / 200.0).round(), mudou, solta)));
    let c = de(&format!("l{ponto}"));
    por(c.chave.into(), controle(ui, t, "Largura", c, x.valor(c.chave)));
    for (chave, parado) in [("corte", 20.0), ("teto", 20_000.0)] {
        let c = de(chave);
        let v = x.valor(chave);
        let k = c.passo as f64;
        let mut q = v as f64 / k;
        let nome = if v == parado { "Desligado".into() } else { texto(c, v) };
        let (mudou, solta) = deslizante(ui, t, c.nome, &mut q, [c.min as f64 / k, c.max as f64 / k], c.padrao as f64 / k, nome);
        por(chave.into(), Some(((q * k) as f32, mudou, solta)));
    }
    (novos, fim)
}
