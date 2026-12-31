use crate::remendo::Remendo;
use crate::{Ajustes, Apagado, Resultado, efeitos, moldura};
use lightcraft_codecs::{self as codecs, ChromaSubsampling, DecodeOptions, EncodeImage, EncodeMeta};
use lightcraft_geom::{Orientation, Point};
use lightcraft_pipeline::visualize::{MaskView, Overlay};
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
    /// Editada e com o corte, mas sem moldura nem texto: a posição do dedo vale na foto.
    SemMoldura,
}

/// Uma máscara desenhada por cima da prévia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marca {
    /// Número da máscara na lista.
    pub mascara: usize,
    /// 1 em vermelho, 2 em preto e branco, 3 só o que ela pega.
    pub modo: u8,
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
        let (w, h) = self.tamanho_cortada(a);
        if !moldura::tem(a) {
            return (w, h);
        }
        let l = moldura::lugar(a, w as f64, h as f64);
        (l.w.round() as usize, l.h.round() as usize)
    }

    /// Só a foto cortada, sem a moldura.
    fn tamanho_cortada(&self, a: &Ajustes) -> (usize, usize) {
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
        self.previa_com(a, vista, w, h, rascunho, None)
    }

    pub fn previa_com(&self, a: &Ajustes, vista: Vista, w: usize, h: usize, rascunho: bool, marca: Option<Marca>) -> Previa {
        let base;
        let a = if vista == Vista::Original {
            base = Ajustes { giro: a.giro, espelho: a.espelho, proporcao: a.proporcao, corte: a.corte, ..Default::default() };
            &base
        } else {
            a
        };
        let s = a.para_motor(&self.info);
        let (mut w, mut h) = (w.clamp(16, 8192), h.clamp(16, 8192));
        let com_moldura = vista == Vista::Editada && moldura::tem(a);
        if com_moldura {
            // sobra para a foto o que a moldura não ocupa
            let (fw, fh) = self.tamanho_cortada(a);
            let l = moldura::lugar(a, fw as f64, fh as f64);
            let k = (w as f64 / l.w).min(h as f64 / l.h);
            (w, h) = (((l.fw * k) as usize).max(4), ((l.fh * k) as usize).max(4));
        }
        let mut req = RenderRequest::fit(w, h);
        if let Some(m) = marca.filter(|m| m.modo > 0 && m.mascara < a.mascaras.len()) {
            let view = [MaskView::Color, MaskView::WhiteOnBlack, MaskView::ImageOnBlack][(m.modo as usize - 1).min(2)];
            req.overlay = Overlay::Mask { id: crate::pro::dona(&a.mascaras, m.mascara) as u16 + 1, view, color: [255, 59, 48], opacity: 55 };
        }
        req.apply_crop = vista != Vista::Inteira;
        if rascunho {
            req.quality = Quality::Draft;
        }
        let r = motor::render_cached(&self.sem_apagados(&a.apagados), &self.info, &s, &req, &self.cache);
        let mut img = r.image;
        if vista != Vista::Inteira && req.overlay == Overlay::None {
            efeitos::aplicar(&mut img, a);
        }
        if com_moldura {
            img = moldura::aplicar(img, a, self.data().as_deref());
        }
        Previa { largura: img.width, altura: img.height, pixels: img.data, histograma: [r.histogram.r, r.histogram.g, r.histogram.b] }
    }

    /// Uma cópia pequena com os ajustes, sem os trechos apagados: para mostrar os looks lado a lado.
    pub fn miniatura(&self, a: &Ajustes, lado: usize) -> Previa {
        let mut r = motor::render(&self.mini, &self.info, &a.para_motor(&self.info), &RenderRequest::fit(lado, lado));
        efeitos::aplicar(&mut r.image, a);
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
        // com a perspectiva corrigida, o ponto volta para onde estava antes da correção
        let p = f.for_mask(true).out_to_mask(1000, 1000).apply(Point::new(x * 1000.0, y * 1000.0));
        // o motor responde na foto já girada; o que é guardado fica na foto como veio da câmera
        let p = motor::redeye::oriented_to_source(a.orientacao(), p);
        [p.x, p.y]
    }

    /// O contrário de [`Self::ponto`]: onde um ponto da foto aparece na prévia (0 a 1; pode cair fora dela).
    pub fn na_previa(&self, a: &Ajustes, vista: Vista, p: [f64; 2]) -> [f64; 2] {
        let f = motor::frame_for(&self.tela, &self.info, &a.para_motor(&self.info), vista != Vista::Inteira);
        let (x, y) = a.orientacao().map(p[0], p[1], 1.0, 1.0);
        match f.for_mask(true).mask_to_out(1000, 1000)(Point::new(x, y)) {
            Some(p) => [p.x / 1000.0, p.y / 1000.0],
            None => p,
        }
    }

    /// A cor da foto nesse ponto da prévia sem moldura, do jeito que a máscara de cor compara.
    pub(crate) fn cor_em(&self, a: &Ajustes, x: f64, y: f64) -> Option<[f64; 3]> {
        let s = a.para_motor(&self.info);
        let f = motor::frame_for(&self.tela, &self.info, &s, true);
        let p = f.out_to_norm(1000, 1000).apply(Point::new(x * 1000.0, y * 1000.0));
        motor::color_range_sample(&self.sem_apagados(&a.apagados), &self.info, &s, &RenderRequest::fit(800, 800), p)
    }

    /// Temperatura e matiz que deixam cinza a cor desse ponto da prévia sem moldura.
    pub(crate) fn neutro(&self, a: &Ajustes, x: f64, y: f64) -> Option<[f64; 2]> {
        let [u, v] = self.ponto(a, Vista::SemMoldura, x, y);
        let (w, h) = (self.tela.width, self.tela.height);
        let (cx, cy) = ((u * w as f64) as isize, (v * h as f64) as isize);
        let mut soma = [0f32; 4];
        for y in cy - 3..=cy + 3 {
            for x in cx - 3..=cx + 3 {
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    let p = self.tela.data[y as usize * w + x as usize];
                    (0..3).for_each(|c| soma[c] += p[c]);
                    soma[3] += 1.0;
                }
            }
        }
        if soma[3] == 0.0 {
            return None;
        }
        let cor = [soma[0], soma[1], soma[2]].map(|v| v / soma[3]);
        // no preto não há cor para medir
        let k = cor.iter().copied().fold(0.0, f32::max);
        if k < 0.004 {
            return None;
        }
        let amostra = Rgb32f { width: 4, height: 4, data: vec![cor.map(|v| v / k * 0.35); 16] };
        let desvio = |t: f64, m: f64| {
            let a = Ajustes { temperatura: t, matiz: m, ..Default::default() };
            let p = motor::render(&amostra, &self.info, &a.para_motor(&self.info), &RenderRequest::exact(4, 4)).image.data[5].map(|v| v as f64);
            (p[0] - p[1]).powi(2) + (p[2] - p[1]).powi(2)
        };
        // aproxima em passos cada vez menores
        let (mut melhor, mut em, mut passo) = (desvio(0.0, 0.0), [0f64; 2], 32.0);
        while passo >= 1.0 {
            let mut mudou = false;
            for (dt, dm) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
                let q = [(em[0] + dt * passo).clamp(-100.0, 100.0), (em[1] + dm * passo).clamp(-100.0, 100.0)];
                let d = desvio(q[0], q[1]);
                if d < melhor {
                    (melhor, em, mudou) = (d, q, true);
                }
            }
            if !mudou {
                passo /= 2.0;
            }
        }
        Some(em)
    }

    /// Quantos graus girar para o horizonte ou os prédios ficarem retos.
    pub(crate) fn nivel(&self, a: &Ajustes) -> Option<f64> {
        let a = Ajustes { giro: a.giro, ..Default::default() };
        motor::upright::level_degrees(&self.tela, &self.info, &a.para_motor(&self.info))
    }

    pub(crate) fn perspectiva(&self, a: &Ajustes, modo: f64) -> crate::pro::Perspectiva {
        let modo = crate::pro::modo_perspectiva(modo);
        let a = Ajustes { giro: a.giro, ..Default::default() };
        let h = motor::upright::auto_transform(&self.tela, &self.info, &a.para_motor(&self.info), modo);
        (h != lightcraft_geom::Homography::IDENTITY).then_some(h)
    }

    /// O dia em que a foto foi tirada, se a câmera anotou, como as máquinas de filme escreviam.
    pub fn data(&self) -> Option<String> {
        let e = self.exif.as_deref()?;
        // o EXIF guarda "AAAA:MM:DD HH:MM:SS" em até três campos; o mais antigo é o da foto
        let datas = e.windows(19).filter(|j| j.iter().enumerate().all(|(i, b)| if [4, 7, 13, 16].contains(&i) { *b == b':' } else if i == 10 { *b == b' ' } else { b.is_ascii_digit() }));
        let d = datas.filter(|d| &d[..4] > b"1900").min()?;
        let t = |r: std::ops::Range<usize>| String::from_utf8_lossy(&d[r]).into_owned();
        Some(format!("{} {} '{}", t(8..10), t(5..7), t(2..4)))
    }

    /// Meia largura e meia altura de um texto na imagem pronta, em frações dela.
    pub fn caixa_texto(&self, a: &Ajustes, t: &crate::pro::Texto) -> [f64; 2] {
        let (w, h) = self.tamanho_final(a);
        moldura::caixa(t, w as f64, h as f64)
    }

    /// Quanto o lado maior da prévia representa do lado maior da foto.
    pub fn escala(&self, a: &Ajustes, vista: Vista) -> f64 {
        if vista == Vista::Inteira {
            return 1.0;
        }
        let (w, h) = self.tamanho_cortada(a);
        w.max(h) as f64 / self.largura.max(self.altura) as f64
    }

    /// Abre a foto cheia, aplica os ajustes e devolve o arquivo pronto. `lado`: lado maior, 0 para não reduzir.
    pub fn exportar(&self, a: &Ajustes, formato: Formato, qualidade: u8, lado: usize) -> Resultado<Vec<u8>> {
        let (fw, fh) = self.tamanho_final(a);
        let maior = fw.max(fh);
        let k = if lado == 0 || lado >= maior { 1.0 } else { lado as f64 / maior as f64 };
        motor::check_output_size((fw as f64 * k).round() as usize, (fh as f64 * k).round() as usize)?;
        let (fw, fh) = self.tamanho_cortada(a);
        let (w, h) = (((fw as f64 * k).round() as usize).max(1), ((fh as f64 * k).round() as usize).max(1));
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
        let mut r = motor::render(&cheia.pixels, &info, &a.para_motor(&info), &req);
        drop(cheia.pixels);
        efeitos::aplicar(&mut r.image, a);
        let pronta = moldura::aplicar(r.image, a, self.data().as_deref());
        codificar(&pronta, formato, qualidade, self.exif.as_deref())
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
