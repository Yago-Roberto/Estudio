use nucleo::filme::{Acao, Clipe, Filme, Montagem, Ponta, SEGUNDO as S, Som, Texto, Tipo};

fn video(nome: &str, total: i64) -> Clipe {
    Clipe { origem: format!("{nome}.mp4"), nome: nome.into(), total, largura: 1920, altura: 1080, tem_som: true, ..Default::default() }
}

fn tres() -> Montagem {
    let mut m = Montagem::nova(Filme::default());
    m.fazer(&Acao::Acrescentar { clipes: vec![video("a", 10 * S), video("b", 4 * S), video("c", 6 * S)], indice: None }).unwrap();
    m
}

fn nomes(m: &Montagem) -> String {
    m.filme().clipes.iter().map(|c| c.nome.as_str()).collect()
}

#[test]
fn a_fila_nao_tem_buraco() {
    let mut m = tres();
    assert_eq!(m.filme().inicios(), [0, 10 * S, 14 * S, 20 * S]);
    let b = m.filme().clipes[1].id;
    m.fazer(&Acao::Tirar { id: b }).unwrap();
    assert_eq!(m.filme().inicios(), [0, 10 * S, 16 * S]);
    m.desfazer();
    m.fazer(&Acao::Ordenar { id: b, indice: 0 }).unwrap();
    assert_eq!(nomes(&m), "bac");
    m.fazer(&Acao::Ordenar { id: b, indice: 99 }).unwrap();
    assert_eq!(nomes(&m), "acb");
    assert_eq!(m.filme().duracao(), 20 * S);
}

#[test]
fn dividir_nao_perde_nem_repete_imagem() {
    let mut m = tres();
    let a = m.filme().clipes[0].id;
    m.fazer(&Acao::Velocidade { id: a, valor: 2.0 }).unwrap();
    assert_eq!(m.filme().duracao(), 15 * S);
    m.fazer(&Acao::Dividir { id: None, em: 2 * S }).unwrap();
    let c = &m.filme().clipes;
    assert_eq!((c[0].entrada, c[0].saida, c[1].entrada, c[1].saida), (0, 4 * S, 4 * S, 10 * S));
    assert_ne!(c[0].id, c[1].id);
    assert_eq!(m.filme().duracao(), 15 * S);
    // em cima da emenda não há o que cortar, e nada muda
    let antes = m.json();
    assert!(m.fazer(&Acao::Dividir { id: None, em: 2 * S }).is_err());
    assert!(m.fazer(&Acao::Dividir { id: None, em: 99 * S }).is_err());
    assert_eq!(m.json(), antes);
}

#[test]
fn aparar_para_nas_bordas_do_arquivo() {
    let mut m = tres();
    let b = m.filme().clipes[1].id;
    m.fazer(&Acao::Aparar { id: b, ponta: Ponta::Inicio, delta: S }).unwrap();
    m.fazer(&Acao::Aparar { id: b, ponta: Ponta::Fim, delta: 50 * S }).unwrap();
    assert_eq!((m.filme().clipes[1].entrada, m.filme().clipes[1].saida), (S, 4 * S));
    m.fazer(&Acao::Aparar { id: b, ponta: Ponta::Inicio, delta: -50 * S }).unwrap();
    assert_eq!(m.filme().clipes[1].entrada, 0);
    m.fazer(&Acao::Aparar { id: b, ponta: Ponta::Fim, delta: -50 * S }).unwrap();
    assert_eq!(m.filme().clipes[1].duracao(), S / 10);
}

#[test]
fn arrastar_vira_um_passo_so_de_desfazer() {
    let mut m = tres();
    let antes = m.json();
    let a = m.filme().clipes[0].id;
    for i in 1..=30 {
        m.arrastar(&Acao::Aparar { id: a, ponta: Ponta::Fim, delta: -i * S / 10 }).unwrap();
    }
    m.soltar();
    assert_eq!(m.filme().clipes[0].saida, 7 * S);
    m.desfazer();
    assert_eq!(m.json(), antes);
    m.refazer();
    assert_eq!(m.filme().clipes[0].saida, 7 * S);
}

#[test]
fn foto_estica_e_divide() {
    let mut m = Montagem::nova(Filme::default());
    let id = m.fazer(&Acao::Acrescentar { clipes: vec![Clipe { tipo: Tipo::Foto, largura: 3000, altura: 4000, ..Default::default() }], indice: None }).unwrap().unwrap();
    assert_eq!(m.filme().duracao(), 3 * S);
    m.fazer(&Acao::Aparar { id, ponta: Ponta::Inicio, delta: -2 * S }).unwrap();
    assert_eq!(m.filme().duracao(), 5 * S);
    m.fazer(&Acao::Dividir { id: None, em: 2 * S }).unwrap();
    assert_eq!(m.filme().inicios(), [0, 2 * S, 5 * S]);
    assert_eq!(m.filme().tamanho(1080), (1080, 1440));
    m.fazer(&Acao::Quadro { valor: 1 }).unwrap();
    assert_eq!(m.filme().tamanho(1080), (1920, 1080));
}

#[test]
fn som_solto() {
    let mut m = tres();
    let som = Som { nome: "música".into(), total: 60 * S, inicio: 2 * S, ..Default::default() };
    let id = m.fazer(&Acao::AcrescentarSom { som }).unwrap().unwrap();
    // aparar o começo mantém o resto do som no lugar
    m.fazer(&Acao::Aparar { id, ponta: Ponta::Inicio, delta: 3 * S }).unwrap();
    let s = &m.filme().sons[0];
    assert_eq!((s.inicio, s.entrada, s.fim()), (5 * S, 3 * S, 62 * S));
    m.fazer(&Acao::Suavizar { id, sobe: S, desce: 2 * S }).unwrap();
    m.fazer(&Acao::Dividir { id: Some(id), em: 10 * S }).unwrap();
    let s = &m.filme().sons;
    assert_eq!((s[0].fim(), s[1].inicio, s[1].entrada), (10 * S, 10 * S, 8 * S));
    assert_eq!((s[0].sobe, s[0].desce, s[1].sobe, s[1].desce), (S, 0, 0, 2 * S));
    // a música que sobra não estica o filme
    assert_eq!(m.filme().duracao(), 20 * S);
    let b = m.filme().clipes[1].id;
    m.fazer(&Acao::SepararSom { id: b }).unwrap();
    assert!(m.filme().clipes[1].mudo);
    assert_eq!((m.filme().sons[2].inicio, m.filme().sons[2].duracao()), (10 * S, 4 * S));
    assert!(m.fazer(&Acao::SepararSom { id: b }).is_err());
    assert_eq!(m.filme().ima(10 * S + 1000, b, 5000), Some(10 * S));
    assert_eq!(m.filme().ima(11 * S, b, 5000), None);
}

#[test]
fn passagem_nao_come_o_clipe_inteiro() {
    let mut m = tres();
    let ids: Vec<u64> = m.filme().clipes.iter().map(|c| c.id).collect();
    m.fazer(&Acao::Passagem { id: ids[1], valor: S }).unwrap();
    assert_eq!((m.filme().escurece(0), m.filme().escurece(1), m.filme().escurece(2)), ((0, S / 2), (S / 2, 0), (0, 0)));
    m.fazer(&Acao::Aparar { id: ids[1], ponta: Ponta::Fim, delta: -36 * S / 10 }).unwrap();
    assert_eq!(m.filme().escurece(1).0, S / 5);
}

#[test]
fn guarda_e_abre_e_recusa_lixo() {
    let mut m = tres();
    m.fazer(&Acao::AcrescentarTexto { texto: Texto { texto: "Olá 👋".into(), ..Default::default() } }).unwrap();
    let j = m.json();
    let mut n = Montagem::abrir(&j).unwrap();
    assert_eq!(n.filme(), m.filme());
    let novo = n.fazer(&Acao::Duplicar { id: n.filme().clipes[0].id }).unwrap().unwrap();
    assert!(!j.contains(&format!("\"id\":{novo},")), "id repetido");
    assert!(Montagem::abrir("{").is_err());
    let id = n.filme().clipes[0].id;
    assert!(n.fazer(&Acao::Velocidade { id, valor: f64::NAN }).is_err());
    assert!(n.fazer(&Acao::Tirar { id: 9999 }).is_err());
    let a: Acao = serde_json::from_str(r#"{"acao":"aparar","id":1,"ponta":"fim","delta":-5}"#).unwrap();
    assert_eq!(a, Acao::Aparar { id: 1, ponta: Ponta::Fim, delta: -5 });
}

#[test]
fn projetos_de_video_ficam_guardados() {
    let p = std::env::temp_dir().join(format!("filmes-{}", std::process::id()));
    let l = nucleo::Filmes::em(&p);
    assert!(l.lista().is_empty());
    let id = l.novo_id();
    l.guardar(&id, "Praia", &Filme::default(), Some(b"capa")).unwrap();
    assert_ne!(l.novo_id(), id);
    l.guardar(&id, "Praia 2", &Filme::default(), None).unwrap();
    std::fs::write(p.join("ruim.json"), b"{").unwrap();
    assert_eq!(l.lista().iter().map(|f| f.nome.as_str()).collect::<Vec<_>>(), ["Praia 2"]);
    assert_eq!(std::fs::read(l.capa(&id).unwrap()).unwrap(), b"capa");
    assert!(l.abrir("../fora").is_err() && l.guardar("a/b", "x", &Filme::default(), None).is_err());
    l.tirar(&id).unwrap();
    assert!(l.lista().is_empty() && l.abrir(&id).is_err());
    std::fs::remove_dir_all(&p).unwrap();
}

#[test]
fn som_volta_do_editor_de_audio() {
    let pasta = std::env::temp_dir().join(format!("estudio-sons-{}", std::process::id()));
    let f = nucleo::Filmes::em(&pasta);
    let mesa = f.novo_id();
    let (a, b) = (f.som_novo(&mesa).unwrap(), pasta.join("sons/0123456789a-0123456789b.wav"));
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    assert_eq!(nucleo::Filmes::mesa_do_som(&a.to_string_lossy()), Some(mesa.as_str()));
    assert_eq!(nucleo::Filmes::mesa_do_som("/sdcard/Music/minha-musica.wav"), None);

    let mut m = Montagem::abrir("").unwrap();
    let s = nucleo::filme::Som { origem: "x.mp3".into(), total: 10_000_000, entrada: 2_000_000, saida: 6_000_000, sobe: 3_000_000, ..Default::default() };
    let id = m.fazer(&Acao::AcrescentarSom { som: s }).unwrap().unwrap();
    m.fazer(&Acao::TrocarSom { id, origem: a.to_string_lossy().into(), total: 2_000_000 }).unwrap();
    let s = &m.filme().sons[0];
    assert_eq!((s.entrada, s.saida, s.sobe), (0, 2_000_000, 2_000_000));
    f.guardar("abc", "Filme", m.filme(), None).unwrap();
    f.limpar_sons();
    assert!(a.exists() && !b.exists());
    std::fs::remove_dir_all(&pasta).unwrap();
}
