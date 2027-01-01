//! A tela de vídeo: prévia, linha do tempo, painel do item escolhido e exportação.
use crate::editor::Saida;
use crate::tocador::{AvisoVideo, SONS, Tocador, chave, extensao, passo_miniatura};
use crate::visual::*;
use eframe::egui::{self, *};
use nucleo::filme::{Acao, Clipe, Filme, Montagem, Ponta, QUADROS, SEGUNDO, Som, Texto, Tipo};
use nucleo::{CONTROLES, Grupo, LOOKS};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const REGUA: f32 = 24.0;
const FILA: f32 = 64.0;
const FAIXA: f32 = 34.0;
const VAO: f32 = 6.0;
const CORES: [[u8; 3]; 7] = [[255, 255, 255], [0, 0, 0], [255, 214, 10], [255, 69, 58], [48, 209, 88], [100, 160, 255], [255, 120, 200]];

#[derive(Clone, Copy, PartialEq)]
enum Parte {
    Meio,
    Inicio,
    Fim,
}

struct Arrasto {
    id: u64,
    parte: Parte,
    /// Tempo do filme embaixo do ponteiro quando o arrasto começou.
    de: i64,
    /// As duas pontas do item no começo do arrasto.
    pontas: (i64, i64),
}

pub struct EditorVideo {
    pub id: String,
    nome: String,
    montagem: Montagem,
    tocador: Tocador,
    escolhido: Option<u64>,
    tela: Option<TextureHandle>,
    /// A cor do primeiro quadro, para o fundo.
    pub cor: [f32; 3],
    /// Filme que o tocador já recebeu.
    mostrado: Option<Filme>,
    guardado: Option<Filme>,
    mudou_em: f64,
    px: f32,
    rolagem: f32,
    ajustar: bool,
    arrasto: Option<Arrasto>,
    miniaturas: HashMap<(String, i64), TextureHandle>,
    pedidas: HashSet<(String, i64)>,
    ondas: HashMap<String, Vec<f32>>,
    esperando: usize,
    escolhendo: bool,
    abertos: [bool; 3],
    exportar: bool,
    menor: u32,
    pub recados: Vec<String>,
    pub gravou: bool,
    /// O som que a pessoa quer abrir no editor de áudio.
    pub no_audio: Option<Som>,
}

fn tempo(us: i64) -> String {
    let d = us.max(0) / (SEGUNDO / 10);
    format!("{}:{:02}.{}", d / 600, d / 10 % 60, d % 10)
}

impl EditorVideo {
    pub fn novo(ctx: &Context, pasta: PathBuf, id: String, nome: String, filme: Filme) -> EditorVideo {
        EditorVideo {
            id, nome,
            guardado: Some(filme.clone()),
            escolhido: None,
            montagem: Montagem::nova(filme),
            tocador: Tocador::novo(ctx, pasta),
            tela: None, cor: crate::brilho::SEM_COR, mostrado: None, mudou_em: 0.0, px: 60.0, rolagem: 0.0, ajustar: true, arrasto: None,
            miniaturas: HashMap::new(), pedidas: HashSet::new(), ondas: HashMap::new(), esperando: 0, escolhendo: false, abertos: [true, true, false],
            exportar: false, menor: 1080, recados: Vec::new(), gravou: false, no_audio: None,
        }
    }

    pub fn acrescentar(&mut self, arquivos: Vec<PathBuf>) {
        let (sons, clipes): (Vec<_>, Vec<_>) = arquivos.into_iter().partition(|a| extensao(a, SONS));
        for s in sons {
            self.esperando += 1;
            self.tocador.examinar_som(s);
        }
        if !clipes.is_empty() {
            self.esperando += 1;
            self.tocador.examinar(clipes);
        }
    }

    pub fn guardar(&mut self) {
        self.montagem.soltar();
        // um projeto que nunca teve nada não vira cartão no início
        if self.guardado.as_ref() != Some(self.montagem.filme()) {
            self.guardado = Some(self.montagem.filme().clone());
            self.tocador.guardar(&self.id, &self.nome, self.montagem.filme());
        }
    }

    pub fn pausar(&mut self) {
        self.tocador.tocar(false);
    }

    /// O som editado volta no lugar do que estava.
    pub fn trocar_som(&mut self, id: u64, origem: String, total: i64) {
        self.fazer(Acao::TrocarSom { id, origem, total });
        self.escolhido = Some(id);
        self.guardar();
    }

    fn fazer(&mut self, a: Acao) {
        match self.montagem.fazer(&a) {
            Ok(id) => self.escolhido = id.or(self.escolhido),
            Err(e) => self.recados.push(e),
        }
    }

    /// Passo de um controle: aplica já e só entra no histórico quando solta.
    fn mexer(&mut self, a: Acao, mudou: bool, fim: bool) {
        if mudou && let Err(e) = self.montagem.arrastar(&a) {
            self.recados.push(e);
        }
        if fim {
            self.montagem.soltar();
        }
    }

    fn receber(&mut self, ctx: &Context) {
        while let Ok(a) = self.tocador.recebe.try_recv() {
            match a {
                AvisoVideo::Quadro(i) => match &mut self.tela {
                    Some(t) => t.set(i, TextureOptions::LINEAR),
                    None => self.tela = Some(ctx.load_texture("quadro", i, TextureOptions::LINEAR)),
                },
                AvisoVideo::Erro(e) => self.recados.push(e),
                AvisoVideo::Clipes(c, erros) => {
                    self.esperando = self.esperando.saturating_sub(1);
                    self.recados.extend(erros);
                    if let (Some(p), true) = (c.first(), self.montagem.filme().clipes.is_empty() && self.nome == "Vídeo sem nome") {
                        self.nome = p.nome.clone();
                    }
                    if !c.is_empty() {
                        // entra depois do clipe escolhido, ou no fim
                        let f = self.montagem.filme();
                        let indice = self.escolhido.and_then(|id| f.clipes.iter().position(|c| c.id == id)).map(|i| i + 1);
                        self.ajustar = f.clipes.is_empty();
                        self.fazer(Acao::Acrescentar { clipes: c, indice });
                    }
                }
                AvisoVideo::Som(s) => {
                    self.esperando = self.esperando.saturating_sub(1);
                    match *s {
                        Ok(mut som) => {
                            som.inicio = self.tocador.onde().0;
                            if som.inicio >= self.montagem.filme().duracao() {
                                som.inicio = 0;
                            }
                            self.fazer(Acao::AcrescentarSom { som });
                        }
                        Err(e) => self.recados.push(e),
                    }
                }
                AvisoVideo::Miniatura(c, em, i) => {
                    if self.miniaturas.is_empty() {
                        self.cor = crate::brilho::cor_de(&i);
                    }
                    let t = ctx.load_texture(format!("mini{em}"), i, TextureOptions::LINEAR);
                    self.miniaturas.insert((c, em), t);
                }
                AvisoVideo::Onda(o, v) => {
                    self.ondas.insert(o, v);
                }
                AvisoVideo::Escolhidos(a, som) => {
                    self.escolhendo = false;
                    if som {
                        for s in a {
                            self.esperando += 1;
                            self.tocador.examinar_som(s);
                        }
                    } else {
                        self.acrescentar(a);
                    }
                }
                AvisoVideo::Destino(d) => {
                    if let Some(d) = d {
                        let igual = |o: &str| std::fs::canonicalize(o).ok().is_some_and(|o| Some(o) == d.canonicalize().ok());
                        let f = self.montagem.filme();
                        if f.clipes.iter().map(|c| &c.origem).chain(f.sons.iter().map(|s| &s.origem)).any(|o| igual(o)) {
                            self.recados.push("Escolha outro nome: esse arquivo faz parte do filme.".into());
                        } else {
                            self.tocador.exportar(f.clone(), self.menor, d);
                        }
                    }
                }
                AvisoVideo::Exportado(r) => {
                    self.tocador.progresso = None;
                    self.exportar = false;
                    self.recados.push(match r {
                        Ok(p) => format!("Salvo em {}", p.display()),
                        Err(e) => e,
                    });
                }
                AvisoVideo::Guardado(r) => {
                    self.gravou = true;
                    if let Err(e) = r {
                        self.recados.push(e);
                    }
                }
            }
        }
    }

    fn escolher(&mut self, som: bool) {
        if !self.escolhendo {
            self.escolhendo = true;
            self.tocador.escolher(som);
        }
    }

    fn dividir(&mut self) {
        let em = self.tocador.onde().0;
        // corta o item escolhido se ele estiver embaixo da agulha; senão, o clipe da fila
        let f = self.montagem.filme();
        let id = self.escolhido.filter(|id| {
            pontas(f, *id).is_some_and(|(a, b)| a < em && em < b)
        });
        self.fazer(Acao::Dividir { id, em });
    }

    fn tirar(&mut self) {
        if let Some(id) = self.escolhido.take() {
            self.fazer(Acao::Tirar { id });
        }
    }

    fn novo_texto(&mut self) {
        let inicio = self.tocador.onde().0.min((self.montagem.filme().duracao() - SEGUNDO).max(0));
        self.fazer(Acao::AcrescentarTexto { texto: Texto { inicio, ..Default::default() } });
    }

    fn teclas(&mut self, ui: &Ui) -> Saida {
        // digitando um texto, as letras são dele
        if self.exportar || ui.ctx().text_edit_focused() {
            return Saida::Nada;
        }
        let c = Modifiers::COMMAND;
        let n = Modifiers::NONE;
        let quer = |m, k| ui.input_mut(|i| i.consume_key(m, k));
        let refaz = quer(c | Modifiers::SHIFT, Key::Z) || quer(c, Key::Y);
        let (volta, exporta, dup) = (quer(c, Key::Z), quer(c, Key::E), quer(c, Key::D));
        let (espaco, corta, apaga, esc) = (quer(n, Key::Space), quer(n, Key::S), quer(n, Key::Delete) || quer(n, Key::Backspace), quer(n, Key::Escape));
        let (inicio, fim) = (quer(n, Key::Home), quer(n, Key::End));
        let passo = if ui.memory(|m| m.focused().is_none()) { quer(n, Key::ArrowRight) as i64 - quer(n, Key::ArrowLeft) as i64 } else { 0 };
        if refaz {
            self.montagem.refazer();
        }
        if volta {
            self.montagem.desfazer();
        }
        if exporta && !self.montagem.filme().clipes.is_empty() {
            self.exportar = true;
        }
        if dup && let Some(id) = self.escolhido {
            self.fazer(Acao::Duplicar { id });
        }
        let (t, tocando) = self.tocador.onde();
        if espaco {
            self.tocador.tocar(!tocando);
        }
        if corta {
            self.dividir();
        }
        if apaga {
            self.tirar();
        }
        if passo != 0 {
            self.tocador.tocar(false);
            self.tocador.ir(t + passo * SEGUNDO / self.montagem.filme().quadros() as i64);
        }
        if inicio {
            self.tocador.ir(0);
        }
        if fim {
            self.tocador.ir(self.montagem.filme().duracao());
        }
        if esc {
            if self.escolhido.take().is_none() {
                return Saida::Inicio;
            }
        }
        Saida::Nada
    }

    pub fn tela(&mut self, ui: &mut Ui, t: &Tema) -> Saida {
        self.receber(ui.ctx());
        let saida = self.teclas(ui);
        let r = ui.max_rect();
        let barra = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
        ui.painter().rect_filled(barra, 26.0, t.foco);
        ui.scope_builder(UiBuilder::new().max_rect(barra.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)), |ui| self.barra(ui, t));

        let baixo = Rect::from_min_max(pos2(r.left(), barra.bottom() + 10.0), r.max);
        let f = self.montagem.filme();
        let pistas = pistas(f);
        let conteudo = REGUA + VAO + pistas.textos.max(1) as f32 * (FAIXA + VAO) + FILA + VAO + pistas.sons.max(1) as f32 * (FAIXA + VAO) + 8.0;
        let linha = Rect::from_min_max(pos2(r.left(), r.bottom() - conteudo.min(baixo.height() * 0.45)), r.max);
        let painel = Rect::from_min_max(pos2(r.right() - 300.0, baixo.top()), pos2(r.right(), linha.top() - 10.0));
        ui.scope_builder(UiBuilder::new().max_rect(painel).id_salt("painel"), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.painel(ui, t));
        });
        let palco = Rect::from_min_max(baixo.min, pos2(painel.left() - 10.0, linha.top() - 62.0));
        self.palco(ui, t, palco);
        let comandos = Rect::from_min_max(pos2(baixo.left(), palco.bottom() + 6.0), pos2(palco.right(), linha.top() - 6.0));
        ui.scope_builder(UiBuilder::new().max_rect(comandos).layout(Layout::left_to_right(Align::Center)), |ui| self.comandos(ui, t));
        self.linha(ui, t, linha, &pistas);

        if self.exportar {
            self.janela_exportar(ui.ctx(), t);
        }
        // quem some da lista não continua escolhido
        if self.escolhido.is_some_and(|id| pontas(self.montagem.filme(), id).is_none()) {
            self.escolhido = None;
        }
        if self.mostrado.as_ref() != Some(self.montagem.filme()) {
            self.mostrado = Some(self.montagem.filme().clone());
            self.tocador.filme(self.montagem.filme());
        }
        let agora = ui.input(|i| i.time);
        if ui.input(|i| i.pointer.any_down()) {
            self.mudou_em = agora;
        } else if self.guardado.as_ref() != Some(self.montagem.filme()) {
            if agora - self.mudou_em > 2.0 {
                self.guardar();
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        if self.tocador.onde().1 {
            ui.ctx().request_repaint();
        }
        saida
    }

    fn barra(&mut self, ui: &mut Ui, t: &Tema) {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (ic, nome, i) in [("mais", "Vídeo ou foto", 0), ("musica", "Som", 1), ("texto", "Texto", 2)] {
            if pilula(ui, ic, nome, normal(13.0), vec2(0.0, 40.0), Color32::TRANSPARENT, t.texto, t, None).clicked() {
                match i {
                    0 => self.escolher(false),
                    1 => self.escolher(true),
                    _ => self.novo_texto(),
                }
            }
        }
        ui.add_space(6.0);
        let (l, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
        ui.painter().rect_filled(l, 0.0, t.trilha);
        ui.add_space(6.0);
        if redondo(ui, t, "desfazer", "Desfazer (Ctrl+Z)", 40.0, false, self.montagem.desfaz()).clicked() {
            self.montagem.desfazer();
        }
        if redondo(ui, t, "refazer", "Refazer (Ctrl+Y)", 40.0, false, self.montagem.refaz()).clicked() {
            self.montagem.refazer();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let pode = !self.montagem.filme().clipes.is_empty();
            let (fundo, cor) = if pode { (t.destaque, t.sobre) } else { (t.alto, t.sub) };
            if pilula(ui, "", "Exportar", forte(13.0), vec2(0.0, 40.0), fundo, cor, t, None).on_hover_text("Ctrl+E").clicked() && pode {
                self.exportar = true;
            }
            ui.add_space(8.0);
            let w = ui.available_width().min(260.0);
            ui.add(TextEdit::singleline(&mut self.nome).frame(egui::Frame::NONE).font(normal(13.0)).text_color(t.sub).align(eframe::egui::Align2::RIGHT_CENTER).desired_width(w)).on_hover_text("Nome do projeto");
        });
    }

    fn comandos(&mut self, ui: &mut Ui, t: &Tema) {
        let (agora, tocando) = self.tocador.onde();
        let f = self.montagem.filme();
        let cheio = f.duracao() > 0;
        let total = f.duracao();
        ui.spacing_mut().item_spacing.x = 4.0;
        if redondo(ui, t, if tocando { "pausar" } else { "tocar" }, if tocando { "Pausar (Espaço)" } else { "Tocar (Espaço)" }, 44.0, true, cheio).clicked() {
            self.tocador.tocar(!tocando);
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tempo(agora)).font(forte(14.0)));
        ui.label(RichText::new(format!("/ {}", tempo(total))).font(normal(14.0)).color(t.sub));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tem = self.escolhido.is_some();
            if redondo(ui, t, "lixo", "Apagar (Delete)", 40.0, false, tem).clicked() {
                self.tirar();
            }
            if redondo(ui, t, "duplicar", "Duplicar (Ctrl+D)", 40.0, false, tem).clicked()
                && let Some(id) = self.escolhido
            {
                self.fazer(Acao::Duplicar { id });
            }
            if redondo(ui, t, "tesoura", "Dividir na agulha (S)", 40.0, false, cheio).clicked() {
                self.dividir();
            }
            if pilula(ui, "", "Ver tudo", normal(12.5), vec2(0.0, 34.0), t.alto, t.texto, t, None).on_hover_text("Ctrl e a roda do mouse mudam o zoom").clicked() {
                self.ajustar = true;
            }
            if self.esperando > 0 {
                ui.label(RichText::new("Abrindo…").color(t.sub));
            }
        });
    }

    fn palco(&mut self, ui: &mut Ui, t: &Tema, quadro: Rect) {
        ui.painter().rect_filled(quadro, 26.0, Color32::from_black_alpha(110));
        let f = self.montagem.filme();
        if f.duracao() == 0 {
            let r = Rect::from_center_size(quadro.center() + vec2(0.0, 26.0), vec2(190.0, 44.0));
            ui.painter().text(quadro.center() - vec2(0.0, 24.0), Align2::CENTER_CENTER, "Escolha os vídeos e as fotos do filme,\nou arraste-os para esta janela.", normal(14.0), t.sub);
            let mut clicou = false;
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| clicou = pilula(ui, "mais", "Adicionar", forte(14.0), r.size(), t.destaque, t.sobre, t, None).clicked());
            if clicou {
                self.escolher(false);
            }
            self.tela = None;
            return;
        }
        let area = encaixar(quadro.shrink(12.0), f.aspecto() as f32, 1.0);
        self.tocador.escala(area.width().min(area.height()) * ui.pixels_per_point() / 1080.0);
        if let Some(x) = &self.tela {
            Image::from_texture(x).fit_to_exact_size(area.size()).maintain_aspect_ratio(false).paint_at(ui, area);
        }
        let resp = ui.interact(quadro, ui.scope_id().with("palco"), Sense::click_and_drag());
        let agora = self.tocador.onde().0;
        let texto = self.escolhido.and_then(|id| self.montagem.filme().textos.iter().find(|x| x.id == id)).cloned();
        if let Some(x) = texto.filter(|x| (x.inicio..x.inicio + x.duracao).contains(&agora)) {
            // moldura do texto escolhido; arrastar muda o lugar dele
            let alto = area.width().min(area.height()) * x.tamanho as f32 / 100.0;
            let letras = x.texto.lines().map(|l| l.chars().count()).max().unwrap_or(1).max(2) as f32;
            let c = area.min + vec2(x.x as f32, x.y as f32) * area.size();
            let r = Rect::from_center_size(c, vec2(letras * alto * 0.62 + 16.0, x.texto.lines().count().max(1) as f32 * alto * 1.2 + 10.0));
            ui.painter_at(quadro).rect_stroke(r, 8.0, Stroke::new(1.5, t.destaque), StrokeKind::Inside);
            if resp.dragged() {
                let total = resp.total_drag_delta().unwrap_or_default();
                // o arrasto parte de onde o texto estava no começo do gesto
                let ini = ui.data_mut(|d| {
                    let k = resp.id.with("texto");
                    if resp.drag_started() {
                        d.insert_temp(k, (x.x, x.y));
                    }
                    d.get_temp::<(f64, f64)>(k).unwrap_or((x.x, x.y))
                });
                let gruda = |v: f64| if (v - 0.5).abs() < 0.015 { 0.5 } else { v.clamp(0.0, 1.0) };
                let (nx, ny) = (gruda(ini.0 + (total.x / area.width()) as f64), gruda(ini.1 + (total.y / area.height()) as f64));
                self.mexer(Acao::Posicionar { id: x.id, x: nx, y: ny }, true, false);
                let fio = Stroke::new(1.0, t.destaque);
                if nx == 0.5 {
                    ui.painter().vline(area.center().x, area.y_range(), fio);
                }
                if ny == 0.5 {
                    ui.painter().hline(area.x_range(), area.center().y, fio);
                }
            }
            if resp.drag_stopped() {
                self.montagem.soltar();
            }
        } else if resp.clicked() {
            let tocando = self.tocador.onde().1;
            self.tocador.tocar(!tocando);
        }
    }

    // ---- linha do tempo ----

    fn linha(&mut self, ui: &mut Ui, t: &Tema, r: Rect, pistas: &Pistas) {
        ui.painter().rect_filled(r, 22.0, t.cartao);
        let area = r.shrink2(vec2(14.0, 4.0));
        let f = self.montagem.filme().clone();
        let resp = ui.interact(r, ui.scope_id().with("linha"), Sense::click_and_drag());
        let total = f.duracao().max(f.sons.iter().map(|s| s.fim()).max().unwrap_or(0));
        if std::mem::take(&mut self.ajustar) && total > 0 {
            self.px = (area.width() * 0.94 / (total as f32 / SEGUNDO as f32)).clamp(2.0, 400.0);
            self.rolagem = 0.0;
        }
        let (agora, tocando) = self.tocador.onde();
        if resp.hovered() {
            let (roda, zoom, ponteiro) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            if zoom != 1.0 {
                let x = ponteiro.map_or(0.0, |p| p.x - area.left());
                let s = (x + self.rolagem) / self.px;
                self.px = (self.px * zoom).clamp(2.0, 600.0);
                self.rolagem = s * self.px - x;
            }
            self.rolagem -= roda.x + roda.y;
        }
        let largura = total as f32 / SEGUNDO as f32 * self.px;
        if tocando {
            let x = agora as f32 / SEGUNDO as f32 * self.px - self.rolagem;
            if x > area.width() * 0.9 || x < 0.0 {
                self.rolagem += x - area.width() * 0.2;
            }
        }
        self.rolagem = self.rolagem.clamp(0.0, (largura - area.width() * 0.6).max(0.0));
        let (px, rolagem) = (self.px, self.rolagem);
        let em_x = move |us: i64| area.left() + (us as f64 / SEGUNDO as f64 * px as f64) as f32 - rolagem;
        let em_t = move |x: f32| (((x - area.left() + rolagem) as f64 / px as f64) * SEGUNDO as f64) as i64;
        let p = ui.painter_at(area);

        // régua
        let passo = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0].into_iter().find(|s| s * px as f64 >= 64.0).unwrap_or(1800.0);
        let mut n = (rolagem as f64 / px as f64 / passo).floor().max(0.0);
        while em_x((n * passo * SEGUNDO as f64) as i64) < area.right() {
            let us = (n * passo * SEGUNDO as f64) as i64;
            let nome = if passo < 1.0 { tempo(us) } else { format!("{}:{:02}", us / SEGUNDO / 60, us / SEGUNDO % 60) };
            p.vline(em_x(us), area.top() + 14.0..=area.top() + 20.0, Stroke::new(1.0, t.trilha));
            p.text(pos2(em_x(us) + 4.0, area.top() + 9.0), Align2::LEFT_CENTER, nome, normal(10.5), t.sub);
            n += 1.0;
        }

        let topo_texto = area.top() + REGUA + VAO;
        let topo_fila = topo_texto + pistas.textos.max(1) as f32 * (FAIXA + VAO);
        let topo_som = topo_fila + FILA + VAO;
        let mut itens: Vec<(u64, Rect)> = Vec::new();
        let caixa = |a: i64, b: i64, y: f32, h: f32| Rect::from_min_max(pos2(em_x(a), y), pos2(em_x(b).max(em_x(a) + 3.0), y + h));
        if f.textos.is_empty() {
            p.rect_filled(Rect::from_min_size(pos2(area.left(), topo_texto), vec2(area.width(), FAIXA)), 10.0, t.toque);
            p.text(pos2(area.left() + 12.0, topo_texto + FAIXA / 2.0), Align2::LEFT_CENTER, "Textos", normal(11.5), t.sub);
        }
        if f.sons.is_empty() {
            p.rect_filled(Rect::from_min_size(pos2(area.left(), topo_som), vec2(area.width(), FAIXA)), 10.0, t.toque);
            p.text(pos2(area.left() + 12.0, topo_som + FAIXA / 2.0), Align2::LEFT_CENTER, "Sons", normal(11.5), t.sub);
        }
        for x in &f.textos {
            let c = caixa(x.inicio, x.inicio + x.duracao, topo_texto + pistas.de[&x.id] as f32 * (FAIXA + VAO), FAIXA);
            p.rect_filled(c, 9.0, Color32::from_rgb(0x5A, 0x4A, 0x8A));
            p.with_clip_rect(c.intersect(area)).text(c.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, x.texto.replace('\n', " "), normal(12.0), Color32::WHITE);
            itens.push((x.id, c));
        }
        let inicios = f.inicios();
        for (i, c) in f.clipes.iter().enumerate() {
            let r = caixa(inicios[i], inicios[i + 1], topo_fila, FILA);
            if r.intersects(area) {
                self.clipe(ui, t, &p, c, r.with_max_x(r.right() - 2.0), area);
            }
            itens.push((c.id, r));
        }
        for s in &f.sons {
            let c = caixa(s.inicio, s.fim(), topo_som + pistas.de[&s.id] as f32 * (FAIXA + VAO), FAIXA);
            p.rect_filled(c, 9.0, Color32::from_rgb(0x1F, 0x5C, 0x4A));
            self.onda(&p, &s.origem, s.entrada, s.velocidade, s.volume, c, area);
            p.with_clip_rect(c.intersect(area)).text(c.left_top() + vec2(10.0, 4.0), Align2::LEFT_TOP, &s.nome, normal(11.0), Color32::WHITE);
            itens.push((s.id, c));
        }
        if let Some((_, c)) = self.escolhido.and_then(|id| itens.iter().find(|i| i.0 == id)) {
            p.rect_stroke(*c, 9.0, Stroke::new(2.5, t.destaque), StrokeKind::Inside);
            for x in [c.left() + 5.0, c.right() - 5.0] {
                p.vline(x, c.center().y - 8.0..=c.center().y + 8.0, Stroke::new(2.5, Color32::WHITE));
            }
        }

        // agulha
        let x = em_x(agora);
        p.vline(x, area.top() + 6.0..=area.bottom(), Stroke::new(2.0, Color32::WHITE));
        p.circle_filled(pos2(x, area.top() + 8.0), 5.0, Color32::WHITE);
        self.ponteiro(ui, t, &resp, &f, &itens, &p, em_t, em_x, (topo_fila, area));
    }

    #[allow(clippy::too_many_arguments)]
    fn ponteiro(&mut self, ui: &Ui, t: &Tema, resp: &Response, f: &Filme, itens: &[(u64, Rect)], p: &Painter, em_t: impl Fn(f32) -> i64, em_x: impl Fn(i64) -> f32, (topo_fila, area): (f32, Rect)) {
        // as pontas do item escolhido ganham dos vizinhos
        let escolhido = self.escolhido;
        let achar = |m: Pos2| -> Option<(u64, Parte)> {
            let ponta = |c: &Rect| {
                let folga = (c.width() / 4.0).min(10.0);
                if m.x - c.left() < folga { Parte::Inicio } else if c.right() - m.x < folga { Parte::Fim } else { Parte::Meio }
            };
            let sim = |c: &Rect| c.contains(m);
            let e = escolhido.and_then(|id| itens.iter().find(|i| i.0 == id && sim(&i.1)));
            e.or_else(|| itens.iter().rev().find(|i| sim(&i.1))).map(|(id, c)| (*id, ponta(c)))
        };
        if let Some(m) = resp.hover_pos()
            && self.arrasto.is_none()
            && achar(m).is_some_and(|a| a.1 != Parte::Meio)
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let origem = ui.input(|i| i.pointer.press_origin());
        if resp.clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            match achar(m).filter(|_| m.y > area.top() + REGUA) {
                Some((id, _)) => self.escolhido = Some(id),
                None => {
                    self.escolhido = None;
                    self.tocador.ir(em_t(m.x));
                }
            }
            resp.surrender_focus();
        }
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(m) = origem
            && m.y > area.top() + REGUA
            && let Some((id, parte)) = achar(m)
        {
            self.escolhido = Some(id);
            self.tocador.tocar(false);
            self.arrasto = pontas(f, id).map(|q| Arrasto { id, parte, de: em_t(m.x), pontas: q });
        }
        let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged()) else {
            if let Some(a) = self.arrasto.take()
                && a.parte == Parte::Meio
                && let Some(i) = f.clipes.iter().position(|c| c.id == a.id)
                && let Some(m) = resp.interact_pointer_pos()
            {
                let n = vaga(f, i, em_t(m.x));
                if n != i {
                    self.fazer(Acao::Ordenar { id: a.id, indice: n });
                }
            }
            self.montagem.soltar();
            return;
        };
        let Some(a) = &self.arrasto else {
            // fora dos itens, arrastar leva a agulha
            self.tocador.ir(em_t(m.x));
            return;
        };
        // perto das bordas a linha anda sozinha
        let borda = if m.x > area.right() - 24.0 { 8.0 } else if m.x < area.left() + 24.0 { -8.0 } else { 0.0 };
        if borda != 0.0 {
            self.rolagem += borda;
            ui.ctx().request_repaint();
        }
        let alcance = (8.0 / self.px as f64 * SEGUNDO as f64) as i64;
        let agora = self.tocador.onde().0;
        let gruda = |v: i64| {
            let perto = f.ima(v, a.id, alcance).into_iter().chain((v.abs_diff(agora) as i64 <= alcance).then_some(agora));
            perto.min_by_key(|x| x.abs_diff(v))
        };
        let delta = em_t(m.x) - a.de;
        let id = a.id;
        let indice = f.clipes.iter().position(|c| c.id == id);
        match (a.parte, indice) {
            (Parte::Meio, Some(i)) => {
                // na fila: mostra onde vai cair e só troca ao soltar
                let n = vaga(f, i, em_t(m.x));
                let ini = f.inicios();
                let x = em_x(if n > i { ini[n + 1] } else { ini[n] });
                p.vline(x, topo_fila - 4.0..=topo_fila + FILA + 4.0, Stroke::new(4.0, t.destaque));
                p.rect_filled(Rect::from_center_size(pos2(m.x, topo_fila + FILA / 2.0), vec2(90.0, FILA - 12.0)), 9.0, t.destaque.gamma_multiply(0.45));
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            (Parte::Meio, None) => {
                let (ini, fim) = a.pontas;
                let d = match (gruda(ini + delta), gruda(fim + delta)) {
                    (Some(g), _) => g - ini,
                    (_, Some(g)) => g - fim,
                    _ => delta,
                };
                self.mexer(Acao::Mover { id, delta: d }, true, false);
            }
            (parte, indice) => {
                let (ponta, base) = if parte == Parte::Inicio { (Ponta::Inicio, a.pontas.0) } else { (Ponta::Fim, a.pontas.1) };
                // o começo de um clipe da fila não anda na tela: só o fim dele se encaixa
                let d = if indice.is_some() && parte == Parte::Inicio { delta } else { gruda(base + delta).map_or(delta, |g| g - base) };
                self.mexer(Acao::Aparar { id, ponta, delta: d }, true, false);
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
        }
    }

    fn clipe(&mut self, ui: &Ui, t: &Tema, p: &Painter, c: &Clipe, r: Rect, area: Rect) {
        p.rect_filled(r, 10.0, t.alto);
        let (w, h) = c.tamanho();
        let lado = (r.height() * w.max(1) as f32 / h.max(1) as f32).clamp(24.0, 200.0);
        let passo = passo_miniatura(c, lado, self.px);
        let chave = chave(c);
        let q = p.with_clip_rect(r.intersect(area));
        let mut x = r.left() + ((area.left() - r.left()) / lado).floor().max(0.0) * lado;
        while x < r.right().min(area.right()) {
            let em = c.entrada + ((x - r.left()) as f64 / self.px as f64 * SEGUNDO as f64 * c.velocidade) as i64;
            let em = if passo == i64::MAX { 0 } else { em / passo * passo };
            let k = (chave.clone(), em);
            let caixa = Rect::from_min_size(pos2(x, r.top()), vec2(lado, r.height()));
            if let Some(m) = self.miniaturas.get(&k) {
                // só as beiradas do clipe são redondas
                let canto = |a: bool, b: bool| CornerRadius { nw: a as u8 * 10, sw: a as u8 * 10, ne: b as u8 * 10, se: b as u8 * 10 };
                let v = caixa.with_max_x(caixa.right().min(r.right()));
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(v.width() / lado, 1.0));
                q.add(epaint::RectShape::filled(v, canto(x <= r.left() + 0.5, v.right() >= r.right() - 0.5), Color32::WHITE).with_texture(m.id(), uv));
            } else if self.pedidas.insert(k) {
                self.tocador.miniatura(c, em);
            }
            x += lado;
        }
        let mut selos: Vec<String> = Vec::new();
        if c.velocidade != 1.0 {
            selos.push(format!("{:.2}×", c.velocidade).replace(".00", ""));
        }
        if c.mudo && c.tem_som {
            selos.push("Mudo".into());
        }
        if c.cor != Default::default() {
            selos.push("Cor".into());
        }
        if !selos.is_empty() {
            let g = q.layout_no_wrap(selos.join("  "), normal(10.5), Color32::WHITE);
            let b = Rect::from_min_size(r.left_top() + vec2(6.0, 6.0), g.size() + vec2(12.0, 4.0));
            q.rect_filled(b, 8.0, Color32::from_black_alpha(170));
            q.galley(b.min + vec2(6.0, 2.0), g, Color32::WHITE);
        }
        if c.passagem > 0 {
            let k = pos2(r.left() + 11.0, r.bottom() - 12.0);
            q.circle_filled(k, 8.0, Color32::from_black_alpha(190));
            q.vline(k.x, k.y - 4.0..=k.y + 4.0, Stroke::new(1.6, Color32::WHITE));
        }
        let _ = ui;
    }

    #[allow(clippy::too_many_arguments)]
    fn onda(&mut self, p: &Painter, origem: &str, entrada: i64, vel: f64, volume: f64, r: Rect, area: Rect) {
        let Some(v) = self.ondas.get(origem) else {
            if self.pedidas.insert((format!("som|{origem}"), 0)) {
                self.tocador.onda(origem);
            }
            return;
        };
        let q = p.with_clip_rect(r.intersect(area));
        let mut x = r.left().max(area.left());
        while x < r.right().min(area.right()) {
            let s = entrada as f64 / SEGUNDO as f64 + (x - r.left()) as f64 / self.px as f64 * vel;
            let a = v.get((s * 20.0) as usize).copied().unwrap_or(0.0).sqrt() * (volume as f32 / 100.0).min(1.5);
            let h = (a * r.height() * 0.5).clamp(1.0, r.height() * 0.5 - 2.0);
            q.vline(x, r.center().y + 4.0 - h * 0.7..=r.center().y + 4.0 + h * 0.7, Stroke::new(1.6, Color32::from_rgba_unmultiplied(0xB5, 0xF0, 0xDA, 170)));
            x += 3.0;
        }
    }

    // ---- painel ----

    fn painel(&mut self, ui: &mut Ui, t: &Tema) {
        let f = self.montagem.filme();
        let id = self.escolhido.unwrap_or(0);
        if let Some(c) = f.clipe(id).cloned() {
            let primeiro = f.clipes.first().is_some_and(|p| p.id == id);
            self.painel_clipe(ui, t, &c, primeiro);
        } else if let Some(s) = f.sons.iter().find(|s| s.id == id).cloned() {
            cartao(ui, t, |ui| {
                titulo(ui, &s.nome);
                self.numero(ui, t, "Volume", s.volume, [0.0, 200.0], 100.0, "%", |valor| Acao::Volume { id, valor });
                self.numero(ui, t, "Velocidade", s.velocidade * 100.0, [25.0, 400.0], 100.0, "%", |v| Acao::Velocidade { id, valor: v / 100.0 });
                let teto = (s.duracao() / (SEGUNDO / 10)).clamp(10, 100) as f64;
                self.decimos(ui, t, "Subir no começo", s.sobe, teto, |v| Acao::Suavizar { id, sobe: v, desce: s.desce });
                self.decimos(ui, t, "Descer no fim", s.desce, teto, |v| Acao::Suavizar { id, sobe: s.sobe, desce: v });
                let w = ui.available_width();
                if opcao(ui, t, "onda", "Editar no áudio", vec2(w, 42.0), false).on_hover_text("Cortar, limpar o ruído e pôr efeitos; depois ele volta para cá").clicked() {
                    self.no_audio = Some(s.clone());
                }
            });
        } else if let Some(x) = f.textos.iter().find(|x| x.id == id).cloned() {
            cartao(ui, t, |ui| {
                titulo(ui, "Texto");
                let mut texto = x.texto.clone();
                let r = ui.add(TextEdit::multiline(&mut texto).font(normal(14.0)).desired_rows(2).desired_width(f32::INFINITY).background_color(t.alto));
                self.mexer(Acao::Escrever { id, texto }, r.changed(), r.lost_focus());
                self.numero(ui, t, "Tamanho", x.tamanho, [2.0, 40.0], 8.0, "%", |tamanho| Acao::Letra { id, tamanho });
                ui.horizontal(|ui| {
                    for cor in CORES {
                        let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                        ui.painter().circle(r.center(), 11.0, Color32::from_rgb(cor[0], cor[1], cor[2]), Stroke::new(1.0, t.trilha));
                        if x.cor == cor {
                            ui.painter().circle_stroke(r.center(), 13.5, Stroke::new(2.0, t.destaque));
                        }
                        if resp.clicked() {
                            self.fazer(Acao::Tinta { id, cor, fundo: x.fundo });
                        }
                    }
                });
                let w = ui.available_width();
                if opcao(ui, t, "", "Fundo escuro", vec2(w, 40.0), x.fundo).clicked() {
                    self.fazer(Acao::Tinta { id, cor: x.cor, fundo: !x.fundo });
                }
                ui.label(RichText::new("Arraste o texto na imagem para mudar o lugar.").color(t.sub));
            });
        } else {
            let atual = f.quadro;
            cartao(ui, t, |ui| {
                titulo(ui, "Formato do vídeo");
                let w = (ui.available_width() - 8.0) / 2.0;
                for par in (0..QUADROS.len()).collect::<Vec<_>>().chunks(2) {
                    ui.horizontal(|ui| {
                        for &i in par {
                            if opcao(ui, t, "", QUADROS[i].0, vec2(w, 40.0), atual == i).clicked() {
                                self.fazer(Acao::Quadro { valor: i });
                            }
                        }
                    });
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Clique num item da linha do tempo para editar. Arraste as pontas para aparar e o meio para mudar de lugar.").color(t.sub));
            });
        }
    }

    fn painel_clipe(&mut self, ui: &mut Ui, t: &Tema, c: &Clipe, primeiro: bool) {
        let id = c.id;
        cartao(ui, t, |ui| {
            titulo(ui, &c.nome);
            if c.tipo == Tipo::Video {
                self.numero(ui, t, "Velocidade", c.velocidade * 100.0, [25.0, 400.0], 100.0, "%", |v| Acao::Velocidade { id, valor: v / 100.0 });
            }
            if !primeiro {
                self.decimos(ui, t, "Passagem pelo preto", c.passagem, 40.0, |valor| Acao::Passagem { id, valor });
            }
            let w = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                if opcao(ui, t, "", "Encher o quadro", vec2(w, 40.0), c.preencher).clicked() {
                    self.fazer(Acao::Preencher { id, valor: !c.preencher });
                }
                if opcao(ui, t, "girar", "Girar", vec2(w, 40.0), false).clicked() {
                    self.fazer(Acao::Girar { id });
                }
            });
        });
        if c.tem_som {
            cartao(ui, t, |ui| {
                titulo(ui, "Som do clipe");
                self.numero(ui, t, "Volume", if c.mudo { 0.0 } else { c.volume }, [0.0, 200.0], 100.0, "%", |valor| Acao::Volume { id, valor });
                let w = (ui.available_width() - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    if opcao(ui, t, "", "Mudo", vec2(w, 40.0), c.mudo).clicked() {
                        self.fazer(Acao::Mudo { id, valor: !c.mudo });
                    }
                    if opcao(ui, t, "musica", "Separar", vec2(w, 40.0), false).on_hover_text("Passa o som para a faixa de sons").clicked() {
                        self.fazer(Acao::SepararSom { id });
                    }
                });
            });
        }
        cartao(ui, t, |ui| {
            titulo(ui, "Look");
            let w = (ui.available_width() - 8.0) / 2.0;
            for par in (0..LOOKS.len()).collect::<Vec<_>>().chunks(2) {
                ui.horizontal(|ui| {
                    for &i in par {
                        if opcao(ui, t, "", LOOKS[i].0, vec2(w, 36.0), c.cor.look == i).clicked() {
                            self.fazer(Acao::Look { id, valor: i });
                        }
                    }
                });
            }
            if c.cor.look > 0 {
                self.numero(ui, t, "Força", c.cor.look_forca, [0.0, 100.0], 100.0, "%", |valor| Acao::Cor { id, chave: "look_forca".into(), valor });
            }
        });
        for (i, (nome, grupo)) in [("Luz", Grupo::Luz), ("Cor", Grupo::Cor), ("Detalhes", Grupo::Detalhes)].into_iter().enumerate() {
            // nitidez e afins dependem dos vizinhos de cada pixel: só valem para foto
            if grupo == Grupo::Detalhes && c.tipo == Tipo::Video {
                continue;
            }
            cartao(ui, t, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if cabecalho(ui, t, nome, self.abertos[i]) {
                    self.abertos[i] = !self.abertos[i];
                }
                if self.abertos[i] {
                    ui.add_space(4.0);
                    for k in CONTROLES.iter().filter(|k| k.grupo == grupo) {
                        self.numero(ui, t, k.nome, c.cor.valor(k.chave).unwrap_or(0.0), [k.min, 100.0], 0.0, "", |valor| Acao::Cor { id, chave: k.chave.into(), valor });
                    }
                }
            });
        }
        if c.tipo == Tipo::Video {
            let w = ui.available_width();
            if opcao(ui, t, "cor", "Usar esta cor em todos os vídeos", vec2(w, 44.0), false).clicked() {
                self.fazer(Acao::CorEmTodos { id });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn numero(&mut self, ui: &mut Ui, t: &Tema, nome: &str, valor: f64, faixa: [f64; 2], padrao: f64, unidade: &str, acao: impl Fn(f64) -> Acao) {
        let mut v = valor;
        let texto = if faixa[0] < 0.0 && v > 0.0 { format!("+{v:.0}{unidade}") } else { format!("{v:.0}{unidade}") };
        let (mudou, fim) = deslizante(ui, t, nome, &mut v, faixa, padrao, texto);
        self.mexer(acao(v), mudou, fim);
    }

    /// Um tempo curto, de décimo em décimo de segundo.
    fn decimos(&mut self, ui: &mut Ui, t: &Tema, nome: &str, valor: i64, teto: f64, acao: impl Fn(i64) -> Acao) {
        let mut v = valor as f64 / (SEGUNDO / 10) as f64;
        let texto = format!("{:.1} s", v / 10.0).replace('.', ",");
        let (mudou, fim) = deslizante(ui, t, nome, &mut v, [0.0, teto], 0.0, texto);
        self.mexer(acao((v * (SEGUNDO / 10) as f64) as i64), mudou, fim);
    }

    fn janela_exportar(&mut self, ctx: &Context, t: &Tema) {
        let r = crate::vidro::janela(ctx, t, "exportar-video", 380.0, |ui| {
            ui.label(RichText::new("Exportar vídeo").font(forte(18.0)));
            ui.add_space(6.0);
            if let Some(p) = self.tocador.progresso.clone() {
                let k = p.fraction().clamp(0.0, 1.0) as f32;
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                ui.painter().rect_filled(r, 5.0, t.trilha);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2((r.width() * k).max(10.0), 10.0)), 5.0, t.destaque);
                ui.label(RichText::new(format!("{:.0}%", k * 100.0)).color(t.sub));
                ui.add_space(8.0);
                let cancelando = p.cancel.load(Ordering::Relaxed);
                let w = ui.available_width();
                if opcao(ui, t, "", if cancelando { "Cancelando…" } else { "Cancelar" }, vec2(w, 48.0), false).clicked() {
                    p.cancel.store(true, Ordering::Relaxed);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                return;
            }
            let f = self.montagem.filme();
            let (w0, h0) = f.tamanho(self.menor);
            let resumo = format!("MP4 (H.264), {w0} × {h0}, {} quadros por segundo, {}", f.quadros(), tempo(f.duracao()));
            let w = (ui.available_width() - 16.0) / 3.0;
            ui.horizontal(|ui| {
                for (nome, m) in [("720p", 720), ("1080p", 1080), ("4K", 2160)] {
                    if opcao(ui, t, "", nome, vec2(w, 44.0), self.menor == m).clicked() {
                        self.menor = m;
                    }
                }
            });
            ui.label(RichText::new(resumo).color(t.sub));
            ui.add_space(12.0);
            let w = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                if opcao(ui, t, "", "Cancelar", vec2(w, 48.0), false).clicked() {
                    self.exportar = false;
                }
                if pilula(ui, "", "Salvar", forte(15.0), vec2(w, 48.0), t.destaque, t.sobre, t, None).clicked() {
                    let nome: String = self.nome.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '-' } else { c }).collect();
                    let pasta = self.montagem.filme().clipes.first().map(|c| PathBuf::from(&c.origem)).unwrap_or_default();
                    self.tocador.escolher_destino(pasta.with_file_name(format!("{} - editado.mp4", nome.trim())));
                }
            });
        });
        if r.should_close() && self.tocador.progresso.is_none() {
            self.exportar = false;
        }
    }
}

fn titulo(ui: &mut Ui, texto: &str) {
    ui.add(Label::new(RichText::new(texto).font(forte(15.0))).truncate());
}

/// Começo e fim de um item no tempo do filme.
fn pontas(f: &Filme, id: u64) -> Option<(i64, i64)> {
    if let Some(i) = f.clipes.iter().position(|c| c.id == id) {
        let v = f.inicios();
        return Some((v[i], v[i + 1]));
    }
    f.sons.iter().find(|s| s.id == id).map(|s| (s.inicio, s.fim())).or_else(|| f.textos.iter().find(|x| x.id == id).map(|x| (x.inicio, x.inicio + x.duracao)))
}

/// Para que lugar da fila vai o clipe `i` solto em `t`: conta os outros clipes cujo meio já ficou para trás.
fn vaga(f: &Filme, i: usize, t: i64) -> usize {
    let v = f.inicios();
    (0..f.clipes.len()).filter(|&n| n != i && (v[n] + v[n + 1]) / 2 < t).count()
}

/// Em que linha vai cada som e cada texto, para nenhum cobrir o outro.
struct Pistas {
    de: HashMap<u64, usize>,
    textos: usize,
    sons: usize,
}

fn pistas(f: &Filme) -> Pistas {
    let mut de = HashMap::new();
    let mut por = |itens: Vec<(u64, i64, i64)>| {
        let mut fins: Vec<Vec<(i64, i64)>> = Vec::new();
        for (id, a, b) in itens {
            let n = fins.iter().position(|l| l.iter().all(|(x, y)| b <= *x || a >= *y)).unwrap_or(fins.len());
            if n == fins.len() {
                fins.push(Vec::new());
            }
            fins[n].push((a, b));
            de.insert(id, n);
        }
        fins.len()
    };
    let textos = por(f.textos.iter().map(|x| (x.id, x.inicio, x.inicio + x.duracao)).collect());
    let sons = por(f.sons.iter().map(|s| (s.id, s.inicio, s.fim())).collect());
    Pistas { de, textos, sons }
}
