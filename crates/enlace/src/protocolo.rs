//! El saludo con el que un equipo pide entrar.

use crate::Error;
use crate::invitacion::Codigo;

/// Versión, clase y, al emparejar, 16 bytes de código.
pub const MAX_SALUDO: usize = 18;
pub const ACEPTADO: u8 = 0;
pub const RECHAZADO: u8 = 1;
const VERSION: u8 = 1;

#[derive(Clone, Copy)]
pub enum Saludo {
    Conocido,
    Emparejar(Codigo),
}

pub fn codificar(s: &Saludo) -> Vec<u8> {
    match s {
        Saludo::Conocido => vec![VERSION, 0],
        Saludo::Emparejar(c) => [&[VERSION, 1][..], &c.0].concat(),
    }
}

pub fn leer(bytes: &[u8]) -> Result<Saludo, Error> {
    match bytes {
        [VERSION, 0] => Ok(Saludo::Conocido),
        [VERSION, 1, codigo @ ..] => codigo
            .try_into()
            .map(|c| Saludo::Emparejar(Codigo(c)))
            .map_err(|_| Error::Formato("saludo")),
        _ => Err(Error::Formato("saludo")),
    }
}
