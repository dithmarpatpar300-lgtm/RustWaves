//! La red se va unos segundos y vuelve, por un puente que tira lo que pasa.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::sesion::{Servidor, Sesion};
use tokio::time::{interval, sleep, timeout};

#[path = "comun/emparejar.rs"]
mod emparejar;

/// Lo que ocupan 10 ms: la voz y la música en estéreo que manda el celular, y
/// el sonido que manda la PC.
const DEL_CELULAR: [usize; 2] = [45, 245];
const DE_LA_PC: [usize; 1] = [165];

/// Un cable UDP entre el celular y la PC que se puede cortar.
struct Puente {
    direccion: SocketAddr,
    cortado: Arc<AtomicBool>,
    fin: Arc<AtomicBool>,
    hilos: Vec<JoinHandle<()>>,
}

impl Puente {
    /// Mientras está cortado tira lo que pasa o, si `retiene`, lo guarda y lo
    /// suelta de golpe al volver.
    fn hacia(pc: SocketAddr, retiene: bool) -> Puente {
        let abrir = || {
            let s = UdpSocket::bind("127.0.0.1:0").unwrap();
            s.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
            Arc::new(s)
        };
        let (fuera, dentro) = (abrir(), abrir());
        let (cortado, fin) = (Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
        let celular = Arc::new(Mutex::new(None));
        let hilo = |de: &Arc<UdpSocket>, a: &Arc<UdpSocket>, sube: bool| {
            let (de, a, celular) = (de.clone(), a.clone(), celular.clone());
            let (cortado, fin) = (cortado.clone(), fin.clone());
            std::thread::spawn(move || {
                let mut datos = [0; 2048];
                let mut guardados = Vec::new();
                while !fin.load(Ordering::Relaxed) {
                    let Ok((n, origen)) = de.recv_from(&mut datos) else { continue };
                    if sube {
                        *celular.lock().unwrap() = Some(origen);
                    }
                    let destino = if sube { Some(pc) } else { *celular.lock().unwrap() };
                    let Some(destino) = destino else { continue };
                    let cortado = cortado.load(Ordering::Relaxed);
                    if retiene || !cortado {
                        guardados.push(datos[..n].to_vec());
                    }
                    if !cortado {
                        for paquete in guardados.drain(..) {
                            let _ = a.send_to(&paquete, destino);
                        }
                    }
                }
            })
        };
        let hilos = vec![hilo(&fuera, &dentro, true), hilo(&dentro, &fuera, false)];
        Puente { direccion: fuera.local_addr().unwrap(), cortado, fin, hilos }
    }
}

impl Drop for Puente {
    fn drop(&mut self) {
        self.fin.store(true, Ordering::Relaxed);
        for hilo in self.hilos.drain(..) {
            let _ = hilo.join();
        }
    }
}

/// Manda como el sonido, sin parar; cada datagrama lleva la hora en que salió.
async fn mandar(sesion: Arc<Sesion>, tamanos: &'static [usize], inicio: Instant) {
    let mut reloj = interval(Duration::from_millis(10));
    loop {
        reloj.tick().await;
        for &n in tamanos {
            let mut datos = vec![0; n];
            datos[..8].copy_from_slice(&(inicio.elapsed().as_millis() as u64).to_be_bytes());
            sesion.enviar(Bytes::from(datos)).unwrap();
        }
    }
}

/// Anota en `salida` la hora de salida de lo último que llegó.
async fn anotar(sesion: Arc<Sesion>, salida: Arc<AtomicU64>) {
    while let Ok(datos) = sesion.recibir().await {
        salida.store(u64::from_be_bytes(datos[..8].try_into().unwrap()), Ordering::Relaxed);
    }
}

/// Cuánto pasa desde `vuelve` hasta que llega algo mandado después.
async fn hasta_lo_nuevo(salida: Arc<AtomicU64>, inicio: Instant, vuelve: Duration) -> Duration {
    while u128::from(salida.load(Ordering::Relaxed)) <= vuelve.as_millis() {
        sleep(Duration::from_millis(5)).await;
    }
    inicio.elapsed() - vuelve
}

/// Corta la red durante `corte` y exige sonido nuevo antes de `limite`.
async fn el_sonido_vuelve(retiene: bool, corte: Duration, limite: Duration) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-corte-{}-{retiene}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
    let servidor = Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap();
    let invitacion = servidor.invitar().unwrap();
    let puente = Puente::hacia(servidor.direccion(), retiene);
    let por_el_puente = Invitacion { direccion: puente.direccion, ..invitacion };
    let yo = Identidad::nueva().unwrap();
    let (celular, pc) = tokio::join!(
        emparejar::con(&servidor, &yo, &por_el_puente),
        servidor.aceptar(),
    );
    let (celular, pc) = (Arc::new(celular.unwrap()), Arc::new(pc.unwrap()));

    let inicio = Instant::now();
    let (en_pc, en_celular) = (Arc::<AtomicU64>::default(), Arc::<AtomicU64>::default());
    let tareas = [
        tokio::spawn(mandar(celular.clone(), &DEL_CELULAR, inicio)),
        tokio::spawn(mandar(pc.clone(), &DE_LA_PC, inicio)),
        tokio::spawn(anotar(pc, en_pc.clone())),
        tokio::spawn(anotar(celular, en_celular.clone())),
    ];
    sleep(Duration::from_secs(1)).await;
    puente.cortado.store(true, Ordering::Relaxed);
    sleep(corte).await;
    puente.cortado.store(false, Ordering::Relaxed);
    let vuelve = inicio.elapsed();

    let plazo = Duration::from_secs(9);
    let (sube, baja) = tokio::join!(
        timeout(plazo, hasta_lo_nuevo(en_pc, inicio, vuelve)),
        timeout(plazo, hasta_lo_nuevo(en_celular, inicio, vuelve)),
    );
    for tarea in tareas {
        tarea.abort();
    }
    servidor.cerrar();
    let _ = std::fs::remove_dir_all(&carpeta);
    for (sentido, tardo) in [("del celular a la PC", sube), ("de la PC al celular", baja)] {
        assert!(matches!(tardo, Ok(t) if t < limite), "{sentido}: {tardo:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tras_un_corte_el_sonido_vuelve_enseguida_en_los_dos_sentidos() {
    // Dos segundos bastan: las sondas de quinn ya van tan espaciadas que la
    // siguiente tarda casi otros dos.
    el_sonido_vuelve(false, Duration::from_secs(2), Duration::from_secs(1)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_retenido_que_llega_de_golpe_no_tapa_el_sonido_nuevo() {
    el_sonido_vuelve(true, Duration::from_millis(2500), Duration::from_millis(600)).await;
}
