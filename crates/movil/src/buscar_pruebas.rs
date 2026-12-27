//! La búsqueda de la PC. Todo pasa en 127.x: a la red de verdad no sale nada.

use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{sleep, spawn};

use enlace::aparatos::DeEstaPc;
use enlace::confianza::Confianza;
use enlace::sesion::Servidor;
use pc::recepcion::Aviso;
use pc::{Destino, Mezcla, abrir};

use super::*;
use crate::buscar::{leer, pregunta, se_alcanza};

const fn ms(cuantos: u64) -> Duration {
    Duration::from_millis(cuantos)
}

fn local(n: u8) -> Ipv4Addr {
    Ipv4Addr::new(127, 0, 0, n)
}

fn hasta(que: &str, plazo: u64, cumple: impl Fn() -> bool) {
    let limite = Instant::now() + ms(plazo);
    while !cumple() {
        assert!(Instant::now() < limite, "no pasó: {que}");
        sleep(ms(10));
    }
}

// --- La PC. ---

/// Una PC que acepta a quien conoce y calla: lo que diga lo pone cada prueba. Con
/// `mezcla`, es la de verdad.
struct Casa {
    entorno: Runtime,
    identidad: Vec<u8>,
    carpeta: PathBuf,
    servidor: Option<Arc<Servidor>>,
    tarea: Option<JoinHandle<()>>,
    sesiones: Receiver<Sesion>,
    mezcla: Option<Arc<Mezcla>>,
    conexiones: Arc<AtomicUsize>,
}

impl Casa {
    fn abrir(direccion: SocketAddr, mezcla: Option<Arc<Mezcla>>) -> Casa {
        static CUANTAS: AtomicUsize = AtomicUsize::new(0);
        let n = CUANTAS.fetch_add(1, Ordering::Relaxed);
        let carpeta = std::env::temp_dir().join(format!("rustwaves-buscar-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let mut casa = Casa {
            entorno: pc::prioridad::entorno().unwrap(),
            identidad: Identidad::nueva().unwrap().a_bytes(),
            carpeta,
            servidor: None,
            tarea: None,
            sesiones: channel().1,
            mezcla,
            conexiones: Arc::default(),
        };
        casa.escuchar(direccion);
        casa
    }

    fn escuchar(&mut self, direccion: SocketAddr) {
        let _dentro = self.entorno.enter();
        let limite = Instant::now() + ms(2_000);
        // El puerto de antes puede tardar un momento en soltarse.
        let servidor = loop {
            let confianza = Confianza::cargar(&self.carpeta.join("confianza.txt")).unwrap();
            match Servidor::abrir(Identidad::de_bytes(&self.identidad).unwrap(), confianza, direccion) {
                Ok(servidor) => break Arc::new(servidor),
                Err(e) => assert!(Instant::now() < limite, "{e}"),
            }
            sleep(ms(20));
        };
        let (entrega, sesiones) = channel();
        let (suyo, cuenta) = (servidor.clone(), self.conexiones.clone());
        self.tarea = Some(match self.mezcla.clone() {
            Some(mezcla) => tokio::spawn(pc::recepcion::atender(suyo, mezcla, None, move |aviso| {
                if let Aviso::Conectado(..) = aviso {
                    cuenta.fetch_add(1, Ordering::Relaxed);
                }
            })),
            None => tokio::spawn(async move {
                while let Ok(sesion) = suyo.aceptar().await {
                    let _ = entrega.send(sesion);
                }
            }),
        });
        (self.servidor, self.sesiones) = (Some(servidor), sesiones);
    }

    fn direccion(&self) -> SocketAddr {
        self.servidor.as_ref().unwrap().direccion()
    }

    fn huella(&self) -> Huella {
        Identidad::de_bytes(&self.identidad).unwrap().huella()
    }

    fn cerrar(&mut self) {
        if let Some(mut tarea) = self.tarea.take() {
            tarea.abort();
            let _ = self.entorno.block_on(&mut tarea);
        }
        if let Some(servidor) = self.servidor.take() {
            servidor.cerrar();
        }
    }

    /// Un celular ya emparejado que vuelve con esas direcciones guardadas.
    fn celular(&self, direcciones: &[SocketAddr], nombre: &str, nombres: &Nombres) -> Cliente {
        let identidad = Identidad::nueva().unwrap();
        let codigo = self.servidor.as_ref().unwrap().invitar().unwrap().codigo;
        let entrada = conectar(&identidad, self.huella(), self.direccion(), Saludo::Emparejar(codigo));
        drop(self.entorno.block_on(entrada).unwrap());
        if self.mezcla.is_none() {
            self.sesion();
        }
        let guardada =
            PcGuardada { huella: self.huella(), direcciones: direcciones.to_vec(), nombre: nombre.to_string() };
        let red = Red { destino: nombres.direccion, vale: |ip| ip.is_loopback() };
        Cliente::arrancar(entorno().unwrap(), identidad, guardada, None, red).unwrap()
    }

    fn sesion(&self) -> Sesion {
        self.sesiones.recv_timeout(ms(3_000)).unwrap()
    }
}

impl Drop for Casa {
    fn drop(&mut self) {
        self.cerrar();
        if let Some(mezcla) = &self.mezcla {
            mezcla.fin.store(true, Ordering::Relaxed);
        }
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

fn decir(sesion: &Sesion, aviso: Mensaje) {
    sesion.enviar(aviso.codificar().into()).unwrap();
}

// --- Quien contesta por el nombre. ---

/// Una respuesta con el nombre entero en cada registro. `nombre`, como viaja.
fn respuesta(nombre: &[u8], ips: &[Ipv4Addr]) -> Vec<u8> {
    let mut bytes = vec![0, 0, 0x84, 0, 0, 0, 0, ips.len() as u8, 0, 0, 0, 0];
    for ip in ips {
        bytes.extend(nombre);
        bytes.extend([0, 1, 0x80, 1, 0, 0, 0, 60, 0, 4]);
        bytes.extend(ip.octets());
    }
    bytes
}

/// Quién contesta y qué direcciones da.
type Contesta = (Ipv4Addr, Vec<Ipv4Addr>);

/// Como lo hace una PC: desde su dirección, y diciendo esa.
fn suya(n: u8) -> Contesta {
    (local(n), vec![local(n)])
}

/// Lo que Windows hace en la red de verdad, en un puerto cualquiera.
struct Nombres {
    direccion: SocketAddr,
    preguntas: Arc<AtomicUsize>,
}

impl Nombres {
    /// `contesta`: quiénes contestan a la pregunta de ese número, desde 0, y en
    /// qué orden.
    fn abrir(contesta: impl Fn(usize) -> Vec<Contesta> + Send + 'static) -> Nombres {
        let enchufe = UdpSocket::bind("127.0.0.1:0").unwrap();
        let direccion = enchufe.local_addr().unwrap();
        let preguntas = Arc::<AtomicUsize>::default();
        let cuenta = preguntas.clone();
        spawn(move || {
            let mut datos = [0; 2048];
            loop {
                let Ok((n, celular)) = enchufe.recv_from(&mut datos) else { continue };
                for (quien, ips) in contesta(cuenta.fetch_add(1, Ordering::Relaxed)) {
                    let suyo = UdpSocket::bind((quien, direccion.port())).unwrap();
                    let _ = suyo.send_to(&respuesta(&datos[12..n - 4], &ips), celular);
                }
            }
        });
        Nombres { direccion, preguntas }
    }

    fn callado() -> Nombres {
        Nombres::abrir(|_| Vec::new())
    }

    fn preguntas(&self) -> usize {
        self.preguntas.load(Ordering::Relaxed)
    }
}

// --- Una dirección que recibe y no contesta. ---

struct Mudo {
    direccion: SocketAddr,
    /// Cada intento sale de un puerto distinto: cuándo empezó y cuándo se le oyó
    /// por última vez.
    intentos: Arc<Mutex<Vec<(SocketAddr, Instant, Instant)>>>,
}

impl Mudo {
    fn abrir(direccion: SocketAddr) -> Mudo {
        let limite = Instant::now() + ms(2_000);
        let enchufe = loop {
            match UdpSocket::bind(direccion) {
                Ok(enchufe) => break enchufe,
                Err(e) => assert!(Instant::now() < limite, "{e}"),
            }
            sleep(ms(10));
        };
        let direccion = enchufe.local_addr().unwrap();
        let intentos = Arc::<Mutex<Vec<(SocketAddr, Instant, Instant)>>>::default();
        let anota = intentos.clone();
        spawn(move || {
            let mut datos = [0; 2048];
            loop {
                let Ok((_, quien)) = enchufe.recv_from(&mut datos) else { continue };
                let (mut intentos, ahora) = (cerrojo(&anota), Instant::now());
                match intentos.iter_mut().find(|(de, ..)| *de == quien) {
                    Some((.., ultima)) => *ultima = ahora,
                    None => intentos.push((quien, ahora, ahora)),
                }
            }
        });
        Mudo { direccion, intentos }
    }

    fn cuantos(&self) -> usize {
        cerrojo(&self.intentos).len()
    }
}

// --- La PC cambia de dirección. ---

#[test]
fn si_la_pc_cambia_de_direccion_vuelve_sola_por_el_nombre() {
    // Donde estaba no hay nadie, o hay algo que recibe y no contesta.
    for ocupada in [false, true] {
        let mut casa = Casa::abrir((local(1), 0).into(), None);
        let vieja = casa.direccion();
        let nueva = SocketAddr::from((local(2), vieja.port()));
        let lista = Arc::new(AtomicBool::new(false));
        let ya = lista.clone();
        let nombres = Nombres::abrir(move |_| if ya.load(Ordering::Relaxed) { vec![suya(2)] } else { Vec::new() });
        let cliente = casa.celular(&[vieja], "SALA1", &nombres);
        let primera = casa.sesion();
        hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
        // Conectado no se pregunta más.
        let antes = nombres.preguntas();
        assert!(antes <= 1, "{antes}");

        casa.cerrar();
        // Mientras viva no se suelta el puerto.
        drop(primera);
        hasta("se corta", 1_000, || cliente.estado() == Estado::Perdida);
        let corte = Instant::now();
        let mudo = ocupada.then(|| Mudo::abrir(vieja));
        casa.escuchar(nueva);
        if let Some(mudo) = &mudo {
            hasta("prueba la de antes", 1_500, || mudo.cuantos() == 1);
        }
        lista.store(true, Ordering::Relaxed);
        hasta("vuelve", 4_000, || cliente.estado() == Estado::Conectado);
        assert!(corte.elapsed() < ms(4_000), "{:?}", corte.elapsed());
        assert_eq!(cliente.guardada().direcciones(), [nueva, vieja]);
        assert_eq!(cliente.busqueda(), Busqueda::Nada, "la que empieza sola no se cuenta");
        if let Some(mudo) = &mudo {
            assert_eq!(mudo.cuantos(), 1);
        }
    }
}

#[test]
fn otra_pc_que_contesta_por_ese_nombre_no_entra() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let vieja = casa.direccion();
    let otra = Casa::abrir((local(3), vieja.port()).into(), None);
    let lista = Arc::new(AtomicBool::new(false));
    let ya = lista.clone();
    // Primero solo la otra; la buena, cuando ya se vio que esa no era.
    let nombres = Nombres::abrir(move |_| match ya.load(Ordering::Relaxed) {
        false => vec![suya(3)],
        true => vec![suya(3), suya(2)],
    });
    let cliente = casa.celular(&[vieja], "SALA1", &nombres);
    let _primera = casa.sesion();
    let antes = nombres.preguntas();
    casa.cerrar();
    hasta("pregunta", 1_500, || nombres.preguntas() > antes);
    sleep(ms(300));
    assert_eq!(cliente.guardada().direcciones(), [vieja]);
    let nueva = SocketAddr::from((local(2), vieja.port()));
    casa.escuchar(nueva);
    lista.store(true, Ordering::Relaxed);
    hasta("entra en la suya", 3_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.guardada().direcciones(), [nueva, vieja]);
    assert!(otra.sesiones.try_recv().is_err(), "la otra no abre sesión");
}

/// Un equipo de la red contesta antes que la PC y da direcciones donde no hay nadie.
#[test]
fn quien_da_direcciones_falsas_no_tapa_a_la_pc() {
    let casa = Casa::abrir((local(2), 0).into(), None);
    let mudo = Mudo::abrir((local(4), casa.direccion().port()).into());
    let nombres = Nombres::abrir(|_| vec![(local(3), (11..15).map(local).collect()), suya(2)]);
    let cliente = casa.celular(&[mudo.direccion], "SALA1", &nombres);
    hasta("entra en la suya", 2_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.guardada().direcciones(), [casa.direccion(), mudo.direccion]);
}

/// La PC sigue donde estaba, pero contesta también por otra de sus redes, donde
/// RustWaves no escucha: el intento bueno, recién empezado, no se suelta.
#[test]
fn si_la_pc_no_se_movio_se_entra_por_la_de_siempre() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let otra_red = Mudo::abrir((local(2), casa.direccion().port()).into());
    let nombres = Nombres::abrir(|_| vec![suya(2)]);
    let cliente = casa.celular(&[casa.direccion()], "SALA1", &nombres);
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    hasta("le contestaron", 1_000, || nombres.preguntas() == 1);
    assert_eq!(otra_red.cuantos(), 0);
}

/// El nombre se guarda; las direcciones, no: sirven tras la primera vuelta.
#[test]
fn aprende_de_la_pc_su_nombre_y_sus_direcciones() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let vieja = casa.direccion();
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[vieja], "", &nombres);
    let sesion = casa.sesion();
    let dice = |nombre: &str| {
        let direcciones = vec![Ipv4Addr::new(192, 168, 0, 240)];
        let suya = DeEstaPc { encendida: 9, suspension: None, nombre: nombre.into(), direcciones };
        decir(&sesion, Mensaje::DeEstaPc(suya));
    };
    dice("SALA1");
    hasta("sabe el nombre", 1_000, || cliente.guardada().nombre() == "SALA1");
    assert_eq!(cliente.guardada().a_texto().lines().nth(2), Some("SALA1"));
    assert_eq!(cliente.guardada().direcciones(), [vieja]);
    dice("");
    hasta("lo olvida", 1_000, || cliente.guardada().nombre().is_empty());
    dice("SALA1");
    hasta("lo aprende otra vez", 1_000, || !cliente.guardada().nombre().is_empty());

    let dichas = std::mem::replace(&mut cerrojo(&cliente.enlace).dichas, vec![local(2)]);
    assert_eq!(dichas, [Ipv4Addr::new(192, 168, 0, 240)]);
    casa.cerrar();
    drop(sesion);
    // En la de antes contesta otra PC: esa falla enseguida.
    let _otra = Casa::abrir(vieja, None);
    let nueva = SocketAddr::from((local(2), vieja.port()));
    casa.escuchar(nueva);
    hasta("entra por la que dijo", 8_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.guardada().direcciones(), [nueva, vieja]);
}

/// Nadie contesta por el nombre y las guardadas se llevan más de los 3 s que se
/// escucha: el toque no se da por terminado sin probar la que dijo la PC.
#[test]
fn no_se_rinde_sin_probar_las_que_dijo_la_pc() {
    let casa = Casa::abrir((local(2), 0).into(), None);
    let mudos = [4, 5, 6].map(|n| Mudo::abrir((local(n), casa.direccion().port()).into()));
    let nombres = Nombres::callado();
    let cliente = casa.celular(&mudos.each_ref().map(|m| m.direccion), "SALA1", &nombres);
    cerrojo(&cliente.enlace).dichas = vec![local(2)];
    cliente.buscar();
    let toque = Instant::now();
    while cliente.estado() != Estado::Conectado {
        assert!(toque.elapsed() < ms(6_000), "no entró");
        // Al conectar se borran los dos a la vez.
        let e = cerrojo(&cliente.enlace);
        assert!(e.sesion.is_some() || e.busqueda == Busqueda::Buscando, "{:?}", toque.elapsed());
        drop(e);
        sleep(ms(10));
    }
    assert!(toque.elapsed() > ms(3_100), "{:?}", toque.elapsed());
}

/// Con una sola guardada y otra que dijo la PC, un toque dura unos 3 s, y tocar
/// de nuevo no deja sin probar la que dijo.
#[test]
fn con_una_guardada_muerta_un_toque_prueba_pronto_la_que_dijo_la_pc() {
    let casa = Casa::abrir((local(2), 0).into(), None);
    let mudo = Mudo::abrir((local(4), casa.direccion().port()).into());
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[mudo.direccion], "SALA1", &nombres);
    cerrojo(&cliente.enlace).dichas = vec![local(2)];
    cliente.buscar();
    sleep(ms(1_000));
    cliente.buscar();
    hasta("entra", 2_500, || cliente.estado() == Estado::Conectado);
}

/// El plazo que se fue alargando es de antes del toque.
#[test]
fn un_toque_vuelve_al_plazo_corto() {
    let mudos = [4, 5].map(|n| Mudo::abrir((local(n), 0).into()));
    let casa = Casa::abrir((local(2), 0).into(), None);
    let nombres = Nombres::callado();
    let cliente = casa.celular(&mudos.each_ref().map(|m| m.direccion), "", &nombres);
    // Dos vueltas en balde: 1,5 s a cada una y luego 3 s, con 2 s de pausa.
    hasta("la tercera vuelta", 15_000, || mudos[0].cuantos() >= 3);
    let antes = mudos[1].cuantos();
    cliente.buscar();
    hasta("pasa a la segunda", 2_300, || mudos[1].cuantos() > antes);
}

// --- Cuándo se busca. ---

#[test]
fn se_busca_una_vez_por_corte_y_una_por_toque() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let suya = casa.direccion();
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[suya], "SALA1", &nombres);
    let primera = casa.sesion();
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    let antes = nombres.preguntas();
    casa.cerrar();
    drop(primera);
    sleep(ms(2_500));
    assert_eq!(nombres.preguntas() - antes, 3);
    assert_eq!(cliente.busqueda(), Busqueda::Nada);
    sleep(ms(6_000));
    assert_eq!(nombres.preguntas() - antes, 3, "ni una más");
    assert_eq!(cliente.busqueda(), Busqueda::Nada);

    cliente.buscar();
    assert_eq!(cliente.busqueda(), Busqueda::Buscando);
    hasta("se rinde", 3_500, || cliente.busqueda() == Busqueda::SinExito);
    assert_eq!(nombres.preguntas() - antes, 6);
    casa.escuchar(suya);
    cliente.buscar();
    assert_eq!(cliente.busqueda(), Busqueda::Buscando);
    hasta("entra otra vez", 3_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.busqueda(), Busqueda::Nada);
}

/// Sin nombre no hay a quién preguntar, pero el toque no espera a la pausa.
#[test]
fn buscar_en_la_pausa_reintenta_ya() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let otra = Casa::abrir((local(1), 0).into(), None);
    let mudo = Mudo::abrir((local(1), 0).into());
    let nombres = Nombres::callado();
    // La primera falla enseguida; la segunda se lleva 1,5 s, y ahí la pausa.
    let cliente = casa.celular(&[otra.direccion(), mudo.direccion], "", &nombres);
    hasta("prueba la segunda", 1_000, || mudo.cuantos() == 1);
    sleep(PLAZO_DIRECCION + ms(500));
    assert_eq!(mudo.cuantos(), 1);
    cliente.buscar();
    hasta("reintenta", 500, || mudo.cuantos() == 2);
    assert_eq!((cliente.busqueda(), nombres.preguntas()), (Busqueda::Buscando, 0));
    hasta("termina", 3_500, || cliente.busqueda() == Busqueda::SinExito);
}

#[test]
fn parar_termina_la_busqueda_y_se_sigue_reintentando() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    // Con dos, cada una tiene 1,5 s: con una sola el intento duraría 10.
    let mudos = [(); 2].map(|()| Mudo::abrir((local(1), 0).into()));
    let nombres = Nombres::callado();
    let cliente = casa.celular(&mudos.each_ref().map(|m| m.direccion), "SALA1", &nombres);
    cliente.buscar();
    hasta("pregunta", 1_000, || nombres.preguntas() > 0);
    sleep(ms(100));
    cliente.parar_busqueda();
    assert_eq!(cliente.busqueda(), Busqueda::Nada);
    sleep(ms(100));
    let (preguntas, intentos) = (nombres.preguntas(), mudos.each_ref().map(Mudo::cuantos));
    // Lo que queda de esta vuelta, la pausa y otra vez la primera.
    hasta("sigue probando", 7_000, || mudos.iter().zip(intentos).all(|(m, antes)| m.cuantos() > antes));
    assert_eq!((cliente.busqueda(), nombres.preguntas()), (Busqueda::Nada, preguntas));
}

#[test]
fn buscar_suelta_una_sesion_callada_y_deja_la_sana() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[casa.direccion()], "SALA1", &nombres);
    let sesion = casa.sesion();
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    cliente.avisar(Mic::Encendido, "Prueba");
    cliente.buscar();
    // Ni parar sin nada que parar deja algo pendiente para el próximo corte.
    cliente.parar_busqueda();
    sleep(ms(500));
    assert_eq!((cliente.busqueda(), sesion.corte()), (Busqueda::Nada, None));
    let preguntas = nombres.preguntas();

    hasta("se da por perdida", 4_000, || cliente.estado() == Estado::Perdida);
    assert_eq!(sesion.corte(), None);
    cliente.buscar();
    let nueva = casa.sesion();
    hasta("vuelve", 1_000, || cliente.estado() == Estado::Conectado);
    assert!(sesion.corte().is_some());
    assert_eq!(cliente.busqueda(), Busqueda::Nada);
    assert!(nombres.preguntas() <= preguntas + 1, "una búsqueda, no dos");
    let mic = casa.entorno.block_on(async {
        loop {
            if let Some(Mensaje::Celular { mic, .. }) = Mensaje::leer(&nueva.recibir().await.unwrap()) {
                break mic;
            }
        }
    });
    assert_eq!(mic, Mic::Encendido);
}

/// Una sesión sana, o callada pero abierta, se queda como está; sin ella se busca
/// otra vez sin que cuente como un toque.
#[test]
fn al_volver_la_red_se_busca_otra_vez_sola() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let suya = casa.direccion();
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[suya], "SALA1", &nombres);
    let primera = casa.sesion();
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    let antes = nombres.preguntas();
    cliente.volvio_la_red();
    hasta("se da por perdida", 4_000, || cliente.estado() == Estado::Perdida);
    cliente.volvio_la_red();
    sleep(ms(300));
    assert_eq!((nombres.preguntas(), primera.corte()), (antes, None));
    assert!(cerrojo(&cliente.enlace).toque.is_none(), "nada queda para el próximo corte");

    casa.cerrar();
    drop(primera);
    hasta("pregunta las tres", 4_000, || nombres.preguntas() == antes + 3);
    sleep(ms(1_500));
    cliente.volvio_la_red();
    hasta("pregunta otra vez", 500, || nombres.preguntas() == antes + 4);
    assert_eq!(cliente.busqueda(), Busqueda::Nada);
    hasta("termina", 3_500, || nombres.preguntas() == antes + 6);
    sleep(ms(1_500));
    assert_eq!((cliente.busqueda(), nombres.preguntas()), (Busqueda::Nada, antes + 6));
}

#[test]
fn volver_la_red_no_toca_la_busqueda_de_un_toque() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let suya = casa.direccion();
    casa.cerrar();
    casa.escuchar((local(3), suya.port()).into());
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[suya], "SALA1", &nombres);
    cliente.buscar();
    hasta("pregunta", 1_000, || nombres.preguntas() > 0);
    sleep(ms(200));
    let antes = nombres.preguntas();
    cliente.volvio_la_red();
    sleep(ms(300));
    assert_eq!((cliente.busqueda(), nombres.preguntas()), (Busqueda::Buscando, antes));
    hasta("termina", 3_500, || cliente.busqueda() == Busqueda::SinExito);
    // La que empieza después sola no lo cambia.
    let antes = nombres.preguntas();
    cliente.volvio_la_red();
    hasta("pregunta sola", 500, || nombres.preguntas() > antes);
    assert_eq!(cliente.busqueda(), Busqueda::SinExito);
}

#[test]
fn sin_nombre_volver_la_red_no_hace_nada() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let mudo = Mudo::abrir((local(1), 0).into());
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[mudo.direccion], "", &nombres);
    hasta("lo intenta", 1_000, || mudo.cuantos() == 1);
    cliente.volvio_la_red();
    sleep(ms(500));
    assert_eq!((mudo.cuantos(), nombres.preguntas(), cliente.busqueda()), (1, 0, Busqueda::Nada));
}

#[test]
fn lo_que_cuenta_la_pc_de_si_vale_para_esa_conexion() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let suya = casa.direccion();
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[suya], "", &nombres);
    let sesion = casa.sesion();
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.de_pc(), None);
    let dice = |sesion: &Sesion, encendida, suspension| {
        decir(sesion, Mensaje::DeEstaPc(DeEstaPc { encendida, suspension, nombre: String::new(), direcciones: vec![] }));
    };
    dice(&sesion, 50, None);
    hasta("lo sabe", 1_000, || cliente.de_pc() == Some((50, None)));
    dice(&sesion, 900, Some(Suspension { duro: 840, hace: 3 }));
    hasta("lo pone al día", 1_000, || cliente.de_pc() == Some((900, Some((840, 3)))));
    // Repite cada 10 s: entre uno y otro, el tiempo sigue.
    hasta("lo cuenta hasta ahora", 1_500, || cliente.de_pc() == Some((901, Some((840, 4)))));

    casa.cerrar();
    drop(sesion);
    hasta("se corta", 1_000, || cliente.estado() == Estado::Perdida);
    assert_eq!(cliente.de_pc(), None);
    casa.escuchar(suya);
    let _otra = casa.sesion();
    hasta("vuelve", 1_000, || cliente.estado() == Estado::Conectado);
    assert_eq!(cliente.de_pc(), None, "esta aún no ha dicho nada");
}

/// Un corte empieza en lo último que se oyó, no al darlo por perdido.
#[test]
fn se_sabe_cuanto_lleva_callada_la_pc() {
    let mut casa = Casa::abrir((local(1), 0).into(), None);
    let suya = casa.direccion();
    let nombres = Nombres::callado();
    let cliente = casa.celular(&[suya], "", &nombres);
    let sesion = casa.sesion();
    hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
    assert!(cliente.callada() < ms(500));
    hasta("se da por perdida", 5_000, || cliente.estado() == Estado::Perdida);
    let al_verlo = cliente.callada();
    assert!((SILENCIO..SILENCIO + ms(1_500)).contains(&al_verlo), "{al_verlo:?}");

    // Que se cierre la sesión no la vuelve a empezar; que vuelva la PC, sí.
    casa.cerrar();
    drop(sesion);
    sleep(ms(300));
    assert!(cliente.callada() >= al_verlo + ms(300));
    casa.escuchar(suya);
    let _otra = casa.sesion();
    hasta("vuelve", 1_000, || cliente.estado() == Estado::Conectado);
    assert!(cliente.callada() < ms(500));
}

/// Con la tarea terminada, buscar no revive nada.
#[test]
fn olvidado_o_reemplazado_no_se_busca() {
    for (reemplaza, queda) in [(true, Estado::Reemplazado), (false, Estado::Olvidado)] {
        let casa = Casa::abrir((local(1), 0).into(), None);
        let nombres = Nombres::callado();
        let cliente = casa.celular(&[casa.direccion()], "SALA1", &nombres);
        let sesion = casa.sesion();
        // Cortada antes de que el celular entre, sería un intento fallido más.
        hasta("entra", 1_000, || cliente.estado() == Estado::Conectado);
        if reemplaza {
            sesion.reemplazar();
        } else {
            let servidor = casa.servidor.as_ref().unwrap();
            servidor.olvidar(&sesion.par()).unwrap();
        }
        hasta("termina", 1_000, || cliente.estado() == queda);
        let preguntas = nombres.preguntas();
        cliente.buscar();
        sleep(ms(300));
        assert_eq!((cliente.busqueda(), cliente.estado()), (Busqueda::Nada, queda));
        assert_eq!(nombres.preguntas(), preguntas);
    }
}

#[test]
fn nunca_hay_dos_intentos_a_la_vez() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let (a, b) = (Mudo::abrir((local(1), 0).into()), Mudo::abrir((local(1), 0).into()));
    // La que contesta por el nombre, en el puerto de la primera.
    let c = Mudo::abrir((local(2), a.direccion.port()).into());
    let nombres = Nombres::abrir(|n| if n % 3 == 1 { vec![suya(2)] } else { Vec::new() });
    let cliente = casa.celular(&[a.direccion, b.direccion], "SALA1", &nombres);
    sleep(ms(3_300));
    cliente.buscar();
    sleep(ms(700));
    cliente.buscar();
    sleep(ms(4_000));
    drop(cliente);
    assert!(
        a.cuantos() >= 3 && b.cuantos() >= 1 && c.cuantos() >= 2,
        "{} {} {}",
        a.cuantos(),
        b.cuantos(),
        c.cuantos()
    );
    let mut todos: Vec<_> = [a, b, c].iter().flat_map(|m| cerrojo(&m.intentos).clone()).collect();
    todos.sort_by_key(|(_, primera, _)| *primera);
    for par in todos.windows(2) {
        // El adiós del anterior puede cruzarse con la llamada del siguiente.
        assert!(par[0].2 <= par[1].1 + ms(50), "{:?}", par[0].2 - par[1].1);
    }
}

// --- La PC de verdad, que dice su nombre. ---

fn de_verdad() -> (Casa, pc::Salida, Arc<Mezcla>) {
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    let salida = abrir(&mezcla, Destino::Muda, None).unwrap();
    (Casa::abrir((local(1), 0).into(), Some(mezcla.clone())), salida, mezcla)
}

#[test]
fn vuelve_solo_cuando_la_pc_reinicia() {
    let (mut casa, _salida, mezcla) = de_verdad();
    let nombres = Nombres::callado();
    let suya = casa.direccion();
    let cliente = casa.celular(&[suya], "", &nombres);
    hasta("entra", 3_000, || cliente.estado() == Estado::Conectado);
    hasta("la PC dice su nombre", 3_000, || !cliente.guardada().nombre().is_empty());
    let (antes, sonadas) = (casa.conexiones.load(Ordering::Relaxed), mezcla.estado().sonadas);
    casa.cerrar();
    sleep(ms(500));
    casa.escuchar(suya);
    hasta("vuelve", 20_000, || casa.conexiones.load(Ordering::Relaxed) > antes);
    hasta("lo sabe", 5_000, || cliente.estado() == Estado::Conectado);
    for _ in 0..100 {
        cliente.enviar(&[1000; 480]);
        sleep(ms(10));
    }
    assert!(mezcla.estado().sonadas > sonadas + 75);
}

#[test]
fn al_salir_en_la_pc_el_celular_lo_sabe_y_vuelve_con_ella() {
    let (mut casa, _salida, _mezcla) = de_verdad();
    let nombres = Nombres::callado();
    let suya = casa.direccion();
    let cliente = casa.celular(&[suya], "", &nombres);
    hasta("entra", 3_000, || cliente.estado() == Estado::Conectado);
    casa.servidor.as_ref().unwrap().despedir();
    hasta("sabe que salió", 2_000, || cliente.estado() == Estado::PcCerrada);
    casa.cerrar();
    casa.escuchar(suya);
    hasta("vuelve", 20_000, || cliente.estado() == Estado::Conectado);
}

/// También tras un corte: allí la cuenta empieza de cero.
#[test]
fn las_teclas_mueven_el_volumen_de_la_pc() {
    let (mut casa, _salida, mezcla) = de_verdad();
    let nombres = Nombres::callado();
    let suya = casa.direccion();
    let cliente = casa.celular(&[suya], "", &nombres);
    mezcla.fijar_volumen_musica(80);
    cliente.avisar_envio(true, "", None);
    let subir_a = |pasos, queda| {
        // Lo pulsado antes de saber a cuánto está la PC no cuenta.
        hasta("la PC sabe", 5_000, || cliente.sabe_volumen() == 1);
        sleep(ms(400));
        cliente.mover_volumen(pasos);
        hasta("la PC cambia", 3_000, || mezcla.volumen_musica() == queda);
    };
    subir_a(2, 90);
    mezcla.fijar_volumen_musica(30);
    subir_a(-1, 25);
    casa.cerrar();
    hasta("se da cuenta del corte", 3_000, || cliente.sabe_volumen() == -1);
    casa.escuchar(suya);
    subir_a(1, 30);
}

// --- A cuál le toca. ---

#[test]
fn las_que_contestan_van_primero_y_son_cuatro_como_mucho() {
    let en = |n| SocketAddr::from((Ipv4Addr::new(10, 0, 0, n), 7));
    let ip = |n| Ipv4Addr::new(10, 0, 0, n);
    let mut vuelta = Vuelta::nueva(&[en(1), en(2), en(3)], Some(("SALA1", &[ip(1), ip(20), ip(21), ip(22), ip(23)])));
    assert_eq!(vuelta.toca(), Some(en(1)));
    // La 11 la dice otro equipo, y la 10 contesta ella misma: pasa delante.
    vuelta.sumar(&[ip(11)], ip(9).into());
    assert_eq!(vuelta.toca(), Some(en(11)));
    vuelta.sumar(&[ip(10)], ip(10).into());
    assert_eq!(vuelta.toca(), Some(en(10)));
    // Repetida no cambia nada; otra que contesta ella misma no le quita el turno.
    vuelta.sumar(&[ip(10), ip(11)], ip(10).into());
    vuelta.sumar(&[ip(12)], ip(12).into());
    // De las que dicen otros, una por búsqueda.
    vuelta.sumar(&[ip(13), ip(14)], ip(9).into());
    for n in [10, 12, 11] {
        assert_eq!(vuelta.toca(), Some(en(n)));
        vuelta.probada(en(n));
    }
    assert_eq!(vuelta.toca(), Some(en(1)));
    // Una guardada que contesta se adelanta sin gastar sitio ni probarse otra vez.
    vuelta.sumar(&[ip(3)], ip(3).into());
    for n in [3, 1, 2] {
        assert_eq!(vuelta.toca(), Some(en(n)));
        vuelta.probada(en(n));
    }
    // Tras la primera vuelta, las que dijo la PC: queda sitio para una.
    assert_eq!(vuelta.toca(), Some(en(20)));
    vuelta.sumar(&[ip(13)], ip(13).into());
    assert_eq!(vuelta.toca(), Some(en(20)));
    vuelta.probada(en(20));
    assert_eq!(vuelta.toca(), None);
    assert!(!vuelta.acabo(), "aún se escucha");
    vuelta.otra();
    for n in [1, 2, 3] {
        assert_eq!(vuelta.toca(), Some(en(n)));
        vuelta.probada(en(n));
    }
    assert_eq!(vuelta.toca(), None);
}

/// Contesten los que contesten, una de las que dijo la PC se prueba.
#[test]
fn queda_un_sitio_para_las_que_dijo_la_pc() {
    let en = |n| SocketAddr::from((Ipv4Addr::new(10, 0, 0, n), 7));
    let dicha = [Ipv4Addr::new(10, 0, 0, 20)];
    for (dichas, orden) in [(&dicha[..], [10, 11, 12, 1, 20]), (&[], [10, 11, 12, 13, 1])] {
        let mut vuelta = Vuelta::nueva(&[en(1)], Some(("SALA1", dichas)));
        for n in 10..16 {
            let ip = Ipv4Addr::new(10, 0, 0, n);
            vuelta.sumar(&[ip], ip.into());
        }
        for n in orden {
            assert_eq!(vuelta.toca(), Some(en(n)));
            vuelta.probada(en(n));
        }
        assert_eq!(vuelta.toca(), None);
    }
}

#[test]
fn una_guardada_ya_probada_que_contesta_espera_a_la_siguiente_vuelta() {
    let en = |n| SocketAddr::from((Ipv4Addr::new(10, 0, 0, n), 7));
    let mut vuelta = Vuelta::nueva(&[en(1), en(2)], Some(("SALA1", &[])));
    vuelta.probada(en(1));
    vuelta.probada(en(2));
    vuelta.sumar(&[Ipv4Addr::new(10, 0, 0, 2)], en(2).ip());
    assert_eq!(vuelta.toca(), None);
    vuelta.otra();
    assert_eq!(vuelta.toca(), Some(en(2)));
    vuelta.parar();
    assert_eq!(vuelta.toca(), Some(en(1)));
    assert!(vuelta.acabo());
}

// --- La pregunta y lo que contesten. ---

const SALA1: &[u8] = b"\x05SALA1\x05local\0";
const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 0, 9);

#[test]
fn la_pregunta_pide_respuesta_directa() {
    let bytes = [&[0x12, 0x34, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0], SALA1, &[0, 1, 0x80, 1]].concat();
    assert_eq!(pregunta("SALA1", 0x1234), bytes);
}

#[test]
fn las_respuestas_buenas_se_leen() {
    let lee = |bytes: &[u8]| leer(bytes, "SALA1", 7);
    let buena = respuesta(SALA1, &[IP]);
    assert_eq!(lee(&buena), Some(vec![IP]));
    assert_eq!(lee(&respuesta(b"\x05sala1\x05LOCAL\0", &[IP])), Some(vec![IP]));
    let otra = Ipv4Addr::new(10, 0, 0, 7);
    assert_eq!(lee(&respuesta(SALA1, &[IP, otra])), Some(vec![IP, otra]));
    // Con nuestro número, sin el bit alto y con algo detrás que no se usa.
    let mut suya = buena.clone();
    (suya[1], suya[12 + SALA1.len() + 2]) = (7, 0);
    suya.push(9);
    assert_eq!(lee(&suya), Some(vec![IP]));
    // Repite la pregunta y luego la señala: entera, y solo «local».
    for nombre in [&b"\xc0\x0c"[..], b"\x05SALA1\xc0\x12"] {
        let fin = [0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 192, 168, 0, 9];
        let cabeza = [0, 0, 0x84, 0, 0, 1, 0, 1, 0, 0, 0, 0];
        let bytes = [&cabeza[..], SALA1, &[0, 1, 0x80, 1], nombre, &fin].concat();
        assert_eq!(lee(&bytes), Some(vec![IP]), "{nombre:?}");
        for corta in 0..bytes.len() {
            assert_eq!(lee(&bytes[..corta]), None, "{corta}");
        }
    }
}

#[test]
fn las_respuestas_malas_no_dan_nada() {
    let nada = |bytes: &[u8]| leer(bytes, "SALA1", 7).unwrap_or_default().is_empty();
    let buena = respuesta(SALA1, &[IP]);
    for corta in 0..buena.len() {
        assert_eq!(leer(&buena[..corta], "SALA1", 7), None, "{corta}");
    }
    assert!(nada(&respuesta(b"\x05SALA2\x05local\0", &[IP])));
    assert!(nada(&respuesta(b"\x0bSALA1.local\0", &[IP])));
    assert!(nada(&respuesta(b"\x05SALA1\0", &[IP])));
    let registro = 12 + SALA1.len();
    for (que, en, valor) in [
        ("otro número", 1, 8),
        ("es una pregunta", 2, 0x04),
        ("con error", 3, 3),
        ("ningún registro", 7, 0),
        ("más de los que hay", 7, 2),
        ("demasiados", 6, 0xff),
        ("otro tipo", registro + 1, 28),
        ("otra clase", registro + 3, 3),
        ("otro largo", registro + 9, 3),
        ("un largo de más", registro + 8, 0xff),
        ("una parte de largo imposible", 12, 0x80),
    ] {
        let mut mala = buena.clone();
        mala[en] = valor;
        assert!(nada(&mala), "{que}");
    }
    let mut todos = buena.clone();
    todos[6..8].fill(0xff);
    assert!(nada(&todos));
    // 33 registros, todos buenos: pasa del tope.
    assert!(nada(&respuesta(SALA1, &[IP; 33])));
    // Saltos: a sí mismo, en círculo, hacia delante y fuera.
    let fin = &buena[registro..];
    for nombre in
        [&b"\xc0\x0c"[..], b"\x01a\xc0\x0c", b"\xc0\x0e\xc0\x0c", b"\xc0\x30", b"\xff\xff", b"\x05SALA1\xc0\x12"]
    {
        assert!(nada(&[&buena[..12], nombre, fin].concat()), "{nombre:?}");
    }
    // Una cadena de saltos, cada uno al anterior: ninguno va hacia delante.
    let mut cadena = buena.clone();
    cadena[7] = 21;
    for n in 0..20u16 {
        let antes = if n == 0 { 12 } else { cadena.len() - 16 };
        cadena.extend((0xc000 | antes as u16).to_be_bytes());
        cadena.extend(fin);
    }
    assert!(nada(&cadena));
    // Un nombre más largo que lo que admite DNS, y una respuesta enorme.
    assert!(nada(&respuesta(&[&b"\x3f".repeat(64 * 5)[..], b"\0"].concat(), &[IP])));
    let mut enorme = buena.clone();
    enorme.resize(1501, 0);
    assert!(nada(&enorme));
}

#[test]
fn valen_las_de_la_red_y_no_la_del_propio_celular() {
    let vale = Red::default().vale;
    assert!([[192, 168, 0, 9], [10, 0, 0, 7], [172, 20, 0, 1]].iter().all(|ip| vale((*ip).into())));
    assert!([[127, 0, 0, 1], [127, 9, 9, 9], [8, 8, 8, 8], [0, 0, 0, 0]].iter().all(|ip| !vale((*ip).into())));
    assert_eq!(Red::default().destino, "224.0.0.251:5353".parse().unwrap());
    assert!(!se_alcanza(local(1)));
}

/// Contesta desde otro puerto, o da una dirección que no vale: ni una candidata.
#[test]
fn lo_que_viene_de_otro_puerto_o_no_vale_no_se_prueba() {
    let casa = Casa::abrir((local(1), 0).into(), None);
    let mudo = Mudo::abrir((local(1), 0).into());
    let trampa = Mudo::abrir((local(2), mudo.direccion.port()).into());
    let puerto = UdpSocket::bind("127.0.0.1:0").unwrap();
    let direccion = puerto.local_addr().unwrap();
    let preguntas = Arc::<AtomicUsize>::default();
    let cuenta = preguntas.clone();
    spawn(move || {
        let otro = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut datos = [0; 2048];
        while let Ok((n, celular)) = puerto.recv_from(&mut datos) {
            cuenta.fetch_add(1, Ordering::Relaxed);
            let nombre = &datos[12..n - 4];
            let _ = otro.send_to(&respuesta(nombre, &[local(2)]), celular);
            let _ = puerto.send_to(&respuesta(nombre, &[Ipv4Addr::new(8, 8, 8, 8)]), celular);
        }
    });
    let nombres = Nombres { direccion, preguntas };
    let _cliente = casa.celular(&[mudo.direccion], "SALA1", &nombres);
    hasta("pregunta las tres", 3_000, || nombres.preguntas() == 3);
    sleep(ms(200));
    assert_eq!((trampa.cuantos(), mudo.cuantos()), (0, 1), "sigue con la suya");
}
