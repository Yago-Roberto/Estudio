//! O que o vídeo faz fora da tela: montar o filme, desenhar os quadros, tocar o som, tirar miniaturas, guardar e exportar.
use cinema::{Acervo, Progresso, Pronto, TAXA};
use eframe::egui::{ColorImage, Context};
use nucleo::filme::{Clipe, Filme, SEGUNDO, Som, Tipo};
use nucleo::{Ajustes, Filmes, Resultado};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Lado menor do filme na prévia; o quadro ainda é reduzido para o tamanho da tela.
const PREVIA: u32 = 1080;

pub enum AvisoVideo {
    Quadro(ColorImage),
    Erro(String),
    Clipes(Vec<Clipe>, Vec<String>),
    Som(Box<Resultado<Som>>),
    Miniatura(String, i64, ColorImage),
    Onda(String, Vec<f32>),
    Escolhidos(Vec<PathBuf>, bool),
    Destino(Option<PathBuf>),
    Exportado(Resultado<PathBuf>),
    Guardado(Resultado<()>),
}

#[derive(Default)]
struct Mesa {
    /// Filme novo, ainda não montado.
    novo: Option<Filme>,
    pronto: Option<Arc<Pronto>>,
    duracao: i64,
    t: i64,
    escala: f32,
    sujo: bool,
    tocando: Option<Relogio>,
    fim: bool,
}

/// Quando começou a tocar e de que ponto do filme.
#[derive(Clone, Copy)]
struct Relogio {
    desde: Instant,
    de: i64,
    /// Muda a cada vez que o som precisa recomeçar.
    vez: u64,
}

impl Mesa {
    fn agora(&self) -> i64 {
        match self.tocando {
            Some(r) => (r.de + r.desde.elapsed().as_micros() as i64).min(self.duracao),
            None => self.t,
        }
    }
}

struct Comum {
    mesa: Mutex<Mesa>,
    mudou: Condvar,
}

impl Comum {
    fn mesa(&self) -> MutexGuard<'_, Mesa> {
        self.mesa.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Extra {
    Miniatura(Clipe, i64),
    Onda(String),
}

struct Guardar {
    id: String,
    nome: String,
    filme: Filme,
}

pub struct Tocador {
    ctx: Context,
    comum: Arc<Comum>,
    acervo: Arc<Acervo>,
    avisos: Sender<AvisoVideo>,
    pub recebe: Receiver<AvisoVideo>,
    extras: Sender<Extra>,
    gravar: Option<Sender<Guardar>>,
    gravador: Option<JoinHandle<()>>,
    vez: u64,
    pub progresso: Option<Arc<Progresso>>,
}

fn cor(q: (usize, usize, Vec<u8>)) -> ColorImage {
    ColorImage::from_rgba_premultiplied([q.0, q.1], &q.2)
}

impl Tocador {
    pub fn novo(ctx: &Context, pasta: PathBuf) -> Tocador {
        let (avisos, recebe) = channel();
        let acervo = Arc::new(Acervo::default());
        let comum = Arc::new(Comum { mesa: Mutex::default(), mudou: Condvar::new() });

        let (c, a, ac, cx) = (comum.clone(), avisos.clone(), acervo.clone(), ctx.clone());
        std::thread::spawn(move || imagem(&c, &a, &ac, &cx));
        let c = comum.clone();
        std::thread::spawn(move || som(&c));

        let (extras, fila) = channel::<Extra>();
        let (a, ac, cx) = (avisos.clone(), acervo.clone(), ctx.clone());
        std::thread::spawn(move || {
            for e in fila {
                let aviso = match e {
                    Extra::Miniatura(c, em) => ac.miniatura(&c, em, 90).ok().map(|m| AvisoVideo::Miniatura(chave(&c), em, cor((m.0 as usize, m.1 as usize, m.2)))),
                    Extra::Onda(o) => ac.onda(&o, 20).ok().map(|v| AvisoVideo::Onda(o, v)),
                };
                if let Some(x) = aviso {
                    if a.send(x).is_err() {
                        return;
                    }
                    cx.request_repaint();
                }
            }
        });

        let (gravar, fila) = channel::<Guardar>();
        let (a, ac, cx) = (avisos.clone(), acervo.clone(), ctx.clone());
        let gravador = std::thread::spawn(move || {
            let filmes = Filmes::em(pasta);
            for g in fila {
                let capa = capa(&ac, &g.filme);
                let _ = a.send(AvisoVideo::Guardado(filmes.guardar(&g.id, &g.nome, &g.filme, capa.as_deref())));
                cx.request_repaint();
            }
        });
        Tocador { ctx: ctx.clone(), comum, acervo, avisos, recebe, extras, gravar: Some(gravar), gravador: Some(gravador), vez: 0, progresso: None }
    }

    fn fora(&self, f: impl FnOnce() -> AvisoVideo + Send + 'static) {
        let (a, c) = (self.avisos.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = a.send(f());
            c.request_repaint();
        });
    }

    /// O filme mudou: monta de novo e, se está tocando, segue do mesmo ponto.
    pub fn filme(&mut self, f: &Filme) {
        self.vez += 1;
        let mut m = self.comum.mesa();
        let t = m.agora();
        m.duracao = f.duracao();
        m.novo = Some(f.clone());
        m.t = t.min(m.duracao);
        if m.tocando.is_some() {
            m.tocando = Some(Relogio { desde: Instant::now(), de: m.t, vez: self.vez });
        }
        self.comum.mudou.notify_all();
    }

    pub fn ir(&mut self, t: i64) {
        self.vez += 1;
        let mut m = self.comum.mesa();
        m.t = t.clamp(0, m.duracao);
        m.sujo = true;
        if m.tocando.is_some() {
            m.tocando = Some(Relogio { desde: Instant::now(), de: m.t, vez: self.vez });
        }
        self.comum.mudou.notify_all();
    }

    pub fn escala(&self, e: f32) {
        let mut m = self.comum.mesa();
        if (m.escala - e).abs() > 0.01 {
            m.escala = e;
            m.sujo = true;
            self.comum.mudou.notify_all();
        }
    }

    pub fn tocar(&mut self, sim: bool) {
        self.vez += 1;
        let mut m = self.comum.mesa();
        m.t = m.agora();
        if sim && m.t >= m.duracao {
            m.t = 0;
        }
        m.tocando = (sim && m.duracao > 0).then(|| Relogio { desde: Instant::now(), de: m.t, vez: self.vez });
        m.sujo = true;
        self.comum.mudou.notify_all();
    }

    /// Onde o filme está, e se está tocando.
    pub fn onde(&mut self) -> (i64, bool) {
        let (t, tocando, acabou) = {
            let m = self.comum.mesa();
            (m.agora(), m.tocando.is_some(), m.agora() >= m.duracao)
        };
        if tocando && acabou {
            self.tocar(false);
            return (t, false);
        }
        (t, tocando)
    }

    pub fn examinar(&self, arquivos: Vec<PathBuf>) {
        let ac = self.acervo.clone();
        self.fora(move || {
            let (mut bons, mut erros) = (Vec::new(), Vec::new());
            for a in arquivos {
                let a = std::path::absolute(&a).unwrap_or(a);
                match ac.examinar(&a.to_string_lossy()) {
                    Ok(c) => bons.push(c),
                    Err(e) => erros.push(e),
                }
            }
            AvisoVideo::Clipes(bons, erros)
        });
    }

    pub fn examinar_som(&self, a: PathBuf) {
        let ac = self.acervo.clone();
        self.fora(move || {
            let a = std::path::absolute(&a).unwrap_or(a);
            AvisoVideo::Som(Box::new(ac.examinar_som(&a.to_string_lossy())))
        });
    }

    pub fn miniatura(&self, c: &Clipe, em: i64) {
        // sem a cor: mexer num controle não refaz a tira inteira
        let limpo = Clipe { cor: Ajustes::default(), ..c.clone() };
        let _ = self.extras.send(Extra::Miniatura(limpo, em));
    }

    pub fn onda(&self, origem: &str) {
        let _ = self.extras.send(Extra::Onda(origem.into()));
    }

    pub fn escolher(&self, som: bool) {
        self.fora(move || AvisoVideo::Escolhidos(janela_abrir(som), som));
    }

    pub fn escolher_destino(&self, sugestao: PathBuf) {
        self.fora(move || AvisoVideo::Destino(janela_salvar(sugestao, "Salvar vídeo", "mp4")));
    }

    pub fn guardar(&self, id: &str, nome: &str, filme: &Filme) {
        if let Some(g) = &self.gravar {
            let _ = g.send(Guardar { id: id.into(), nome: nome.into(), filme: filme.clone() });
        }
    }

    pub fn exportar(&mut self, filme: Filme, menor: u32, destino: PathBuf) {
        self.tocar(false);
        let p = Arc::new(Progresso::default());
        self.progresso = Some(p.clone());
        let ac = self.acervo.clone();
        self.fora(move || AvisoVideo::Exportado(ac.montar(&filme, menor).and_then(|f| f.exportar(&destino, &p)).map(|_| destino)));
    }

    /// Para as linhas de execução e espera o projeto ser gravado.
    pub fn terminar(&mut self) {
        if let Some(p) = &self.progresso {
            p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.comum.mesa().fim = true;
        self.comum.mudou.notify_all();
        self.gravar = None;
        if let Some(g) = self.gravador.take() {
            let _ = g.join();
        }
    }
}

impl Drop for Tocador {
    fn drop(&mut self) {
        self.terminar();
    }
}

fn capa(ac: &Acervo, f: &Filme) -> Option<Vec<u8>> {
    let p = ac.montar(f, 360).ok()?;
    // o primeiro quadro pode ser preto; um pouco adiante quase nunca é
    let (w, h, px) = p.quadro((f.duracao() / 10).min(SEGUNDO), 1.0);
    let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut saida = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut saida, 85).encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).ok()?;
    Some(saida)
}

fn imagem(c: &Comum, avisos: &Sender<AvisoVideo>, acervo: &Acervo, ctx: &Context) {
    loop {
        let mut m = c.mesa();
        while !m.fim && m.novo.is_none() && !m.sujo && m.tocando.is_none() {
            m = c.mudou.wait(m).unwrap_or_else(PoisonError::into_inner);
        }
        if m.fim {
            return;
        }
        if let Some(f) = m.novo.take() {
            drop(m);
            let r = if f.clipes.is_empty() && f.textos.is_empty() && f.sons.is_empty() { None } else { Some(acervo.montar(&f, PREVIA)) };
            let mut m = c.mesa();
            match r {
                Some(Ok(p)) => m.pronto = Some(Arc::new(p)),
                Some(Err(e)) => {
                    m.pronto = None;
                    let _ = avisos.send(AvisoVideo::Erro(e));
                    ctx.request_repaint();
                }
                None => m.pronto = None,
            }
            m.sujo = true;
            continue;
        }
        m.sujo = false;
        let tocando = m.tocando.is_some();
        // no último instante a tela mostra o último quadro, não o vazio depois dele
        let t = m.agora().min((m.duracao - SEGUNDO / 60).max(0));
        let escala = if tocando { m.escala.min(0.5) } else { m.escala };
        let p = m.pronto.clone();
        drop(m);
        let Some(p) = p else {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        };
        let antes = Instant::now();
        let q = p.quadro(t, escala.clamp(0.1, 1.0));
        if avisos.send(AvisoVideo::Quadro(cor(q))).is_err() {
            return;
        }
        ctx.request_repaint();
        if tocando {
            // não desenha o mesmo quadro duas vezes
            std::thread::sleep(Duration::from_millis(16).saturating_sub(antes.elapsed()));
        }
    }
}

/// O som na placa: blocos já misturados, adiantados um pouco.
fn som(c: &Comum) {
    let fila: Arc<Mutex<VecDeque<f32>>> = Arc::default();
    let mut saida: Option<Saida> = None;
    let mut feito: Option<(u64, i64)> = None;
    loop {
        let (rel, pronto) = {
            let mut m = c.mesa();
            while !m.fim && m.tocando.is_none() {
                fila.lock().unwrap_or_else(PoisonError::into_inner).clear();
                saida = None;
                feito = None;
                m = c.mudou.wait(m).unwrap_or_else(PoisonError::into_inner);
            }
            if m.fim {
                return;
            }
            (m.tocando, if m.novo.is_some() { None } else { m.pronto.clone() })
        };
        let (Some(rel), Some(p)) = (rel, pronto) else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        if saida.is_none() {
            saida = Saida::abrir(&fila);
            if saida.is_none() {
                // sem placa de som o vídeo toca mudo
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
        }
        let amostra = |us: i64| (us as i128 * TAXA as i128 / SEGUNDO as i128) as i64;
        let agora = amostra(rel.de + rel.desde.elapsed().as_micros() as i64);
        if feito.is_none_or(|f| f.0 != rel.vez) {
            fila.lock().unwrap_or_else(PoisonError::into_inner).clear();
            feito = Some((rel.vez, agora));
        }
        let proxima = feito.map_or(agora, |f| f.1);
        if proxima - agora > TAXA as i64 / 4 {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        // atrasou: pula o que já devia ter tocado
        let inicio = if proxima < agora { agora } else { proxima };
        let bloco = p.som(inicio, 2048);
        fila.lock().unwrap_or_else(PoisonError::into_inner).extend(bloco);
        feito = Some((rel.vez, inicio + 2048));
    }
}

#[cfg(windows)]
pub(crate) struct Saida(#[allow(dead_code)] cpal::Stream);

#[cfg(windows)]
impl Saida {
    pub(crate) fn abrir(fila: &Arc<Mutex<VecDeque<f32>>>) -> Option<Saida> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let placa = cpal::default_host().default_output_device()?;
        let cfg: cpal::StreamConfig = placa.default_output_config().ok()?.into();
        let (canais, fila) = (cfg.channels.max(1) as usize, fila.clone());
        #[allow(clippy::unnecessary_cast)]
        let passo = TAXA as f64 / (cfg.sample_rate as u32) as f64;
        let mut pos = 1.0f64;
        let (mut a, mut b) = ([0f32; 2], [0f32; 2]);
        let toca = move |s: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut f = fila.lock().unwrap_or_else(PoisonError::into_inner);
            for q in s.chunks_mut(canais) {
                while pos >= 1.0 {
                    a = b;
                    b = [f.pop_front().unwrap_or(0.0), f.pop_front().unwrap_or(0.0)];
                    pos -= 1.0;
                }
                let v = [0, 1].map(|k| a[k] + (b[k] - a[k]) * pos as f32);
                for (i, x) in q.iter_mut().enumerate() {
                    *x = if canais == 1 { (v[0] + v[1]) / 2.0 } else { v.get(i).copied().unwrap_or(0.0) };
                }
                pos += passo;
            }
        };
        let s = placa.build_output_stream(&cfg, toca, |_| {}, None).ok()?;
        s.play().ok()?;
        Some(Saida(s))
    }
}

// Fora do Windows o app só roda para teste, sem som.
#[cfg(not(windows))]
pub(crate) struct Saida;

#[cfg(not(windows))]
impl Saida {
    pub(crate) fn abrir(_: &Arc<Mutex<VecDeque<f32>>>) -> Option<Saida> {
        None
    }
}

pub const VIDEOS: &[&str] = &["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "3gp"];
#[cfg(windows)]
const FOTOS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp", "tif", "tiff", "bmp", "dng", "arw", "cr2", "cr3", "nef", "raf", "rw2", "orf"];
pub const SONS: &[&str] = &["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff"];

pub fn extensao(p: &std::path::Path, lista: &[&str]) -> bool {
    p.extension().is_some_and(|e| lista.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

#[cfg(windows)]
pub(crate) fn janela_abrir(som: bool) -> Vec<PathBuf> {
    let d = rfd::FileDialog::new();
    if som {
        let todos: Vec<&str> = SONS.iter().chain(VIDEOS).copied().collect();
        return d.set_title("Escolher som").add_filter("Sons", &todos).pick_files().unwrap_or_default();
    }
    let todos: Vec<&str> = VIDEOS.iter().chain(FOTOS).copied().collect();
    d.set_title("Escolher vídeos e fotos").add_filter("Vídeos e fotos", &todos).pick_files().unwrap_or_default()
}

#[cfg(windows)]
pub(crate) fn janela_salvar(sugestao: PathBuf, titulo: &str, extensao: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(titulo).add_filter(extensao.to_uppercase(), &[extensao]);
    if let Some(p) = sugestao.parent() {
        d = d.set_directory(p);
    }
    if let Some(n) = sugestao.file_name() {
        d = d.set_file_name(n.to_string_lossy());
    }
    d.save_file()
}

#[cfg(not(windows))]
pub(crate) fn janela_abrir(som: bool) -> Vec<PathBuf> {
    std::env::var_os(if som { "ESTUDIO_SOM" } else { "ESTUDIO_VIDEOS" }).map(|v| std::env::split_paths(&v).collect()).unwrap_or_default()
}

#[cfg(not(windows))]
pub(crate) fn janela_salvar(sugestao: PathBuf, _: &str, _: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("ESTUDIO_SALVAR")?).join(sugestao.file_name()?))
}

/// O intervalo entre miniaturas no arquivo: uma foto só precisa de uma.
pub fn passo_miniatura(c: &Clipe, largura: f32, px_por_segundo: f32) -> i64 {
    if c.tipo == Tipo::Foto {
        return i64::MAX;
    }
    let s = largura as f64 / px_por_segundo as f64 * c.velocidade;
    // potências de dois: mudar pouco o zoom reaproveita o que já foi tirado
    ((2f64.powf(s.log2().round()) * SEGUNDO as f64) as i64).max(SEGUNDO / 4)
}

/// As miniaturas são guardadas por arquivo e giro.
pub fn chave(c: &Clipe) -> String {
    format!("{}|{}", c.giro % 4, c.origem)
}
