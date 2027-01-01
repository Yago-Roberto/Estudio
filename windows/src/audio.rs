//! A tela de áudio: faixas com a onda, efeitos do lado, gravação e exportação.
use crate::editor::Saida;
use crate::equalizador::equalizador;
use crate::estudio_de_som::{AvisoAudio, EstudioDeSom, microfones};
use crate::vidro::{item_icone, pontilhado, vidro};
use crate::visual::*;
use eframe::egui::{self, *};
use nucleo::Filmes;
use som::{Acao, Alvo, ControleSom, Efeito, Exportar, Faixa, FormatoSom, Mesa, Pedaco, Ponta, TAXA, TipoEfeito};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const REGUA: f32 = 34.0;
const LADO: f32 = 192.0;
const VAO: f32 = 6.0;
/// De uma barra da onda até a outra.
const PASSO: f32 = 4.0;
/// Barras guardadas juntas, para rolar sem refazer tudo.
const BLOCO: i64 = 64;
const SEGUNDO: i64 = TAXA as i64;
const VERMELHO: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x4D);

/// Fundo e onda de cada faixa.
const CORES: [(Color32, Color32); 5] = [
    (Color32::from_rgb(0x15, 0x44, 0x3A), Color32::from_rgb(0x7F, 0xE3, 0xBE)),
    (Color32::from_rgb(0x3A, 0x2D, 0x6E), Color32::from_rgb(0xBB, 0xAA, 0xFF)),
    (Color32::from_rgb(0x1B, 0x3D, 0x61), Color32::from_rgb(0x8C, 0xC4, 0xFF)),
    (Color32::from_rgb(0x5E, 0x3A, 0x1C), Color32::from_rgb(0xFF, 0xC4, 0x8A)),
    (Color32::from_rgb(0x5C, 0x27, 0x48), Color32::from_rgb(0xFF, 0x9F, 0xD0)),
];

#[derive(Clone, Copy, PartialEq)]
enum Arrasto {
    /// Marca um trecho a partir daqui.
    Marcar(u64, i64),
    /// Uma ponta do trecho; guarda a outra.
    Trecho(i64),
    Aparar(u64, Ponta, i64),
    /// O pedaço, onde ele começava e que ponto dele está na mão.
    Levar(u64, i64),
    Agulha,
}

type ChaveOnda = (String, u64, bool, i64, i64);

pub struct EditorAudio {
    pub id: String,
    nome: String,
    /// O som do vídeo de onde se veio.
    pub do_video: Option<u64>,
    e: EstudioDeSom,
    pasta: PathBuf,
    faixa: Option<u64>,
    pedaco: Option<u64>,
    trecho: Option<(i64, i64)>,
    aberto: Option<(Alvo, u64)>,
    ponto: usize,
    repetir: bool,
    /// Pontos da tela por segundo, o primeiro quadro à vista e quanto as faixas subiram.
    px: f32,
    desde: f64,
    sobe: f32,
    ajustar: bool,
    arrasto: Option<Arrasto>,
    ondas: HashMap<ChaveOnda, Vec<[f32; 2]>>,
    mapa: Option<(Arc<Mesa>, Vec<[f32; 2]>)>,
    espectro: (i64, u64, Vec<f32>),
    trabalho: Option<&'static str>,
    escolhendo: bool,
    exportar: bool,
    saida: Exportar,
    certeza: bool,
    /// A faixa que está mudando de nome.
    batizar: Option<(u64, String)>,
    microfones: Vec<String>,
    nivel: f32,
    /// A mesa e o nome já gravados no disco.
    guardado: (Arc<Mesa>, String),
    existe: bool,
    mudou_em: f64,
    pub cor: [f32; 3],
    pub recados: Vec<String>,
    pub gravou: bool,
    /// O som pronto para o vídeo, com a duração em quadros.
    pub entregue: Option<(PathBuf, i64)>,
}

fn tempo(t: i64) -> String {
    let d = t.max(0) / (SEGUNDO / 10);
    format!("{:02}:{:02}.{}", d / 600, d / 10 % 60, d % 10)
}

fn numero(v: f32, casas: usize) -> String {
    let s = format!("{:.casas$}", v.abs()).replace('.', ",");
    if v < 0.0 && s.chars().any(|c| ('1'..='9').contains(&c)) { format!("−{s}") } else { s }
}

fn decibeis(v: f32) -> String {
    format!("{} dB", numero(v, if v.fract() == 0.0 { 0 } else { 1 }))
}

pub fn texto(c: &ControleSom, v: f32) -> String {
    let n = numero(v, if c.passo < 1.0 { 1 } else { 0 });
    if c.unidade.is_empty() || c.unidade == "%" { n + c.unidade } else { format!("{n} {}", c.unidade) }
}

/// Do lugar do botão no volume, de 0 a 1, para decibéis. Perto de zero anda mais devagar.
fn db_de(p: f32) -> f32 {
    if p <= 0.0 { -60.0 } else { 12.0 - 72.0 * (1.0 - p).powf(1.5) }
}
fn lugar_de(db: f32) -> f32 {
    1.0 - ((12.0 - db) / 72.0).clamp(0.0, 1.0).powf(1.0 / 1.5)
}

fn icone_de(t: TipoEfeito) -> &'static str {
    match t {
        TipoEfeito::Ruido => "efeito",
        TipoEfeito::Estalos => "estalo",
        TipoEfeito::Zumbido => "silencio",
        TipoEfeito::Compressor => "aparar",
        TipoEfeito::Equalizador => "eq",
        TipoEfeito::Sala => "sala",
        TipoEfeito::Eco => "eco",
        TipoEfeito::Tom => "musica",
    }
}

/// O que aparece embaixo do nome do efeito na lista.
fn resumo(x: &Efeito) -> String {
    let c = |i: usize| texto(&x.tipo.controles()[i], x.valor(x.tipo.controles()[i].chave));
    match x.tipo {
        _ if !x.ligado => "Desligado".into(),
        TipoEfeito::Equalizador => x.curva_pronta().map_or("Curva sua".into(), |i| som::CURVAS[i].0.into()),
        TipoEfeito::Compressor => c(1).replace(",0 ", " "),
        TipoEfeito::Zumbido => if x.valor("rede") >= 0.5 { "Rede de 50 Hz" } else { "Rede de 60 Hz" }.into(),
        TipoEfeito::Tom => {
            let v = x.valor("semitons");
            format!("{}{} {}", if v > 0.0 { "+" } else { "" }, numero(v, 0), if v.abs() == 1.0 { "semitom" } else { "semitons" })
        }
        _ => c(0),
    }
}

fn subida(t: i64, total: i64) -> f32 {
    if total <= 0 || t >= total { 1.0 } else { (t.max(0) as f32 / total as f32 * std::f32::consts::FRAC_PI_2).sin().powi(2) }
}

/// Uma barra da onda, como no Gravador da Samsung: o máximo mais claro nas pontas, o médio cheio.
fn barra(p: &Painter, c: Pos2, alto: f32, v: [f32; 2], cor: Color32) {
    for (v, cor) in [(v[0], cor.gamma_multiply(0.5)), (v[1], cor)] {
        let h = (v.min(1.0) * alto).max(1.1);
        p.rect_filled(Rect::from_center_size(c, vec2(2.2, h * 2.0)), 1.1, cor);
    }
}

/// O tempo com os zeros da frente apagados.
fn relogio(ui: &Ui, t: &Tema, em: Pos2, alinha: Align2, v: i64, letra: f32) -> Rect {
    let s = tempo(v);
    let n = s.find(|c: char| ('1'..='9').contains(&c)).unwrap_or(s.len()).min(s.len() - 3);
    let mut j = text::LayoutJob::default();
    j.append(&s[..n], 0.0, TextFormat::simple(normal(letra), t.sub.gamma_multiply(0.6)));
    j.append(&s[n..], 0.0, TextFormat::simple(normal(letra), t.texto));
    let g = ui.painter().layout_job(j);
    let r = alinha.anchor_size(em, g.size());
    ui.painter().galley(r.min, g, t.texto);
    r
}

fn botao_vermelho(ui: &mut Ui, lado: f32, nome: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(lado), Sense::click());
    ui.painter().circle_filled(r.center(), lado / 2.0, Color32::from_gray(if resp.hovered() || resp.has_focus() { 0x3B } else { 0x25 }));
    ui.painter().circle_filled(r.center(), lado * 0.2, VERMELHO);
    resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, nome));
    resp.on_hover_text(nome)
}

fn botao_branco(ui: &mut Ui, icone_dele: &'static str, nome: &str, lado: f32, ligado: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(lado), if ligado { Sense::click() } else { Sense::hover() });
    let fundo = if !ligado { Color32::from_gray(0x3B) } else if resp.hovered() || resp.has_focus() { Color32::from_gray(0xDD) } else { Color32::WHITE };
    ui.painter().circle_filled(r.center(), lado / 2.0, fundo);
    icone(ui, icone_dele, r, lado * 0.46, if ligado { Color32::BLACK } else { Color32::from_gray(0x8A) });
    resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, ligado, nome));
    resp.on_hover_text(nome)
}

impl EditorAudio {
    /// `do_video`: o som que se vai editar e a parte dele que o vídeo toca, em quadros.
    pub fn novo(ctx: &Context, pasta: &Path, id: String, nome: String, do_video: Option<u64>) -> som::Resultado<EditorAudio> {
        let e = EstudioDeSom::novo(ctx, pasta, &id)?;
        let existe = pasta.join(&id).join("mesa.json").exists();
        let mesa = e.aberta.mesa();
        let mut a = EditorAudio {
            faixa: mesa.faixas.first().map(|f| f.id),
            guardado: (mesa, nome.clone()),
            id, nome, do_video, e, existe,
            pasta: pasta.into(),
            pedaco: None, trecho: None, aberto: None, ponto: 4, repetir: false, px: 30.0, desde: 0.0, sobe: 0.0, ajustar: true, arrasto: None,
            ondas: HashMap::new(), mapa: None, espectro: (-1, 0, Vec::new()), trabalho: None, escolhendo: false, exportar: false,
            saida: Exportar { formato: FormatoSom::Mp3, qualidade: 192, volume: None },
            certeza: false, batizar: None, microfones: Vec::new(), nivel: 0.0, mudou_em: 0.0, cor: crate::brilho::SEM_COR, recados: Vec::new(), gravou: false, entregue: None,
        };
        if a.e.aberta.edicao().desfaz() {
            a.recados.push("Recuperei uma gravação interrompida".into());
            a.guardar_agora();
        }
        Ok(a)
    }

    pub fn acrescentar(&mut self, arquivos: Vec<PathBuf>, parte: Option<(i64, i64)>) {
        if self.trabalho.is_none() && !arquivos.is_empty() && self.e.microfone.is_none() {
            self.trabalho = Some(if arquivos.len() > 1 { "Abrindo os sons…" } else { "Abrindo o som…" });
            self.e.importar(arquivos, parte);
        }
    }

    fn mesa(&self) -> Arc<Mesa> {
        self.e.aberta.mesa()
    }

    fn guardar_agora(&mut self) {
        self.guardado = (self.mesa(), self.nome.clone());
        self.existe = true;
        self.e.guardar(&self.id, &self.nome);
    }

    pub fn guardar(&mut self) {
        self.e.aberta.edicao().soltar();
        let m = self.mesa();
        // um projeto que nunca teve som não vira cartão no início
        if (self.existe || !m.faixas.is_empty()) && (!Arc::ptr_eq(&self.guardado.0, &m) || self.guardado.1 != self.nome) {
            self.guardar_agora();
        }
    }

    pub fn pausar(&mut self) {
        self.e.tocar(false);
    }

    pub fn gravar(&mut self) {
        if self.e.microfone.is_some() || self.trabalho.is_some() {
            return;
        }
        self.microfones = microfones();
        match self.e.gravar(None) {
            // o projeto passa a existir já: se o app cair, a gravação é recuperada ao abrir
            Ok(()) => self.guardar_agora(),
            Err(e) => self.recados.push(e),
        }
    }

    // ---- edição ----

    fn tentar<T>(&mut self, r: som::Resultado<T>) -> Option<T> {
        r.map_err(|e| if e != "Cancelado" { self.recados.push(e) }).ok()
    }

    fn fazer(&mut self, a: Acao) -> Option<Vec<u64>> {
        let r = self.e.aberta.fazer(&a);
        let ids = self.tentar(r)?;
        if let Some(id) = ids.first() {
            self.escolher_pedaco(*id);
        }
        Some(ids)
    }

    /// Passo de um controle: aplica já e só entra no histórico quando solta.
    fn mexer(&mut self, a: Acao, mudou: bool, fim: bool) {
        if mudou {
            let r = self.e.aberta.edicao().arrastar(&a);
            self.tentar(r);
        }
        if fim {
            self.e.aberta.edicao().soltar();
        }
    }

    fn escolher_faixa(&mut self, id: u64) {
        if self.faixa != Some(id) {
            (self.faixa, self.pedaco, self.trecho, self.aberto) = (Some(id), None, None, None);
        }
    }

    fn escolher_pedaco(&mut self, id: u64) {
        let m = self.mesa();
        if let Some(f) = m.faixas.iter().find(|f| f.pedacos.iter().any(|p| p.id == id)) {
            self.escolher_faixa(f.id);
            (self.pedaco, self.trecho) = (Some(id), None);
        }
    }

    fn marcar(&mut self, faixa: u64, a: i64, b: i64) {
        self.escolher_faixa(faixa);
        self.pedaco = None;
        let (de, ate) = (a.min(b).max(0), a.max(b));
        self.trecho = (ate - de >= SEGUNDO / 200).then_some((de, ate));
    }

    /// Onde valem cortar, copiar e silenciar: o trecho marcado ou o som escolhido.
    fn parte(&self) -> Option<(u64, i64, i64)> {
        let m = self.mesa();
        let f = self.faixa?;
        self.trecho.or_else(|| m.pedaco(self.pedaco?).map(|p| (p.inicio, p.fim()))).map(|(de, ate)| (f, de, ate))
    }

    fn cortar(&mut self) {
        if let Some((faixa, de, ate)) = self.parte()
            && self.fazer(Acao::Cortar { faixa, de, ate }).is_some()
        {
            self.trecho = None;
            self.pedaco = None;
            self.e.ir(de);
        }
    }

    fn copiar(&mut self, ctx: &Context) {
        if let Some((faixa, de, ate)) = self.parte() {
            let r = self.e.aberta.fazer(&Acao::Copiar { faixa, de, ate });
            if self.tentar(r).is_some() {
                // sem nada na área de transferência o Ctrl+V nem chega ao app
                ctx.copy_text(format!("Trecho de áudio, {}", tempo(ate - de)));
            }
        }
    }

    fn colar(&mut self) {
        let em = self.trecho.map_or(self.e.onde().0, |t| t.0);
        if let Some(faixa) = self.faixa
            && self.e.aberta.edicao().copiado()
        {
            self.fazer(Acao::Colar { faixa, em });
        }
    }

    fn silenciar(&mut self) {
        if let Some((faixa, de, ate)) = self.parte() {
            self.fazer(Acao::Silenciar { faixa, de, ate });
        }
    }

    fn manter(&mut self) {
        if let Some((faixa, de, ate)) = self.parte()
            && self.fazer(Acao::Manter { faixa, de, ate }).is_some()
        {
            self.trecho = None;
        }
    }

    fn apagar(&mut self) {
        match (self.trecho, self.pedaco, self.faixa) {
            (Some((de, ate)), _, Some(faixa)) => {
                if self.fazer(Acao::Apagar { faixa, de, ate }).is_some() {
                    self.trecho = None;
                    self.e.ir(de);
                }
            }
            (_, Some(id), _) => {
                self.fazer(Acao::Tirar { ids: vec![id] });
            }
            _ => {}
        }
    }

    fn dividir(&mut self) {
        let em = self.e.onde().0;
        let m = self.mesa();
        let corta = |f: &&Faixa| f.pedacos.iter().any(|p| p.inicio < em && em < p.fim());
        let f = m.faixas.iter().filter(|f| Some(f.id) == self.faixa).find(corta).or_else(|| m.faixas.iter().find(corta));
        if let Some(faixa) = f.map(|f| f.id).or(self.faixa) {
            self.fazer(Acao::Dividir { faixa, em });
        }
    }

    /// Os pedaços em que uma edição vale: o trecho (cortado agora), o escolhido ou a faixa toda.
    fn alcance(&mut self) -> Vec<u64> {
        if let (Some((de, ate)), Some(faixa)) = (self.trecho, self.faixa) {
            return self.fazer(Acao::Separar { faixa, de, ate }).unwrap_or_default();
        }
        self.pedaco.map(|p| vec![p]).unwrap_or_else(|| self.sons_da_faixa())
    }

    fn sons_da_faixa(&self) -> Vec<u64> {
        self.faixa.and_then(|f| self.mesa().faixa(f).map(|f| f.pedacos.iter().map(|p| p.id).collect())).unwrap_or_default()
    }

    /// Sobe no começo e desce no fim, um segundo de cada; de novo, tira.
    fn fade(&mut self) {
        let ids = self.alcance();
        let m = self.mesa();
        let Some(menor) = ids.iter().filter_map(|i| m.pedaco(*i)).map(|p| p.duracao).min() else { return };
        let tem = ids.iter().filter_map(|i| m.pedaco(*i)).all(|p| p.sobe > 0 || p.desce > 0);
        let v = if tem { 0 } else { SEGUNDO.min(menor / 3) };
        self.fazer(Acao::Fade { ids, sobe: v, desce: v });
    }

    fn historico(&mut self, volta: bool) {
        let mut e = self.e.aberta.edicao();
        if volta { e.desfazer() } else { e.refazer() }
    }

    fn velocidade(&mut self, ids: Vec<u64>, valor: f64) {
        if self.trabalho.is_none() && !ids.is_empty() {
            self.trabalho = Some("Mudando a velocidade…");
            self.e.demorada(Acao::Velocidade { ids, valor });
        }
    }

    fn efeito(&self) -> Option<Efeito> {
        let (a, id) = self.aberto.as_ref()?;
        self.efeitos_de(a).into_iter().find(|x| x.id == *id)
    }

    fn efeitos_de(&self, a: &Alvo) -> Vec<Efeito> {
        let m = self.mesa();
        if a.pedacos.is_empty() { a.faixa.and_then(|f| m.faixa(f)).map(|f| f.efeitos.clone()) } else { a.pedacos.iter().find_map(|p| m.pedaco(*p)).map(|p| p.efeitos.clone()) }.unwrap_or_default()
    }

    /// `inteira`: na faixa toda; senão, só no trecho marcado ou no som escolhido.
    fn alvo(&mut self, inteira: bool) -> Option<Alvo> {
        if inteira {
            return self.faixa.map(|f| Alvo { faixa: Some(f), pedacos: vec![] });
        }
        let pedacos = self.alcance();
        (!pedacos.is_empty()).then_some(Alvo { faixa: None, pedacos })
    }

    fn por_efeito(&mut self, tipo: TipoEfeito, inteira: bool) {
        let marcado = self.trecho;
        let Some(a) = self.alvo(inteira) else { return };
        let r = self.e.aberta.fazer(&Acao::PorEfeito { alvo: a.clone(), tipo });
        if self.tentar(r).is_some() {
            if inteira {
                self.trecho = marcado;
            }
            self.aberto = self.efeitos_de(&a).last().map(|x| (a, x.id));
        }
    }

    // ---- avisos e teclas ----

    fn receber(&mut self) {
        while let Ok(a) = self.e.recebe.try_recv() {
            match a {
                AvisoAudio::Importados(novos, erros, parte) => {
                    self.trabalho = None;
                    self.recados.extend(erros);
                    if novos.is_empty() {
                        continue;
                    }
                    let vazia = self.mesa().duracao() == 0;
                    if vazia && !self.existe && self.nome == "Áudio sem nome" {
                        self.nome = novos[0].nome.clone();
                    }
                    let em = if vazia { 0 } else { self.e.onde().0 };
                    let inicio = if em >= self.mesa().duracao() { 0 } else { em };
                    // uma faixa vazia escolhida recebe o som; senão, cada um ganha a sua
                    let faixa = self.faixa.filter(|f| novos.len() == 1 && self.mesa().faixa(*f).is_some_and(|f| f.pedacos.is_empty()));
                    let id = self.fazer(Acao::Por { novos, faixa, inicio }).and_then(|v| v.first().copied());
                    if let (Some(id), Some((de, ate)), Some(faixa)) = (id, parte, self.faixa) {
                        // no vídeo toca só uma parte do arquivo; o resto continua ali para puxar
                        self.fazer(Acao::Aparar { id, ponta: Ponta::Fim, em: ate });
                        self.fazer(Acao::Aparar { id, ponta: Ponta::Inicio, em: de });
                        self.fazer(Acao::Mover { id, faixa, inicio: 0 });
                    }
                    self.ajustar |= vazia;
                }
                AvisoAudio::Escolhidos(a) => {
                    self.escolhendo = false;
                    self.acrescentar(a, None);
                }
                AvisoAudio::Destino(d) => {
                    if let Some(d) = d {
                        self.trabalho = Some("Exportando…");
                        self.exportar = false;
                        self.e.exportar(self.saida, d);
                    }
                }
                AvisoAudio::Feito(r) => {
                    self.trabalho = None;
                    self.tentar(r);
                }
                AvisoAudio::Exportado(r) => {
                    self.trabalho = None;
                    if let Some(p) = self.tentar(r) {
                        self.recados.push(format!("Salvo em {}", p.display()));
                    }
                }
                AvisoAudio::Entregue(r) => {
                    self.trabalho = None;
                    self.entregue = self.tentar(r);
                }
                AvisoAudio::Gravado(r) => {
                    self.trabalho = None;
                    if let Some(n) = self.tentar(r) {
                        let vazia = self.mesa().duracao() == 0;
                        let faixa = self.faixa.filter(|f| self.mesa().faixa(*f).is_some_and(|f| f.pedacos.is_empty()));
                        self.fazer(Acao::Por { novos: vec![n], faixa, inicio: 0 });
                        self.ajustar |= vazia;
                    }
                }
                AvisoAudio::Guardado(r) => {
                    self.gravou = true;
                    self.tentar(r);
                }
            }
        }
    }

    fn parar_gravacao(&mut self, ficar: bool) {
        if ficar {
            self.trabalho = Some("Guardando a gravação…");
        }
        self.e.terminar_gravacao(ficar);
    }

    fn teclas(&mut self, ui: &Ui) -> Saida {
        if self.exportar || self.trabalho.is_some() || self.batizar.is_some() || self.certeza || Popup::is_any_open(ui.ctx()) || ui.ctx().text_edit_focused() {
            return Saida::Nada;
        }
        let (c, n) = (Modifiers::COMMAND, Modifiers::NONE);
        let quer = |m, k| ui.input_mut(|i| i.consume_key(m, k));
        if self.e.microfone.is_some() {
            if quer(n, Key::Space) || quer(n, Key::Enter) || quer(n, Key::Escape) {
                self.parar_gravacao(true);
            }
            return Saida::Nada;
        }
        // copiar, cortar e colar chegam como avisos do sistema, não como teclas
        let (mut corta, mut copia, mut cola) = (false, false, false);
        ui.input_mut(|i| {
            i.events.retain(|e| {
                match e {
                    Event::Cut => corta = true,
                    Event::Copy => copia = true,
                    Event::Paste(_) | Event::PasteImage(_) => cola = true,
                    _ => return true,
                }
                false
            })
        });
        if corta {
            // o que foi cortado também precisa deixar o Ctrl+V chegar
            ui.ctx().copy_text("Trecho de áudio".into());
            self.cortar();
        }
        if copia {
            self.copiar(ui.ctx());
        }
        if cola {
            self.colar();
        }
        if quer(c | Modifiers::SHIFT, Key::Z) || quer(c, Key::Y) {
            self.historico(false);
        }
        if quer(c, Key::Z) {
            self.historico(true);
        }
        if quer(c, Key::L) {
            self.silenciar();
        }
        if quer(c, Key::T) {
            self.manter();
        }
        if quer(c, Key::B) || quer(n, Key::S) {
            self.dividir();
        }
        if quer(c, Key::D) && let Some(id) = self.pedaco {
            self.fazer(Acao::Duplicar { ids: vec![id] });
        }
        if quer(c, Key::A)
            && let Some(f) = self.faixa
            && let Some(ate) = self.mesa().faixa(f).and_then(|f| f.pedacos.last().map(Pedaco::fim))
        {
            self.marcar(f, 0, ate);
        }
        if quer(c, Key::E) && self.mesa().duracao() > 0 && self.do_video.is_none() {
            self.exportar = true;
        }
        if quer(n, Key::Delete) || quer(n, Key::Backspace) {
            self.apagar();
        }
        if quer(n, Key::R) {
            self.gravar();
        }
        if quer(n, Key::Space) {
            self.tocar_ou_pausar();
        }
        if quer(n, Key::Home) {
            self.e.ir(0);
        }
        if quer(n, Key::End) {
            self.e.ir(self.mesa().duracao());
        }
        if ui.memory(|m| m.focused().is_none()) {
            let passo = quer(n, Key::ArrowRight) as i64 - quer(n, Key::ArrowLeft) as i64;
            if passo != 0 {
                self.e.ir(self.e.onde().0 + passo * SEGUNDO / 10);
            }
        }
        if quer(n, Key::Escape) {
            if self.trecho.is_none() && self.pedaco.is_none() {
                return Saida::Inicio;
            }
            (self.trecho, self.pedaco) = (None, None);
        }
        Saida::Nada
    }

    fn tocar_ou_pausar(&mut self) {
        let (t, tocando, _) = self.e.onde();
        let fim = self.mesa().duracao();
        if !tocando && fim > 0 {
            if t >= fim - SEGUNDO / 20 {
                self.e.ir(0);
            }
            if let (true, Some((de, ate))) = (self.repetir, self.trecho)
                && !(de..ate).contains(&t)
            {
                self.e.ir(de);
            }
        }
        self.e.tocar(!tocando && fim > 0);
    }

    // ---- tela ----

    pub fn tela(&mut self, ui: &mut Ui, t: &Tema) -> Saida {
        self.receber();
        let saida = self.teclas(ui);
        // o que sumiu com uma edição não continua escolhido
        let m = self.mesa();
        if self.faixa.is_none_or(|f| m.faixa(f).is_none()) {
            (self.faixa, self.trecho, self.aberto) = (m.faixas.first().map(|f| f.id), None, None);
        }
        if self.pedaco.is_some_and(|p| m.pedaco(p).is_none()) {
            self.pedaco = None;
        }
        if self.aberto.is_some() && self.efeito().is_none() {
            self.aberto = None;
        }
        self.e.modo(self.repetir.then(|| self.trecho.unwrap_or((0, m.duracao()))), None);
        let cor = self.faixa.and_then(|f| m.faixa(f)).map_or(Color32::TRANSPARENT, |f| CORES[f.cor % CORES.len()].1);
        let viva = |c: Color32| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0 * 0.8);
        self.cor = if self.e.microfone.is_some() { viva(Color32::from_rgb(0xD0, 0x30, 0x40)) } else if cor == Color32::TRANSPARENT { crate::brilho::SEM_COR } else { viva(cor) };

        let r = ui.max_rect();
        let faixa_de_cima = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
        let baixo = Rect::from_min_max(pos2(r.left(), faixa_de_cima.bottom() + 10.0), r.max);
        if self.e.microfone.is_some() {
            self.tela_gravar(ui, t, r);
        } else {
            ui.painter().rect_filled(faixa_de_cima, 26.0, t.foco);
            ui.scope_builder(UiBuilder::new().max_rect(faixa_de_cima.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)), |ui| self.barra(ui, t, &m));
            let painel = Rect::from_min_max(pos2(r.right() - 330.0, baixo.top()), r.max);
            ui.scope_builder(UiBuilder::new().max_rect(painel).id_salt("painel"), |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.painel(ui, t));
            });
            let corpo = Rect::from_min_max(baixo.min, pos2(painel.left() - 10.0, r.bottom()));
            ui.painter().rect_filled(corpo, 26.0, t.cartao);
            let dentro = corpo.shrink(14.0);
            let comandos = Rect::from_min_max(pos2(dentro.left(), dentro.bottom() - 54.0), dentro.max);
            let mapa = Rect::from_min_max(pos2(dentro.left(), comandos.top() - 54.0), pos2(dentro.right(), comandos.top() - 14.0));
            self.faixas(ui, t, Rect::from_min_max(dentro.min - vec2(0.0, 6.0), pos2(dentro.right(), mapa.top() - 10.0)));
            self.mapa(ui, t, mapa);
            self.comandos(ui, t, comandos);
        }
        self.janelas(ui.ctx(), t);

        let agora = ui.input(|i| i.time);
        let m = self.mesa();
        if ui.input(|i| i.pointer.any_down()) {
            self.mudou_em = agora;
        } else if !Arc::ptr_eq(&self.guardado.0, &m) || self.guardado.1 != self.nome {
            if agora - self.mudou_em > 2.0 {
                self.guardar();
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        if self.e.onde().1 || self.e.microfone.is_some() {
            ui.ctx().request_repaint();
        }
        saida
    }

    fn barra(&mut self, ui: &mut Ui, t: &Tema, m: &Mesa) {
        ui.spacing_mut().item_spacing.x = 2.0;
        // na janela estreita ficam só os ícones
        let curta = ui.available_width() < 1060.0;
        let botao = |ui: &mut Ui, ic: &'static str, nome: &str, atalho: &str, ligado: bool| {
            let dica = if atalho.is_empty() { nome.to_owned() } else { format!("{nome} ({atalho})") };
            if curta {
                return redondo(ui, t, ic, &dica, 40.0, false, ligado);
            }
            let r = pilula(ui, ic, nome, normal(13.0), vec2(0.0, 40.0), Color32::TRANSPARENT, if ligado { t.texto } else { t.sub.gamma_multiply(0.6) }, t, None);
            if atalho.is_empty() { r } else { r.on_hover_text(atalho) }
        };
        let nova = botao(ui, "mais", "Nova faixa", "", true);
        Popup::menu(&nova).frame(egui::Frame::NONE).show(|ui| {
            vidro(ui, t, 22.0, Margin::same(8), |ui| {
                if item_icone(ui, t, "pasta", "Abrir um som", "", true).clicked() {
                    self.escolher();
                }
                if item_icone(ui, t, "micro", "Gravar", "R", true).clicked() {
                    self.gravar();
                }
                if item_icone(ui, t, "mais", "Faixa vazia", "", true).clicked() {
                    self.fazer(Acao::NovaFaixa { nome: format!("Faixa {}", self.mesa().faixas.len() + 1) });
                    if let Some(f) = self.mesa().faixas.last() {
                        self.escolher_faixa(f.id);
                    }
                }
            })
        });
        let tem = self.parte().is_some();
        let copiado = self.e.aberta.edicao().copiado();
        if botao(ui, "tesoura", "Cortar", "Ctrl+X", tem).clicked() {
            ui.ctx().copy_text("Trecho de áudio".into());
            self.cortar();
        }
        if botao(ui, "duplicar", "Copiar", "Ctrl+C", tem).clicked() {
            self.copiar(&ui.ctx().clone());
        }
        if botao(ui, "colar", "Colar", "Ctrl+V", copiado).clicked() {
            self.colar();
        }
        if botao(ui, "dividir", "Dividir", "Ctrl+B", m.duracao() > 0).clicked() {
            self.dividir();
        }
        if botao(ui, "silencio", "Silenciar", "Ctrl+L", tem).clicked() {
            self.silenciar();
        }
        if botao(ui, "aparar", "Aparar", "Ctrl+T", tem).on_hover_text("Deixa na faixa só o que está marcado").clicked() {
            self.manter();
        }
        if botao(ui, "fade", "Fade", "", !self.sons_da_faixa().is_empty()).on_hover_text("Sobe no começo e desce no fim").clicked() {
            self.fade();
        }
        ui.add_space(6.0);
        let (l, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
        ui.painter().rect_filled(l, 0.0, t.trilha);
        ui.add_space(6.0);
        let (desfaz, refaz) = {
            let e = self.e.aberta.edicao();
            (e.desfaz(), e.refaz())
        };
        if redondo(ui, t, "desfazer", "Desfazer (Ctrl+Z)", 40.0, false, desfaz).clicked() {
            self.historico(true);
        }
        if redondo(ui, t, "refazer", "Refazer (Ctrl+Y)", 40.0, false, refaz).clicked() {
            self.historico(false);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let pode = m.duracao() > 0;
            let (fundo, cor) = if pode { (t.destaque, t.sobre) } else { (t.alto, t.sub) };
            let volta = self.do_video.is_some();
            let dica = if volta { "Leva o som pronto de volta ao vídeo" } else { "Ctrl+E" };
            if pilula(ui, "", if volta { "Pronto" } else { "Exportar" }, forte(13.0), vec2(0.0, 40.0), fundo, cor, t, None).on_hover_text(dica).clicked() && pode {
                self.pausar();
                if volta {
                    self.trabalho = Some("Levando o som ao vídeo…");
                    let filmes = Filmes::em(self.pasta.with_file_name("filmes"));
                    self.e.entregar(filmes.som_novo(&self.id));
                } else {
                    self.exportar = true;
                }
            }
            ui.add_space(8.0);
            let w = ui.available_width().min(260.0);
            ui.add(TextEdit::singleline(&mut self.nome).frame(egui::Frame::NONE).font(normal(13.0)).text_color(t.sub).align(Align2::RIGHT_CENTER).desired_width(w)).on_hover_text("Nome do projeto");
        });
    }

    fn escolher(&mut self) {
        if !self.escolhendo {
            self.escolhendo = true;
            self.e.escolher();
        }
    }

    // ---- faixas ----

    fn faixas(&mut self, ui: &mut Ui, t: &Tema, r: Rect) {
        let m = self.mesa();
        if m.faixas.is_empty() {
            for (i, linha) in ["Abra um som, grave pelo microfone", "ou arraste arquivos para esta janela."].into_iter().enumerate() {
                ui.painter().text(r.center() + vec2(0.0, i as f32 * 19.0 - 50.0), Align2::CENTER_CENTER, linha, normal(14.0), t.sub);
            }
            let b = Rect::from_center_size(r.center() + vec2(0.0, 24.0), vec2(330.0, 44.0));
            ui.scope_builder(UiBuilder::new().max_rect(b).layout(Layout::left_to_right(Align::Center)), |ui| {
                if pilula(ui, "pasta", "Abrir um som", forte(14.0), vec2(180.0, 44.0), t.destaque, t.sobre, t, None).clicked() {
                    self.escolher();
                }
                if pilula(ui, "micro", "Gravar", forte(14.0), vec2(142.0, 44.0), t.alto, t.texto, t, None).clicked() {
                    self.gravar();
                }
            });
            return;
        }
        let pista = Rect::from_min_max(pos2(r.left() + LADO, r.top()), r.max);
        let largura = pista.width();
        let total = m.duracao();
        let segundos = total as f32 / SEGUNDO as f32;
        if std::mem::take(&mut self.ajustar) && total > 0 {
            self.px = (largura * 0.96 / segundos.max(1.0)).clamp(0.02, 400.0);
            self.desde = 0.0;
        }
        let n = m.faixas.len() as f32;
        let visto = r.height() - REGUA;
        let alto = ((visto - VAO * (n - 1.0)) / n).clamp(92.0, 142.0);
        let sobra = (n * (alto + VAO) - VAO - visto).max(0.0);
        let (agora, tocando, _) = self.e.onde();

        // roda: de lado anda no tempo; se as faixas não cabem, para baixo anda nelas
        if ui.rect_contains_pointer(r) {
            let (roda, zoom, ponteiro) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            if zoom != 1.0 {
                let x = ponteiro.map_or(0.0, |p| (p.x - pista.left()).max(0.0)) as f64;
                let fixo = self.desde + x / self.px as f64 * SEGUNDO as f64;
                self.px = (self.px * zoom).clamp((largura / segundos.max(10.0) * 0.6).min(20.0), 12_000.0);
                self.desde = fixo - x / self.px as f64 * SEGUNDO as f64;
            }
            let desce = sobra > 0.0;
            if desce {
                self.sobe -= roda.y;
            }
            self.desde -= (roda.x + if desce { 0.0 } else { roda.y }) as f64 / self.px as f64 * SEGUNDO as f64;
        }
        self.sobe = self.sobe.clamp(0.0, sobra);
        let por_px = SEGUNDO as f64 / self.px as f64;
        let vista = largura as f64 * por_px;
        if tocando && self.arrasto.is_none() && ((agora as f64) > self.desde + vista * 0.92 || (agora as f64) < self.desde) {
            self.desde = agora as f64 - vista / 12.0;
        }
        self.desde = self.desde.clamp(0.0, (total as f64 - vista / 2.0).max(0.0));
        let desde = self.desde;
        let em_x = move |q: i64| pista.left() + ((q as f64 - desde) / por_px) as f32;
        let em_t = move |x: f32| (((x - pista.left()) as f64 * por_px) + desde) as i64;

        // régua
        let p = ui.painter_at(pista);
        let passo = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0].into_iter().find(|s| s * self.px as f64 >= 90.0).unwrap_or(3600.0);
        let mut i = (desde / SEGUNDO as f64 / passo).floor().max(0.0);
        while em_x((i * passo * SEGUNDO as f64) as i64) < pista.right() {
            let s = i * passo;
            let x = em_x((s * SEGUNDO as f64) as i64);
            let nome = format!("{}:{:02}", (s / 60.0) as i64, s as i64 % 60) + &if passo < 1.0 { format!(".{:02}", (s.fract() * 100.0).round() as i64) } else { String::new() };
            p.vline(x, r.top() + 8.0..=r.top() + REGUA - 6.0, Stroke::new(1.0, Color32::from_gray(0x4A)));
            p.text(pos2(x + 6.0, r.top() + 15.0), Align2::LEFT_CENTER, nome, normal(12.0), t.sub);
            i += 1.0;
        }

        // o que recebe o mouse nas ondas; as cabeças ficam fora
        let resp = ui.interact(pista, ui.scope_id().with("ondas"), Sense::click_and_drag());
        let corpo = Rect::from_min_max(pos2(r.left(), r.top() + REGUA), r.max);
        let ondas = corpo.intersect(pista);
        let topo = corpo.top() - self.sobe;
        let mut lugares: Vec<(u64, Rect)> = Vec::new();
        for (i, f) in m.faixas.iter().enumerate() {
            let y = topo + i as f32 * (alto + VAO);
            let area = Rect::from_min_size(pos2(pista.left(), y), vec2(largura, alto));
            lugares.push((f.id, area));
            if !area.intersects(corpo) {
                continue;
            }
            let p = ui.painter_at(ondas);
            p.rect_filled(area, 0.0, t.toque);
            for q in &f.pedacos {
                let c = Rect::from_x_y_ranges(em_x(q.inicio)..=em_x(q.fim()), area.y_range());
                if c.intersects(ondas) {
                    self.onda(&p, f, m.toca(f), q, c, ondas, por_px);
                }
            }
            ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), y), pos2(pista.left() - 10.0, y + alto))).id_salt(f.id), |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(corpo));
                self.cabeca(ui, t, f, m.toca(f));
            });
        }

        // o que está escolhido, com as alças amarelas
        let p = ui.painter_at(ondas);
        let mut alcas: Vec<(Rect, Arrasto)> = Vec::new();
        let alca = |x: f32, comeco: bool, a: Rect| {
            let c = if comeco { x + 7.0 } else { x - 7.0 };
            let r = Rect::from_center_size(pos2(c, a.center().y), vec2(14.0, a.height() - 2.0));
            p.rect_filled(r, 7.0, AMARELO);
            p.vline(c, a.center().y - 9.0..=a.center().y + 9.0, Stroke::new(2.0, Color32::BLACK));
            r.expand2(vec2(4.0, 0.0))
        };
        let area = self.faixa.and_then(|f| lugares.iter().find(|l| l.0 == f)).map(|l| l.1);
        if let (Some(a), Some(q)) = (area, self.pedaco.and_then(|q| m.pedaco(q))) {
            let c = Rect::from_x_y_ranges(em_x(q.inicio)..=em_x(q.fim()), a.y_range());
            p.rect_stroke(c, 10.0, Stroke::new(2.0, AMARELO), StrokeKind::Inside);
            if c.width() > 40.0 {
                alcas.push((alca(c.left(), true, a), Arrasto::Aparar(q.id, Ponta::Inicio, q.inicio)));
                alcas.push((alca(c.right(), false, a), Arrasto::Aparar(q.id, Ponta::Fim, q.fim())));
            }
            let v = c.intersect(ondas);
            if v.width() > 76.0 {
                let g = Rect::from_center_size(pos2(v.center().x, a.bottom() - 14.0), vec2(44.0, 18.0));
                p.rect_filled(g, 9.0, AMARELO);
                (-1..=1).for_each(|i| _ = p.circle_filled(g.center() + vec2(i as f32 * 8.0, 0.0), 2.0, Color32::BLACK));
                alcas.push((g.expand(4.0), Arrasto::Levar(q.id, q.inicio)));
            }
        }
        if let (Some(a), Some((de, ate))) = (area, self.trecho) {
            let c = Rect::from_x_y_ranges(em_x(de)..=em_x(ate), a.y_range());
            p.rect_filled(c, 0.0, Color32::from_white_alpha(56));
            for y in [c.top() + 0.75, c.bottom() - 0.75] {
                p.hline(c.x_range(), y, Stroke::new(1.5, AMARELO));
            }
            alcas.push((alca(c.left() - 7.0, true, a), Arrasto::Trecho(ate)));
            alcas.push((alca(c.right() + 7.0, false, a), Arrasto::Trecho(de)));
        }

        // agulha
        let x = em_x(agora);
        if pista.x_range().contains(x) {
            let p = ui.painter_at(pista.expand2(vec2(6.0, 0.0)));
            let fim = lugares.last().map_or(corpo.bottom(), |l| l.1.bottom()).min(corpo.bottom());
            // some aos poucos embaixo, como a do Gravador
            let mut malha = Mesh::default();
            for (y, cor) in [(r.top() + REGUA - 8.0, Color32::WHITE), (fim - 16.0, Color32::WHITE), (fim, Color32::TRANSPARENT)] {
                malha.colored_vertex(pos2(x - 1.0, y), cor);
                malha.colored_vertex(pos2(x + 1.0, y), cor);
            }
            for k in [0, 2] {
                malha.add_triangle(k, k + 1, k + 2);
                malha.add_triangle(k + 1, k + 2, k + 3);
            }
            p.add(Shape::mesh(malha));
            p.circle_filled(pos2(x, r.top() + REGUA - 8.0), 5.0, Color32::WHITE);
        }
        self.ponteiro(ui, &resp, &m, &lugares, &alcas, em_t, (pista, corpo));
        self.menu(t, &resp);
    }

    #[allow(clippy::too_many_arguments)]
    fn onda(&mut self, p: &Painter, f: &Faixa, toca: bool, q: &Pedaco, c: Rect, ondas: Rect, por_px: f64) {
        let (fundo, cor) = CORES[f.cor % CORES.len()];
        let k = if toca { 1.0 } else { 0.4 };
        p.rect_filled(c, 10.0, fundo.gamma_multiply(k));
        let cor = cor.gamma_multiply(k);
        // cada barra cobre sempre a mesma parte do arquivo: rolar e aparar não fazem a onda tremer
        let salto = ((PASSO as f64 * por_px).round() as i64).max(1);
        let de = q.entrada + ((ondas.left() - c.left()).max(0.0) as f64 * por_px) as i64;
        let ate = q.entrada + ((ondas.right().min(c.right()) - c.left()) as f64 * por_px) as i64;
        let ganho = if q.ganho <= -60.0 { 0.0 } else { 10f32.powf(q.ganho / 20.0) };
        let alto = c.height() / 2.0 * 0.94;
        if self.ondas.len() > 4000 {
            self.ondas.clear();
        }
        let aberta = self.e.aberta.clone();
        for b in de.div_euclid(salto * BLOCO)..=ate.div_euclid(salto * BLOCO) {
            let ini = b * salto * BLOCO;
            let v = self.ondas.entry((q.fonte.clone(), q.velocidade.to_bits(), q.invertido, salto, b)).or_insert_with(|| {
                let na_linha = q.inicio - q.entrada + ini;
                aberta.acervo.onda(q, na_linha, na_linha + salto * BLOCO, BLOCO as usize).unwrap_or_default()
            });
            for (i, v) in v.iter().enumerate() {
                let s = ini + i as i64 * salto + salto / 2 - q.entrada;
                let x = c.left() + (s as f64 / por_px) as f32;
                if s < 0 || s > q.duracao || x < ondas.left() - 2.0 || x > ondas.right() + 2.0 {
                    continue;
                }
                let g = ganho * subida(s, q.sobe) * subida(q.duracao - s, q.desce);
                barra(p, pos2(x, c.center().y), alto, [v[0] * g, v[1] * g], cor);
            }
        }
        // a subida e a descida, em linha
        for (x0, x1) in [(c.left(), c.left() + (q.sobe as f64 / por_px) as f32), (c.right(), c.right() - (q.desce as f64 / por_px) as f32)] {
            if x0 != x1 {
                let pontos = (0..=20).map(|i| pos2(x0 + (x1 - x0) * i as f32 / 20.0, c.bottom() - c.height() * subida(i, 20))).collect();
                p.add(Shape::line(pontos, Stroke::new(1.5, Color32::from_white_alpha(200))));
            }
        }
    }

    fn cabeca(&mut self, ui: &mut Ui, t: &Tema, f: &Faixa, toca: bool) {
        let r = ui.max_rect();
        let cor = CORES[f.cor % CORES.len()].1;
        let y = r.center().y - 25.0;
        let nome = Rect::from_min_max(pos2(r.left(), y - 18.0), pos2(r.right() - 82.0, y + 18.0));
        let resp = ui.interact(nome, ui.scope_id().with("nome"), Sense::click()).on_hover_text("Opções da faixa");
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(nome, 12.0, t.toque);
        }
        ui.painter().circle_filled(pos2(r.left() + 16.0, y), 4.5, cor);
        let mut j = text::LayoutJob::simple_singleline(f.nome.clone(), if self.faixa == Some(f.id) { forte(14.0) } else { normal(14.0) }, if toca { t.texto } else { t.sub });
        j.wrap = text::TextWrapping::truncate_at_width(nome.width() - 30.0);
        let g = ui.painter().layout_job(j);
        ui.painter().galley(pos2(r.left() + 27.0, y - g.size().y / 2.0), g, t.texto);
        resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, format!("Faixa {}", f.nome)));
        if resp.clicked() || resp.secondary_clicked() {
            self.escolher_faixa(f.id);
        }
        Popup::menu(&resp).open_memory(if resp.clicked() || resp.secondary_clicked() { Some(SetOpenCommand::Toggle) } else { None }).frame(egui::Frame::NONE).show(|ui| {
            vidro(ui, t, 22.0, Margin::same(8), |ui| {
                if item_icone(ui, t, "texto", "Mudar o nome", "", true).clicked() {
                    self.batizar = Some((f.id, f.nome.clone()));
                }
                if item_icone(ui, t, "volume", "Volume em 0 dB", "", f.ganho != 0.0).clicked() {
                    self.fazer(Acao::GanhoFaixa { id: f.id, valor: 0.0 });
                }
                pontilhado(ui, t);
                if item_icone(ui, t, "lixo", "Apagar faixa", "", true).clicked() {
                    self.fazer(Acao::TirarFaixa { id: f.id });
                }
            })
        });
        for (i, (letra, nome, sim)) in [("M", if f.mudo { "Ligar o som desta faixa" } else { "Deixar esta faixa muda" }, f.mudo), ("S", if f.solo { "Tocar todas as faixas" } else { "Tocar só esta faixa" }, f.solo)].into_iter().enumerate() {
            let b = Rect::from_center_size(pos2(r.right() - 60.0 + i as f32 * 42.0, y), vec2(36.0, 28.0));
            let resp = ui.interact(b, ui.scope_id().with(letra), Sense::click()).on_hover_text(nome);
            let fundo = if sim { Color32::WHITE } else if resp.hovered() || resp.has_focus() { t.trilha } else { t.alto };
            ui.painter().rect_filled(b, 14.0, fundo);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, letra, forte(12.5), if sim { Color32::BLACK } else { t.texto });
            resp.widget_info(|| WidgetInfo::selected(accesskit::Role::Button, true, sim, nome));
            if resp.clicked() {
                self.fazer(if i == 0 { Acao::Mudo { id: f.id, valor: !f.mudo } } else { Acao::Solo { id: f.id, valor: !f.solo } });
            }
        }
        // volume
        let y = r.center().y + 8.0;
        let area = Rect::from_min_max(pos2(r.left() + 6.0, y - 12.0), pos2(r.right(), y + 12.0));
        let resp = ui.interact(area, ui.scope_id().with("volume"), Sense::click_and_drag());
        let (x0, x1) = (r.left() + 14.0, r.right() - 6.0);
        if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            let v = (db_de(((m.x - x0) / (x1 - x0)).clamp(0.0, 1.0)) * 2.0).round() / 2.0;
            self.mexer(Acao::GanhoFaixa { id: f.id, valor: v }, v != f.ganho, false);
        }
        if resp.drag_stopped() || resp.clicked() {
            self.mexer(Acao::GanhoFaixa { id: f.id, valor: f.ganho }, false, true);
        }
        if resp.double_clicked() {
            self.fazer(Acao::GanhoFaixa { id: f.id, valor: 0.0 });
        }
        let x = x0 + (x1 - x0) * lugar_de(f.ganho);
        let p = ui.painter();
        p.rect_filled(Rect::from_x_y_ranges(x0..=x1, y - 2.0..=y + 2.0), 2.0, t.trilha);
        p.rect_filled(Rect::from_x_y_ranges(x0..=x, y - 2.0..=y + 2.0), 2.0, cor);
        p.circle_filled(pos2(x, y), 7.0, Color32::WHITE);
        resp.widget_info(|| WidgetInfo::slider(true, f.ganho as f64, format!("Volume de {}", f.nome)));
        p.text(pos2(x0 - 3.0, y + 25.0), Align2::LEFT_CENTER, decibeis(f.ganho), normal(12.0), t.sub);
    }

    #[allow(clippy::too_many_arguments)]
    fn ponteiro(&mut self, ui: &Ui, resp: &Response, m: &Mesa, lugares: &[(u64, Rect)], alcas: &[(Rect, Arrasto)], em_t: impl Fn(f32) -> i64, (pista, corpo): (Rect, Rect)) {
        let faixa_em = |y: f32| lugares.iter().find(|l| l.1.y_range().expand(VAO / 2.0).contains(y)).map(|l| l.0);
        let alca_em = |p: Pos2| alcas.iter().rev().find(|a| a.0.contains(p)).map(|a| a.1);
        let alcance = (8.0 / self.px as f64 * SEGUNDO as f64) as i64;
        let agora = self.e.onde().0;
        let gruda = |v: i64, sem: u64| m.ima(v, sem, alcance).into_iter().chain((v.abs_diff(agora) as i64 <= alcance).then_some(agora)).min_by_key(|x| x.abs_diff(v));

        if let Some(h) = resp.hover_pos()
            && self.arrasto.is_none()
        {
            match alca_em(h) {
                Some(Arrasto::Levar(..)) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
                Some(_) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
                None if h.y > corpo.top() => ui.ctx().set_cursor_icon(CursorIcon::Text),
                None => {}
            }
        }
        if (resp.clicked() || resp.secondary_clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            let q = em_t(p.x).max(0);
            let f = faixa_em(p.y).filter(|_| p.y > corpo.top());
            // o botão direito dentro do trecho mostra o menu dele, sem desmarcar
            let no_trecho = resp.secondary_clicked() && f == self.faixa && self.trecho.is_some_and(|(a, b)| (a..b).contains(&q));
            if !no_trecho && alca_em(p).is_none() {
                if let Some(f) = f {
                    match m.faixa(f).and_then(|f| f.pedacos.iter().find(|x| (x.inicio..x.fim()).contains(&q))) {
                        Some(x) => self.escolher_pedaco(x.id),
                        None => {
                            self.escolher_faixa(f);
                            (self.pedaco, self.trecho) = (None, None);
                        }
                    }
                }
                self.e.ir(q);
            }
            resp.surrender_focus();
        }
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            self.arrasto = Some(match alca_em(p) {
                Some(Arrasto::Levar(id, inicio)) => Arrasto::Levar(id, inicio - em_t(p.x)),
                Some(Arrasto::Aparar(id, ponta, em)) => Arrasto::Aparar(id, ponta, em - em_t(p.x)),
                Some(a) => a,
                None => match faixa_em(p.y).filter(|_| p.y > corpo.top()) {
                    Some(f) => Arrasto::Marcar(f, em_t(p.x)),
                    None => Arrasto::Agulha,
                },
            });
            if self.arrasto != Some(Arrasto::Agulha) {
                self.e.tocar(false);
            }
        }
        let Some(a) = self.arrasto else { return };
        let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged()) else {
            self.arrasto = None;
            self.e.aberta.edicao().soltar();
            return;
        };
        // perto das bordas a linha anda sozinha
        let borda = if p.x > pista.right() - 20.0 { 8.0 } else if p.x < pista.left() + 4.0 { -8.0 } else { 0.0 };
        if borda != 0.0 {
            self.desde += borda / self.px as f64 * SEGUNDO as f64;
            ui.ctx().request_repaint();
        }
        let q = em_t(p.x.clamp(pista.left(), pista.right()));
        match a {
            Arrasto::Marcar(f, de) => self.marcar(f, de, gruda(q, 0).unwrap_or(q)),
            Arrasto::Trecho(outra) => {
                if let Some(f) = self.faixa {
                    let q = gruda(q, 0).unwrap_or(q);
                    // sem largura o trecho sumiria no meio do arrasto
                    self.marcar(f, outra, if q >= outra { q.max(outra + SEGUNDO / 100) } else { q.min(outra - SEGUNDO / 100) });
                }
            }
            Arrasto::Aparar(id, ponta, sobra) => {
                let v = q + sobra;
                self.mexer(Acao::Aparar { id, ponta, em: gruda(v, id).unwrap_or(v) }, true, false);
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            Arrasto::Levar(id, sobra) => {
                let (Some(x), Some(aqui)) = (m.pedaco(id), self.faixa) else { return };
                let ini = q + sobra;
                let inicio = match (gruda(ini, id), gruda(ini + x.duracao, id)) {
                    (Some(g), _) => g,
                    (_, Some(g)) => g - x.duracao,
                    _ => ini,
                };
                let faixa = faixa_em(p.y).unwrap_or(aqui);
                self.mexer(Acao::Mover { id, faixa, inicio: inicio.max(0) }, true, false);
                self.faixa = Some(faixa);
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            Arrasto::Agulha => self.e.ir(q),
        }
    }

    fn menu(&mut self, t: &Tema, resp: &Response) {
        Popup::context_menu(resp).frame(egui::Frame::NONE).show(|ui| {
            vidro(ui, t, 24.0, Margin::same(8), |ui| {
                let tem = self.parte().is_some();
                let copiado = self.e.aberta.edicao().copiado();
                if item_icone(ui, t, "tesoura", "Cortar", "Ctrl+X", tem).clicked() {
                    ui.ctx().copy_text("Trecho de áudio".into());
                    self.cortar();
                }
                if item_icone(ui, t, "duplicar", "Copiar", "Ctrl+C", tem).clicked() {
                    self.copiar(&ui.ctx().clone());
                }
                if item_icone(ui, t, "colar", "Colar", "Ctrl+V", copiado).clicked() {
                    self.colar();
                }
                pontilhado(ui, t);
                if item_icone(ui, t, "silencio", "Silenciar", "Ctrl+L", tem).clicked() {
                    self.silenciar();
                }
                if item_icone(ui, t, "aparar", "Deixar só o trecho", "Ctrl+T", tem).clicked() {
                    self.manter();
                }
                if item_icone(ui, t, "dividir", "Dividir", "Ctrl+B", true).clicked() {
                    self.dividir();
                }
                pontilhado(ui, t);
                if item_icone(ui, t, "efeito", "Tirar ruído", "", tem).clicked() {
                    self.por_efeito(TipoEfeito::Ruido, false);
                }
                if item_icone(ui, t, "lixo", "Apagar", "Delete", tem).clicked() {
                    self.apagar();
                }
            })
        });
    }

    fn mapa(&mut self, ui: &mut Ui, t: &Tema, r: Rect) {
        let m = self.mesa();
        let resp = ui.interact(r, ui.scope_id().with("mapa"), Sense::click_and_drag()).on_hover_text("O projeto inteiro. Arraste para andar nele; dois cliques mostram tudo");
        let p = ui.painter_at(r);
        p.rect_filled(r, 10.0, Color32::from_black_alpha(90));
        let total = m.duracao();
        if total == 0 {
            return;
        }
        let n = (r.width() / PASSO) as usize;
        // durante um arrasto o mapa espera, para não pesar
        if self.mapa.as_ref().is_none_or(|x| x.1.len() != n || (!Arc::ptr_eq(&x.0, &m) && !ui.input(|i| i.pointer.any_down()))) {
            self.mapa = Some((m.clone(), self.e.aberta.mapa(n)));
        }
        for (i, v) in self.mapa.iter().flat_map(|x| x.1.iter().enumerate()) {
            barra(&p, pos2(r.left() + (i as f32 + 0.5) * PASSO, r.center().y), r.height() * 0.42, *v, Color32::from_gray(0x8E));
        }
        let vista = (r.width() - LADO) as f64 / self.px as f64 * SEGUNDO as f64;
        let em_x = |q: f64| r.left() + (q / total as f64) as f32 * r.width();
        let v = Rect::from_x_y_ranges(em_x(self.desde)..=em_x((self.desde + vista).min(total as f64)), r.y_range());
        p.rect_filled(v, 10.0, Color32::from_white_alpha(36));
        p.rect_stroke(v, 10.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        p.vline(em_x(self.e.onde().0 as f64), r.shrink(4.0).y_range(), Stroke::new(1.5, t.texto));
        if resp.double_clicked() {
            self.ajustar = true;
        } else if let Some(x) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            self.desde = ((x.x - r.left()) / r.width()) as f64 * total as f64 - vista / 2.0;
        }
    }

    fn comandos(&mut self, ui: &mut Ui, t: &Tema, r: Rect) {
        let m = self.mesa();
        let (agora, tocando, picos) = self.e.onde();
        let q = relogio(ui, t, r.left_center(), Align2::LEFT_CENTER, agora, 21.0);
        ui.painter().text(pos2(q.right() + 5.0, q.bottom() - 3.0), Align2::LEFT_BOTTOM, format!("/ {}", tempo(m.duracao())), normal(13.0), t.sub);
        let b = Rect::from_min_max(pos2(r.left() + 176.0, r.top()), r.max);
        ui.scope_builder(UiBuilder::new().max_rect(b).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let cheio = m.duracao() > 0;
            if redondo(ui, t, "inicio2", "Ir para o começo (Home)", 44.0, false, cheio).clicked() {
                self.e.ir(0);
            }
            if botao_branco(ui, if tocando { "pausar" } else { "tocar" }, if tocando { "Pausar (Espaço)" } else { "Tocar (Espaço)" }, 52.0, cheio).clicked() {
                self.tocar_ou_pausar();
            }
            if redondo(ui, t, "fim2", "Ir para o fim (End)", 44.0, false, cheio).clicked() {
                self.e.ir(m.duracao());
            }
            if botao_vermelho(ui, 44.0, "Gravar (R)").clicked() {
                self.gravar();
            }
            if redondo(ui, t, "voltas", if self.trecho.is_some() { "Repetir o trecho" } else { "Repetir" }, 44.0, self.repetir, cheio).clicked() {
                self.repetir = !self.repetir;
            }
            if self.repetir {
                let c = ui.min_rect().right_bottom() - vec2(22.0, 8.0);
                ui.painter().circle_filled(c, 2.5, AMARELO);
            }
        });
        // volume de cada lado, de −48 a 0 dB; na janela estreita os botões têm preferência
        let medidor = (r.width() - 480.0).min(190.0);
        if medidor < 50.0 {
            return;
        }
        let k = ui.input(|i| i.stable_dt).min(0.1) * 1.6;
        for (i, (letra, v)) in [("E", picos[0]), ("D", picos[1])].into_iter().enumerate() {
            let y = r.center().y - 7.0 + i as f32 * 14.0;
            let area = Rect::from_x_y_ranges(r.right() - medidor..=r.right(), y - 5.0..=y + 5.0);
            let alvo = ((20.0 * v.max(1e-4).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
            let id = Id::unique(("nivel", i));
            let antes = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
            let v = alvo.max(antes - k);
            ui.data_mut(|d| d.insert_temp(id, v));
            if v > 0.0 && !tocando {
                ui.ctx().request_repaint();
            }
            ui.painter().text(pos2(area.left() - 9.0, y), Align2::RIGHT_CENTER, letra, normal(11.0), t.sub);
            nivel(ui, area, v);
        }
    }

    // ---- painel ----

    fn painel(&mut self, ui: &mut Ui, t: &Tema) {
        let m = self.mesa();
        let Some(f) = self.faixa.and_then(|f| m.faixa(f)).cloned() else {
            cartao(ui, t, |ui| ui.label(RichText::new("Os efeitos da faixa escolhida aparecem aqui.").color(t.sub)));
            return;
        };
        cartao(ui, t, |ui| {
            ui.add(Label::new(RichText::new(format!("Efeitos da faixa {}", f.nome)).font(forte(15.0))).truncate());
            let a = Alvo { faixa: Some(f.id), pedacos: vec![] };
            if f.efeitos.is_empty() {
                ui.label(RichText::new("Nenhum por enquanto.").color(t.sub));
            }
            self.lista_efeitos(ui, t, &a, &f.efeitos);
            if let Some(p) = self.pedaco.and_then(|p| m.pedaco(p)).filter(|p| !p.efeitos.is_empty()) {
                ui.label(RichText::new("Só no som escolhido").color(t.sub));
                self.lista_efeitos(ui, t, &Alvo { faixa: None, pedacos: vec![p.id] }, &p.efeitos);
            }
            if !f.pedacos.is_empty() {
                let b = pilula(ui, "mais", "Pôr efeito", normal(14.0), vec2(0.0, 40.0), t.alto, t.texto, t, None);
                self.menu_efeitos(t, &b, &f);
            }
        });
        if let Some(x) = self.efeito() {
            self.cartao_efeito(ui, t, &x);
        }
        if self.trecho.is_some() {
            cartao(ui, t, |ui| {
                let (de, ate) = self.trecho.unwrap_or_default();
                ui.label(RichText::new("Trecho marcado").font(forte(15.0)));
                ui.label(RichText::new(format!("{} a {}, {} no total", tempo(de), tempo(ate), tempo(ate - de))).color(t.sub));
                if pilula(ui, "dividir", "Separar o trecho", normal(13.0), vec2(0.0, 38.0), t.alto, t.texto, t, None).on_hover_text("Corta nas duas pontas, para mudar o volume e a velocidade só dele").clicked() {
                    self.alcance();
                }
            });
        } else {
            let ids = self.pedaco.map(|p| vec![p]).unwrap_or_else(|| self.sons_da_faixa());
            if let Some(p) = ids.first().and_then(|i| m.pedaco(*i)).cloned() {
                self.cartao_som(ui, t, ids, &p);
            }
        }
    }

    fn lista_efeitos(&mut self, ui: &mut Ui, t: &Tema, a: &Alvo, lista: &[Efeito]) {
        ui.spacing_mut().item_spacing.y = 4.0;
        for x in lista {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            let resp = ui.interact(r.with_max_x(r.right() - 56.0), ui.scope_id().with(x.id), Sense::click());
            if self.aberto.as_ref().is_some_and(|y| y.1 == x.id) || resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r.expand2(vec2(8.0, 0.0)), 16.0, t.toque);
            }
            let cor = if x.ligado { t.texto } else { t.sub };
            icone(ui, icone_de(x.tipo), Rect::from_center_size(r.left_center() + vec2(11.0, 0.0), Vec2::splat(22.0)), 22.0, cor);
            ui.painter().text(r.left_center() + vec2(34.0, -9.0), Align2::LEFT_CENTER, x.tipo.nome(), normal(14.0), cor);
            ui.painter().text(r.left_center() + vec2(34.0, 9.0), Align2::LEFT_CENTER, resumo(x), normal(12.0), t.sub);
            resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, x.tipo.nome()));
            if resp.clicked() {
                self.aberto = Some((a.clone(), x.id));
            }
            let c = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), vec2(44.0, 26.0));
            if chave(ui, t, c, &format!("{} ligado", x.tipo.nome()), x.ligado) {
                self.fazer(Acao::LigarEfeito { alvo: a.clone(), efeito: x.id, valor: !x.ligado });
            }
        }
    }

    fn menu_efeitos(&mut self, t: &Tema, b: &Response, f: &Faixa) {
        let parte = if self.trecho.is_some() { Some("Só o trecho") } else if self.pedaco.is_some() && f.pedacos.len() > 1 { Some("Só este som") } else { None };
        Popup::menu(b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).frame(egui::Frame::NONE).show(|ui| {
            vidro(ui, t, 24.0, Margin::same(12), |ui| {
                ui.set_width(300.0);
                let id = Id::unique("efeito-na-faixa-inteira");
                let mut inteira = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true) || parte.is_none();
                if let Some(parte) = parte {
                    ui.horizontal(|ui| {
                        if opcao(ui, t, "", "Faixa inteira", vec2(146.0, 36.0), inteira).clicked() {
                            inteira = true;
                        }
                        if opcao(ui, t, "", parte, vec2(146.0, 36.0), !inteira).clicked() {
                            inteira = false;
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, inteira));
                }
                use TipoEfeito::*;
                let grupos: [(&str, &[Option<TipoEfeito>]); 4] = [("Limpar", &[Some(Ruido), Some(Estalos), Some(Zumbido)]), ("Volume", &[None, Some(Compressor)]), ("Som", &[Some(Equalizador), Some(Sala), Some(Eco)]), ("Tempo e tom", &[Some(Tom), None])];
                for (nome, lista) in grupos {
                    ui.label(RichText::new(nome).font(normal(12.5)).color(t.sub));
                    ui.horizontal(|ui| {
                        for e in lista {
                            let (ic, texto) = match e {
                                Some(e) => (icone_de(*e), e.nome()),
                                None if nome == "Volume" => ("volume", "Normalizar"),
                                None => ("espelhar", "Inverter"),
                            };
                            let (r, resp) = ui.allocate_exact_size(vec2(94.0, 58.0), Sense::click());
                            ui.painter().rect_filled(r, 18.0, Color32::from_white_alpha(if resp.hovered() || resp.has_focus() { 40 } else { 18 }));
                            icone(ui, ic, Rect::from_center_size(r.center() - vec2(0.0, 9.0), Vec2::splat(22.0)), 22.0, t.texto);
                            ui.painter().text(r.center() + vec2(0.0, 15.0), Align2::CENTER_CENTER, texto, normal(12.0), t.texto);
                            resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, texto));
                            if resp.clicked() {
                                ui.close();
                                match e {
                                    Some(e) => self.por_efeito(*e, inteira),
                                    None => {
                                        let ids = if inteira { self.sons_da_faixa() } else { self.alcance() };
                                        if nome == "Volume" {
                                            let r = self.e.aberta.normalizar(&Alvo { faixa: None, pedacos: ids });
                                            self.tentar(r);
                                        } else {
                                            self.fazer(Acao::Inverter { ids });
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            })
        });
    }

    fn cartao_efeito(&mut self, ui: &mut Ui, t: &Tema, x: &Efeito) {
        let Some((alvo, id)) = self.aberto.clone() else { return };
        cartao(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(x.tipo.nome()).font(forte(15.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if redondo(ui, t, "lixo", "Tirar o efeito", 34.0, false, true).clicked() {
                        self.fazer(Acao::TirarEfeito { alvo: alvo.clone(), efeito: id });
                    }
                });
            });
            let valor = |k: &str, v: f32| Acao::ValorEfeito { alvo: alvo.clone(), efeito: id, valores: [(k.to_owned(), v)].into() };
            if x.tipo == TipoEfeito::Equalizador {
                let (agora, ..) = self.e.onde();
                let f = alvo.faixa.or(self.faixa).unwrap_or_default();
                // enquanto toca, o fundo acompanha o som
                let vez = (agora / (SEGUNDO / 12), f);
                if (self.espectro.0, self.espectro.1) != vez {
                    self.espectro = (vez.0, vez.1, self.e.aberta.espectro(f, agora, 90).unwrap_or_default());
                }
                let cor = self.mesa().faixa(f).map_or(t.sub, |f| CORES[f.cor % CORES.len()].1);
                let (valores, fim) = equalizador(ui, t, x, &mut self.ponto, &self.espectro.2, cor);
                let mudou = !valores.is_empty();
                self.mexer(Acao::ValorEfeito { alvo: alvo.clone(), efeito: id, valores }, mudou, fim);
                return;
            }
            for c in x.tipo.controles() {
                if c.max - c.min == 1.0 && c.passo == 1.0 {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, c.nome, normal(12.5), t.texto);
                    let sim = x.valor(c.chave) >= 0.5;
                    if chave(ui, t, Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), vec2(44.0, 26.0)), c.nome, sim) {
                        self.fazer(valor(c.chave, if sim { 0.0 } else { 1.0 }));
                    }
                } else if let Some((v, mudou, fim)) = controle(ui, t, c.nome, c, x.valor(c.chave)) {
                    self.mexer(valor(c.chave, v), mudou, fim);
                }
            }
            if x.tipo == TipoEfeito::Ruido {
                let w = ui.available_width();
                if !x.amostra.is_empty() {
                    if opcao(ui, t, "fechar", "Parar de usar a amostra", vec2(w, 40.0), false).clicked() {
                        self.fazer(Acao::AmostraRuido { alvo: alvo.clone(), efeito: id, amostra: vec![] });
                    }
                } else if let (Some((de, ate)), Some(f)) = (self.trecho, self.faixa) {
                    if opcao(ui, t, "onda", "Usar o trecho como amostra", vec2(w, 40.0), false).clicked() {
                        let r = self.e.aberta.amostra(&alvo, id, f, de, ate);
                        if self.tentar(r).is_some() {
                            self.recados.push("Amostra do ruído guardada".into());
                        }
                    }
                } else {
                    ui.label(RichText::new("Marque na onda um trecho só com o ruído, para o efeito aprender o que tirar.").color(t.sub));
                }
            }
        });
    }

    /// Volume, fade e velocidade do som escolhido, ou de todos da faixa.
    fn cartao_som(&mut self, ui: &mut Ui, t: &Tema, ids: Vec<u64>, p: &Pedaco) {
        let nome = if ids.len() > 1 { format!("Os {} sons da faixa", ids.len()) } else { p.nome.clone() };
        cartao(ui, t, |ui| {
            ui.add(Label::new(RichText::new(nome).font(forte(15.0))).truncate());
            let mut v = p.ganho as f64 * 2.0;
            let (mudou, fim) = deslizante(ui, t, "Volume do som", &mut v, [-80.0, 48.0], 0.0, decibeis(p.ganho));
            self.mexer(Acao::Ganho { ids: ids.clone(), valor: v as f32 / 2.0 }, mudou, fim);
            let decimo = SEGUNDO as f64 / 10.0;
            let teto = (p.duracao as f64 / decimo).clamp(2.0, 200.0);
            for (i, nome) in ["Sobe no começo", "Desce no fim"].into_iter().enumerate() {
                let aqui = if i == 0 { p.sobe } else { p.desce };
                let mut v = aqui as f64 / decimo;
                let (mudou, fim) = deslizante(ui, t, nome, &mut v, [0.0, teto], 0.0, format!("{} s", numero(aqui as f32 / SEGUNDO as f32, 1)));
                let v = (v * decimo) as i64;
                self.mexer(if i == 0 { Acao::Fade { ids: ids.clone(), sobe: v, desce: p.desce } } else { Acao::Fade { ids: ids.clone(), sobe: p.sobe, desce: v } }, mudou, fim);
            }
            // refazer o som leva tempo: só ao soltar
            let id = Id::unique(("velocidade", p.id));
            let vivo = ui.data(|d| d.get_temp::<f64>(id));
            let mut v = vivo.unwrap_or(p.velocidade * 100.0);
            let texto = format!("{v:.0}%");
            let (mudou, fim) = deslizante(ui, t, "Velocidade, com o mesmo tom", &mut v, [25.0, 400.0], 100.0, texto);
            if mudou {
                ui.data_mut(|d| d.insert_temp(id, v));
            }
            if fim {
                ui.data_mut(|d| d.remove::<f64>(id));
                if v != (p.velocidade * 100.0).round() {
                    self.velocidade(ids.clone(), v / 100.0);
                }
            }
        });
    }

    // ---- gravar ----

    fn tela_gravar(&mut self, ui: &mut Ui, t: &Tema, r: Rect) {
        ui.painter().rect_filled(r, 26.0, t.cartao);
        let Some(g) = &self.e.microfone else { return };
        let n = (r.width() * 0.62 / PASSO) as usize;
        let (duracao, nivel_novo, onda) = g.estado(n);
        let (pausada, nome) = (g.pausada(), g.nome.clone());
        if let Some(e) = g.erro() {
            self.recados.push(e);
            self.parar_gravacao(true);
            return;
        }
        self.nivel = nivel_novo.max(self.nivel * (1.0 - ui.input(|i| i.stable_dt).min(0.1) * 5.0));
        let c = r.center().x;
        let q = relogio(ui, t, pos2(c, r.top() + r.height() * 0.17), Align2::CENTER_CENTER, duracao, 64.0);
        ui.painter().text(pos2(c, q.bottom() + 12.0), Align2::CENTER_CENTER, if pausada { "Em pausa" } else { "Gravando" }, normal(15.0), if pausada { t.sub } else { Color32::from_rgb(0xFF, 0x8A, 0x8A) });

        // a agulha fica a dois terços e a onda corre para trás
        let area = Rect::from_x_y_ranges(r.x_range(), r.top() + r.height() * 0.32..=r.top() + r.height() * 0.6);
        let x = r.left() + r.width() * 0.62;
        let p = ui.painter_at(area);
        for (i, v) in onda.iter().rev().enumerate() {
            barra(&p, pos2(x - (i as f32 + 0.7) * PASSO, area.center().y), area.height() * 0.46, *v, Color32::from_rgb(0xFF, 0x6B, 0x6B));
        }
        p.extend(Shape::dashed_line(&[pos2(x, area.center().y), pos2(r.right(), area.center().y)], Stroke::new(1.0, Color32::from_gray(0x6E)), 4.0, 4.0));
        p.vline(x, area.y_range(), Stroke::new(2.0, Color32::from_rgb(0xFF, 0x8A, 0x8A)));

        let y = r.top() + r.height() * 0.68;
        let barra_nivel = Rect::from_center_size(pos2(c, y), vec2(480.0, 9.0));
        nivel(ui, barra_nivel, (20.0 * self.nivel.max(1e-3).log10() + 60.0) / 60.0);
        for (i, s) in ["−60", "−40", "−20", "0 dB"].into_iter().enumerate() {
            ui.painter().text(pos2(barra_nivel.left() + barra_nivel.width() * i as f32 / 3.0, y + 18.0), Align2::CENTER_CENTER, s, normal(12.0), t.sub);
        }
        let mic = Rect::from_center_size(pos2(c, r.top() + r.height() * 0.78), vec2(340.0, 40.0));
        ui.scope_builder(UiBuilder::new().max_rect(mic).layout(Layout::top_down(Align::Center)), |ui| {
            let b = pilula(ui, "micro", &nome, normal(13.5), vec2(0.0, 40.0), t.alto, t.texto, t, None).on_hover_text("Trocar de microfone");
            Popup::menu(&b).frame(egui::Frame::NONE).show(|ui| {
                vidro(ui, t, 22.0, Margin::same(8), |ui| {
                    for m in self.microfones.clone() {
                        if item_icone(ui, t, if m == nome { "todos" } else { "micro" }, &m, "", true).clicked() && m != nome {
                            let r = self.e.usar_microfone(m);
                            if self.tentar(r).is_none() {
                                self.trabalho = Some("Guardando a gravação…");
                            }
                        }
                    }
                })
            });
        });
        let botoes = Rect::from_center_size(pos2(c, r.top() + r.height() * 0.89), vec2(76.0 + 2.0 * 80.0, 76.0));
        ui.scope_builder(UiBuilder::new().max_rect(botoes).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 28.0;
            if redondo(ui, t, "fechar", "Descartar", 52.0, true, true).clicked() {
                if duracao > 5 * SEGUNDO {
                    self.certeza = true;
                } else {
                    self.parar_gravacao(false);
                }
            }
            let (q, resp) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::click());
            ui.painter().circle_stroke(q.center(), 36.0, Stroke::new(4.0, if resp.hovered() || resp.has_focus() { t.destaque } else { Color32::WHITE }));
            ui.painter().rect_filled(Rect::from_center_size(q.center(), Vec2::splat(27.0)), 7.0, VERMELHO);
            resp.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, "Terminar"));
            if resp.on_hover_text("Terminar (Espaço)").clicked() {
                self.parar_gravacao(true);
            }
            if redondo(ui, t, if pausada { "micro" } else { "pausar" }, if pausada { "Continuar" } else { "Pausar" }, 52.0, true, true).clicked()
                && let Some(g) = &self.e.microfone
            {
                g.pausar();
            }
        });
    }

    // ---- janelas ----

    fn janelas(&mut self, ctx: &Context, t: &Tema) {
        if let Some(nome) = self.trabalho {
            crate::vidro::janela(ctx, t, "trabalho-audio", 340.0, |ui| {
                let p = &self.e.aberta.progresso;
                let k = (p.feito.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0);
                ui.label(RichText::new(nome).font(forte(17.0)));
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                ui.painter().rect_filled(r, 5.0, t.trilha);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2((r.width() * k).max(10.0), 10.0)), 5.0, t.destaque);
                ui.add_space(10.0);
                let w = ui.available_width();
                let parando = p.parar.load(Ordering::Relaxed);
                if opcao(ui, t, "", if parando { "Cancelando…" } else { "Cancelar" }, vec2(w, 44.0), false).clicked() {
                    self.e.aberta.cancelar();
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            });
        } else if self.exportar {
            self.janela_exportar(ctx, t);
        }
        if self.certeza {
            let r = crate::vidro::janela(ctx, t, "descartar", 340.0, |ui| {
                ui.label(RichText::new("Descartar esta gravação?").font(forte(17.0)));
                ui.label(RichText::new("O que foi gravado será apagado.").color(t.sub));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if opcao(ui, t, "", "Continuar", vec2(166.0, 44.0), true).clicked() {
                        self.certeza = false;
                    }
                    if opcao(ui, t, "", "Descartar", vec2(166.0, 44.0), false).clicked() {
                        self.certeza = false;
                        self.parar_gravacao(false);
                    }
                });
            });
            self.certeza &= !r.should_close() && self.e.microfone.is_some();
        }
        if let Some((id, mut nome)) = self.batizar.take() {
            let mut fica = true;
            let r = crate::vidro::janela(ctx, t, "nome-da-faixa", 320.0, |ui| {
                ui.label(RichText::new("Nome da faixa").font(forte(17.0)));
                let c = ui.add(TextEdit::singleline(&mut nome).font(normal(15.0)).desired_width(f32::INFINITY).margin(Margin::symmetric(14, 10)).background_color(Color32::from_black_alpha(60)));
                if !c.has_focus() && !c.lost_focus() {
                    c.request_focus();
                }
                let enter = c.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if opcao(ui, t, "", "Cancelar", vec2(156.0, 44.0), false).clicked() {
                        fica = false;
                    }
                    if opcao(ui, t, "", "Guardar", vec2(156.0, 44.0), true).clicked() || enter {
                        fica = false;
                        if !nome.trim().is_empty() {
                            self.fazer(Acao::NomeFaixa { id, nome: nome.trim().into() });
                        }
                    }
                });
            });
            if fica && !r.should_close() {
                self.batizar = Some((id, nome));
            }
        }
    }

    fn janela_exportar(&mut self, ctx: &Context, t: &Tema) {
        let r = crate::vidro::janela(ctx, t, "exportar-audio", 392.0, |ui| {
            ui.label(RichText::new("Exportar áudio").font(forte(18.0)));
            ui.add_space(4.0);
            let linha = |ui: &mut Ui, nome: &str, opcoes: Vec<(String, bool)>| {
                ui.label(RichText::new(nome).color(t.sub));
                let w = (ui.available_width() - 8.0 * (opcoes.len() - 1) as f32) / opcoes.len() as f32;
                let mut quem = None;
                ui.horizontal(|ui| {
                    for (i, (nome, sim)) in opcoes.iter().enumerate() {
                        if opcao(ui, t, "", nome, vec2(w, 40.0), *sim).clicked() {
                            quem = Some(i);
                        }
                    }
                });
                ui.add_space(4.0);
                quem
            };
            use FormatoSom::*;
            let formatos = [Mp3, M4a, Wav, Flac];
            if let Some(i) = linha(ui, "Formato", formatos.iter().map(|f| (f.extensao().to_uppercase(), *f == self.saida.formato)).collect()) {
                self.saida.formato = formatos[i];
                if !formatos[i].qualidades().contains(&self.saida.qualidade) {
                    self.saida.qualidade = formatos[i].qualidades()[1];
                }
            }
            let q = self.saida.formato.qualidades();
            if let Some(i) = linha(ui, "Qualidade", q.iter().map(|v| (if *v > 32 { format!("{v} kbps") } else { format!("{v} bits") }, *v == self.saida.qualidade)).collect()) {
                self.saida.qualidade = q[i];
            }
            let volumes = [("Como está", None, "O volume sai como você ouve aqui."), ("Podcast", Some(-16.0), "Podcast ajusta para −16 LUFS."), ("Streaming", Some(-14.0), "Streaming ajusta para −14 LUFS.")];
            if let Some(i) = linha(ui, "Volume final", volumes.iter().map(|v| (v.0.to_owned(), v.1 == self.saida.volume)).collect()) {
                self.saida.volume = volumes[i].1;
            }
            let d = self.mesa().duracao();
            let s = d / SEGUNDO;
            let frase = volumes.iter().find(|v| v.1 == self.saida.volume).map_or("", |v| v.2);
            ui.label(RichText::new(format!("{frase}\n{}:{:02}, cerca de {} MB", s / 60, s % 60, numero(self.saida.tamanho(d) as f32 / 1e6, 1))).color(t.sub));
            ui.add_space(10.0);
            let w = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                if opcao(ui, t, "", "Cancelar", vec2(w, 46.0), false).clicked() {
                    self.exportar = false;
                }
                if pilula(ui, "", "Salvar", forte(15.0), vec2(w, 46.0), t.destaque, t.sobre, t, None).clicked() {
                    let nome: String = self.nome.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '-' } else { c }).collect();
                    let e = self.saida.formato.extensao();
                    self.e.escolher_destino(PathBuf::from(format!("{}.{e}", nome.trim())), e);
                }
            });
        });
        if r.should_close() {
            self.exportar = false;
        }
    }
}

impl Drop for EditorAudio {
    fn drop(&mut self) {
        self.guardar();
        // nada foi aberto nem gravado: a pasta vazia não fica
        if !self.existe {
            let _ = std::fs::remove_dir_all(self.pasta.join(&self.id));
        }
    }
}

fn nivel(ui: &Ui, r: Rect, v: f32) {
    ui.painter().rect_filled(r, r.height() / 2.0, Color32::from_gray(0x2B));
    let v = v.clamp(0.0, 1.0);
    if v > 0.02 {
        let cor = if v > 0.97 { VERMELHO } else if v > 0.86 { AMARELO } else { Color32::from_rgb(0x3C, 0xC4, 0x8D) };
        ui.painter().rect_filled(r.with_max_x(r.left() + r.width() * v), r.height() / 2.0, cor);
    }
}

/// Um controle de efeito, andando de `passo` em `passo`. Devolve o valor, se mudou e se soltou.
pub fn controle(ui: &mut Ui, t: &Tema, nome: &str, c: &ControleSom, valor: f32) -> Option<(f32, bool, bool)> {
    let k = c.passo as f64;
    let mut v = valor as f64 / k;
    let (mudou, fim) = deslizante(ui, t, nome, &mut v, [c.min as f64 / k, c.max as f64 / k], c.padrao as f64 / k, texto(c, valor));
    (mudou || fim).then_some(((v * k) as f32, mudou, fim))
}

/// O cartão do início: a onda do projeto nas cores da primeira faixa.
pub fn capa(ui: &Ui, r: Rect, onda: &[[u8; 2]]) {
    let (fundo, cor) = CORES[0];
    ui.painter().rect_filled(r, 22.0, fundo);
    let n = ((r.width() - 28.0) / PASSO) as usize;
    let p = ui.painter_at(r);
    for i in 0..n {
        let v = onda.get(i * onda.len() / n.max(1)).copied().unwrap_or_default().map(|v| v as f32 / 255.0);
        barra(&p, pos2(r.left() + 14.0 + (i as f32 + 0.5) * PASSO, r.center().y), r.height() * 0.36, v, cor);
    }
}
