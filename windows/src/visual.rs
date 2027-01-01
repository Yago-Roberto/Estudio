//! Cores, medidas e peças da tela no jeito da One UI.
use crate::icones;
use eframe::egui::{self, *};

#[derive(Clone, Copy)]
pub struct Tema {
    pub fundo: Color32,
    pub cartao: Color32,
    pub foco: Color32,
    pub alto: Color32,
    pub trilha: Color32,
    pub texto: Color32,
    pub sub: Color32,
    pub destaque: Color32,
    pub sobre: Color32,
    pub toque: Color32,
}

const fn cinza(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

pub const ESCURO: Tema = Tema {
    fundo: Color32::BLACK,
    cartao: cinza(0x1A),
    foco: cinza(0x25),
    alto: cinza(0x30),
    trilha: cinza(0x3B),
    texto: Color32::WHITE,
    sub: cinza(0xA3),
    destaque: Color32::from_rgb(0x96, 0xB4, 0xFA),
    sobre: Color32::from_rgb(0x0B, 0x1B, 0x3D),
    toque: Color32::from_rgba_premultiplied(24, 24, 24, 24),
};

pub const CLARO: Tema = Tema {
    fundo: cinza(0xF2),
    cartao: cinza(0xFA),
    foco: cinza(0xFA),
    alto: cinza(0xE6),
    trilha: cinza(0xD5),
    texto: Color32::BLACK,
    sub: cinza(0x63),
    destaque: Color32::from_rgb(0x29, 0x41, 0x73),
    sobre: Color32::WHITE,
    toque: Color32::from_rgba_premultiplied(0, 0, 0, 18),
};

pub fn normal(t: f32) -> FontId {
    FontId::proportional(t)
}

pub fn forte(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("forte".into()))
}

/// Usa a letra do Windows. Fora dele (só nos testes) fica a que vem no egui.
pub fn preparar(ctx: &Context) {
    egui_extras::install_image_loaders(ctx);
    let mut f = FontDefinitions::default();
    let pasta = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let mut por = |arquivos: &[String], nome: &str, familia: FontFamily| {
        let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let lista = f.families.entry(familia).or_insert(base);
        if let Some(b) = arquivos.iter().find_map(|a| std::fs::read(a).ok()) {
            lista.insert(0, nome.to_owned());
            f.font_data.insert(nome.to_owned(), FontData::from_owned(b).into());
        }
    };
    let teste = |n: &str| std::env::var("ESTUDIO_FONTES").map(|p| format!("{p}/{n}")).unwrap_or_default();
    por(&[pasta.clone() + "segoeui.ttf", teste("normal.ttf")], "normal", FontFamily::Proportional);
    por(&[pasta + "seguisb.ttf", teste("forte.ttf")], "forte", FontFamily::Name("forte".into()));
    ctx.set_fonts(f);
}

pub fn aplicar(ctx: &Context, t: &Tema) {
    let mut v = if t.texto == Color32::WHITE { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.fundo;
    v.window_fill = t.cartao;
    v.override_text_color = Some(t.texto);
    v.selection.bg_fill = t.destaque.gamma_multiply(0.4);
    v.popup_shadow = Shadow::NONE;
    v.window_corner_radius = 16.into();
    v.menu_corner_radius = 16.into();
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.scroll = style::ScrollStyle::floating();
        s.text_styles.insert(TextStyle::Body, normal(13.0));
        s.text_styles.insert(TextStyle::Button, normal(13.0));
        s.interaction.tooltip_delay = 0.4;
        s.interaction.selectable_labels = false;
    });
}

/// Desenha um ícone no meio de `r`.
pub fn icone(ui: &Ui, nome: &'static str, r: Rect, lado: f32, cor: Color32) {
    let uri = format!("bytes://{nome}.svg");
    let caminhos: String = icones::tracos(nome).iter().map(|d| format!(r##"<path d="{d}" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##)).collect();
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{caminhos}</svg>"#);
    Image::from_bytes(uri, svg.into_bytes()).tint(cor).paint_at(ui, Rect::from_center_size(r.center(), Vec2::splat(lado)));
}

fn foco(ui: &Ui, r: &Response, raio: f32, t: &Tema) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect, raio, Stroke::new(2.0, t.destaque), StrokeKind::Outside);
    }
}

fn anunciar(r: &Response, ligado: bool, marcado: Option<bool>, nome: &str) {
    r.widget_info(|| match marcado {
        Some(m) => WidgetInfo::selected(accesskit::Role::Button, ligado, m, nome),
        None => WidgetInfo::labeled(accesskit::Role::Button, ligado, nome),
    });
}

/// Botão redondo só com o ícone; o nome aparece ao parar o ponteiro em cima.
pub fn redondo(ui: &mut Ui, t: &Tema, nome_icone: &'static str, nome: &str, lado: f32, marcado: bool, ligado: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(lado), if ligado { Sense::click() } else { Sense::hover() });
    let cor = if !ligado { t.sub.gamma_multiply(0.5) } else { t.texto };
    if marcado || (ligado && resp.hovered()) {
        ui.painter().rect_filled(r, lado / 2.0, t.toque);
    }
    icone(ui, nome_icone, r, if lado > 42.0 { 22.0 } else { 20.0 }, cor);
    foco(ui, &resp, lado / 2.0, t);
    anunciar(&resp, ligado, None, nome);
    resp.on_hover_text(nome)
}

/// Botão em pílula, com ícone (ou sem, com `""`). `largura` 0 acompanha o texto.
#[allow(clippy::too_many_arguments)]
pub fn pilula(ui: &mut Ui, nome_icone: &'static str, texto: &str, fonte: FontId, tam: Vec2, fundo: Color32, cor: Color32, t: &Tema, marcado: Option<bool>) -> Response {
    let g = ui.painter().layout_no_wrap(texto.into(), fonte, cor);
    let ic = if nome_icone.is_empty() { 0.0 } else { 27.0 };
    let conteudo = g.size().x + ic;
    let w = if tam.x > 0.0 { tam.x } else { conteudo + if ic > 0.0 { 27.0 } else { 40.0 } };
    let (r, resp) = ui.allocate_exact_size(vec2(w, tam.y), Sense::click());
    ui.painter().rect_filled(r, tam.y / 2.0, fundo);
    if resp.hovered() {
        ui.painter().rect_filled(r, tam.y / 2.0, t.toque);
    }
    let x = r.center().x - conteudo / 2.0;
    if ic > 0.0 {
        icone(ui, nome_icone, Rect::from_center_size(pos2(x + 10.0, r.center().y), Vec2::splat(20.0)), 20.0, cor);
    }
    ui.painter().galley(pos2(x + ic, r.center().y - g.size().y / 2.0), g, cor);
    foco(ui, &resp, tam.y / 2.0, t);
    anunciar(&resp, true, marcado, texto);
    resp
}

/// Opção de uma lista: preenchida com a cor de destaque quando escolhida.
pub fn opcao(ui: &mut Ui, t: &Tema, nome_icone: &'static str, texto: &str, tam: Vec2, sim: bool) -> Response {
    let (fundo, cor) = if sim { (t.destaque, t.sobre) } else { (t.alto, t.texto) };
    pilula(ui, nome_icone, texto, normal(13.0), tam, fundo, cor, t, Some(sim))
}

/// Controle deslizante da One UI. Dois cliques voltam para `padrao`; as setas do teclado andam de 1 em 1.
/// Devolve (mudou agora, terminou de mexer).
pub fn deslizante(ui: &mut Ui, t: &Tema, nome: &str, v: &mut f64, faixa: [f64; 2], padrao: f64, texto: String) -> (bool, bool) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
    let area = Rect::from_min_max(pos2(r.left(), r.top() + 16.0), r.max);
    let resp = ui.interact(area, ui.scope_id().with(("deslizante", nome)), Sense::click_and_drag());
    let p = ui.painter();
    p.text(r.left_top(), Align2::LEFT_TOP, nome, normal(12.5), t.texto);
    p.text(r.right_top(), Align2::RIGHT_TOP, texto, normal(12.5), t.sub);
    let y = r.top() + 29.0;
    let (x0, x1) = (r.left() + 9.0, r.right() - 9.0);
    let antes = *v;
    let mut fim = false;
    if resp.double_clicked() {
        *v = padrao;
        fim = true;
    } else if (resp.dragged() || resp.clicked())
        && let Some(m) = resp.interact_pointer_pos()
    {
        let k = ((m.x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64;
        *v = (faixa[0] + k * (faixa[1] - faixa[0])).round();
        // gruda no valor de fábrica quando passa bem perto
        if (*v - padrao).abs() <= (faixa[1] - faixa[0]) * 0.012 {
            *v = padrao;
        }
        fim = resp.clicked();
    }
    if resp.clicked() || resp.drag_started() {
        resp.request_focus();
    }
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        let passo = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
        if passo != 0.0 {
            *v = (*v + passo).clamp(faixa[0], faixa[1]);
            fim = true;
        }
    }
    let px = |v: f64| x0 + ((v - faixa[0]) / (faixa[1] - faixa[0])) as f32 * (x1 - x0);
    let (zero, aqui) = (px(padrao), px(*v));
    let p = ui.painter();
    p.rect_filled(Rect::from_min_max(pos2(x0 - 7.0, y - 2.0), pos2(x1 + 7.0, y + 2.0)), 2.0, t.trilha);
    p.rect_filled(Rect::from_min_max(pos2(zero.min(aqui), y - 2.0), pos2(zero.max(aqui), y + 2.0)), 2.0, t.destaque);
    p.circle(pos2(aqui, y), 7.5, t.cartao, Stroke::new(3.0, t.destaque));
    foco(ui, &resp, 8.0, t);
    let valor = *v;
    resp.widget_info(|| WidgetInfo::slider(true, valor, nome));
    (*v != antes, fim || resp.drag_stopped())
}

/// Linha que abre e fecha um grupo.
pub fn cabecalho(ui: &mut Ui, t: &Tema, nome: &str, aberto: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, nome, forte(13.0), t.texto);
    let s = Rect::from_center_size(pos2(r.right() - 8.0, r.center().y), Vec2::splat(16.0));
    let c = s.center();
    let pontos = if aberto { [c + vec2(-4.0, 2.0), c + vec2(0.0, -2.0), c + vec2(4.0, 2.0)] } else { [c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)] };
    ui.painter().add(Shape::line(pontos.to_vec(), Stroke::new(1.5, t.sub)));
    foco(ui, &resp, 8.0, t);
    anunciar(&resp, true, Some(aberto), nome);
    resp.clicked()
}

pub fn cartao<R>(ui: &mut Ui, t: &Tema, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(t.cartao)
        .corner_radius(22)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            conteudo(ui)
        })
        .inner
}

/// Onde uma imagem `w` × `h` cabe inteira e centrada.
pub fn encaixar(area: Rect, w: f32, h: f32) -> Rect {
    let k = (area.width() / w).min(area.height() / h);
    Rect::from_center_size(area.center(), vec2(w * k, h * k))
}

/// A parte da imagem que preenche o quadro sem distorcer.
pub fn preencher(quadro: Vec2, w: f32, h: f32) -> Rect {
    let k = (quadro.x / w).max(quadro.y / h);
    Rect::from_center_size(pos2(0.5, 0.5), vec2(quadro.x / (w * k), quadro.y / (h * k)))
}

/// O amarelo do que está escolhido nas linhas do tempo.
pub const AMARELO: Color32 = Color32::from_rgb(0xFF, 0xD0, 0x3B);

/// A chave de ligar da One UI. Devolve se foi clicada.
pub fn chave(ui: &Ui, t: &Tema, r: Rect, nome: &str, sim: bool) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("chave", nome, r.top() as i32)), Sense::click());
    let k = ui.ctx().animate_bool(resp.id, sim);
    ui.painter().rect_filled(r, r.height() / 2.0, t.trilha.lerp_to_gamma(t.destaque, k));
    let x = r.left() + 13.0 + (r.width() - 26.0) * k;
    ui.painter().circle_filled(pos2(x, r.center().y), 10.0, cinza(0xA3).lerp_to_gamma(t.sobre, k));
    foco(ui, &resp, r.height() / 2.0, t);
    resp.widget_info(|| WidgetInfo::selected(accesskit::Role::Switch, true, sim, nome));
    resp.clicked()
}
