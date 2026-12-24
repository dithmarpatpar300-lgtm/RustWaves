//! La parte en Rust de la app del celular.

mod cliente;
#[cfg(target_os = "android")]
mod jni_android;
pub mod microfono;
pub mod puerta;

pub use crate::cliente::{Cliente, EnPc, Estado, PcGuardada};
