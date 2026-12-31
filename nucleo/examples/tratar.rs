//! cargo run --release -p nucleo --example tratar -- entrada saida.jpg [ajustes.json] [linha|contorno|pincel raio x,y x,y ...]
use nucleo::{Apagado, Formato, Foto, ModoApagar, Sessao, Vista};
use std::time::Instant;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    let foto = Foto::abrir(std::fs::read(&a[1]).map_err(|e| e.to_string())?, 2048)?;
    println!("abrir {}x{}: {:?}", foto.largura, foto.altura, t.elapsed());
    let mut ajustes = match a.get(3) {
        Some(j) => Sessao::ler(j)?,
        None => Default::default(),
    };
    if let Some(m) = a.get(4) {
        let modo = match m.as_str() {
            "linha" => ModoApagar::Linha,
            "contorno" => ModoApagar::Contorno,
            _ => ModoApagar::Pincel,
        };
        let pontos: Vec<[f64; 2]> = a[6..].iter().filter_map(|p| p.split_once(',')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect();
        let (w, h) = foto.tamanho();
        ajustes.apagados.extend(Apagado::novo(modo, &pontos, a[5].parse().unwrap_or(0.02), w, h));
    }
    for (nome, rascunho) in [("prévia", false), ("prévia de novo", false), ("rascunho", true)] {
        let t = Instant::now();
        foto.previa(&ajustes, Vista::Editada, 1600, 1600, rascunho);
        println!("{nome}: {:?}", t.elapsed());
    }
    for i in 0..3 {
        ajustes.contraste += 5.0;
        let t = Instant::now();
        foto.previa(&ajustes, Vista::Editada, 1600, 1600, true);
        println!("arrastar contraste {i}: {:?}", t.elapsed());
    }
    ajustes.contraste -= 15.0;
    let t = Instant::now();
    let b = foto.exportar(&ajustes, Formato::Jpeg, 92, 0)?;
    println!("exportar: {:?}", t.elapsed());
    std::fs::write(&a[2], b).map_err(|e| e.to_string())
}
