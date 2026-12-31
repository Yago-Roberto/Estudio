use crate::{Ajustes, Foto, Resultado};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Uma foto já editada. A foto em si fica onde estava; aqui ficam só o endereço dela e os ajustes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projeto {
    pub origem: String,
    pub nome: String,
    pub ajustes: Ajustes,
    /// Segundos desde 1970.
    pub quando: u64,
}

/// A lista de projetos recentes, numa pasta do app.
pub struct Projetos {
    pasta: PathBuf,
}

impl Projetos {
    pub fn em(pasta: impl Into<PathBuf>) -> Projetos {
        Projetos { pasta: pasta.into() }
    }

    fn arquivo(&self) -> PathBuf {
        self.pasta.join("projetos.json")
    }

    /// Do mais recente para o mais antigo. Um arquivo estragado vale como lista vazia.
    pub fn lista(&self) -> Vec<Projeto> {
        std::fs::read(self.arquivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn ajustes(&self, origem: &str) -> Option<Ajustes> {
        self.lista().into_iter().find(|p| p.origem == origem).map(|p| p.ajustes)
    }

    pub fn miniatura(&self, origem: &str) -> PathBuf {
        // FNV-1a: nome curto e sempre igual para o mesmo endereço
        let h = origem.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        self.pasta.join(format!("{h:016x}.jpg"))
    }

    pub fn guardar(&self, origem: &str, nome: &str, foto: &Foto, ajustes: &Ajustes) -> Resultado<()> {
        std::fs::create_dir_all(&self.pasta).map_err(|e| e.to_string())?;
        gravar(&self.miniatura(origem), &foto.capa(ajustes, 480)?)?;
        let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut l = self.lista();
        l.retain(|p| p.origem != origem);
        l.insert(0, Projeto { origem: origem.into(), nome: nome.into(), ajustes: ajustes.clone(), quando });
        self.gravar_lista(&l)
    }

    /// Tira da lista. A foto original não é tocada.
    pub fn tirar(&self, origem: &str) -> Resultado<()> {
        let mut l = self.lista();
        l.retain(|p| p.origem != origem);
        self.gravar_lista(&l)?;
        let _ = std::fs::remove_file(self.miniatura(origem));
        Ok(())
    }

    fn gravar_lista(&self, l: &[Projeto]) -> Resultado<()> {
        gravar(&self.arquivo(), &serde_json::to_vec(l).map_err(|e| e.to_string())?)
    }
}

/// Grava ao lado e troca no fim: se faltar luz no meio, o arquivo antigo continua inteiro.
fn gravar(arquivo: &Path, dados: &[u8]) -> Resultado<()> {
    let novo = arquivo.with_extension("novo");
    std::fs::write(&novo, dados).and_then(|_| std::fs::rename(&novo, arquivo)).map_err(|e| format!("Não deu para guardar: {e}"))
}
