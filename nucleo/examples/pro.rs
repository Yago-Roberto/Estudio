//! Experimenta o modo Pro numa foto: `cargo run --example pro -- foto.jpg saida.jpg lado [chave=valor | {"faz":…}]…`
use nucleo::{Foto, Formato, Sessao};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&a[0]).map_err(|e| e.to_string())?;
    let mut s = Sessao::nova(Foto::abrir(bytes, 2048)?);
    for x in &a[3..] {
        if x.starts_with('{') {
            let c = serde_json::from_str(x).map_err(|e| e.to_string())?;
            let t = std::time::Instant::now();
            let achado = Sessao::procurar(&s.foto, &s.ajustes, &c)?;
            println!("{x}: {:?}", t.elapsed());
            s.fazer(c, achado)?;
        } else {
            let (k, v) = x.split_once('=').ok_or("use chave=valor")?;
            if !s.definir(k, v.parse().map_err(|_| "valor não é número")?) {
                return Err(format!("controle desconhecido: {k}"));
            }
        }
    }
    let b = s.foto.exportar(&s.ajustes, Formato::Jpeg, 90, a[2].parse().unwrap_or(0))?;
    std::fs::write(&a[1], b).map_err(|e| e.to_string())
}
