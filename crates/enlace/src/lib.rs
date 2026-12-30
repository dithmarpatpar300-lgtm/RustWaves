//! Enlace cifrado y emparejado entre el celular y la PC.

pub mod aparatos;
pub mod archivos;
pub mod confianza;
pub mod control;
pub mod direccion;
pub mod envios;
pub mod estado;
pub mod identidad;
pub mod invitacion;
pub mod manejo;
pub mod nombre;
pub mod protocolo;
pub mod red;
pub mod sesion;
pub mod tipo;
mod tls;
mod ventana;
pub mod voz;

// Para las pruebas de dentro, que usan el mismo ayudante que las de fuera.
#[cfg(test)]
extern crate self as enlace;
#[cfg(test)]
#[path = "../tests/comun/emparejar.rs"]
mod emparejar_de_prueba;

use std::fmt;

/// Errores del enlace. Los mensajes nunca llevan claves ni códigos.
#[derive(Debug)]
pub enum Error {
    /// Un texto que no tiene la forma esperada.
    Formato(&'static str),
    /// La otra parte no está autorizada.
    Rechazado,
    /// Otro programa tiene abierto el archivo de confianza.
    EnUso,
    /// Fallo de red o de TLS.
    Conexion(String),
    /// Fallo al leer o escribir en disco.
    Disco(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Formato(que) => write!(f, "formato no válido: {que}"),
            Error::Rechazado => write!(f, "equipo no autorizado"),
            Error::EnUso => write!(f, "el archivo de confianza está en uso por otro programa"),
            Error::Conexion(que) => write!(f, "fallo de conexión: {que}"),
            Error::Disco(e) => write!(f, "fallo de disco: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Disco(e)
    }
}
