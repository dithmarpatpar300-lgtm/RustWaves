//! La carátula de lo que suena en la PC. No cabe en un aviso, así que va por un
//! canal aparte de la misma conexión, solo de la PC al celular y de a una.

use std::time::Duration;

use tokio::time::{sleep, timeout};

use super::{Sesion, fallo, perdida};
use crate::Error;

/// Bytes de la imagen, como mucho.
pub const MAX_CARATULA: usize = 64 * 1024;
/// Delante van su número y su largo. Si se corta a la mitad, el canal acaba como
/// si estuviera entera, y el largo lo delata.
pub(super) const CABEZA: usize = 6;
/// Va a trozos y con pausas, unos 200 KB por segundo: de golpe llenaría la red y
/// el sonido tendría que esperar.
const TROZO: usize = 4 * 1024;
const PAUSA: Duration = Duration::from_millis(20);
/// Una que tarde más que esto se deja.
const PLAZO: Duration = Duration::from_secs(10);

impl Sesion {
    /// En la PC. Soltarla a medias la abandona: el celular tira lo que llegó.
    pub async fn enviar_caratula(&self, numero: u16, imagen: &[u8]) -> Result<(), Error> {
        if imagen.is_empty() || imagen.len() > MAX_CARATULA {
            return Err(Error::Formato("carátula"));
        }
        let mut envio = self.conexion.open_uni().await.map_err(perdida)?;
        // Si hay algo más esperando, va antes. Solo falla si ya se cerró.
        let _ = envio.set_priority(-1);
        let largo = imagen.len() as u32;
        let cabeza = [&numero.to_be_bytes()[..], &largo.to_be_bytes()].concat();
        envio.write_all(&cabeza).await.map_err(fallo)?;
        for trozo in imagen.chunks(TROZO) {
            envio.write_all(trozo).await.map_err(fallo)?;
            sleep(PAUSA).await;
        }
        envio.finish().map_err(fallo)
    }

    /// En el celular: la siguiente que llegue entera, con su número.
    pub async fn recibir_caratula(&self) -> Result<(u16, Vec<u8>), Error> {
        loop {
            let mut recibo = self.conexion.accept_uni().await.map_err(perdida)?;
            let Ok(Ok(mut bytes)) = timeout(PLAZO, recibo.read_to_end(CABEZA + MAX_CARATULA)).await else {
                continue;
            };
            let Some(&[n0, n1, l0, l1, l2, l3]) = bytes.first_chunk::<CABEZA>() else { continue };
            let largo = u32::from_be_bytes([l0, l1, l2, l3]) as usize;
            if largo != 0 && bytes.len() == CABEZA + largo {
                bytes.drain(..CABEZA);
                return Ok((u16::from_be_bytes([n0, n1]), bytes));
            }
        }
    }
}
