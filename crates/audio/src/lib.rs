//! Lógica del sonido, sin red ni dispositivos: la usan la PC y el celular.

pub mod bandas;
pub mod codec;
pub mod colchon;
pub mod filtro;
pub mod reloj;
pub mod trama;

use std::fmt;

/// Muestras por segundo, en mono.
pub const FRECUENCIA: u32 = 48_000;
/// Muestras de una trama de 10 ms.
pub const MUESTRAS: usize = 480;
/// Las de una trama de música: dos lados, entrelazados.
pub const MUESTRAS_MUSICA: usize = 2 * MUESTRAS;
/// Bytes comprimidos que puede llevar una trama.
pub const MAX_CARGA: usize = 400;

#[derive(Debug)]
pub enum Error {
    /// Datos que no tienen la forma esperada.
    Formato,
    /// Fallo de una librería de sonido.
    Libreria(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Formato => write!(f, "datos de sonido no válidos"),
            Error::Libreria(que) => write!(f, "fallo de sonido: {que}"),
        }
    }
}

impl std::error::Error for Error {}
