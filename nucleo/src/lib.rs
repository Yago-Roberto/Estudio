//! Núcleo do Estúdio: abre a foto, guarda os ajustes, desenha a prévia e exporta.
//! O tratamento da imagem vem do motor do LightCraft; aqui fica só o que as telas usam.
mod ajustes;
pub mod filme;
mod apagar;
mod efeitos;
mod escopo;
mod foto;
mod lut;
mod moldura;
mod presets;
pub mod pro;
mod projetos;
mod recorte;
mod remendo;
mod sessao;

pub use ajustes::{Ajustes, CONTROLES, Controle, Grupo, LOOKS, PROPORCOES};
pub use apagar::{Apagado, ModoApagar};
pub use escopo::{escopo_da_foto, ESCOPO, escopo};
pub use foto::{Formato, Foto, Marca, Previa, Vista};
pub use lut::Lut;
pub use moldura::FONTES;
pub use presets::{Preset, Presets};
pub use pro::{Comando, Mascara, Texto, TipoMascara};
pub use projetos::{FilmeGuardado, Filmes, Projeto, Projetos};
pub use sessao::Sessao;
pub use lightcraft_develop::SegMask;

pub type Resultado<T> = Result<T, String>;
