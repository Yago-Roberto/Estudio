//! O app: início com os projetos recentes, o editor de foto e o de vídeo.
use crate::editor::{Editor, Ferramenta, Saida};
use crate::tocador::{SONS, VIDEOS, extensao};
use crate::trabalho::{Aviso, Oficina, imagem_de_arquivo};
use crate::video::EditorVideo;
use crate::visual::*;
use eframe::egui::{self, *};
use nucleo::{FilmeGuardado, Filmes, Projeto, Projetos, Sessao};
use std::collections::HashMap;
use std::path::PathBuf;

fn pasta() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(PathBuf::from);
    base.unwrap_or_else(|| std::env::temp_dir()).join("Estudio")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lugar {
    Inicio,
    Foto,
    Video,
}

/// Um cartão da lista de recentes.
enum Recente {
    Foto(Projeto),
    Video(FilmeGuardado),
}

impl Recente {
    fn nome(&self) -> &str {
        match self {
            Recente::Foto(p) => &p.nome,
            Recente::Video(f) => &f.nome,
        }
    }
    fn quando(&self) -> u64 {
        match self {
            Recente::Foto(p) => p.quando,
            Recente::Video(f) => f.quando,
        }
    }
}

pub struct App {
    oficina: Oficina,
    projetos: Projetos,
    filmes: Filmes,
    lista: Vec<Recente>,
    capas: HashMap<String, (u64, TextureHandle)>,
    editor: Option<Editor>,
    video: Option<EditorVideo>,
    lugar: Lugar,
    abrindo: Option<Ferramenta>,
    escolhendo: Option<Ferramenta>,
    busca: String,
    recado: Option<(String, f64)>,
    era_pro: Option<bool>,
    brilho: [f32; 3],
    tema: Option<Color32>,
}

impl App {
    pub fn novo(ctx: &Context, foto: Option<PathBuf>) -> App {
        preparar(ctx);
        let projetos = Projetos::em(pasta());
        let mut app = App {
            oficina: Oficina::nova(ctx, pasta()),
            lista: Vec::new(),
            projetos,
            filmes: Filmes::em(pasta().join("filmes")),
            capas: HashMap::new(),
            editor: None,
            video: None,
            lugar: Lugar::Inicio,
            abrindo: None,
            escolhendo: None,
            busca: String::new(),
            recado: None,
            era_pro: None,
            brilho: crate::brilho::SEM_COR,
            tema: None,
        };
        app.recentes();
        if let Some(f) = foto {
            if extensao(&f, VIDEOS) {
                app.abrir_video(ctx, None);
                app.video.iter_mut().for_each(|v| v.acrescentar(vec![f.clone()]));
            } else {
                app.abrir(f, Ferramenta::Ajustes);
            }
        }
        app
    }

    fn recentes(&mut self) {
        self.lista = self.projetos.lista().into_iter().map(Recente::Foto).chain(self.filmes.lista().into_iter().map(Recente::Video)).collect();
        self.lista.sort_by_key(|r| std::cmp::Reverse(r.quando()));
    }

    /// Abre um projeto guardado, ou começa um novo.
    fn abrir_video(&mut self, ctx: &Context, id: Option<&str>) {
        self.guardar();
        if id.is_none() || self.video.as_ref().map(|v| v.id.as_str()) != id {
            // fecha o anterior antes: ele espera a gravação terminar
            self.video = None;
            let (id, nome, filme) = match id.map(|i| self.filmes.abrir(i)) {
                Some(Ok(f)) => (f.id, f.nome, f.filme),
                Some(Err(e)) => return self.avisar(ctx, e),
                None => (self.filmes.novo_id(), "Vídeo sem nome".into(), Default::default()),
            };
            self.video = Some(EditorVideo::novo(ctx, pasta().join("filmes"), id, nome, filme));
        }
        self.lugar = Lugar::Video;
    }

    fn sair(&mut self) {
        self.guardar();
        if let Some(v) = &mut self.video {
            v.pausar();
        }
        self.lugar = Lugar::Inicio;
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
        if let Some(v) = &mut self.video {
            v.guardar();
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
                            let mut e = Editor::novo(origem, Sessao::com(*foto, ajustes), f, pasta().join("pro").exists());
                            e.guardar(&self.oficina);
                            self.editor = Some(e);
                            self.lugar = Lugar::Foto;
                        }
                        Err(e) => self.avisar(ctx, e),
                    }
                }
                Aviso::Guardado(r) => {
                    self.recentes();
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
        let soltos: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| p.is_file()).collect());
        if soltos.is_empty() {
        } else if self.lugar == Lugar::Video || soltos.iter().any(|a| extensao(a, VIDEOS) || extensao(a, SONS)) {
            if self.lugar != Lugar::Video {
                self.abrir_video(ctx, None);
            }
            if let Some(v) = &mut self.video {
                v.acrescentar(soltos);
            }
        } else {
            self.abrir(soltos[0].clone(), Ferramenta::Ajustes);
        }
        if self.lugar != Lugar::Video && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.escolher(Ferramenta::Ajustes);
        }
    }

    fn trilho(&mut self, ui: &mut Ui, t: &Tema) {
        if redondo(ui, t, "inicio", "Início", 44.0, self.lugar == Lugar::Inicio, true).clicked() {
            self.sair();
        }
        let dica = if self.editor.is_some() { "Foto" } else { "Abra uma foto para editar" };
        if redondo(ui, t, "foto", dica, 44.0, self.lugar == Lugar::Foto, self.editor.is_some()).clicked() {
            self.sair();
            self.lugar = Lugar::Foto;
        }
        let dica = if self.video.is_some() { "Vídeo" } else { "Comece um vídeo no início" };
        if redondo(ui, t, "video", dica, 44.0, self.lugar == Lugar::Video, self.video.is_some()).clicked() {
            self.guardar();
            self.lugar = Lugar::Video;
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
        let w = (ui.available_width() - 20.0) / 3.0;
        ui.horizontal(|ui| {
            let cartoes = [
                ("foto", "Editar foto", "RAW, JPEG, PNG e HEIC", Some(Ferramenta::Ajustes)),
                ("video", "Editar vídeo", "Vídeos, fotos, sons e textos", None),
                ("apagar", "Apagar objeto", "Pessoas, fios e manchas", Some(Ferramenta::Apagar)),
            ];
            for (ic, nome, sub, f) in cartoes {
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
                    match f {
                        Some(f) => self.escolher(f),
                        None => self.abrir_video(&ui.ctx().clone(), None),
                    }
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("Projetos recentes").font(forte(14.0)).color(t.sub));
        });
        let busca = self.busca.trim().to_lowercase();
        let lista = std::mem::take(&mut self.lista);
        let visiveis: Vec<&Recente> = lista.iter().filter(|p| p.nome().to_lowercase().contains(&busca)).collect();
        if visiveis.is_empty() {
            let texto = if lista.is_empty() { "Suas edições aparecem aqui.\nAbra uma foto ou um vídeo, ou arraste para esta janela." } else { "Nenhum projeto com esse nome." };
            let r = ui.available_rect_before_wrap();
            let g = ui.painter().layout(texto.into(), normal(14.0), t.sub, 420.0);
            ui.painter().galley(r.center() - g.size() / 2.0, g, t.sub);
            self.lista = lista;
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
        // a lista pode ter sido lida de novo enquanto era desenhada
        if self.lista.is_empty() {
            self.lista = lista;
        }
    }

    fn cartao_projeto(&mut self, ui: &mut Ui, t: &Tema, p: &Recente, w: f32) {
        let h = (w / 1.5).round();
        let (r, resp) = ui.allocate_exact_size(vec2(w, h + 44.0), Sense::click());
        if !ui.is_rect_visible(r) {
            return;
        }
        let quadro = Rect::from_min_size(r.min, vec2(w, h));
        let (chave, arquivo) = match p {
            Recente::Foto(p) => (p.origem.clone(), Some(self.projetos.miniatura(&p.origem))),
            Recente::Video(f) => (f.id.clone(), self.filmes.capa(&f.id).ok()),
        };
        if self.capas.get(&chave).is_none_or(|c| c.0 != p.quando())
            && let Some(img) = arquivo.and_then(|a| imagem_de_arquivo(&a))
        {
            let tex = ui.ctx().load_texture(&chave, img, TextureOptions::LINEAR);
            self.capas.insert(chave.clone(), (p.quando(), tex));
        }
        ui.painter().rect_filled(quadro, 22.0, t.alto);
        if let Some((_, tex)) = self.capas.get(&chave) {
            let s = tex.size_vec2();
            Image::from_texture(tex).uv(preencher(quadro.size(), s.x, s.y)).corner_radius(22).paint_at(ui, quadro);
        }
        if let Recente::Video(f) = p {
            let s = f.duracao / nucleo::filme::SEGUNDO;
            let g = ui.painter().layout_no_wrap(format!("{}:{:02}", s / 60, s % 60), normal(12.0), Color32::WHITE);
            let r = Rect::from_min_size(quadro.right_bottom() - g.size() - vec2(26.0, 16.0), g.size() + vec2(16.0, 6.0));
            ui.painter().rect_filled(r, 10.0, Color32::from_black_alpha(170));
            ui.painter().galley(r.min + vec2(8.0, 3.0), g, Color32::WHITE);
        }
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_stroke(quadro, 22.0, Stroke::new(2.0, t.destaque), StrokeKind::Inside);
        }
        let corta = |s: &str, f: FontId, cor| {
            let mut j = text::LayoutJob::simple_singleline(s.into(), f, cor);
            j.wrap = text::TextWrapping::truncate_at_width(w - 12.0);
            ui.painter().layout_job(j)
        };
        ui.painter().galley(pos2(r.left() + 6.0, quadro.bottom() + 7.0), corta(p.nome(), forte(14.0), t.texto), t.texto);
        ui.painter().galley(pos2(r.left() + 6.0, quadro.bottom() + 25.0), corta(&quando(p.quando()), normal(12.0), t.sub), t.sub);
        resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, p.nome()));
        if resp.clicked() {
            match p {
                Recente::Foto(p) => self.abrir(PathBuf::from(&p.origem), Ferramenta::Ajustes),
                Recente::Video(f) => self.abrir_video(&ui.ctx().clone(), Some(&f.id)),
            }
        }
        Popup::context_menu(&resp).frame(egui::Frame::NONE).show(|ui| crate::vidro::vidro(ui, t, 22.0, Margin::same(8), |ui| match p {
            Recente::Foto(p) => {
                if crate::vidro::item(ui, t, "Tirar da lista").on_hover_text("Os ajustes são esquecidos. A foto original continua onde está.").clicked() {
                    self.oficina.tirar(p.origem.clone());
                    if self.editor.as_ref().is_some_and(|e| e.origem == p.origem) {
                        self.editor = None;
                    }
                    ui.close();
                }
            }
            Recente::Video(f) => {
                if crate::vidro::item(ui, t, "Apagar projeto").on_hover_text("A montagem é apagada. Os vídeos originais continuam onde estão.").clicked() {
                    if self.video.as_ref().is_some_and(|v| v.id == f.id) {
                        self.video = None;
                    }
                    if let Err(e) = self.filmes.tirar(&f.id) {
                        self.avisar(&ui.ctx().clone(), e);
                    }
                    self.recentes();
                    ui.close();
                }
            }
        }));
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
        let t = if self.lugar == Lugar::Inicio && ctx.system_theme() == Some(Theme::Light) { CLARO } else { ESCURO };
        if self.tema != Some(t.fundo) {
            self.tema = Some(t.fundo);
            aplicar(&ctx, &t);
        }
        let tudo = ui.max_rect();
        ui.painter().rect_filled(tudo, 0.0, t.fundo);
        let alvo = match (self.lugar, &self.editor, &self.video) {
            (Lugar::Foto, Some(e), _) => Some(e.cor),
            (Lugar::Video, _, Some(v)) => Some(v.cor),
            _ => None,
        };
        if let Some(alvo) = alvo {
            crate::brilho::pintar(ui, tudo, &mut self.brilho, alvo);
        }
        let trilho = Rect::from_min_max(tudo.min + vec2(8.0, 8.0), pos2(tudo.left() + 52.0, tudo.bottom()));
        ui.scope_builder(UiBuilder::new().max_rect(trilho), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            self.trilho(ui, &t);
        });
        let corpo = Rect::from_min_max(pos2(tudo.left() + 60.0, tudo.top() + if self.lugar == Lugar::Inicio { 0.0 } else { 8.0 }), tudo.max - vec2(12.0, 12.0));
        ui.scope_builder(UiBuilder::new().max_rect(corpo), |ui| {
            let claro = crate::brilho::por_cima(&t);
            let saida = match (self.lugar, &mut self.editor, &mut self.video) {
                (Lugar::Foto, Some(e), _) => e.tela(ui, &claro, &self.oficina),
                (Lugar::Video, _, Some(v)) => v.tela(ui, &claro),
                _ => {
                    self.lugar = Lugar::Inicio;
                    self.inicio(ui, &t);
                    Saida::Nada
                }
            };
            if saida == Saida::Inicio {
                self.sair();
            }
        });
        if let Some(e) = &mut self.editor {
            let recado = e.recados.pop();
            e.recados.clear();
            // lembra se as ferramentas avançadas estavam ligadas
            let marca = pasta().join("pro");
            if self.era_pro.replace(e.modo_pro).is_some_and(|x| x != e.modo_pro) {
                let _ = if e.modo_pro { std::fs::create_dir_all(pasta()).and_then(|_| std::fs::write(marca, b"")) } else { std::fs::remove_file(marca) };
            }
            if let Some(r) = recado {
                self.avisar(&ctx, r);
            }
        }
        if let Some(v) = &mut self.video {
            let (recado, gravou) = (v.recados.pop(), std::mem::take(&mut v.gravou));
            v.recados.clear();
            if gravou {
                self.recentes();
            }
            if let Some(r) = recado {
                self.avisar(&ctx, r);
            }
        }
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
        self.video = None;
        self.oficina.terminar();
    }
}
