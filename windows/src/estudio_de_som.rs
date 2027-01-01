//! O que o áudio faz fora da tela: tocar, gravar do microfone, importar, guardar e exportar.
use crate::tocador::{Saida, janela_abrir, janela_salvar};
use eframe::egui::Context;
use som::{Aberta, Exportar, Gravacao, Mesas, Mistura, Novo, Resultado, TAXA};
use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub enum AvisoAudio {
    Importados(Vec<Novo>, Vec<String>, Option<(i64, i64)>),
    Escolhidos(Vec<PathBuf>),
    Destino(Option<PathBuf>),
    /// A edição demorada acabou.
    Feito(Resultado<()>),
    Exportado(Resultado<PathBuf>),
    /// O som pronto para voltar ao vídeo, com a duração.
    Entregue(Resultado<(PathBuf, i64)>),
    Gravado(Resultado<Novo>),
    Guardado(Resultado<()>),
}

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Toca {
    tocando: bool,
    t: i64,
    /// Pular para `t`.
    pulo: bool,
    volta: Option<(i64, i64)>,
    sem: Option<u64>,
    picos: [f32; 2],
    fim: bool,
}

struct Comum {
    toca: Mutex<Toca>,
    mudou: Condvar,
}

pub struct EstudioDeSom {
    ctx: Context,
    pub aberta: Arc<Aberta>,
    comum: Arc<Comum>,
    avisos: Sender<AvisoAudio>,
    pub recebe: Receiver<AvisoAudio>,
    gravar: Option<Sender<(String, String)>>,
    gravador: Option<JoinHandle<()>>,
    pub microfone: Option<Microfone>,
}

impl EstudioDeSom {
    pub fn novo(ctx: &Context, mesas: &Path, id: &str) -> Resultado<EstudioDeSom> {
        let aberta = Arc::new(Aberta::abrir(&Mesas::em(mesas).pasta(id)?)?);
        let (avisos, recebe) = channel();
        let comum = Arc::new(Comum { toca: Mutex::default(), mudou: Condvar::new() });
        let (c, a, cx) = (comum.clone(), aberta.clone(), ctx.clone());
        std::thread::spawn(move || tocar(&c, &a, &cx));

        let (gravar, fila) = channel::<(String, String)>();
        let (a, av, cx, mesas) = (aberta.clone(), avisos.clone(), ctx.clone(), Mesas::em(mesas));
        let gravador = std::thread::spawn(move || {
            while let Ok(mut g) = fila.recv() {
                // só a última versão interessa
                while let Ok(n) = fila.try_recv() {
                    g = n;
                }
                let _ = av.send(AvisoAudio::Guardado(mesas.guardar(&g.0, &g.1, &a)));
                cx.request_repaint();
            }
        });
        Ok(EstudioDeSom { ctx: ctx.clone(), aberta, comum, avisos, recebe, gravar: Some(gravar), gravador: Some(gravador), microfone: None })
    }

    fn fora(&self, f: impl FnOnce(&Aberta) -> AvisoAudio + Send + 'static) {
        let (a, av, c) = (self.aberta.clone(), self.avisos.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = av.send(f(&a));
            c.request_repaint();
        });
    }

    pub fn tocar(&self, sim: bool) {
        let mut t = trava(&self.comum.toca);
        if t.tocando != sim {
            t.tocando = sim;
            t.picos = [0.0; 2];
            self.comum.mudou.notify_all();
        }
    }

    pub fn ir(&self, para: i64) {
        let mut t = trava(&self.comum.toca);
        t.t = para.clamp(0, self.aberta.mesa().duracao());
        t.pulo = true;
    }

    /// O ponto da agulha, se está tocando e o volume de cada lado.
    pub fn onde(&self) -> (i64, bool, [f32; 2]) {
        let t = trava(&self.comum.toca);
        (t.t, t.tocando, t.picos)
    }

    pub fn modo(&self, volta: Option<(i64, i64)>, sem: Option<u64>) {
        let mut t = trava(&self.comum.toca);
        (t.volta, t.sem) = (volta, sem);
    }

    /// `parte`: do arquivo, só interessa entre estes dois pontos.
    pub fn importar(&self, arquivos: Vec<PathBuf>, parte: Option<(i64, i64)>) {
        self.fora(move |a| {
            let (mut bons, mut erros) = (Vec::new(), Vec::new());
            for c in arquivos {
                let nome = c.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let extensao = c.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                match File::open(&c).map_err(|e| format!("Não deu para abrir {nome}: {e}")).and_then(|f| a.importar(f, &nome, &extensao)) {
                    Ok(n) => bons.push(n),
                    Err(e) if e == "Cancelado" => break,
                    Err(e) => erros.push(format!("{nome}: {e}")),
                }
            }
            AvisoAudio::Importados(bons, erros, parte)
        });
    }

    pub fn escolher(&self) {
        self.fora(|_| AvisoAudio::Escolhidos(janela_abrir(true)));
    }

    pub fn escolher_destino(&self, sugestao: PathBuf, extensao: &'static str) {
        self.fora(move |_| AvisoAudio::Destino(janela_salvar(sugestao, "Salvar áudio", extensao)));
    }

    /// Uma edição que refaz sons, como a de velocidade.
    pub fn demorada(&self, x: som::Acao) {
        self.fora(move |a| AvisoAudio::Feito(a.preparar(&x).and_then(|_| a.fazer(&x)).map(|_| ())));
    }

    pub fn exportar(&self, x: Exportar, para: PathBuf) {
        self.fora(move |a| AvisoAudio::Exportado(a.exportar(&x, &para).map(|_| para)));
    }

    pub fn entregar(&self, para: Resultado<PathBuf>) {
        self.fora(move |a| AvisoAudio::Entregue(para.and_then(|p| a.entregar(&p).map(|t| (p, t)))));
    }

    pub fn guardar(&self, id: &str, nome: &str) {
        if let Some(g) = &self.gravar {
            let _ = g.send((id.into(), nome.into()));
        }
    }

    pub fn gravar(&mut self, nome: Option<String>) -> Resultado<()> {
        self.tocar(false);
        self.microfone = Some(Microfone::abrir(&self.aberta, nome, None).map_err(|f| f.0)?);
        Ok(())
    }

    /// Troca de microfone sem perder o que já foi gravado.
    pub fn usar_microfone(&mut self, nome: String) -> Resultado<()> {
        let Some(m) = self.microfone.take() else { return Ok(()) };
        let g = m.fechar();
        let antes = g.as_ref().map_or(0, |g| g.quadros);
        match Microfone::abrir(&self.aberta, Some(nome), g) {
            Ok(m) => self.microfone = Some(m),
            Err((e, g)) => {
                if let Some(g) = g.filter(|_| antes > 0) {
                    self.recolher(g);
                }
                return Err(e);
            }
        }
        Ok(())
    }

    pub fn terminar_gravacao(&mut self, ficar: bool) {
        let Some(g) = self.microfone.take().and_then(Microfone::fechar) else { return };
        if ficar { self.recolher(g) } else { g.descartar() }
    }

    fn recolher(&self, g: Gravacao) {
        self.fora(move |a| AvisoAudio::Gravado(g.terminar(&a.acervo, &a.progresso).map(|(fonte, total)| Novo { fonte, nome: "Gravação".into(), total })));
    }
}

impl Drop for EstudioDeSom {
    fn drop(&mut self) {
        // o que está sendo gravado fica no disco e é recuperado ao abrir o projeto
        self.microfone = None;
        self.aberta.cancelar();
        trava(&self.comum.toca).fim = true;
        self.comum.mudou.notify_all();
        self.gravar = None;
        if let Some(g) = self.gravador.take() {
            let _ = g.join();
        }
    }
}

/// Mistura e manda para a placa, um pouco adiantado. A agulha anda pelo que já saiu, não pelo que foi misturado.
fn tocar(c: &Comum, a: &Aberta, ctx: &Context) {
    const BLOCO: usize = 1024;
    loop {
        let de = {
            let mut t = trava(&c.toca);
            while !t.fim && !t.tocando {
                t = c.mudou.wait(t).unwrap_or_else(PoisonError::into_inner);
            }
            if t.fim {
                return;
            }
            t.pulo = false;
            t.t
        };
        let fila: Arc<Mutex<VecDeque<f32>>> = Arc::default();
        let saida = Saida::abrir(&fila);
        let mut mis = Mistura::nova(a.acervo.clone(), de, true);
        // onde cada bloco começou, para saber que ponto está saindo agora
        let mut blocos: VecDeque<(u64, i64, [f32; 2])> = VecDeque::new();
        let (mut posto, mut acabou) = (0u64, false);
        let mut relogio = Instant::now();
        loop {
            if saida.is_none() {
                // sem placa de som a agulha anda pelo relógio
                let n = (relogio.elapsed().as_secs_f64() * TAXA as f64) as usize;
                relogio += Duration::from_secs_f64(n as f64 / TAXA as f64);
                let mut f = trava(&fila);
                let n = (n * 2).min(f.len());
                f.drain(..n);
            }
            let saiu = posto - (trava(&fila).len() / 2) as u64;
            {
                let mut t = trava(&c.toca);
                if t.fim {
                    return;
                }
                if !t.tocando {
                    break;
                }
                if std::mem::take(&mut t.pulo) {
                    trava(&fila).clear();
                    blocos.clear();
                    acabou = false;
                    mis.ir(t.t);
                } else {
                    while blocos.len() > 1 && blocos[1].0 <= saiu {
                        blocos.pop_front();
                    }
                    if let Some(b) = blocos.front() {
                        t.t = b.1 + saiu.saturating_sub(b.0).min(BLOCO as u64) as i64;
                        t.picos = b.2;
                    }
                }
                (mis.volta, mis.sem) = (t.volta, t.sem);
                if acabou && saiu >= posto {
                    t.t = a.mesa().duracao();
                    t.tocando = false;
                    t.picos = [0.0; 2];
                    ctx.request_repaint();
                    break;
                }
            }
            if acabou || trava(&fila).len() / 2 > TAXA as usize / 10 {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            let mut b = vec![[0f32; 2]; BLOCO];
            let t = mis.t;
            let n = mis.bloco(&a.mesa(), &mut b);
            // a volta pode cair no meio do bloco; a agulha se acerta no próximo
            blocos.push_back((posto.max(saiu), t, mis.picos));
            trava(&fila).extend(b[..n].as_flattened());
            posto = saiu.max(posto) + n as u64;
            acabou = n < BLOCO;
        }
    }
}

// ---- microfone ----

/// Uma gravação em curso. O som chega por uma fila e vai para o disco fora da linha de execução da placa.
pub struct Microfone {
    pub nome: String,
    gravacao: Arc<Mutex<Option<Gravacao>>>,
    pausa: Arc<std::sync::atomic::AtomicBool>,
    erro: Arc<Mutex<Option<String>>>,
    entrada: Option<Entrada>,
    escrita: Option<JoinHandle<()>>,
}

type Falha = (String, Option<Gravacao>);

impl Microfone {
    /// `antes`: a gravação que continua, ao trocar de microfone.
    fn abrir(a: &Aberta, nome: Option<String>, antes: Option<Gravacao>) -> Result<Microfone, Falha> {
        let (manda, chega) = channel::<Vec<f32>>();
        let erro: Arc<Mutex<Option<String>>> = Arc::default();
        let (entrada, nome, taxa, canais) = match Entrada::abrir(nome, manda, erro.clone()) {
            Ok(e) => e,
            Err(e) => return Err((e, antes)),
        };
        // a gravação guarda uma taxa só: o microfone novo entra na dela
        let g = match antes {
            Some(g) => g,
            None => Gravacao::nova(&a.acervo, taxa).map_err(|e| (e, None))?,
        };
        let para = g.taxa();
        let gravacao = Arc::new(Mutex::new(Some(g)));
        let pausa = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (gr, p, er) = (gravacao.clone(), pausa.clone(), erro.clone());
        let escrita = std::thread::spawn(move || {
            let mut resto = 0f64;
            for b in chega {
                if p.load(std::sync::atomic::Ordering::Relaxed) {
                    continue;
                }
                let b = if para == taxa { b } else { acertar(&b, canais, taxa as f64 / para as f64, &mut resto) };
                if let Some(g) = trava(&gr).as_mut()
                    && let Err(e) = g.por(&b, canais)
                {
                    *trava(&er) = Some(e);
                    return;
                }
            }
        });
        Ok(Microfone { nome, gravacao, pausa, erro, entrada: Some(entrada), escrita: Some(escrita) })
    }

    pub fn pausar(&self) {
        self.pausa.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn pausada(&self) -> bool {
        self.pausa.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Duração, nível desde a última leitura e os últimos `n` pontos da onda.
    pub fn estado(&self, n: usize) -> (i64, f32, Vec<[f32; 2]>) {
        let mut g = trava(&self.gravacao);
        g.as_mut().map_or((0, 0.0, Vec::new()), |g| (g.duracao(), std::mem::take(&mut g.nivel), g.onda[g.onda.len().saturating_sub(n)..].to_vec()))
    }

    pub fn erro(&self) -> Option<String> {
        trava(&self.erro).take()
    }

    fn fechar(mut self) -> Option<Gravacao> {
        self.soltar();
        trava(&self.gravacao).take()
    }

    fn soltar(&mut self) {
        // fechar a placa fecha a fila, e a escrita acaba o que chegou
        self.entrada = None;
        if let Some(e) = self.escrita.take() {
            let _ = e.join();
        }
    }
}

impl Drop for Microfone {
    fn drop(&mut self) {
        self.soltar();
    }
}

/// Muda a taxa em linha reta entre as amostras. Só é usado quando se troca de microfone no meio da gravação.
fn acertar(b: &[f32], canais: usize, passo: f64, resto: &mut f64) -> Vec<f32> {
    let n = b.len() / canais.max(1);
    let mut v = Vec::with_capacity((n as f64 / passo) as usize * canais + canais);
    while *resto < n as f64 {
        let (i, k) = (*resto as usize, resto.fract() as f32);
        let j = (i + 1).min(n - 1);
        v.extend((0..canais).map(|c| b[i * canais + c] * (1.0 - k) + b[j * canais + c] * k));
        *resto += passo;
    }
    *resto -= n as f64;
    v
}

#[cfg(windows)]
struct Entrada(#[allow(dead_code)] cpal::Stream);

#[cfg(windows)]
pub fn microfones() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    cpal::default_host().input_devices().map(|d| d.filter_map(|d| Some(d.description().ok()?.name().to_owned())).collect()).unwrap_or_default()
}

#[cfg(windows)]
impl Entrada {
    fn abrir(nome: Option<String>, manda: Sender<Vec<f32>>, erro: Arc<Mutex<Option<String>>>) -> Resultado<(Entrada, String, u32, usize)> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use cpal::{FromSample, Sample, SampleFormat, SizedSample};
        const SEM: &str = "Não achei um microfone. Confira se ele está ligado e se o Windows deixa apps usarem o microfone (Configurações, Privacidade, Microfone)";
        fn montar<T: SizedSample>(d: &cpal::Device, c: &cpal::StreamConfig, manda: Sender<Vec<f32>>, erro: Arc<Mutex<Option<String>>>) -> Result<cpal::Stream, cpal::BuildStreamError>
        where
            f32: FromSample<T>,
        {
            let chega = move |b: &[T], _: &cpal::InputCallbackInfo| {
                let _ = manda.send(b.iter().map(|v| f32::from_sample(*v)).collect());
            };
            d.build_input_stream(c, chega, move |_| *trava(&erro) = Some("O microfone foi desligado. O que já foi gravado está guardado".into()), None)
        }
        let h = cpal::default_host();
        let chama = |d: &cpal::Device| d.description().ok().map(|x| x.name().to_owned());
        let d = nome.and_then(|n| h.input_devices().ok()?.find(|d| chama(d).as_ref() == Some(&n))).or_else(|| h.default_input_device()).ok_or(SEM)?;
        let padrao = d.default_input_config().map_err(|_| SEM)?;
        let c: cpal::StreamConfig = padrao.config();
        let s = match padrao.sample_format() {
            SampleFormat::F32 => montar::<f32>(&d, &c, manda, erro),
            SampleFormat::I16 => montar::<i16>(&d, &c, manda, erro),
            SampleFormat::I32 => montar::<i32>(&d, &c, manda, erro),
            SampleFormat::U8 => montar::<u8>(&d, &c, manda, erro),
            f => return Err(format!("O Estúdio ainda não grava deste microfone ({f})")),
        }
        .map_err(|_| SEM)?;
        s.play().map_err(|_| SEM)?;
        Ok((Entrada(s), chama(&d).unwrap_or_else(|| "Microfone".into()), c.sample_rate, c.channels as usize))
    }
}

// Fora do Windows o app só roda para teste, com um microfone de mentira.
#[cfg(not(windows))]
struct Entrada(Arc<std::sync::atomic::AtomicBool>);

#[cfg(not(windows))]
pub fn microfones() -> Vec<String> {
    vec!["Microfone de teste".into(), "Outro microfone".into()]
}

#[cfg(not(windows))]
impl Entrada {
    fn abrir(nome: Option<String>, manda: Sender<Vec<f32>>, _: Arc<Mutex<Option<String>>>) -> Resultado<(Entrada, String, u32, usize)> {
        let nome = nome.unwrap_or_else(|| microfones().remove(0));
        // o segundo tem outra taxa, para testar a troca
        let taxa = if nome.starts_with("Outro") { 48_000 } else { 44_100 };
        let fim = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let f = fim.clone();
        std::thread::spawn(move || {
            let mut i = 0u64;
            while !f.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(10));
                let b = (0..taxa / 100)
                    .map(|_| {
                        i += 1;
                        let t = i as f32 / taxa as f32;
                        (t * 440.0 * std::f32::consts::TAU).sin() * 0.5 * (t * 3.0).sin().abs()
                    })
                    .collect();
                if manda.send(b).is_err() {
                    return;
                }
            }
        });
        Ok((Entrada(fim), nome, taxa, 1))
    }
}

#[cfg(not(windows))]
impl Drop for Entrada {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use som::{Acao, Alvo};

    fn espera(e: &EstudioDeSom) -> AvisoAudio {
        e.recebe.recv_timeout(Duration::from_secs(20)).expect("o aviso não chegou")
    }

    #[test]
    fn grava_toca_e_guarda() {
        let pasta = std::env::temp_dir().join(format!("estudio-som-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let mut e = EstudioDeSom::novo(&Context::default(), &pasta, "abc12345").unwrap();
        e.gravar(None).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        // troca de microfone no meio, para um de outra taxa
        e.usar_microfone("Outro microfone".into()).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        let m = e.microfone.as_ref().unwrap();
        assert!(m.estado(10).1 > 0.1);
        m.pausar();
        std::thread::sleep(Duration::from_millis(50));
        let antes = m.estado(10).0;
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(antes, m.estado(10).0);
        e.terminar_gravacao(true);
        let AvisoAudio::Gravado(Ok(n)) = espera(&e) else { panic!() };
        assert!((n.total - antes).abs() < 50, "{} {antes}", n.total);
        assert!((0.8..1.4).contains(&(n.total as f64 / TAXA as f64)), "{}", n.total);
        e.aberta.fazer(&Acao::Por { novos: vec![n.clone()], faixa: None, inicio: 0 }).unwrap();

        // toca até o fim pelo relógio e para sozinho
        let ini = Instant::now();
        e.tocar(true);
        std::thread::sleep(Duration::from_millis(300));
        let (t, tocando, p) = e.onde();
        assert!(tocando && t > TAXA as i64 / 10 && t < TAXA as i64 / 2, "{t}");
        assert!(p[0] > 0.0);
        while e.onde().1 {
            assert!(ini.elapsed().as_secs() < 5);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(e.onde().0, n.total);
        assert!((ini.elapsed().as_secs_f64() - n.total as f64 / TAXA as f64).abs() < 0.3);
        // repetindo, não passa do trecho
        e.modo(Some((4800, 14_400)), None);
        e.ir(4800);
        e.tocar(true);
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(10));
            assert!(e.onde().0 <= 14_400 + 1024, "{}", e.onde().0);
        }
        e.tocar(false);

        let id = e.aberta.mesa().faixas[0].id;
        e.demorada(Acao::Velocidade { ids: vec![e.aberta.mesa().faixas[0].pedacos[0].id], valor: 2.0 });
        assert!(matches!(espera(&e), AvisoAudio::Feito(Ok(()))));
        e.aberta.fazer(&Acao::PorEfeito { alvo: Alvo { faixa: Some(id), pedacos: vec![] }, tipo: som::TipoEfeito::Sala }).unwrap();
        e.entregar(Ok(pasta.join("volta.wav")));
        let AvisoAudio::Entregue(Ok((_, total))) = espera(&e) else { panic!() };
        assert!(total > n.total / 2 + TAXA as i64, "o reverb continua depois do fim: {total}");
        e.guardar("abc12345", "Teste");
        drop(e);
        assert_eq!(Mesas::em(&pasta).lista()[0].nome, "Teste");
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
