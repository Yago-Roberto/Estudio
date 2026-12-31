use lightcraft_codecs::{ChromaSubsampling, DecodeOptions, EncodeImage, EncodeMeta, Samples, decode, encode_jpeg};
use nucleo::*;

/// Degradê com listras e, se pedido, um poste vermelho de cima a baixo.
fn cena(w: usize, h: usize, poste: bool) -> Vec<u8> {
    let mut p = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let onda = ((y as f32 / 9.0).sin() * 8.0) as i32;
            let c = if poste && x.abs_diff(w * 6 / 10) < w / 100 { [220, 20, 20] } else { [60 + (x * 80 / w) as i32 + onda, 110 + (y * 60 / h) as i32 + onda, 170 + onda] };
            p.extend(c.map(|v| v.clamp(0, 255) as u8));
        }
    }
    p
}

fn jpeg(w: usize, h: usize, poste: bool, exif: Option<&[u8]>) -> Vec<u8> {
    let dados = cena(w, h, poste);
    encode_jpeg(&EncodeImage::new(w as u32, h as u32, 3, Samples::U8(&dados)), 95, ChromaSubsampling::S444, &EncodeMeta { exif, ..Default::default() }).unwrap()
}

fn sessao(poste: bool) -> Sessao {
    Sessao::nova(Foto::abrir(jpeg(600, 400, poste, None), 600).unwrap())
}

fn media(p: &Previa) -> [f64; 3] {
    let n = p.pixels.len() as f64;
    [0, 1, 2].map(|c| p.pixels.iter().map(|q| q[c] as f64).sum::<f64>() / n)
}

fn ver(s: &Sessao, v: Vista) -> Previa {
    s.foto.previa(&s.ajustes, v, 600, 600, false)
}

fn vermelhos(p: &Previa) -> usize {
    p.pixels.iter().filter(|q| q[0] > 180 && q[1] < 80).count()
}

#[test]
fn sem_ajuste_a_foto_sai_igual() {
    let s = sessao(true);
    let (p, orig) = (ver(&s, Vista::Editada), cena(600, 400, true));
    assert_eq!((p.largura, p.altura), (600, 400));
    let dif: u64 = p.pixels.iter().zip(orig.chunks(3)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>()).sum();
    let media = dif as f64 / (600 * 400 * 3) as f64;
    assert!(media < 3.0, "diferença média {media}");
}

#[test]
fn cada_controle_muda_a_imagem_para_o_lado_certo() {
    let s = sessao(false);
    let antes = ver(&s, Vista::Editada);
    let m0 = media(&antes);
    for c in CONTROLES {
        let mut a = s.ajustes.clone();
        assert!(a.definir(c.chave, 70.0), "{}", c.chave);
        assert_eq!(a.valor(c.chave), Some(70.0));
        let p = s.foto.previa(&a, Vista::Editada, 600, 600, false);
        // sem cor estourada não há névoa nem ruído para tirar; o resto tem que aparecer
        if c.chave != "ruido" {
            assert!(p.pixels != antes.pixels, "{} não mudou nada", c.chave);
        }
        let m = media(&p);
        match c.chave {
            "exposicao" => assert!(m[1] > m0[1] + 20.0),
            "temperatura" => assert!(m[0] - m[2] > m0[0] - m0[2] + 5.0, "temperatura deve esquentar: {m0:?} {m:?}"),
            "matiz" => assert!(m[1] - m[0] < m0[1] - m0[0], "matiz deve ir para o magenta"),
            _ => {}
        }
    }
    let mut a = s.ajustes.clone();
    assert!(!a.definir("nada", 1.0));
    assert!(!a.definir("exposicao", f64::NAN));
    a.definir("nitidez", -50.0);
    assert_eq!(a.nitidez, 0.0);
}

#[test]
fn apagar_tira_o_poste_nos_tres_modos() {
    for modo in [ModoApagar::Linha, ModoApagar::Pincel, ModoApagar::Contorno] {
        let mut s = sessao(true);
        assert!(vermelhos(&ver(&s, Vista::Inteira)) > 2000);
        let pontos: Vec<[f64; 2]> = match modo {
            ModoApagar::Linha => vec![[0.6, 0.0], [0.6, 1.0]],
            ModoApagar::Pincel => (0..=40).map(|i| [0.6, i as f64 / 40.0]).collect(),
            ModoApagar::Contorno => vec![[0.57, -0.02], [0.63, -0.02], [0.63, 1.02], [0.57, 1.02]],
        };
        assert!(s.apagar(modo, Vista::Inteira, &pontos, 0.03));
        let p = ver(&s, Vista::Inteira);
        assert!(vermelhos(&p) < 20, "{modo:?}: sobraram {}", vermelhos(&p));
        assert!(vermelhos(&ver(&s, Vista::Original)) > 2000, "o antes continua com o poste");
        s.desfazer();
        assert!(vermelhos(&ver(&s, Vista::Inteira)) > 2000);
        s.refazer();
        assert!(vermelhos(&ver(&s, Vista::Inteira)) < 20);
    }
}

#[test]
fn apagar_acerta_o_lugar_com_a_foto_girada_espelhada_e_cortada() {
    for giros in 0..4 {
        for espelhada in [false, true] {
            let mut s = sessao(true);
            (0..giros).for_each(|_| s.girar());
            if espelhada {
                s.espelhar();
            }
            s.proporcao(1);
            // o apagador mostra a foto inteira, girada e espelhada; o corte volta depois
            let p = ver(&s, Vista::Inteira);
            let reds: Vec<(usize, usize)> = (0..p.pixels.len()).filter(|&i| p.pixels[i][0] > 180 && p.pixels[i][1] < 80).map(|i| (i % p.largura, i / p.largura)).collect();
            assert!(!reds.is_empty());
            let meio = |v: usize, t: usize| (v as f64 / reds.len() as f64 + 0.5) / t as f64;
            let (x, y) = (meio(reds.iter().map(|r| r.0).sum(), p.largura), meio(reds.iter().map(|r| r.1).sum(), p.altura));
            let traco = if giros % 2 == 1 { [[0.0, y], [1.0, y]] } else { [[x, 0.0], [x, 1.0]] };
            s.apagar(ModoApagar::Linha, Vista::Inteira, &traco, 0.03);
            let sobrou = |s: &Sessao| [Vista::Inteira, Vista::Editada].map(|v| vermelhos(&ver(s, v)));
            assert!(sobrou(&s).iter().all(|n| *n < 20), "{giros} giros, espelhada {espelhada}: {:?}", sobrou(&s));
            s.girar();
            assert!(sobrou(&s).iter().all(|n| *n < 20), "girar depois de apagar não pode mudar o lugar");
        }
    }
}

#[test]
fn corte_giro_e_angulo() {
    let mut s = sessao(false);
    s.proporcao(1);
    assert_eq!(s.foto.tamanho_final(&s.ajustes), (400, 400));
    s.proporcao(0);
    s.girar();
    assert_eq!(s.foto.tamanho_final(&s.ajustes), (400, 600));
    s.definir("angulo", 10.0);
    let (w, h) = s.foto.tamanho_final(&s.ajustes);
    assert!(w < 400 && h < 600);
    // aproxima e arrasta para longe: o corte nunca sai da foto
    for (dx, dy, z) in [(0.0, 0.0, 2.0), (3.0, -3.0, 1.0), (0.1, 0.2, 1.3), (0.0, 0.0, 0.01), (0.0, 0.0, 1000.0)] {
        s.mover_corte(dx, dy, z);
        assert!(s.ajustes.corte.is_within_image(400.0, 600.0), "saiu com {dx} {dy} {z}: {:?}", s.ajustes.corte);
        let r = s.ajustes.corte.rect;
        assert!((r.width() * 400.0 / (r.height() * 600.0) - 2.0 / 3.0).abs() < 0.02, "a proporção mudou: {r:?}");
    }
}

#[test]
fn arrastar_o_corte_ate_a_borda() {
    let mut s = sessao(false);
    s.mover_corte(0.0, 0.0, 2.0);
    s.mover_corte(9.0, 9.0, 1.0);
    let r = s.ajustes.corte.rect;
    assert!(r.x0.abs() < 1e-9 && r.y0.abs() < 1e-9 && (r.width() - 0.5).abs() < 1e-6, "{r:?}");
    s.mover_corte(0.0, 0.0, 0.1);
    assert!((s.ajustes.corte.rect.width() - 1.0).abs() < 1e-6);
}

#[test]
fn historico() {
    let mut s = sessao(false);
    assert!(!s.pode_desfazer() && !s.pode_refazer());
    for v in [10.0, 20.0, 30.0] {
        s.definir("contraste", v); // arrastando
    }
    s.confirmar();
    s.confirmar();
    s.escolher_look(3);
    s.desfazer();
    assert_eq!((s.ajustes.look, s.ajustes.contraste), (0, 30.0));
    s.desfazer();
    assert_eq!(s.ajustes, Ajustes::default());
    assert!(!s.pode_desfazer());
    s.refazer();
    s.definir("sombras", 5.0);
    s.confirmar();
    assert!(!s.pode_refazer());
}

#[test]
fn guardar_e_voltar() {
    let mut s = sessao(true);
    s.definir("exposicao", 22.0);
    s.escolher_look(2);
    s.apagar(ModoApagar::Linha, Vista::Inteira, &[[0.6, 0.0], [0.6, 1.0]], 0.02);
    assert_eq!(Sessao::ler(&s.guardar()).unwrap(), s.ajustes);
    assert_eq!(Sessao::ler("{\"contraste\":5}").unwrap().contraste, 5.0);
    assert!(Sessao::ler("x").is_err());
}

#[test]
fn exportar_igual_a_previa_e_no_tamanho_pedido() {
    let mut s = sessao(true);
    s.definir("exposicao", 20.0);
    s.apagar(ModoApagar::Linha, Vista::Inteira, &[[0.6, 0.0], [0.6, 1.0]], 0.03);
    let p = ver(&s, Vista::Editada);
    for (f, lado, esperado) in [(Formato::Png, 0, (600, 400)), (Formato::Jpeg, 300, (300, 200)), (Formato::Jpeg, 9000, (600, 400))] {
        let d = decode(&s.foto.exportar(&s.ajustes, f, 92, lado).unwrap(), DecodeOptions::default()).unwrap();
        assert_eq!((d.width, d.height), esperado);
        let q = d.to_srgb8();
        let m: f64 = q.data.iter().map(|c| c[1] as f64).sum::<f64>() / q.data.len() as f64;
        assert!((m - media(&p)[1]).abs() < 2.0);
        assert!(q.data.iter().filter(|c| c[0] > 200 && c[1] < 80).count() < 20, "o poste voltou no arquivo");
    }
}

#[test]
fn foto_deitada_pelo_exif_abre_de_pe_e_nao_gira_de_novo() {
    // TIFF mínimo: orientação 6 e uma segunda tabela (miniatura) que deve sumir
    let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0".to_vec();
    exif.extend(26u32.to_le_bytes());
    exif.extend([0, 0, 0, 0, 0, 0]);
    let s = Sessao::nova(Foto::abrir(jpeg(600, 400, false, Some(&exif)), 600).unwrap());
    assert_eq!((s.foto.largura, s.foto.altura), (400, 600));
    let d = decode(&s.foto.exportar(&s.ajustes, Formato::Jpeg, 90, 0).unwrap(), DecodeOptions::default()).unwrap();
    assert_eq!((d.width, d.height, d.orientation), (400, 600, 1));
    assert_eq!(&d.exif.unwrap()[22..26], &[0; 4]);
}

#[test]
fn arquivo_ruim_da_erro_e_nao_trava() {
    for b in [&b""[..], b"texto qualquer", &jpeg(60, 40, false, None)[..200]] {
        assert!(Foto::abrir(b.to_vec(), 600).is_err());
    }
}

#[test]
fn projetos_recentes() {
    let dir = std::env::temp_dir().join(format!("estudio-teste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = Projetos::em(&dir);
    assert!(p.lista().is_empty());
    let mut s = sessao(false);
    p.guardar("a/praia.jpg", "praia", &s.foto, &s.ajustes).unwrap();
    s.definir("contraste", 12.0);
    p.guardar("b/mata.jpg", "mata", &s.foto, &s.ajustes).unwrap();
    p.guardar("a/praia.jpg", "praia", &s.foto, &s.ajustes).unwrap();
    let l = p.lista();
    assert_eq!(l.iter().map(|x| x.nome.as_str()).collect::<Vec<_>>(), ["praia", "mata"], "o último mexido vem primeiro");
    assert_eq!(l[0].ajustes.contraste, 12.0);
    assert!(decode(&std::fs::read(p.miniatura(&l[0].origem)).unwrap(), DecodeOptions::default()).is_ok());
    assert_eq!(p.ajustes("b/mata.jpg").unwrap().contraste, 12.0);
    p.tirar("a/praia.jpg").unwrap();
    assert_eq!(p.lista().len(), 1);
    std::fs::write(dir.join("projetos.json"), "estragado").unwrap();
    assert!(p.lista().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn miniaturas_dos_looks_sao_diferentes() {
    let s = sessao(false);
    let m: Vec<Previa> = (0..LOOKS.len()).map(|i| s.foto.miniatura(&Ajustes { look: i, ..s.ajustes.clone() }, 120)).collect();
    assert_eq!((m[0].largura, m[0].altura), (120, 80));
    for i in 1..m.len() {
        assert!(m[i].pixels != m[0].pixels, "{}", LOOKS[i].0);
    }
}

#[test]
fn puxar_as_alcas_corta_o_pedaco_certo() {
    for espelhada in [false, true] {
        let mut s = sessao(true);
        if espelhada {
            s.espelhar();
        }
        // o poste fica em 0,6 da largura (0,4 espelhada): cada metade tem que ter ou não ter o poste
        s.puxar_corte([0.0, 0.0, 0.5, 1.0]);
        assert_eq!(s.foto.tamanho_final(&s.ajustes), (300, 400));
        assert_eq!(vermelhos(&ver(&s, Vista::Editada)) > 1000, espelhada);
        s.puxar_corte([0.2, 0.2, 0.2, 0.9]);
        assert_eq!(s.foto.tamanho_final(&s.ajustes), (300, 400), "corte sem largura não vale");
        s.reverter();
        assert_eq!(s.ajustes, Ajustes::default());
        s.desfazer();
        assert_eq!(s.foto.tamanho_final(&s.ajustes), (300, 400));
    }
}
