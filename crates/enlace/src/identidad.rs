//! Certificado propio de cada equipo y su huella.

use std::fmt;
use std::str::FromStr;

use ring::digest::{SHA256, digest};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};

use crate::Error;

/// SHA-256 del certificado de un equipo: es como se le reconoce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Huella(pub [u8; 32]);

impl Huella {
    pub fn de(certificado: &[u8]) -> Huella {
        let mut h = [0u8; 32];
        h.copy_from_slice(digest(&SHA256, certificado).as_ref());
        Huella(h)
    }
}

impl fmt::Display for Huella {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl FromStr for Huella {
    type Err = Error;
    fn from_str(s: &str) -> Result<Huella, Error> {
        desde_hex(s).map(Huella).ok_or(Error::Formato("huella"))
    }
}

/// Lee exactamente `N` bytes escritos en hexadecimal.
pub(crate) fn desde_hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut salida = [0u8; N];
    for (i, byte) in salida.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(salida)
}

/// Certificado y clave privada de este equipo. La clave no se imprime.
pub struct Identidad {
    pub certificado: CertificateDer<'static>,
    pub(crate) clave: PrivatePkcs8KeyDer<'static>,
}

impl Identidad {
    pub fn nueva() -> Result<Identidad, Error> {
        let propio = rcgen::generate_simple_self_signed(vec!["rustwaves".to_string()])
            .map_err(|_| Error::Formato("no se pudo crear el certificado"))?;
        Ok(Identidad {
            certificado: propio.cert.der().clone(),
            clave: PrivatePkcs8KeyDer::from(propio.signing_key.serialize_der()),
        })
    }

    pub fn huella(&self) -> Huella {
        Huella::de(&self.certificado)
    }

    /// Para guardarla. **Lleva la clave privada**: quien la guarde la cifra.
    pub fn a_bytes(&self) -> Vec<u8> {
        let mut todo = (self.certificado.len() as u32).to_be_bytes().to_vec();
        todo.extend_from_slice(&self.certificado);
        todo.extend_from_slice(self.clave.secret_pkcs8_der());
        todo
    }

    pub fn de_bytes(todo: &[u8]) -> Result<Identidad, Error> {
        let malo = || Error::Formato("identidad guardada");
        let (largo, resto) = todo.split_first_chunk::<4>().ok_or_else(malo)?;
        let (certificado, clave) = resto
            .split_at_checked(u32::from_be_bytes(*largo) as usize)
            .filter(|(a, b)| !a.is_empty() && !b.is_empty())
            .ok_or_else(malo)?;
        Ok(Identidad {
            certificado: CertificateDer::from(certificado.to_vec()),
            clave: PrivatePkcs8KeyDer::from(clave.to_vec()),
        })
    }
}
