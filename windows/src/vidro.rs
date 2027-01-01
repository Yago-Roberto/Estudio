//! Vidro fosco da One UI para menus e janelas: o que já foi desenhado atrás sai embaçado, com um véu por cima.
use crate::visual::Tema;
use eframe::egui::{self, *};
use eframe::{egui_glow, glow};
use glow::HasContext as _;
use std::sync::{Arc, Mutex, PoisonError};

const VERTICE: &str = "
out vec2 uv;
void main() {
    uv = vec2(float(gl_VertexID & 1) * 2.0, float(gl_VertexID >> 1) * 2.0);
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}";

// A cópia tem versões cada vez menores; ler um anel de pontos numa versão pequena dá um borrão largo e liso.
const PONTO: &str = "
precision highp float;
in vec2 uv;
out vec4 saida;
uniform sampler2D tela;
uniform vec4 veu;
uniform vec2 tam;
uniform float canto;
uniform float raio;
void main() {
    vec2 p = uv * tam;
    vec2 q = abs(p - tam * 0.5) - tam * 0.5 + canto;
    float fora = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - canto;
    float dentro = clamp(0.5 - fora, 0.0, 1.0);
    if (dentro <= 0.0) discard;
    vec3 soma = vec3(0.0);
    float peso = 0.0;
    float nivel = max(log2(raio / 5.0), 0.0);
    for (int i = 0; i < 48; i++) {
        float r = sqrt((float(i) + 0.5) / 48.0) * 2.2;
        float a = float(i) * 2.39996;
        float w = exp(-r * r * 0.9);
        soma += textureLod(tela, clamp((p + vec2(cos(a), sin(a)) * r * raio) / tam, 0.0, 1.0), nivel).rgb * w;
        peso += w;
    }
    vec3 cor = mix(soma / peso, veu.rgb, veu.a);
    saida = vec4(cor * dentro, dentro);
}";

struct Pecas {
    programa: glow::Program,
    vertices: glow::VertexArray,
    textura: glow::Texture,
}

#[derive(Clone, Default)]
struct Guardadas(Arc<Mutex<Option<Option<Pecas>>>>);

/// Monta o shader uma vez. Sem suporte na placa fica só o véu, opaco.
fn montar(gl: &glow::Context) -> Option<Pecas> {
    let versao = egui_glow::ShaderVersion::get(gl);
    if !versao.is_new_shader_interface() {
        return None;
    }
    unsafe {
        let programa = gl.create_program().ok()?;
        let mut certo = true;
        for (tipo, fonte) in [(glow::VERTEX_SHADER, VERTICE), (glow::FRAGMENT_SHADER, PONTO)] {
            let s = gl.create_shader(tipo).ok()?;
            gl.shader_source(s, &format!("{}\n{fonte}", versao.version_declaration()));
            gl.compile_shader(s);
            certo &= gl.get_shader_compile_status(s);
            gl.attach_shader(programa, s);
            gl.delete_shader(s);
        }
        gl.link_program(programa);
        if !certo || !gl.get_program_link_status(programa) {
            eprintln!("vidro: {}", gl.get_program_info_log(programa));
            gl.delete_program(programa);
            return None;
        }
        Some(Pecas { programa, vertices: gl.create_vertex_array().ok()?, textura: gl.create_texture().ok()? })
    }
}

fn desenhar(gl: &glow::Context, info: &PaintCallbackInfo, p: &Pecas, veu: Color32, canto: f32) {
    let v = info.viewport_in_pixels();
    let ppp = info.pixels_per_point;
    let [x, y, w, h] = [v.left_px, v.from_bottom_px, v.width_px, v.height_px];
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(p.textura));
        gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB8, x, y, w, h, 0);
        gl.generate_mipmap(glow::TEXTURE_2D);
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        gl.use_program(Some(p.programa));
        let u = |n: &str| gl.get_uniform_location(p.programa, n);
        let [r, g, b, a] = veu.to_srgba_unmultiplied().map(|c| c as f32 / 255.0);
        gl.uniform_1_i32(u("tela").as_ref(), 0);
        gl.uniform_4_f32(u("veu").as_ref(), r, g, b, a);
        gl.uniform_2_f32(u("tam").as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(u("canto").as_ref(), canto * ppp);
        gl.uniform_1_f32(u("raio").as_ref(), 26.0 * ppp);
        gl.bind_vertex_array(Some(p.vertices));
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
    }
}

/// Desenha `conteudo` num vidro. Vai dentro de uma janela ou menu com moldura vazia.
pub fn vidro<R>(ui: &mut Ui, t: &Tema, canto: f32, margem: Margin, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    let lugar = ui.painter().add(Shape::Noop);
    let r = egui::Frame::new().inner_margin(margem).show(ui, conteudo);
    let area = r.response.rect;
    let escuro = t.texto == Color32::WHITE;
    let veu = if escuro { Color32::from_rgba_unmultiplied(0x2E, 0x2E, 0x2E, 0xC7) } else { Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xC7) };
    let pecas = ui.data_mut(|d| d.get_temp_mut_or_default::<Guardadas>(Id::NULL).clone());
    let falhou = matches!(*pecas.0.lock().unwrap_or_else(PoisonError::into_inner), Some(None));
    let forma = if falhou {
        Shape::rect_filled(area, canto, t.foco)
    } else {
        // o recorte de pixels do egui precisa da área inteira na tela
        let funcao = egui_glow::CallbackFn::new(move |info, painter| {
            let mut g = pecas.0.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(p) = g.get_or_insert_with(|| montar(painter.gl())) {
                desenhar(painter.gl(), &info, p, veu, canto);
            }
        });
        Shape::Callback(PaintCallback { rect: area, callback: Arc::new(funcao) })
    };
    ui.painter().set(lugar, forma);
    r.inner
}

/// Janela no meio da tela, em vidro.
pub fn janela<R>(ctx: &Context, t: &Tema, nome: &str, largura: f32, conteudo: impl FnOnce(&mut Ui) -> R) -> ModalResponse<R> {
    Modal::new(Id::unique(nome)).frame(egui::Frame::NONE).backdrop_color(Color32::from_black_alpha(90)).show(ctx, |ui| {
        vidro(ui, t, 28.0, Margin::same(24), |ui| {
            ui.set_width(largura);
            conteudo(ui)
        })
    })
}

/// Linha de um menu em vidro: sem botão desenhado, só acende sob o mouse.
pub fn item(ui: &mut Ui, t: &Tema, texto: &str) -> Response {
    let g = ui.painter().layout_no_wrap(texto.into(), crate::visual::normal(14.0), t.texto);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 32.0).max(180.0), 40.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 14.0, t.toque);
    }
    ui.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, t.texto);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, texto));
    resp
}

/// Linha de menu com ícone e atalho.
pub fn item_icone(ui: &mut Ui, t: &Tema, icone: &'static str, texto: &str, atalho: &str, ligado: bool) -> Response {
    let cor = if ligado { t.texto } else { t.sub.gamma_multiply(0.6) };
    let g = ui.painter().layout_no_wrap(texto.into(), crate::visual::normal(14.0), cor);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + if atalho.is_empty() { 74.0 } else { 130.0 }).max(if atalho.is_empty() { 200.0 } else { 256.0 }), 38.0), if ligado { Sense::click() } else { Sense::hover() });
    if ligado && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(r, 14.0, t.toque);
    }
    crate::visual::icone(ui, icone, Rect::from_center_size(r.left_center() + vec2(22.0, 0.0), Vec2::splat(20.0)), 20.0, cor);
    ui.painter().galley(pos2(r.left() + 44.0, r.center().y - g.size().y / 2.0), g, cor);
    ui.painter().text(r.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, atalho, crate::visual::normal(12.0), t.sub);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ligado, texto));
    resp
}

/// O fio pontilhado que separa partes de um menu.
pub fn pontilhado(ui: &mut Ui, t: &Tema) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(256.0), 4.0), Sense::hover());
    let r = r.shrink2(vec2(12.0, 0.0));
    ui.painter().extend(Shape::dotted_line(&[r.left_center(), r.right_center()], t.sub.gamma_multiply(0.7), 4.0, 0.9));
}
