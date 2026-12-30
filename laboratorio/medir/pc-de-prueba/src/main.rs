//! Una PC de mentira para medir el celular: sin ventana, sin sonido y sin tocar
//! el disco. Usa el enlace del producto; lo que suena, los volúmenes y los
//! archivos son inventados.
//!
//! `pc-de-prueba <carpeta> <puerto> <ip que ve el celular>`
//!
//! Escucha solo en 127.0.0.1. Se le habla por la entrada, una orden por línea:
//! `emparejar`, `numero <cuatro cifras>` (el que enseña el celular), `enviar <MB>`, `voz`, `musica si|no`, `salir`. Contesta con líneas
//! `que;milisegundos;datos`, en milisegundos desde 1970. Si se cierra la entrada,
//! sale sola.

use std::error::Error;
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use enlace::archivos::{Archivo, Oferta, Resultado};
use enlace::confianza::Confianza;
use enlace::control::{Caso, Control, Fuente, Medio, Mira, Programa, Volumen};
use enlace::envios::{Envios, Fase, Pieza};
use enlace::estado::{
    App, CAP_BATERIAS, CAP_CONTROL, CAP_ENVIAR, CAP_MEJORAS, CAP_MUSICA_A_PC, CAP_PARLANTE, CAP_POR_APP, CAP_VOLUMEN, Equipo,
    Escucha, Mensaje, Mic, Modo,
};
use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::sesion::{Pide, Servidor, Sesion};
use enlace::voz::Voz;
use novedad::Version;

/// Cada cuánto manda la PC las alturas de lo que suena: una de cada tres tramas.
const BAILE: Duration = Duration::from_millis(30);
/// El primer byte de una trama de voz.
const VOZ: u8 = 1;

fn cerrojo<T>(dato: &Mutex<T>) -> MutexGuard<'_, T> {
    dato.lock().unwrap_or_else(PoisonError::into_inner)
}

fn decir(que: &str, datos: &str) {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let mut sale = std::io::stdout().lock();
    let _ = writeln!(sale, "{que};{ms};{datos}");
    let _ = sale.flush();
}

/// La voz que llegó desde la última vez que se preguntó.
#[derive(Default)]
struct Llegada {
    ultima: Option<Instant>,
    /// Entre una trama y la siguiente, en microsegundos.
    huecos: Vec<u64>,
    seq: Option<u32>,
    perdidas: u64,
}

impl Llegada {
    fn anotar(&mut self, datos: &[u8]) {
        let [_, a, b, c, d, ..] = *datos else { return };
        let (ahora, seq) = (Instant::now(), u32::from_be_bytes([a, b, c, d]));
        if let Some(antes) = self.ultima.replace(ahora) {
            self.huecos.push((ahora - antes).as_micros() as u64);
        }
        if let Some(antes) = self.seq.replace(seq) {
            // Una que llega tarde o una cuenta que empieza de nuevo no es una pérdida.
            self.perdidas += u64::from(seq.wrapping_sub(antes)).saturating_sub(1).min(1_000) * u64::from(seq > antes);
        }
    }

    /// `tramas;mitad;p95;peor;más de 40 ms;perdidas`, en milisegundos.
    fn contar(&mut self) -> String {
        let mut huecos = std::mem::take(&mut self.huecos);
        let perdidas = std::mem::take(&mut self.perdidas);
        self.ultima = None;
        self.seq = None;
        huecos.sort_unstable();
        let en = |p: usize| {
            let i = (huecos.len() * p).div_ceil(100).saturating_sub(1);
            huecos.get(i).map_or(0.0, |us| *us as f64 / 1000.0)
        };
        let largos = huecos.iter().filter(|us| **us > 40_000).count();
        format!("{};{:.1};{:.1};{:.1};{largos};{perdidas}", huecos.len(), en(50), en(95), en(100))
    }
}

struct Todo {
    envios: Envios,
    voz: Mutex<Llegada>,
    musica: AtomicBool,
    empieza: Instant,
}

impl Todo {
    /// Lo que se controla: una canción inventada que no acaba nunca de sonar.
    fn control(&self, que: Mira) -> Vec<Control> {
        let mut sale = vec![Control::Permiso { puede: true, visto: 0, caso: Caso::Espera }];
        if !self.musica.load(Ordering::Relaxed) {
            sale.push(Control::Medio(None));
            return sale;
        }
        let dura = 240_000;
        let medio = Medio {
            id: 1,
            suena: true,
            pausa: true,
            anterior: true,
            siguiente: true,
            salta: true,
            caratula: 0,
            va: (self.empieza.elapsed().as_millis() % u128::from(dura)) as u32,
            dura,
            programa: "Reproductor inventado".into(),
            titulo: "Canción de prueba para medir".into(),
            artista: "Nadie".into(),
        };
        let fuente = Fuente { id: 1, suena: true, programa: medio.programa.clone(), titulo: medio.titulo.clone() };
        sale.push(Control::Medio(Some(medio)));
        if que == Mira::Hoja {
            sale.push(Control::Medios(vec![fuente]));
            let uno = |id, valor, nombre: &str| Programa {
                id,
                volumen: Volumen { valor, mudo: false },
                en_celular: false,
                nombre: nombre.into(),
            };
            sale.push(Control::Volumenes {
                visto: 0,
                pc: Some(Volumen { valor: 60, mudo: false }),
                solo_celular: false,
                programas: (1u16..=6).map(|n| uno(n, 10 * n as u8 + 20, &format!("Programa {n}"))).collect(),
            });
        }
        sale
    }
}

/// Bytes que no se repiten, sin guardar nada.
struct Inventado {
    x: u64,
    falta: u64,
}

impl Read for Inventado {
    fn read(&mut self, en: &mut [u8]) -> std::io::Result<usize> {
        let n = en.len().min(usize::try_from(self.falta).unwrap_or(usize::MAX));
        for trozo in en[..n].chunks_mut(8) {
            self.x ^= self.x << 13;
            self.x ^= self.x >> 7;
            self.x ^= self.x << 17;
            trozo.copy_from_slice(&self.x.to_le_bytes()[..trozo.len()]);
        }
        self.falta -= n as u64;
        Ok(n)
    }
}

/// Cuenta por dónde va cada envío. Aparte del «disco», que se queda dentro del
/// archivo hasta que acaba.
fn contar_envios(todo: &Todo) {
    let mut dicho = None;
    loop {
        let v = todo.envios.ver();
        let ahora = v.as_ref().map(|v| (v.n, v.fase));
        if let Some(v) = v.filter(|_| ahora != dicho) {
            decir("envio", &format!("{};{:?};{};{}", if v.sale { "sale" } else { "entra" }, v.fase, v.van, v.total));
            if matches!(v.fase, Fase::Fin(_)) {
                todo.envios.visto(v.n);
            }
        }
        dicho = ahora;
        thread::sleep(Duration::from_millis(5));
    }
}

/// El hilo del «disco»: acepta lo que venga y lo tira, y lee lo que se ofrece.
fn atender_envios(todo: &Todo) {
    loop {
        let Some(v) = todo.envios.ver() else {
            thread::sleep(Duration::from_millis(20));
            continue;
        };
        match v.fase {
            Fase::Mirando => todo.envios.presentar(v.n, None, 0),
            Fase::Preguntando => todo.envios.contestar(v.n, Some(u128::MAX)),
            Fase::ALaVista => todo.envios.cancelar(v.n),
            // Lo olvida quien lo cuenta.
            Fase::Fin(_) => thread::sleep(Duration::from_millis(5)),
            Fase::Esperando | Fase::Pasando(_) | Fase::Guardando(_) => {
                match todo.envios.siguiente(v.n, Duration::from_millis(100)) {
                    Pieza::Leer(i) => {
                        let falta = match &*v.oferta {
                            Oferta::Archivos(suyos) => suyos[i].tamano,
                            _ => 0,
                        };
                        let mut de = Inventado { x: 0x9e37_79b9_7f4a_7c15, falta };
                        todo.envios.leer_de(v.n, i, &mut de);
                    }
                    Pieza::Escribir(aceptado) => {
                        let como = match todo.envios.escribir_en(&aceptado, &mut std::io::sink()) {
                            Ok(()) => Resultado::Guardado,
                            Err(como) => como,
                        };
                        todo.envios.guardado(aceptado, como);
                    }
                    Pieza::Espera | Pieza::Fin => {}
                }
            }
        }
    }
}

async fn conversar(sesion: Arc<Sesion>, todo: Arc<Todo>) {
    let capacidades =
        CAP_MUSICA_A_PC | CAP_VOLUMEN | CAP_MEJORAS | CAP_BATERIAS | CAP_ENVIAR | CAP_CONTROL | CAP_PARLANTE | CAP_POR_APP;
    let suenan: Vec<App> = (1..=4).map(|id| App { id, elegida: id == 1, nombre: format!("Programa {id}") }).collect();
    let soy = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: 0 }).codificar();
    let mandar = |m: Mensaje| {
        let _ = sesion.enviar(m.codificar().into());
    };
    decir("conectado", if sesion.por_codigo() { "nuevo" } else { "vuelve" });
    let mut lleva = pin!(todo.envios.llevar(&sesion));
    let mut compas = tokio::time::interval(BAILE);
    let (mut baila, mut mic, mut vuelta) = (false, Mic::Apagado, 0u8);
    loop {
        tokio::select! {
            datos = sesion.recibir() => {
                let Ok(datos) = datos else { break };
                if datos.first() == Some(&VOZ) {
                    cerrojo(&todo.voz).anotar(&datos);
                    continue;
                }
                match Mensaje::leer(&datos) {
                    Some(Mensaje::Celular { mic: suyo, pedido, .. }) => {
                        if suyo != mic {
                            mic = suyo;
                            decir("mic", &format!("{mic:?}"));
                        }
                        let _ = sesion.enviar(soy.clone().into());
                        let visto = pedido.map_or(0, |p| p.n);
                        let voz = pedido.map_or_else(Voz::default, |p| p.voz);
                        mandar(Mensaje::Pc { modo: Modo::Vivo, senal: 3, escucha: Escucha::Apps, visto, voz: Some(voz) });
                        mandar(Mensaje::Recibe { sonando: false, parar: 0, volumen: Some((80, 0)) });
                        // Dice que sabe, para que sus hojas se puedan abrir; nunca manda sonido.
                        mandar(Mensaje::Parlante { suena: false, visto: 0 });
                        mandar(Mensaje::Altavoces { solo_celular: false, visto: 0 });
                        mandar(Mensaje::Apps { visto: 0, por_app: false, apps: suenan.clone() });
                    }
                    Some(Mensaje::Equipo(equipo)) => todo.envios.equipo(equipo),
                    Some(Mensaje::Control(Control::Mirar { que, baile, .. })) => {
                        baila = baile;
                        if que != Mira::Nada {
                            todo.control(que).into_iter().for_each(|c| mandar(Mensaje::Control(c)));
                        }
                    }
                    _ => {}
                }
            }
            () = &mut lleva => {}
            _ = compas.tick() => if baila && todo.musica.load(Ordering::Relaxed) {
                vuelta = vuelta.wrapping_add(7);
                let onda = |fase: u8| vuelta.wrapping_mul(fase) / 2;
                mandar(Mensaje::Control(Control::Baile([onda(1), onda(2), onda(3), onda(1), onda(2), onda(3)])));
            },
        }
    }
    decir("cortado", &format!("{:?}", sesion.corte()));
}

async fn aceptar(servidor: Arc<Servidor>, todo: Arc<Todo>) {
    let mut actual: Option<(Arc<Sesion>, tokio::task::JoinHandle<()>)> = None;
    while let Ok(sesion) = servidor.aceptar().await {
        if let Some((vieja, tarea)) = actual.take() {
            vieja.cerrar();
            tarea.abort();
            let _ = tarea.await;
        }
        let sesion = Arc::new(sesion);
        actual = Some((sesion.clone(), tokio::spawn(conversar(sesion, todo.clone()))));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [carpeta, puerto, ip] = &args[..] else {
        return Err("uso: pc-de-prueba <carpeta> <puerto> <ip que ve el celular>".into());
    };
    let (carpeta, puerto) = (PathBuf::from(carpeta), puerto.parse::<u16>()?);
    let ip: std::net::IpAddr = ip.parse()?;
    std::fs::create_dir_all(&carpeta)?;
    let entorno = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let _dentro = entorno.enter();
    let confianza = Confianza::cargar(&carpeta.join("confianza.txt"))?;
    let servidor = Arc::new(Servidor::abrir(Identidad::nueva()?, confianza, ([127, 0, 0, 1], puerto).into())?);
    let todo = Arc::new(Todo {
        envios: Envios::nuevo(|| {}),
        voz: Mutex::default(),
        musica: AtomicBool::new(false),
        empieza: Instant::now(),
    });
    tokio::spawn(aceptar(servidor.clone(), todo.clone()));
    for hacer in [atender_envios, contar_envios] {
        let suyo = todo.clone();
        thread::spawn(move || hacer(&suyo));
    }
    decir("lista", &servidor.direccion().to_string());

    for linea in std::io::stdin().lock().lines() {
        match linea?.split_whitespace().collect::<Vec<_>>()[..] {
            ["emparejar"] => {
                let i = servidor.invitar()?;
                let vista = Invitacion { direccion: (ip, i.direccion.port()).into(), huella: i.huella, codigo: i.codigo };
                decir("codigo", &vista.to_texto());
            }
            ["numero", cifras] => {
                let pide = servidor.pide().borrow().clone();
                if let (Pide::Pregunta(quien), Ok(cifras)) = (pide, cifras.as_bytes().try_into()) {
                    servidor.contestar(quien.n, cifras);
                }
            }
            ["enviar", mb] => {
                let archivo = Archivo { nombre: "inventado.dat".into(), tamano: mb.parse::<u64>()? << 20 };
                if let Err(no) = todo.envios.ofrecer(Oferta::Archivos(vec![archivo])) {
                    decir("envio", &format!("sale;No({no:?});0;0"));
                }
            }
            ["voz"] => decir("voz", &cerrojo(&todo.voz).contar()),
            ["musica", como] => todo.musica.store(como == "si", Ordering::Relaxed),
            ["salir"] => break,
            _ => {}
        }
    }
    servidor.despedir();
    // Que la despedida llegue.
    thread::sleep(Duration::from_millis(200));
    Ok(())
}
