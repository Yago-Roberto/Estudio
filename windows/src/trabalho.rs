//! O que demora roda fora da tela: abrir, desenhar a prévia, exportar e guardar o projeto.
use eframe::egui::{ColorImage, Context};
use nucleo::{Ajustes, Comando, Formato, Foto, LOOKS, Marca, Presets, Previa, Projetos, Resultado, SegMask, Sessao, Vista, escopo_da_foto};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

/// Lado maior da cópia usada na tela.
pub const LADO: usize = 2560;

pub struct Pedido {
    pub n: u64,
    pub foto: Arc<Foto>,
    pub ajustes: Ajustes,
    pub vista: Vista,
    pub tam: [usize; 2],
    pub rascunho: bool,
    pub marca: Option<Marca>,
    /// Histograma, ou forma de onda quando verdadeiro.
    pub escopo: Option<bool>,
}

pub struct Pronta {
    pub n: u64,
    pub foto: Arc<Foto>,
    pub vista: Vista,
    pub imagem: ColorImage,
    pub histograma: [Vec<u32>; 3],
    pub escopo: Option<ColorImage>,
}

pub enum Aviso {
    Aberta { origem: String, foto: Resultado<Box<Foto>>, ajustes: Ajustes },
    Previa(Pronta),
    Looks(Arc<Foto>, Vec<ColorImage>),
    /// O que a procura achou para o pedido.
    Achado(Arc<Foto>, Comando, Resultado<Option<SegMask>>),
    Preset(Arc<Foto>, Resultado<Ajustes>),
    Presets(Arc<Foto>, Vec<(String, ColorImage)>),
    Exportada(Resultado<PathBuf>),
    Escolhida(Option<PathBuf>),
    Destino(Option<PathBuf>),
    Guardado(Resultado<()>),
}

enum Tarefa {
    Guardar { origem: String, nome: String, foto: Arc<Foto>, ajustes: Ajustes },
    Tirar(String),
}

/// Só o pedido mais novo interessa: o que ficou para trás enquanto o anterior era feito é esquecido.
#[derive(Default)]
struct Vaga {
    pedido: Mutex<Option<Pedido>>,
    chegou: Condvar,
}

pub struct Oficina {
    ctx: Context,
    pasta: PathBuf,
    avisos: Sender<Aviso>,
    pub recebe: Receiver<Aviso>,
    vaga: Arc<Vaga>,
    gravar: Option<Sender<Tarefa>>,
    gravador: Option<JoinHandle<()>>,
}

pub fn imagem(p: &Previa) -> ColorImage {
    ColorImage::from_rgba_premultiplied([p.largura, p.altura], p.pixels.as_flattened())
}

/// Com transparência de verdade.
fn imagem_solta(p: &Previa) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([p.largura, p.altura], p.pixels.as_flattened())
}

impl Oficina {
    pub fn nova(ctx: &Context, pasta: PathBuf) -> Oficina {
        let guardada = pasta.clone();
        let (avisos, recebe) = channel();
        let vaga = Arc::new(Vaga::default());
        let (v, a, c) = (vaga.clone(), avisos.clone(), ctx.clone());
        std::thread::spawn(move || {
            loop {
                let mut g = v.pedido.lock().unwrap_or_else(PoisonError::into_inner);
                let p = loop {
                    match g.take() {
                        Some(p) => break p,
                        None => g = v.chegou.wait(g).unwrap_or_else(PoisonError::into_inner),
                    }
                };
                drop(g);
                let r = p.foto.previa_com(&p.ajustes, p.vista, p.tam[0], p.tam[1], p.rascunho, p.marca);
                let escopo = p.escopo.map(|onda| imagem_solta(&escopo_da_foto(&p.foto, &p.ajustes, &r, p.vista, onda)));
                let imagem = imagem(&r);
                let pronta = Pronta { n: p.n, foto: p.foto, vista: p.vista, imagem, histograma: r.histograma, escopo };
                if a.send(Aviso::Previa(pronta)).is_err() {
                    return;
                }
                c.request_repaint();
            }
        });
        let (gravar, tarefas) = channel::<Tarefa>();
        let (a, c) = (avisos.clone(), ctx.clone());
        let gravador = std::thread::spawn(move || {
            let projetos = Projetos::em(pasta);
            for t in tarefas {
                let r = match t {
                    Tarefa::Guardar { origem, nome, foto, ajustes } => projetos.guardar(&origem, &nome, &foto, &ajustes),
                    Tarefa::Tirar(origem) => projetos.tirar(&origem),
                };
                let _ = a.send(Aviso::Guardado(r));
                c.request_repaint();
            }
        });
        Oficina { ctx: ctx.clone(), pasta: guardada, avisos, recebe, vaga, gravar: Some(gravar), gravador: Some(gravador) }
    }

    fn fora(&self, f: impl FnOnce() -> Aviso + Send + 'static) {
        let (a, c) = (self.avisos.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = a.send(f());
            c.request_repaint();
        });
    }

    pub fn desenhar(&self, p: Pedido) {
        *self.vaga.pedido.lock().unwrap_or_else(PoisonError::into_inner) = Some(p);
        self.vaga.chegou.notify_one();
    }

    pub fn abrir(&self, caminho: PathBuf, ajustes: Ajustes) {
        self.fora(move || {
            let foto = std::fs::read(&caminho).map_err(|_| "Não achei essa foto. Ela foi movida ou apagada?".to_owned()).and_then(|b| Foto::abrir(b, LADO)).map(Box::new);
            Aviso::Aberta { origem: caminho.to_string_lossy().into_owned(), foto, ajustes }
        });
    }

    pub fn looks(&self, foto: Arc<Foto>, ajustes: Ajustes) {
        self.fora(move || {
            let m = (0..LOOKS.len()).map(|look| imagem(&foto.miniatura(&Ajustes { look, ..ajustes.clone() }, 180))).collect();
            Aviso::Looks(foto, m)
        });
    }

    pub fn procurar(&self, foto: Arc<Foto>, a: Ajustes, c: Comando) {
        self.fora(move || {
            let r = Sessao::procurar(&foto, &a, &c);
            Aviso::Achado(foto, c, r)
        });
    }

    pub fn lista_presets(&self) -> Presets {
        Presets::em(self.pasta.clone())
    }

    /// Cada preset vestido nesta foto.
    pub fn presets(&self, foto: Arc<Foto>, a: Ajustes) {
        let l = self.lista_presets();
        self.fora(move || {
            let m = l.lista().into_iter().map(|p| (p.nome, imagem(&foto.miniatura(&Ajustes { giro: a.giro, espelho: a.espelho, corte: a.corte, ..p.ajustes }, 180)))).collect();
            Aviso::Presets(foto, m)
        });
    }

    pub fn usar_preset(&self, foto: Arc<Foto>, nome: String) {
        let l = self.lista_presets();
        self.fora(move || {
            let r = l.lista().into_iter().find(|p| p.nome == nome).map(|p| Sessao::preparar_preset(&foto, p.ajustes)).ok_or_else(|| "Esse preset não existe mais".into());
            Aviso::Preset(foto, r)
        });
    }

    pub fn exportar(&self, foto: Arc<Foto>, a: Ajustes, formato: Formato, qualidade: u8, lado: usize, destino: PathBuf) {
        self.fora(move || {
            let r = foto.exportar(&a, formato, qualidade, lado).and_then(|b| std::fs::write(&destino, b).map_err(|e| format!("Não deu para salvar: {e}")));
            Aviso::Exportada(r.map(|_| destino))
        });
    }

    pub fn escolher(&self) {
        self.fora(|| Aviso::Escolhida(janela_abrir()));
    }

    pub fn escolher_destino(&self, sugestao: PathBuf, formato: Formato) {
        self.fora(move || Aviso::Destino(janela_salvar(sugestao, formato)));
    }

    pub fn guardar(&self, origem: String, nome: String, foto: Arc<Foto>, ajustes: Ajustes) {
        if let Some(g) = &self.gravar {
            let _ = g.send(Tarefa::Guardar { origem, nome, foto, ajustes });
        }
    }

    pub fn tirar(&self, origem: String) {
        if let Some(g) = &self.gravar {
            let _ = g.send(Tarefa::Tirar(origem));
        }
    }

    /// Espera o que falta gravar antes de o app fechar.
    pub fn terminar(&mut self) {
        self.gravar = None;
        if let Some(g) = self.gravador.take() {
            let _ = g.join();
        }
    }
}

#[cfg(windows)]
fn janela_abrir() -> Option<PathBuf> {
    let todas = ["jpg", "jpeg", "png", "heic", "heif", "webp", "tif", "tiff", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "pef", "srw"];
    rfd::FileDialog::new().set_title("Escolher foto").add_filter("Fotos", &todas).pick_file()
}

#[cfg(windows)]
fn janela_salvar(sugestao: PathBuf, formato: Formato) -> Option<PathBuf> {
    let (nome, ext) = if formato == Formato::Png { ("PNG", "png") } else { ("JPEG", "jpg") };
    let mut d = rfd::FileDialog::new().set_title("Salvar foto").add_filter(nome, &[ext]);
    if let Some(p) = sugestao.parent() {
        d = d.set_directory(p);
    }
    if let Some(n) = sugestao.file_name() {
        d = d.set_file_name(n.to_string_lossy());
    }
    d.save_file()
}

// Fora do Windows o app só roda para teste: sem janela do sistema, vale o que a variável disser.
#[cfg(not(windows))]
fn janela_abrir() -> Option<PathBuf> {
    std::env::var_os("ESTUDIO_ABRIR").map(PathBuf::from)
}

#[cfg(not(windows))]
fn janela_salvar(sugestao: PathBuf, _: Formato) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("ESTUDIO_SALVAR")?).join(sugestao.file_name()?))
}

pub fn imagem_de_arquivo(p: &std::path::Path) -> Option<ColorImage> {
    let i = image::load_from_memory(&std::fs::read(p).ok()?).ok()?.to_rgb8();
    Some(ColorImage::from_rgb([i.width() as usize, i.height() as usize], &i))
}
