//! El saludo con el que un equipo pide entrar.

use crate::Error;
use crate::estado::{MAX_NOMBRE, limpiar};
use crate::invitacion::Codigo;

/// Versión, clase y, al emparejar, 16 bytes de código y el nombre.
pub const MAX_SALUDO: usize = 2 + 16 + MAX_NOMBRE;
pub const ACEPTADO: u8 = 0;
pub const RECHAZADO: u8 = 1;
// Los demás solo se le dicen a quien saluda con su nombre.
/// Detrás van cuatro cifras; el final llega después, en otro byte.
pub(crate) const NUMERO: u8 = 2;
pub(crate) const NO_ENTRA: u8 = 3;
pub(crate) const TIEMPO: u8 = 4;
/// El código no vale, o dejó de valer.
pub(crate) const VENCIDO: u8 = 5;
pub(crate) const OTRO_ANTES: u8 = 6;
pub(crate) const SIN_GUARDAR: u8 = 7;
const VERSION: u8 = 1;
/// La del saludo que trae el nombre: sabe enseñar un número.
const CON_NOMBRE: u8 = 2;

#[derive(Clone)]
pub enum Saludo {
    Conocido,
    /// `nombre`: cómo dice llamarse. `None`, la forma de antes de la 0.9.0.
    Emparejar { codigo: Codigo, nombre: Option<String> },
}

pub fn codificar(s: &Saludo) -> Vec<u8> {
    match s {
        Saludo::Conocido => vec![VERSION, 0],
        Saludo::Emparejar { codigo, nombre: None } => [&[VERSION, 1][..], &codigo.0].concat(),
        Saludo::Emparejar { codigo, nombre: Some(nombre) } => {
            [&[CON_NOMBRE, 1][..], &codigo.0, nombre.as_bytes()].concat()
        }
    }
}

/// El nombre sale limpio: lo que diga el otro lado no se cree.
pub fn leer(bytes: &[u8]) -> Result<Saludo, Error> {
    let malo = Error::Formato("saludo");
    match bytes {
        [VERSION, 0] => Ok(Saludo::Conocido),
        [version @ (VERSION | CON_NOMBRE), 1, resto @ ..] => {
            let Some((codigo, nombre)) = resto.split_first_chunk() else { return Err(malo) };
            let nombre = match (*version, std::str::from_utf8(nombre)) {
                (VERSION, _) if nombre.is_empty() => None,
                (CON_NOMBRE, Ok(dicho)) if nombre.len() <= MAX_NOMBRE => Some(limpiar(dicho, MAX_NOMBRE)),
                _ => return Err(malo),
            };
            Ok(Saludo::Emparejar { codigo: Codigo(*codigo), nombre })
        }
        _ => Err(malo),
    }
}
