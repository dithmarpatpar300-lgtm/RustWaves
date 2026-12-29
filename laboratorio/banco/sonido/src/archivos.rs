//! Archivos inventados de la PC al celular, por la misma conexión que el sonido.
//! Es el único sentido que se puede ensayar: al revés, la PC los guardaría en las
//! Descargas de la persona y no hay cómo decirle otra carpeta.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use enlace::archivos::Resultado;
use enlace::envios::Fase;
use pc::envio::Pide;
use pc::motor::{Motor, Orden};
use rustwaves::traspaso;

use crate::Falla;
use crate::pareja::{Pareja, hasta};

const PLAZO: Duration = Duration::from_secs(10);
/// La fase dentro de lo que lee Kotlin (`traspaso::ver`), y la primera.
const FASE: usize = 7;
const MIRANDO: u8 = 0;

/// Cuenta lo que llega y comprueba que es lo que salió.
struct Sumidero {
    van: usize,
    bien: bool,
}

impl Write for Sumidero {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bien &= bytes.iter().enumerate().all(|(i, b)| *b == relleno(self.van + i));
        self.van += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn relleno(i: usize) -> u8 {
    (i * 7 % 251) as u8
}

/// Crea `cuantos` archivos de ese tamaño, con bytes que se pueden comprobar.
pub fn crear(carpeta: &Path, cuantos: usize, bytes: usize) -> std::io::Result<Vec<PathBuf>> {
    // Múltiplo de 251: cada trozo empieza igual.
    let trozo: Vec<u8> = (0..251 * 4096).map(relleno).collect();
    (0..cuantos)
        .map(|n| {
            let ruta = carpeta.join(format!("inventado-{n:03}.jpg"));
            let mut archivo = std::fs::File::create(&ruta)?;
            let mut falta = bytes;
            while falta > 0 {
                let este = falta.min(trozo.len());
                archivo.write_all(&trozo[..este])?;
                falta -= este;
            }
            Ok(ruta)
        })
        .collect()
}

pub struct Mandado {
    pub llegaron: usize,
    /// Los que llegaron con todos sus bytes como salieron.
    pub enteros: usize,
    pub bytes: u64,
    pub tardo: Duration,
}

/// Los manda y los acepta en el celular. Si `sigue` deja de cumplirse, lo cancela.
pub fn mandar(pareja: &Pareja, rutas: &[PathBuf], sigue: impl Fn() -> bool) -> Result<Mandado, Falla> {
    let motor: &Motor = pareja.motor.as_ref().ok_or("sin el motor no hay «Enviar»")?;
    let de_antes = motor.vista().envio.envio.map(|e| e.envio.n);
    motor.ordenar(Orden::Envio(Pide::Archivos(rutas.to_vec())));
    let salio = || motor.vista().envio.envio.is_some_and(|e| Some(e.envio.n) != de_antes);
    hasta("la PC prepara la lista", PLAZO, || salio() || motor.vista().envio.lista.is_some_and(|l| l.oferta.is_some()))?;
    if !salio() {
        // Más de tres: la persona lo confirma.
        motor.ordenar(Orden::Envio(Pide::Ofrecer));
    }
    let numero = || {
        let bytes = traspaso::ver();
        (bytes.get(FASE) == Some(&MIRANDO)).then(|| i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    hasta("la oferta llega al celular", PLAZO, || numero().is_some())?;
    let n = numero().ok_or("la oferta se fue")?;
    traspaso::presentar(n, traspaso::PREGUNTAR, 0);
    let desde = Instant::now();
    traspaso::contestar(n, Some(&(0..rutas.len() as i32).collect::<Vec<_>>()));

    // El hilo del disco del celular: lo que llega se cuenta y se tira.
    let disco = thread::spawn(move || {
        let (mut enteros, mut van) = (0, 0u64);
        loop {
            match traspaso::siguiente(n) {
                traspaso::FIN => return (enteros, van),
                traspaso::ESPERA => {}
                pieza => {
                    let (i, mut en) = (pieza & 0xFF, Sumidero { van: 0, bien: true });
                    let como = traspaso::escribir(n, i, &mut en);
                    van += en.van as u64;
                    enteros += usize::from(como == 0 && en.bien);
                    traspaso::guardado(n, i, como);
                }
            }
        }
    });
    while !disco.is_finished() {
        if !sigue() || desde.elapsed() > Duration::from_secs(120) {
            traspaso::cancelar(n);
        }
        thread::sleep(Duration::from_millis(20));
    }
    let tardo = desde.elapsed();
    let (enteros, bytes) = disco.join().map_err(|_| "falló el disco del celular")?;
    let acabo = || motor.vista().envio.envio.filter(|e| matches!(e.envio.fase, Fase::Fin(_)));
    hasta("la PC da el envío por acabado", PLAZO, || acabo().is_some())?;
    let fin = acabo().ok_or("el envío se fue")?;
    let llegaron = fin.envio.resultados.iter().filter(|r| **r == Some(Resultado::Guardado)).count();
    motor.ordenar(Orden::Envio(Pide::Visto(fin.envio.n)));
    traspaso::visto(n);
    hasta("los dos cierran el envío", PLAZO, || motor.vista().envio.envio.is_none() && traspaso::ver().is_empty())?;
    Ok(Mandado { llegaron, enteros, bytes, tardo })
}
