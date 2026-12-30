//! La parte en Rust de la app del celular.

mod buscar;
pub mod carga;
mod cliente;
#[cfg(test)]
#[path = "../../enlace/tests/comun/emparejar.rs"]
mod emparejar_de_prueba;
pub mod envio;
#[cfg(target_os = "android")]
mod jni_android;
#[cfg(target_os = "android")]
mod jni_traspaso;
pub mod letra;
pub mod llamada;
mod mando;
pub mod microfono;
pub mod motivo;
mod musica;
pub mod novedades;
mod obedece;
mod ondas;
pub mod puerta;
pub mod traspaso;

pub use crate::cliente::{Busqueda, Cliente, EnPc, Estado, PcGuardada};
pub use enlace::manejo::{EnControl, Resultado};
