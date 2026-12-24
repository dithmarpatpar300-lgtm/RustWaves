//! El paquete que viaja: versión, número de secuencia y sonido comprimido.

use crate::{Error, MAX_CARGA};

const VERSION: u8 = 1;
/// Bytes que van delante del sonido comprimido.
pub const CABECERA: usize = 5;

pub struct Trama {
    pub seq: u32,
    pub carga: Vec<u8>,
}

impl Trama {
    /// Para escribir el sonido directamente detrás, sin copias.
    pub fn cabecera(seq: u32) -> [u8; CABECERA] {
        let [a, b, c, d] = seq.to_be_bytes();
        [VERSION, a, b, c, d]
    }

    pub fn codificar(&self) -> Vec<u8> {
        [&Trama::cabecera(self.seq)[..], &self.carga].concat()
    }

    pub fn leer(bytes: &[u8]) -> Result<Trama, Error> {
        match bytes {
            [VERSION, a, b, c, d, carga @ ..] if (1..=MAX_CARGA).contains(&carga.len()) => Ok(Trama {
                seq: u32::from_be_bytes([*a, *b, *c, *d]),
                carga: carga.to_vec(),
            }),
            _ => Err(Error::Formato),
        }
    }
}
