use nucleo::{Ajustes, Foto, LOOKS, Lut, Vista};

/// Um degradê com muitas cores e uma sombra grande, em PNG.
fn cena() -> Vec<u8> {
    let (w, h) = (480usize, 320usize);
    let data = (0..h).flat_map(|y| (0..w).map(move |x| {
        let k = if y > 200 { 0.25 } else { 1.0 };
        [(x * 255 / w) as f64 * k, (y * 255 / h) as f64 * k, ((x + y) * 255 / (w + h)) as f64 * k, 255.0].map(|v| v as u8)
    })).collect();
    let img = lightcraft_raster::Rgba8 { width: w, height: h, data };
    lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&img), &Default::default()).unwrap()
}

fn media(a: &Ajustes, foto: &Foto) -> f64 {
    let antes = foto.previa(&Ajustes::default(), Vista::Editada, 480, 320, false);
    let certo = foto.previa(a, Vista::Editada, 480, 320, false);
    let mut meu: Vec<u8> = antes.pixels.iter().flatten().copied().collect();
    if let Some(l) = Lut::nova(a, 33) { l.aplicar(&mut meu) }
    let soma: f64 = meu.iter().zip(certo.pixels.iter().flatten()).map(|(a, b)| (*a as f64 - *b as f64).abs()).sum();
    soma / (480.0 * 320.0 * 3.0)
}

#[test]
fn o_video_fica_com_a_cor_da_foto() {
    assert_eq!(Lut::nova(&Ajustes::default(), 33), None);
    let foto = Foto::abrir(cena(), 1024).unwrap();
    let mut ruins = Vec::new();
    for c in nucleo::CONTROLES.iter().filter(|c| c.grupo != nucleo::Grupo::Detalhes) {
        for v in [-60.0, 60.0] {
            let mut a = Ajustes::default();
            a.definir(c.chave, v);
            let d = media(&a, &foto);
            println!("{} {v}: {d:.2}", c.chave);
            if d > 4.0 { ruins.push((c.chave, v, d)) }
        }
    }
    for (i, l) in LOOKS.iter().enumerate() {
        println!("{}: {:.2}", l.0, media(&Ajustes { look: i, ..Default::default() }, &foto));
    }
    assert!(ruins.is_empty(), "{ruins:?}");
}
