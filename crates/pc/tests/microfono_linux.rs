//! El micrófono propio de verdad, contra el servidor de sonido de la sesión.
//! Lo crea y lo quita, así que se corre a mano y sin otro RustWaves abierto:
//! `cargo test -p pc --test microfono_linux -- --ignored --nocapture --test-threads 1`.
//! El sonido es un tono generado; lo que graba `parec` se mide en memoria y no
//! se escribe en ningún archivo.
#![cfg(target_os = "linux")]

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::codec::Codificador;
use audio::trama::Trama;
use audio::{FRECUENCIA, MUESTRAS};
use enlace::estado::Modo;
use pc::motor::{Motor, Opciones, Orden, Oyente};
use pc::{CABLE, Destino, Mezcla, TRAMA, a_compas, abrir, cerrojo};

const TONO: f32 = 1_000.0;
const AMPLITUD: f32 = 12_000.0;
/// Por encima, hay tono; una grabación callada queda muy por debajo.
const SE_OYE: f64 = 500.0;
const CALLADO: f64 = 30.0;

fn pactl(orden: &[&str]) -> String {
    let salida = Command::new("pactl").env("LC_ALL", "C").args(orden).output().expect("pactl");
    String::from_utf8_lossy(&salida.stdout).into_owned()
}

/// Cuántos módulos de RustWaves hay: la salida muda y el micrófono.
fn modulos() -> (usize, usize) {
    let lista = pactl(&["list", "short", "modules"]);
    let con = |que: &str| lista.lines().filter(|l| l.split_whitespace().any(|p| p == que)).count();
    (con("sink_name=rustwaves_interno"), con("source_name=rustwaves"))
}

fn carpeta(nombre: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rustwaves-microfono-{nombre}-{}", std::process::id()))
}

fn arrancar(nombre: &str) -> Motor {
    let ip = Some("127.0.0.1".parse().unwrap());
    let opciones = Opciones { salida: None, ip, carpeta: carpeta(nombre), escondida: false };
    let oyente = Oyente { cambio: Box::new(|| {}), decir: Box::new(|l| println!("  motor: {l}")) };
    Motor::arrancar(opciones, oyente).expect("el motor no arrancó")
}

/// Mete tonos en el colchón como si llegaran del celular, mientras `suena`.
/// Devuelve el número de la primera trama de cada tramo que suena.
fn hablar(mezcla: Arc<Mezcla>, suena: impl Fn(u32) -> bool + Send + 'static) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut codificador = Codificador::nuevo().unwrap();
        let (mut seq, mut n) = (0u32, 0usize);
        let suya = mezcla.clone();
        a_compas(&mezcla, TRAMA, || {
            let alto = if suena(seq) { AMPLITUD } else { 0.0 };
            let pcm: [i16; MUESTRAS] = std::array::from_fn(|i| {
                let t = (n + i) as f32 / FRECUENCIA as f32;
                ((t * TONO * std::f32::consts::TAU).sin() * alto) as i16
            });
            n += MUESTRAS;
            let carga = codificador.codificar(&pcm).unwrap();
            cerrojo(&suya.colchon).meter(Trama { seq, carga }, suya.inicio.elapsed());
            seq += 1;
        });
    })
}

/// Lo que va grabando `parec` de `fuente`, con la hora a la que llega cada trozo.
struct Grabacion {
    proceso: std::process::Child,
    trozos: Receiver<(Instant, Vec<i16>)>,
}

impl Grabacion {
    fn de(fuente: &str) -> Grabacion {
        let mut proceso = Command::new("parec")
            .args(["--device", fuente, "--format=s16le", "--rate=48000", "--channels=1", "--latency-msec=10"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("parec");
        let mut tubo = proceso.stdout.take().unwrap();
        let (manda, trozos) = channel();
        thread::spawn(move || {
            let mut bytes = [0u8; 960];
            while tubo.read_exact(&mut bytes).is_ok() {
                let muestras = bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                if manda.send((Instant::now(), muestras)).is_err() {
                    break;
                }
            }
        });
        Grabacion { proceso, trozos }
    }

    fn durante(fuente: &str, cuanto: Duration) -> Vec<i16> {
        let grabacion = Grabacion::de(fuente);
        thread::sleep(cuanto);
        grabacion.trozos.try_iter().flat_map(|(_, m)| m).collect()
    }
}

impl Drop for Grabacion {
    fn drop(&mut self) {
        let _ = self.proceso.kill();
        let _ = self.proceso.wait();
    }
}

fn fuerza(muestras: &[i16]) -> f64 {
    let suma: f64 = muestras.iter().map(|&m| f64::from(m).powi(2)).sum();
    (suma / muestras.len().max(1) as f64).sqrt()
}

/// Por cuántas veces cruza por cero hacia arriba.
fn frecuencia(muestras: &[i16]) -> f64 {
    let cruces = muestras.windows(2).filter(|p| p[0] < 0 && p[1] >= 0).count();
    cruces as f64 * f64::from(FRECUENCIA) / muestras.len().max(1) as f64
}

/// Fuerza y frecuencia de lo que llega de `fuente`, tras dejar que se asiente.
/// Sin nada sonando en el micrófono, el servidor lo entrega en bloques de unos
/// 2 segundos: ahí hay que grabar más.
fn oir(fuente: &str, milisegundos: u64) -> (f64, f64) {
    thread::sleep(Duration::from_millis(700));
    let muestras = Grabacion::durante(fuente, Duration::from_millis(milisegundos));
    assert!(muestras.len() > FRECUENCIA as usize / 2, "de {fuente} no llegó sonido: {}", muestras.len());
    (fuerza(&muestras), frecuencia(&muestras))
}

/// La hora a la que llegó a `parec` el principio de cada toque.
fn toques(grabacion: &Grabacion) -> Vec<Instant> {
    let (mut hallados, mut callado) = (Vec::new(), 0);
    for (llego, muestras) in grabacion.trozos.try_iter() {
        for (i, &m) in muestras.iter().enumerate() {
            if i32::from(m).abs() > 2_000 {
                if callado > FRECUENCIA / 4 {
                    let despues = (muestras.len() - 1 - i) as f64 / f64::from(FRECUENCIA);
                    hallados.push(llego - Duration::from_secs_f64(despues));
                }
                callado = 0;
            } else {
                callado += 1;
            }
        }
    }
    hallados
}

/// Cuántos ms tardó cada toque en llegar desde que salió.
fn retrasos(salidos: &[Instant], llegados: &[Instant]) -> Vec<f64> {
    let de = |l: &Instant| salidos.iter().rev().find(|s| *s < l).map(|s| l.duration_since(*s).as_secs_f64() * 1_000.0);
    llegados.iter().filter_map(de).collect()
}

fn mediana(mut valores: Vec<f64>) -> f64 {
    assert!(!valores.is_empty(), "no se midió ningún toque");
    valores.sort_by(f64::total_cmp);
    valores[valores.len() / 2]
}

#[test]
#[ignore = "crea el micrófono en el servidor de sonido"]
fn el_tono_sale_por_el_microfono_y_la_prueba_no() {
    assert_eq!(modulos(), (0, 0), "hay otro RustWaves abierto, o quedó de antes");
    let motor = arrancar("tono");
    assert!(motor.vista().cable, "no se creó el micrófono");
    assert_eq!(modulos(), (1, 1));
    let voz = hablar(motor.mezcla.clone(), |_| true);
    // Recién creado, el servidor tarda más de un segundo en dar lo que se graba.
    thread::sleep(Duration::from_secs(2));

    let (mic, hz) = oir("rustwaves", 1_200);
    let (altavoz, _) = oir("@DEFAULT_MONITOR@", 1_200);
    println!("en vivo: micrófono {mic:.0} a {hz:.0} Hz, altavoces {altavoz:.0}");
    assert!(mic > SE_OYE && (hz - f64::from(TONO)).abs() < 50.0, "el tono no sale por el micrófono");
    assert!(altavoz < CALLADO, "la voz suena en los altavoces");

    motor.ordenar(Orden::Modo(Modo::Prueba));
    let (mic, _) = oir("rustwaves", 3_500);
    let (altavoz, hz) = oir("@DEFAULT_MONITOR@", 1_200);
    println!("prueba: micrófono {mic:.0}, altavoces {altavoz:.0} a {hz:.0} Hz");
    assert!(mic < CALLADO, "la prueba llega al micrófono");
    assert!(altavoz > SE_OYE, "la prueba no suena en los altavoces");

    motor.ordenar(Orden::Modo(Modo::Vivo));
    let (mic, _) = oir("rustwaves", 1_200);
    println!("de vuelta: micrófono {mic:.0}");
    assert!(mic > SE_OYE, "al acabar la prueba no vuelve al micrófono");

    drop(motor);
    voz.join().unwrap();
    assert_eq!(modulos(), (0, 0), "al cerrar quedaron módulos");
    std::fs::remove_dir_all(carpeta("tono")).unwrap();
}

fn predeterminada() -> String {
    pactl(&["get-default-sink"]).trim().to_string()
}

/// Lo que tarda el motor, como mucho, en revisar el micrófono y arreglarlo.
const REVISADO: Duration = Duration::from_secs(5);

#[test]
#[ignore = "crea el micrófono en el servidor de sonido"]
fn si_lo_quitan_desde_fuera_se_vuelve_a_poner_y_la_voz_vuelve() {
    assert_eq!(modulos(), (0, 0), "hay otro RustWaves abierto, o quedó de antes");
    let motor = arrancar("quitado");
    let voz = hablar(motor.mezcla.clone(), |_| true);
    let lista = pactl(&["list", "short", "modules"]);
    let suyos = lista.lines().filter(|l| l.contains("source_name=rustwaves") || l.contains("sink_name=rustwaves_interno"));
    let mut suyos: Vec<&str> = suyos.filter_map(|l| l.split_whitespace().next()).collect();
    suyos.reverse();
    for id in suyos {
        pactl(&["unload-module", id]);
    }
    assert_eq!(modulos(), (0, 0));

    thread::sleep(REVISADO);
    assert_eq!(modulos(), (1, 1), "no se volvió a poner");
    assert!(motor.vista().cable);
    let (mic, _) = oir("rustwaves", 1_200);
    let (altavoz, _) = oir("@DEFAULT_MONITOR@", 1_200);
    println!("tras reponer: micrófono {mic:.0}, altavoces {altavoz:.0}");
    assert!(mic > SE_OYE, "la voz no volvió al micrófono");
    assert!(altavoz < CALLADO, "la voz se quedó en los altavoces");

    drop(motor);
    voz.join().unwrap();
    assert_eq!(modulos(), (0, 0), "al cerrar quedaron módulos");
    std::fs::remove_dir_all(carpeta("quitado")).unwrap();
}

/// Todo lo que suena en la PC entraría por el micrófono: mejor sin él.
#[test]
#[ignore = "crea el micrófono en el servidor de sonido y cambia la salida predeterminada"]
fn si_la_salida_predeterminada_es_la_muda_se_retira_el_microfono() {
    assert_eq!(modulos(), (0, 0), "hay otro RustWaves abierto, o quedó de antes");
    let de_antes = predeterminada();
    let motor = arrancar("predeterminada");
    pactl(&["set-default-sink", CABLE]);
    assert_eq!(predeterminada(), CABLE);

    thread::sleep(REVISADO);
    let (puestos, ahora, cable) = (modulos(), predeterminada(), motor.vista().cable);
    // Y no vuelve a la carga mientras nada cambie.
    thread::sleep(REVISADO);
    let despues = modulos();
    drop(motor);
    // La salida de la persona queda como estaba, pase lo que pase después.
    pactl(&["set-default-sink", &de_antes]);
    assert_eq!(puestos, (0, 0), "el micrófono sigue puesto");
    assert_ne!(ahora, CABLE);
    assert!(!cable, "la ventana sigue diciendo que la voz va a las aplicaciones");
    assert_eq!(despues, (0, 0), "se volvió a poner sin que nada cambiara");

    // Con otra predeterminada, al abrir de nuevo vuelve.
    let motor = arrancar("predeterminada");
    assert_eq!((modulos(), motor.vista().cable), ((1, 1), true));
    drop(motor);
    assert_eq!(modulos(), (0, 0));
    std::fs::remove_dir_all(carpeta("predeterminada")).unwrap();
}

/// Desde que la salida del programa entrega un sonido hasta que lo recibe una
/// aplicación que graba del micrófono (pidiendo trozos de 10 ms). Incluye unos
/// 6 ms del códec, que en Windows son los mismos.
#[test]
#[ignore = "crea el micrófono en el servidor de sonido"]
fn el_retraso_del_microfono() {
    const CADA: u32 = 100;
    const VECES: u32 = 8;
    let motor = arrancar("retraso");
    assert!(motor.vista().cable, "no se creó el micrófono");

    // Una segunda salida al mismo micrófono, para saber cuándo entrega cada trama.
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    let entregadas = Arc::new(Mutex::new(Vec::new()));
    let anota = entregadas.clone();
    let testigo = Box::new(move |seq: u32, en_cola: f64| {
        // La primera trama de cada toque.
        if seq >= CADA && seq.is_multiple_of(CADA) {
            anota.lock().unwrap().push(Instant::now() + Duration::from_secs_f64(en_cola / 1_000.0));
        }
    });
    let salida = abrir(&mezcla, Destino::Nombrada(CABLE.to_string()), Some(testigo)).unwrap();

    let grabacion = Grabacion::de("rustwaves");
    let seguir = Arc::new(AtomicBool::new(true));
    let sigue = seguir.clone();
    // 200 ms de tono cada segundo.
    let voz = hablar(mezcla.clone(), move |seq| sigue.load(Ordering::Relaxed) && seq >= CADA && seq % CADA < 20);
    thread::sleep(TRAMA * CADA * (VECES + 1) + Duration::from_millis(500));
    seguir.store(false, Ordering::Relaxed);
    let estado = mezcla.estado();

    let medidos = retrasos(&entregadas.lock().unwrap(), &toques(&grabacion));
    println!("retraso del micrófono, ms: {medidos:.0?}");
    println!(
        "salida según el servidor: {:.0} ms; bloque de {} muestras; colchón {}/{}",
        estado.salida_ms, estado.bloque, estado.nivel, estado.objetivo
    );
    assert!(medidos.len() >= 4, "no se midieron los toques");
    assert!(mediana(medidos) < 200.0, "el micrófono agrega demasiado retraso");

    mezcla.fin.store(true, Ordering::Relaxed);
    voz.join().unwrap();
    drop((grabacion, salida, motor));
    std::fs::remove_dir_all(carpeta("retraso")).unwrap();
}

/// Una aplicación que graba todo el rato, con una prueba en medio: al volver,
/// la voz no puede llegarle más tarde que antes. El retraso es aquí el total,
/// desde que la trama entra al colchón.
#[test]
#[ignore = "crea el micrófono en el servidor de sonido"]
fn tras_una_prueba_no_queda_retraso() {
    const CADA: u32 = 300;
    let motor = arrancar("vuelta");
    assert!(motor.vista().cable, "no se creó el micrófono");
    let grabacion = Grabacion::de("rustwaves");
    let metidas = Arc::new(Mutex::new(Vec::new()));
    let anota = metidas.clone();
    let voz = hablar(motor.mezcla.clone(), move |seq| {
        if seq >= CADA && seq.is_multiple_of(CADA) {
            anota.lock().unwrap().push(Instant::now());
        }
        seq >= CADA && seq % CADA < 20
    });

    thread::sleep(Duration::from_millis(10_500));
    let antes = Instant::now();
    motor.ordenar(Orden::Modo(Modo::Prueba));
    thread::sleep(Duration::from_secs(4));
    motor.ordenar(Orden::Modo(Modo::Vivo));
    let despues = Instant::now();
    thread::sleep(Duration::from_millis(11_000));

    let metidas = metidas.lock().unwrap().clone();
    let llegadas = toques(&grabacion);
    let en = |desde: Option<Instant>, hasta: Option<Instant>| {
        let dentro = |t: &&Instant| desde.is_none_or(|d| **t > d) && hasta.is_none_or(|h| **t < h);
        retrasos(&metidas, &llegadas.iter().filter(dentro).copied().collect::<Vec<_>>())
    };
    let (primeros, ultimos) = (en(None, Some(antes)), en(Some(despues), None));
    println!("retraso total antes de la prueba, ms: {primeros:.0?}; después: {ultimos:.0?}");
    assert!(mediana(ultimos) < mediana(primeros) + 100.0, "tras la prueba queda retraso");

    drop((grabacion, motor));
    voz.join().unwrap();
    std::fs::remove_dir_all(carpeta("vuelta")).unwrap();
}
