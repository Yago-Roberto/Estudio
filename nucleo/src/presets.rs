//! Edições guardadas com nome, para usar em outras fotos.
use crate::projetos::gravar;
use crate::{Ajustes, Resultado, pro};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub nome: String,
    pub ajustes: Ajustes,
}

pub struct Presets {
    pasta: PathBuf,
}

impl Presets {
    pub fn em(pasta: impl Into<PathBuf>) -> Presets {
        Presets { pasta: pasta.into() }
    }

    fn arquivo(&self) -> PathBuf {
        self.pasta.join("presets.json")
    }

    /// Do mais novo para o mais antigo. Um arquivo estragado vale como lista vazia.
    pub fn lista(&self) -> Vec<Preset> {
        std::fs::read(self.arquivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Guarda o que serve para outras fotos. O mesmo nome troca o preset antigo.
    pub fn guardar(&self, nome: &str, a: &Ajustes) -> Resultado<()> {
        let nome: String = nome.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        if nome.is_empty() {
            return Err("Dê um nome ao preset".into());
        }
        let ajustes = pro::preset(a);
        if ajustes == Ajustes::default() {
            return Err("Esta foto não tem ajustes que sirvam para outra".into());
        }
        let mut l = self.lista();
        l.retain(|p| p.nome != nome);
        l.insert(0, Preset { nome, ajustes });
        self.gravar_lista(&l)
    }

    pub fn tirar(&self, nome: &str) -> Resultado<()> {
        let mut l = self.lista();
        l.retain(|p| p.nome != nome);
        self.gravar_lista(&l)
    }

    fn gravar_lista(&self, l: &[Preset]) -> Resultado<()> {
        std::fs::create_dir_all(&self.pasta).map_err(|e| e.to_string())?;
        gravar(&self.arquivo(), &serde_json::to_vec(l).map_err(|e| e.to_string())?)
    }
}
