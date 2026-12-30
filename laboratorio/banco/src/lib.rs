//! Banco de pruebas: un tono viaja por el enlace seguro dentro de esta PC y
//! se reproduce, con pérdidas y relojes desfasados simulados. Aparte, mide
//! cuánto tarda la voz en volver tras un corte ([`corte`]) y cuántas pérdidas
//! dejan un hueco ([`oido`]).

pub mod corte;
pub mod oido;

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::codec::Codificador;
use audio::trama::Trama;
use audio::{FRECUENCIA, MUESTRAS};
use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::sesion::{Servidor, Sesion, conectar};
use pc::{Destino, Mezcla, TRAMA, Testigo, a_compas, abrir, cerrojo, prioridad};

use crate::corte::Puente;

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
    pub retraso: Retraso,
    pub bloque: u64,
    pub salida_ms: f64,
}

/// Desde que se genera la trama hasta que se entrega a la salida, en
/// milisegundos. No incluye lo que tarde el dispositivo de sonido.
#[derive(Debug, Default, Clone, Copy)]
pub struct Retraso {
    pub media: f64,
    pub p95: f64,
    pub menor: f64,
    pub mayor: f64,
}

/// Cuántas tramas tardaron cada milisegundo.
struct Retrasos {
    cuentas: Vec<u32>,
}

impl Retrasos {
    fn anotar(&mut self, ms: f64) {
        self.cuentas[(ms.round() as usize).min(TOPE_MS)] += 1;
    }

    fn resumir(&self) -> Retraso {
        let total: u64 = self.cuentas.iter().map(|c| u64::from(*c)).sum();
        if total == 0 {
            return Retraso::default();
        }
        let suma: u64 = self.cuentas.iter().enumerate().map(|(ms, c)| ms as u64 * u64::from(*c)).sum();
        let mut vistas = 0;
        let p95 = self.cuentas.iter().position(|c| {
            vistas += u64::from(*c);
            vistas * 100 >= total * 95
        });
        let hay = |c: &u32| *c > 0;
        Retraso {
            media: suma as f64 / total as f64,
            p95: p95.unwrap_or(TOPE_MS) as f64,
            menor: self.cuentas.iter().position(hay).unwrap_or(0) as f64,
            mayor: self.cuentas.iter().rposition(hay).unwrap_or(TOPE_MS) as f64,
        }
    }
}

fn informe(mezcla: &Mezcla, retrasos: &Mutex<Retrasos>) -> Informe {
    let e = mezcla.estado();
    Informe {
        nivel: e.nivel,
        objetivo: e.objetivo,
        factor: e.factor,
        sonadas: e.sonadas,
        perdidas: e.perdidas,
        vacios: e.vacios,
        retraso: cerrojo(retrasos).resumir(),
        bloque: e.bloque,
        salida_ms: e.salida_ms,
    }
}

/// La confianza del banco vive en una carpeta temporal que se borra al salir.
struct Temporal(PathBuf);

impl Temporal {
    fn nueva() -> std::io::Result<Temporal> {
        // Cada sesión, la suya: puede haber varias a la vez.
        static CUENTA: AtomicU32 = AtomicU32::new(0);
        let n = CUENTA.fetch_add(1, Ordering::Relaxed);
        let carpeta = std::env::temp_dir().join(format!("rustwaves-banco-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&carpeta)?;
        Ok(Temporal(carpeta))
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un celular y una PC conectados. Mientras haya sesión, todo tiene que vivir.
struct Enlace {
    cliente: Sesion,
    pc: Sesion,
    puente: Option<Puente>,
    servidor: Servidor,
    carpeta: Temporal,
}

async fn enlazar(con_puente: bool) -> Result<Enlace, Box<dyn Error>> {
    let carpeta = Temporal::nueva()?;
    let mut confianza = Confianza::cargar(&carpeta.0.join("confianza.txt"))?;
    // Ya en la lista: aquí no hay quien escriba su número.
    let yo = Identidad::nueva()?;
    confianza.recordar(yo.huella())?;
    let servidor = Servidor::abrir(Identidad::nueva()?, confianza, "127.0.0.1:0".parse()?)?;
    let i = servidor.invitar()?;
    let puente = if con_puente { Some(Puente::hacia(i.direccion)?) } else { None };
    let direccion = puente.as_ref().map_or(i.direccion, |p| p.direccion);
    let cliente = conectar(&yo, i.huella, direccion).await?;
    let pc = servidor.aceptar().await?;
    Ok(Enlace { cliente, pc, puente, servidor, carpeta })
}

/// Lleva al colchón lo que llega a la PC.
fn recibir(mezcla: &Arc<Mezcla>, pc: Sesion) -> tokio::task::JoinHandle<()> {
    let mezcla = mezcla.clone();
    tokio::spawn(async move {
        while let Ok(datos) = pc.recibir().await {
            if let Ok(trama) = Trama::leer(&datos) {
                cerrojo(&mezcla.colchon).meter(trama, mezcla.inicio.elapsed());
            }
        }
    })
}

/// xorshift: lo que sale al azar se repite igual en cada corrida.
struct Azar(u32);

impl Azar {
    fn siguiente(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// Codifica todas las tramas y después tira algunas, como hace la red: así la
/// que sigue a una perdida lleva su copia de reserva.
pub struct Emisor {
    codificador: Codificador,
    azar: Azar,
    perdida: u8,
}

impl Emisor {
    /// `perdida`: el porcentaje que se tira.
    pub fn nuevo(perdida: u8) -> Result<Emisor, audio::Error> {
        Ok(Emisor { codificador: Codificador::nuevo()?, azar: Azar(0x2545_f491), perdida })
    }

    /// `None` si esta se pierde.
    pub fn siguiente(&mut self, seq: u32, pcm: &[i16; MUESTRAS]) -> Result<Option<Trama>, audio::Error> {
        let carga = self.codificador.codificar(pcm)?;
        let llega = self.azar.siguiente() % 100 >= u32::from(self.perdida);
        Ok(llega.then_some(Trama { seq, carga }))
    }
}

type Generadas = Arc<Mutex<HashMap<u32, Instant>>>;

/// Hace de celular.
fn emitir(
    mezcla: &Mezcla,
    generadas: &Generadas,
    cliente: Sesion,
    perdida: u8,
    deriva: i32,
) -> Result<(), audio::Error> {
    prioridad::subir();
    let mut emisor = Emisor::nuevo(perdida)?;
    let periodo = TRAMA.div_f64(1.0 + f64::from(deriva) * 1e-6);
    let mut seq = 0u32;
    a_compas(mezcla, periodo, || {
        let pcm: [i16; MUESTRAS] = std::array::from_fn(|n| {
            let t = (u64::from(seq) * MUESTRAS as u64 + n as u64) as f64 / f64::from(FRECUENCIA);
            ((t * 440.0 * std::f64::consts::TAU).sin() * 8_000.0) as i16
        });
        cerrojo(generadas).insert(seq, Instant::now());
        if let Ok(Some(trama)) = emisor.siguiente(seq, &pcm) {
            let _ = cliente.enviar(Bytes::from(trama.codificar()));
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
    let Enlace { cliente, pc, servidor: _servidor, carpeta: _carpeta, .. } = enlazar(false).await?;
    let mezcla = Arc::new(Mezcla::nueva(CALENTAMIENTO));
    let generadas = Generadas::default();
    let retrasos = Arc::new(Mutex::new(Retrasos { cuentas: vec![0; TOPE_MS + 1] }));

    let receptor = recibir(&mezcla, pc);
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
        thread::spawn(move || emitir(&mezcla, &generadas, cliente, o.perdida, o.deriva))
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
