//! Põe o ícone dentro do `.exe`, para o Explorer e a barra de tarefas do Windows.
use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=icone");
    let alvo = env::var("TARGET").unwrap_or_default();
    if !alvo.ends_with("windows-gnu") {
        return;
    }
    let saida = Path::new(&env::var("OUT_DIR").expect("sem OUT_DIR")).join("icone.o");
    let nome = if env::var("HOST").is_ok_and(|h| h.contains("windows")) { "windres" } else { "x86_64-w64-mingw32-windres" };
    match Command::new(nome).args(["-I", "icone", "icone/estudio.rc", "-O", "coff", "-o"]).arg(&saida).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", saida.display()),
        _ => println!("cargo:warning=sem {nome}: o .exe vai ficar sem ícone"),
    }
}
