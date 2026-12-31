//! Núcleo do Estúdio: abre a foto, guarda os ajustes, desenha a prévia e exporta.
//! O tratamento da imagem vem do motor do LightCraft; aqui fica só o que as telas usam.
mod ajustes;
pub mod filme;
mod apagar;
mod foto;
mod lut;
mod projetos;
mod remendo;
mod sessao;

pub use ajustes::{Ajustes, CONTROLES, Controle, Grupo, LOOKS, PROPORCOES};
pub use apagar::{Apagado, ModoApagar};
pub use foto::{Formato, Foto, Previa, Vista};
pub use lut::Lut;
pub use projetos::{FilmeGuardado, Filmes, Projeto, Projetos};
pub use sessao::Sessao;

pub type Resultado<T> = Result<T, String>;
