//! A tela de edição: ajustes, corte, apagar objeto e exportar.
use crate::pro::EstadoPro;
use crate::trabalho::{Aviso, LADO, Oficina, Pedido};
use crate::visual::*;
use eframe::egui::*;
use nucleo::{Ajustes, CONTROLES, Formato, Grupo, LOOKS, Marca, ModoApagar, PROPORCOES, Sessao, Vista};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ferramenta {
    Ajustes,
    Cortar,
    Apagar,
    Mascaras,
    Moldura,
}

#[derive(PartialEq, Eq)]
pub enum Saida {
    Nada,
    Inicio,
}

struct Tela {
    vista: Vista,
    textura: TextureHandle,
}

pub struct Editor {
    pub origem: String,
    nome: String,
    pub sessao: Sessao,
    pub ferramenta: Ferramenta,
    pub original: bool,
    pub modo_pro: bool,
    pub pro: EstadoPro,
    pub recados: Vec<String>,
    /// A cor da foto, para o fundo.
    pub cor: [f32; 3],
    abertos: [bool; 3],
    tela: Option<Tela>,
    histograma: [Vec<u32>; 3],
    looks: Vec<TextureHandle>,
    looks_de: Option<Ajustes>,
    pedido: u64,
    ultimo: Option<(Ajustes, Vista, [usize; 2], bool, Option<Marca>, Option<bool>)>,
    pub mexendo: bool,
    zoom: f32,
    /// Deslocamento da foto ampliada, em pontos da tela.
    desloca: Vec2,
    modo: ModoApagar,
    pub pincel: f64,
    pub traco: Vec<[f64; 2]>,
    /// Traço já entregue, que fica pintado até a prévia sem o objeto chegar.
    apagando: Option<(u64, Vec<[f64; 2]>, f64, ModoApagar)>,
    guardado: Option<Ajustes>,
    mudou_em: f64,
    exportar: bool,
    formato: Formato,
    qualidade: f64,
    lado: usize,
    pub exportando: bool,
    /// O arrasto de agora mexe numa alça, num texto ou no pincel.
    ocupado: bool,
}

fn vista_de(f: Ferramenta, original: bool, neutro: bool) -> Vista {
    match (original, f) {
        (true, _) => Vista::Original,
        (_, Ferramenta::Apagar) => Vista::Inteira,
        (_, Ferramenta::Cortar | Ferramenta::Mascaras) => Vista::SemMoldura,
        _ if neutro => Vista::SemMoldura,
        _ => Vista::Editada,
    }
}

impl Editor {
    pub fn novo(origem: String, sessao: Sessao, ferramenta: Ferramenta, modo_pro: bool) -> Editor {
        let nome = Path::new(&origem).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Editor {
            origem,
            nome,
            sessao,
            ferramenta,
            original: false,
            modo_pro,
            pro: EstadoPro::default(),
            recados: Vec::new(),
            cor: crate::brilho::SEM_COR,
            abertos: [true, true, false],
            tela: None,
            histograma: Default::default(),
            looks: Vec::new(),
            looks_de: None,
            pedido: 0,
            ultimo: None,
            mexendo: false,
            zoom: 1.0,
            desloca: Vec2::ZERO,
            modo: ModoApagar::Pincel,
            pincel: 30.0,
            traco: Vec::new(),
            apagando: None,
            guardado: None,
            mudou_em: 0.0,
            exportar: false,
            formato: Formato::Jpeg,
            qualidade: 92.0,
            lado: 0,
            exportando: false,
            ocupado: false,
        }
    }

    pub fn guardar(&mut self, o: &Oficina) {
        self.sessao.confirmar();
        if self.guardado.as_ref() != Some(&self.sessao.ajustes) {
            self.guardado = Some(self.sessao.ajustes.clone());
            o.guardar(self.origem.clone(), self.nome.clone(), self.sessao.foto.clone(), self.sessao.ajustes.clone());
        }
    }

    pub fn receber(&mut self, ctx: &Context, a: Aviso) {
        match a {
            Aviso::Previa(p) if Arc::ptr_eq(&p.foto, &self.sessao.foto) => {
                // o vermelho que marca a máscara não é cor da foto
                if self.ferramenta != Ferramenta::Mascaras {
                    self.cor = crate::brilho::cor_de(&p.imagem);
                }
                let textura = match self.tela.take() {
                    Some(mut t) => {
                        t.textura.set(p.imagem, TextureOptions::LINEAR);
                        t.textura
                    }
                    None => ctx.load_texture("foto", p.imagem, TextureOptions::LINEAR),
                };
                if p.vista != Vista::Original {
                    self.histograma = p.histograma;
                }
                if let Some(e) = p.escopo {
                    match &mut self.pro.escopo {
                        Some(x) => x.set(e, TextureOptions::LINEAR),
                        x => *x = Some(ctx.load_texture("escopo", e, TextureOptions::LINEAR)),
                    }
                }
                if self.apagando.as_ref().is_some_and(|a| p.n >= a.0) {
                    self.apagando = None;
                }
                self.tela = Some(Tela { vista: p.vista, textura });
            }
            Aviso::Looks(f, m) if Arc::ptr_eq(&f, &self.sessao.foto) => {
                self.looks = m.into_iter().enumerate().map(|(i, m)| ctx.load_texture(format!("look{i}"), m, TextureOptions::LINEAR)).collect();
            }
            Aviso::Achado(f, c, r) if Arc::ptr_eq(&f, &self.sessao.foto) => {
                self.pro.procurando = None;
                self.original = false;
                if let Err(e) = r.and_then(|m| self.sessao.fazer(c, m)) {
                    self.recados.push(e);
                }
            }
            Aviso::Preset(f, r) if Arc::ptr_eq(&f, &self.sessao.foto) => {
                self.pro.procurando = None;
                self.original = false;
                match r {
                    Ok(a) => self.sessao.aplicar_preset(a),
                    Err(e) => self.recados.push(e),
                }
            }
            Aviso::Presets(f, l) if Arc::ptr_eq(&f, &self.sessao.foto) => {
                self.pro.presets = Some(l.into_iter().map(|(n, i)| { let x = ctx.load_texture(format!("preset {n}"), i, TextureOptions::LINEAR); (n, x) }).collect());
            }
            _ => {}
        }
    }

    /// Pede uma prévia nova se algo mudou. Enquanto o controle é arrastado vai o rascunho; ao soltar, a final.
    fn pedir(&mut self, area: Vec2, ppp: f32, o: &Oficina) {
        let vista = vista_de(self.ferramenta, self.original, self.pro.conta_gotas);
        let lado = |v: f32| ((v * ppp * self.zoom) as usize).clamp(16, LADO);
        let novo = (self.sessao.ajustes.clone(), vista, [lado(area.x), lado(area.y)], self.mexendo, self.sessao.marca().filter(|_| self.ferramenta == Ferramenta::Mascaras && !self.original), (self.modo_pro && !self.original).then_some(self.pro.onda));
        if self.ultimo.as_ref() != Some(&novo) {
            self.pedido += 1;
            o.desenhar(Pedido { n: self.pedido, foto: self.sessao.foto.clone(), ajustes: novo.0.clone(), vista, tam: novo.2, rascunho: novo.3, marca: novo.4, escopo: novo.5 });
            self.ultimo = Some(novo);
        }
        if !self.mexendo {
            // o look e os trechos apagados não mudam as miniaturas
            let base = Ajustes { look: 0, apagados: Vec::new(), ..self.sessao.ajustes.clone() };
            if self.looks_de.as_ref() != Some(&base) {
                o.looks(self.sessao.foto.clone(), base.clone());
                self.looks_de = Some(base);
            }
        }
    }

    pub fn trocar(&mut self, f: Ferramenta) {
        if self.ferramenta != f {
            self.sessao.confirmar();
            self.ferramenta = f;
            self.original = false;
            self.pro.conta_gotas = false;
            self.traco.clear();
            self.zoom = 1.0;
            self.desloca = Vec2::ZERO;
        }
    }

    fn teclas(&mut self, ui: &Ui) -> Saida {
        if self.exportar || self.janela_aberta() || self.pro.procurando.is_some() || ui.ctx().text_edit_focused() {
            return Saida::Nada;
        }
        let (volta, refaz, exporta, esc) = ui.input_mut(|i| {
            let refaz = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
            (i.consume_key(Modifiers::COMMAND, Key::Z), refaz, i.consume_key(Modifiers::COMMAND, Key::E), i.consume_key(Modifiers::NONE, Key::Escape))
        });
        if volta {
            self.sessao.desfazer();
        }
        if refaz {
            self.sessao.refazer();
        }
        if exporta {
            self.exportar = true;
        }
        if esc {
            if !self.traco.is_empty() {
                self.traco.clear();
            } else if self.pro.conta_gotas {
                self.pro.conta_gotas = false;
            } else if self.ferramenta != Ferramenta::Ajustes {
                self.trocar(Ferramenta::Ajustes);
            } else {
                return Saida::Inicio;
            }
        }
        Saida::Nada
    }

    pub fn tela(&mut self, ui: &mut Ui, t: &Tema, o: &Oficina) -> Saida {
        let saida = self.teclas(ui);
        let r = ui.max_rect();
        self.mexendo = false;
        let barra = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
        ui.painter().rect_filled(barra, 26.0, t.foco);
        ui.scope_builder(UiBuilder::new().max_rect(barra.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)), |ui| self.barra(ui, t));
        let baixo = Rect::from_min_max(pos2(r.left(), barra.bottom() + 10.0), r.max);
        let painel = Rect::from_min_max(pos2(r.right() - 300.0, baixo.top()), r.max);
        // o painel vem antes: ele diz se há um controle sendo arrastado
        ui.scope_builder(UiBuilder::new().max_rect(painel), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.ferramenta {
                f if self.modo_pro && f != Ferramenta::Apagar => self.painel_pro(ui, t, o),
                Ferramenta::Mascaras | Ferramenta::Moldura => {}
                Ferramenta::Ajustes => self.ajustes(ui, t),
                Ferramenta::Cortar => self.cortar(ui, t),
                Ferramenta::Apagar => self.apagar(ui, t),
            });
        });
        let tira = if self.ferramenta == Ferramenta::Ajustes { 104.0 } else { 0.0 };
        let palco = Rect::from_min_max(baixo.min, pos2(painel.left() - 10.0, r.bottom() - tira));
        self.palco(ui, t, palco, o);
        if tira > 0.0 {
            let faixa = Rect::from_min_max(pos2(baixo.left(), palco.bottom() + 10.0), pos2(palco.right(), r.bottom()));
            ui.painter().rect_filled(faixa, 22.0, t.cartao);
            ui.scope_builder(UiBuilder::new().max_rect(faixa.shrink2(vec2(10.0, 8.0))), |ui| self.tira(ui, t, o));
        }
        self.janelas_pro(ui.ctx(), t, o);
        if self.exportar {
            self.janela_exportar(ui.ctx(), t, o);
        }
        // guarda sozinho depois de dois segundos parado
        let agora = ui.input(|i| i.time);
        if self.mexendo || ui.input(|i| i.pointer.any_down()) {
            self.mudou_em = agora;
        } else if self.guardado.as_ref() != Some(&self.sessao.ajustes) {
            if agora - self.mudou_em > 2.0 {
                self.guardar(o);
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        saida
    }

    fn barra(&mut self, ui: &mut Ui, t: &Tema) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let curta = ui.available_width() < 960.0;
        let todas = [("luz", "Ajustes", Ferramenta::Ajustes), ("cortar", "Cortar", Ferramenta::Cortar), ("apagar", "Apagar objeto", Ferramenta::Apagar), ("mascara", "Máscaras", Ferramenta::Mascaras), ("moldura", "Moldura", Ferramenta::Moldura)];
        for (ic, nome, f) in todas.into_iter().take(if self.modo_pro { 5 } else { 3 }) {
            if self.modo_pro && curta {
                // janela estreita: só os ícones, com o nome ao parar o ponteiro
                if redondo(ui, t, ic, nome, 40.0, self.ferramenta == f, true).clicked() {
                    self.trocar(f);
                }
                continue;
            }
            let sim = self.ferramenta == f;
            let (fundo, cor) = if sim { (Color32::WHITE, Color32::BLACK) } else { (Color32::TRANSPARENT, t.texto) };
            if pilula(ui, ic, nome, normal(13.0), vec2(0.0, 40.0), fundo, cor, t, Some(sim)).clicked() {
                self.trocar(f);
            }
        }
        ui.add_space(6.0);
        let (l, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
        ui.painter().rect_filled(l, 0.0, t.trilha);
        ui.add_space(6.0);
        if redondo(ui, t, "desfazer", "Desfazer (Ctrl+Z)", 40.0, false, self.sessao.pode_desfazer() && self.pro.procurando.is_none()).clicked() {
            self.sessao.desfazer();
        }
        if redondo(ui, t, "refazer", "Refazer (Ctrl+Y)", 40.0, false, self.sessao.pode_refazer() && self.pro.procurando.is_none()).clicked() {
            self.sessao.refazer();
        }
        if redondo(ui, t, "comparar", "Ver como era", 40.0, self.original, true).clicked() {
            self.original = !self.original;
        }
        ui.add_space(6.0);
        let (fundo, cor) = if self.modo_pro { (Color32::from_rgb(0xFF, 0xD0, 0x3B), Color32::BLACK) } else { (t.alto, t.texto) };
        if pilula(ui, "", "Pro", forte(13.0), vec2(56.0, 34.0), fundo, cor, t, Some(self.modo_pro)).on_hover_text("Ferramentas avançadas").clicked() {
            self.trocar_pro();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pilula(ui, "", "Exportar", forte(13.0), vec2(0.0, 40.0), t.destaque, t.sobre, t, None).on_hover_text("Ctrl+E").clicked() {
                self.exportar = true;
            }
            ui.add_space(8.0);
            let texto = if self.original { "Original".into() } else { self.nome.clone() };
            ui.add(Label::new(RichText::new(texto).color(t.sub)).truncate());
        });
    }

    /// Um controle do painel, já ligado ao histórico.
    pub fn controle(&mut self, ui: &mut Ui, t: &Tema, chave: &str, nome: &str, faixa: [f64; 2], padrao: f64, unidade: &str) {
        let mut v = self.sessao.ajustes.valor(chave).unwrap_or(0.0);
        let texto = if faixa[0] < 0.0 && v > 0.0 { format!("+{v:.0}{unidade}") } else { format!("{v:.0}{unidade}") };
        let (mudou, fim) = deslizante(ui, t, nome, &mut v, faixa, padrao, texto);
        if mudou {
            self.sessao.definir(chave, v);
            self.original = false;
            self.mexendo = !fim;
        }
        if fim {
            self.sessao.confirmar();
        } else if ui.ctx().is_being_dragged(ui.scope_id().with(("deslizante", nome))) {
            self.mexendo = true;
        }
    }

    fn ajustes(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
            histograma(ui.painter(), r, &self.histograma);
        });
        if self.sessao.ajustes.look > 0 {
            cartao(ui, t, |ui| {
                let nome = format!("Força do look {}", LOOKS[self.sessao.ajustes.look].0);
                self.controle(ui, t, "look_forca", &nome, [0.0, 100.0], 100.0, "%");
            });
        }
        for (i, (nome, grupo)) in [("Luz", Grupo::Luz), ("Cor", Grupo::Cor), ("Detalhes", Grupo::Detalhes)].into_iter().enumerate() {
            cartao(ui, t, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if cabecalho(ui, t, nome, self.abertos[i]) {
                    self.abertos[i] = !self.abertos[i];
                }
                if self.abertos[i] {
                    ui.add_space(4.0);
                    for c in CONTROLES.iter().filter(|c| c.grupo == grupo) {
                        self.controle(ui, t, c.chave, c.nome, [c.min, 100.0], 0.0, "");
                    }
                }
            });
        }
    }

    pub fn cortar(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            ui.label(RichText::new("Proporção").font(forte(15.0)));
            let w = (ui.available_width() - 8.0) / 2.0;
            for par in (0..PROPORCOES.len()).collect::<Vec<_>>().chunks(2) {
                ui.horizontal(|ui| {
                    for &i in par {
                        if opcao(ui, t, "", PROPORCOES[i].0, vec2(w, 40.0), self.sessao.ajustes.proporcao == i).clicked() {
                            self.sessao.proporcao(i);
                        }
                    }
                });
            }
            ui.add_space(8.0);
            self.controle(ui, t, "angulo", "Endireitar", [-45.0, 45.0], 0.0, "°");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if opcao(ui, t, "girar", "Girar", vec2(w, 44.0), false).clicked() {
                    self.sessao.girar();
                }
                if opcao(ui, t, "espelhar", "Espelhar", vec2(w, 44.0), false).clicked() {
                    self.sessao.espelhar();
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Arraste a foto para escolher o que fica no corte. A roda do mouse aproxima.").color(t.sub));
        });
    }

    fn apagar(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            ui.label(RichText::new("Apagar objeto").font(forte(15.0)));
            let w = ui.available_width();
            for (ic, nome, m) in [("pincel", "Pincel", ModoApagar::Pincel), ("contorno", "Contorno", ModoApagar::Contorno), ("fio", "Linha", ModoApagar::Linha)] {
                if opcao(ui, t, ic, nome, vec2(w, 44.0), self.modo == m).clicked() {
                    self.modo = m;
                }
            }
            let dica = match self.modo {
                ModoApagar::Pincel => "Pinte por cima do que quer apagar. Ao soltar, o objeto some.",
                ModoApagar::Contorno => "Desenhe uma volta em torno do objeto. Tudo dentro dela some.",
                ModoApagar::Linha => "Arraste de uma ponta à outra do fio ou do poste.",
            };
            ui.label(RichText::new(dica).color(t.sub));
            if self.modo != ModoApagar::Contorno {
                let texto = format!("{:.0}", self.pincel);
                deslizante(ui, t, "Tamanho", &mut self.pincel, [4.0, 120.0], 30.0, texto);
            }
            ui.label(RichText::new("A roda do mouse aproxima. Com o botão direito você arrasta a foto.").color(t.sub));
            let n = self.sessao.ajustes.apagados.len();
            if n > 0 {
                let texto = if n == 1 { "1 trecho apagado".into() } else { format!("{n} trechos apagados") };
                ui.label(texto);
                if opcao(ui, t, "", "Trazer tudo de volta", vec2(w, 44.0), false).clicked() {
                    self.sessao.ajustes.apagados.clear();
                    self.sessao.confirmar();
                }
            }
        });
    }

    fn tira(&mut self, ui: &mut Ui, t: &Tema, o: &Oficina) {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(118.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                for (nome, meus) in [("Looks", false), ("Meus presets", true)] {
                    if opcao(ui, t, "", nome, vec2(118.0, 36.0), self.pro.meus == meus).clicked() {
                        self.pro.meus = meus;
                    }
                }
            });
            ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if self.pro.meus {
                        self.meus_presets(ui, t, o);
                        return;
                    }
                    for (i, (nome, _)) in LOOKS.iter().enumerate() {
                        if Self::quadro(ui, t, nome, self.looks.get(i), "", self.sessao.ajustes.look == i).clicked() {
                            self.sessao.escolher_look(i);
                            self.original = false;
                        }
                    }
                });
            });
        });
    }

    fn palco(&mut self, ui: &mut Ui, t: &Tema, quadro: Rect, o: &Oficina) {
        ui.painter().rect_filled(quadro, 26.0, Color32::from_black_alpha(110));
        let area = quadro.shrink(14.0);
        let resp = ui.interact(quadro, ui.scope_id().with("palco"), Sense::click_and_drag());
        let livre = self.ferramenta != Ferramenta::Cortar;
        let Some((tam, vista, textura)) = self.tela.as_ref().map(|x| (x.textura.size_vec2(), x.vista, x.textura.id())) else {
            self.pedir(area.size(), ui.pixels_per_point(), o);
            ui.painter().text(quadro.center(), Align2::CENTER_CENTER, "Preparando…", normal(14.0), t.sub);
            return;
        };
        let base = encaixar(area, tam.x, tam.y);
        let roda = if resp.hovered() { ui.input(|i| i.smooth_scroll_delta().y / 300.0 + i.zoom_delta().ln()) } else { 0.0 };
        if livre {
            if roda != 0.0 {
                let antes = self.zoom;
                self.zoom = (self.zoom * roda.exp()).clamp(1.0, 8.0);
                // o ponto embaixo do ponteiro fica parado
                if let Some(m) = resp.hover_pos() {
                    let d = m - base.center() - self.desloca;
                    self.desloca -= d * (self.zoom / antes - 1.0);
                }
            }
            let anda = self.ferramenta != Ferramenta::Apagar && !self.ocupado && resp.dragged();
            let arrasta = resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) || anda;
            if arrasta {
                self.desloca += resp.drag_delta();
            }
            if self.ferramenta == Ferramenta::Ajustes && resp.double_clicked() {
                self.zoom = if self.zoom > 1.0 { 1.0 } else { 3.0 };
                self.desloca = Vec2::ZERO;
            }
            let sobra = ((base.size() * self.zoom - area.size()) / 2.0).max(Vec2::ZERO);
            self.desloca = self.desloca.clamp(-sobra, sobra);
        } else {
            if resp.dragged() {
                let d = resp.drag_delta() / base.size();
                self.sessao.mover_corte(d.x as f64, d.y as f64, 1.0);
                self.mexendo = true;
            }
            if roda != 0.0 {
                self.sessao.mover_corte(0.0, 0.0, roda.exp() as f64);
                self.mexendo = true;
                ui.ctx().request_repaint();
            } else if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                self.sessao.confirmar();
            }
        }
        let foto = Rect::from_center_size(base.center() + self.desloca, base.size() * self.zoom);
        let p = ui.painter_at(quadro);
        // ampliada, a foto acompanha o canto redondo do quadro
        let janela = foto.intersect(quadro.shrink(6.0));
        let uv = |m: Pos2| ((m - foto.min) / foto.size()).to_pos2();
        let canto = if self.zoom > 1.0 { 20 } else { 0 };
        Image::from_texture((textura, tam)).uv(Rect::from_min_max(uv(janela.min), uv(janela.max))).corner_radius(canto).paint_at(ui, janela);
        match self.ferramenta {
            Ferramenta::Cortar => {
                let fio = Stroke::new(1.0, Color32::from_white_alpha(110));
                for k in [1.0 / 3.0, 2.0 / 3.0] {
                    p.vline(foto.left() + foto.width() * k, foto.y_range(), fio);
                    p.hline(foto.x_range(), foto.top() + foto.height() * k, fio);
                }
                p.rect_stroke(foto, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
            }
            // só pinta quando a foto na tela já é a inteira: a posição do traço depende disso
            Ferramenta::Apagar if vista == Vista::Inteira => self.pintar(ui, &p, &resp, foto),
            Ferramenta::Apagar => {}
            _ => self.ocupado = self.palco_pro(ui, &p, &resp, foto, vista, o),
        }
        if let Some(texto) = self.pro.procurando.or(self.apagando.is_some().then_some("Apagando…")) {
            let r = Rect::from_center_size(pos2(quadro.center().x, quadro.top() + 34.0), vec2(118.0, 36.0));
            ui.painter().rect_filled(r, 18.0, t.alto);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, texto, normal(13.0), t.texto);
        }
        self.pedir(area.size(), ui.pixels_per_point(), o);
    }

    fn pintar(&mut self, ui: &Ui, p: &Painter, resp: &Response, foto: Rect) {
        let maior = foto.width().max(foto.height());
        let raio = self.pincel as f32 / 2.0;
        let na_foto = |m: Pos2| [((m.x - foto.left()) / foto.width()) as f64, ((m.y - foto.top()) / foto.height()) as f64];
        if (resp.dragged_by(PointerButton::Primary) || resp.clicked())
            && self.apagando.is_none()
            && let Some(m) = resp.interact_pointer_pos()
        {
            if resp.drag_started()
                && let Some(inicio) = ui.input(|i| i.pointer.press_origin())
            {
                self.traco = vec![na_foto(inicio)];
            }
            let novo = na_foto(m);
            if self.traco.last() != Some(&novo) {
                self.traco.push(novo);
            }
        }
        if (resp.drag_stopped_by(PointerButton::Primary) || resp.clicked()) && !self.traco.is_empty() {
            let traco = std::mem::take(&mut self.traco);
            // uma volta precisa de tamanho; um toque sem querer não apaga nada
            let vale = self.modo != ModoApagar::Contorno || traco.len() > 3;
            if vale && self.sessao.apagar(self.modo, Vista::Inteira, &traco, (raio / maior) as f64) {
                self.apagando = Some((self.pedido + 1, traco, (raio / maior) as f64, self.modo));
            }
        }
        let cor = Color32::from_rgba_unmultiplied(0xFF, 0x5A, 0x6E, 140);
        let guardado = self.apagando.as_ref().map(|a| (&a.1, a.2, a.3));
        if let Some((traco, r, modo)) = guardado.or((!self.traco.is_empty()).then_some((&self.traco, (raio / maior) as f64, self.modo))) {
            let tela = |q: &[f64; 2]| pos2(foto.left() + q[0] as f32 * foto.width(), foto.top() + q[1] as f32 * foto.height());
            let r = r as f32 * maior;
            let mut pts: Vec<Pos2> = traco.iter().map(tela).collect();
            if modo == ModoApagar::Linha {
                pts = vec![pts[0], pts[pts.len() - 1]];
            }
            if modo == ModoApagar::Contorno {
                p.add(Shape::closed_line(pts, Stroke::new(3.0, cor)));
            } else {
                // uma malha só, para a transparência não somar onde o traço passa por cima dele mesmo
                p.add(Shape::line(pts.clone(), Stroke::new(r * 2.0, cor)));
                if pts.len() == 1 || pts[0] == pts[pts.len() - 1] {
                    p.circle_filled(pts[0], r, cor);
                }
            }
        }
        if self.modo != ModoApagar::Contorno
            && let Some(m) = resp.hover_pos()
        {
            p.circle_stroke(m, raio, Stroke::new(1.5, Color32::WHITE));
            p.circle_stroke(m, raio + 1.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
        }
    }

    fn janela_exportar(&mut self, ctx: &Context, t: &Tema, o: &Oficina) {
        let r = crate::vidro::janela(ctx, t, "exportar", 380.0, |ui| {
            ui.label(RichText::new("Exportar foto").font(forte(18.0)));
            ui.add_space(6.0);
            ui.label(RichText::new("Formato").color(t.sub));
            let w = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                for (nome, f) in [("JPEG", Formato::Jpeg), ("PNG", Formato::Png)] {
                    if opcao(ui, t, "", nome, vec2(w, 40.0), self.formato == f).clicked() {
                        self.formato = f;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Tamanho").color(t.sub));
            let (fw, fh) = self.sessao.foto.tamanho_final(&self.sessao.ajustes);
            for linha in [[("Original", 0), ("4096 px", 4096)], [("2048 px", 2048), ("1080 px", 1080)]] {
                ui.horizontal(|ui| {
                    for (nome, l) in linha {
                        if opcao(ui, t, "", nome, vec2(w, 40.0), self.lado == l).clicked() {
                            self.lado = l;
                        }
                    }
                });
            }
            let k = if self.lado == 0 { 1.0 } else { (self.lado as f64 / fw.max(fh) as f64).min(1.0) };
            ui.label(RichText::new(format!("{:.0} × {:.0} pixels", fw as f64 * k, fh as f64 * k)).color(t.sub));
            if self.formato == Formato::Jpeg {
                ui.add_space(6.0);
                let texto = format!("{:.0}%", self.qualidade);
                deslizante(ui, t, "Qualidade", &mut self.qualidade, [40.0, 100.0], 92.0, texto);
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if opcao(ui, t, "", "Cancelar", vec2(w, 48.0), false).clicked() {
                    self.exportar = false;
                }
                let texto = if self.exportando { "Salvando…" } else { "Salvar" };
                if pilula(ui, "", texto, forte(15.0), vec2(w, 48.0), t.destaque, t.sobre, t, None).clicked() && !self.exportando {
                    self.exportando = true;
                    let ext = if self.formato == Formato::Png { "png" } else { "jpg" };
                    o.escolher_destino(Path::new(&self.origem).with_file_name(format!("{}-editada.{ext}", self.nome)), self.formato);
                }
            });
        });
        if r.should_close() {
            self.exportar = false;
        }
    }

    pub fn exportar_em(&mut self, destino: Option<PathBuf>, o: &Oficina) -> Result<(), String> {
        let Some(d) = destino else {
            self.exportando = false;
            return Ok(());
        };
        let igual = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if igual(&d, Path::new(&self.origem)) {
            self.exportando = false;
            return Err("Escolha outro nome: esse arquivo é a foto original.".into());
        }
        self.exportar = false;
        o.exportar(self.sessao.foto.clone(), self.sessao.ajustes.clone(), self.formato, self.qualidade as u8, self.lado, d);
        Ok(())
    }
}

fn histograma(p: &Painter, r: Rect, h: &[Vec<u32>; 3]) {
    // a coluna mais alta costuma ser um estouro nas pontas: a escala vem do miolo
    let teto = h.iter().flat_map(|c| c.iter().skip(2).take(252)).copied().max().unwrap_or(0).max(1) as f32;
    for (c, cor) in h.iter().zip([[0xE5, 0x53, 0x4B], [0x57, 0xAB, 0x5A], [0x5B, 0x8D, 0xEF]]) {
        let cor = Color32::from_rgba_unmultiplied(cor[0], cor[1], cor[2], 130);
        let mut m = Mesh::default();
        for (i, v) in c.iter().enumerate() {
            let x = r.left() + r.width() * i as f32 / (c.len() - 1).max(1) as f32;
            let y = r.bottom() - r.height() * (*v as f32 / teto).min(1.0).sqrt();
            m.colored_vertex(pos2(x, y), cor);
            m.colored_vertex(pos2(x, r.bottom()), cor);
            if i > 0 {
                let k = i as u32 * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1);
            }
        }
        p.add(Shape::mesh(m));
    }
}
