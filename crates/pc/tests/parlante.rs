//! La PC manda su sonido solo cuando se lo piden, y dice siempre si lo manda.
//! La captura es de mentira: un tono, sin tocar el sonido de la máquina.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use audio::MUESTRAS_MUSICA;
use audio::codec::DecodificadorMusica;
use audio::trama::Trama;
use enlace::confianza::Confianza;
use enlace::estado::{App, Mensaje, Mic};
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar};
use pc::Mezcla;
use pc::captura::{EnMarcha, Entrega, Fuente, Guardia, Toma};
use pc::recepcion::Aviso;

/// Capturas abiertas ahora mismo.
static ABIERTAS: AtomicUsize = AtomicUsize::new(0);
/// Si la siguiente captura falla.
static FALLA: AtomicBool = AtomicBool::new(false);
/// Si la siguiente captura tarda en abrirse.
static LENTA: AtomicBool = AtomicBool::new(false);
/// Lo último que se pidió capturar.
static FUENTE: Mutex<Fuente> = Mutex::new(Fuente::Todo);
/// Veces que la PC avisó de que dejó de sonar.
static APAGADOS: AtomicUsize = AtomicUsize::new(0);

async fn hasta_que(se_cumple: impl Fn() -> bool) {
    let hasta = async {
        while !se_cumple() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("no llegó a pasar")
}

/// Lo que llega hasta un `Apps` con este pedido, este modo y estas marcas.
async fn esperar_apps(sesion: &Sesion, quiere: (u16, bool, Vec<(u16, bool)>)) {
    let hasta = async {
        loop {
            let datos = sesion.recibir().await.unwrap();
            if let Some(Mensaje::Apps { visto, por_app, apps }) = Mensaje::leer(&datos)
                && (visto, por_app, apps.iter().map(|a| (a.id, a.elegida)).collect::<Vec<_>>()) == quiere
            {
                return;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("la PC no lo dijo")
}

/// Cuántas capturas quedan por morir solas.
static CAIDAS: AtomicUsize = AtomicUsize::new(0);
/// La app que la captura no logra abrir; 0, ninguna.
static SIN_ABRIR: [u16; 1] = [2];
static NO_ABRE: AtomicBool = AtomicBool::new(false);

struct Falsa(Arc<AtomicBool>);

impl EnMarcha for Falsa {
    fn caida(&self) -> bool {
        CAIDAS.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok()
    }

    fn sin_abrir(&self) -> &[u16] {
        if NO_ABRE.load(Ordering::SeqCst) { &SIN_ABRIR } else { &[] }
    }
}

impl Drop for Falsa {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
        ABIERTAS.fetch_sub(1, Ordering::SeqCst);
    }
}

fn capturar(fuente: &Fuente, mut entrega: Entrega) -> Result<Guardia, String> {
    *FUENTE.lock().unwrap() = fuente.clone();
    if LENTA.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_secs(1));
    }
    if FALLA.load(Ordering::SeqCst) {
        return Err("no hay qué capturar".into());
    }
    ABIERTAS.fetch_add(1, Ordering::SeqCst);
    let sigue = Arc::new(AtomicBool::new(true));
    let suya = sigue.clone();
    thread::spawn(move || {
        while suya.load(Ordering::Relaxed) {
            entrega(&[1000; MUESTRAS_MUSICA], &[]);
            thread::sleep(Duration::from_millis(10));
        }
    });
    Ok(Box::new(Falsa(sigue)))
}

fn enviar(sesion: &Sesion, m: Mensaje) {
    sesion.enviar(m.codificar().into()).unwrap();
}

fn latido(sesion: &Sesion) {
    enviar(sesion, Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Prueba".into() });
}

/// Lo que llega hasta el siguiente `Parlante` que diga `(suena, visto)`; cuenta
/// las tramas de sonido que pasaron antes.
async fn esperar(sesion: &Sesion, quiere: (bool, u16)) -> usize {
    let hasta = async {
        let mut tramas = 0;
        loop {
            let datos = sesion.recibir().await.unwrap();
            if Trama::leer_musica(&datos).is_ok() {
                tramas += 1;
            } else if let Some(Mensaje::Parlante { suena, visto }) = Mensaje::leer(&datos)
                && (suena, visto) == quiere
            {
                return tramas;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("la PC no lo dijo")
}

/// Lo que llega hasta que la PC diga esto de sus altavoces.
async fn esperar_altavoces(sesion: &Sesion, quiere: (bool, u16)) {
    let hasta = async {
        loop {
            let datos = sesion.recibir().await.unwrap();
            if let Some(Mensaje::Altavoces { solo_celular, visto }) = Mensaje::leer(&datos)
                && (solo_celular, visto) == quiere
            {
                return;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("la PC no lo dijo")
}

/// Tramas de sonido que llegan en un rato.
async fn sonando(sesion: &Sesion) -> Vec<Trama> {
    let mut tramas = Vec::new();
    let _ = tokio::time::timeout(Duration::from_millis(300), async {
        while let Ok(datos) = sesion.recibir().await {
            if let Ok(trama) = Trama::leer_musica(&datos) {
                tramas.push(trama);
            }
        }
    })
    .await;
    tramas
}

#[test]
fn manda_su_sonido_solo_cuando_se_lo_piden() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-parlante-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        // Lo que la ventana iría sabiendo: si suena y si el celular lo pidió.
        let dicho = Arc::new(Mutex::new((false, false)));
        let suyo = dicho.clone();
        // El último nombre que dijo el celular.
        let nombre = Arc::new(Mutex::new(String::new()));
        let suyo_nombre = nombre.clone();
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), Some(capturar), move |aviso| {
            match aviso {
                Aviso::Parlante(suena, lo_piden) => {
                    if !suena {
                        APAGADOS.fetch_add(1, Ordering::SeqCst);
                    }
                    *suyo.lock().unwrap() = (suena, lo_piden);
                }
                Aviso::Celular(_, dicho) => *suyo_nombre.lock().unwrap() = dicho,
                _ => {}
            }
        }));
        let sabido = || *dicho.lock().unwrap();

        let i = servidor.invitar().unwrap();
        let celular = Identidad::nueva().unwrap();
        let sesion = conectar(&celular, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();

        // Conectar no lo enciende: al latido se contesta que no suena.
        latido(&sesion);
        assert_eq!(esperar(&sesion, (false, 0)).await, 0);
        assert!(sonando(&sesion).await.is_empty());
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 0);

        // Lo pide el celular.
        enviar(&sesion, Mensaje::Oir { n: 1, quiere: true });
        esperar(&sesion, (true, 1)).await;
        let tramas = sonando(&sesion).await;
        assert!(tramas.len() > 10, "{}", tramas.len());
        let mut d = DecodificadorMusica::nuevo().unwrap();
        d.decodificar(Some(&tramas[0].carga)).unwrap();
        assert!(tramas.windows(2).all(|p| p[1].seq > p[0].seq));

        // Un pedido repetido o viejo no abre otra captura.
        enviar(&sesion, Mensaje::Oir { n: 1, quiere: true });
        esperar(&sesion, (true, 1)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 1);

        // Deja de pedirlo.
        enviar(&sesion, Mensaje::Oir { n: 2, quiere: false });
        esperar(&sesion, (false, 2)).await;
        sonando(&sesion).await;
        assert!(sonando(&sesion).await.is_empty());
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 0);

        // Lo enciende la PC, sin que el celular pida nada: aún no se sabe si
        // allá suena.
        mezcla.fijar_parlante(true);
        esperar(&sesion, (true, 2)).await;
        assert!(!sonando(&sesion).await.is_empty());
        assert_eq!(sabido(), (true, false));
        // El celular confirma que lo está oyendo.
        enviar(&sesion, Mensaje::Oir { n: 3, quiere: true });
        esperar(&sesion, (true, 3)).await;
        assert_eq!(sabido(), (true, true));
        // Al apagarlo en la PC, la confirmación no queda para la próxima.
        mezcla.fijar_parlante(false);
        esperar(&sesion, (false, 3)).await;
        mezcla.fijar_parlante(true);
        esperar(&sesion, (true, 3)).await;
        assert_eq!(sabido(), (true, false));

        // Otra sesión empieza apagada y la anterior suelta su captura.
        let nueva = conectar(&celular, i.huella, i.direccion, Saludo::Conocido).await.unwrap();
        latido(&nueva);
        esperar(&nueva, (false, 0)).await;
        assert!(sonando(&nueva).await.is_empty());
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 0);

        // Un celular que pide oír y deja de dar señales no sigue oyendo: sin
        // latidos la ventana dice «Apagado», y entonces no puede salir nada.
        latido(&nueva);
        enviar(&nueva, Mensaje::Oir { n: 1, quiere: true });
        esperar(&nueva, (true, 1)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 1);
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 0, "sin señales del celular no se captura");
        assert_eq!(sabido(), (false, false));
        sonando(&nueva).await;
        assert!(sonando(&nueva).await.is_empty());
        // Al volver sigue como estaba: un corte corto de wifi no lo apaga.
        latido(&nueva);
        esperar(&nueva, (true, 1)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 1);
        enviar(&nueva, Mensaje::Oir { n: 2, quiere: false });
        esperar(&nueva, (false, 2)).await;

        // «Silenciar la PC» desde el celular: se aplica una vez y se contesta.
        latido(&nueva);
        esperar_altavoces(&nueva, (false, 0)).await;
        enviar(&nueva, Mensaje::Callar { n: 1, quiere: true });
        esperar_altavoces(&nueva, (true, 1)).await;
        assert!(mezcla.solo_celular());
        // Lo que se cambie en la PC llega al celular, y el repetido no lo deshace.
        mezcla.fijar_solo_celular(false);
        esperar_altavoces(&nueva, (false, 1)).await;
        enviar(&nueva, Mensaje::Callar { n: 1, quiere: true });
        esperar_altavoces(&nueva, (false, 1)).await;
        assert!(!mezcla.solo_celular());

        // Mientras Windows abre la captura se sigue atendiendo al celular.
        LENTA.store(true, Ordering::SeqCst);
        latido(&nueva);
        enviar(&nueva, Mensaje::Oir { n: 3, quiere: true });
        tokio::time::sleep(Duration::from_millis(200)).await;
        enviar(&nueva, Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Durante".into() });
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(*nombre.lock().unwrap(), "Durante");
        esperar(&nueva, (true, 3)).await;
        LENTA.store(false, Ordering::SeqCst);
        enviar(&nueva, Mensaje::Oir { n: 4, quiere: false });
        esperar(&nueva, (false, 4)).await;

        // «Por app»: lo pide el celular y la captura se reabre con lo elegido,
        // sin decir entretanto que dejó de sonar.
        latido(&nueva);
        enviar(&nueva, Mensaje::Oir { n: 5, quiere: true });
        esperar(&nueva, (true, 5)).await;
        assert_eq!(*FUENTE.lock().unwrap(), Fuente::Todo);
        enviar(&nueva, Mensaje::Elegir { n: 1, por_app: true, ids: vec![2] });
        hasta_que(|| *FUENTE.lock().unwrap() == Fuente::Apps(Vec::new())).await;
        LENTA.store(true, Ordering::SeqCst);
        let apagados = APAGADOS.load(Ordering::SeqCst);
        let app = |id, elegida| (App { id, elegida, nombre: format!("app {id}") }, 0.5);
        let toma = Toma { pid: 7, app: 2, ganancia: 50_000.0 };
        mezcla.publicar_apps(vec![app(1, false), app(2, false)], vec![toma]);
        latido(&nueva);
        // La lista va con lo elegido ya marcado.
        esperar_apps(&nueva, (1, true, vec![(1, false), (2, true)])).await;
        hasta_que(|| *FUENTE.lock().unwrap() == Fuente::Apps(vec![toma])).await;
        LENTA.store(false, Ordering::SeqCst);
        latido(&nueva);
        esperar(&nueva, (true, 5)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 1);
        assert_eq!(APAGADOS.load(Ordering::SeqCst), apagados, "se dijo que dejó de sonar");
        // Un pedido repetido no deshace lo que se cambió en la PC.
        mezcla.fijar_por_app(false);
        enviar(&nueva, Mensaje::Elegir { n: 1, por_app: true, ids: vec![2] });
        esperar_apps(&nueva, (1, false, vec![(1, false), (2, true)])).await;
        hasta_que(|| *FUENTE.lock().unwrap() == Fuente::Todo).await;
        enviar(&nueva, Mensaje::Oir { n: 6, quiere: false });
        esperar(&nueva, (false, 6)).await;

        // Los pedidos de apps a chorro no se aplican todos: cada uno recorre el
        // mezclador. El celular repite lo que no se le confirme.
        enviar(&nueva, Mensaje::Oir { n: 7, quiere: false });
        esperar(&nueva, (false, 7)).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        enviar(&nueva, Mensaje::Elegir { n: 2, por_app: true, ids: vec![1] });
        enviar(&nueva, Mensaje::Elegir { n: 3, por_app: true, ids: vec![2] });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(mezcla.elegidas(), BTreeSet::from([1]));
        tokio::time::sleep(Duration::from_millis(200)).await;

        // La que no se puede capturar vuelve a la PC.
        NO_ABRE.store(true, Ordering::SeqCst);
        latido(&nueva);
        enviar(&nueva, Mensaje::Elegir { n: 4, por_app: true, ids: vec![1, 2] });
        enviar(&nueva, Mensaje::Oir { n: 8, quiere: true });
        esperar(&nueva, (true, 8)).await;
        hasta_que(|| mezcla.elegidas() == BTreeSet::from([1])).await;
        NO_ABRE.store(false, Ordering::SeqCst);
        mezcla.fijar_por_app(false);
        hasta_que(|| *FUENTE.lock().unwrap() == Fuente::Todo).await;

        // Una captura que muere sola se reabre una vez.
        CAIDAS.store(1, Ordering::SeqCst);
        hasta_que(|| CAIDAS.load(Ordering::SeqCst) == 0).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        latido(&nueva);
        esperar(&nueva, (true, 8)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 1);
        assert!(mezcla.parlante());
        // Si vuelve a morir enseguida, se apaga y se dice: así Windows y las
        // apps vuelven a oírse en la PC.
        CAIDAS.store(1, Ordering::SeqCst);
        hasta_que(|| !mezcla.parlante()).await;
        latido(&nueva);
        esperar(&nueva, (false, 8)).await;
        assert_eq!(ABIERTAS.load(Ordering::SeqCst), 0);

        // Si no se puede capturar, se dice que no suena.
        FALLA.store(true, Ordering::SeqCst);
        latido(&nueva);
        enviar(&nueva, Mensaje::Oir { n: 9, quiere: true });
        esperar(&nueva, (false, 9)).await;
        assert!(!mezcla.parlante());
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}
