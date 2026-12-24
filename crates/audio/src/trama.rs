//! El paquete que viaja: versión, número de secuencia y sonido comprimido.

use crate::{Error, MAX_CARGA};

/// El primer byte dice qué viaja: 1, la voz; 2, un aviso (`enlace`); 3, la
/// música de la PC. Así un equipo de antes descarta lo que no conoce.
const VERSION: u8 = 1;
const MUSICA: u8 = 3;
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

    pub fn cabecera_musica(seq: u32) -> [u8; CABECERA] {
        let mut cabecera = Trama::cabecera(seq);
        cabecera[0] = MUSICA;
        cabecera
    }

    pub fn codificar(&self) -> Vec<u8> {
        [&Trama::cabecera(self.seq)[..], &self.carga].concat()
    }

    /// Una trama de voz.
    pub fn leer(bytes: &[u8]) -> Result<Trama, Error> {
        Trama::de(VERSION, bytes)
    }

    pub fn leer_musica(bytes: &[u8]) -> Result<Trama, Error> {
        Trama::de(MUSICA, bytes)
    }

    fn de(clase: u8, bytes: &[u8]) -> Result<Trama, Error> {
        match bytes {
            [primero, a, b, c, d, carga @ ..] if *primero == clase && (1..=MAX_CARGA).contains(&carga.len()) => {
                Ok(Trama { seq: u32::from_be_bytes([*a, *b, *c, *d]), carga: carga.to_vec() })
            }
            _ => Err(Error::Formato),
        }
    }
}
