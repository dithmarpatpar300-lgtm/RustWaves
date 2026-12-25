//! La única salida a internet: una descarga por `https` con el `curl` del
//! sistema.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// No llegó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SinRed;

pub trait Red {
    /// Lo que hay en `url`; como mucho, un byte más que `tope`.
    fn bajar(&self, url: &str, tope: u64) -> Result<Vec<u8>, SinRed>;
    /// Deja en `destino` lo que hay en `url`, sin pasar de `tope` bytes.
    /// `avance` recibe los que van y devuelve `false` para cortar.
    fn bajar_a(
        &self,
        url: &str,
        destino: &Path,
        tope: u64,
        avance: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), SinRed>;
}

pub struct Curl;

/// Solo `https`; el ensayo, que se arma aparte, sale de esta misma PC.
const PROTOCOLOS: &str = match option_env!("RUSTWAVES_ENSAYO_URL") {
    Some(_) => "=http,https",
    None => "=https",
};

/// Lee hasta pasarse del tope en un byte: quien lo recibe ve que es de más.
pub fn leer_hasta(de: impl Read, tope: u64) -> std::io::Result<Vec<u8>> {
    let mut leido = Vec::new();
    de.take(tope + 1).read_to_end(&mut leido)?;
    Ok(leido)
}

/// El `curl` del sistema, sin consola y sin salirse de `https`.
fn curl() -> Result<Command, SinRed> {
    let mut orden = crate::plataforma::curl().ok_or(SinRed)?;
    // `-q` va primero: sin él, curl leería la configuración de la carpeta de la
    // persona.
    orden.args(["-q", "--fail", "--silent", "--location", "--proto", PROTOCOLOS, "--proto-redir", PROTOCOLOS]);
    orden.stdin(Stdio::null()).stderr(Stdio::null());
    Ok(orden)
}

impl Red for Curl {
    fn bajar_a(
        &self,
        url: &str,
        destino: &Path,
        tope: u64,
        avance: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), SinRed> {
        let mut orden = curl()?;
        orden.args(["--connect-timeout", "20", "--max-time", "600", "--max-filesize"]).arg(tope.to_string());
        orden.arg("--output").arg(destino).arg(url).stdout(Stdio::null());
        let mut curl = orden.spawn().map_err(|_| SinRed)?;
        loop {
            if let Some(fin) = curl.try_wait().map_err(|_| SinRed)? {
                let van = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
                return if fin.success() && avance(van) { Ok(()) } else { Err(SinRed) };
            }
            let van = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
            // Sin saber el tamaño de antemano, `curl` no corta solo.
            if van > tope || !avance(van) {
                let _ = curl.kill();
                let _ = curl.wait();
                return Err(SinRed);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn bajar(&self, url: &str, tope: u64) -> Result<Vec<u8>, SinRed> {
        let mut orden = curl()?;
        orden.args(["--connect-timeout", "10", "--max-time", "20", url]);
        orden.stdout(Stdio::piped());
        let mut curl = orden.spawn().map_err(|_| SinRed)?;
        let leido = curl.stdout.take().ok_or(SinRed).and_then(|s| leer_hasta(s, tope).map_err(|_| SinRed));
        // Si sobra, no se espera al resto.
        let de_mas = leido.as_ref().is_ok_and(|b| b.len() as u64 > tope);
        if de_mas {
            let _ = curl.kill();
        }
        let fin = curl.wait().map_err(|_| SinRed)?;
        if de_mas || fin.success() { leido } else { Err(SinRed) }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_lo_que_no_acaba_solo_se_lee_un_byte_de_mas() {
        assert_eq!(leer_hasta(std::io::repeat(b'a'), 8).unwrap().len(), 9);
        assert_eq!(leer_hasta(&b"abc"[..], 8).unwrap(), b"abc");
    }
}
