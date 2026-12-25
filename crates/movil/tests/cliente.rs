//! El celular, sin celular: su cliente contra la PC de verdad en 127.0.0.1.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use audio::MAX_CARGA;
use audio::codec::CodificadorMusica;
use audio::trama::{CABECERA, Trama};
use enlace::confianza::Confianza;
use enlace::estado::{App, CAP_PARLANTE, CAP_POR_APP, Clase, Equipo, Escucha, Mensaje, Mic, Modo};
use novedad::Version;
use enlace::identidad::Identidad;
use enlace::sesion::{Servidor, Sesion};
use enlace::voz::{RUIDO, VOLUMEN, Voz};
use pc::recepcion::Aviso;
use pc::{Destino, Mezcla, Salida, abrir};
use rustwaves::{Cliente, Estado, PcGuardada};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

struct Pc {
    entorno: Runtime,
    /// Vacío solo mientras se reinicia.
    servidor: Option<Arc<Servidor>>,
    tarea: JoinHandle<()>,
    mezcla: Arc<Mezcla>,
    conexiones: Arc<AtomicUsize>,
    carpeta: PathBuf,
    identidad: Vec<u8>,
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
        Pc { entorno, servidor: Some(servidor), tarea, mezcla, conexiones, carpeta, identidad, oido, _salida: salida }
    }

    /// Cierra y vuelve a abrir en el mismo puerto, como al reiniciar el programa.
    fn reiniciar(&mut self) {
        let puerto = self.servidor().direccion();
        self.tarea.abort();
        let _ = self.entorno.block_on(&mut self.tarea);
        self.servidor = None;
        sleep(Duration::from_millis(500));
        let (servidor, tarea) = escuchar(
            &self.entorno,
            &self.carpeta,
            &self.identidad,
            puerto,
            &self.mezcla,
            &self.conexiones,
            &self.oido,
        );
        (self.servidor, self.tarea) = (Some(servidor), tarea);
    }

    fn servidor(&self) -> &Servidor {
        self.servidor.as_ref().unwrap()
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
        Aviso::Voz(_) | Aviso::Parlante(..) | Aviso::SinCaptura(_) | Aviso::SinNoticias | Aviso::NoSeGuardo(_) => {}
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

fn emparejar(pc: &Pc) -> (Cliente, PcGuardada) {
    let (cliente, guardada) = Cliente::emparejar(Identidad::nueva().unwrap(), &pc.qr()).unwrap();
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

#[test]
fn vuelve_solo_cuando_la_pc_reinicia() {
    let mut pc = Pc::abrir("reinicio");
    let (cliente, _) = emparejar(&pc);
    pc.reiniciar();
    let antes = pc.sonadas();
    let limite = Instant::now() + Duration::from_secs(20);
    while pc.conexiones.load(Ordering::Relaxed) < 2 {
        assert!(Instant::now() < limite, "no volvió: {:?}", cliente.estado());
        sleep(Duration::from_millis(50));
    }
    esperar(&cliente, Estado::Conectado, 5);
    hablar(&cliente);
    assert!(pc.sonadas() > antes + 75);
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
fn al_salir_en_la_pc_el_celular_lo_sabe_y_vuelve_con_ella() {
    let mut pc = Pc::abrir("salir");
    let (cliente, _) = emparejar(&pc);
    pc.servidor().despedir();
    esperar(&cliente, Estado::PcCerrada, 2);
    pc.reiniciar();
    esperar(&cliente, Estado::Conectado, 20);
}

/// Si la PC desaparece sin despedirse, se nota en segundos y no a los diez.
#[test]
fn si_la_pc_calla_la_senal_se_da_por_perdida() {
    let mut pc = Pc::abrir("calla");
    pc.tarea.abort();
    let _ = pc.entorno.block_on(&mut pc.tarea);
    // Alguien admite la sesión y la deja abierta, pero no contesta nada.
    let servidor = pc.servidor.clone().unwrap();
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
    let servidor = pc.servidor.clone().unwrap();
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
    let servidor = pc.servidor.clone().unwrap();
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
    // Esta PC no captura, así que no ofrece el parlante.
    let suyo = Equipo { version: Version::ESTA, capacidades: 0 };
    hasta("el celular sabe qué PC es", || cliente.equipo() == Some(suyo));
    let del_celular = Equipo { version: Version::ESTA, capacidades: CAP_PARLANTE | CAP_POR_APP };
    hasta("la PC sabe qué celular es", || *pc.oido.equipo.lock().unwrap() == Some(del_celular));
}

#[test]
fn tras_un_corte_no_se_recuerda_que_pc_era() {
    let (_pc, cliente, sesion) = pc_de_mentira("olvida-equipo");
    assert_eq!(cliente.equipo(), None);
    decir(&sesion, Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades: CAP_PARLANTE }));
    hasta("el celular sabe qué PC es", || cliente.equipo().is_some());
    sesion.cerrar();
    hasta("lo olvida al cortarse", || cliente.equipo().is_none());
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
    let pc = PcGuardada { huella: Identidad::nueva().unwrap().huella(), direccion: "127.0.0.1:9".parse().unwrap() };
    let cliente = Cliente::reconectar(Identidad::nueva().unwrap(), pc).unwrap();
    assert_eq!(cliente.estado(), Estado::Conectando);
    cliente.enviar(&[0; 480]);
    esperar(&cliente, Estado::SinPc, 25);
}
