use crate::remendo::Remendo;
use crate::{Ajustes, Apagado, Resultado};
use lightcraft_codecs::{self as codecs, ChromaSubsampling, DecodeOptions, EncodeImage, EncodeMeta};
use lightcraft_geom::{Orientation, Point};
use lightcraft_pipeline::{self as motor, Downscale, Quality, RenderRequest, SourceInfo, StageCache};
use lightcraft_raster::resample::{Filter, fit};
use lightcraft_raster::{Rgb32f, Rgba8};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Jpeg,
    Png,
}

/// O que a tela quer ver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vista {
    /// A foto com todos os ajustes.
    Editada,
    /// O antes: só o corte e o giro, sem ajuste de cor nem trecho apagado.
    Original,
    /// Editada e sem o corte, para apagar em qualquer canto.
    Inteira,
}

pub struct Previa {
    pub largura: usize,
    pub altura: usize,
    /// RGBA de 8 bits, opaco.
    pub pixels: Vec<[u8; 4]>,
    /// Vermelho, verde e azul, 256 colunas cada.
    pub histograma: [Vec<u32>; 3],
}

/// Uma foto aberta. A cópia reduzida fica na memória para a tela; a cheia só é aberta na hora de exportar.
pub struct Foto {
    bytes: Arc<[u8]>,
    tela: Arc<Rgb32f>,
    mini: Rgb32f,
    info: SourceInfo,
    exif: Option<Vec<u8>>,
    /// Tamanho de verdade, já de pé.
    pub largura: usize,
    pub altura: usize,
    pub raw: bool,
    cache: StageCache,
    remendos: Mutex<Remendos>,
}

/// Os trechos apagados já calculados, na ordem, e a foto da tela com eles.
#[derive(Default)]
struct Remendos {
    feitos: Vec<(Apagado, Option<Arc<Remendo>>)>,
    tela: Option<(usize, Arc<Rgb32f>)>,
}

impl Foto {
    /// `lado`: lado maior da cópia usada na tela.
    pub fn abrir(bytes: Vec<u8>, lado: usize) -> Resultado<Foto> {
        let bytes: Arc<[u8]> = bytes.into();
        let a = carregar(&bytes, lado.clamp(256, 4096))?;
        let mut info = a.info;
        info.native_long = Some(a.largura.max(a.altura));
        info.native_size = Some((a.largura, a.altura));
        let mini = fit(&a.pixels, 320, 320, Filter::Box);
        Ok(Foto { bytes, mini, tela: Arc::new(a.pixels), info, exif: a.exif, largura: a.largura, altura: a.altura, raw: a.raw, cache: StageCache::default(), remendos: Mutex::default() })
    }

    pub fn tamanho(&self) -> (f64, f64) {
        (self.largura as f64, self.altura as f64)
    }

    /// Tamanho da foto exportada com esses ajustes, sem reduzir.
    pub fn tamanho_final(&self, a: &Ajustes) -> (usize, usize) {
        let (w, h) = motor::native_output_size(self.largura, self.altura, &a.para_motor(&self.info));
        (w.round().max(1.0) as usize, h.round().max(1.0) as usize)
    }

    /// A foto da tela sem os trechos apagados. Só calcula o que ainda não foi feito; desfazer aproveita os que ficam.
    fn sem_apagados(&self, a: &[Apagado]) -> Arc<Rgb32f> {
        if a.is_empty() {
            return self.tela.clone();
        }
        let mut r = self.remendos.lock().unwrap_or_else(PoisonError::into_inner);
        let iguais = r.feitos.iter().zip(a).take_while(|(f, a)| f.0 == **a).count();
        if let Some((n, tela)) = &r.tela
            && *n == a.len()
            && iguais == a.len()
        {
            return tela.clone();
        }
        // um passo de desfazer guarda o que já estava pronto, para refazer na hora
        if iguais < a.len() {
            r.feitos.truncate(iguais);
        }
        let (mut i, mut img) = match r.tela.take() {
            Some((n, t)) if n <= iguais => (n, Arc::unwrap_or_clone(t)),
            _ => (0, (*self.tela).clone()),
        };
        while i < a.len() {
            if i == r.feitos.len() {
                r.feitos.push((a[i].clone(), Remendo::novo(&img, &a[i]).map(Arc::new)));
            }
            if let Some(m) = &r.feitos[i].1 {
                m.aplicar(&mut img, &a[i]);
            }
            i += 1;
        }
        let img = Arc::new(img);
        r.tela = Some((a.len(), img.clone()));
        img
    }

    /// Desenha para caber em `w` × `h`. `rascunho` é mais rápido, para usar enquanto o dedo arrasta.
    pub fn previa(&self, a: &Ajustes, vista: Vista, w: usize, h: usize, rascunho: bool) -> Previa {
        let base;
        let a = if vista == Vista::Original {
            base = Ajustes { giro: a.giro, espelho: a.espelho, proporcao: a.proporcao, corte: a.corte, ..Default::default() };
            &base
        } else {
            a
        };
        let s = a.para_motor(&self.info);
        let mut req = RenderRequest::fit(w.clamp(16, 8192), h.clamp(16, 8192));
        req.apply_crop = vista != Vista::Inteira;
        if rascunho {
            req.quality = Quality::Draft;
        }
        let r = motor::render_cached(&self.sem_apagados(&a.apagados), &self.info, &s, &req, &self.cache);
        Previa { largura: r.image.width, altura: r.image.height, pixels: r.image.data, histograma: [r.histogram.r, r.histogram.g, r.histogram.b] }
    }

    /// Uma cópia pequena com os ajustes, sem os trechos apagados: para mostrar os looks lado a lado.
    pub fn miniatura(&self, a: &Ajustes, lado: usize) -> Previa {
        let r = motor::render(&self.mini, &self.info, &a.para_motor(&self.info), &RenderRequest::fit(lado, lado));
        Previa { largura: r.image.width, altura: r.image.height, pixels: r.image.data, histograma: [r.histogram.r, r.histogram.g, r.histogram.b] }
    }

    /// A foto editada em JPEG pequeno, para a lista de projetos.
    pub fn capa(&self, a: &Ajustes, lado: usize) -> Resultado<Vec<u8>> {
        let p = self.previa(a, Vista::Editada, lado, lado, false);
        codificar(&Rgba8 { width: p.largura, height: p.altura, data: p.pixels }, Formato::Jpeg, 85, None)
    }

    /// De um ponto da prévia (0 a 1 em cada direção) para o ponto da foto sem corte.
    pub fn ponto(&self, a: &Ajustes, vista: Vista, x: f64, y: f64) -> [f64; 2] {
        let f = motor::frame_for(&self.tela, &self.info, &a.para_motor(&self.info), vista != Vista::Inteira);
        let p = f.out_to_norm(1000, 1000).apply(Point::new(x * 1000.0, y * 1000.0));
        // o motor responde na foto já girada; o que é guardado fica na foto como veio da câmera
        let p = motor::redeye::oriented_to_source(a.orientacao(), p);
        [p.x, p.y]
    }

    /// Quanto o lado maior da prévia representa do lado maior da foto.
    pub fn escala(&self, a: &Ajustes, vista: Vista) -> f64 {
        if vista == Vista::Inteira {
            return 1.0;
        }
        let (w, h) = self.tamanho_final(a);
        w.max(h) as f64 / self.largura.max(self.altura) as f64
    }

    /// Abre a foto cheia, aplica os ajustes e devolve o arquivo pronto. `lado`: lado maior, 0 para não reduzir.
    pub fn exportar(&self, a: &Ajustes, formato: Formato, qualidade: u8, lado: usize) -> Resultado<Vec<u8>> {
        let (fw, fh) = self.tamanho_final(a);
        let maior = fw.max(fh);
        let k = if lado == 0 || lado >= maior { 1.0 } else { lado as f64 / maior as f64 };
        let (w, h) = (((fw as f64 * k).round() as usize).max(1), ((fh as f64 * k).round() as usize).max(1));
        motor::check_output_size(w, h)?;
        // com a saída menor, a foto nem precisa abrir inteira
        let entrada = (self.largura.max(self.altura) as f64 * k).ceil() as usize;
        self.sem_apagados(&a.apagados);
        let feitos = self.remendos.lock().unwrap_or_else(PoisonError::into_inner).feitos.clone();
        let mut cheia = carregar(&self.bytes, entrada)?;
        for (apagado, remendo) in feitos.iter().take(a.apagados.len()) {
            if let Some(m) = remendo {
                m.aplicar(&mut cheia.pixels, apagado);
            }
        }
        let mut info = cheia.info;
        info.native_long = Some(self.largura.max(self.altura));
        info.native_size = Some((self.largura, self.altura));
        let mut req = RenderRequest::exact(w, h);
        req.downscale = Downscale::Sharp;
        let r = motor::render(&cheia.pixels, &info, &a.para_motor(&info), &req);
        drop(cheia.pixels);
        codificar(&r.image, formato, qualidade, self.exif.as_deref())
    }
}

fn codificar(img: &Rgba8, formato: Formato, qualidade: u8, exif: Option<&[u8]>) -> Resultado<Vec<u8>> {
    let exif = exif.map(exif_de_pe);
    let meta = EncodeMeta { exif: exif.as_deref(), ..Default::default() };
    let e = EncodeImage::rgba8(img);
    match formato {
        Formato::Jpeg => codecs::encode_jpeg(&e, qualidade.clamp(40, 100), ChromaSubsampling::S444, &meta),
        Formato::Png => codecs::encode_png(&e, &meta),
    }
    .map_err(|e| format!("Não deu para gravar a foto: {e}"))
}

struct Aberta {
    pixels: Rgb32f,
    info: SourceInfo,
    exif: Option<Vec<u8>>,
    largura: usize,
    altura: usize,
    raw: bool,
}

fn de_pe(o: Orientation, w: usize, h: usize) -> (usize, usize) {
    if (5..=8).contains(&o.to_exif()) { (h, w) } else { (w, h) }
}

fn carregar(bytes: &[u8], lado: usize) -> Resultado<Aberta> {
    if lightcraft_raw::probe(bytes).is_some_and(lightcraft_raw::is_supported) {
        return carregar_raw(bytes, lado);
    }
    let l = lado.max(1) as u32;
    let d = codecs::decode(bytes, DecodeOptions::fit(l, l)).map_err(|e| format!("Não deu para abrir a foto: {e}"))?;
    let o = Orientation::from_exif(d.orientation);
    let (largura, altura) = de_pe(o, d.source_width as usize, d.source_height as usize);
    let exif = d.exif.clone();
    Ok(Aberta { pixels: d.into_working().into_oriented(o), info: SourceInfo::default(), exif, largura, altura, raw: false })
}

/// RAW pela cor da própria câmera (as matrizes do arquivo), sem perfil de lente.
fn carregar_raw(bytes: &[u8], lado: usize) -> Resultado<Aberta> {
    let erro = |e: lightcraft_raw::RawError| format!("Não deu para abrir o RAW: {e}");
    let mut raw = lightcraft_raw::decode(bytes).map_err(erro)?;
    let branco = lightcraft_raw::color::as_shot_white_xy(&raw);
    let t = lightcraft_raw::color::camera_transform(&raw, branco);
    let (rgb, _) = raw.take_develop_balanced_masked(lightcraft_raw::Method::Ahd, t.wb, 0.99).map_err(erro)?;
    let (largura, altura) = de_pe(raw.orientation, rgb.width, rgb.height);
    let mut rgb = if rgb.width.max(rgb.height) > lado { fit(&rgb, lado, lado, Filter::Box) } else { rgb };
    let m = t.matrix.to_f32();
    let ganho = 2f32.powf(t.baseline_exposure as f32);
    rgb.map_in_place(|p| {
        // estourado em um canal vira branco, e não uma cor falsa
        let c = [0, 1, 2].map(|i| (p[i] * t.wb[i]).min(1.0));
        [0, 1, 2].map(|i| (m[i][0] * c[0] + m[i][1] * c[1] + m[i][2] * c[2]) * ganho)
    });
    let info = SourceInfo { raw: true, relative_wb: true, ..SourceInfo::default() };
    Ok(Aberta { pixels: rgb.into_oriented(raw.orientation), info, exif: None, largura, altura, raw: true })
}

/// Os dados da câmera com a foto marcada como "de pé" e sem a miniatura antiga, que já não vale.
fn exif_de_pe(exif: &[u8]) -> Vec<u8> {
    let mut e = exif.to_vec();
    let _ = (|| {
        let le = e.get(..2)? == b"II";
        let u16_ = |e: &[u8], i: usize| e.get(i..i + 2).map(|b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
        let b = e.get(4..8)?;
        let b = [b[0], b[1], b[2], b[3]];
        let ifd = if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize;
        let n = u16_(&e, ifd)? as usize;
        for i in 0..n {
            let p = ifd.checked_add(2 + i * 12)?;
            if u16_(&e, p)? == 0x0112 {
                let um = if le { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() };
                e.get_mut(p + 8..p + 10)?.copy_from_slice(&um);
            }
        }
        e.get_mut(ifd + 2 + n * 12..ifd + 6 + n * 12)?.fill(0);
        Some(())
    })();
    e
}
