//! La invitación que lleva el QR: dirección de la PC, su huella y un código de un solo uso.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};

use crate::Error;
use crate::identidad::{Huella, desde_hex};
use crate::red::es_local;

const VIGENCIA: Duration = Duration::from_secs(120);
const MARCA: &str = "rustwaves1";

/// Código de emparejamiento. No se imprime.
#[derive(Clone, Copy)]
pub struct Codigo(pub [u8; 16]);

pub struct Invitacion {
    pub direccion: SocketAddr,
    pub huella: Huella,
    pub codigo: Codigo,
}

impl Invitacion {
    pub fn to_texto(&self) -> String {
        let codigo: String = self.codigo.0.iter().map(|b| format!("{b:02x}")).collect();
        format!("{MARCA}|{}|{}|{codigo}", self.direccion, self.huella)
    }

    pub fn from_texto(texto: &str) -> Result<Invitacion, Error> {
        let malo = Error::Formato("invitación");
        let partes: Vec<&str> = texto.split('|').collect();
        let [marca, direccion, huella, codigo] = partes[..] else {
            return Err(malo);
        };
        let direccion: SocketAddr = direccion.parse().map_err(|_| Error::Formato("invitación"))?;
        if marca != MARCA || !es_local(direccion.ip()) {
            return Err(malo);
        }
        Ok(Invitacion {
            direccion,
            huella: huella.parse()?,
            codigo: Codigo(desde_hex(codigo).ok_or(malo)?),
        })
    }
}

/// La invitación que la PC espera. Vence a los dos minutos y sirve una vez.
/// No cuenta intentos fallidos: el código tiene 128 bits de azar, y un tope
/// solo serviría para que un extraño la anulara.
pub struct Pendiente {
    resumen: Vec<u8>,
    vence: Instant,
    usada: bool,
}

/// Se comparan resúmenes, así el tiempo de la comparación no dice nada del código.
pub(crate) fn resumir(c: &Codigo) -> Vec<u8> {
    digest(&SHA256, &c.0).as_ref().to_vec()
}

impl Pendiente {
    pub fn nueva(ahora: Instant) -> Result<(Pendiente, Codigo), Error> {
        let mut bytes = [0u8; 16];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| Error::Formato("no hay azar del sistema"))?;
        let codigo = Codigo(bytes);
        let pendiente = Pendiente {
            resumen: resumir(&codigo),
            vence: ahora + VIGENCIA,
            usada: false,
        };
        Ok((pendiente, codigo))
    }

    pub fn canjear(&mut self, c: &Codigo, ahora: Instant) -> bool {
        if self.usada || ahora >= self.vence {
            return false;
        }
        self.usada = resumir(c) == self.resumen;
        self.usada
    }
}
