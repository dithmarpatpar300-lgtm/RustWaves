//! El celular, sin celular: su cliente contra la PC de verdad en 127.0.0.1.

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use audio::codec::{CodificadorMusica, DecodificadorMusica};
use audio::trama::{CABECERA, Trama};
use audio::{MAX_CARGA, MUESTRAS_MUSICA};
use enlace::aparatos::{Aparato, Bateria, DeEstaPc, Estuche, Falta, MAX_BATERIAS};
use enlace::confianza::Confianza;
use enlace::control::{Caso, Control, Fuente, Medio, Mira, Orden, Programa, Volumen};
use enlace::estado::{
    App, CAP_BATERIAS, CAP_CONTROL, CAP_ENVIAR, CAP_MEJORAS, CAP_MI_MUSICA, CAP_MUSICA_A_PC, CAP_PARLANTE,
    CAP_POR_APP, CAP_VOLUMEN, Clase, Equipo, Escucha, Mensaje, Mic, Modo,
};
use novedad::Version;
use enlace::identidad::{Huella, Identidad};
use enlace::sesion::{NoEntre, NoEntro, Pide, Servidor, Sesion};
use enlace::voz::{LEJOS, LIMPIAR, NIVELAR, RUIDO, VOLUMEN, Voz};
use pc::recepcion::Aviso;
use pc::{Destino, Mezcla, Salida, abrir};
use rustwaves::{Cliente, EnControl, Estado, PcGuardada, Resultado, puerta};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

#[path = "../../enlace/tests/comun/emparejar.rs"]
mod emparejar;
#[path = "comun/puerta.rs"]
mod por_la_puerta;

/// Le dice al celular su nombre de verdad. Lo que la corte con el celular aún
/// abierto va en `src/buscar_pruebas.rs`: aquí preguntaría por ella a la red.
struct Pc {
    entorno: Runtime,
    servidor: Arc<Servidor>,
    tarea: JoinHandle<()>,
    mezcla: Arc<Mezcla>,
    conexiones: Arc<AtomicUsize>,
    carpeta: PathBuf,
    /// Lo último que el celular dijo de sí.
    oido: Arc<Oido>,
    _salida: Salida,
}

#[derive(Default)]
struct Oido {
    celular: Mutex<Option<(Mic, String)>>,
    microfono: Mutex<Option<(Clase, bool, String)>>,
    equipo: Mutex<Option<Equipo>>,
}

impl Pc {
    fn abrir(nombre: &str) -> Pc {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-movil-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let identidad = Identidad::nueva().unwrap().a_bytes();
        let entorno = pc::prioridad::entorno().unwrap();
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let salida = abrir(&mezcla, Destino::Muda, None).unwrap();
        let conexiones = Arc::new(AtomicUsize::new(0));
        let puerto = "127.0.0.1:0".parse().unwrap();
        let oido = Arc::<Oido>::default();
        let (servidor, tarea) = escuchar(&entorno, &carpeta, &identidad, puerto, &mezcla, &conexiones, &oido);
        Pc { entorno, servidor, tarea, mezcla, conexiones, carpeta, oido, _salida: salida }
    }

    fn servidor(&self) -> &Servidor {
        &self.servidor
    }

    fn qr(&self) -> String {
        self.servidor().invitar().unwrap().to_texto()
    }

    fn sonadas(&self) -> u64 {
        self.mezcla.estado().sonadas
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        self.mezcla.fin.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

fn escuchar(
    entorno: &Runtime,
    carpeta: &std::path::Path,
    identidad: &[u8],
    direccion: SocketAddr,
    mezcla: &Arc<Mezcla>,
    conexiones: &Arc<AtomicUsize>,
    oido: &Arc<Oido>,
) -> (Arc<Servidor>, JoinHandle<()>) {
    let _dentro = entorno.enter();
    let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
    let identidad = Identidad::de_bytes(identidad).unwrap();
    let servidor = Arc::new(Servidor::abrir(identidad, confianza, direccion).unwrap());
    let cuenta = conexiones.clone();
    let suyo = oido.clone();
    let tarea = tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, move |aviso| match aviso {
        Aviso::Conectado(..) => {
            cuenta.fetch_add(1, Ordering::Relaxed);
        }
        Aviso::Desconectado(..) => {
            ADIOSES.fetch_add(1, Ordering::Relaxed);
        }
        Aviso::Celular(mic, nombre) => {
            if let Ok(mut oido) = suyo.celular.lock() {
                *oido = Some((mic, nombre));
            }
        }
        Aviso::Microfono(clase, respaldo, nombre) => {
            if let Ok(mut oido) = suyo.microfono.lock() {
                *oido = Some((clase, respaldo, nombre));
            }
        }
        Aviso::Voz(_) | Aviso::Parlante(..) | Aviso::Envio { .. } | Aviso::SinCaptura(_) => {}
        Aviso::SinNoticias | Aviso::NoSeGuardo(_) | Aviso::Baterias(_) => {}
        Aviso::Equipo(equipo) => {
            if let Ok(mut oido) = suyo.equipo.lock() {
                *oido = equipo;
            }
        }
    }));
    (servidor, tarea)
}

fn hablar(cliente: &Cliente) {
    for _ in 0..100 {
        cliente.enviar(&[1000; 480]);
        sleep(Duration::from_millis(10));
    }
}

fn esperar(cliente: &Cliente, estado: Estado, plazo: u64) {
    let antes = Instant::now();
    while cliente.estado() != estado {
        assert!(antes.elapsed() < Duration::from_secs(plazo), "sigue {:?}, no {estado:?}", cliente.estado());
        sleep(Duration::from_millis(50));
    }
}

/// Con esta identidad y lo que ya tuviera guardado.
fn empareja_con(pc: &Pc, yo: Identidad, antes: Option<PcGuardada>) -> (Cliente, PcGuardada) {
    let escribir = |cifras| emparejar::escribir(pc.servidor(), cifras);
    Cliente::emparejar(yo, &pc.qr(), antes, "Prueba", escribir, std::future::pending()).unwrap()
}

fn emparejar(pc: &Pc) -> (Cliente, PcGuardada) {
    let (cliente, guardada) = empareja_con(pc, Identidad::nueva().unwrap(), None);
    esperar(&cliente, Estado::Conectado, 5);
    (cliente, guardada)
}

#[test]
fn empareja_y_la_pc_oye() {
    let pc = Pc::abrir("oye");
    let (cliente, guardada) = emparejar(&pc);
    hablar(&cliente);
    assert!(pc.sonadas() > 75, "{}", pc.sonadas());
    assert_eq!(PcGuardada::de_texto(&guardada.a_texto()).unwrap(), guardada);
}

/// Desconexiones vistas por cualquiera de las PC de prueba.
static ADIOSES: AtomicUsize = AtomicUsize::new(0);

/// Al cerrar la app, la PC se entera enseguida y no a los 10 s de silencio.
#[test]
fn al_cerrar_la_pc_se_entera_enseguida() {
    let pc = Pc::abrir("adios");
    for vez in 0..8 {
        let (cliente, _) = emparejar(&pc);
        hablar(&cliente);
        let antes = ADIOSES.load(Ordering::Relaxed);
        drop(cliente);
        let limite = Instant::now() + Duration::from_secs(2);
        while ADIOSES.load(Ordering::Relaxed) == antes {
            assert!(Instant::now() < limite, "la vez {vez} la PC no se enteró");
            sleep(Duration::from_millis(20));
        }
    }
}

/// Lo que la PC hace con la voz llega al celular, y lo del micrófono, a la PC.
#[test]
fn cada_lado_se_entera_del_otro() {
    let pc = Pc::abrir("avisos");
    let (cliente, _) = emparejar(&pc);
    cliente.avisar(Mic::Encendido, "Prueba");
    let limite = Instant::now() + Duration::from_secs(2);
    while pc.oido.celular.lock().unwrap().as_ref() != Some(&(Mic::Encendido, "Prueba".to_string())) {
        assert!(Instant::now() < limite, "la PC no se enteró: {:?}", pc.oido.celular.lock().unwrap());
        sleep(Duration::from_millis(20));
    }
    pc.mezcla.fijar_modo(Modo::Silenciado);
    let limite = Instant::now() + Duration::from_secs(1);
    while cliente.pc().map(|p| p.modo) != Some(Modo::Silenciado) {
        assert!(Instant::now() < limite, "el celular no se enteró");
        sleep(Duration::from_millis(20));
    }
    // Seguir conectado y quieto no es perder la señal.
    sleep(Duration::from_secs(4));
    assert_eq!(cliente.estado(), Estado::Conectado);
}

fn hasta(que: &str, cumple: impl Fn() -> bool) {
    let limite = Instant::now() + Duration::from_secs(3);
    while !cumple() {
        assert!(Instant::now() < limite, "no pasó: {que}");
        sleep(Duration::from_millis(20));
    }
}

/// Qué micrófono usa el celular llega a la PC, y se repite con los latidos.
#[test]
fn la_pc_sabe_que_microfono_se_usa() {
    let pc = Pc::abrir("microfono");
    let (cliente, _) = emparejar(&pc);
    cliente.avisar_microfono(Clase::Bluetooth, false, "Buds");
    let dicho = Some((Clase::Bluetooth, false, "Buds".to_string()));
    hasta("la PC sabe el micrófono", || *pc.oido.microfono.lock().unwrap() == dicho);
    // Si ese datagrama se pierde, llega con el siguiente latido.
    *pc.oido.microfono.lock().unwrap() = None;
    hasta("se repite", || *pc.oido.microfono.lock().unwrap() == dicho);
}

/// El celular pide, la PC guarda, y lo que se cambia en la PC no se deshace
/// porque el celular repita su pedido.
#[test]
fn los_ajustes_se_piden_una_vez_y_los_guarda_la_pc() {
    let pc = Pc::abrir("ajustes");
    let (cliente, _) = emparejar(&pc);
    hasta("la PC dice sus ajustes", || cliente.pc().is_some());

    cliente.pedir(VOLUMEN, Voz { volumen: 80, ..Voz::default() });
    // Se ve al instante, sin esperar a la PC.
    assert_eq!(cliente.pc().unwrap().ajustes.volumen, 80);
    hasta("la PC lo aplica", || pc.mezcla.voz().volumen == 80);

    pc.mezcla.ajustar(Voz { volumen: 30, ruido: 60, ..Voz::default() }, VOLUMEN | RUIDO);
    hasta("el celular lo ve", || cliente.pc().is_some_and(|p| (p.ajustes.volumen, p.ajustes.ruido) == (30, 60)));
    sleep(Duration::from_millis(2500));
    assert_eq!((pc.mezcla.voz().volumen, pc.mezcla.voz().ruido), (30, 60));
}

#[test]
fn limpiar_y_de_lejos_llegan_a_la_pc_y_vuelven() {
    let pc = Pc::abrir("mejoras");
    let (cliente, _) = emparejar(&pc);
    hasta("la PC dice sus ajustes y qué sabe", || cliente.pc().is_some() && cliente.equipo().is_some());
    let pedida = Voz { limpiar: true, lejos: true, nivelar: true, volumen: 80, ..Voz::default() };
    // Uno detrás de otro, lo de siempre y lo nuevo: llegan los dos.
    cliente.pedir(VOLUMEN, pedida);
    cliente.pedir(LIMPIAR | LEJOS, pedida);
    assert_eq!(cliente.pc().unwrap().ajustes.mejoras(), 3);
    hasta("la PC lo aplica todo", || pc.mezcla.voz() == pedida);
    hasta("y lo dice", || cliente.pc().is_some_and(|p| p.ajustes == pedida));
    // Un pedido de los de siempre, después: la cuenta sigue siendo una.
    cliente.pedir(NIVELAR, Voz::default());
    hasta("deja «De lejos»", || !pc.mezcla.voz().nivelar && !pc.mezcla.voz().lejos && pc.mezcla.voz().limpiar);
}

/// Una PC de antes rechazaría el pedido entero: lo nuevo ni se le manda.
#[test]
fn a_una_pc_de_antes_no_se_le_pide_lo_nuevo() {
    let (pc, cliente, sesion) = pc_de_mentira("sin-mejoras");
    decir(&sesion, Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades: CAP_VOLUMEN, android: 0 }));
    let aviso = Mensaje::Pc {
        modo: Modo::Vivo,
        senal: 3,
        escucha: Escucha::Apps,
        visto: 0,
        voz: Some(Voz::default()),
    };
    decir(&sesion, aviso);
    hasta("sabe qué PC es", || cliente.equipo().is_some() && cliente.pc().is_some());
    cliente.pedir(LIMPIAR, Voz { limpiar: true, ..Voz::default() });
    assert_eq!(cliente.pc().unwrap().ajustes, Voz::default());
    cliente.pedir(LIMPIAR | VOLUMEN, Voz { limpiar: true, volumen: 70, ..Voz::default() });
    let pedido = del_celular(&pc, &sesion, "el pedido", |datos| match Mensaje::leer(datos) {
        Some(Mensaje::Mejorar(_)) => panic!("lo nuevo no se manda"),
        Some(Mensaje::Celular { pedido, .. }) => pedido,
        _ => None,
    });
    assert_eq!((pedido.campos, pedido.voz.volumen), (VOLUMEN, 70));
}

/// Si la PC desaparece sin despedirse, se nota en segundos y no a los diez.
#[test]
fn si_la_pc_calla_la_senal_se_da_por_perdida() {
    let mut pc = Pc::abrir("calla");
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    // Alguien admite la sesión y la deja abierta, pero no contesta nada.
    let servidor = pc.servidor.clone();
    pc.entorno.spawn(async move {
        let _sesion = servidor.aceptar().await;
        std::future::pending::<()>().await;
    });
    let (cliente, _) = emparejar(&pc);
    esperar(&cliente, Estado::Perdida, 5);
}

/// El celular pide oír; la PC (aquí, de mentira) lo confirma y manda música.
#[test]
fn el_celular_pide_oir_y_la_musica_le_llega() {
    let mut pc = Pc::abrir("parlante");
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    let servidor = pc.servidor.clone();
    let (entrega, sesiones) = std::sync::mpsc::channel();
    pc.entorno.spawn(async move { entrega.send(servidor.aceptar().await.unwrap()) });
    let (cliente, _) = emparejar(&pc);
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    let decir = |suena, visto| sesion.enviar(Mensaje::Parlante { suena, visto }.codificar().into()).unwrap();
    let mut trama = [0i16; 1200];

    // Sin que la PC diga que sabe, no hay nada que pedir.
    assert_eq!(cliente.parlante(), None);
    decir(false, 0);
    hasta("la PC sabe mandar su sonido", || cliente.parlante() == Some(false));
    assert_eq!(cliente.sonido(&mut trama), 0);

    cliente.oir(true);
    // Se ve al instante.
    assert_eq!(cliente.parlante(), Some(true));
    let n = pc.entorno.block_on(async {
        loop {
            if let Some(Mensaje::Oir { n, quiere: true }) = Mensaje::leer(&sesion.recibir().await.unwrap()) {
                break n;
            }
        }
    });
    decir(true, n);

    let mut codificador = CodificadorMusica::nuevo().unwrap();
    let (mut oidas, mut pico) = (0, 0);
    for seq in 0..60 {
        let mut paquete = [0u8; CABECERA + MAX_CARGA];
        paquete[..CABECERA].copy_from_slice(&Trama::cabecera_musica(seq));
        let pcm = std::array::from_fn(|i| if (i / 96) % 2 == 0 { 8_000 } else { -8_000 });
        let escritos = codificador.codificar_en(&pcm, &mut paquete[CABECERA..]).unwrap();
        sesion.enviar(paquete[..CABECERA + escritos].to_vec().into()).unwrap();
        sleep(Duration::from_millis(10));
        let salen = cliente.sonido(&mut trama);
        if salen > 0 {
            assert!(salen % 2 == 0 && (940..=980).contains(&salen), "{salen}");
            oidas += 1;
            pico = trama[..salen].iter().map(|m| m.unsigned_abs()).max().unwrap().max(pico);
        }
    }
    assert!(oidas > 40 && pico > 4_000, "{oidas} tramas, pico {pico}");

    cliente.oir(false);
    assert_eq!(cliente.parlante(), Some(false));
    assert_eq!(cliente.sonido(&mut trama), 0);

    // «Silenciar la PC»: solo se puede pedir a una PC que dice que sabe.
    let decir = |solo_celular, visto| {
        sesion.enviar(Mensaje::Altavoces { solo_celular, visto }.codificar().into()).unwrap();
    };
    assert_eq!(cliente.solo_celular(), None);
    cliente.callar(true);
    assert_eq!(cliente.solo_celular(), None);
    decir(false, 0);
    hasta("la PC sabe callarse", || cliente.solo_celular() == Some(false));
    cliente.callar(true);
    assert_eq!(cliente.solo_celular(), Some(true));
    let n = pc.entorno.block_on(async {
        loop {
            if let Some(Mensaje::Callar { n, quiere: true }) = Mensaje::leer(&sesion.recibir().await.unwrap()) {
                break n;
            }
        }
    });
    // Confirmado, y luego cambiado en la PC: manda ella.
    decir(true, n);
    decir(false, n);
    hasta("el celular ve el cambio de la PC", || cliente.solo_celular() == Some(false));

    // «Por app»: solo se elige con una PC que dice qué suena.
    let app = |id, elegida| App { id, elegida, nombre: format!("app {id}") };
    let contar = |visto, por_app, apps| {
        sesion.enviar(Mensaje::Apps { visto, por_app, apps }.codificar().into()).unwrap();
    };
    assert_eq!(cliente.apps(), None);
    cliente.elegir(true, &[1]);
    assert_eq!(cliente.apps(), None);
    contar(0, false, vec![app(1, false), app(2, false)]);
    hasta("la PC dice qué suena", || cliente.apps().is_some());
    cliente.elegir(true, &[2]);
    // Se ve al instante, aunque la PC aún diga lo anterior.
    assert_eq!(cliente.apps(), Some((true, vec![app(1, false), app(2, true)])));
    let n = pc.entorno.block_on(async {
        loop {
            if let Some(Mensaje::Elegir { n, por_app: true, ids }) = Mensaje::leer(&sesion.recibir().await.unwrap())
                && ids == [2]
            {
                break n;
            }
        }
    });
    // Confirmado, y luego cambiado en la PC: manda ella.
    contar(n, true, vec![app(1, false), app(2, true)]);
    contar(n, true, vec![app(1, true), app(2, true)]);
    hasta("el celular ve el cambio de la PC", || cliente.apps() == Some((true, vec![app(1, true), app(2, true)])));
}

/// Una PC que solo admite la sesión: lo que dice lo pone cada prueba.
fn pc_de_mentira(nombre: &str) -> (Pc, Cliente, Sesion) {
    let mut pc = Pc::abrir(nombre);
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    let servidor = pc.servidor.clone();
    let (entrega, sesiones) = std::sync::mpsc::channel();
    pc.entorno.spawn(async move { entrega.send(servidor.aceptar().await.unwrap()) });
    let (cliente, _) = emparejar(&pc);
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    (pc, cliente, sesion)
}

fn decir(sesion: &Sesion, aviso: Mensaje) {
    sesion.enviar(aviso.codificar().into()).unwrap();
}

#[test]
fn unos_ajustes_que_no_se_entienden_no_borran_los_que_habia() {
    let (_pc, cliente, sesion) = pc_de_mentira("voz-nueva");
    let suya = Voz { volumen: 70, ..Voz::default() };
    let aviso = |senal, voz| Mensaje::Pc { modo: Modo::Vivo, senal, escucha: Escucha::Apps, visto: 0, voz };
    decir(&sesion, aviso(1, Some(suya)));
    hasta("la PC dice sus ajustes", || cliente.pc().is_some_and(|p| p.ajustes == suya));
    decir(&sesion, aviso(3, None));
    hasta("llega la señal nueva", || cliente.pc().is_some_and(|p| p.senal == 3));
    assert_eq!(cliente.pc().unwrap().ajustes, suya);
}

#[test]
fn el_celular_y_la_pc_se_dicen_que_son() {
    let pc = Pc::abrir("equipo");
    let (cliente, _) = emparejar(&pc);
    // Esta PC no captura, así que no ofrece el parlante; tocar lo del celular, sí. Que la controlen, solo en Windows.
    let control = if cfg!(windows) { CAP_CONTROL } else { 0 };
    let capacidades = CAP_MUSICA_A_PC | CAP_VOLUMEN | CAP_MEJORAS | CAP_BATERIAS | CAP_ENVIAR | control;
    let suyo = Equipo { version: Version::ESTA, capacidades, android: 0 };
    hasta("el celular sabe qué PC es", || cliente.equipo() == Some(suyo));
    let capacidades = CAP_PARLANTE | CAP_POR_APP | CAP_MUSICA_A_PC | CAP_BATERIAS | CAP_MI_MUSICA | CAP_ENVIAR;
    let del_celular = Equipo { version: Version::ESTA, capacidades, android: 0 };
    hasta("la PC sabe qué celular es", || *pc.oido.equipo.lock().unwrap() == Some(del_celular));
}

#[test]
fn tras_un_corte_no_se_recuerda_que_pc_era() {
    let (_pc, cliente, sesion) = pc_de_mentira("olvida-equipo");
    assert_eq!(cliente.equipo(), None);
    decir(&sesion, Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades: CAP_PARLANTE, android: 0 }));
    hasta("el celular sabe qué PC es", || cliente.equipo().is_some());
    sesion.cerrar();
    hasta("lo olvida al cortarse", || cliente.equipo().is_none());
}

/// Lo primero que mande el celular que sirva.
fn del_celular<T>(pc: &Pc, sesion: &Sesion, que: &str, sirve: impl Fn(&[u8]) -> Option<T>) -> T {
    pc.entorno.block_on(async {
        let buscar = async {
            loop {
                if let Some(visto) = sirve(&sesion.recibir().await.unwrap()) {
                    break visto;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(3), buscar).await.unwrap_or_else(|_| panic!("no llegó: {que}"))
    })
}

fn envio(datos: &[u8]) -> Option<Mensaje> {
    Mensaje::leer(datos).filter(|m| matches!(m, Mensaje::Envio { .. }))
}

fn decir_que_recibe(sesion: &Sesion, capacidades: u32) {
    decir(sesion, Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: 0 }));
}

const MUSICA: [i16; MUESTRAS_MUSICA] = [3_000; MUESTRAS_MUSICA];

#[test]
fn sin_que_la_pc_sepa_recibir_no_se_manda_nada() {
    let (pc, cliente, sesion) = pc_de_mentira("no-recibe");
    assert_eq!(cliente.sabe_recibir(), -1);
    cliente.avisar_envio(true, "", None);
    cliente.enviar_musica(&MUSICA);
    decir_que_recibe(&sesion, CAP_PARLANTE | CAP_POR_APP);
    hasta("la PC dice que no sabe", || cliente.sabe_recibir() == 0);
    for _ in 0..20 {
        cliente.enviar_musica(&MUSICA);
        sleep(Duration::from_millis(10));
    }
    // Dos latidos y pico: nada de música ni de avisos de envío.
    pc.entorno.block_on(async {
        let oir = async {
            loop {
                let datos = sesion.recibir().await.unwrap();
                assert!(Trama::leer_musica(&datos).is_err() && envio(&datos).is_none(), "{datos:?}");
            }
        };
        assert!(tokio::time::timeout(Duration::from_millis(2_300), oir).await.is_err());
    });
}

#[test]
fn la_musica_del_celular_llega_numerada_y_con_sus_huecos() {
    let (pc, cliente, sesion) = pc_de_mentira("musica-a-pc");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC);
    hasta("la PC sabe recibir", || cliente.sabe_recibir() == 1);
    for _ in 0..3 {
        cliente.enviar_musica(&MUSICA);
        sleep(Duration::from_millis(10));
    }
    sleep(Duration::from_millis(300));
    cliente.enviar_musica(&MUSICA);
    let tramas: Vec<Trama> = (0..4)
        .map(|_| del_celular(&pc, &sesion, "la música", |d| Trama::leer_musica(d).ok()))
        .collect();
    let seqs: Vec<u32> = tramas.iter().map(|t| t.seq).collect();
    assert_eq!(seqs[..3], [0, 1, 2], "{seqs:?}");
    // La pausa salta la cuenta: la PC calla ese rato en vez de atrasarse.
    assert!(seqs[3] >= 28, "{seqs:?}");
    let mut decodificador = DecodificadorMusica::nuevo().unwrap();
    for trama in &tramas {
        decodificador.decodificar(Some(&trama.carga)).unwrap();
    }
}

#[test]
fn la_pc_solo_puede_pedir_parar() {
    let (pc, cliente, sesion) = pc_de_mentira("parar");
    assert_eq!(cliente.recibe(), 0);
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC);
    let dice = |sonando, parar| decir(&sesion, Mensaje::Recibe { sonando, parar, volumen: None });
    // Un «Parar» de antes de empezar.
    dice(false, 4);
    hasta("llega lo de la PC", || cliente.recibe() == 2);
    cliente.avisar_envio(true, "", None);
    assert_eq!(cliente.recibe(), 0);
    dice(true, 4);
    hasta("suena, sin pedir parar", || cliente.recibe() == 1);
    dice(true, 5);
    hasta("uno nuevo sí pide parar", || cliente.recibe() == 3);
    // Seguir enviando, cambiando de fuente, no lo da por atendido.
    cliente.avisar_envio(true, "Spotify", Some("Netflix"));
    assert_eq!(cliente.recibe(), 3);
    let dicho = Mensaje::Envio { enviando: true, parado: 4, fuente: "Spotify".into(), negada: Some("Netflix".into()) };
    del_celular(&pc, &sesion, "lo que envía", |d| envio(d).filter(|m| *m == dicho));
    cliente.avisar_envio(false, "Spotify", None);
    assert_eq!(cliente.recibe(), 1);
    let parado = Mensaje::Envio { enviando: false, parado: 5, fuente: "Spotify".into(), negada: None };
    del_celular(&pc, &sesion, "que paró", |d| envio(d).filter(|m| *m == parado));
    // Uno llegado mientras no enviaba no corta el siguiente envío.
    dice(false, 6);
    hasta("llega el otro", || cliente.recibe() == 2);
    cliente.avisar_envio(true, "", None);
    assert_eq!(cliente.recibe(), 0);
}

/// Tras un corte se olvida lo de la PC, pero no lo que el celular está haciendo.
#[test]
fn al_volver_la_senal_el_celular_cuenta_que_sigue_enviando() {
    let (pc, cliente, sesion) = pc_de_mentira("envio-corte");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC);
    decir(&sesion, Mensaje::Recibe { sonando: true, parar: 3, volumen: None });
    hasta("llega lo de la PC", || cliente.recibe() & 1 == 1);
    cliente.avisar_envio(true, "Spotify", Some(""));
    let servidor = pc.servidor.clone();
    sesion.cerrar();
    hasta("olvida lo de la PC", || cliente.recibe() == 0);
    let otra = pc.entorno.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), servidor.aceptar()).await.unwrap().unwrap()
    });
    decir_que_recibe(&otra, CAP_MUSICA_A_PC);
    let dicho = Mensaje::Envio { enviando: true, parado: 0, fuente: "Spotify".into(), negada: Some(String::new()) };
    del_celular(&pc, &otra, "que sigue enviando", |d| envio(d).filter(|m| *m == dicho));
}

/// El primer cambio de volumen que mande el celular con ese valor.
fn numero_de(pc: &Pc, sesion: &Sesion, pide: u8) -> u16 {
    del_celular(pc, sesion, &format!("el volumen {pide}"), |d| match Mensaje::leer(d) {
        Some(Mensaje::Volumen { n, valor }) if valor == pide => Some(n),
        _ => None,
    })
}

/// Que en algo más de un latido no llegue ningún cambio de volumen.
fn sin_pedir_volumen(pc: &Pc, sesion: &Sesion) {
    pc.entorno.block_on(async {
        let oir = async {
            loop {
                let datos = sesion.recibir().await.unwrap();
                assert!(!matches!(Mensaje::leer(&datos), Some(Mensaje::Volumen { .. })), "{datos:?}");
            }
        };
        assert!(tokio::time::timeout(Duration::from_millis(1_300), oir).await.is_err());
    });
}

/// La PC dice su volumen; `parar` cambia en cada uno para saber que llegó.
fn decir_volumen(cliente: &Cliente, sesion: &Sesion, parar: u16, volumen: Option<(u8, u16)>) {
    // Atender el anterior deja a la vista el nuevo.
    cliente.avisar_envio(false, "", None);
    cliente.avisar_envio(true, "", None);
    assert_eq!(cliente.recibe() & 2, 0);
    decir(sesion, Mensaje::Recibe { sonando: true, parar, volumen });
    hasta("llega lo de la PC", || cliente.recibe() & 2 != 0);
}

#[test]
fn las_teclas_suman_sobre_lo_pedido_y_se_repiten_hasta_que_la_pc_confirma() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen");
    assert_eq!(cliente.sabe_volumen(), -1);
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    hasta("la PC sabe", || cliente.sabe_volumen() == 1);
    // Aún no se sabe a cuánto está: no hay de dónde sumar.
    cliente.avisar_envio(true, "", None);
    cliente.mover_volumen(1);
    sin_pedir_volumen(&pc, &sesion);

    decir_volumen(&cliente, &sesion, 1, Some((80, 0)));
    cliente.mover_volumen(1);
    let n = numero_de(&pc, &sesion, 85);
    assert_ne!(n, 0);
    // Se repite solo, con su número, y lo siguiente se suma a lo pedido.
    assert_eq!(numero_de(&pc, &sesion, 85), n);
    cliente.mover_volumen(2);
    let otro = numero_de(&pc, &sesion, 95);
    assert_ne!(otro, n);
    // Confirmado, y luego movido en la PC: se sigue desde ahí.
    decir(&sesion, Mensaje::Recibe { sonando: true, parar: 2, volumen: Some((95, otro)) });
    decir(&sesion, Mensaje::Recibe { sonando: true, parar: 2, volumen: Some((40, otro)) });
    sleep(Duration::from_millis(300));
    cliente.mover_volumen(-1);
    numero_de(&pc, &sesion, 35);
}

/// Otro «Recibe» de la PC, con el envío en marcha; `sonando` alterna para saber
/// que llegó.
fn y_luego_dice(cliente: &Cliente, sesion: &Sesion, volumen: (u8, u16)) {
    let sonando = cliente.recibe() & 1 == 0;
    decir(sesion, Mensaje::Recibe { sonando, parar: 1, volumen: Some(volumen) });
    hasta("llega lo de la PC", || (cliente.recibe() & 1 != 0) == sonando);
}

#[test]
fn si_mueven_la_barra_de_la_pc_gana_a_lo_pendiente() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen-barra");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    decir_volumen(&cliente, &sesion, 1, Some((80, 0)));
    cliente.mover_volumen(1);
    let n = numero_de(&pc, &sesion, 85);
    // Aún no le llega: el mismo volumen de antes no olvida lo pedido.
    y_luego_dice(&cliente, &sesion, (80, 0));
    assert_eq!(numero_de(&pc, &sesion, 85), n);
    assert_eq!(numero_de(&pc, &sesion, 85), n);
    // Otro volumen sin haber aplicado nada nuevo es la barra.
    y_luego_dice(&cliente, &sesion, (40, 0));
    sin_pedir_volumen(&pc, &sesion);
    cliente.mover_volumen(1);
    numero_de(&pc, &sesion, 45);
}

#[test]
fn un_volumen_atrasado_de_la_pc_no_cuenta() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen-atrasado");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    decir_volumen(&cliente, &sesion, 1, Some((80, 0)));
    cliente.mover_volumen(1);
    let n = numero_de(&pc, &sesion, 85);
    y_luego_dice(&cliente, &sesion, (85, n));
    y_luego_dice(&cliente, &sesion, (30, 0));
    cliente.mover_volumen(1);
    let n = numero_de(&pc, &sesion, 90);
    // La cuenta da la vuelta: el 1 va detrás del último número.
    for dicho in [(90, n), (50, 30_000), (55, 60_000), (60, u16::MAX), (65, 1), (10, u16::MAX)] {
        y_luego_dice(&cliente, &sesion, dicho);
    }
    cliente.mover_volumen(1);
    numero_de(&pc, &sesion, 70);
}

#[test]
fn en_el_tope_no_se_pide_nada() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen-tope");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    decir_volumen(&cliente, &sesion, 1, Some((100, 0)));
    cliente.mover_volumen(3);
    sin_pedir_volumen(&pc, &sesion);
}

/// Una PC que no dice que sabe, o que no dice a cuánto está, no recibe nada.
#[test]
fn a_una_pc_que_no_sabe_no_se_le_pide_volumen() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen-antes");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC);
    hasta("la PC dice qué es", || cliente.sabe_volumen() == 0);
    decir_volumen(&cliente, &sesion, 1, Some((80, 0)));
    cliente.mover_volumen(1);
    sin_pedir_volumen(&pc, &sesion);
}

#[test]
fn al_dejar_de_enviar_se_olvida_lo_pedido() {
    let (pc, cliente, sesion) = pc_de_mentira("volumen-parar");
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    decir_volumen(&cliente, &sesion, 1, Some((80, 0)));
    cliente.mover_volumen(1);
    numero_de(&pc, &sesion, 85);
    cliente.avisar_envio(false, "", None);
    let paro = |d: &[u8]| envio(d).filter(|m| matches!(m, Mensaje::Envio { enviando: false, .. }));
    del_celular(&pc, &sesion, "que paró", paro);
    sin_pedir_volumen(&pc, &sesion);
    // Sin enviar, las teclas no son de la PC.
    cliente.mover_volumen(1);
    sin_pedir_volumen(&pc, &sesion);
}

#[test]
fn olvidado_no_insiste() {
    let pc = Pc::abrir("olvidado");
    let (cliente, guardada) = emparejar(&pc);
    let huella = pc.servidor().conocidos()[0];
    pc.servidor().olvidar(&huella).unwrap();
    esperar(&cliente, Estado::Olvidado, 5);
    sleep(Duration::from_secs(3));
    assert_eq!(cliente.estado(), Estado::Olvidado);
    // Y quien llega con lo guardado, sin estar ya en la lista, se entera igual.
    let otro = Cliente::reconectar(Identidad::nueva().unwrap(), guardada).unwrap();
    esperar(&otro, Estado::Olvidado, 5);
}

#[test]
fn reemplazado_no_insiste() {
    let pc = Pc::abrir("reemplazo");
    let (primero, _) = emparejar(&pc);
    let (_segundo, _) = emparejar(&pc);
    esperar(&primero, Estado::Reemplazado, 5);
    sleep(Duration::from_secs(3));
    assert_eq!(primero.estado(), Estado::Reemplazado);
    assert_eq!(pc.conexiones.load(Ordering::Relaxed), 2);
}

#[test]
fn sin_pc_lo_dice_y_sigue_intentando() {
    let pc = PcGuardada::nueva(Identidad::nueva().unwrap().huella(), "127.0.0.1:9".parse().unwrap());
    let cliente = Cliente::reconectar(Identidad::nueva().unwrap(), pc).unwrap();
    assert_eq!(cliente.estado(), Estado::Conectando);
    cliente.enviar(&[0; 480]);
    esperar(&cliente, Estado::SinPc, 25);
}

// --- Varias direcciones de la misma PC. ---

fn direccion(n: u16) -> SocketAddr {
    format!("127.0.0.1:{n}").parse().unwrap()
}

/// Lo guardado con estas direcciones, la primera delante.
fn guardada_con(huella: Huella, direcciones: &[SocketAddr]) -> PcGuardada {
    let otras: String = direcciones[1..].iter().map(|d| format!(" {d}")).collect();
    PcGuardada::de_texto(&format!("{huella} {}\n{huella}{otras}", direcciones[0])).unwrap()
}

#[test]
fn lo_guardado_por_la_0_5_se_lee_igual() {
    let huella = Identidad::nueva().unwrap().huella();
    let antes = format!("{huella} 127.0.0.1:1");
    let pc = PcGuardada::de_texto(&antes).unwrap();
    assert_eq!(pc.direcciones(), [direccion(1)]);
    assert_eq!(pc.a_texto(), antes);
    // Las demás van en su línea; la primera, como siempre.
    let pc = guardada_con(huella, &[direccion(1), direccion(2)]);
    assert_eq!(pc.a_texto(), format!("{antes}\n{huella} 127.0.0.1:2"));
    assert_eq!(PcGuardada::de_texto(&pc.a_texto()).unwrap(), pc);
    // Lo que no se entiende, se repite o sobra no se lleva la buena.
    let muchas = format!("{antes}\n{huella} nada 127.0.0.1:1 127.0.0.1:2 127.0.0.1:3 127.0.0.1:4 127.0.0.1:5");
    assert_eq!(PcGuardada::de_texto(&muchas).unwrap().direcciones(), [1, 2, 3, 4].map(direccion));
    for rara in ["", "basura", "basura 127.0.0.1:2"] {
        assert_eq!(PcGuardada::de_texto(&format!("{antes}\n{rara}")).unwrap().direcciones(), [direccion(1)]);
    }
    // Las de otra PC, que quedaron ahí al emparejar con un programa anterior, no.
    let otra = Identidad::nueva().unwrap().huella();
    let mezcla = format!("{antes}\n{otra} 127.0.0.1:2");
    assert_eq!(PcGuardada::de_texto(&mezcla).unwrap().direcciones(), [direccion(1)]);
}

/// Las direcciones que saca la 0.6.3 de lo guardado: copiado de su `de_texto`.
fn direcciones_en_la_0_6_3(texto: &str) -> Vec<SocketAddr> {
    let (primera, segunda) = texto.split_once('\n').unwrap_or((texto, ""));
    let (huella, direccion) = primera.split_once(' ').unwrap();
    let huella: Huella = huella.parse().unwrap();
    let mut direcciones: Vec<SocketAddr> = vec![direccion.parse().unwrap()];
    let mut otras = segunda.split_whitespace();
    if otras.next().and_then(|h| h.parse::<Huella>().ok()) == Some(huella) {
        for direccion in otras.filter_map(|d| d.parse().ok()) {
            if direcciones.len() < 4 && !direcciones.contains(&direccion) {
                direcciones.push(direccion);
            }
        }
    }
    direcciones
}

/// Como lo parte y lo vuelve a juntar `Boveda.kt`.
fn por_la_boveda(texto: &str) -> String {
    let (pc, otras) = texto.split_once('\n').unwrap_or((texto, ""));
    if otras.is_empty() { pc.to_string() } else { format!("{pc}\n{otras}") }
}

#[test]
fn el_nombre_se_guarda_y_la_0_6_3_no_se_entera() {
    let huella = Identidad::nueva().unwrap().huella();
    let largo = "a".repeat(63);
    for cuantas in 1..=4 {
        let suyas: Vec<SocketAddr> = (1..=cuantas).map(direccion).collect();
        let otras: String = suyas[1..].iter().map(|d| format!(" {d}")).collect();
        for nombre in ["SALA1", "PC-1", "127", largo.as_str()] {
            let texto = format!("{huella} {}\n{huella}{otras}\n{nombre}", suyas[0]);
            let pc = PcGuardada::de_texto(&texto).unwrap();
            assert_eq!((pc.nombre(), pc.direcciones()), (nombre, &suyas[..]));
            assert_eq!(pc.a_texto(), texto);
            let vuelta = por_la_boveda(&texto);
            assert_eq!(PcGuardada::de_texto(&vuelta).unwrap(), pc);
            assert_eq!(direcciones_en_la_0_6_3(&vuelta), suyas);
        }
    }
}

#[test]
fn un_nombre_que_no_vale_no_se_lleva_la_pc() {
    let huella = Identidad::nueva().unwrap().huella();
    let largo = "a".repeat(64);
    let buena = format!("{huella} 127.0.0.1:1\n{huella} 127.0.0.1:2");
    for malo in ["", "mi_pc", "mi pc", "sala1.local", "año", largo.as_str()] {
        let pc = PcGuardada::de_texto(&format!("{buena}\n{malo}")).unwrap();
        assert_eq!((pc.nombre(), pc.direcciones()), ("", &[direccion(1), direccion(2)][..]), "{malo}");
        // Sin nombre, byte a byte como siempre.
        assert_eq!(pc.a_texto(), buena);
    }
    // El de otra PC, que quedó ahí al emparejar con un programa anterior, tampoco.
    let otra = Identidad::nueva().unwrap().huella();
    let pc = PcGuardada::de_texto(&format!("{huella} 127.0.0.1:1\n{otra}\nSALA1")).unwrap();
    assert_eq!((pc.nombre(), pc.a_texto()), ("", format!("{huella} 127.0.0.1:1")));
}

#[test]
fn emparejar_otra_vez_conserva_el_nombre_solo_si_es_la_misma_pc() {
    let (pc, cliente, _sesion) = pc_de_mentira("nombre");
    let suya = cliente.guardada();
    drop(cliente);
    for (huella, queda) in [(suya.huella, "SALA1"), (Identidad::nueva().unwrap().huella(), "")] {
        let antes = PcGuardada::de_texto(&format!("{huella} 127.0.0.1:1\n{huella}\nSALA1")).unwrap();
        let (_, guardada) = empareja_con(&pc, Identidad::nueva().unwrap(), Some(antes));
        assert_eq!(guardada.nombre(), queda);
    }
}

#[test]
fn un_codigo_de_la_misma_pc_suma_su_direccion_y_el_de_otra_empieza_de_cero() {
    let pc = Pc::abrir("suma");
    let suya = pc.servidor().direccion();
    let (cliente, sola) = emparejar(&pc);
    drop(cliente);
    let empareja = |antes: PcGuardada| {
        let (cliente, guardada) = empareja_con(&pc, Identidad::nueva().unwrap(), Some(antes));
        // El nombre puede haber llegado ya.
        assert_eq!(cliente.guardada().direcciones(), guardada.direcciones());
        guardada
    };
    let llena = guardada_con(sola.huella, &[1, 2, 3, 4].map(direccion));
    assert_eq!(empareja(llena).direcciones(), [suya, direccion(1), direccion(2), direccion(3)]);
    let ya_estaba = guardada_con(sola.huella, &[direccion(1), suya]);
    assert_eq!(empareja(ya_estaba).direcciones(), [suya, direccion(1)]);
    let otra = guardada_con(Identidad::nueva().unwrap().huella(), &[direccion(1), direccion(2)]);
    assert_eq!(empareja(otra).direcciones(), [suya]);
}

/// La red de ese intento se va con él: sin despedirse, la PC tardaría 10 s en notarlo.
#[test]
fn cancelar_se_nota_enseguida_en_la_pc() {
    let pc = Pc::abrir("cancela");
    let mut pide = pc.servidor().pide();
    let (intento, qr) = (puerta::intento(), pc.qr());
    let entra = spawn(move || {
        puerta::emparejar(intento, &puerta::identidad_nueva().unwrap(), &qr, "", "Prueba").map(|_| ())
    });
    hasta("hay un número que enseñar", || puerta::numero(intento) >= 0);
    assert!((55_000..=60_000).contains(&(puerta::numero(intento) >> 16)), "lo que queda");
    puerta::cancelar(intento);
    let nota = async {
        let se_fue = pide.wait_for(|p| *p == Pide::Acabo(NoEntro::SeFue));
        tokio::time::timeout(Duration::from_secs(1), se_fue).await.is_ok()
    };
    assert!(pc.entorno.block_on(nota), "la PC sigue preguntando");
    assert!(matches!(entra.join().unwrap(), Err(NoEntre::Cancelado)));
    assert_eq!(puerta::numero(intento), -1);
}

/// Un celular ya emparejado, cerrado, con la identidad a mano para volver.
fn conocido(pc: &Pc) -> (Vec<u8>, PcGuardada) {
    let identidad = Identidad::nueva().unwrap().a_bytes();
    let (cliente, guardada) = empareja_con(pc, Identidad::de_bytes(&identidad).unwrap(), None);
    drop(cliente);
    (identidad, guardada)
}

fn volver(identidad: &[u8], guardada: PcGuardada) -> Cliente {
    Cliente::reconectar(Identidad::de_bytes(identidad).unwrap(), guardada).unwrap()
}

#[test]
fn vuelve_por_la_segunda_direccion_si_la_primera_no_contesta() {
    let pc = Pc::abrir("segunda");
    let (identidad, guardada) = conocido(&pc);
    let suya = pc.servidor().direccion();
    // Recibe y no contesta nunca, como la del cable ya desenchufado.
    let enchufe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let muerta = enchufe.local_addr().unwrap();
    let cliente = volver(&identidad, guardada_con(guardada.huella, &[muerta, suya]));
    // Sin acortar el plazo de la primera serían 10 s.
    esperar(&cliente, Estado::Conectado, 5);
    // La que sirvió pasa delante.
    assert_eq!(cliente.guardada().direcciones(), [suya, muerta]);
}

#[test]
fn otro_equipo_en_una_direccion_no_cuenta() {
    let pc = Pc::abrir("la-mia");
    let otra = Pc::abrir("la-ajena");
    let (identidad, guardada) = conocido(&pc);
    let (ajena, suya) = (otra.servidor().direccion(), pc.servidor().direccion());
    let cliente = volver(&identidad, guardada_con(guardada.huella, &[ajena, suya]));
    esperar(&cliente, Estado::Conectado, 5);
    assert_eq!(cliente.guardada().direcciones(), [suya, ajena]);
    assert_eq!(otra.conexiones.load(Ordering::Relaxed), 0);
    // Solo su PC puede decir que ya no lo conoce.
    let extrano = Identidad::nueva().unwrap().a_bytes();
    let rechazado = volver(&extrano, guardada_con(guardada.huella, &[ajena, suya]));
    esperar(&rechazado, Estado::Olvidado, 5);
}

/// Una red lenta delante de la PC: cada paquete tarda `tarda` en cada sentido.
/// Con `cerrada` puesta no entra nadie nuevo, pero lo abierto sigue, y se anota
/// cuándo llama cada uno.
fn red_lenta(pc: SocketAddr, tarda: Duration) -> (SocketAddr, Arc<AtomicBool>, Receiver<Instant>) {
    let frente = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
    let direccion = frente.local_addr().unwrap();
    let cerrada = Arc::new(AtomicBool::new(false));
    let (anota, llamadas) = channel();
    // Todo espera lo mismo, así que una sola cola guarda el orden.
    let (cola, por_salir) = channel::<(Instant, Vec<u8>, Arc<UdpSocket>, SocketAddr)>();
    spawn(move || {
        for (cuando, datos, por, a) in por_salir {
            sleep(cuando.saturating_duration_since(Instant::now()));
            let _ = por.send_to(&datos, a);
        }
    });
    let sin_sitio = cerrada.clone();
    spawn(move || {
        let mut hacia = HashMap::<SocketAddr, Arc<UdpSocket>>::new();
        let mut datos = [0; 65536];
        loop {
            // En Windows, mandar a uno que ya cerró deja un error en la siguiente.
            let Ok((n, celular)) = frente.recv_from(&mut datos) else { continue };
            let por = match hacia.get(&celular) {
                Some(por) => por.clone(),
                None if sin_sitio.load(Ordering::Relaxed) => {
                    let _ = anota.send(Instant::now());
                    continue;
                }
                None => {
                    let por = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
                    hacia.insert(celular, por.clone());
                    let (vuelve, cola, frente) = (por.clone(), cola.clone(), frente.clone());
                    spawn(move || {
                        let mut datos = [0; 65536];
                        loop {
                            let Ok((n, _)) = vuelve.recv_from(&mut datos) else { continue };
                            let _ = cola.send((Instant::now() + tarda, datos[..n].to_vec(), frente.clone(), celular));
                        }
                    });
                    por
                }
            };
            let _ = cola.send((Instant::now() + tarda, datos[..n].to_vec(), por, pc));
        }
    });
    (direccion, cerrada, llamadas)
}

/// El plazo corto es para la primera vuelta: si la red tarda más, las siguientes
/// dan más. Al conectar vuelve a ser corto.
#[test]
fn con_varias_direcciones_una_red_lenta_acaba_entrando() {
    let mut pc = Pc::abrir("lenta");
    let (identidad, guardada) = conocido(&pc);
    let sesiones = pc_que_corta(&mut pc);
    let enchufe = UdpSocket::bind("127.0.0.1:0").unwrap();
    let muerta = enchufe.local_addr().unwrap();
    // Ida y vuelta de 0,7 s: conectar pide unas tres, más de 1,5 s y menos de 3.
    let (lenta, cerrada, llamadas) = red_lenta(pc.servidor().direccion(), Duration::from_millis(350));
    let cliente = volver(&identidad, guardada_con(guardada.huella, &[lenta, muerta]));
    esperar(&cliente, Estado::Conectado, 12);
    // Se corta y ya no entra: la segunda se prueba 1,5 s después de la primera.
    let mut oido = [0; 2048];
    enchufe.set_nonblocking(true).unwrap();
    while enchufe.recv(&mut oido).is_ok() {}
    enchufe.set_nonblocking(false).unwrap();
    enchufe.set_read_timeout(Some(Duration::from_secs(12))).unwrap();
    cerrada.store(true, Ordering::Relaxed);
    let abiertas: Vec<Sesion> = sesiones.try_iter().collect();
    abiertas.iter().for_each(Sesion::cerrar);
    let primera = llamadas.recv_timeout(Duration::from_secs(5)).unwrap();
    enchufe.recv(&mut oido).unwrap();
    let plazo = primera.elapsed();
    assert!((1_000..2_300).contains(&plazo.as_millis()), "{plazo:?}");
}

// --- Controlar la PC. ---

fn lo_que_suena(suena: bool, va: u32, dura: u32, caratula: u16) -> Medio {
    let (programa, titulo, artista) = ("Spotify".into(), "Marea\talta".into(), "Los Faros".into());
    Medio { id: 3, suena, pausa: true, siguiente: true, salta: true, caratula, va, dura, programa, titulo, artista, ..Medio::default() }
}

/// Sin esto, a los 2,5 s la señal se da por perdida.
fn viva(sesion: &Sesion) {
    decir(sesion, Mensaje::Pc { modo: Modo::Vivo, senal: 3, escucha: Escucha::Apps, visto: 0, voz: None });
}

fn contar(sesion: &Sesion, control: Control) {
    viva(sesion);
    decir(sesion, Mensaje::Control(control));
}

/// Una PC de mentira que sabe de control y da permiso.
fn pc_que_deja(nombre: &str) -> (Pc, Cliente, Sesion) {
    let (pc, cliente, sesion) = pc_de_mentira(nombre);
    decir_que_recibe(&sesion, CAP_CONTROL);
    contar(&sesion, Control::Permiso { puede: true, visto: 0, caso: Caso::Espera });
    hasta("el celular sabe que puede", || cliente.control().is_some_and(|c| c.puede == Some(true)));
    (pc, cliente, sesion)
}

fn del_control<T>(pc: &Pc, sesion: &Sesion, que: &str, sirve: impl Fn(Control) -> Option<T>) -> T {
    del_celular(pc, sesion, que, |d| match Mensaje::leer(d) {
        Some(Mensaje::Control(c)) => sirve(c),
        _ => None,
    })
}

/// La PC que sigue: acepta a quien llame, para poder cortarle la sesión.
fn pc_que_corta(pc: &mut Pc) -> std::sync::mpsc::Receiver<Sesion> {
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    let servidor = pc.servidor.clone();
    let (entrega, sesiones) = std::sync::mpsc::channel();
    pc.entorno.spawn(async move {
        for _ in 0..8 {
            if let Ok(sesion) = servidor.aceptar().await {
                let _ = entrega.send(sesion);
            }
        }
    });
    sesiones
}

/// Que en `rato` no llegue nada de control que sea `malo`.
fn sin_control(pc: &Pc, sesion: &Sesion, rato: u64, malo: impl Fn(&Control) -> bool) {
    pc.entorno.block_on(async {
        let oir = async {
            loop {
                let datos = sesion.recibir().await.unwrap();
                assert!(!matches!(Mensaje::leer(&datos), Some(Mensaje::Control(c)) if malo(&c)), "{datos:?}");
            }
        };
        assert!(tokio::time::timeout(Duration::from_millis(rato), oir).await.is_err());
    });
}

/// Tira lo que ya salió y aún no se había leído.
fn vaciar(pc: &Pc, sesion: &Sesion) {
    pc.entorno.block_on(async {
        let hasta = tokio::time::Instant::now() + Duration::from_millis(100);
        while tokio::time::timeout_at(hasta, sesion.recibir()).await.is_ok_and(|r| r.is_ok()) {}
    });
}

fn caratula(pc: &Pc, sesion: &Sesion, numero: u16) {
    pc.entorno.block_on(sesion.enviar_caratula(numero, &[numero as u8; 500])).unwrap();
}

fn es_orden(c: &Control) -> bool {
    matches!(c, Control::Mandar { .. } | Control::Mover { .. })
}

#[test]
fn una_pc_sin_control_no_recibe_nada_de_esto() {
    let (pc, cliente, sesion) = pc_de_mentira("sin-control");
    cliente.mirar(Mira::Hoja, true, Some(0));
    decir_que_recibe(&sesion, CAP_MUSICA_A_PC | CAP_VOLUMEN);
    contar(&sesion, Control::Permiso { puede: true, visto: 0, caso: Caso::Espera });
    hasta("llega lo de la PC", || cliente.control().is_some_and(|c| c.puede == Some(true)));
    cliente.mandar(3, Orden::Siguiente);
    cliente.mover(0, 40);
    caratula(&pc, &sesion, 7);
    sin_control(&pc, &sesion, 1_500, |_| true);
    viva(&sesion);
    assert_eq!(cliente.control_caratula(7), None);
    assert_eq!(cliente.control().unwrap().orden, (Resultado::Ninguna, 0));
}

#[test]
fn lo_que_se_mira_se_repite_y_se_vuelve_a_decir_al_reconectar() {
    let (pc, cliente, sesion) = pc_de_mentira("mirar");
    cliente.mirar(Mira::Hoja, true, Some(3));
    decir_que_recibe(&sesion, CAP_CONTROL);
    let dicho = Control::Mirar { que: Mira::Hoja, baile: true, programa: 3 };
    let es = |c: Control| (c == dicho).then_some(());
    del_control(&pc, &sesion, "qué mira", es);
    del_control(&pc, &sesion, "qué mira, otra vez", es);
    let servidor = pc.servidor.clone();
    sesion.cerrar();
    let otra = pc.entorno.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), servidor.aceptar()).await.unwrap().unwrap()
    });
    decir_que_recibe(&otra, CAP_CONTROL);
    // La PC numera de nuevo en cada conexión: el programa elegido ya no vale.
    let dicho = Control::Mirar { que: Mira::Hoja, baile: true, programa: 0 };
    del_control(&pc, &otra, "qué mira, al volver", |c| (c == dicho).then_some(()));
    // Dejar de mirar se dice una vez y ya no se repite.
    cliente.mirar(Mira::Nada, false, None);
    del_control(&pc, &otra, "nada", |c| matches!(c, Control::Mirar { que: Mira::Nada, .. }).then_some(()));
    sin_control(&pc, &otra, 1_500, |_| true);
    // Si la PC sigue contando, es que no le llegó.
    contar(&otra, Control::Medio(None));
    del_control(&pc, &otra, "nada, otra vez", |c| {
        matches!(c, Control::Mirar { que: Mira::Nada, .. }).then_some(())
    });
}

#[test]
fn la_orden_se_repite_hasta_que_la_pc_la_confirma() {
    let (pc, cliente, sesion) = pc_que_deja("orden");
    cliente.mandar(3, Orden::Pausar);
    let numero = |c| match c {
        Control::Mandar { n, programa: 3, orden: Orden::Pausar } => Some(n),
        _ => None,
    };
    let n = del_control(&pc, &sesion, "la orden", numero);
    assert_ne!(n, 0);
    // Mientras va una, no sale otra.
    cliente.mandar(3, Orden::Siguiente);
    assert_eq!(del_control(&pc, &sesion, "se repite", numero), n);
    assert_eq!(cliente.control().unwrap().orden, (Resultado::Esperando, n));
    contar(&sesion, Control::Permiso { puede: true, visto: n, caso: Caso::Hecho });
    hasta("está hecha", || cliente.control().is_some_and(|c| c.orden == (Resultado::Hecha, n)));
    vaciar(&pc, &sesion);
    sin_control(&pc, &sesion, 600, es_orden);
}

#[test]
fn al_segundo_sin_confirmar_la_orden_se_olvida() {
    let (pc, cliente, sesion) = pc_que_deja("orden-muda");
    cliente.mandar(3, Orden::Seguir);
    let n = del_control(&pc, &sesion, "la orden", |c| match c {
        Control::Mandar { n, .. } => Some(n),
        _ => None,
    });
    sleep(Duration::from_millis(1_100));
    viva(&sesion);
    hasta("sin respuesta", || cliente.control().is_some_and(|c| c.orden == (Resultado::SinRespuesta, n)));
    vaciar(&pc, &sesion);
    sin_control(&pc, &sesion, 600, es_orden);
    // Lo que llegue tarde ya no cuenta.
    contar(&sesion, Control::Permiso { puede: true, visto: n, caso: Caso::Hecho });
    sleep(Duration::from_millis(200));
    assert_eq!(cliente.control().unwrap().orden, (Resultado::SinRespuesta, n));
}

#[test]
fn un_salto_se_ve_ya_y_no_rebota() {
    let (pc, cliente, sesion) = pc_que_deja("salto");
    let va = || cliente.control().unwrap().medio.unwrap().va;
    let cuenta = |va| contar(&sesion, Control::Medio(Some(lo_que_suena(false, va, 200_000, 0))));
    let salto = |ms| {
        del_control(&pc, &sesion, "el salto", |c| match c {
            Control::Mandar { n, programa: 3, orden: Orden::IrA(a) } if a == ms => Some(n),
            _ => None,
        })
    };
    let contesta = |n, caso| {
        contar(&sesion, Control::Permiso { puede: true, visto: n, caso });
        let queda = if caso == Caso::Hecho { Resultado::Hecha } else { Resultado::SinRespuesta };
        hasta("contestó", || cliente.control().is_some_and(|c| c.orden == (queda, n)));
    };
    cuenta(10_000);
    hasta("lo que suena", || cliente.control().is_some_and(|c| c.medio.is_some()));
    cliente.mandar(3, Orden::IrA(90_000));
    assert_eq!(va(), 90_000);
    salto(90_000);
    // El último reemplaza al que iba en camino; otra orden, no.
    cliente.mandar(3, Orden::IrA(120_000));
    cliente.mandar(3, Orden::Siguiente);
    let n = salto(120_000);
    // La PC aún cuenta el sitio de antes, también ya hecho.
    cuenta(10_000);
    contesta(n, Caso::Hecho);
    cuenta(10_000);
    sleep(Duration::from_millis(100));
    assert_eq!(va(), 120_000);
    // En cuanto cuenta el nuevo, manda ella.
    cuenta(120_400);
    hasta("el de la PC", || va() == 120_400);
    cuenta(30_000);
    hasta("lo movieron en la PC", || va() == 30_000);
    // Si el programa no hizo caso, vuelve.
    cliente.mandar(3, Orden::IrA(60_000));
    contesta(salto(60_000), Caso::SinRespuesta);
    assert_eq!(va(), 30_000);
    // Hecho, pero la PC sigue contando otra cosa: a los 2 s se le cree a ella.
    cliente.mandar(3, Orden::IrA(60_000));
    contesta(salto(60_000), Caso::Hecho);
    for _ in 0..11 {
        sleep(Duration::from_millis(200));
        cuenta(30_000);
    }
    hasta("se le cree a la PC", || va() == 30_000);
}

#[test]
fn un_salto_no_pasa_a_otra_cancion_ni_a_quien_no_deja() {
    let (pc, cliente, sesion) = pc_que_deja("salto-otra");
    let ensena = |medio: Medio| {
        contar(&sesion, Control::Medio(Some(medio.clone())));
        hasta("lo que suena", || cliente.control().is_some_and(|c| c.medio.as_ref() == Some(&medio)));
    };
    let una = Medio { titulo: "Una".into(), ..lo_que_suena(false, 10_000, 200_000, 0) };
    ensena(una.clone());
    cliente.mandar(3, Orden::IrA(90_000));
    ensena(Medio { titulo: "Otra".into(), va: 0, ..una.clone() });
    assert_eq!(cliente.control().unwrap().orden.0, Resultado::Ninguna);
    vaciar(&pc, &sesion);
    sin_control(&pc, &sesion, 500, es_orden);
    ensena(Medio { salta: false, ..una });
    cliente.mandar(3, Orden::IrA(90_000));
    cliente.mandar(4, Orden::IrA(90_000));
    sin_control(&pc, &sesion, 500, es_orden);
}

#[test]
fn sin_senal_no_se_guarda_nada_para_despues() {
    let (pc, cliente, sesion) = pc_que_deja("sin-senal");
    esperar(&cliente, Estado::Perdida, 5);
    assert_eq!(cliente.control(), None);
    cliente.mandar(3, Orden::Siguiente);
    cliente.mover(0, 40);
    // Tampoco un programa: lo que se mira sí se recuerda.
    cliente.mirar(Mira::Hoja, false, Some(3));
    viva(&sesion);
    esperar(&cliente, Estado::Conectado, 2);
    sin_control(&pc, &sesion, 800, |c| es_orden(c) || matches!(c, Control::Mirar { programa, .. } if *programa != 0));
    viva(&sesion);
    assert_eq!(cliente.control().unwrap().orden, (Resultado::Ninguna, 0));
}

fn volumenes(visto: u16, pc: u8, programa: u8) -> Control {
    let volumen = |valor| Volumen { valor, mudo: false };
    let suyo = Programa { id: 9, volumen: volumen(programa), en_celular: false, nombre: "Juego".into() };
    Control::Volumenes { visto, pc: Some(volumen(pc)), solo_celular: false, programas: vec![suyo] }
}

#[test]
fn la_barra_ensena_lo_del_dedo_hasta_que_la_pc_confirma() {
    let (pc, cliente, sesion) = pc_que_deja("barra");
    contar(&sesion, volumenes(0, 35, 50));
    hasta("llegan los volúmenes", || cliente.control().is_some_and(|c| c.pc.is_some()));
    // El dedo arrastra: a la PC le llegan como mucho 20 por segundo.
    let antes = Instant::now();
    for valor in 0..=60 {
        cliente.mover(0, valor);
        sleep(Duration::from_millis(5));
    }
    viva(&sesion);
    assert_eq!(cliente.control().unwrap().pc.unwrap().valor, 60);
    let cabian = antes.elapsed().as_millis() / 50 + 3;
    let mut llegados = 0;
    let n = loop {
        llegados += 1;
        let (n, valor) = del_control(&pc, &sesion, "la barra", |c| match c {
            Control::Mover { n, programa: 0, valor } => Some((n, valor)),
            _ => None,
        });
        if valor == 60 {
            break n;
        }
    };
    assert!(llegados <= cabian, "{llegados} de {cabian}");
    contar(&sesion, volumenes(n, 58, 50));
    hasta("manda la PC", || cliente.control().is_some_and(|c| c.pc.unwrap().valor == 58));
    vaciar(&pc, &sesion);
    sin_control(&pc, &sesion, 600, es_orden);
    // La de un programa, igual.
    viva(&sesion);
    cliente.mover(9, 80);
    let visto = cliente.control().unwrap();
    assert_eq!((visto.programas[0].volumen.valor, visto.pc.unwrap().valor), (80, 58));
}

#[test]
fn quitar_el_permiso_borra_todo_en_el_momento() {
    let (pc, cliente, sesion) = pc_que_deja("permiso");
    cliente.mirar(Mira::Hoja, true, Some(0));
    let todo = || {
        contar(&sesion, Control::Medio(Some(lo_que_suena(true, 0, 0, 7))));
        let fuente = Fuente { id: 3, suena: true, programa: "Chrome".into(), titulo: "x".into() };
        contar(&sesion, Control::Medios(vec![fuente]));
        contar(&sesion, volumenes(0, 35, 50));
        contar(&sesion, Control::Baile([1, 2, 3, 4, 5, 6]));
    };
    todo();
    caratula(&pc, &sesion, 7);
    hasta("llega todo", || {
        let lleno = |c: EnControl| c.medio.is_some() && !c.medios.is_empty() && !c.programas.is_empty();
        cliente.control().is_some_and(lleno) && cliente.control_caratula(7).is_some()
    });
    todo();
    hasta("baila", || cliente.control_baile() == Some([1, 2, 3, 4, 5, 6]));
    let nada = |c: &EnControl| c.medio.is_none() && c.medios.is_empty() && c.pc.is_none() && c.programas.is_empty();
    contar(&sesion, Control::Permiso { puede: false, visto: 0, caso: Caso::Espera });
    hasta("se borra", || cliente.control().is_some_and(|c| c.puede == Some(false) && nada(&c)));
    assert_eq!((cliente.control_caratula(7), cliente.control_baile()), (None, None));
    // Lo que venía de camino tampoco se guarda.
    todo();
    caratula(&pc, &sesion, 8);
    sleep(Duration::from_millis(400));
    viva(&sesion);
    assert!(nada(&cliente.control().unwrap()));
    assert_eq!((cliente.control_caratula(8), cliente.control_baile()), (None, None));
}

#[test]
fn una_caratula_vieja_que_llega_tarde_no_pasa_por_la_de_ahora() {
    let (pc, cliente, sesion) = pc_que_deja("caratula");
    contar(&sesion, Control::Medio(Some(lo_que_suena(true, 0, 0, 8))));
    caratula(&pc, &sesion, 7);
    hasta("llega la vieja", || cliente.control_caratula(7).is_some());
    assert_eq!(cliente.control_caratula(8), None);
    viva(&sesion);
    caratula(&pc, &sesion, 8);
    hasta("llega la de ahora", || cliente.control_caratula(8) == Some(vec![8; 500]));
    assert_eq!(cliente.control_caratula(7), None);
}

#[test]
fn el_avance_corre_solo_si_suena_y_no_pasa_del_final() {
    let (_pc, cliente, sesion) = pc_que_deja("avance");
    let va = || cliente.control().and_then(|c| c.medio).map_or(0, |m| m.va);
    contar(&sesion, Control::Medio(Some(lo_que_suena(true, 1_000, 1_500, 0))));
    hasta("llega", || va() >= 1_000);
    sleep(Duration::from_millis(250));
    assert!((1_200..1_500).contains(&va()), "{}", va());
    sleep(Duration::from_millis(500));
    assert_eq!(va(), 1_500);
    contar(&sesion, Control::Medio(Some(lo_que_suena(false, 700, 1_500, 0))));
    hasta("en pausa", || va() == 700);
    sleep(Duration::from_millis(200));
    assert_eq!(va(), 700);
}

/// El programa elegido lo recuerda solo el cliente: la pantalla repite sin
/// número, y un corte o una lista que ya no lo trae se lo devuelven a la PC, que
/// numera de nuevo en cada conexión.
#[test]
fn el_programa_elegido_vale_mientras_la_pc_lo_siga_contando() {
    let mut pc = Pc::abrir("elegido");
    let sesiones = pc_que_corta(&mut pc);
    let (id, _) = por_la_puerta::emparejar(pc.servidor(), pc.qr());
    let lista = |sesion: &Sesion, id: u16| {
        let fuente = Fuente { id, suena: true, programa: "Chrome".into(), titulo: "Uno".into() };
        contar(sesion, Control::Medios(vec![fuente]));
    };
    let abre = |sesion: &Sesion| {
        viva(sesion);
        decir_que_recibe(sesion, CAP_CONTROL);
        contar(sesion, Control::Permiso { puede: true, visto: 0, caso: Caso::Espera });
        lista(sesion, 3);
    };
    let ensena = |fuente: u16| hasta("llega la lista", || puerta::control(id).contains(&format!("\nfuente\t{fuente}\t")));
    let mirado = |c| match c {
        Control::Mirar { que: Mira::Hoja, programa, .. } => Some(programa),
        _ => None,
    };
    let sigue = |sesion: &Sesion, programa: u16| {
        puerta::control_mirar(id, 2, false, -1);
        vaciar(&pc, sesion);
        viva(sesion);
        assert_eq!(del_control(&pc, sesion, "qué mira", mirado), programa);
    };
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    abre(&sesion);
    ensena(3);
    puerta::control_mirar(id, 2, false, 3);
    del_control(&pc, &sesion, "el elegido", |c| mirado(c).filter(|p| *p == 3));
    sigue(&sesion, 3);
    // Tras un corte, el 3 puede ser otro.
    sesion.cerrar();
    let otra = sesiones.recv_timeout(Duration::from_secs(5)).unwrap();
    hasta("vuelve", || puerta::estado(id) == Estado::Conectado as i32);
    decir_que_recibe(&otra, CAP_CONTROL);
    assert_eq!(del_control(&pc, &otra, "qué mira, al volver", mirado), 0);
    abre(&otra);
    ensena(3);
    sigue(&otra, 0);
    // Se elige otra vez, y su programa se cierra: aunque vuelva, ya no está elegido.
    puerta::control_mirar(id, 2, false, 3);
    del_control(&pc, &otra, "el elegido de ahora", |c| mirado(c).filter(|p| *p == 3));
    lista(&otra, 5);
    ensena(5);
    sigue(&otra, 0);
    lista(&otra, 3);
    ensena(3);
    sigue(&otra, 0);
    puerta::cerrar(id);
}

/// Al revés: la PC maneja la música del celular, con los números que ve Kotlin.
#[test]
fn el_celular_obedece_a_su_pc_solo_con_permiso() {
    let mut pc = Pc::abrir("obedece");
    let sesiones = pc_que_corta(&mut pc);
    let (id, _) = por_la_puerta::emparejar(pc.servidor(), pc.qr());
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    let mira = |sesion: &Sesion| contar(sesion, Control::Mirar { que: Mira::Hoja, baile: false, programa: 0 });
    let manda = |sesion: &Sesion, n| contar(sesion, Control::Mandar { n, programa: 0, orden: Orden::Siguiente });
    let permiso = |sesion: &Sesion, que: &str| {
        del_control(&pc, sesion, que, |c| match c {
            Control::Permiso { puede, visto, caso } => Some((puede, visto, caso)),
            _ => None,
        })
    };
    let no = (false, 0, Caso::Espera);
    // Lo que se cuenta sin permiso no sale nunca.
    puerta::obedece_suena(id, 2, true);
    puerta::obedece_volumen(id, 40, false);
    mira(&sesion);
    assert_eq!(permiso(&sesion, "que no puede"), no);
    manda(&sesion, 1);
    assert_eq!(permiso(&sesion, "que sigue sin poder"), no);
    assert_eq!(puerta::obedece_esperar(id), 0);
    // Darlo se cuenta solo, y con él, lo que suena y el volumen.
    puerta::obedece_permiso(id, true);
    puerta::obedece_suena(id, 1, true);
    puerta::obedece_volumen(id, 40, true);
    assert_eq!(permiso(&sesion, "que ya puede"), (true, 0, Caso::Espera));
    mira(&sesion);
    del_control(&pc, &sesion, "lo que suena y el volumen", |c| match c {
        Control::Volumenes { visto: 0, pc: Some(Volumen { valor: 40, mudo: true }), .. } => Some(()),
        _ => None,
    });
    // Los pasos que no caben no se dicen, y una duración imposible no se sabe.
    let aparato = |que: &str| {
        del_control(&pc, &sesion, que, |c| match c {
            Control::Aparato { pasos, ondas } => Some((pasos, ondas)),
            _ => None,
        })
    };
    puerta::obedece_aparato(id, 150, false);
    assert_eq!(aparato("sus pasos"), (150, false));
    puerta::obedece_aparato(id, 256, false);
    assert_eq!(aparato("que no lo dice"), (0, false));
    let canta = |dura| {
        let [programa, titulo, artista] = ["Spotify", "Marea\nalta", "Los Faros"].map(String::from);
        puerta::obedece_cancion(id, programa, titulo, artista, dura, 61_000);
        del_control(&pc, &sesion, "la canción", |c| match c {
            Control::Medio(Some(m)) if !m.programa.is_empty() => Some((m.titulo, m.artista, m.dura, m.va)),
            _ => None,
        })
    };
    assert_eq!(canta(180_000), ("Mareaalta".into(), "Los Faros".into(), 180_000, 61_000));
    assert_eq!(canta(-1), ("Mareaalta".into(), "Los Faros".into(), 0, 0));
    // Las ondas, solo mientras la PC las mira y suena.
    assert!(!puerta::obedece_mide(id));
    contar(&sesion, Control::Mirar { que: Mira::Hoja, baile: true, programa: 0 });
    puerta::obedece_suena(id, 2, true);
    hasta("hay que medir", || puerta::obedece_mide(id));
    puerta::obedece_onda(id, &[128; 1024], 48_000_000);
    let quieta = del_control(&pc, &sesion, "las ondas", |c| match c {
        Control::Baile(cifras) => Some(cifras),
        _ => None,
    });
    assert_eq!(quieta[..3], [0; 3]);
    vaciar(&pc, &sesion);
    // Una orden, y un volumen con su valor en el segundo byte.
    manda(&sesion, 1);
    let orden = puerta::obedece_esperar(id);
    assert_eq!(orden & 0xFF, 4);
    assert!(puerta::obedece_vale(id, orden));
    // Antes de decir que está hecha: los dos avisos podrían salir en uno.
    assert_eq!(permiso(&sesion, "que llegó"), (true, 1, Caso::Espera));
    puerta::obedece_resultado(id, orden, true);
    assert_eq!(permiso(&sesion, "que está hecha"), (true, 1, Caso::Hecho));
    contar(&sesion, Control::Mover { n: 7, programa: 0, valor: 75 });
    let volumen = puerta::obedece_esperar(id);
    assert_eq!((volumen & 0xFF, volumen >> 8 & 0xFF), (5, 75));
    puerta::obedece_volumen(id, 73, false);
    puerta::obedece_resultado(id, volumen, true);
    del_control(&pc, &sesion, "el volumen que quedó", |c| match c {
        Control::Volumenes { visto: 7, pc: Some(Volumen { valor: 73, mudo: false }), .. } => Some(()),
        _ => None,
    });
    // Quitarlo a mitad de una orden.
    manda(&sesion, 2);
    let orden = puerta::obedece_esperar(id);
    assert!(puerta::obedece_vale(id, orden));
    puerta::obedece_permiso(id, false);
    assert!(!puerta::obedece_vale(id, orden));
    del_control(&pc, &sesion, "que ya no puede", |c| {
        matches!(c, Control::Permiso { puede: false, visto: 0, caso: Caso::Espera }).then_some(())
    });
    // El permiso sigue tras un corte, que es con la misma PC; lo pedido, no.
    puerta::obedece_permiso(id, true);
    manda(&sesion, 3);
    let orden = puerta::obedece_esperar(id);
    assert!(puerta::obedece_vale(id, orden));
    sesion.cerrar();
    let otra = sesiones.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!puerta::obedece_vale(id, orden));
    mira(&otra);
    assert_eq!(permiso(&otra, "que puede, al volver"), (true, 0, Caso::Espera));
    // Cerrar no aguarda a quien espera, y ese ya no encuentra a nadie.
    let espera = spawn(move || puerta::obedece_esperar(id));
    sleep(Duration::from_millis(50));
    puerta::cerrar(id);
    assert_eq!(espera.join().unwrap(), 0);
    assert_eq!(puerta::obedece_esperar(id), i64::from(puerta::SIN_CLIENTE));
    assert!(!puerta::obedece_vale(id, orden));
}

/// Lo que ve Kotlin, línea por línea.
#[test]
fn la_puerta_cuenta_el_control_en_lineas() {
    let mut pc = Pc::abrir("lineas");
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    let servidor = pc.servidor.clone();
    let (entrega, sesiones) = std::sync::mpsc::channel();
    pc.entorno.spawn(async move { entrega.send(servidor.aceptar().await.unwrap()) });
    let (id, guardada) = por_la_puerta::emparejar(pc.servidor(), pc.qr());
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(puerta::pc_guardada(id), guardada);
    assert_eq!(puerta::control(id), "-1\t-1\t-1\t0\t0");
    let soy = |menor, capacidades| {
        viva(&sesion);
        decir(&sesion, Mensaje::Equipo(Equipo { version: Version { mayor: 0, menor, parche: 0 }, capacidades, android: 0 }));
    };
    soy(5, CAP_PARLANTE);
    hasta("una PC de antes", || puerta::control(id) == "0\t1\t-1\t0\t0");
    soy(6, CAP_PARLANTE);
    hasta("una sin control, no se sabe por qué", || puerta::control(id) == "0\t-1\t-1\t0\t0");
    soy(6, CAP_CONTROL);
    contar(&sesion, Control::Permiso { puede: true, visto: 0, caso: Caso::Espera });
    contar(&sesion, Control::Medio(Some(lo_que_suena(false, 700, 1_500, 4))));
    let fuente = Fuente { id: 3, suena: true, programa: "Chrome".into(), titulo: "Uno".into() };
    contar(&sesion, Control::Medios(vec![fuente]));
    contar(&sesion, volumenes(0, 35, 50));
    let lineas = "1\t-1\t1\t0\t0\n\
                  medio\t3\t0\t1\t0\t1\t1\t4\t700\t1500\tSpotify\tMareaalta\tLos Faros\n\
                  fuente\t3\t1\tChrome\tUno\n\
                  pc\t35\t0\t0\n\
                  programa\t9\t50\t0\t0\tJuego";
    hasta("todo en líneas", || puerta::control(id) == lineas);
    // Lo imposible se ignora, sin caerse.
    puerta::control_mirar(id, 3, false, 0);
    puerta::control_mirar(id, 1, false, -2);
    puerta::control_mirar(id, 1, false, 65_536);
    puerta::control_mandar(id, 3, 4);
    puerta::control_mandar(id, 70_000, 0);
    puerta::control_saltar(id, 3, -1);
    puerta::control_saltar(id, 3, 1 << 32);
    puerta::control_saltar(id, 4, 900);
    puerta::control_mover(id, 0, 101);
    puerta::control_mover(id, -1, 5);
    assert_eq!(puerta::control_caratula(id, -1), None);
    viva(&sesion);
    assert_eq!(puerta::control(id), lineas);
    puerta::control_mandar(id, 3, 3);
    assert!(puerta::control(id).starts_with("1\t-1\t1\t1\t1\n"));
    puerta::cerrar(id);
    assert_eq!((puerta::control(id), puerta::pc_guardada(id)), (String::new(), String::new()));
    assert_eq!((puerta::control_baile(id), puerta::control_caratula(id, 4)), (0, None));
}

fn bateria(aparato: Aparato, carga: u8, cargando: bool) -> Bateria {
    Bateria { aparato, ..Bateria::propia(carga, cargando) }
}

/// Lo que cuenta el celular de sus baterías, si llega antes del plazo.
fn sus_baterias(pc: &Pc, sesion: &Sesion, plazo: Duration) -> Option<Vec<Bateria>> {
    pc.entorno.block_on(async {
        let buscar = async {
            loop {
                if let Some(Mensaje::Baterias(suyas)) = Mensaje::leer(&sesion.recibir().await.unwrap()) {
                    break suyas;
                }
            }
        };
        tokio::time::timeout(plazo, buscar).await.ok()
    })
}

#[test]
fn su_bateria_va_solo_a_quien_sabe_leerla_al_cambiar_y_cada_diez_segundos() {
    let (pc, cliente, sesion) = pc_de_mentira("bateria");
    let propia = Bateria::propia(62, false);
    let reloj = |carga| bateria(Aparato::Reloj, carga, true);
    // Venga como venga, la suya va la primera.
    cliente.avisar_baterias(vec![reloj(86), propia.clone()]);
    decir_que_recibe(&sesion, CAP_PARLANTE);
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(2_300)), None);
    decir_que_recibe(&sesion, CAP_BATERIAS);
    let suyas = |carga| Some(vec![propia.clone(), reloj(carga)]);
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_secs(3)), suyas(86));
    let contada = Instant::now();
    // Lo mismo no se repite en cada latido; se repite a los 10 s.
    cliente.avisar_baterias(suyas(86).unwrap());
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(8_000)), None);
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_secs(4)), suyas(86));
    assert!(contada.elapsed() < Duration::from_millis(11_800), "{:?}", contada.elapsed());
    // Un cambio no espera, tampoco el de un aparato.
    cliente.avisar_baterias(suyas(87).unwrap());
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(300)), suyas(87));
    // De más, van las que caben, y la suya no se queda fuera.
    let muchas: Vec<Bateria> = (1..=MAX_BATERIAS as u8).map(reloj).chain([propia.clone()]).collect();
    let caben = [&[propia.clone()][..], &muchas[..MAX_BATERIAS - 1]].concat();
    cliente.avisar_baterias(muchas);
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(300)), Some(caben));
    // Sin dato se dice una vez, y no más.
    cliente.avisar_baterias(Vec::new());
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(300)), Some(Vec::new()));
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(1_300)), None);
}

#[test]
fn su_bateria_se_vuelve_a_contar_tras_un_corte() {
    let (pc, cliente, sesion) = pc_de_mentira("bateria-corte");
    let suyas = vec![Bateria::propia(40, true), bateria(Aparato::Audifonos, 90, false)];
    cliente.avisar_baterias(suyas.clone());
    decir_que_recibe(&sesion, CAP_BATERIAS);
    let suya = Some(suyas);
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_secs(3)), suya);
    let servidor = pc.servidor.clone();
    sesion.cerrar();
    let otra = pc.entorno.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), servidor.aceptar()).await.unwrap().unwrap()
    });
    decir_que_recibe(&otra, CAP_BATERIAS);
    assert_eq!(sus_baterias(&pc, &otra, Duration::from_secs(3)), suya);
}

#[test]
fn la_bateria_de_la_pc_vive_lo_que_la_conexion() {
    let (pc, cliente, sesion) = pc_de_mentira("bateria-pc");
    assert_eq!(cliente.bateria_pc(), None);
    let dice = |sesion: &Sesion, suyas: Vec<Bateria>| {
        viva(sesion);
        decir(sesion, Mensaje::Baterias(suyas));
    };
    // Solo la del propio equipo, venga donde venga.
    let mouse = bateria(Aparato::Mouse, 9, false);
    let laptop = bateria(Aparato::Equipo, 74, true);
    dice(&sesion, vec![mouse.clone(), laptop.clone()]);
    hasta("llega", || cliente.bateria_pc() == Some((74, true)));
    dice(&sesion, vec![mouse]);
    hasta("sin la suya se borra", || cliente.bateria_pc().is_none());
    dice(&sesion, vec![laptop]);
    hasta("vuelve", || cliente.bateria_pc().is_some());
    // Sin noticias no se enseña; al volverse a oír, sigue.
    esperar(&cliente, Estado::Perdida, 5);
    assert_eq!(cliente.bateria_pc(), None);
    viva(&sesion);
    hasta("sigue", || cliente.bateria_pc() == Some((74, true)));
    let servidor = pc.servidor.clone();
    sesion.cerrar();
    let otra = pc.entorno.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), servidor.aceptar()).await.unwrap().unwrap()
    });
    viva(&otra);
    esperar(&cliente, Estado::Conectado, 5);
    assert_eq!(cliente.bateria_pc(), None);
}

#[test]
fn la_puerta_da_el_nombre_de_la_pc_y_lo_guarda() {
    let mut pc = Pc::abrir("nombre-puerta");
    let sesiones = pc_que_corta(&mut pc);
    let (id, guardada) = por_la_puerta::emparejar(pc.servidor(), pc.qr());
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!((puerta::nombre_pc(id), puerta::pc_guardada(id)), (String::new(), guardada.clone()));
    let suya = DeEstaPc { encendida: 9, suspension: None, nombre: "SALA1".into(), direcciones: Vec::new() };
    decir(&sesion, Mensaje::DeEstaPc(suya));
    hasta("llega", || puerta::nombre_pc(id) == "SALA1");
    let huella = pc.servidor().invitar().unwrap().huella;
    assert_eq!(puerta::pc_guardada(id), format!("{guardada}\n{huella}\nSALA1"));
    // Conectado y con noticias, buscar no hace nada.
    puerta::buscar(id);
    assert_eq!(puerta::busqueda(id), 0);
    // Antes de que se corte: preguntaría a la red.
    puerta::cerrar(id);
}

/// Lo que ve Kotlin: la carga y, en el bit 8, si está cargando.
#[test]
fn la_puerta_da_las_baterias_en_numeros() {
    let mut pc = Pc::abrir("bateria-puerta");
    let sesiones = pc_que_corta(&mut pc);
    let (id, _) = por_la_puerta::emparejar(pc.servidor(), pc.qr());
    let sesion = sesiones.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!((puerta::bateria_pc(id), puerta::bateria_pc(0)), (-1, -1));
    viva(&sesion);
    decir(&sesion, Mensaje::Baterias(vec![bateria(Aparato::Equipo, 74, true)]));
    hasta("cargando", || puerta::bateria_pc(id) == 74 | 1 << 8);
    viva(&sesion);
    decir(&sesion, Mensaje::Baterias(vec![bateria(Aparato::Equipo, 100, false)]));
    hasta("sin cargar", || puerta::bateria_pc(id) == 100);
    viva(&sesion);
    decir_que_recibe(&sesion, CAP_BATERIAS);
    let avisar = |numeros: &[i32], nombres: &[&str]| {
        let nombres: Vec<String> = nombres.iter().map(|n| n.to_string()).collect();
        puerta::avisar_baterias(id, numeros, &nombres);
    };
    let celular = [0, 55, 1, 140, 0, -1, 0, 0];
    let audifonos = [1, 100, 0, 0, 0, 80, 1, 0];
    let reloj = [6, 86, 1, 15, 1, -1, 0, 180];
    avisar(&[reloj, celular, audifonos].concat(), &["Fit3", "Mi celular", "Buds"]);
    let falta = |minutos, estimado| Some(Falta { minutos, estimado });
    let propia = Bateria { falta: falta(140, false), ..Bateria::propia(55, true) };
    let fit3 = Bateria { falta: falta(15, true), hace: 180, nombre: "Fit3".into(), ..bateria(Aparato::Reloj, 86, true) };
    let estuche = Some(Estuche { carga: 80, cargando: true });
    let buds = Bateria { estuche, nombre: "Buds".into(), ..bateria(Aparato::Audifonos, 100, false) };
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_secs(3)), Some(vec![propia, fit3, buds]));

    // Lo imposible es que no hay dato, y la propia sin carga no se manda.
    let raro = [-7, 356, 2, 15, 1, 101, 1, i32::MAX];
    avisar(&[raro, [0, 101, 1, 0, 0, -1, 0, 0]].concat(), &["", ""]);
    let nada = Bateria { carga: None, hace: u16::MAX, ..bateria(Aparato::Otro, 0, false) };
    assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(500)), Some(vec![nada]));
    // Un número o un nombre de más o de menos: ninguna.
    let malos: [(&[i32], &[&str]); 3] = [(&celular[..7], &[""]), (&celular, &[]), (&celular, &["", ""])];
    for (minutos, (numeros, nombres)) in [-1, 1441, 65_551].into_iter().zip(malos) {
        avisar(&[1, 50, 1, minutos, 1, 256, 1, -1], &[""]);
        let sin_tiempo = Some(vec![bateria(Aparato::Audifonos, 50, true)]);
        assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(500)), sin_tiempo, "{minutos}");
        avisar(numeros, nombres);
        assert_eq!(sus_baterias(&pc, &sesion, Duration::from_millis(500)), Some(Vec::new()), "{numeros:?}");
    }
    puerta::avisar_baterias(0, &celular, &[String::new()]);
    puerta::cerrar(id);
}
