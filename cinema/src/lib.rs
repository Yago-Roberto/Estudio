//! Toca e exporta um [`Filme`] no Windows, com o motor do FilmCraft: abre os arquivos, monta a sequência,
//! desenha um quadro de cada vez, mistura o som e grava o MP4.
use filmcraft_export as saida;
use filmcraft_frame::{AudioBuffer, VideoFrame};
use filmcraft_geom::Vec2;
use filmcraft_media::{FrameRequest, MediaError, MediaInfo, MediaKind, MediaSource, SharedReader, SharedSource, VideoStreamInfo};
use filmcraft_project::{
    AudioChannels, EffectInstance, ItemId, ItemKind, Keyframe, Label, MediaClip, MediaRef, Param, ParamValue, Project, SequenceSettings, TimeInterpolation,
    TrackItem, TrackKind, graphic,
};
use filmcraft_render::{RenderOptions, SourceMap};
use filmcraft_time::{FrameRate, TICKS_PER_SECOND, Tick, TimeRange};
use nucleo::filme::{Clipe, Filme, SEGUNDO, Som, Tipo};
use nucleo::{Ajustes, Foto, Lut, Resultado, Vista};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

pub use saida::Progress as Progresso;

pub const TAXA: u32 = 48_000;
/// Lado maior das fotos dentro do filme: sobra para 1080p com zoom e chega bem em 4K.
const LADO_FOTO: usize = 3840;

/// Liga a decodificação e a gravação pela placa de vídeo, quando há. Chame uma vez ao abrir o app.
pub fn preparar() {
    filmcraft_platform::register();
}

fn tique(us: i64) -> Tick {
    Tick((us as i128 * TICKS_PER_SECOND as i128 / SEGUNDO as i128) as i64)
}

/// O quadro à vista em `t`. Um microssegundo de folga, porque o começo de um quadro raramente é um número inteiro deles.
fn quadro_em(taxa: FrameRate, t: i64) -> Tick {
    taxa.snap(tique(t.max(0) + 1))
}

/// Os arquivos já abertos, para não ler tudo de novo a cada edição.
#[derive(Default)]
pub struct Acervo {
    abertos: Mutex<HashMap<String, SharedSource>>,
    fotos: Mutex<HashMap<(String, String), SharedSource>>,
}

fn abrir_arquivo(origem: &str) -> Resultado<SharedSource> {
    let caminho = Path::new(origem);
    let nome = caminho.file_name().map_or_else(|| origem.to_string(), |n| n.to_string_lossy().into_owned());
    let leitor: SharedReader = Arc::new(filmcraft_media::reader::FileReader::open(caminho).map_err(|_| format!("Não achei “{nome}”. O arquivo foi movido ou apagado?"))?);
    filmcraft_media::reader::open_reader(&nome, leitor, &filmcraft_codecs::reader_openers(), &filmcraft_codecs::openers()).map_err(|e| format!("Não deu para abrir “{nome}”: {e}"))
}

fn e_foto(origem: &str) -> bool {
    let ext = Path::new(origem).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["jpg", "jpeg", "png", "webp", "heic", "heif", "tif", "tiff", "bmp", "dng", "arw", "cr2", "cr3", "nef", "raf", "rw2", "orf"].contains(&ext.as_str())
}

impl Acervo {
    fn fonte(&self, origem: &str) -> Resultado<SharedSource> {
        if let Some(s) = self.abertos.lock().unwrap_or_else(PoisonError::into_inner).get(origem) {
            return Ok(s.clone());
        }
        let s = abrir_arquivo(origem)?;
        self.abertos.lock().unwrap_or_else(PoisonError::into_inner).insert(origem.into(), s.clone());
        Ok(s)
    }

    fn foto(&self, origem: &str, a: &Ajustes) -> Resultado<SharedSource> {
        let chave = (origem.to_string(), format!("{a:?}"));
        if let Some(s) = self.fotos.lock().unwrap_or_else(PoisonError::into_inner).get(&chave) {
            return Ok(s.clone());
        }
        let bytes = std::fs::read(origem).map_err(|_| format!("Não achei “{origem}”. A foto foi movida ou apagada?"))?;
        let p = Foto::abrir(bytes, LADO_FOTO)?.previa(a, Vista::Editada, LADO_FOTO, LADO_FOTO, false);
        let s: SharedSource = Arc::new(Parada::nova(p.largura as u32, p.altura as u32, p.pixels.into_flattened()));
        let mut m = self.fotos.lock().unwrap_or_else(PoisonError::into_inner);
        // cada mudança na foto gera uma versão nova: fica só a última de cada uma
        m.retain(|k, _| k.0 != origem);
        m.insert(chave, s.clone());
        Ok(s)
    }

    /// Lê um vídeo ou uma foto para pôr na fila.
    pub fn examinar(&self, origem: &str) -> Resultado<Clipe> {
        let nome = Path::new(origem).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if e_foto(origem) {
            let bytes = std::fs::read(origem).map_err(|e| format!("Não deu para abrir “{nome}”: {e}"))?;
            let f = Foto::abrir(bytes, 256)?;
            return Ok(Clipe { tipo: Tipo::Foto, origem: origem.into(), nome, largura: f.largura as u32, altura: f.altura as u32, ..Default::default() });
        }
        let s = self.fonte(origem)?;
        let i = s.info();
        let v = i.video.as_ref().ok_or_else(|| format!("“{nome}” não tem imagem: use Adicionar som"))?;
        Ok(Clipe {
            tipo: Tipo::Video, origem: origem.into(), nome, total: (i.duration.seconds() * SEGUNDO as f64) as i64, largura: v.width, altura: v.height,
            quadros: v.frame_rate.as_f64(), tem_som: i.has_audio(), ..Default::default()
        })
    }

    pub fn examinar_som(&self, origem: &str) -> Resultado<Som> {
        let nome = Path::new(origem).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let s = self.fonte(origem)?;
        if !s.info().has_audio() {
            return Err(format!("“{nome}” não tem som"));
        }
        Ok(Som { origem: origem.into(), nome, total: (s.info().duration.seconds() * SEGUNDO as f64) as i64, ..Default::default() })
    }

    /// Um quadro pequeno do arquivo, para desenhar o clipe na linha do tempo.
    pub fn miniatura(&self, c: &Clipe, em: i64, altura: u32) -> Resultado<(u32, u32, Vec<u8>)> {
        let s = self.tratada(c)?;
        let (_, h) = s.info().video.as_ref().map_or((16, 9), |v| (v.width, v.height));
        let escala = (altura as f32 / h.max(1) as f32).min(1.0);
        let q = s.video_frame(FrameRequest { time: tique(em), scale: escala }).map_err(|e| e.to_string())?;
        Ok((q.width, q.height, q.to_rgba8()))
    }

    /// Volume máximo de cada trecho do som, de 0 a 1, `por_segundo` valores.
    pub fn onda(&self, origem: &str, por_segundo: u32) -> Resultado<Vec<f32>> {
        let s = self.fonte(origem)?;
        let taxa = 8000;
        let total = (s.info().duration.seconds() * taxa as f64) as i64;
        let passo = (taxa / por_segundo.clamp(1, 100)) as usize;
        let mut v = Vec::new();
        let mut i = 0;
        while i < total {
            let n = (total - i).min(taxa as i64 * 10) as usize;
            let a = s.audio(i, n, taxa).map_err(|e| e.to_string())?;
            for k in (0..n).step_by(passo) {
                v.push(a.channels.iter().flat_map(|c| c.iter().skip(k).take(passo)).fold(0f32, |m, x| m.max(x.abs())).min(1.0));
            }
            i += n as i64;
        }
        Ok(v)
    }

    fn tratada(&self, c: &Clipe) -> Resultado<SharedSource> {
        let (base, lut) = match c.tipo {
            Tipo::Foto => (self.foto(&c.origem, &c.cor)?, None),
            Tipo::Video => (self.fonte(&c.origem)?, Lut::nova(&c.cor, 33)),
        };
        if lut.is_none() && c.giro % 4 == 0 {
            return Ok(base);
        }
        Ok(Arc::new(Tratada::nova(base, lut, c.giro % 4)))
    }

    /// Monta a sequência do FilmCraft. `menor`: lado menor do quadro.
    pub fn montar(&self, f: &Filme, menor: u32) -> Resultado<Pronto> {
        let taxa = if f.quadros() == 60 { FrameRate::FPS_60 } else { FrameRate::FPS_30 };
        let (w, h) = f.tamanho(menor);
        let mut p = Project::new("filme");
        let mut mapa = SourceMap::default();
        let ajuste = SequenceSettings { width: w, height: h, frame_rate: taxa, sample_rate: TAXA, audio_master: AudioChannels::Stereo, ..Default::default() };
        let no_quadro = |us: i64| taxa.snap_nearest(tique(us));

        let mut video = Vec::new();
        let mut audio: Vec<Vec<TrackItem>> = vec![Vec::new()];
        let inicios = f.inicios();
        for (i, c) in f.clipes.iter().enumerate() {
            let fonte = self.tratada(c)?;
            let item = guardar(&mut p, &mut mapa, &c.nome, fonte.clone());
            let (ini, fim) = (no_quadro(inicios[i]), no_quadro(inicios[i + 1]));
            if fim <= ini {
                continue;
            }
            let trecho = TimeRange::new(tique(c.entrada), fim - ini);
            let mut v = p.make_track_item(item, TrackKind::Video, ini, trecho, taxa).ok_or("Não deu para montar o clipe")?;
            v.duration = fim - ini;
            v.speed = c.velocidade;
            v.time_interpolation = TimeInterpolation::FrameSampling;
            let (cw, ch) = fonte.info().video.as_ref().map_or((w, h), |v| (v.width, v.height));
            let (ew, eh) = (w as f64 / cw as f64, h as f64 / ch as f64);
            por(&mut v, "motion", "scale", ParamValue::Float(100.0 * if c.preencher { ew.max(eh) } else { ew.min(eh) }));
            let (sobe, desce) = f.escurece(i);
            if sobe > 0 || desce > 0 {
                let pontos = [(0, if sobe > 0 { 0.0 } else { 100.0 }), (sobe, 100.0), (c.duracao() - desce, 100.0), (c.duracao(), if desce > 0 { 0.0 } else { 100.0 })];
                animar(&mut v, "opacity", "opacity", &pontos, c.entrada, c.velocidade);
            }
            video.push(v);
            if c.tem_som && !c.mudo && c.volume > 0.0 {
                let mut a = p.make_track_item(item, TrackKind::Audio, ini, trecho, taxa).ok_or("Não deu para montar o som do clipe")?;
                a.duration = fim - ini;
                a.speed = c.velocidade;
                a.maintain_pitch = true;
                a.gain_db = db(c.volume / 100.0);
                audio[0].push(a);
            }
        }
        for s in &f.sons {
            if s.volume <= 0.0 {
                continue;
            }
            let item = guardar(&mut p, &mut mapa, &s.nome, self.fonte(&s.origem)?);
            let (ini, fim) = (no_quadro(s.inicio), no_quadro(s.fim()));
            if fim <= ini {
                continue;
            }
            let mut a = p.make_track_item(item, TrackKind::Audio, ini, TimeRange::new(tique(s.entrada), fim - ini), taxa).ok_or("Não deu para montar o som")?;
            a.duration = fim - ini;
            a.speed = s.velocidade;
            a.maintain_pitch = true;
            a.gain_db = db(s.volume / 100.0);
            if s.sobe > 0 || s.desce > 0 {
                let mut pontos = Vec::new();
                // reta no volume que se ouve; entre um ponto e outro o motor anda em decibéis
                const PASSOS: [f64; 9] = [0.0, 0.02, 0.05, 0.1, 0.2, 0.35, 0.5, 0.75, 1.0];
                if s.sobe > 0 {
                    pontos.extend(PASSOS.iter().map(|k| ((s.sobe as f64 * k) as i64, db(*k))));
                }
                if s.desce > 0 {
                    pontos.extend(PASSOS.iter().rev().map(|k| (s.duracao() - (s.desce as f64 * k) as i64, db(*k))));
                }
                animar(&mut a, "volume", "level", &pontos, s.entrada, s.velocidade);
            }
            // sons que se cruzam vão para faixas diferentes; a faixa 0 é a dos clipes
            match (1..audio.len()).find(|&n| audio[n].iter().all(|o| o.end() <= a.start || o.start >= a.end())) {
                Some(n) => audio[n].push(a),
                None => audio.push(vec![a]),
            }
        }

        let mut faixas = vec![video];
        if !f.textos.is_empty() {
            let tela = p.add_item("Textos", Label::Iris, ItemKind::Graphic { width: w, height: h, rate: taxa }, None);
            for t in f.textos.iter().filter(|t| !t.texto.trim().is_empty()) {
                // o texto já vale no quadro em que a agulha estava quando ele nasceu
                let (ini, fim) = (quadro_em(taxa, t.inicio), quadro_em(taxa, t.inicio + t.duracao));
                if fim <= ini {
                    continue;
                }
                let mut v = p.make_track_item(tela, TrackKind::Video, ini, TimeRange::new(Tick::ZERO, fim - ini), taxa).ok_or("Não deu para montar o texto")?;
                v.duration = fim - ini;
                v.effects.push(letreiro(t, w, h));
                graphic::ensure_layer_uids(&mut v.effects);
                match (1..faixas.len()).find(|&n| faixas[n].iter().all(|o| o.end() <= v.start || o.start >= v.end())) {
                    Some(n) => faixas[n].push(v),
                    None => faixas.push(vec![v]),
                }
            }
        }

        let seq = p.new_sequence("filme", ajuste, faixas.len(), audio.len(), None);
        let s = p.sequence_mut(seq).ok_or("Não deu para montar o filme")?;
        for (n, itens) in faixas.into_iter().enumerate() {
            s.video_tracks[n].items = itens;
            s.video_tracks[n].items.sort_by_key(|i| i.start);
        }
        for (n, itens) in audio.into_iter().enumerate() {
            s.audio_tracks[n].items = itens;
            s.audio_tracks[n].items.sort_by_key(|i| i.start);
        }
        Ok(Pronto { projeto: Arc::new(p), seq, mapa, largura: w, altura: h, taxa, fim: no_quadro(f.duracao()) })
    }
}

fn db(v: f64) -> f64 {
    if v <= 0.0001 { -80.0 } else { 20.0 * v.log10() }
}

fn guardar(p: &mut Project, mapa: &mut SourceMap, nome: &str, fonte: SharedSource) -> ItemId {
    let info = fonte.info().clone();
    let clip = MediaClip {
        media: MediaRef::File { path: nome.into() }, info, interpret: Default::default(), mark_in: None, mark_out: None, markers: vec![], offline: false,
        proxy: None, proxy_made_from: None, identity: None, last_read: None,
    };
    let id = p.add_item(nome, Label::Iris, ItemKind::Media(Box::new(clip)), None);
    mapa.0.insert(id, fonte);
    id
}

fn por(i: &mut TrackItem, efeito: &str, chave: &str, v: ParamValue) {
    if let Some(e) = i.effect_mut(efeito) {
        e.params.insert(chave.into(), Param::new(v));
    }
}

/// `pontos`: tempo desde o começo do item, no filme, e o valor. O motor guarda no tempo do arquivo.
fn animar(i: &mut TrackItem, efeito: &str, chave: &str, pontos: &[(i64, f64)], entrada: i64, velocidade: f64) {
    let Some(e) = i.effect_mut(efeito) else { return };
    let mut p = Param::new(ParamValue::Float(pontos.first().map_or(0.0, |x| x.1)));
    for (t, v) in pontos {
        let t = tique(entrada + (*t as f64 * velocidade) as i64);
        if p.keyframes.last().is_none_or(|k| k.time < t) {
            p.keyframes.push(Keyframe::new(t, ParamValue::Float(*v)));
        }
    }
    e.params.insert(chave.into(), p);
}

fn letreiro(t: &nucleo::filme::Texto, w: u32, h: u32) -> EffectInstance {
    let tam = t.tamanho / 100.0 * w.min(h) as f64;
    let linhas = t.texto.lines().count().max(1) as f64;
    // o motor põe a primeira linha de base no ponto: sobe para o bloco ficar centrado nele
    let y = t.y * h as f64 + tam * 0.36 - (linhas - 1.0) * tam * 1.2 / 2.0;
    let mut e = graphic::new_text_layer(&t.texto, Vec2::new(t.x * w as f64, y), tam);
    let cor = |c: [u8; 3]| ParamValue::Color([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]);
    let mut por = |k: &str, v: ParamValue| {
        e.params.insert(k.into(), Param::new(v));
    };
    por("align", ParamValue::Choice(1));
    por("font_style", ParamValue::Text("Bold".into()));
    por("fill_color", cor(t.cor));
    if t.fundo {
        por("background", ParamValue::Bool(true));
        por("background_opacity", ParamValue::Float(60.0));
        por("background_size", ParamValue::Float(tam * 0.3));
        por("background_radius", ParamValue::Float(tam * 0.3));
    } else {
        por("shadow", ParamValue::Bool(true));
        por("shadow_distance", ParamValue::Float(tam * 0.03));
        por("shadow_blur", ParamValue::Float(tam * 0.12));
    }
    e
}

/// Um filme montado: pode ser usado por várias linhas de execução ao mesmo tempo.
pub struct Pronto {
    projeto: Arc<Project>,
    seq: ItemId,
    mapa: SourceMap,
    pub largura: u32,
    pub altura: u32,
    taxa: FrameRate,
    fim: Tick,
}

impl Pronto {
    /// O quadro em `t`, em RGBA de 8 bits. `escala` menor que 1 desenha mais depressa.
    pub fn quadro(&self, t: i64, escala: f32) -> (usize, usize, Vec<u8>) {
        let t = quadro_em(self.taxa, t);
        filmcraft_render::render_sequence_rgba8(&self.projeto, self.seq, t, RenderOptions { scale: escala, ..Default::default() }, &self.mapa)
    }

    /// Som já misturado, esquerda e direita alternadas, a partir da amostra `inicio` (48 mil por segundo).
    pub fn som(&self, inicio: i64, quantas: usize) -> Vec<f32> {
        let Some(s) = self.projeto.sequence(self.seq) else { return vec![0.0; quantas * 2] };
        let b = filmcraft_render::audio::mix_sequence(&self.projeto, s, inicio, quantas, &self.mapa);
        let mudo = vec![0.0; quantas];
        let e = b.channels.first().unwrap_or(&mudo);
        let d = b.channels.get(1).unwrap_or(e);
        e.iter().zip(d).flat_map(|(a, b)| [a.clamp(-1.0, 1.0), b.clamp(-1.0, 1.0)]).collect()
    }

    /// Grava em MP4 (H.264 e AAC). Cancelar em `progresso` apaga o que foi gravado.
    pub fn exportar(&self, arquivo: &Path, progresso: &Progresso) -> Resultado<()> {
        if self.fim <= Tick::ZERO {
            return Err("O filme está vazio".into());
        }
        // grava ao lado: um arquivo que já existia só é trocado quando o novo está inteiro
        let parcial = arquivo.with_extension("parcial.mp4");
        let pixels = self.largura as f64 * self.altura as f64 * self.taxa.as_f64();
        let ajustes = saida::ExportSettings {
            format: saida::Format::H264,
            path: parcial.to_string_lossy().into_owned(),
            range: Some(TimeRange::new(Tick::ZERO, self.fim)),
            bitrate_kbps: (pixels * 0.16 / 1000.0).clamp(3_000.0, 80_000.0) as u32,
            ..Default::default()
        };
        let r = saida::on_own_threads(0, || saida::export(&self.projeto, self.seq, &ajustes, &self.mapa, progresso));
        match r {
            Ok(_) => std::fs::rename(&parcial, arquivo).map_err(|e| format!("Não deu para gravar o vídeo: {e}")),
            Err(e) => {
                let _ = std::fs::remove_file(&parcial);
                if progresso.cancel.load(Ordering::Relaxed) { Err("Exportação cancelada".into()) } else { Err(format!("Não deu para exportar: {e}")) }
            }
        }
    }
}

fn informacao(nome: &str, w: u32, h: u32) -> MediaInfo {
    MediaInfo {
        name: nome.into(),
        kind: MediaKind::Still,
        duration: Tick(3600 * TICKS_PER_SECOND),
        video: Some(VideoStreamInfo {
            width: w, height: h, frame_rate: FrameRate::FPS_30, par: (1, 1), codec: "foto".into(), pixel_format: "rgba8".into(), color: Default::default(),
            has_alpha: false, bitrate: None, hdr: None, color_assumed: None, dolby_vision: None, dolby_vision_switches: false,
        }),
        audio_streams: vec![],
        container: String::new(),
        start_timecode: None,
        drop_frame_timecode: false,
        file_size: None,
    }
}

/// Uma foto já editada, em alguns tamanhos.
struct Parada {
    info: MediaInfo,
    quadros: Vec<Arc<VideoFrame>>,
}

impl Parada {
    fn nova(w: u32, h: u32, rgba: Vec<u8>) -> Self {
        let mut quadros = vec![Arc::new(VideoFrame::rgba8(w, h, rgba))];
        while let Some(m) = quadros.last().filter(|q| q.width.min(q.height) >= 256).and_then(|q| q.box_decimated(2)) {
            quadros.push(Arc::new(m));
        }
        Self { info: informacao("foto", w, h), quadros }
    }
}

impl MediaSource for Parada {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn video_frame(&self, r: FrameRequest) -> Result<Arc<VideoFrame>, MediaError> {
        let w = self.quadros[0].width as f32 * r.scale.clamp(0.0, 1.0);
        Ok(self.quadros.iter().rev().find(|q| q.width as f32 + 1.0 >= w).unwrap_or(&self.quadros[0]).clone())
    }
    fn audio(&self, _: i64, _: usize, _: u32) -> Result<AudioBuffer, MediaError> {
        Err(MediaError::NoStream("audio"))
    }
}

/// Um vídeo com cor e giro aplicados quadro a quadro.
struct Tratada {
    base: SharedSource,
    info: MediaInfo,
    lut: Option<Lut>,
    giro: u8,
}

impl Tratada {
    fn nova(base: SharedSource, lut: Option<Lut>, giro: u8) -> Self {
        let mut info = base.info().clone();
        if giro % 2 == 1
            && let Some(v) = &mut info.video
        {
            (v.width, v.height) = (v.height, v.width);
            v.par = (v.par.1, v.par.0);
        }
        Self { base, info, lut, giro }
    }
}

impl MediaSource for Tratada {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn video_frame(&self, r: FrameRequest) -> Result<Arc<VideoFrame>, MediaError> {
        let mut q = self.base.video_frame(r)?;
        // o decodificador costuma devolver o quadro inteiro: reduz antes de mexer na cor
        let n = (1.0 / r.scale.clamp(0.05, 1.0) * q.width as f32 / self.base.info().video.as_ref().map_or(q.width, |v| v.width).max(1) as f32) as usize;
        if n >= 2
            && let Some(m) = q.box_decimated(n)
        {
            q = Arc::new(m.with_pts(q.pts));
        }
        if let Some(l) = &self.lut {
            let mut rgba = q.to_rgba8();
            l.aplicar(&mut rgba);
            q = Arc::new(VideoFrame::rgba8(q.width, q.height, rgba).with_pts(q.pts));
        }
        if self.giro > 0 {
            q = Arc::new(q.rotated(self.giro));
        }
        Ok(q)
    }
    fn audio(&self, inicio: i64, n: usize, taxa: u32) -> Result<AudioBuffer, MediaError> {
        self.base.audio(inicio, n, taxa)
    }
}
