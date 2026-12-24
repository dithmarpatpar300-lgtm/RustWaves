//! Banco de pruebas: un tono viaja por el enlace seguro dentro de esta PC y
//! se reproduce, con pérdidas y relojes desfasados simulados.

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::codec::Codificador;
use audio::trama::Trama;
use audio::{FRECUENCIA, MUESTRAS};
use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar};
use pc::{Destino, Mezcla, TRAMA, Testigo, a_compas, abrir, cerrojo, prioridad};

/// Lo del arranque no cuenta.
const CALENTAMIENTO: Duration = Duration::from_secs(5);
/// Retrasos de más de esto se anotan como esto.
const TOPE_MS: usize = 2_000;

#[derive(Clone, Copy)]
pub struct Opciones {
    /// Porcentaje de paquetes que se tiran.
    pub perdida: u8,
    /// Cuánto va más rápido el emisor, en partes por millón.
    pub deriva: i32,
    pub segundos: u64,
    /// Sin dispositivo de sonido.
    pub mudo: bool,
    /// Ocupa todos los núcleos mientras corre.
    pub carga: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Informe {
    pub nivel: u64,
    pub objetivo: u64,
    pub factor: f64,
    pub sonadas: u64,
    pub perdidas: u64,
    pub vacios: u64,
    /// Desde que se genera la trama hasta que se entrega a la salida. No
    /// incluye lo que tarde el dispositivo de sonido.
    pub media_ms: f64,
    pub p95_ms: f64,
    pub bloque: u64,
    pub salida_ms: f64,
}

/// Cuántas tramas tardaron cada milisegundo.
struct Retrasos {
    cuentas: Vec<u32>,
}

impl Retrasos {
    fn anotar(&mut self, ms: f64) {
        self.cuentas[(ms.round() as usize).min(TOPE_MS)] += 1;
    }

    /// Media y percentil 95.
    fn resumir(&self) -> (f64, f64) {
        let total: u64 = self.cuentas.iter().map(|c| u64::from(*c)).sum();
        if total == 0 {
            return (0.0, 0.0);
        }
        let suma: u64 = self.cuentas.iter().enumerate().map(|(ms, c)| ms as u64 * u64::from(*c)).sum();
        let mut vistas = 0;
        let p95 = self.cuentas.iter().position(|c| {
            vistas += u64::from(*c);
            vistas * 100 >= total * 95
        });
        (suma as f64 / total as f64, p95.unwrap_or(TOPE_MS) as f64)
    }
}

fn informe(mezcla: &Mezcla, retrasos: &Mutex<Retrasos>) -> Informe {
    let e = mezcla.estado();
    let (media_ms, p95_ms) = cerrojo(retrasos).resumir();
    Informe {
        nivel: e.nivel,
        objetivo: e.objetivo,
        factor: e.factor,
        sonadas: e.sonadas,
        perdidas: e.perdidas,
        vacios: e.vacios,
        media_ms,
        p95_ms,
        bloque: e.bloque,
        salida_ms: e.salida_ms,
    }
}

/// La confianza del banco vive en una carpeta temporal que se borra al salir.
struct Temporal(PathBuf);

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn enlazar(carpeta: &Temporal) -> Result<(Servidor, Sesion, Sesion), Box<dyn Error>> {
    let confianza = Confianza::cargar(&carpeta.0.join("confianza.txt"))?;
    let servidor = Servidor::abrir(Identidad::nueva()?, confianza, "127.0.0.1:0".parse()?)?;
    let i = servidor.invitar()?;
    let yo = Identidad::nueva()?;
    let cliente = conectar(&yo, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await?;
    let pc = servidor.aceptar().await?;
    Ok((servidor, cliente, pc))
}

type Generadas = Arc<Mutex<HashMap<u32, Instant>>>;

/// Hace de celular.
fn emitir(mezcla: &Mezcla, generadas: &Generadas, cliente: Sesion, o: Opciones) -> Result<(), audio::Error> {
    prioridad::subir();
    let mut codificador = Codificador::nuevo()?;
    let periodo = TRAMA.div_f64(1.0 + f64::from(o.deriva) * 1e-6);
    let mut seq = 0u32;
    let mut azar = 0x2545_f491u32;
    a_compas(mezcla, periodo, || {
        let pcm: [i16; MUESTRAS] = std::array::from_fn(|n| {
            let t = (u64::from(seq) * MUESTRAS as u64 + n as u64) as f64 / f64::from(FRECUENCIA);
            ((t * 440.0 * std::f64::consts::TAU).sin() * 8_000.0) as i16
        });
        cerrojo(generadas).insert(seq, Instant::now());
        // xorshift: las pérdidas se repiten igual en cada corrida.
        azar ^= azar << 13;
        azar ^= azar >> 17;
        azar ^= azar << 5;
        if azar % 100 >= u32::from(o.perdida)
            && let Ok(carga) = codificador.codificar(&pcm)
        {
            let _ = cliente.enviar(Bytes::from(Trama { seq, carga }.codificar()));
        }
        seq = seq.wrapping_add(1);
    });
    Ok(())
}

/// Un hilo por núcleo haciendo cuentas, a prioridad normal.
fn ocupar(mezcla: &Arc<Mezcla>) -> Vec<thread::JoinHandle<()>> {
    let nucleos = thread::available_parallelism().map_or(4, |n| n.get());
    (0..nucleos)
        .map(|_| {
            let mezcla = mezcla.clone();
            thread::spawn(move || {
                let mut x = 0u64;
                while !mezcla.fin.load(Ordering::Relaxed) {
                    x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(1));
                }
            })
        })
        .collect()
}

/// Corre el banco y llama a `cada_segundo` con las cifras del momento.
/// Necesita el entorno de [`pc::prioridad::entorno`] para que la red tenga
/// prioridad.
pub async fn correr(o: Opciones, mut cada_segundo: impl FnMut(&Informe)) -> Result<Informe, Box<dyn Error>> {
    let carpeta = Temporal(std::env::temp_dir().join(format!("rustwaves-banco-{}", std::process::id())));
    std::fs::create_dir_all(&carpeta.0)?;
    let (_servidor, cliente, sesion) = enlazar(&carpeta).await?;
    let mezcla = Arc::new(Mezcla::nueva(CALENTAMIENTO));
    let generadas = Generadas::default();
    let retrasos = Arc::new(Mutex::new(Retrasos { cuentas: vec![0; TOPE_MS + 1] }));

    let receptor = {
        let mezcla = mezcla.clone();
        tokio::spawn(async move {
            while let Ok(datos) = sesion.recibir().await {
                if let Ok(trama) = Trama::leer(&datos) {
                    cerrojo(&mezcla.colchon).meter(trama, mezcla.inicio.elapsed());
                }
            }
        })
    };
    let testigo: Testigo = {
        let (generadas, retrasos) = (generadas.clone(), retrasos.clone());
        Box::new(move |seq, en_cola_ms| {
            if let Some(g) = cerrojo(&generadas).remove(&seq) {
                cerrojo(&retrasos).anotar(g.elapsed().as_secs_f64() * 1000.0 + en_cola_ms);
            }
        })
    };
    let destino = if o.mudo { Destino::Muda } else { Destino::Altavoz };
    let altavoz = abrir(&mezcla, destino, Some(testigo))?;
    let ocupados = if o.carga { ocupar(&mezcla) } else { Vec::new() };
    let emisor = {
        let (mezcla, generadas) = (mezcla.clone(), generadas.clone());
        thread::spawn(move || emitir(&mezcla, &generadas, cliente, o))
    };

    for _ in 0..o.segundos {
        tokio::time::sleep(Duration::from_secs(1)).await;
        cada_segundo(&informe(&mezcla, &retrasos));
    }
    let resultado = informe(&mezcla, &retrasos);
    mezcla.fin.store(true, Ordering::Relaxed);
    drop(altavoz);
    emisor.join().map_err(|_| "el emisor falló")??;
    for hilo in ocupados {
        hilo.join().map_err(|_| "un hilo de carga falló")?;
    }
    receptor.abort();
    Ok(resultado)
}
