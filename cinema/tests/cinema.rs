//! Filmes de verdade, feitos com ffmpeg só para o teste, montados, desenhados, misturados e exportados.
use cinema::{Acervo, Progresso, Pronto, TAXA};
use nucleo::filme::{Acao, Filme, Montagem, SEGUNDO as S, Texto};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

fn pasta() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let p = std::env::temp_dir().join(format!("cinema-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let ff = |a: &[&str], nome: &str| {
            let r = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(a).arg(p.join(nome)).output().expect("o teste precisa do ffmpeg");
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        };
        let video = |cor: &str, hz: u32, nome: &str, codec: &str| {
            ff(&["-f", "lavfi", "-i", &format!("color={cor}:s=640x360:r=30:d=4"), "-f", "lavfi", "-i", &format!("sine={hz}:r=48000:d=4"),
                "-c:v", codec, "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"], nome);
        };
        video("red", 440, "vermelho.mp4", "libx264");
        video("blue", 880, "azul.mp4", "libx265");
        // a cor muda a cada segundo: dá para saber que instante está na tela
        ff(&["-f", "lavfi", "-i", "nullsrc=s=640x360:r=30:d=4,geq=lum='40+floor(T)*50':cb=128:cr=128", "-c:v", "libx264", "-pix_fmt", "yuv420p"], "degraus.mp4");
        ff(&["-f", "lavfi", "-i", "sine=1000:r=44100:d=10"], "musica.mp3");
        ff(&["-f", "lavfi", "-i", "color=lime:s=400x800", "-frames:v", "1"], "foto.png");
        p
    })
}

fn arq(n: &str) -> String {
    pasta().join(n).to_string_lossy().into_owned()
}

fn filme(a: &Acervo, nomes: &[&str]) -> Montagem {
    let mut m = Montagem::nova(Filme::default());
    let clipes = nomes.iter().map(|n| a.examinar(&arq(n)).unwrap()).collect();
    m.fazer(&Acao::Acrescentar { clipes, indice: None }).unwrap();
    m
}

fn cor(p: &Pronto, t: i64, x: f64, y: f64) -> [u8; 3] {
    let (w, h, px) = p.quadro(t, 1.0);
    let i = ((y * h as f64) as usize * w + (x * w as f64) as usize) * 4;
    [px[i], px[i + 1], px[i + 2]]
}

fn perto(a: [u8; 3], b: [u8; 3], folga: i32) -> bool {
    a.iter().zip(b).all(|(a, b)| (*a as i32 - b as i32).abs() <= folga)
}

fn forca(som: &[f32], hz: f64) -> f64 {
    let e: Vec<f32> = som.iter().step_by(2).copied().collect();
    let (mut s, mut c) = (0.0, 0.0);
    for (i, v) in e.iter().enumerate() {
        let f = i as f64 / TAXA as f64 * hz * std::f64::consts::TAU;
        s += *v as f64 * f.sin();
        c += *v as f64 * f.cos();
    }
    (s * s + c * c).sqrt() * 2.0 / e.len() as f64
}

#[test]
fn le_os_arquivos() {
    let a = Acervo::default();
    let v = a.examinar(&arq("azul.mp4")).unwrap();
    assert_eq!((v.largura, v.altura, v.tem_som), (640, 360, true));
    assert!((v.total - 4 * S).abs() < S / 10, "{}", v.total);
    assert!((v.quadros - 30.0).abs() < 0.1);
    assert!(a.examinar(&arq("musica.mp3")).is_err());
    assert!((a.examinar_som(&arq("musica.mp3")).unwrap().total - 10 * S).abs() < S / 5);
    assert!(a.examinar(&arq("nada.mp4")).unwrap_err().contains("Não achei"));
    let onda = a.onda(&arq("musica.mp3"), 10).unwrap();
    assert!((95..=105).contains(&onda.len()) && onda[50] > 0.05, "{} {}", onda.len(), onda[50]);
}

#[test]
fn cada_clipe_na_sua_hora_com_o_seu_som() {
    let a = Acervo::default();
    let m = filme(&a, &["vermelho.mp4", "azul.mp4", "foto.png"]);
    let p = a.montar(m.filme(), 360).unwrap();
    assert!(perto(cor(&p, S, 0.5, 0.5), [254, 0, 0], 6), "{:?}", cor(&p, S, 0.5, 0.5));
    assert!(perto(cor(&p, 5 * S, 0.5, 0.5), [0, 0, 254], 6));
    // a foto em pé fica no meio, com faixas pretas
    assert!(perto(cor(&p, 9 * S, 0.5, 0.5), [0, 255, 0], 3));
    assert!(perto(cor(&p, 9 * S, 0.1, 0.5), [0, 0, 0], 3));
    let (s1, s2) = (p.som(TAXA as i64, 24_000), p.som(5 * TAXA as i64, 24_000));
    assert!(forca(&s1, 440.0) > 0.05 && forca(&s1, 880.0) < 0.005, "{} {}", forca(&s1, 440.0), forca(&s1, 880.0));
    assert!(forca(&s2, 880.0) > 0.05 && forca(&s2, 440.0) < 0.005);
}

#[test]
fn corte_e_velocidade_mostram_o_instante_certo() {
    let a = Acervo::default();
    let mut m = filme(&a, &["degraus.mp4"]);
    let id = m.filme().clipes[0].id;
    let p = a.montar(m.filme(), 360).unwrap();
    let degrau: Vec<[u8; 3]> = (0..4).map(|i| cor(&p, i * S + S / 2, 0.5, 0.5)).collect();
    m.fazer(&Acao::Aparar { id, ponta: nucleo::filme::Ponta::Inicio, delta: S }).unwrap();
    m.fazer(&Acao::Velocidade { id, valor: 2.0 }).unwrap();
    let p = a.montar(m.filme(), 360).unwrap();
    for (t, d) in [(S / 4, 1), (3 * S / 4, 2), (5 * S / 4, 3)] {
        assert!(perto(cor(&p, t, 0.5, 0.5), degrau[d], 2), "{t}: {:?} {:?}", cor(&p, t, 0.5, 0.5), degrau[d]);
    }
}

#[test]
fn escurece_colore_e_escreve() {
    let a = Acervo::default();
    let mut m = filme(&a, &["vermelho.mp4", "vermelho.mp4"]);
    let ids: Vec<u64> = m.filme().clipes.iter().map(|c| c.id).collect();
    m.fazer(&Acao::Velocidade { id: ids[1], valor: 2.0 }).unwrap();
    m.fazer(&Acao::Aparar { id: ids[1], ponta: nucleo::filme::Ponta::Inicio, delta: S / 2 }).unwrap();
    m.fazer(&Acao::Passagem { id: ids[1], valor: S }).unwrap();
    let p = a.montar(m.filme(), 360).unwrap();
    let claro = |t| cor(&p, t, 0.5, 0.5)[0];
    assert!(claro(3 * S) > 245 && claro(4 * S) < 12 && claro(4 * S + 6 * S / 10) > 245, "{} {} {}", claro(3 * S), claro(4 * S), claro(4 * S + 6 * S / 10));
    assert!((40..230).contains(&claro(3 * S + 3 * S / 4)) && (40..230).contains(&claro(4 * S + S / 4)));

    m.fazer(&Acao::Look { id: ids[0], valor: 6 }).unwrap();
    let id = m.fazer(&Acao::AcrescentarTexto { texto: Texto { texto: "HHHH".into(), x: 0.5, y: 0.25, tamanho: 25.0, ..Default::default() } }).unwrap().unwrap();
    let p = a.montar(m.filme(), 360).unwrap();
    let c = cor(&p, S, 0.9, 0.9);
    assert!(c[0].abs_diff(c[1]) < 4 && c[0].abs_diff(c[2]) < 4, "preto e branco: {c:?}");
    // o texto fica centrado no ponto pedido
    let (w, h, px) = p.quadro(S, 1.0);
    let brancos: Vec<(usize, usize)> = (0..w * h).filter(|i| px[i * 4..i * 4 + 3].iter().all(|v| *v > 250)).map(|i| (i % w, i / w)).collect();
    let (x, y) = brancos.iter().fold((0, 0), |s, p| (s.0 + p.0, s.1 + p.1));
    let n = brancos.len().max(1);
    assert!(n > 500 && (x / n).abs_diff(w / 2) < 12 && (y / n).abs_diff(h / 4) < 12, "{n} {} {}", x / n, y / n);
    m.fazer(&Acao::Tirar { id }).unwrap();
}

#[test]
fn musica_com_volume_e_subida() {
    let a = Acervo::default();
    let mut m = filme(&a, &["vermelho.mp4", "azul.mp4"]);
    let ids: Vec<u64> = m.filme().clipes.iter().map(|c| c.id).collect();
    m.fazer(&Acao::Mudo { id: ids[0], valor: true }).unwrap();
    let mut som = a.examinar_som(&arq("musica.mp3")).unwrap();
    som.inicio = S;
    let id = m.fazer(&Acao::AcrescentarSom { som }).unwrap().unwrap();
    let medir = |m: &Montagem, t: f64| forca(&a.montar(m.filme(), 360).unwrap().som((t * TAXA as f64) as i64, 4800), 1000.0);
    let cheio = medir(&m, 3.0);
    assert!(medir(&m, 0.5) < 0.001 && cheio > 0.05, "{cheio}");
    m.fazer(&Acao::Volume { id, valor: 50.0 }).unwrap();
    assert!((medir(&m, 3.0) / cheio - 0.5).abs() < 0.03);
    m.fazer(&Acao::Volume { id, valor: 100.0 }).unwrap();
    m.fazer(&Acao::Suavizar { id, sobe: 2 * S, desce: 0 }).unwrap();
    let meio = medir(&m, 1.95) / cheio;
    assert!((meio - 0.5).abs() < 0.06, "no meio da subida: {meio}");
    assert!((medir(&m, 3.5) / cheio - 1.0).abs() < 0.03);
}

#[test]
fn exporta_e_cancela() {
    let a = Acervo::default();
    let mut m = filme(&a, &["vermelho.mp4", "azul.mp4"]);
    m.fazer(&Acao::Quadro { valor: 2 }).unwrap();
    let p = a.montar(m.filme(), 360).unwrap();
    assert_eq!((p.largura, p.altura), (360, 640));
    let saida = pasta().join("saida.mp4");
    let t = std::time::Instant::now();
    p.exportar(&saida, &Progresso::default()).unwrap();
    println!("8 s em 360x640: {:?}", t.elapsed());
    // quem confere é outro programa
    let r = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_name,width,height,nb_frames:format=duration", "-of", "default=nw=1"]).arg(&saida).output().unwrap();
    let r = String::from_utf8_lossy(&r.stdout).into_owned();
    for parte in ["codec_name=h264", "width=360", "height=640", "nb_frames=240", "codec_name=aac", "duration=8.0"] {
        assert!(r.contains(parte), "{parte} em {r}");
    }
    let volta = Acervo::default();
    let p2 = volta.montar(filme(&volta, &["saida.mp4"]).filme(), 360).unwrap();
    assert!(perto(cor(&p2, 2 * S, 0.5, 0.5), [254, 0, 0], 10) && perto(cor(&p2, 6 * S, 0.5, 0.5), [0, 0, 254], 10));
    assert!(forca(&p2.som(6 * TAXA as i64, 9600), 880.0) > 0.05);

    let antes = std::fs::read(&saida).unwrap();
    let prog = Progresso::default();
    prog.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(p.exportar(&saida, &prog).unwrap_err(), "Exportação cancelada");
    assert_eq!(std::fs::read(&saida).unwrap(), antes, "o arquivo antigo continua inteiro");
    assert!(!pasta().join("saida.parcial.mp4").exists());
}

#[test]
fn texto_aparece_no_quadro_da_agulha() {
    let mut m = Montagem::nova(Filme::default());
    // 2,95 s cai entre dois quadros
    m.fazer(&Acao::AcrescentarTexto { texto: Texto { texto: "HHHH".into(), inicio: 2_950_000, tamanho: 25.0, ..Default::default() } }).unwrap();
    let p = Acervo::default().montar(&m.filme(), 180).unwrap();
    let claros = |t| p.quadro(t, 1.0).2.chunks(4).filter(|c| c[0] > 200).count();
    assert!(claros(2_950_000) > 50, "{}", claros(2_950_000));
    assert_eq!(claros(2_900_000), 0);
}
