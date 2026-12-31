//! O modo Pro da tela de foto: revelar, máscaras, moldura, textos e os presets.
use crate::editor::{Editor, Ferramenta};
use crate::trabalho::Oficina;
use crate::visual::*;
use eframe::egui::*;
use nucleo::pro::{self, AJUSTES_MASCARA, CONTROLES_PRO, ControlePro, FORMA_MASCARA, MODELOS, SECOES};
use nucleo::{CONTROLES, Comando, FONTES, TipoMascara, Vista};

const CORES_MISTURA: [u32; 8] = [0xE5484D, 0xF08C3A, 0xF2CF3B, 0x5BB65B, 0x45C4C4, 0x4B7BEC, 0x9A63E0, 0xE056A8];
const CORES_MOLDURA: [u32; 10] = [0xFFFFFF, 0xF0E8E2, 0x0C0C0C, 0x8C2F39, 0xD98E4A, 0xE7C65B, 0x5C7A5A, 0x3E6E8E, 0x4A4A78, 0xD7A6B3];

fn cor(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// O estado das telas do modo Pro que não faz parte da edição.
#[derive(Default)]
pub struct EstadoPro {
    secao: usize,
    canal: usize,
    parte: usize,
    tom: usize,
    /// O próximo clique na foto escolhe o cinza de referência.
    pub conta_gotas: bool,
    /// Escolhendo a máscara que vai entrar.
    nova: bool,
    apaga: bool,
    pega: Option<usize>,
    ponto: Option<usize>,
    texto: Option<usize>,
    /// O que está sendo procurado na foto.
    pub procurando: Option<&'static str>,
    pub onda: bool,
    pub escopo: Option<TextureHandle>,
    pub meus: bool,
    pub presets: Option<Vec<(String, TextureHandle)>>,
    preset: String,
    guardar: Option<String>,
    excluir: bool,
}

/// Fila de escolhas que quebra de linha.
fn fichas(ui: &mut Ui, t: &Tema, nomes: impl IntoIterator<Item = (&'static str, &'static str)>, escolhida: Option<usize>) -> Option<usize> {
    let mut r = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, (ic, n)) in nomes.into_iter().enumerate() {
            let sim = escolhida == Some(i);
            let (fundo, tinta) = if sim { (t.destaque, t.sobre) } else { (t.alto, t.texto) };
            let fonte = normal(12.5);
            let w = ui.painter().layout_no_wrap(n.into(), fonte.clone(), tinta).size().x + if ic.is_empty() { 24.0 } else { 48.0 };
            if pilula(ui, ic, n, fonte, vec2(w, 34.0), fundo, tinta, t, Some(sim)).clicked() {
                r = Some(i);
            }
        }
    });
    r
}

fn nomes(l: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    l.iter().map(|n| ("", *n)).collect()
}

fn dica(ui: &mut Ui, t: &Tema, texto: &str) {
    ui.label(RichText::new(texto).color(t.sub));
}

fn titulo(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).font(forte(14.0)));
}

fn cores(ui: &mut Ui, t: &Tema, escolhida: u32) -> Option<u32> {
    let mut r = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for c in CORES_MOLDURA {
            let (q, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            ui.painter().circle(q.center(), 11.0, cor(c), Stroke::new(1.0, t.trilha));
            if c == escolhida || resp.has_focus() {
                ui.painter().circle_stroke(q.center(), 13.5, Stroke::new(2.0, t.destaque));
            }
            resp.widget_info(|| WidgetInfo::selected(accesskit::Role::Button, true, c == escolhida, format!("Cor #{c:06X}")));
            if resp.clicked() {
                r = Some(c);
            }
        }
    });
    r
}

/// Interpolação que não passa dos pontos, só para desenhar a curva do jeito que o motor aplica.
fn curva_em(p: &[[f64; 2]], x: f64) -> f64 {
    let (a, b) = (p[0], p[p.len() - 1]);
    if x <= a[0] {
        return a[1];
    }
    if x >= b[0] {
        return b[1];
    }
    let i = p.iter().rposition(|q| q[0] <= x).unwrap_or(0).min(p.len() - 2);
    let d = |k: usize| (p[k + 1][1] - p[k][1]) / (p[k + 1][0] - p[k][0]).max(1e-4);
    let m = |k: usize| match k {
        0 => d(0),
        k if k == p.len() - 1 => d(k - 1),
        k if d(k - 1) * d(k) <= 0.0 => 0.0,
        k => 2.0 * d(k - 1) * d(k) / (d(k - 1) + d(k)),
    };
    let h = (p[i + 1][0] - p[i][0]).max(1e-4);
    let t = (x - p[i][0]) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1] + (t3 - 2.0 * t2 + t) * h * m(i) + (3.0 * t2 - 2.0 * t3) * p[i + 1][1] + (t3 - t2) * h * m(i + 1)
}

fn na_foto(foto: Rect, m: Pos2) -> [f64; 2] {
    [((m.x - foto.left()) / foto.width()) as f64, ((m.y - foto.top()) / foto.height()) as f64]
}

fn na_tela(foto: Rect, p: [f64; 2]) -> Pos2 {
    pos2(foto.left() + p[0] as f32 * foto.width(), foto.top() + p[1] as f32 * foto.height())
}

impl Editor {
    /// Faz o pedido agora ou, se ele precisa procurar algo na foto, manda para outra linha.
    fn mandar(&mut self, c: Comando, o: &Oficina) {
        let demora = matches!(c, Comando::MascaraVolta { .. }) || matches!(c, Comando::MascaraNova { tipo } if tipo.procura());
        if demora {
            self.sessao.confirmar();
            self.pro.procurando = Some("Procurando…");
            o.procurar(self.sessao.foto.clone(), self.sessao.ajustes.clone(), c);
        } else {
            self.fazer(c);
        }
    }

    pub fn fazer(&mut self, c: Comando) {
        self.original = false;
        if let Err(e) = self.sessao.fazer(c, None) {
            self.recados.push(e);
        }
    }

    pub fn trocar_pro(&mut self) {
        self.modo_pro = !self.modo_pro;
        self.pro.conta_gotas = false;
        if !self.modo_pro && matches!(self.ferramenta, Ferramenta::Mascaras | Ferramenta::Moldura) {
            self.trocar(Ferramenta::Ajustes);
        }
    }

    /// Um controle do modo Pro. `chave` leva "m:" na frente quando é da máscara aberta.
    fn controle_pro(&mut self, ui: &mut Ui, t: &Tema, c: &ControlePro, chave: &str) {
        let mut v = match chave.strip_prefix("m:") {
            Some(k) => self.sessao.mascara().and_then(|i| self.sessao.ajustes.mascaras[i].valor(k)),
            None => self.sessao.ajustes.valor(chave),
        }
        .unwrap_or(c.padrao);
        if !c.opcoes.is_empty() {
            ui.label(c.nome);
            if let Some(i) = fichas(ui, t, nomes(c.opcoes), Some(v as usize)) {
                self.sessao.definir(chave, i as f64);
                self.sessao.confirmar();
            }
            return;
        }
        let texto = if c.divide != 1.0 { format!("{:.1}", v / c.divide) } else { format!("{}{v:.0}", if c.min < 0.0 && v > 0.0 { "+" } else { "" }) };
        ui.push_id(chave, |ui| {
            let (mudou, fim) = deslizante(ui, t, c.nome, &mut v, [c.min, c.max], c.padrao, texto);
            if mudou {
                if chave.starts_with("m:a_") {
                    // com a máscara pintada por cima não dá para ver o ajuste
                    self.sessao.mostrar = 0;
                }
                self.sessao.definir(chave, v);
                self.original = false;
                self.mexendo = !fim;
            }
            if fim {
                self.sessao.confirmar();
            } else if ui.ctx().is_being_dragged(ui.scope_id().with(("deslizante", c.nome))) {
                self.mexendo = true;
            }
        });
    }

    pub fn painel_pro(&mut self, ui: &mut Ui, t: &Tema, o: &Oficina) {
        ui.add_enabled_ui(self.pro.procurando.is_none(), |ui| match self.ferramenta {
            Ferramenta::Mascaras => self.mascaras(ui, t, o),
            Ferramenta::Moldura => self.moldura(ui, t),
            Ferramenta::Cortar => {
                self.cortar(ui, t);
                self.perspectiva(ui, t);
            }
            _ => self.revelar(ui, t),
        });
    }

    fn revelar(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::click());
            if let Some(x) = &self.pro.escopo {
                Image::from_texture(x).paint_at(ui, r);
            }
            resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, if self.pro.onda { "Forma de onda" } else { "Histograma" }));
            if resp.on_hover_text("Clique para trocar entre histograma e forma de onda").clicked() {
                self.pro.onda = !self.pro.onda;
            }
        });
        if self.sessao.ajustes.look > 0 {
            cartao(ui, t, |ui| {
                let nome = format!("Força do look {}", nucleo::LOOKS[self.sessao.ajustes.look].0);
                self.controle(ui, t, "look_forca", &nome, [0.0, 100.0], 100.0, "%");
            });
        }
        cartao(ui, t, |ui| {
            if let Some(i) = fichas(ui, t, SECOES.iter().map(|s| ("", s.0)), Some(self.pro.secao)) {
                self.pro.secao = i;
                self.pro.conta_gotas = false;
            }
        });
        let (nome, simples) = SECOES[self.pro.secao];
        cartao(ui, t, |ui| {
            let mut filtro: Box<dyn Fn(&str) -> bool> = Box::new(|_| true);
            match nome {
                "Cor" => {
                    let texto = if self.pro.conta_gotas { "Clique em algo cinza" } else { "Escolher neutro" };
                    match fichas(ui, t, [("conta", texto), ("foto", "Como veio")], self.pro.conta_gotas.then_some(0)) {
                        Some(0) => self.pro.conta_gotas = !self.pro.conta_gotas,
                        Some(_) => {
                            self.sessao.definir("temperatura", 0.0);
                            self.sessao.definir("matiz", 0.0);
                            self.sessao.confirmar();
                        }
                        None => {}
                    }
                }
                "Curva" => {
                    if let Some(i) = fichas(ui, t, nomes(&["Geral", "Vermelho", "Verde", "Azul"]), Some(self.pro.canal)) {
                        self.pro.canal = i;
                    }
                    self.curva(ui, t);
                    dica(ui, t, "Clique na linha para criar um ponto. Dois cliques no ponto tiram ele.");
                }
                "Misturador" => {
                    if let Some(i) = fichas(ui, t, nomes(&["Matiz", "Saturação", "Luminância"]), Some(self.pro.parte)) {
                        self.pro.parte = i;
                    }
                    let p = ["h_", "s_", "l_"][self.pro.parte];
                    filtro = Box::new(move |k| k.starts_with(p));
                }
                "Gradação" => {
                    if let Some(i) = fichas(ui, t, nomes(&["Sombras", "Meios-tons", "Realces", "Tudo"]), Some(self.pro.tom)) {
                        self.pro.tom = i;
                    }
                    let p = ["gs_", "gm_", "gr_", "gg_"][self.pro.tom];
                    self.roda(ui, t, p);
                    filtro = Box::new(move |k| k.starts_with(p) || k.starts_with("g_"));
                }
                _ => {}
            }
            for c in simples.iter().filter_map(|k| CONTROLES.iter().find(|c| c.chave == *k)) {
                self.controle(ui, t, c.chave, c.nome, [c.min, 100.0], 0.0, "");
            }
            for (i, c) in CONTROLES_PRO.iter().filter(|c| c.secao == nome && filtro(c.chave)).enumerate() {
                let antes = ui.cursor().min;
                self.controle_pro(ui, t, c, c.chave);
                if nome == "Misturador" {
                    // a cor ao lado do nome
                    let x = antes.x + ui.painter().layout_no_wrap(c.nome.into(), normal(12.5), t.texto).size().x;
                    ui.painter().circle_filled(pos2(x + 12.0, antes.y + 8.0), 5.0, cor(CORES_MISTURA[i % 8]));
                }
            }
            if nome == "Filme" && opcao(ui, t, "sortear", "Sortear poeira, luz e grão", vec2(ui.available_width(), 40.0), false).clicked() {
                self.fazer(Comando::Sortear);
            }
        });
    }

    fn curva(&mut self, ui: &mut Ui, t: &Tema) {
        // à esquerda e embaixo ficam os eixos
        let lado = (ui.available_width() - 56.0).min(220.0);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), lado + 52.0), Sense::click_and_drag());
        let q = Rect::from_min_size(pos2(r.center().x - (lado + 56.0) / 2.0 + 44.0, r.top() + 10.0), Vec2::splat(lado));
        let canal = self.pro.canal;
        let mut pontos = self.sessao.ajustes.curvas[canal].clone();
        if pontos.is_empty() {
            pontos = vec![[0.0, 0.0], [1.0, 1.0]];
        }
        let na = |p: [f64; 2]| pos2(q.left() + p[0] as f32 * q.width(), q.bottom() - p[1] as f32 * q.height());
        let de = |m: Pos2| [((m.x - q.left()) / q.width()).clamp(0.0, 1.0) as f64, ((q.bottom() - m.y) / q.height()).clamp(0.0, 1.0) as f64];
        let perto = |pts: &[[f64; 2]], m: Pos2| pts.iter().position(|p| na(*p).distance(m) < 14.0);
        let mut nova = None;
        if resp.double_clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|m| perto(&pontos, m)).filter(|_| pontos.len() > 2) {
                pontos.remove(i);
                self.pro.ponto = None;
                nova = Some(true);
            }
        } else if resp.drag_started() || resp.clicked() {
            let m = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or(q.center());
            self.pro.ponto = perto(&pontos, m).or_else(|| {
                let p = de(m);
                let i = pontos.iter().position(|x| x[0] > p[0]).unwrap_or(pontos.len());
                pontos.insert(i, p);
                nova = Some(resp.clicked());
                Some(i)
            });
        }
        if resp.dragged()
            && let (Some(i), Some(m)) = (self.pro.ponto.filter(|i| *i < pontos.len()), resp.interact_pointer_pos())
        {
            let p = de(m);
            let esq = if i == 0 { 0.0 } else { pontos[i - 1][0] + 0.02 };
            let dir = if i + 1 == pontos.len() { 1.0 } else { pontos[i + 1][0] - 0.02 };
            pontos[i] = [p[0].clamp(esq, dir.max(esq)), p[1]];
            nova = Some(false);
            self.mexendo = true;
        }
        if let Some(fim) = nova {
            self.fazer(Comando::Curva { canal, pontos: pontos.clone() });
            if fim {
                self.sessao.confirmar();
            }
        }
        if resp.drag_stopped() {
            self.sessao.confirmar();
        }
        let p = ui.painter();
        let c = [t.texto, Color32::from_rgb(0xFF, 0x6B, 0x6B), Color32::from_rgb(0x57, 0xBB, 0x57), Color32::from_rgb(0x6B, 0x9B, 0xFF)][canal];
        let letra = FontId::proportional(10.5);
        let grade = t.sub.gamma_multiply(0.45);
        for k in 0..=4 {
            let n = (k * 25).to_string();
            let k = k as f64 / 4.0;
            p.line_segment([na([k, 0.0]), na([k, 1.0])], Stroke::new(1.0, grade));
            p.line_segment([na([0.0, k]), na([1.0, k])], Stroke::new(1.0, grade));
            p.text(na([k, 0.0]) + vec2(0.0, 11.0), Align2::CENTER_TOP, &n, letra.clone(), t.sub);
            p.text(na([0.0, k]) - vec2(11.0, 0.0), Align2::RIGHT_CENTER, &n, letra.clone(), t.sub);
        }
        // do escuro ao claro: embaixo o tom que entra, à esquerda o que sai
        let claro = if canal == 0 { Color32::WHITE } else { c };
        let faixa = |cantos: [Pos2; 4]| {
            let mut m = Mesh::default();
            for (i, x) in cantos.into_iter().enumerate() {
                m.colored_vertex(x, if i < 2 { Color32::BLACK } else { claro });
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            Shape::mesh(m)
        };
        let (e, b) = (q.left() - 7.0, q.bottom() + 3.0);
        p.add(faixa([pos2(q.left(), b), pos2(q.left(), b + 4.0), pos2(q.right(), b), pos2(q.right(), b + 4.0)]));
        p.add(faixa([pos2(e, q.bottom()), pos2(e + 4.0, q.bottom()), pos2(e, q.top()), pos2(e + 4.0, q.top())]));
        p.text(pos2(q.center().x, q.bottom() + 26.0), Align2::CENTER_TOP, "Entrada", letra.clone(), t.sub);
        let sai = p.layout_no_wrap("Saída".into(), letra, t.sub);
        let canto = pos2(q.left() - 44.0, q.center().y + sai.size().x / 2.0);
        p.add(epaint::TextShape::new(canto, sai, t.sub).with_angle(-std::f32::consts::FRAC_PI_2));
        // sem mudança nenhuma, a curva é esta reta
        p.extend(Shape::dashed_line(&[na([0.0, 0.0]), na([1.0, 1.0])], Stroke::new(1.0, t.sub), 4.0, 4.0));
        let linha = (0..=64).map(|k| { let x = k as f64 / 64.0; na([x, curva_em(&pontos, x).clamp(0.0, 1.0)]) }).collect();
        p.add(Shape::line(linha, Stroke::new(2.0, c)));
        for x in &pontos {
            p.circle(na(*x), 5.0, c, Stroke::new(2.0, t.cartao));
        }
        resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, "Curva de tom"));
    }

    /// A roda de cor: o ângulo é o matiz, a distância do meio é a saturação.
    fn roda(&mut self, ui: &mut Ui, t: &Tema, p: &str) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 184.0), Sense::click_and_drag());
        let (c, raio) = (r.center(), 82.0);
        if (resp.dragged() || resp.clicked())
            && let Some(m) = resp.interact_pointer_pos()
        {
            let d = m - c;
            let s = (d.length() / raio * 100.0).min(100.0).round() as f64;
            self.sessao.definir(&format!("{p}h"), (-d.y).atan2(d.x).to_degrees().rem_euclid(360.0).min(359.0) as f64);
            self.sessao.definir(&format!("{p}s"), if s < 4.0 { 0.0 } else { s });
            self.original = false;
            self.mexendo = resp.dragged();
        }
        if resp.drag_stopped() || resp.clicked() {
            self.sessao.confirmar();
        }
        let ponta = |g: f32, k: f32| c + vec2(g.to_radians().cos(), -g.to_radians().sin()) * raio * k;
        let mut m = Mesh::default();
        m.colored_vertex(c, Color32::from_gray(0x9A));
        for i in 0..=72 {
            let g = i as f32 * 5.0;
            m.colored_vertex(ponta(g, 1.0), ecolor::Hsva::new((g / 360.0) % 1.0, 0.85, 0.9, 1.0).into());
            if i > 0 {
                m.add_triangle(0, i, i + 1);
            }
        }
        ui.painter().add(Shape::mesh(m));
        ui.painter().circle_stroke(c, raio, Stroke::new(1.5, t.trilha));
        let v = |k: &str| self.sessao.ajustes.valor(&format!("{p}{k}")).unwrap_or(0.0) as f32;
        let q = ponta(v("h"), v("s") / 100.0);
        ui.painter().circle_stroke(q, 8.0, Stroke::new(4.0, Color32::BLACK));
        ui.painter().circle_stroke(q, 8.0, Stroke::new(2.0, Color32::WHITE));
        resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, "Roda de cor"));
    }

    fn perspectiva(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            titulo(ui, "Perspectiva");
            let virada = self.sessao.ajustes.valor("espelho_v").unwrap_or(0.0) > 0.0;
            match fichas(ui, t, [("endireitar", "Nivelar sozinho"), ("virar", "Virar")], virada.then_some(1)) {
                Some(0) => self.fazer(Comando::Nivelar),
                Some(_) => {
                    self.sessao.definir("espelho_v", if virada { 0.0 } else { 1.0 });
                    self.sessao.confirmar();
                }
                None => {}
            }
            for c in CONTROLES_PRO.iter().filter(|c| c.secao == "Perspectiva") {
                self.controle_pro(ui, t, c, c.chave);
            }
        });
    }

    fn mascaras(&mut self, ui: &mut Ui, t: &Tema, o: &Oficina) {
        let aberta = self.sessao.mascara();
        let escolhendo = self.pro.nova || self.sessao.ajustes.mascaras.is_empty();
        cartao(ui, t, |ui| {
            titulo(ui, "Máscaras");
            let lista: Vec<_> = std::iter::once(("mais", "Nova")).chain(self.sessao.ajustes.mascaras.iter().map(|m| (m.tipo.chave(), m.tipo.nome()))).collect();
            match fichas(ui, t, lista, if escolhendo { Some(0) } else { aberta.map(|i| i + 1) }) {
                Some(0) => self.pro.nova = !self.pro.nova,
                Some(i) => {
                    self.pro.nova = false;
                    self.fazer(Comando::MascaraEscolher { i: Some(i - 1) });
                }
                None => {}
            }
            if escolhendo {
                dica(ui, t, "Escolha uma parte da foto para mudar só ela.");
                if let Some(i) = fichas(ui, t, TipoMascara::TODOS.iter().map(|x| (x.1, x.2)), None) {
                    self.pro.nova = false;
                    self.mandar(Comando::MascaraNova { tipo: TipoMascara::TODOS[i].0 }, o);
                }
            } else if aberta.is_none() {
                dica(ui, t, "Clique numa máscara para mexer nela.");
            }
        });
        let Some(i) = self.sessao.mascara().filter(|_| !escolhendo) else { return };
        let m = &self.sessao.ajustes.mascaras[i];
        let (tipo, visivel, cheia, dona) = (m.tipo, m.visivel, m.cheia(), pro::dona(&self.sessao.ajustes.mascaras, i));
        let mut sumiu = false;
        cartao(ui, t, |ui| {
            match fichas(ui, t, [if visivel { ("olho", "Esconder") } else { ("olho_fechado", "Mostrar") }, ("lixo", "Excluir")], None) {
                Some(0) => self.fazer(Comando::MascaraVer { i }),
                Some(_) => {
                    self.fazer(Comando::MascaraTirar { i });
                    sumiu = true;
                    return;
                }
                None => {}
            }
            match tipo {
                TipoMascara::Pincel => {
                    if let Some(k) = fichas(ui, t, [("pincel", "Pintar"), ("apagar", "Borracha")], Some(self.pro.apaga as usize)) {
                        self.pro.apaga = k == 1;
                    }
                    let texto = format!("{:.0}", self.pincel);
                    deslizante(ui, t, "Tamanho do pincel", &mut self.pincel, [4.0, 120.0], 30.0, texto);
                }
                TipoMascara::Objeto => dica(ui, t, if cheia { "Para escolher outro, desenhe outra volta na foto." } else { "Desenhe uma volta em torno do objeto, na foto." }),
                TipoMascara::Cor => dica(ui, t, "Clique na foto na cor que quer pegar. Cada clique soma uma cor."),
                TipoMascara::Linear => dica(ui, t, "Arraste as duas alças na foto: o efeito é cheio na branca e some na outra."),
                TipoMascara::Radial => dica(ui, t, "Arraste o centro e as duas pontas na foto."),
                _ => {}
            }
            ui.label("Ver a máscara");
            if let Some(k) = fichas(ui, t, nomes(&["Não", "Em vermelho", "Preto e branco", "Só a área"]), Some(self.sessao.mostrar as usize)) {
                self.fazer(Comando::MascaraMostrar { modo: k as u8 });
            }
        });
        if sumiu {
            return;
        }
        cartao(ui, t, |ui| {
            titulo(ui, "Ajustes da máscara");
            if dona == i {
                for c in AJUSTES_MASCARA {
                    self.controle_pro(ui, t, c, &format!("m:a_{}", c.chave));
                }
            } else {
                dica(ui, t, &format!("Os ajustes são os da máscara {}.", self.sessao.ajustes.mascaras[dona].tipo.nome()));
            }
        });
        cartao(ui, t, |ui| {
            titulo(ui, "Forma");
            for c in FORMA_MASCARA.iter().filter(|c| tipo.usa(c.chave) && (c.chave != "combinar" || i > 0) && (dona == i || !["forca", "refinar"].contains(&c.chave))) {
                self.controle_pro(ui, t, c, &format!("m:{}", c.chave));
            }
        });
    }

    fn moldura(&mut self, ui: &mut Ui, t: &Tema) {
        cartao(ui, t, |ui| {
            titulo(ui, "Modelos");
            if let Some(i) = fichas(ui, t, MODELOS.iter().map(|m| ("", m.0)), None) {
                self.fazer(Comando::Modelo { i });
                self.pro.texto = None;
            }
        });
        cartao(ui, t, |ui| {
            for c in CONTROLES_PRO.iter().filter(|c| c.secao == "Moldura") {
                if c.chave == "m_data" && self.sessao.foto.data().is_none() {
                    dica(ui, t, "A câmera não anotou a data desta foto.");
                    continue;
                }
                self.controle_pro(ui, t, c, c.chave);
                let v = |k| self.sessao.ajustes.valor(k).unwrap_or(0.0);
                if c.chave == "m_largura"
                    && [3.0, 7.0, 8.0].contains(&v("m_tipo"))
                    && let Some(x) = cores(ui, t, v("m_cor") as u32)
                {
                    self.sessao.definir("m_cor", x as f64);
                    self.sessao.confirmar();
                }
            }
        });
        cartao(ui, t, |ui| {
            titulo(ui, "Textos");
            let novo = opcao(ui, t, "mais", "Texto", vec2(110.0, 36.0), false).clicked();
            if novo {
                self.fazer(Comando::TextoNovo { texto: "Seu texto".into() });
                self.pro.texto = self.sessao.ajustes.textos.len().checked_sub(1);
            }
            for i in 0..self.sessao.ajustes.textos.len() {
                let nome: String = self.sessao.ajustes.textos[i].texto.lines().next().unwrap_or("").chars().take(28).collect();
                if opcao(ui, t, "texto", &nome, vec2(ui.available_width(), 36.0), self.pro.texto == Some(i)).clicked() {
                    self.pro.texto = Some(i);
                }
            }
            let Some((i, mut x)) = self.pro.texto.and_then(|i| Some((i, self.sessao.ajustes.textos.get(i)?.clone()))) else { return };
            let antes = x.clone();
            let r = ui.push_id(("texto", i), |ui| ui.add(TextEdit::multiline(&mut x.texto).font(normal(14.0)).margin(Margin::symmetric(12, 10)).desired_rows(2).desired_width(f32::INFINITY).background_color(t.alto))).inner;
            // texto novo: já abre escolhido, é só digitar por cima
            if novo {
                r.request_focus();
                r.scroll_to_me(None);
                let mut e = text_edit::TextEditState::load(ui, r.id).unwrap_or_default();
                e.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(x.texto.chars().count()))));
                e.store(ui, r.id);
            }
            let mut fim = r.lost_focus();
            let mut v = (x.tamanho * 100.0).round();
            let texto = format!("{v:.0}");
            let (mudou, soltou) = deslizante(ui, t, "Tamanho do texto", &mut v, [1.0, 60.0], 9.0, texto);
            if mudou {
                x.tamanho = v / 100.0;
                self.mexendo = !soltou;
            }
            fim |= soltou;
            if let Some(f) = fichas(ui, t, nomes(FONTES), Some(x.fonte)) {
                x.fonte = f;
                fim = true;
            }
            if let Some(c) = cores(ui, t, x.cor) {
                x.cor = c;
                fim = true;
            }
            dica(ui, t, "Arraste o texto na foto para mudar de lugar.");
            if opcao(ui, t, "lixo", "Excluir texto", vec2(ui.available_width(), 36.0), false).clicked() {
                self.sessao.confirmar();
                self.fazer(Comando::TextoTirar { i });
                self.pro.texto = None;
                return;
            }
            if x != antes {
                self.fazer(Comando::TextoMudar { i, texto: x });
            }
            if fim {
                self.sessao.confirmar();
            }
        });
    }

    /// Os gestos na foto que são do modo Pro. Devolve se o arrasto foi usado aqui, e não para andar com a foto.
    pub fn palco_pro(&mut self, ui: &Ui, p: &Painter, resp: &Response, foto: Rect, vista: Vista, o: &Oficina) -> bool {
        let onde = resp.interact_pointer_pos();
        let origem = ui.input(|i| i.pointer.press_origin());
        if self.pro.procurando.is_some() {
            return true;
        }
        if self.pro.conta_gotas {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.clicked()
                && vista == Vista::SemMoldura
                && let Some(m) = onde.filter(|m| foto.contains(*m))
            {
                let [x, y] = na_foto(foto, m);
                self.fazer(Comando::Neutro { x, y });
                self.pro.conta_gotas = false;
            }
            return false;
        }
        let principal = resp.dragged_by(PointerButton::Primary);
        if self.ferramenta == Ferramenta::Moldura && vista == Vista::Editada {
            if resp.drag_started_by(PointerButton::Primary) || resp.clicked() {
                let q = na_foto(foto, origem.or(onde).unwrap_or_default());
                let a = &self.sessao.ajustes;
                self.pro.texto = a.textos.iter().rposition(|x| { let c = self.sessao.foto.caixa_texto(a, x); (q[0] - x.x).abs() < c[0] + 0.01 && (q[1] - x.y).abs() < c[1] + 0.01 });
            }
            let Some((i, mut x)) = self.pro.texto.and_then(|i| Some((i, self.sessao.ajustes.textos.get(i)?.clone()))) else { return false };
            if principal {
                let d = resp.drag_delta() / foto.size();
                (x.x, x.y) = (x.x + d.x as f64, x.y + d.y as f64);
                self.fazer(Comando::TextoMudar { i, texto: x.clone() });
                self.mexendo = true;
            }
            if resp.drag_stopped() {
                self.sessao.confirmar();
            }
            let c = self.sessao.foto.caixa_texto(&self.sessao.ajustes, &x);
            let caixa = Rect::from_center_size(na_tela(foto, [x.x, x.y]), vec2(c[0] as f32 * 2.0 * foto.width() + 14.0, c[1] as f32 * 2.0 * foto.height() + 8.0));
            p.rect_stroke(caixa, 8.0, Stroke::new(1.5, Color32::from_rgb(0xFF, 0xD0, 0x3B)), StrokeKind::Outside);
            return principal;
        }
        if self.ferramenta != Ferramenta::Mascaras || vista != Vista::SemMoldura || self.original {
            return false;
        }
        let Some(tipo) = self.sessao.mascara().map(|i| self.sessao.ajustes.mascaras[i].tipo) else { return false };
        match tipo {
            TipoMascara::Cor => {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }
                if resp.clicked()
                    && let Some(m) = onde.filter(|m| foto.contains(*m))
                {
                    let [x, y] = na_foto(foto, m);
                    self.fazer(Comando::MascaraCor { x, y });
                }
                false
            }
            TipoMascara::Pincel | TipoMascara::Objeto => {
                if resp.drag_started_by(PointerButton::Primary) {
                    self.traco = origem.map(|m| na_foto(foto, m)).into_iter().collect();
                }
                if (principal || resp.clicked())
                    && let Some(m) = onde
                {
                    self.traco.push(na_foto(foto, m));
                }
                let raio = self.pincel as f32 / 2.0;
                let tinta = Color32::from_rgba_unmultiplied(0xFF, 0x5A, 0x6E, 140);
                let pts: Vec<Pos2> = self.traco.iter().map(|q| na_tela(foto, *q)).collect();
                if tipo == TipoMascara::Objeto {
                    p.add(Shape::closed_line(pts, Stroke::new(3.0, tinta)));
                } else {
                    p.add(Shape::line(pts, Stroke::new(raio * 2.0, tinta)));
                    if let Some(m) = resp.hover_pos() {
                        p.circle_stroke(m, raio, Stroke::new(1.5, Color32::WHITE));
                        p.circle_stroke(m, raio + 1.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) || resp.clicked() {
                    let pontos = std::mem::take(&mut self.traco);
                    if tipo == TipoMascara::Pincel {
                        self.fazer(Comando::MascaraTraco { pontos, raio: (raio / foto.width().max(foto.height())) as f64, apaga: self.pro.apaga });
                    } else if pontos.len() > 4 {
                        self.mandar(Comando::MascaraVolta { pontos }, o);
                    }
                }
                true
            }
            TipoMascara::Linear | TipoMascara::Radial => {
                let pegas = self.sessao.pegas();
                if resp.drag_started_by(PointerButton::Primary)
                    && let Some(m) = origem
                {
                    self.pro.pega = (0..pegas.len()).map(|i| (i, na_tela(foto, pegas[i]).distance(m))).filter(|x| x.1 < 24.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
                }
                let usa = self.pro.pega.is_some() && principal;
                if let (Some(i), Some(m), true) = (self.pro.pega, onde, principal) {
                    let [x, y] = na_foto(foto, m);
                    self.fazer(Comando::MascaraPega { i, x, y });
                    self.mexendo = true;
                }
                if resp.drag_stopped() {
                    self.pro.pega = None;
                    self.sessao.confirmar();
                }
                let q: Vec<Pos2> = self.sessao.pegas().into_iter().map(|x| na_tela(foto, x)).collect();
                let fio = Stroke::new(1.6, Color32::WHITE);
                if let [a, b] = q[..] {
                    let n = (b - a).normalized().rot90() * (foto.width() + foto.height());
                    p.line_segment([a - n, a + n], fio);
                    p.line_segment([b - n, b + n], Stroke::new(1.6, Color32::from_white_alpha(115)));
                    p.line_segment([a, b], fio);
                } else if let [c, a, b] = q[..] {
                    let volta = (0..64).map(|k| { let g = k as f32 * std::f32::consts::TAU / 64.0; c + (a - c) * g.cos() + (b - c) * g.sin() }).collect();
                    p.add(Shape::closed_line(volta, fio));
                }
                for (i, x) in q.iter().enumerate() {
                    p.circle(*x, 8.0, if i == 0 { Color32::WHITE } else { Color32::from_rgb(0xFF, 0xD0, 0x3B) }, Stroke::new(2.0, Color32::from_black_alpha(130)));
                }
                usa
            }
            _ => false,
        }
    }

    // ---- presets ----

    /// Um quadro da fila de baixo: miniatura e nome.
    pub fn quadro(ui: &mut Ui, t: &Tema, nome: &str, img: Option<&TextureHandle>, ic: &'static str, sim: bool) -> Response {
        let (r, resp) = ui.allocate_exact_size(vec2(90.0, 78.0), Sense::click());
        let q = Rect::from_min_size(r.min, vec2(90.0, 58.0));
        ui.painter().rect_filled(q, 12.0, t.alto);
        if let Some(x) = img {
            let s = x.size_vec2();
            Image::from_texture(x).uv(preencher(q.size(), s.x, s.y)).corner_radius(12).paint_at(ui, q);
        }
        if !ic.is_empty() {
            icone(ui, ic, q, 22.0, t.texto);
        }
        if sim || resp.has_focus() {
            ui.painter().rect_stroke(q, 12.0, Stroke::new(3.0, t.destaque), StrokeKind::Inside);
        }
        let tinta = if sim { t.texto } else { t.sub };
        let mut corte = text::LayoutJob::simple_singleline(nome.into(), if sim { forte(12.0) } else { normal(12.0) }, tinta);
        corte.wrap = text::TextWrapping::truncate_at_width(88.0);
        let g = ui.painter().layout_job(corte);
        ui.painter().galley(pos2(q.center().x - g.size().x / 2.0, r.bottom() - g.size().y), g, tinta);
        resp.widget_info(|| WidgetInfo::selected(accesskit::Role::Button, true, sim, nome));
        resp
    }

    pub fn meus_presets(&mut self, ui: &mut Ui, t: &Tema, o: &Oficina) {
        if self.pro.presets.is_none() {
            self.pro.presets = Some(Vec::new());
            o.presets(self.sessao.foto.clone(), self.sessao.ajustes.clone());
        }
        if Self::quadro(ui, t, "Guardar", None, "mais", false).on_hover_text("Guarda a edição desta foto para usar em outras").clicked() {
            self.pro.guardar = Some(String::new());
        }
        let mut usar = None;
        for (nome, img) in self.pro.presets.iter().flatten() {
            if Self::quadro(ui, t, nome, Some(img), "", *nome == self.pro.preset).clicked() {
                usar = Some(nome.clone());
            }
        }
        if let Some(nome) = usar.filter(|_| self.pro.procurando.is_none()) {
            self.sessao.confirmar();
            self.pro.procurando = Some("Aplicando…");
            o.usar_preset(self.sessao.foto.clone(), nome.clone());
            self.pro.preset = nome;
        }
        if self.pro.presets.iter().flatten().any(|p| p.0 == self.pro.preset) && Self::quadro(ui, t, "Excluir", None, "lixo", false).clicked() {
            self.pro.excluir = true;
        }
    }

    pub fn janelas_pro(&mut self, ctx: &Context, t: &Tema, o: &Oficina) {
        let mut decisao = None;
        if let Some(nome) = &mut self.pro.guardar {
            let r = crate::vidro::janela(ctx, t, "guardar-preset", 340.0, |ui| {
                ui.label(RichText::new("Guardar como preset").font(forte(18.0)));
                let campo = ui.add(TextEdit::singleline(nome).hint_text("Nome").font(normal(15.0)).char_limit(40).margin(Margin::symmetric(12, 10)).desired_width(f32::INFINITY).background_color(t.alto));
                if !campo.has_focus() && !campo.lost_focus() {
                    campo.request_focus();
                }
                let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                dica(ui, t, "O corte, os trechos apagados e o que foi pintado à mão ficam só nesta foto.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 8.0) / 2.0;
                    if opcao(ui, t, "", "Cancelar", vec2(w, 44.0), false).clicked() {
                        decisao = Some(false);
                    }
                    if opcao(ui, t, "", "Guardar", vec2(w, 44.0), true).clicked() || enter {
                        decisao = Some(true);
                    }
                });
            });
            if r.should_close() && decisao.is_none() {
                decisao = Some(false);
            }
            match decisao {
                Some(true) => {
                    self.sessao.confirmar();
                    match o.lista_presets().guardar(nome, &self.sessao.ajustes) {
                        Ok(()) => {
                            self.pro.preset = nome.trim().to_owned();
                            self.pro.presets = None;
                            self.recados.push("Preset guardado".into());
                            self.pro.guardar = None;
                        }
                        Err(e) => self.recados.push(e),
                    }
                }
                Some(false) => self.pro.guardar = None,
                None => {}
            }
        }
        if self.pro.excluir {
            let mut fecha = false;
            let r = crate::vidro::janela(ctx, t, "excluir-preset", 340.0, |ui| {
                ui.label(RichText::new(format!("Excluir o preset {}?", self.pro.preset)).font(forte(18.0)));
                dica(ui, t, "As fotos em que você já usou continuam como estão.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 8.0) / 2.0;
                    if opcao(ui, t, "", "Cancelar", vec2(w, 44.0), false).clicked() {
                        fecha = true;
                    }
                    if opcao(ui, t, "", "Excluir", vec2(w, 44.0), true).clicked() {
                        fecha = true;
                        if let Err(e) = o.lista_presets().tirar(&self.pro.preset) {
                            self.recados.push(e);
                        }
                        self.pro.presets = None;
                    }
                });
            });
            self.pro.excluir = !(fecha || r.should_close());
        }
    }

    pub fn janela_aberta(&self) -> bool {
        self.pro.guardar.is_some() || self.pro.excluir
    }
}
