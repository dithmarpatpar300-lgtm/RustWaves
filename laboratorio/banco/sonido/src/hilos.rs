//! Los hilos que hacen de aparato: el micrófono y el altavoz del celular, y la
//! salida y la captura de la PC. Ninguno toca un aparato de sonido.

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::{FRECUENCIA, MUESTRAS, MUESTRAS_MUSICA};
use pc::captura::{EnMarcha, Entrega, Fuente, Guardia};
use pc::{EN_PANTALLA, Mezcla, Reproductor, TRAMA, Testigo, cerrojo, prioridad};
use rustwaves::puerta;

use crate::Falla;
use crate::musica::ReproductorMusica;
use crate::pareja::Pareja;
use crate::sistema;

pub static RELOJ: LazyLock<Instant> = LazyLock::new(Instant::now);

fn ahora_us() -> u64 {
    RELOJ.elapsed().as_micros() as u64
}

fn us(cuanto: Duration) -> f32 {
    cuanto.as_secs_f32() * 1e6
}

/// En qué parte de la tanda se está: (cuenta, ronda, escenario).
static ESCENA: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Escena {
    /// Los primeros segundos de cada escenario no cuentan.
    pub cuenta: bool,
    pub ronda: u8,
    pub cual: u8,
}

impl Escena {
    pub fn poner(self) {
        ESCENA.store(u32::from(self.cuenta) << 16 | u32::from(self.ronda) << 8 | u32::from(self.cual), Relaxed);
    }

    pub fn ahora() -> Escena {
        let n = ESCENA.load(Relaxed);
        Escena { cuenta: n >> 16 != 0, ronda: (n >> 8) as u8, cual: n as u8 }
    }
}

/// Lo que encontró el hilo de sonido al ir a sacar una trama.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Que {
    #[default]
    Suena,
    Perdida,
    /// No había nada: se disimula.
    Vacio,
    /// Se quedó sin nada más de 50 ms y espera a juntar otra vez.
    Espera,
}

/// Un turno del hilo de sonido: 10 ms.
#[derive(Clone, Copy, Default)]
pub struct Turno {
    pub ms: f64,
    pub escena: Escena,
    /// Cuánto después de su hora despertó el hilo.
    pub tarde: f32,
    /// Lo que esperó por el candado del colchón.
    pub candado: f32,
    /// En la música, lo que esperó por el candado de las ondas.
    pub ondas: f32,
    pub llenar: f32,
    pub nivel: u16,
    pub objetivo: u16,
    pub que: Que,
    /// Según las cifras del programa, en este turno (solo la voz las tiene).
    pub vacios: u16,
    pub perdidas: u16,
    /// Desde que se generó hasta que se entrega, en ms; 0, no se sabe.
    pub retraso: f32,
}

pub type Turnos = Arc<Mutex<Vec<Turno>>>;

/// Con sitio de sobra: el hilo de sonido no pide memoria mientras se mide.
pub fn turnos() -> Turnos {
    Arc::new(Mutex::new(Vec::with_capacity(20_000)))
}

/// Lo que anota un hilo se guarda donde diga quien lo lanza.
pub trait Anota: FnMut(Turno) + Send + 'static {}
impl<F: FnMut(Turno) + Send + 'static> Anota for F {}

/// Adivina por fuera lo que hará `Colchon::sacar`, con sus mismas reglas.
#[derive(Default)]
struct Ojo {
    seguidos: u8,
    sonando: bool,
}

impl Ojo {
    fn mirar(&mut self, nivel: usize, objetivo: usize, falta: bool) -> Que {
        if nivel == 0 {
            // `DISIMULO` en colchon.rs.
            if self.sonando && self.seguidos < 5 {
                self.seguidos += 1;
                return Que::Vacio;
            }
            self.sonando = false;
            return Que::Espera;
        }
        self.seguidos = 0;
        if !self.sonando {
            self.sonando = nivel >= objetivo;
            return if self.sonando { Que::Suena } else { Que::Espera };
        }
        if falta { Que::Perdida } else { Que::Suena }
    }
}

/// Llama a `paso` cada 10 ms como `pc::a_compas`, diciéndole lo tarde que va.
fn a_compas(sigue: &AtomicBool, paso: impl FnMut(Instant, f32)) {
    a_compas_con(prioridad::subir, sigue, paso);
}

fn a_compas_con(subir: fn() -> bool, sigue: &AtomicBool, mut paso: impl FnMut(Instant, f32)) {
    if !subir() {
        eprintln!("Ojo: Windows no dio prioridad de sonido a un hilo; sus cifras saldrán peores.");
    }
    let mut proximo = Instant::now();
    while sigue.load(Relaxed) {
        let ahora = Instant::now();
        paso(ahora, us(ahora.saturating_duration_since(proximo)));
        proximo += TRAMA;
        thread::sleep(proximo.saturating_duration_since(Instant::now()));
    }
}

/// Los hilos en marcha; al soltarlos se paran y se les espera.
pub struct Hilos {
    pub sigue: Arc<AtomicBool>,
    hilos: Vec<thread::JoinHandle<()>>,
}

impl Hilos {
    pub fn nuevos() -> Hilos {
        LazyLock::force(&RELOJ);
        Hilos { sigue: Arc::new(AtomicBool::new(true)), hilos: Vec::new() }
    }

    pub fn lanzar(&mut self, que: impl FnOnce(&AtomicBool) + Send + 'static) {
        let sigue = self.sigue.clone();
        self.hilos.push(thread::spawn(move || que(&sigue)));
    }
}

impl Drop for Hilos {
    fn drop(&mut self) {
        self.sigue.store(false, Relaxed);
        for hilo in self.hilos.drain(..) {
            let _ = hilo.join();
        }
    }
}

// ---- La voz: del celular a la PC ----

/// Cuándo salió cada trama de voz, por su número; las últimas 40 s.
static SALIO: [AtomicU64; 4096] = [const { AtomicU64::new(0) }; 4096];
/// Lo que tardó la última que sonó, en µs.
static TARDO: AtomicU64 = AtomicU64::new(0);

/// El micrófono del celular. `atasco`: cada 2 s se calla esos ms y luego manda
/// todo de golpe, para comprobar que el medidor lo ve.
pub fn microfono(hilos: &mut Hilos, pareja: &Arc<Pareja>, atasco: Duration) {
    let (pareja, voz) = (pareja.clone(), banco::oido::voz());
    hilos.lanzar(move |sigue| {
        let (mut seq, mut turno) = (0usize, 0usize);
        a_compas(sigue, |_, _| {
            turno += 1;
            if !atasco.is_zero() && turno % 200 == 0 {
                thread::sleep(atasco);
            }
            // Sin conexión no se numera: el celular tampoco.
            if !pareja.conectado() {
                return;
            }
            SALIO[seq % SALIO.len()].store(ahora_us(), Relaxed);
            puerta::enviar(pareja.celular(), &voz[seq % voz.len()]);
            seq += 1;
        });
    });
}

/// La salida de la voz en la PC: el `Reproductor` de verdad, a la hora en que lo
/// llamaría Windows. Lo que suena se tira.
pub fn salida_de_voz(hilos: &mut Hilos, mezcla: &Arc<Mezcla>, mut anota: impl Anota) -> Result<(), Falla> {
    let testigo: Testigo = Box::new(|seq, en_cola_ms| {
        let salio = SALIO[seq as usize % SALIO.len()].load(Relaxed);
        TARDO.store(ahora_us().saturating_sub(salio) + (en_cola_ms * 1000.0) as u64, Relaxed);
    });
    let mut reproductor = Reproductor::nuevo(mezcla.clone(), FRECUENCIA, Some(testigo))?;
    let mezcla = mezcla.clone();
    hilos.lanzar(move |sigue| {
        let (mut ojo, mut bloque, mut antes) = (Ojo::default(), [0.0f32; MUESTRAS], mezcla.estado());
        a_compas(sigue, |inicio, tarde| {
            TARDO.store(0, Relaxed);
            let colchon = cerrojo(&mezcla.colchon);
            let candado = us(inicio.elapsed());
            let (nivel, objetivo, falta) = (colchon.nivel(), colchon.objetivo(), colchon.proxima().is_none());
            drop(colchon);
            let llena = Instant::now();
            reproductor.llenar(&mut bloque);
            let llenar = us(llena.elapsed());
            let ahora = mezcla.estado();
            anota(Turno {
                ms: ahora_us() as f64 / 1000.0,
                escena: Escena::ahora(),
                tarde,
                candado,
                ondas: 0.0,
                llenar,
                nivel: nivel as u16,
                objetivo: objetivo as u16,
                que: ojo.mirar(nivel, objetivo, falta),
                vacios: (ahora.vacios - antes.vacios) as u16,
                perdidas: (ahora.perdidas - antes.perdidas) as u16,
                retraso: TARDO.load(Relaxed) as f32 / 1000.0,
            });
            antes = ahora;
        });
    });
    Ok(())
}

// ---- La música, en los dos sentidos ----

/// Música inventada: un acorde suave y, cada tantas tramas, un golpe fuerte de 10
/// ms que sirve para medir cuánto tarda en llegar.
pub struct Acorde {
    fondo: Vec<[i16; MUESTRAS_MUSICA]>,
    golpe: [i16; MUESTRAS_MUSICA],
    cada: usize,
    van: usize,
}

/// Cuándo salió el último golpe.
static GOLPE: AtomicU64 = AtomicU64::new(0);
/// Lo que separa al golpe del acorde, de 0 a 1 y con el volumen de fábrica.
const FUERTE: f32 = 0.25;

impl Acorde {
    pub fn nuevo(cada: usize) -> Acorde {
        let onda = |hz: f64, n: usize| (TAU * hz * n as f64 / f64::from(FRECUENCIA)).sin();
        let trama = |suena: &dyn Fn(usize) -> f64| std::array::from_fn(|i| suena(i / 2) as i16);
        // Con frecuencias enteras, un segundo se repite sin saltos.
        let fondo = (0..100)
            .map(|k| trama(&|n| [220.0, 277.0, 330.0, 1760.0].map(|hz| onda(hz, k * MUESTRAS + n)).iter().sum::<f64>() * 700.0))
            .collect();
        Acorde { fondo, golpe: trama(&|n| onda(1000.0, n) * 22_000.0), cada, van: 0 }
    }

    /// La trama que toca. Si es un golpe, anota la hora.
    pub fn trama(&mut self) -> &[i16; MUESTRAS_MUSICA] {
        self.van += 1;
        if self.van.is_multiple_of(self.cada) {
            GOLPE.store(ahora_us(), Relaxed);
            return &self.golpe;
        }
        &self.fondo[self.van % self.fondo.len()]
    }
}

/// Oye llegar los golpes.
#[derive(Default)]
struct Oido {
    /// La hora de salida del último que se oyó.
    oido: u64,
}

impl Oido {
    /// En qué muestra (por lado) empieza un golpe que no se había oído y cuánto
    /// tardó, en ms; 0, ninguno.
    fn oir(&mut self, inicio_us: u64, muestras: impl Iterator<Item = f32>) -> f32 {
        let salio = GOLPE.load(Relaxed);
        if salio == self.oido {
            return 0.0;
        }
        let Some(donde) = muestras.step_by(2).position(|m| m.abs() > FUERTE) else { return 0.0 };
        self.oido = salio;
        (inicio_us.saturating_sub(salio)) as f32 / 1000.0 + donde as f32 / 48.0
    }
}

/// La app del celular que copia lo que suena en él.
pub fn musica_del_celular(hilos: &mut Hilos, pareja: &Arc<Pareja>) {
    let (pareja, mut acorde) = (pareja.clone(), Acorde::nuevo(100));
    hilos.lanzar(move |sigue| {
        a_compas(sigue, |_, _| {
            puerta::enviar_musica(pareja.celular(), acorde.trama());
        });
    });
}

/// La salida de la música en la PC: el `ReproductorMusica` de verdad.
pub fn salida_de_musica(hilos: &mut Hilos, mezcla: &Arc<Mezcla>, mut anota: impl Anota) -> Result<(), Falla> {
    let mut reproductor = ReproductorMusica::nuevo(mezcla.clone(), FRECUENCIA)?;
    let mezcla = mezcla.clone();
    hilos.lanzar(move |sigue| {
        let (mut ojo, mut oido, mut bloque) = (Ojo::default(), Oido::default(), [0.0f32; MUESTRAS_MUSICA]);
        a_compas(sigue, |inicio, tarde| {
            let inicio_us = ahora_us();
            let colchon = cerrojo(&mezcla.colchon_musica);
            let candado = us(inicio.elapsed());
            let (nivel, objetivo, falta) = (colchon.nivel(), colchon.objetivo(), colchon.proxima().is_none());
            drop(colchon);
            let mira = Instant::now();
            // Toma el candado de las ondas y copia 24 bytes: lo que tarde es espera.
            std::hint::black_box(mezcla.onda_pc());
            let (ondas, llena) = (us(mira.elapsed()), Instant::now());
            reproductor.llenar(&mut bloque);
            let llenar = us(llena.elapsed());
            anota(Turno {
                ms: ahora_us() as f64 / 1000.0,
                escena: Escena::ahora(),
                tarde,
                candado,
                ondas,
                llenar,
                nivel: nivel as u16,
                objetivo: objetivo as u16,
                que: ojo.mirar(nivel, objetivo, falta),
                retraso: oido.oir(inicio_us, bloque.iter().copied()),
                ..Turno::default()
            });
        });
    });
    Ok(())
}

/// Lo que tarda la PC en comprimir y mandar cada 10 ms de su sonido.
pub static ENTREGAS: Mutex<Vec<(Escena, f32)>> = Mutex::new(Vec::new());
/// Si se anota en [`ENTREGAS`]: en la prueba larga crecería sin fin.
pub static ANOTAR_ENTREGAS: AtomicBool = AtomicBool::new(false);

struct Falsa(Arc<AtomicBool>);

impl EnMarcha for Falsa {}

impl Drop for Falsa {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

/// Lo que suena en la PC, inventado: nunca se captura lo de verdad.
pub fn capturar(_: &Fuente, mut entrega: Entrega) -> Result<Guardia, String> {
    let sigue = Arc::new(AtomicBool::new(true));
    let suya = sigue.clone();
    thread::spawn(move || {
        let mut acorde = Acorde::nuevo(40);
        // `prioridad::subir` deja un asa de Windows abierta por cada hilo. En la
        // prueba larga nace uno por conexión, y esas asas serían de este medidor.
        let subir = if ANOTAR_ENTREGAS.load(Relaxed) { prioridad::subir } else { sistema::adelantarse };
        a_compas_con(subir, &suya, |_, _| {
            let trama = acorde.trama();
            let desde = Instant::now();
            entrega(trama, &[]);
            if ANOTAR_ENTREGAS.load(Relaxed) {
                cerrojo(&ENTREGAS).push((Escena::ahora(), us(desde.elapsed())));
            }
        });
    });
    Ok(Box::new(Falsa(sigue)))
}

/// El altavoz del celular: gasta 10 ms en cada turno y pide más cuando le falta,
/// como `Parlante.kt` con su pista.
pub fn altavoz_del_celular(hilos: &mut Hilos, pareja: &Arc<Pareja>, mut anota: impl Anota) {
    let pareja = pareja.clone();
    hilos.lanzar(move |sigue| {
        let (mut oido, mut trozo, mut cola, mut sonaba) = (Oido::default(), [0i16; 2 * MUESTRAS_MUSICA], 0usize, false);
        a_compas(sigue, |_, tarde| {
            let desde = Instant::now();
            let mut retraso = 0.0f32;
            while cola < MUESTRAS_MUSICA {
                let inicio_us = ahora_us();
                let n = puerta::sonido(pareja.celular(), &mut trozo);
                if n == 0 {
                    break;
                }
                let llego = oido.oir(inicio_us, trozo[..n].iter().map(|m| f32::from(*m) / 32_768.0));
                if llego > 0.0 {
                    // Más lo que la pista tenía por delante.
                    retraso = llego + cola as f32 / 96.0;
                }
                cola += n;
            }
            let hay = cola >= MUESTRAS_MUSICA;
            cola = cola.saturating_sub(MUESTRAS_MUSICA);
            let que = match (hay, sonaba) {
                (true, _) => Que::Suena,
                (false, true) => Que::Vacio,
                (false, false) => Que::Espera,
            };
            sonaba = hay;
            anota(Turno {
                ms: ahora_us() as f64 / 1000.0,
                escena: Escena::ahora(),
                tarde,
                llenar: us(desde.elapsed()),
                que,
                retraso,
                ..Turno::default()
            });
        });
    });
}

// ---- La ventana ----

/// Lo que esperó la ventana en un cuadro, en µs: la vista, la onda y todo junto.
pub type Cuadros = Arc<Mutex<Vec<(Escena, [f32; 3])>>>;

/// Hace de ventana: 60 veces por segundo, sin prioridad, pide lo que piden
/// `ventana/mod.rs` y `ventana/parlante.rs`. No dibuja.
pub fn ventana(hilos: &mut Hilos, pareja: &Arc<Pareja>, abierta: &Arc<AtomicBool>, cuadros: Option<Cuadros>) {
    let (pareja, abierta) = (pareja.clone(), abierta.clone());
    hilos.lanzar(move |sigue| {
        let mut onda = Box::new([0.0f32; EN_PANTALLA]);
        while sigue.load(Relaxed) {
            let desde = Instant::now();
            if abierta.load(Relaxed) {
                let mezcla = &pareja.mezcla;
                std::hint::black_box(pareja.vista());
                let vista = us(desde.elapsed());
                let mira = Instant::now();
                cerrojo(&mezcla.muestras).copiar(&mut onda);
                let de_la_onda = us(mira.elapsed());
                mezcla.mirar();
                std::hint::black_box((mezcla.modo(), mezcla.escucha(), mezcla.senal(), mezcla.voz(), mezcla.estado()));
                std::hint::black_box((mezcla.onda_pc(), mezcla.lista_de_apps(), mezcla.onda_app(1), mezcla.por_app()));
                std::hint::black_box((&onda, mezcla.onda_del_celular()));
                if let Some(cuadros) = &cuadros {
                    cerrojo(cuadros).push((Escena::ahora(), [vista, de_la_onda, us(desde.elapsed())]));
                }
            }
            thread::sleep(Duration::from_micros(16_667).saturating_sub(desde.elapsed()));
        }
    });
}

/// Para comprobar el medidor: retiene el candado de los dos colchones 3 ms de cada
/// 50.
pub fn estorbo(hilos: &mut Hilos, mezcla: &Arc<Mezcla>) {
    let mezcla = mezcla.clone();
    hilos.lanzar(move |sigue| {
        while sigue.load(Relaxed) {
            let retenidos = (cerrojo(&mezcla.colchon), cerrojo(&mezcla.colchon_musica));
            let desde = Instant::now();
            while desde.elapsed() < Duration::from_millis(3) {
                std::hint::spin_loop();
            }
            drop(retenidos);
            thread::sleep(Duration::from_millis(47));
        }
    });
}
