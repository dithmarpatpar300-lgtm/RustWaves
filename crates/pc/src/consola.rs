//! Escribir sin esperar. En la consola de Windows, un clic selecciona texto y
//! congela quien escriba; ni el sonido ni la red pueden quedarse ahí.

use std::io::Write;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;

/// Líneas que se guardan mientras la consola no escribe; las demás se pierden.
const EN_ESPERA: usize = 64;

#[derive(Clone)]
pub struct Consola(SyncSender<String>);

impl Consola {
    pub fn nueva(mut destino: impl Write + Send + 'static) -> Consola {
        let (envia, recibe) = sync_channel::<String>(EN_ESPERA);
        thread::spawn(move || {
            for linea in recibe {
                let _ = writeln!(destino, "{linea}");
                let _ = destino.flush();
            }
        });
        Consola(envia)
    }

    pub fn decir(&self, linea: impl Into<String>) {
        let _ = self.0.try_send(linea.into());
    }
}
