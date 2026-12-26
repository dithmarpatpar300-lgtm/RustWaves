//! La parte en Rust de la app del celular.

mod cliente;
pub mod envio;
#[cfg(target_os = "android")]
mod jni_android;
mod mando;
pub mod microfono;
mod musica;
pub mod novedades;
pub mod puerta;

pub use crate::cliente::{Cliente, EnPc, Estado, PcGuardada};
pub use crate::mando::{EnControl, Resultado};
