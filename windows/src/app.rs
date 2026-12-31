//! O app: início com os projetos recentes, e o editor.
use crate::editor::{Editor, Ferramenta, Saida};
use crate::trabalho::{Aviso, Oficina, imagem_de_arquivo};
use crate::visual::*;
use eframe::egui::{self, *};
use nucleo::{Projeto, Projetos, Sessao};
use std::collections::HashMap;
use std::path::PathBuf;

fn pasta() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(PathBuf::from);
    base.unwrap_or_else(|| std::env::temp_dir()).join("Estudio")
}

pub struct App {
    oficina: Oficina,
    projetos: Projetos,
    lista: Vec<Projeto>,
    capas: HashMap<String, (u64, TextureHandle)>,
    editor: Option<Editor>,
    no_inicio: bool,
    abrindo: Option<Ferramenta>,
    escolhendo: Option<Ferramenta>,
    busca: String,
    recado: Option<(String, f64)>,
    tema: Option<Color32>,
}

impl App {
    pub fn novo(ctx: &Context, foto: Option<PathBuf>) -> App {
        preparar(ctx);
        let projetos = Projetos::em(pasta());
        let mut app = App {
            oficina: Oficina::nova(ctx, pasta()),
            lista: projetos.lista(),
            projetos,
            capas: HashMap::new(),
            editor: None,
            no_inicio: true,
            abrindo: None,
            escolhendo: None,
            busca: String::new(),
            recado: None,
            tema: None,
        };
        if let Some(f) = foto {
            app.abrir(f, Ferramenta::Ajustes);
        }
        app
    }

    fn abrir(&mut self, caminho: PathBuf, f: Ferramenta) {
        if self.abrindo.is_some() {
            return;
        }
        self.guardar();
        let caminho = std::path::absolute(&caminho).unwrap_or(caminho);
        // o que ainda está na fila para gravar vale mais que o arquivo
        let origem = caminho.to_string_lossy().into_owned();
        let ajustes = self.editor.as_ref().filter(|e| e.origem == origem).map(|e| e.sessao.ajustes.clone()).or_else(|| self.projetos.ajustes(&origem));
        self.abrindo = Some(f);
        self.oficina.abrir(caminho, ajustes.unwrap_or_default());
    }

    fn guardar(&mut self) {
        if let Some(e) = &mut self.editor {
            e.guardar(&self.oficina);
        }
    }

    fn escolher(&mut self, f: Ferramenta) {
        if self.escolhendo.is_none() && self.abrindo.is_none() {
            self.escolhendo = Some(f);
            self.oficina.escolher();
        }
    }

    fn avisar(&mut self, ctx: &Context, texto: impl Into<String>) {
        self.recado = Some((texto.into(), ctx.input(|i| i.time) + 4.0));
    }

    fn receber(&mut self, ctx: &Context) {
        while let Ok(a) = self.oficina.recebe.try_recv() {
            match a {
                Aviso::Escolhida(c) => {
                    let f = self.escolhendo.take().unwrap_or(Ferramenta::Ajustes);
                    if let Some(c) = c {
                        self.abrir(c, f);
                    }
                }
                Aviso::Aberta { origem, foto, ajustes } => {
                    let f = self.abrindo.take().unwrap_or(Ferramenta::Ajustes);
                    match foto {
                        Ok(foto) => {
                            let mut e = Editor::novo(origem, Sessao::com(*foto, ajustes), f);
                            e.guardar(&self.oficina);
                            self.editor = Some(e);
                            self.no_inicio = false;
                        }
                        Err(e) => self.avisar(ctx, e),
                    }
                }
                Aviso::Guardado(r) => {
                    self.lista = self.projetos.lista();
                    if let Err(e) = r {
                        self.avisar(ctx, e);
                    }
                }
                Aviso::Exportada(r) => {
                    if let Some(e) = &mut self.editor {
                        e.exportando = false;
                    }
                    match r {
                        Ok(p) => self.avisar(ctx, format!("Salva em {}", p.display())),
                        Err(e) => self.avisar(ctx, e),
                    }
                }
                Aviso::Destino(d) => {
                    if let Some(e) = &mut self.editor
                        && let Err(m) = e.exportar_em(d, &self.oficina)
                    {
                        self.avisar(ctx, m);
                    }
                }
                outro => {
                    if let Some(e) = &mut self.editor {
                        e.receber(ctx, outro);
                    }
                }
            }
        }
    }

    fn teclas(&mut self, ctx: &Context) {
        let solta = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| p.is_file()));
        if let Some(c) = solta {
            self.abrir(c, Ferramenta::Ajustes);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.escolher(Ferramenta::Ajustes);
        }
    }

    fn trilho(&mut self, ui: &mut Ui, t: &Tema) {
        if redondo(ui, t, "inicio", "Início", 44.0, self.no_inicio, true).clicked() {
            self.guardar();
            self.no_inicio = true;
        }
        let dica = if self.editor.is_some() { "Foto" } else { "Abra uma foto para editar" };
        if redondo(ui, t, "foto", dica, 44.0, !self.no_inicio, self.editor.is_some()).clicked() {
            self.no_inicio = false;
        }
    }

    fn inicio(&mut self, ui: &mut Ui, t: &Tema) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let largura = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2((largura - 340.0).max(140.0), 44.0), Sense::hover());
            ui.painter().text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "Estúdio", forte(26.0), t.texto);
            let (r, _) = ui.allocate_exact_size(vec2(320.0, 44.0), Sense::hover());
            ui.painter().rect_filled(r, 22.0, t.alto);
            icone(ui, "busca", Rect::from_center_size(r.left_center() + vec2(26.0, 0.0), Vec2::splat(20.0)), 20.0, t.texto);
            let campo = Rect::from_min_max(r.min + vec2(46.0, 13.0), r.max - vec2(16.0, 9.0));
            ui.put(campo, TextEdit::singleline(&mut self.busca).frame(egui::Frame::NONE).font(normal(14.0)).hint_text("Pesquisar projetos"));
        });
        ui.add_space(6.0);
        let w = (ui.available_width() - 20.0) / 2.0;
        ui.horizontal(|ui| {
            for (ic, nome, sub, f) in [("foto", "Editar foto", "RAW, JPEG, PNG e HEIC", Ferramenta::Ajustes), ("apagar", "Apagar objeto", "Pessoas, fios, postes e manchas", Ferramenta::Apagar)] {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 84.0), Sense::click());
                ui.painter().rect_filled(r, 26.0, t.cartao);
                if resp.hovered() {
                    ui.painter().rect_filled(r, 26.0, t.toque);
                }
                icone(ui, ic, Rect::from_center_size(r.left_center() + vec2(37.0, 0.0), Vec2::splat(30.0)), 30.0, t.destaque);
                ui.painter().text(r.left_center() + vec2(68.0, -9.0), Align2::LEFT_CENTER, nome, forte(15.0), t.texto);
                ui.painter().text(r.left_center() + vec2(68.0, 11.0), Align2::LEFT_CENTER, sub, normal(13.0), t.sub);
                resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, nome));
                if resp.clicked() {
                    self.escolher(f);
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("Projetos recentes").font(forte(14.0)).color(t.sub));
        });
        let busca = self.busca.trim().to_lowercase();
        let visiveis: Vec<Projeto> = self.lista.iter().filter(|p| p.nome.to_lowercase().contains(&busca)).cloned().collect();
        if visiveis.is_empty() {
            let texto = if self.lista.is_empty() { "Suas edições aparecem aqui.\nAbra uma foto ou arraste uma para esta janela." } else { "Nenhum projeto com esse nome." };
            let r = ui.available_rect_before_wrap();
            let g = ui.painter().layout(texto.into(), normal(14.0), t.sub, 420.0);
            ui.painter().galley(r.center() - g.size() / 2.0, g, t.sub);
            return;
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let largura = ui.available_width() - 4.0;
            let colunas = ((largura + 14.0) / 244.0).floor().max(1.0);
            let w = (largura - 14.0 * (colunas - 1.0)) / colunas;
            for linha in visiveis.chunks(colunas as usize) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    linha.iter().for_each(|p| self.cartao_projeto(ui, t, p, w));
                });
                ui.add_space(12.0);
            }
        });
    }

    fn cartao_projeto(&mut self, ui: &mut Ui, t: &Tema, p: &Projeto, w: f32) {
        let h = (w / 1.5).round();
        let (r, resp) = ui.allocate_exact_size(vec2(w, h + 44.0), Sense::click());
        if !ui.is_rect_visible(r) {
            return;
        }
        let quadro = Rect::from_min_size(r.min, vec2(w, h));
        if self.capas.get(&p.origem).is_none_or(|c| c.0 != p.quando)
            && let Some(img) = imagem_de_arquivo(&self.projetos.miniatura(&p.origem))
        {
            let tex = ui.ctx().load_texture(&p.origem, img, TextureOptions::LINEAR);
            self.capas.insert(p.origem.clone(), (p.quando, tex));
        }
        ui.painter().rect_filled(quadro, 22.0, t.alto);
        if let Some((_, tex)) = self.capas.get(&p.origem) {
            let s = tex.size_vec2();
            Image::from_texture(tex).uv(preencher(quadro.size(), s.x, s.y)).corner_radius(22).paint_at(ui, quadro);
        }
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_stroke(quadro, 22.0, Stroke::new(2.0, t.destaque), StrokeKind::Inside);
        }
        let corta = |s: &str, f: FontId, cor| {
            let mut j = text::LayoutJob::simple_singleline(s.into(), f, cor);
            j.wrap = text::TextWrapping::truncate_at_width(w - 12.0);
            ui.painter().layout_job(j)
        };
        ui.painter().galley(pos2(r.left() + 6.0, quadro.bottom() + 7.0), corta(&p.nome, forte(14.0), t.texto), t.texto);
        ui.painter().galley(pos2(r.left() + 6.0, quadro.bottom() + 25.0), corta(&quando(p.quando), normal(12.0), t.sub), t.sub);
        resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, &p.nome));
        if resp.clicked() {
            self.abrir(PathBuf::from(&p.origem), Ferramenta::Ajustes);
        }
        resp.context_menu(|ui| {
            if ui.button("Tirar da lista").on_hover_text("Os ajustes são esquecidos. A foto original continua onde está.").clicked() {
                self.oficina.tirar(p.origem.clone());
                if self.editor.as_ref().is_some_and(|e| e.origem == p.origem) {
                    self.editor = None;
                }
                ui.close();
            }
        });
    }
}

/// "hoje", "ontem" ou há quantos dias, pela conta de 24 horas.
fn quando(s: u64) -> String {
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match agora.saturating_sub(s) {
        0..60 => "Agora".into(),
        d @ 60..3600 => format!("Há {} min", d / 60),
        d @ 3600..86_400 => format!("Há {} h", d / 3600),
        d => match d / 86_400 {
            1 => "Há 1 dia".into(),
            n => format!("Há {n} dias"),
        },
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receber(&ctx);
        self.teclas(&ctx);
        // a edição de foto é sempre no escuro, para a cor não enganar; o início segue o Windows
        let t = if self.no_inicio && ctx.system_theme() == Some(Theme::Light) { CLARO } else { ESCURO };
        if self.tema != Some(t.fundo) {
            self.tema = Some(t.fundo);
            aplicar(&ctx, &t);
        }
        let tudo = ui.max_rect();
        ui.painter().rect_filled(tudo, 0.0, t.fundo);
        let trilho = Rect::from_min_max(tudo.min + vec2(8.0, 8.0), pos2(tudo.left() + 52.0, tudo.bottom()));
        ui.scope_builder(UiBuilder::new().max_rect(trilho), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            self.trilho(ui, &t);
        });
        let corpo = Rect::from_min_max(pos2(tudo.left() + 60.0, tudo.top() + if self.no_inicio { 0.0 } else { 8.0 }), tudo.max - vec2(12.0, 12.0));
        ui.scope_builder(UiBuilder::new().max_rect(corpo), |ui| {
            if self.no_inicio || self.editor.is_none() {
                self.inicio(ui, &t);
            } else if let Some(e) = &mut self.editor
                && e.tela(ui, &t, &self.oficina) == Saida::Inicio
            {
                self.guardar();
                self.no_inicio = true;
            }
        });
        let abrindo = self.abrindo.map(|_| "Abrindo a foto…".to_owned());
        let agora = ctx.input(|i| i.time);
        if self.recado.as_ref().is_some_and(|r| r.1 <= agora) {
            self.recado = None;
        }
        if let Some(texto) = abrindo.or_else(|| self.recado.as_ref().map(|r| r.0.clone())) {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("recado")));
            let g = p.layout(texto, normal(14.0), Color32::WHITE, tudo.width() - 160.0);
            let r = Rect::from_center_size(pos2(tudo.center().x, tudo.bottom() - 60.0), g.size() + vec2(40.0, 24.0));
            p.rect_filled(r, 22.0, Color32::from_rgb(0x3B, 0x3B, 0x3B));
            p.galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.guardar();
        self.oficina.terminar();
    }
}
