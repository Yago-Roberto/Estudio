use crate::filme::Filme;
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
pub(crate) fn gravar(arquivo: &Path, dados: &[u8]) -> Resultado<()> {
    let novo = arquivo.with_extension("novo");
    std::fs::write(&novo, dados).and_then(|_| std::fs::rename(&novo, arquivo)).map_err(|e| format!("Não deu para guardar: {e}"))
}

/// Um projeto de vídeo na lista de recentes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilmeGuardado {
    pub id: String,
    pub nome: String,
    /// Segundos desde 1970.
    pub quando: u64,
    pub duracao: i64,
    pub filme: Filme,
}

/// Os projetos de vídeo, um arquivo para cada. Os vídeos em si ficam onde estavam.
pub struct Filmes {
    pasta: PathBuf,
}

impl Filmes {
    pub fn em(pasta: impl Into<PathBuf>) -> Filmes {
        Filmes { pasta: pasta.into() }
    }

    /// Um nome de arquivo que ainda não existe.
    pub fn novo_id(&self) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        (t..).map(|n| format!("{n:x}")).find(|i| !self.pasta.join(format!("{i}.json")).exists()).unwrap_or_default()
    }

    // o id vem de fora: só letras e números, para nunca sair da pasta
    fn arquivo(&self, id: &str, ext: &str) -> Resultado<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Projeto inválido".into());
        }
        Ok(self.pasta.join(format!("{id}.{ext}")))
    }

    /// Do mais recente para o mais antigo. Arquivos estragados ficam de fora.
    pub fn lista(&self) -> Vec<FilmeGuardado> {
        let Ok(d) = std::fs::read_dir(&self.pasta) else { return Vec::new() };
        let mut v: Vec<FilmeGuardado> = d
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
            .collect();
        v.sort_by(|a, b| (b.quando, &b.id).cmp(&(a.quando, &a.id)));
        v
    }

    /// Onde ficam os sons que voltaram do editor de áudio.
    pub fn sons(&self) -> PathBuf {
        self.pasta.join("sons")
    }

    /// Um arquivo novo para o som que volta do projeto de áudio `mesa`.
    pub fn som_novo(&self, mesa: &str) -> Resultado<PathBuf> {
        self.arquivo(mesa, "")?;
        std::fs::create_dir_all(self.sons()).map_err(|e| format!("Não deu para guardar o som: {e}"))?;
        Ok(self.sons().join(format!("{mesa}-{}.wav", self.novo_id())))
    }

    /// De que projeto de áudio veio esse arquivo, se veio de um.
    pub fn mesa_do_som(origem: &str) -> Option<&str> {
        let nome = origem.rsplit(['/', '\\']).next()?.strip_suffix(".wav")?;
        let (mesa, vez) = nome.split_once('-')?;
        let certo = |s: &str| s.len() >= 8 && s.bytes().all(|b| b.is_ascii_hexdigit());
        (origem.contains("sons") && certo(mesa) && certo(vez)).then_some(mesa)
    }

    /// Apaga os sons que nenhum projeto usa. Só com todos os projetos fechados: o desfazer de um aberto pode precisar deles.
    pub fn limpar_sons(&self) {
        let Ok(d) = std::fs::read_dir(self.sons()) else { return };
        let usados: String = std::fs::read_dir(&self.pasta).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect();
        for c in d.flatten().map(|e| e.path()) {
            if c.file_name().and_then(|n| n.to_str()).is_some_and(|n| !usados.contains(n)) {
                let _ = std::fs::remove_file(c);
            }
        }
    }

    pub fn capa(&self, id: &str) -> Resultado<PathBuf> {
        self.arquivo(id, "jpg")
    }

    pub fn abrir(&self, id: &str) -> Resultado<FilmeGuardado> {
        let b = std::fs::read(self.arquivo(id, "json")?).map_err(|_| "Esse projeto não existe mais")?;
        serde_json::from_slice(&b).map_err(|e| format!("Não deu para abrir o projeto: {e}"))
    }

    /// `capa`: um JPEG; sem ele, fica a capa que já havia.
    pub fn guardar(&self, id: &str, nome: &str, filme: &Filme, capa: Option<&[u8]>) -> Resultado<()> {
        std::fs::create_dir_all(&self.pasta).map_err(|e| e.to_string())?;
        if let Some(c) = capa {
            gravar(&self.arquivo(id, "jpg")?, c)?;
        }
        let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let f = FilmeGuardado { id: id.into(), nome: nome.into(), quando, duracao: filme.duracao(), filme: filme.clone() };
        gravar(&self.arquivo(id, "json")?, &serde_json::to_vec(&f).map_err(|e| e.to_string())?)
    }

    pub fn tirar(&self, id: &str) -> Resultado<()> {
        std::fs::remove_file(self.arquivo(id, "json")?).map_err(|e| format!("Não deu para apagar o projeto: {e}"))?;
        let _ = std::fs::remove_file(self.arquivo(id, "jpg")?);
        Ok(())
    }
}
