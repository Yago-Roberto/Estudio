//! Edição, arquivos, efeitos e exportação do editor de áudio, com sons criados aqui.
use som::*;
use std::f32::consts::TAU;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;

const S: i64 = TAXA as i64;

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("estudio-som-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Um WAV de 16 bits.
fn wav(c: &PathBuf, taxa: u32, canais: u16, som: impl Fn(f32) -> f32, segundos: f32) {
    let n = (taxa as f32 * segundos) as u32;
    let d: Vec<u8> = (0..n).flat_map(|i| std::iter::repeat_n(((som(i as f32 / taxa as f32) * 32767.0) as i16).to_le_bytes(), canais as usize)).flatten().collect();
    let mut b = Vec::new();
    b.extend(b"RIFF");
    b.extend((36 + d.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(canais.to_le_bytes());
    b.extend(taxa.to_le_bytes());
    b.extend((taxa * canais as u32 * 2).to_le_bytes());
    b.extend((canais * 2).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((d.len() as u32).to_le_bytes());
    b.extend(d);
    std::fs::write(c, b).unwrap();
}

fn tom(f: f32, v: f32) -> impl Fn(f32) -> f32 {
    move |t| (TAU * f * t).sin() * v
}

/// Abre um projeto com cada som numa faixa.
fn com(nome: &str, sons: &[(u32, &dyn Fn(f32) -> f32, f32)]) -> (PathBuf, Aberta) {
    let p = pasta(nome);
    let a = Aberta::abrir(&p.join("projeto")).unwrap();
    for (i, (taxa, f, s)) in sons.iter().enumerate() {
        let c = p.join(format!("{i}.wav"));
        wav(&c, *taxa, 1, f, *s);
        let n = a.importar(File::open(&c).unwrap(), &format!("Som {i}"), "wav").unwrap();
        a.fazer(&Acao::Por { novos: vec![n], faixa: None, inicio: 0 }).unwrap();
    }
    (p, a)
}

/// O som pronto, tocado em blocos desiguais como num aparelho.
fn ouvir(a: &Aberta, de: i64, n: usize) -> Vec<Quadro> {
    let mut m = Mistura::nova(a.acervo.clone(), de, true);
    let mesa = a.mesa();
    let mut v = Vec::new();
    for t in [333, 1024, 77, 4096, 960].into_iter().cycle() {
        let mut b = vec![[0f32; 2]; t.min(n - v.len())];
        if b.is_empty() || m.bloco(&mesa, &mut b) == 0 {
            return v;
        }
        v.extend(b);
    }
    v
}

/// Volume de uma frequência no meio do som.
fn forca(s: &[Quadro], f: f32) -> f32 {
    let n = s.len();
    let (mut a, mut b, mut soma) = (0f64, 0f64, 0f64);
    for (i, q) in s.iter().enumerate() {
        let j = 0.5 - 0.5 * (TAU as f64 * i as f64 / n as f64).cos();
        let x = std::f64::consts::TAU * f as f64 * i as f64 / TAXA as f64;
        a += q[0] as f64 * x.cos() * j;
        b += q[0] as f64 * x.sin() * j;
        soma += j;
    }
    (2.0 * a.hypot(b) / soma) as f32
}

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-9).log10()
}

fn um(a: &Aberta, faixa: usize) -> Vec<(i64, i64)> {
    a.mesa().faixas[faixa].pedacos.iter().map(|p| (p.inicio, p.fim())).collect()
}

#[test]
fn edita_sem_perder_nada() {
    let (_p, a) = com("edita", &[(48000, &tom(440.0, 0.5), 10.0)]);
    let f = a.mesa().faixas[0].id;
    assert_eq!(um(&a, 0), [(0, 10 * S)]);
    let limpo = ouvir(&a, 0, 10 * S as usize);

    // dividir não muda o som
    let ids = a.fazer(&Acao::Dividir { faixa: f, em: 3 * S }).unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(um(&a, 0), [(0, 3 * S), (3 * S, 10 * S)]);
    assert_eq!(ouvir(&a, 0, 10 * S as usize), limpo);
    assert!(a.fazer(&Acao::Dividir { faixa: f, em: 3 * S }).is_err());

    // cortar fecha o buraco e copia
    a.fazer(&Acao::Cortar { faixa: f, de: 2 * S, ate: 4 * S }).unwrap();
    assert_eq!(um(&a, 0), [(0, 2 * S), (2 * S, 8 * S)]);
    assert_eq!(ouvir(&a, 2 * S, S as usize), limpo[4 * S as usize..5 * S as usize]);
    // colar no mesmo lugar devolve tudo
    a.fazer(&Acao::Colar { faixa: f, em: 2 * S }).unwrap();
    assert_eq!(a.mesa().duracao(), 10 * S);
    assert_eq!(ouvir(&a, 0, 10 * S as usize), limpo);

    // silêncio não muda o tamanho
    a.fazer(&Acao::Silenciar { faixa: f, de: 5 * S, ate: 6 * S }).unwrap();
    assert_eq!(a.mesa().duracao(), 10 * S);
    assert!(ouvir(&a, 5 * S, S as usize).iter().all(|q| *q == [0.0; 2]));
    a.fazer(&Acao::Manter { faixa: f, de: S, ate: 2 * S }).unwrap();
    assert_eq!(um(&a, 0), [(S, 2 * S)]);

    let passos = std::iter::from_fn(|| {
        let mut e = a.edicao();
        e.desfaz().then(|| e.desfazer())
    });
    assert_eq!(passos.count(), 6);
    // o primeiro passo foi pôr o som
    assert!(a.mesa().faixas.is_empty());
    a.edicao().refazer();
    assert_eq!(ouvir(&a, 0, 10 * S as usize), limpo);
}

#[test]
fn move_apara_e_duplica_sem_cobrir_os_vizinhos() {
    let (_p, a) = com("move", &[(48000, &tom(300.0, 0.3), 4.0), (48000, &tom(500.0, 0.3), 2.0)]);
    let m = a.mesa();
    let (f, g) = (m.faixas[0].id, m.faixas[1].id);
    let (p, q) = (m.faixas[0].pedacos[0].id, m.faixas[1].pedacos[0].id);
    // por cima do outro: vai para a ponta mais perto
    a.fazer(&Acao::Mover { id: q, faixa: f, inicio: 3 * S }).unwrap();
    assert_eq!(um(&a, 0), [(0, 4 * S), (4 * S, 6 * S)]);
    assert!(um(&a, 1).is_empty());
    a.fazer(&Acao::Aparar { id: p, ponta: Ponta::Fim, em: 9 * S }).unwrap();
    a.fazer(&Acao::Aparar { id: p, ponta: Ponta::Inicio, em: S }).unwrap();
    assert_eq!(um(&a, 0), [(S, 4 * S), (4 * S, 6 * S)]);
    // aparar de volta não passa do começo do arquivo
    a.fazer(&Acao::Aparar { id: p, ponta: Ponta::Inicio, em: -5 * S }).unwrap();
    assert_eq!(um(&a, 0)[0], (0, 4 * S));
    a.fazer(&Acao::Duplicar { ids: vec![p] }).unwrap();
    assert_eq!(um(&a, 0), [(0, 4 * S), (4 * S, 8 * S), (8 * S, 10 * S)]);
    a.fazer(&Acao::Mover { id: q, faixa: g, inicio: 500 }).unwrap();
    assert_eq!(um(&a, 1), [(500, 500 + 2 * S)]);
    assert_eq!(a.mesa().ima(400, 0, 200), Some(500));

    // arrastar conta como um passo só
    for x in 0..20 {
        a.edicao().arrastar(&Acao::Mover { id: q, faixa: g, inicio: x * 1000 }).unwrap();
    }
    a.edicao().soltar();
    assert_eq!(um(&a, 1)[0].0, 19_000);
    a.edicao().desfazer();
    assert_eq!(um(&a, 1)[0].0, 500);
}

#[test]
fn volume_mudo_solo_e_fade() {
    let (_p, a) = com("volume", &[(48000, &tom(440.0, 0.4), 3.0), (48000, &tom(1000.0, 0.4), 3.0)]);
    let m = a.mesa();
    let (f, g, p) = (m.faixas[0].id, m.faixas[1].id, m.faixas[0].pedacos[0].id);
    let meio = |a: &Aberta| ouvir(a, S, S as usize);
    assert!((forca(&meio(&a), 440.0) - 0.4).abs() < 0.002);
    a.fazer(&Acao::GanhoFaixa { id: f, valor: -6.0 }).unwrap();
    assert!((db(forca(&meio(&a), 440.0) / 0.4) + 6.0).abs() < 0.05);
    a.fazer(&Acao::Solo { id: g, valor: true }).unwrap();
    assert!(forca(&meio(&a), 440.0) < 1e-4 && forca(&meio(&a), 1000.0) > 0.39);
    a.fazer(&Acao::Solo { id: g, valor: false }).unwrap();
    a.fazer(&Acao::Mudo { id: g, valor: true }).unwrap();
    assert!(forca(&meio(&a), 1000.0) < 1e-4);
    a.fazer(&Acao::Fade { ids: vec![p], sobe: S, desce: S }).unwrap();
    let s = ouvir(&a, 0, 3 * S as usize);
    let pico = |a: usize, b: usize| s[a..b].iter().fold(0f32, |m, q| m.max(q[0].abs()));
    assert!(pico(0, 500) < 0.001 && pico(3 * S as usize - 500, 3 * S as usize) < 0.001);
    assert!((pico(S as usize, 2 * S as usize) - 0.2).abs() < 0.005);
    // normalizar conta com o que já foi mexido
    a.normalizar(&Alvo { faixa: Some(f), pedacos: vec![] }).unwrap();
    assert!((a.mesa().faixas[0].pedacos[0].ganho - (-1.0 - db(0.4))).abs() < 0.1);
}

#[test]
fn troca_de_taxa_velocidade_e_sentido() {
    let (_p, a) = com("taxa", &[(44100, &tom(440.0, 0.5), 25.3)]);
    // 25,3 s a 44,1 kHz passam pela emenda dos 10 s
    assert_eq!(a.mesa().duracao(), (25.3 * 48000.0) as i64);
    let s = ouvir(&a, 0, a.mesa().duracao() as usize);
    for (i, q) in s.iter().enumerate().skip(2000).take(s.len() - 4000) {
        let certo = (std::f64::consts::TAU * 440.0 * i as f64 / 48000.0).sin() as f32 * 0.5;
        assert!((q[0] - certo).abs() < 0.01, "em {i}: {} e {certo}", q[0]);
    }
    let p = a.mesa().faixas[0].pedacos[0].id;
    for (v, dur) in [(1.5, 25.3 / 1.5), (0.5, 50.6), (1.0, 25.3)] {
        let x = Acao::Velocidade { ids: vec![p], valor: v };
        a.preparar(&x).unwrap();
        a.fazer(&x).unwrap();
        assert!((a.mesa().duracao() as f64 / 48000.0 - dur).abs() < 0.01);
        // o tom continua o mesmo
        let s = ouvir(&a, 5 * S, S as usize);
        assert!((forca(&s, 440.0) - 0.5).abs() < 0.02, "{v}: {}", forca(&s, 440.0));
    }

    let (_p, b) = com("inverte", &[(48000, &|t| if t < 0.5 { 0.0 } else { (t * 0.4).min(0.9) }, 2.0)]);
    let ida = ouvir(&b, 0, 2 * S as usize);
    let p = b.mesa().faixas[0].pedacos[0].id;
    let f = b.mesa().faixas[0].id;
    b.fazer(&Acao::Inverter { ids: vec![p] }).unwrap();
    let mut volta = ouvir(&b, 0, 2 * S as usize);
    volta.reverse();
    assert_eq!(ida, volta);
    // dividido e invertido de novo, cada parte toca o trecho certo
    b.fazer(&Acao::Inverter { ids: vec![p] }).unwrap();
    let q = b.fazer(&Acao::Dividir { faixa: f, em: S }).unwrap();
    b.fazer(&Acao::Inverter { ids: q }).unwrap();
    let s = ouvir(&b, 0, 2 * S as usize);
    assert_eq!(s[S as usize], ida[2 * S as usize - 1]);
    assert_eq!(s[2 * S as usize - 1], ida[S as usize]);
}

#[test]
fn efeitos_fazem_o_que_dizem() {
    // chiado e voz fingida: um tom que entra na metade
    let chiado = |t: f32| (((t * 48000.0) as u32).wrapping_mul(2654435761) >> 7) as f32 % 1000.0 / 1000.0 - 0.5;
    let (_p, a) = com("efeitos", &[(48000, &move |t| chiado(t) * 0.02 + if t > 2.0 { (TAU * 1000.0 * t).sin() * 0.3 } else { 0.0 }, 5.0)]);
    let f = a.mesa().faixas[0].id;
    let alvo = Alvo { faixa: Some(f), pedacos: vec![] };
    let rms = |s: &[Quadro]| (s.iter().map(|q| q[0] * q[0]).sum::<f32>() / s.len() as f32).sqrt();
    let antes = rms(&ouvir(&a, S, S as usize));
    let por = |tipo, v: &[(&str, f32)]| {
        a.fazer(&Acao::PorEfeito { alvo: alvo.clone(), tipo }).unwrap();
        let id = a.mesa().faixas[0].efeitos.last().unwrap().id;
        a.fazer(&Acao::ValorEfeito { alvo: alvo.clone(), efeito: id, valores: v.iter().map(|(k, v)| (k.to_string(), *v)).collect() }).unwrap();
        id
    };
    let r = por(TipoEfeito::Ruido, &[("quanto", 24.0)]);
    a.amostra(&alvo, r, f, S / 4, S * 3 / 2).unwrap();
    let depois = rms(&ouvir(&a, S, S as usize));
    assert!(db(depois / antes) < -20.0, "{}", db(depois / antes));
    // a voz fica, e no mesmo lugar: o atraso do efeito é compensado
    let s = ouvir(&a, 3 * S, S as usize);
    assert!((forca(&s, 1000.0) - 0.3).abs() < 0.01);
    let certo = |i: usize| (TAU as f64 * 1000.0 * i as f64 / 48000.0).sin() as f32 * 0.3;
    assert!(s.iter().enumerate().skip(1000).take(2000).all(|(i, q)| (q[0] - certo(i)).abs() < 0.03));
    // desligado, o som volta a ser o de antes
    a.fazer(&Acao::LigarEfeito { alvo: alvo.clone(), efeito: r, valor: false }).unwrap();
    assert_eq!(rms(&ouvir(&a, S, S as usize)), antes);

    let e = por(TipoEfeito::Equalizador, &[("f3", 1000.0), ("g3", -9.0)]);
    let s = ouvir(&a, 3 * S, S as usize);
    assert!((db(forca(&s, 1000.0) / 0.3) + 9.0).abs() < 0.3, "{}", db(forca(&s, 1000.0) / 0.3));
    let c = a.mesa().faixas[0].efeitos[1].curva(121);
    let k = (1000f64 / 20.0).ln() / 1000f64.ln() * 120.0;
    assert!((c[k.round() as usize] + 9.0).abs() < 0.3);
    a.fazer(&Acao::ValorEfeito { alvo: alvo.clone(), efeito: e, valores: Efeito::valores_da_curva(1) }).unwrap();
    assert_eq!(a.mesa().faixas[0].efeitos[1].curva_pronta(), Some(1));
    a.fazer(&Acao::TirarEfeito { alvo: alvo.clone(), efeito: e }).unwrap();

    por(TipoEfeito::Tom, &[("semitons", 12.0)]);
    let s = ouvir(&a, 3 * S, S as usize);
    assert!(forca(&s, 2000.0) > 0.2 && forca(&s, 1000.0) < 0.03);

    // começar do meio soa como quem veio tocando desde antes
    a.fazer(&Acao::PorEfeito { alvo: alvo.clone(), tipo: TipoEfeito::Compressor }).unwrap();
    let inteiro = ouvir(&a, 2 * S + S / 2, 2 * S as usize);
    let meio = ouvir(&a, 3 * S + S / 2, S as usize);
    assert!((rms(&inteiro[S as usize..]) - rms(&meio)).abs() < 0.01);
    // todos os tipos montam e não estouram
    for t in TipoEfeito::TODOS {
        a.fazer(&Acao::PorEfeito { alvo: alvo.clone(), tipo: t }).unwrap();
    }
    assert!(ouvir(&a, 0, 5 * S as usize).iter().flatten().all(|v| v.is_finite() && v.abs() <= 1.0));
}

#[test]
fn efeito_num_trecho_nao_mexe_no_resto() {
    let (_p, a) = com("trecho", &[(48000, &tom(1000.0, 0.3), 6.0)]);
    let f = a.mesa().faixas[0].id;
    let antes = ouvir(&a, 0, 6 * S as usize);
    let ids = a.fazer(&Acao::Separar { faixa: f, de: 2 * S, ate: 4 * S }).unwrap();
    let alvo = Alvo { faixa: None, pedacos: ids };
    a.fazer(&Acao::PorEfeito { alvo: alvo.clone(), tipo: TipoEfeito::Equalizador }).unwrap();
    let e = a.mesa().faixas[0].pedacos[1].efeitos[0].id;
    a.fazer(&Acao::ValorEfeito { alvo, efeito: e, valores: [("g3".to_string(), 6.0)].into() }).unwrap();
    let s = ouvir(&a, 0, 6 * S as usize);
    assert_eq!(s[..2 * S as usize], antes[..2 * S as usize]);
    assert_eq!(s[4 * S as usize..], antes[4 * S as usize..]);
    assert!((db(forca(&s[2 * S as usize + 4800..4 * S as usize - 4800], 1000.0) / 0.3) - 6.0).abs() < 0.3);
}

#[test]
fn repete_o_trecho_e_para_no_fim() {
    let (_p, a) = com("repete", &[(48000, &|t| t * 0.1, 3.0)]);
    let mut m = Mistura::nova(a.acervo.clone(), S, true);
    m.volta = Some((S, S + 4800));
    let mut b = vec![[0f32; 2]; 20_000];
    assert_eq!(m.bloco(&a.mesa(), &mut b), 20_000);
    assert!((b[0][0] - 0.1).abs() < 1e-3 && (b[4800][0] - 0.1).abs() < 1e-3 && (b[4799][0] - 0.11).abs() < 1e-3);
    m.volta = None;
    m.ir(3 * S - 100);
    assert_eq!(m.bloco(&a.mesa(), &mut b), 100);
    assert_eq!(m.bloco(&a.mesa(), &mut b), 0);
}

#[test]
fn exporta_e_abre_de_volta() {
    let (p, a) = com("exporta", &[(48000, &tom(440.0, 0.1), 6.0)]);
    let alvo = (p.join("x"), a);
    let (base, a) = (alvo.0, Arc::new(alvo.1));
    for formato in [FormatoSom::Mp3, FormatoSom::M4a, FormatoSom::Wav, FormatoSom::Flac] {
        for (volume, esperado) in [(None, 0.1), (Some(-16.0), 0.0)] {
            let x = Exportar { formato, qualidade: formato.qualidades()[1], volume };
            let c = base.with_extension(formato.extensao());
            a.exportar(&x, &c).unwrap();
            let bytes = std::fs::metadata(&c).unwrap().len();
            if formato != FormatoSom::Flac {
                assert!((bytes as f64 / x.tamanho(6 * S) as f64 - 1.0).abs() < 0.1, "{formato:?}: {bytes}");
            }
            let q = Aberta::abrir(&pasta(&format!("volta-{}-{}", formato.extensao(), volume.is_some()))).unwrap();
            let n = q.importar(File::open(&c).unwrap(), "x", formato.extensao()).unwrap();
            assert!((n.total - 6 * S).abs() < 2500, "{formato:?}: {}", n.total);
            q.fazer(&Acao::Por { novos: vec![n], faixa: None, inicio: 0 }).unwrap();
            let f = forca(&ouvir(&q, 2 * S, S as usize), 440.0);
            if esperado > 0.0 {
                assert!((f - esperado).abs() < 0.003, "{formato:?}: {f}");
            } else {
                let v = som::saida::medir(&q.acervo, &q.mesa(), &Progresso::default(), 1).unwrap();
                assert!((v + 16.0).abs() < 0.3, "{formato:?}: {v} LUFS");
            }
        }
    }
    assert!(!base.with_extension("parcial").exists());
}

#[test]
fn grava_guarda_recupera_e_limpa() {
    let p = pasta("grava");
    let mesas = Mesas::em(&p);
    let id = mesas.novo_id();
    let a = Aberta::abrir(&mesas.pasta(&id).unwrap()).unwrap();
    let mut g = Gravacao::nova(&a.acervo, 44100).unwrap();
    let som: Vec<f32> = (0..44100 * 2).map(|i| (TAU * 440.0 * i as f32 / 44100.0).sin() * 0.5).collect();
    som.chunks(441).for_each(|b| g.por(b, 1).unwrap());
    assert_eq!(g.duracao(), 2 * S);
    assert_eq!(g.onda.len(), 100);
    assert!((g.nivel - 0.5).abs() < 0.01);
    let (fonte, total) = g.terminar(&a.acervo, &a.progresso).unwrap();
    assert_eq!(total, 2 * S);
    a.fazer(&Acao::Por { novos: vec![Novo { fonte, nome: "Gravação".into(), total }], faixa: None, inicio: 0 }).unwrap();
    mesas.guardar(&id, "Meu som", &a).unwrap();
    let l = mesas.lista();
    assert_eq!((l[0].nome.as_str(), l[0].duracao, l[0].capa.len()), ("Meu som", 2 * S, 120));
    assert!(l[0].capa[60][0] > 120);
    let antes = ouvir(&a, 0, 2 * S as usize);

    // o app caiu no meio de outra gravação
    let mut g = Gravacao::nova(&a.acervo, 48000).unwrap();
    g.por(&vec![0.25; 48000], 1).unwrap();
    drop(g);
    std::fs::write(a.acervo.pasta.join("s123.som"), b"lixo").unwrap();
    drop(a);
    let b = Aberta::abrir(&mesas.pasta(&id).unwrap()).unwrap();
    assert_eq!(b.mesa().faixas.len(), 2);
    assert_eq!(b.mesa().faixas[1].nome, "Gravação recuperada");
    assert_eq!(um(&b, 1), [(0, S)]);
    assert!(!b.acervo.pasta.join("s123.som").exists());
    b.edicao().desfazer();
    assert_eq!(ouvir(&b, 0, 2 * S as usize), antes);
    mesas.tirar(&id).unwrap();
    assert!(mesas.lista().is_empty());
    assert!(mesas.tirar("../x").is_err() && mesas.pasta("").is_err());
}

#[test]
fn abre_os_formatos_comuns_e_o_som_de_um_video() {
    let p = pasta("formatos");
    let a = Aberta::abrir(&p.join("projeto")).unwrap();
    for (nome, extra) in [("a.mp3", "-b:a 192k"), ("a.m4a", "-b:a 192k"), ("a.flac", ""), ("a.ogg", "-c:a libvorbis"), ("a.opus", "-c:a libopus"), ("v.mp4", "-f lavfi -i testsrc=s=64x64:d=3 -c:v libx264 -c:a aac"), ("a6.wav", "-ac 6")] {
        let c = p.join(nome);
        let (antes, depois): (Vec<&str>, Vec<&str>) = extra.split_whitespace().partition(|x| ["-f", "lavfi", "-i"].contains(x) || x.starts_with("testsrc"));
        let ok = std::process::Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=440:d=3:r=44100"]).args(antes).args(depois).arg(&c).status().unwrap();
        assert!(ok.success(), "{nome}");
        let n = a.importar(File::open(&c).unwrap(), nome, nome.rsplit_once('.').unwrap().1).unwrap_or_else(|e| panic!("{nome}: {e}"));
        assert!((n.total - 3 * S).abs() < 4000, "{nome}: {}", n.total);
        a.fazer(&Acao::Por { novos: vec![n], faixa: None, inicio: 0 }).unwrap();
        let f = a.mesa().faixas.last().unwrap().id;
        a.fazer(&Acao::Solo { id: f, valor: true }).unwrap();
        assert!(forca(&ouvir(&a, S, S as usize), 440.0) > 0.05, "{nome}");
        a.fazer(&Acao::Solo { id: f, valor: false }).unwrap();
    }
    std::fs::write(p.join("x.mp3"), b"isto nao e som").unwrap();
    assert!(a.importar(File::open(p.join("x.mp3")).unwrap(), "x", "mp3").is_err());
    a.cancelar();
}

#[test]
fn onda_do_arquivo_e_do_projeto() {
    let (_p, a) = com("onda", &[(48000, &|t| if t < 1.0 { 0.0 } else { (TAU * 200.0 * t).sin() * 0.5 }, 2.0)]);
    let p = a.mesa().faixas[0].pedacos[0].clone();
    for colunas in [10, 100, 2000] {
        let o = a.acervo.onda(&p, 0, 2 * S, colunas).unwrap();
        assert_eq!(o.len(), colunas);
        assert!(o[colunas / 4][0] < 0.01);
        let q = o[colunas * 3 / 4..].iter().map(|c| c[0]).fold(0f32, f32::max);
        assert!((q - 0.5).abs() < 0.02, "{colunas}: {q}");
    }
    // de muito perto, amostra por amostra
    assert_eq!(a.acervo.onda(&p, S, S + 100, 400).unwrap().len(), 400);
    let e = a.espectro(a.mesa().faixas[0].id, S * 3 / 2, 90).unwrap();
    let alto = e.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
    assert!((alto as f32 - (200f32 / 20.0).ln() / 1000f32.ln() * 90.0).abs() < 3.0);
}

#[test]
fn projeto_estragado_nao_derruba() {
    let p = pasta("ruim");
    std::fs::write(p.join("mesa.json"), r#"{"nome":"x","quando":0,"duracao":0,"mesa":{"faixas":[{"id":1,"nome":"f","ganho":1e30,"pedacos":[
        {"id":2,"fonte":"../../x","nome":"a","total":100,"entrada":0,"duracao":50,"inicio":0},
        {"id":3,"fonte":"s1","nome":"a","total":100,"entrada":90,"duracao":50,"inicio":0},
        {"id":4,"fonte":"s1","nome":"a","total":9000000000000000000,"entrada":0,"duracao":9000000000000000000,"inicio":5}]}]}}"#).unwrap();
    let a = Aberta::abrir(&p).unwrap();
    assert_eq!(a.mesa().faixas[0].pedacos.len(), 1);
    assert!(ouvir(&a, 0, 50).iter().all(|q| *q == [0.0; 2]));
    assert!(a.fazer(&Acao::Ganho { ids: vec![2], valor: f32::NAN }).is_err());
    // a edição seguinte não repete número
    a.fazer(&Acao::Duplicar { ids: vec![2] }).unwrap();
    assert_ne!(a.mesa().faixas[0].pedacos[0].id, a.mesa().faixas[0].pedacos[1].id);
}

#[test]
fn tela_de_efeito_vale_por_um_passo_e_cancela() {
    let (_p, a) = com("marca", &[(48000, &tom(440.0, 0.3), 2.0)]);
    let f = a.mesa().faixas[0].id;
    let alvo = Alvo { faixa: Some(f), pedacos: vec![] };
    let antes = a.mesa();
    let mexer = || {
        a.edicao().marcar();
        a.fazer(&Acao::PorEfeito { alvo: alvo.clone(), tipo: TipoEfeito::Compressor }).unwrap();
        let e = a.mesa().faixas[0].efeitos[0].id;
        a.fazer(&Acao::ValorEfeito { alvo: alvo.clone(), efeito: e, valores: [("forca".to_string(), 8.0)].into() }).unwrap();
        e
    };
    mexer();
    a.edicao().cancelar();
    assert_eq!(a.mesa().faixas, antes.faixas);
    let e = mexer();
    // sem o efeito, a onda é a de antes
    let limpa = a.onda_pronta(f, 0, 2 * S, 50, Some(e)).unwrap();
    let com = a.onda_pronta(f, 0, 2 * S, 50, None).unwrap();
    assert!((limpa[25][0] - 0.3).abs() < 0.01 && (com[25][0] - 0.3).abs() > 0.02);
    a.edicao().aplicar();
    assert_eq!(a.mesa().faixas[0].efeitos[0].valor("forca"), 8.0);
    a.edicao().desfazer();
    assert_eq!(a.mesa().faixas, antes.faixas);
}
