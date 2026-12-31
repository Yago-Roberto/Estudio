use lightcraft_codecs::{ChromaSubsampling, DecodeOptions, EncodeImage, EncodeMeta, Samples, decode, encode_jpeg};
use nucleo::pro::{AJUSTES_MASCARA, CONTROLES_PRO, FORMA_MASCARA, FORMATOS, MODELOS, MOLDURAS, SECOES};
use nucleo::*;

/// Céu azul em cima, chão verde embaixo e uma bola laranja no meio.
fn cena(w: usize, h: usize) -> Vec<u8> {
    let mut p = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 - w as f32 * 0.5).powi(2) + (y as f32 - h as f32 * 0.6).powi(2)).sqrt() / h as f32;
            let g = ((x * 7 + y * 13) % 11) as f32;
            let c = if d < 0.22 { [235.0 - d * 300.0, 130.0 - d * 200.0, 40.0] } else if y < h / 2 { [90.0 + y as f32 * 0.2, 150.0 + y as f32 * 0.2, 235.0] } else { [50.0 + g * 3.0, 90.0 + g * 4.0, 40.0 + g * 2.0] };
            p.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    p
}

fn sessao_de(w: usize, h: usize, exif: Option<&[u8]>) -> Sessao {
    let d = cena(w, h);
    let j = encode_jpeg(&EncodeImage::new(w as u32, h as u32, 3, Samples::U8(&d)), 95, ChromaSubsampling::S444, &EncodeMeta { exif, ..Default::default() }).unwrap();
    Sessao::nova(Foto::abrir(j, 600).unwrap())
}

fn sessao() -> Sessao {
    sessao_de(600, 400, None)
}

fn ver(s: &Sessao, v: Vista) -> Previa {
    s.foto.previa(&s.ajustes, v, 600, 600, false)
}

fn dif(a: &Previa, b: &Previa) -> f64 {
    assert_eq!((a.largura, a.altura), (b.largura, b.altura));
    a.pixels.iter().zip(&b.pixels).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as f64).sum::<f64>()).sum::<f64>() / a.pixels.len() as f64
}

/// Cor média num quadradinho em volta de um ponto de 0 a 1.
fn em(p: &Previa, x: f64, y: f64) -> [f64; 3] {
    let (cx, cy) = ((x * p.largura as f64) as usize, (y * p.altura as f64) as usize);
    let mut s = [0.0; 3];
    for y in cy - 3..cy + 3 {
        for x in cx - 3..cx + 3 {
            (0..3).for_each(|c| s[c] += p.pixels[y * p.largura + x][c] as f64 / 36.0);
        }
    }
    s
}

fn nova(s: &mut Sessao, tipo: TipoMascara) -> Resultado<()> {
    pedir(s, Comando::MascaraNova { tipo })
}

fn pedir(s: &mut Sessao, c: Comando) -> Resultado<()> {
    let a = Sessao::procurar(&s.foto, &s.ajustes, &c)?;
    s.fazer(c, a)
}

/// O que a máscara aberta pega, de 0 a 1, nesse ponto.
fn pega(s: &Sessao, x: f64, y: f64) -> f64 {
    let p = s.foto.previa_com(&s.ajustes, Vista::SemMoldura, 600, 600, false, Some(Marca { mascara: s.mascara().unwrap(), modo: 2 }));
    em(&p, x, y)[0] / 255.0
}

#[test]
fn projeto_simples_nao_muda_de_formato() {
    let t = sessao().guardar();
    for k in ["pro", "curvas", "mascaras", "textos", "perspectiva"] {
        assert!(!t.contains(&format!("\"{k}\"")), "{k} não devia estar guardado");
    }
    assert_eq!(Sessao::ler(r#"{"exposicao":10.0,"look":2}"#).unwrap().valor("nit_raio"), Some(10.0));
}

#[test]
fn todo_controle_pro_existe_uma_vez_e_muda_a_foto() {
    let s = sessao();
    let base = ver(&s, Vista::Editada);
    // o que só aparece com outro controle ligado
    let junto = |k: &str| match k {
        "nit_raio" | "nit_detalhe" | "nit_mascara" => Some(("nitidez", 100.0)),
        "rui_detalhe" | "rui_contraste" => Some(("ruido", 80.0)),
        "rui_cor_detalhe" => Some(("rui_cor", 100.0)),
        "v_meio" | "v_forma" | "v_suave" => Some(("vinheta", -90.0)),
        "gr_tamanho" | "gr_aspero" => Some(("grao", 90.0)),
        "z_forma" | "z_angulo" | "z_mistura" => Some(("z_forca", 90.0)),
        "t_linha" | "t_faixa" | "t_angulo" => Some(("t_forca", 100.0)),
        "mov_angulo" => Some(("mov_forca", 80.0)),
        "g_mistura" | "g_equilibrio" => Some(("gs_s", 90.0)),
        "gs_h" => Some(("gs_s", 80.0)),
        "gm_h" => Some(("gm_s", 80.0)),
        "gr_h" => Some(("gr_s", 80.0)),
        "gg_h" => Some(("gg_s", 80.0)),
        "div_1" => Some(("par_sombras", 90.0)),
        "div_2" => Some(("par_escuros", 90.0)),
        "div_3" => Some(("par_realces", 90.0)),
        "m_largura" | "m_cor" => Some(("m_tipo", 3.0)),
        "acaso" => Some(("f_poeira", 90.0)),
        _ => None,
    };
    // precisam de uma foto com esse defeito ou de uma cor que a cena não tem
    let quieto = ["l_ca", "l_roxo", "l_verde", "rui_cor", "rui_cor_detalhe", "rui_contraste", "p_auto", "m_data", "h_0", "s_0", "l_0", "h_4", "s_4", "l_4", "h_6", "s_6", "l_6", "h_7", "s_7", "l_7"];
    let mut vistos = std::collections::HashSet::new();
    for c in CONTROLES_PRO {
        assert!(vistos.insert(c.chave), "{} repetido", c.chave);
        assert!(c.min <= c.padrao && c.padrao <= c.max && c.min < c.max, "{}", c.chave);
        assert_eq!(s.ajustes.valor(c.chave), Some(c.padrao));
        let mut a = s.ajustes.clone();
        let mut antes = base.pixels.clone();
        if let Some((k, v)) = junto(c.chave) {
            a.definir(k, v);
            antes = s.foto.previa(&a, Vista::Editada, 600, 600, false).pixels;
        }
        let guardados = a.pro.len();
        assert!(a.definir(c.chave, if c.chave == "m_formato" { 2.0 } else if c.padrao == c.max { c.min } else { c.max }));
        let p = s.foto.previa(&a, Vista::Editada, 600, 600, false);
        if !quieto.contains(&c.chave) {
            assert!(p.pixels != antes, "{} não mudou nada", c.chave);
        }
        a.definir(c.chave, c.padrao);
        assert_eq!(a.pro.len(), guardados, "voltar ao de fábrica não deixa nada guardado");
    }
    for (nome, simples) in SECOES {
        assert!(!simples.is_empty() || CONTROLES_PRO.iter().any(|c| c.secao == *nome), "{nome} vazia");
        assert!(simples.iter().all(|k| CONTROLES.iter().any(|c| c.chave == *k)));
    }
}

#[test]
fn curva_por_canal() {
    let mut s = sessao();
    let antes = em(&ver(&s, Vista::Editada), 0.1, 0.1);
    s.fazer(Comando::Curva { canal: 1, pontos: vec![[1.0, 1.0], [0.4, 0.75], [0.0, 0.0]] }, None).unwrap();
    s.confirmar();
    let depois = em(&ver(&s, Vista::Editada), 0.1, 0.1);
    assert!(depois[0] > antes[0] + 25.0 && (depois[2] - antes[2]).abs() < 12.0, "{antes:?} {depois:?}");
    s.fazer(Comando::Curva { canal: 1, pontos: vec![[0.0, 0.0], [1.0, 1.0]] }, None).unwrap();
    assert_eq!(s.ajustes, Ajustes::default(), "a reta é o mesmo que não ter curva");
}

#[test]
fn acha_assunto_ceu_e_objeto() {
    let mut s = sessao();
    nova(&mut s, TipoMascara::Assunto).unwrap();
    assert!(pega(&s, 0.5, 0.6) > 0.8 && pega(&s, 0.1, 0.9) < 0.1 && pega(&s, 0.1, 0.1) < 0.1);
    nova(&mut s, TipoMascara::Ceu).unwrap();
    assert!(pega(&s, 0.1, 0.1) > 0.8 && pega(&s, 0.1, 0.9) < 0.1 && pega(&s, 0.5, 0.6) < 0.1);
    // o fundo desfocado age em volta do assunto
    nova(&mut s, TipoMascara::Fundo).unwrap();
    assert!(pega(&s, 0.5, 0.6) < 0.2 && pega(&s, 0.1, 0.9) > 0.9);
    nova(&mut s, TipoMascara::Objeto).unwrap();
    assert!(!s.ajustes.mascaras[3].cheia());
    let volta = (0..40).map(|i| { let a = i as f64 / 40.0 * std::f64::consts::TAU; [0.5 + a.cos() * 0.2, 0.6 + a.sin() * 0.3] }).collect();
    pedir(&mut s, Comando::MascaraVolta { pontos: volta }).unwrap();
    assert!(pega(&s, 0.5, 0.6) > 0.8 && pega(&s, 0.1, 0.9) < 0.1);
    assert!(pedir(&mut s, Comando::MascaraVolta { pontos: vec![[0.5, 0.5]; 5] }).is_err());
    // continua no lugar com a foto girada, e o que foi guardado volta igual
    s.girar();
    assert!(pega(&s, 0.4, 0.5) > 0.8 && pega(&s, 0.1, 0.1) < 0.1);
    assert_eq!(Sessao::ler(&s.guardar()).unwrap(), s.ajustes);
}

#[test]
fn mascaras_desenhadas_seguem_o_dedo() {
    let mut s = sessao();
    // com corte, espelho e perspectiva, para o ponto da tela não ser o ponto da foto
    s.espelhar();
    s.puxar_corte([0.1, 0.1, 0.9, 0.95]);
    s.definir("p_vertical", 30.0);
    s.confirmar();
    nova(&mut s, TipoMascara::Pincel).unwrap();
    s.definir("m:p_fluxo", 100.0);
    s.fazer(Comando::MascaraTraco { pontos: vec![[0.2, 0.3], [0.4, 0.3]], raio: 0.06, apaga: false }, None).unwrap();
    assert!(pega(&s, 0.3, 0.3) > 0.8 && pega(&s, 0.3, 0.7) < 0.05 && pega(&s, 0.8, 0.3) < 0.05);
    s.fazer(Comando::MascaraTraco { pontos: vec![[0.2, 0.3], [0.4, 0.3]], raio: 0.09, apaga: true }, None).unwrap();
    assert!(pega(&s, 0.3, 0.3) < 0.3, "a borracha tira");
    nova(&mut s, TipoMascara::Radial).unwrap();
    s.fazer(Comando::MascaraPega { i: 0, x: 0.7, y: 0.4 }, None).unwrap();
    s.fazer(Comando::MascaraPega { i: 1, x: 0.85, y: 0.4 }, None).unwrap();
    let g = s.pegas();
    assert!((g[0][0] - 0.7).abs() < 0.01 && (g[0][1] - 0.4).abs() < 0.01 && (g[1][0] - 0.85).abs() < 0.01 && (g[1][1] - 0.4).abs() < 0.01, "{g:?}");
    assert!(pega(&s, 0.7, 0.4) > 0.9 && pega(&s, 0.2, 0.9) < 0.05);
    nova(&mut s, TipoMascara::Linear).unwrap();
    s.fazer(Comando::MascaraPega { i: 0, x: 0.2, y: 0.5 }, None).unwrap();
    s.fazer(Comando::MascaraPega { i: 1, x: 0.8, y: 0.5 }, None).unwrap();
    assert!(pega(&s, 0.1, 0.5) > 0.9 && pega(&s, 0.9, 0.5) < 0.1);
}

#[test]
fn cor_luz_e_combinacoes() {
    let mut s = sessao();
    nova(&mut s, TipoMascara::Cor).unwrap();
    s.fazer(Comando::MascaraCor { x: 0.5, y: 0.6 }, None).unwrap();
    assert!(pega(&s, 0.5, 0.6) > 0.7 && pega(&s, 0.1, 0.1) < 0.05);
    nova(&mut s, TipoMascara::Luz).unwrap();
    s.definir("m:de", 50.0);
    assert!(pega(&s, 0.1, 0.1) > 0.7 && pega(&s, 0.1, 0.9) < 0.3, "{} {}", pega(&s, 0.1, 0.1), pega(&s, 0.1, 0.9));
    s.definir("m:inverter", 1.0);
    assert!(pega(&s, 0.1, 0.1) < 0.3 && pega(&s, 0.1, 0.9) > 0.7);
    // subtrair: o céu menos um círculo
    let mut s = sessao();
    nova(&mut s, TipoMascara::Ceu).unwrap();
    s.definir("m:a_exposicao", -100.0);
    s.confirmar();
    nova(&mut s, TipoMascara::Radial).unwrap();
    s.fazer(Comando::MascaraPega { i: 0, x: 0.15, y: 0.2 }, None).unwrap();
    s.definir("m:combinar", 2.0);
    assert!(pega(&s, 0.15, 0.2) < 0.1 && pega(&s, 0.85, 0.1) > 0.8);
    let (sem, com) = (ver(&sessao(), Vista::Editada), ver(&s, Vista::Editada));
    assert!(em(&com, 0.85, 0.1)[2] < em(&sem, 0.85, 0.1)[2] - 60.0, "o céu escureceu");
    assert!((em(&com, 0.15, 0.2)[2] - em(&sem, 0.15, 0.2)[2]).abs() < 12.0, "o círculo ficou de fora");
    s.fazer(Comando::MascaraVer { i: 0 }, None).unwrap();
    assert!(dif(&sem, &ver(&s, Vista::Editada)) < 0.5, "escondida não muda nada");
}

#[test]
fn neutro_tira_a_cor_do_ponto() {
    let mut s = sessao();
    pedir(&mut s, Comando::Neutro { x: 0.1, y: 0.1 }).unwrap();
    let antes = em(&ver(&sessao(), Vista::Editada), 0.1, 0.1);
    let c = em(&ver(&s, Vista::Editada), 0.1, 0.1);
    let sobra = |c: [f64; 3]| c.iter().copied().fold(0.0, f64::max) - c.iter().copied().fold(255.0, f64::min);
    assert!(sobra(c) < sobra(antes) * 0.6, "{antes:?} {c:?}");
}

#[test]
fn moldura_texto_e_data_na_previa_e_no_arquivo() {
    // EXIF mínimo com a data solta: é assim que ela aparece no meio dos campos
    let mut e = b"II*\0\x08\0\0\0\x01\0\x32\x01\x02\0\x14\0\0\0\x1a\0\0\0\0\0\0\0".to_vec();
    e.extend(b"2026:12:31 09:41:00\0");
    let mut s = sessao_de(1200, 800, Some(&e));
    assert_eq!(s.foto.data().as_deref(), Some("31 12 '26"));
    for i in 0..MOLDURAS.len() {
        for f in 0..FORMATOS.len() {
            s.definir("m_tipo", i as f64);
            s.definir("m_formato", f as f64);
            let (w, h) = s.foto.tamanho_final(&s.ajustes);
            let p = ver(&s, Vista::Editada);
            assert!(p.largura <= 600 && p.altura <= 600 && p.largura.max(p.altura) > 590, "{} × {}", p.largura, p.altura);
            assert!((p.largura as f64 / p.altura as f64 - w as f64 / h as f64).abs() < 0.02);
            if let Some(r) = FORMATOS[f].1 {
                assert!((w as f64 / h as f64 - r).abs() < 0.01);
            }
        }
    }
    s.definir("m_data", 1.0);
    s.confirmar();
    for i in 0..MODELOS.len() {
        s.fazer(Comando::Modelo { i }, None).unwrap();
        let (w, h) = s.foto.tamanho_final(&s.ajustes);
        let b = s.foto.exportar(&s.ajustes, Formato::Jpeg, 90, 0).unwrap();
        let d = decode(&b, DecodeOptions::default()).unwrap();
        assert!((d.source_width as i64 - w as i64).abs() <= 1 && (d.source_height as i64 - h as i64).abs() <= 1);
        let b = s.foto.exportar(&s.ajustes, Formato::Jpeg, 90, 500).unwrap();
        let d = decode(&b, DecodeOptions::default()).unwrap();
        assert!((499..=501).contains(&d.source_width.max(d.source_height)));
    }
    let sem = ver(&s, Vista::Editada);
    s.fazer(Comando::TextoNovo { texto: "Olá, ação\nção".into() }, None).unwrap();
    assert!(dif(&sem, &ver(&s, Vista::Editada)) > 0.5);
    assert_eq!(ver(&s, Vista::SemMoldura).largura, 600);
}

#[test]
fn efeitos_iguais_na_previa_e_no_arquivo() {
    let mut s = sessao_de(1500, 1000, None);
    for k in ["o_franja", "o_halo", "o_bloom", "o_difusao", "o_brilho", "z_forca", "t_forca", "mov_forca"] {
        s.definir(k, 60.0);
    }
    s.confirmar();
    let p = s.foto.previa(&s.ajustes, Vista::Editada, 600, 600, false);
    let b = s.foto.exportar(&s.ajustes, Formato::Png, 90, 0).unwrap();
    let grande = Foto::abrir(b, 600).unwrap().previa(&Ajustes::default(), Vista::Editada, 600, 600, false);
    let d = dif(&p, &grande);
    assert!(d < 9.0, "a prévia e o arquivo diferem {d}");
}

#[test]
fn listas_da_mascara_batem_com_os_valores() {
    let m = Mascara::nova(TipoMascara::Pincel);
    for c in FORMA_MASCARA {
        assert_eq!(m.valor(c.chave), Some(c.padrao));
    }
    for c in AJUSTES_MASCARA {
        assert_eq!(m.valor(&format!("a_{}", c.chave)), Some(0.0));
    }
    // clara e escura, para os brancos e os pretos terem onde agir
    let cenas = [0.0, -60.0].map(|e| {
        let mut s = sessao();
        s.definir("exposicao", e);
        nova(&mut s, TipoMascara::Luz).unwrap();
        s.definir("m:de", 0.0);
        s
    });
    for c in AJUSTES_MASCARA.iter().filter(|c| c.chave != "ruido") {
        let mudou = cenas.iter().map(|s| {
            let mut s = Sessao::com(Foto::abrir(s.foto.exportar(&Ajustes::default(), Formato::Png, 90, 0).unwrap(), 600).unwrap(), s.ajustes.clone());
            let antes = ver(&s, Vista::Editada);
            s.fazer(Comando::MascaraEscolher { i: Some(0) }, None).unwrap();
            s.definir(&format!("m:a_{}", c.chave), if c.min < 0.0 { -90.0 } else { 90.0 });
            dif(&antes, &ver(&s, Vista::Editada))
        });
        assert!(mudou.fold(0.0, f64::max) > 0.02, "{} não mudou nada", c.chave);
    }
}

#[test]
fn preset_vai_para_outra_foto() {
    let pasta = std::env::temp_dir().join(format!("estudio-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    let l = Presets::em(&pasta);
    let mut s = sessao();
    assert!(l.guardar("vazio", &s.ajustes).is_err() && l.guardar("  ", &s.ajustes).is_err());
    s.definir("contraste", 40.0);
    s.definir("h_5", -30.0);
    s.definir("p_vertical", 20.0);
    s.girar();
    nova(&mut s, TipoMascara::Ceu).unwrap();
    s.definir("m:a_exposicao", -80.0);
    nova(&mut s, TipoMascara::Pincel).unwrap();
    s.fazer(Comando::MascaraTraco { pontos: vec![[0.2, 0.2]], raio: 0.1, apaga: false }, None).unwrap();
    l.guardar("Meu", &s.ajustes).unwrap();
    s.definir("contraste", 50.0);
    l.guardar(" Meu ", &s.ajustes).unwrap();
    assert_eq!(l.lista().len(), 1);
    assert!(!std::fs::read_to_string(pasta.join("presets.json")).unwrap().contains("achado"), "a área do céu desta foto não vai junto");

    let mut o = sessao_de(400, 600, None);
    o.definir("angulo", 5.0);
    o.definir("p_horizontal", 10.0);
    o.confirmar();
    let corte = o.ajustes.corte;
    let p = Sessao::preparar_preset(&o.foto, l.lista()[0].ajustes.clone());
    o.aplicar_preset(p);
    let v = |k| o.ajustes.valor(k).unwrap();
    assert_eq!((v("contraste"), v("h_5"), v("p_vertical"), v("p_horizontal"), o.ajustes.giro), (50.0, -30.0, 0.0, 10.0, 0));
    assert_eq!(o.ajustes.corte, corte);
    assert!(o.ajustes.mascaras.len() == 1 && o.ajustes.mascaras[0].cheia());
    o.desfazer();
    assert_eq!(o.ajustes.valor("contraste"), Some(0.0));
    l.tirar("Meu").unwrap();
    assert!(l.lista().is_empty());
    std::fs::remove_dir_all(&pasta).unwrap();
}
