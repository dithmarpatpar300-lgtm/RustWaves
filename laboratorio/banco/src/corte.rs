//! `--corte`: la red se va y vuelve, y se mide cuánto tarda la voz del celular
//! en volver a sonar en la PC. Cuentan la red y el colchón.

use std::error::Error;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use pc::{Destino, Mezcla, Testigo, abrir, cerrojo};
use tokio::time::sleep;

use crate::{Enlace, Generadas, emitir, enlazar, recibir};

const CALENTAMIENTO: Duration = Duration::from_secs(3);
/// Lo que se espera a que vuelva la voz.
pub const ESPERA: Duration = Duration::from_secs(5);
/// Cuánto más tarde se corta cada sesión, en milisegundos: lo que tarda en
/// volver depende del momento en que la pille el corte.
const DESFASES: [u64; 3] = [0, 300, 700];

/// Un cable UDP entre el celular y la PC que, cortado, tira todo lo que pasa.
pub struct Puente {
    pub direccion: SocketAddr,
    cortado: Arc<AtomicBool>,
    fin: Arc<AtomicBool>,
}

impl Puente {
    /// Corta el cable, o lo une.
    pub fn cortar(&self, cortado: bool) {
        self.cortado.store(cortado, Ordering::Relaxed);
    }

    pub fn hacia(pc: SocketAddr) -> std::io::Result<Puente> {
        let abrir = || {
            let s = UdpSocket::bind("127.0.0.1:0")?;
            s.set_read_timeout(Some(Duration::from_millis(50)))?;
            std::io::Result::Ok(Arc::new(s))
        };
        let (fuera, dentro) = (abrir()?, abrir()?);
        let (cortado, fin) = (Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
        let celular = Arc::new(Mutex::new(None));
        for (de, a, sube) in [(&fuera, &dentro, true), (&dentro, &fuera, false)] {
            let (de, a, celular) = (de.clone(), a.clone(), celular.clone());
            let (cortado, fin) = (cortado.clone(), fin.clone());
            thread::spawn(move || {
                let mut datos = [0; 2048];
                while !fin.load(Ordering::Relaxed) {
                    let Ok((n, origen)) = de.recv_from(&mut datos) else { continue };
                    if sube {
                        *cerrojo(&celular) = Some(origen);
                    }
                    let destino = if sube { Some(pc) } else { *cerrojo(&celular) };
                    if let Some(destino) = destino.filter(|_| !cortado.load(Ordering::Relaxed)) {
                        let _ = a.send_to(&datos[..n], destino);
                    }
                }
            });
        }
        Ok(Puente { direccion: fuera.local_addr()?, cortado, fin })
    }
}

impl Drop for Puente {
    /// Los hilos terminan solos: esperarlos aquí frenaría a las otras sesiones.
    fn drop(&mut self) {
        self.fin.store(true, Ordering::Relaxed);
    }
}

/// Una sesión con su corte. `None`: la voz no volvió.
async fn sesion(corte: Duration, desfase: u64) -> Result<Option<Duration>, Box<dyn Error>> {
    let Enlace { cliente, pc, puente, carpeta: _carpeta, servidor: _servidor } = enlazar(true).await?;
    let puente = puente.ok_or("falta el puente")?;
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    let generadas = Generadas::default();
    let (vuelta, primera) = (Arc::<OnceLock<Instant>>::default(), Arc::<OnceLock<Duration>>::default());

    let testigo: Testigo = {
        let (generadas, vuelta, primera) = (generadas.clone(), vuelta.clone(), primera.clone());
        Box::new(move |seq, en_cola_ms| {
            let Some(vuelve) = vuelta.get() else { return };
            // Lo generado antes de volver la red ya es viejo: no cuenta.
            if cerrojo(&generadas).get(&seq).is_some_and(|g| g > vuelve) {
                let _ = primera.set(vuelve.elapsed() + Duration::from_secs_f64(en_cola_ms / 1000.0));
            }
        })
    };
    let receptor = recibir(&mezcla, pc);
    let _salida = abrir(&mezcla, Destino::Muda, Some(testigo))?;
    {
        let (mezcla, generadas) = (mezcla.clone(), generadas.clone());
        thread::spawn(move || emitir(&mezcla, &generadas, cliente, 0, 0));
    }

    sleep(CALENTAMIENTO + Duration::from_millis(desfase)).await;
    if mezcla.estado().sonadas == 0 {
        return Err("no sonaba nada antes del corte".into());
    }
    puente.cortado.store(true, Ordering::Relaxed);
    sleep(corte).await;
    puente.cortado.store(false, Ordering::Relaxed);
    let vuelve = *vuelta.get_or_init(Instant::now);
    while primera.get().is_none() && vuelve.elapsed() < ESPERA {
        sleep(Duration::from_millis(10)).await;
    }
    mezcla.fin.store(true, Ordering::Relaxed);
    receptor.abort();
    Ok(primera.get().copied())
}

/// Corta tres sesiones a la vez y devuelve lo que tardó cada una en volver, de
/// menos a más. `None`, y al final: no volvió en [`ESPERA`].
pub async fn correr(corte: Duration) -> Result<[Option<Duration>; 3], Box<dyn Error>> {
    let [a, b, c] = DESFASES.map(|d| sesion(corte, d));
    let (a, b, c) = tokio::try_join!(a, b, c)?;
    let mut tardaron = [a, b, c];
    tardaron.sort_by_key(|t| t.unwrap_or(Duration::MAX));
    Ok(tardaron)
}
