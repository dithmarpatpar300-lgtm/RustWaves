//! El lado del celular: emparejar, mantener la conexión, mandar la voz y lo
//! que suena en él, y recibir la música de la PC.

use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use audio::codec::Codificador;
use audio::trama::{CABECERA, Trama};
use audio::{MAX_CARGA, MUESTRAS_MUSICA};
use bytes::{Bytes, BytesMut};
use enlace::Error;
use enlace::aparatos::{Aparato, Bateria, MAX_BATERIAS, MAX_NOMBRE_PC, Suspension};
use enlace::estado::{
    App, CAP_BATERIAS, CAP_CONTROL, CAP_ENVIAR, CAP_MEJORAS, CAP_MI_MUSICA, CAP_MUSICA_A_PC, CAP_PARLANTE,
    CAP_POR_APP, CAP_VOLUMEN, Clase, Equipo, Escucha, LATIDO_HABLANDO, LATIDO_QUIETO, Mensaje, Mic, Modo, Pedido,
    SILENCIO, es_posterior,
};
use enlace::identidad::{Huella, Identidad};
use enlace::invitacion::Invitacion;
use enlace::manejo::Manejo;
use enlace::sesion::{Corte, NoEntre, Sesion, conectar};
use enlace::voz::{Campos, DE_SIEMPRE, PERFIL, Perfil, TODOS, Voz as Ajustes};
use novedad::Version;
use tokio::runtime::Runtime;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::buscar::{Red, Vuelta};
use crate::envio::{Cola, Subida, volumen_pedido};
use crate::musica::Musica;
use crate::obedece::Obediencia;
use crate::traspaso::envios;

/// Sin contestar este tiempo al abrir, se avisa que no se encuentra la PC.
const PACIENCIA: Duration = Duration::from_secs(10);
const REINTENTO: Duration = Duration::from_secs(2);
/// Cuánto se sigue hablando sin señal antes de darla por perdida del todo.
pub const GRACIA: Duration = Duration::from_secs(30);
/// Cada cuánto se le repiten a la PC las baterías: un aviso se puede perder.
const REPETIR_BATERIAS: Duration = Duration::from_secs(10);

/// Cuántas direcciones de la PC se recuerdan: el wifi, el cable y alguna más.
const MAX_DIRECCIONES: usize = 4;
/// Lo que se espera a cada dirección cuando hay otras que probar.
const PLAZO_DIRECCION: Duration = Duration::from_millis(1500);
/// A lo que llega al alargarse: lo mismo que se le da a una sola.
const PLAZO_DIRECCION_LENTA: Duration = Duration::from_secs(10);
/// Lo que nadie que conteste por el nombre le quita a una guardada: si la PC no
/// se movió, entra ahí.
const VENTAJA: Duration = Duration::from_millis(500);

/// La PC emparejada, tal como se guarda en el celular. A la PC la distingue su
/// huella; las direcciones solo dicen dónde buscarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcGuardada {
    pub huella: Huella,
    /// De 1 a [`MAX_DIRECCIONES`], la última que sirvió primero.
    direcciones: Vec<SocketAddr>,
    /// El que contesta en la red, como lo dijo ella; vacío si no se sabe.
    nombre: String,
}

/// Si se puede preguntar por él en la red: la misma regla con que lo dice la PC.
fn es_nombre(nombre: &str) -> bool {
    nombre.len() <= MAX_NOMBRE_PC && nombre.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl PcGuardada {
    pub fn nueva(huella: Huella, direccion: SocketAddr) -> PcGuardada {
        PcGuardada { huella, direcciones: vec![direccion], nombre: String::new() }
    }

    pub fn direcciones(&self) -> &[SocketAddr] {
        &self.direcciones
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Pone `direccion` delante; si ya no caben, sale la más vieja.
    fn al_frente(&mut self, direccion: SocketAddr) {
        self.direcciones.retain(|d| *d != direccion);
        self.direcciones.insert(0, direccion);
        self.direcciones.truncate(MAX_DIRECCIONES);
    }

    /// Primera línea, «huella dirección», como siempre; si hay más, van en la
    /// segunda, también tras la huella. El nombre, si se sabe, en la tercera: un
    /// programa anterior lo lee como otra dirección, no la entiende y la ignora.
    pub fn a_texto(&self) -> String {
        let mut texto = format!("{} {}", self.huella, self.direcciones[0]);
        if self.direcciones.len() > 1 || !self.nombre.is_empty() {
            texto.push_str(&format!("\n{}", self.huella));
            for direccion in &self.direcciones[1..] {
                texto.push_str(&format!(" {direccion}"));
            }
        }
        if !self.nombre.is_empty() {
            texto.push_str(&format!("\n{}", self.nombre));
        }
        texto
    }

    pub fn de_texto(texto: &str) -> Result<PcGuardada, Error> {
        let malo = || Error::Formato("PC guardada");
        let mut lineas = texto.split('\n');
        let (primera, segunda) = (lineas.next().unwrap_or_default(), lineas.next().unwrap_or_default());
        let (huella, direccion) = primera.split_once(' ').ok_or_else(malo)?;
        let mut pc = PcGuardada::nueva(huella.parse()?, direccion.parse().map_err(|_| malo())?);
        // Lo que no se entienda ahí, o sea de otra PC, se ignora sin perder la buena.
        let mut otras = segunda.split_whitespace();
        if otras.next().and_then(|h| h.parse::<Huella>().ok()) == Some(pc.huella) {
            for direccion in otras.filter_map(|d| d.parse().ok()) {
                if pc.direcciones.len() < MAX_DIRECCIONES && !pc.direcciones.contains(&direccion) {
                    pc.direcciones.push(direccion);
                }
            }
            pc.nombre = lineas.next().filter(|n| es_nombre(n)).unwrap_or_default().to_string();
        }
        Ok(pc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Conectando,
    Conectado,
    /// No contesta; se sigue intentando.
    SinPc,
    /// Otro celular tomó el lugar; no se insiste.
    Reemplazado,
    /// La PC ya no confía en este; hay que emparejar de nuevo.
    Olvidado,
    /// La persona cerró el programa de la PC; se espera a que vuelva.
    PcCerrada,
    /// Había conexión y dejaron de llegar noticias.
    Perdida,
}

/// Cómo va la búsqueda que pidió la persona. La que empieza sola no se cuenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busqueda {
    Nada,
    Buscando,
    /// Terminó sin encontrarla, hasta que conecte o se busque otra vez.
    SinExito,
}

/// Lo que se le pide a la tarea que mantiene la conexión.
enum Toque {
    Buscar,
    Parar,
}

/// Lo último que dijo la PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnPc {
    pub modo: Modo,
    /// Cómo le llega la voz, de 0 (sin medir) a 3 (buena).
    pub senal: u8,
    pub escucha: Escucha,
    /// Los ajustes guardados para este celular, ya con lo que está pedido.
    pub ajustes: Ajustes,
}

struct Enlace {
    estado: Estado,
    sesion: Option<Arc<Sesion>>,
    /// Con qué PC, y dónde buscarla.
    guardada: PcGuardada,
    /// Las direcciones que ella dijo tener. No se guardan: solo sirven para buscarla.
    dichas: Vec<Ipv4Addr>,
    /// El toque que la tarea aún no atiende, o que volvió la red.
    toque: Option<Toque>,
    busqueda: Busqueda,
    /// `None` hasta que la PC lo diga.
    pc: Option<EnPc>,
    /// El cambio de ajustes que la PC aún no confirma.
    pedido: Option<Pedido>,
    /// El número del último pedido.
    n: u16,
    /// Cuándo se oyó a la PC por última vez.
    ultima: Instant,
    mic: Mic,
    nombre: String,
    /// Con qué micrófono se escucha; `None` hasta que la app lo diga.
    microfono: Option<(Clase, bool, String)>,
    /// Si la PC manda su sonido; `None` mientras no diga que sabe hacerlo.
    parlante: Option<bool>,
    /// Lo pedido sobre oírla que aún no confirma, con su número.
    oir: Option<(u16, bool)>,
    n_oir: u16,
    /// Si la PC calla mientras se la oye; `None` mientras no diga que sabe.
    altavoces: Option<bool>,
    /// Lo pedido sobre callarla que aún no confirma, con su número.
    callar: Option<(u16, bool)>,
    n_callar: u16,
    /// Lo que suena en la PC y si se manda «Por app»; `None` mientras no diga
    /// que sabe hacerlo.
    apps: Option<(bool, Vec<App>)>,
    /// Lo elegido que aún no confirma: número, si es «Por app» y cuáles.
    elegir: Option<(u16, bool, Vec<u16>)>,
    n_elegir: u16,
    /// Qué es la PC de ahora; `None` si aún no lo dijo o es 0.4.0 o anterior.
    equipo: Option<Equipo>,
    /// Si la PC de la conexión anterior sabía mejorar la voz: vale hasta que esta
    /// lo diga.
    mejoraba: bool,
    /// Lo que dice la PC de la música del celular: si suena y el número de su
    /// último «Parar».
    recibe: Option<(bool, u16)>,
    /// El último «Parar» que no hay que obedecer.
    parado: u16,
    /// Lo que la app contó de su envío; `None` hasta que lo cuente.
    envio: Option<Envio>,
    /// A cuánto suena en la PC, de 0 a 100; `None` hasta que lo diga.
    volumen: Option<u8>,
    /// El último número de los pedidos que la PC dijo haber aplicado (0, ninguno).
    volumen_visto: u16,
    /// El volumen pedido que aún no confirma, con su número.
    mover: Option<(u16, u8)>,
    n_mover: u16,
    /// La batería de este celular, la primera, y las de sus aparatos.
    baterias: Vec<Bateria>,
    /// La de la PC de ahora.
    bateria_pc: Option<(u8, bool)>,
    /// Desde cuándo está encendida la PC de ahora y si durmió, y cuándo lo dijo.
    de_pc: Option<(u32, Option<Suspension>, Instant)>,
    /// La música del celular que espera turno.
    cola: Cola,
}

impl Enlace {
    /// Una vuelta por las guardadas, buscándola a la vez si `busca`.
    fn vuelta(&self, busca: bool) -> Vuelta {
        Vuelta::nueva(&self.guardada.direcciones, busca.then_some((self.guardada.nombre(), &self.dichas[..])))
    }

    /// Entró, o ya no hay a quién buscar.
    fn dejar_de_buscar(&mut self) {
        (self.toque, self.busqueda) = (None, Busqueda::Nada);
    }
}

#[derive(PartialEq, Eq)]
struct Envio {
    enviando: bool,
    fuente: String,
    negada: Option<String>,
}

/// Qué Android corre, para el informe de la PC; 0, no se sabe.
pub static ANDROID: AtomicU8 = AtomicU8::new(0);

fn recibe_musica(pc: Equipo) -> bool {
    pc.capacidades & CAP_MUSICA_A_PC != 0
}

/// Sabe limpiar la voz y acercarla.
fn mejora(pc: Equipo) -> bool {
    pc.capacidades & CAP_MEJORAS != 0
}

fn mueve_volumen(pc: Equipo) -> bool {
    pc.capacidades & CAP_VOLUMEN != 0
}

pub struct Cliente {
    entorno: Option<Runtime>,
    /// La tarea que mantiene la conexión.
    tarea: JoinHandle<()>,
    enlace: Arc<Mutex<Enlace>>,
    /// Hay algo nuevo que contarle a la PC.
    cambio: Arc<Notify>,
    /// Hay un [`Toque`] que atender.
    aviso: Arc<Notify>,
    voz: Mutex<Voz>,
    musica: Arc<Mutex<Musica>>,
    /// La música del celular hacia la PC.
    subida: Mutex<Subida>,
    /// Controlar la PC.
    pub(crate) mando: Arc<Manejo>,
    /// Que la PC controle la música de aquí.
    pub(crate) obediencia: Arc<Obediencia>,
}

/// Lo que cada trama reutiliza, para no pedir memoria cien veces por segundo.
struct Voz {
    codificador: Codificador,
    /// El número de la próxima trama.
    seq: u32,
    paquete: BytesMut,
}

/// Tramas que caben en el paquete antes de reutilizar el mismo trozo.
const RESERVA: usize = 32 * (CABECERA + MAX_CARGA);

fn cerrojo<T>(dato: &Mutex<T>) -> MutexGuard<'_, T> {
    // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
    dato.lock().unwrap_or_else(|e| e.into_inner())
}

/// `THREAD_PRIORITY_AUDIO` de Android: por delante de la pantalla y por detrás
/// de los hilos que graban y suenan, que llevan la urgente.
const DE_SONIDO: i32 = -16;
/// `THREAD_PRIORITY_DEFAULT`.
const NORMAL: i32 = 0;

/// Pone la prioridad de este hilo, y solo la suya. Si Android no la da, sigue
/// con la que tenía: funciona igual, con más riesgo de cortes.
#[cfg(target_os = "android")]
fn prioridad(cual: i32) {
    use std::ffi::c_int;
    // De la biblioteca de C del sistema, que ya va enlazada.
    unsafe extern "C" {
        fn setpriority(de: c_int, quien: u32, cual: c_int) -> c_int;
    }
    const PRIO_PROCESS: c_int = 0;
    // SAFETY: solo recibe números. El 0 es el hilo que llama.
    unsafe { setpriority(PRIO_PROCESS, 0, cual) };
}

/// En las pruebas, que corren en la PC, no se toca.
#[cfg(not(target_os = "android"))]
fn prioridad(_: i32) {}

/// El entorno de la red. Su único trabajador cifra y manda la voz y la música,
/// así que nace con prioridad de sonido.
pub(crate) fn entorno() -> Result<Runtime, Error> {
    entorno_con(prioridad)
}

fn entorno_con(prioridad: impl Fn(i32) + Send + Sync + 'static) -> Result<Runtime, Error> {
    // Tokio avisa también de los hilos de `spawn_blocking`. El trabajador es el
    // primero: nace al construir. Los demás heredarían la suya si nacen de él.
    let trabajador = AtomicBool::new(true);
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .on_thread_start(move || {
            prioridad(if trabajador.swap(false, Ordering::Relaxed) { DE_SONIDO } else { NORMAL });
        })
        .build()?)
}

impl Cliente {
    /// Usa el texto del QR. Si es la PC de `anterior`, la dirección del código se suma
    /// a las que ya había. No vuelve hasta que la PC decide: si pregunta, enseña su
    /// número con `al_numero` y espera a que lo escriban, o a `cancelar`.
    pub fn emparejar(
        identidad: Identidad,
        invitacion: &str,
        anterior: Option<PcGuardada>,
        nombre: &str,
        al_numero: impl FnOnce([u8; 4]),
        cancelar: impl Future<Output = ()>,
    ) -> Result<(Cliente, PcGuardada), NoEntre> {
        let i = Invitacion::from_texto(invitacion)?;
        let mut pc = anterior
            .filter(|pc| pc.huella == i.huella)
            .unwrap_or_else(|| PcGuardada::nueva(i.huella, i.direccion));
        pc.al_frente(i.direccion);
        let entorno = entorno()?;
        let sesion = entorno.block_on(enlace::sesion::emparejar(&identidad, &i, nombre, al_numero, cancelar))?;
        Ok((Cliente::arrancar(entorno, identidad, pc.clone(), Some(sesion), Red::default())?, pc))
    }

    /// La PC emparejada, con la dirección que sirvió por última vez delante.
    pub fn guardada(&self) -> PcGuardada {
        cerrojo(&self.enlace).guardada.clone()
    }

    /// Con una PC ya emparejada. No espera: el resultado se ve en `estado`.
    pub fn reconectar(identidad: Identidad, pc: PcGuardada) -> Result<Cliente, Error> {
        Cliente::arrancar(entorno()?, identidad, pc, None, Red::default())
    }

    /// `red`: a quién se le pregunta por la PC. En las pruebas no es la de verdad.
    pub(crate) fn arrancar(
        entorno: Runtime,
        identidad: Identidad,
        pc: PcGuardada,
        sesion: Option<Sesion>,
        red: Red,
    ) -> Result<Cliente, Error> {
        let voz = Codificador::nuevo().map_err(|_| Error::Formato("no se pudo preparar el códec"))?;
        let sesion = sesion.map(Arc::new);
        let estado = if sesion.is_some() { Estado::Conectado } else { Estado::Conectando };
        let enlace = Arc::new(Mutex::new(Enlace {
            estado,
            sesion,
            guardada: pc,
            dichas: Vec::new(),
            toque: None,
            busqueda: Busqueda::Nada,
            pc: None,
            pedido: None,
            n: 0,
            ultima: Instant::now(),
            mic: Mic::Apagado,
            nombre: String::new(),
            microfono: None,
            parlante: None,
            oir: None,
            n_oir: 0,
            altavoces: None,
            callar: None,
            n_callar: 0,
            apps: None,
            elegir: None,
            n_elegir: 0,
            equipo: None,
            mejoraba: false,
            recibe: None,
            parado: 0,
            envio: None,
            volumen: None,
            volumen_visto: 0,
            mover: None,
            n_mover: 0,
            baterias: Vec::new(),
            bateria_pc: None,
            de_pc: None,
            cola: Cola::default(),
        }));
        let (cambio, aviso) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let musica = Musica::nueva().map_err(|_| Error::Formato("no se pudo preparar el sonido"))?;
        let musica = Arc::new(Mutex::new(musica));
        let subida = Subida::nueva().map_err(|_| Error::Formato("no se pudo preparar el códec"))?;
        let mando = Arc::new(Manejo::nuevo(CAP_CONTROL));
        let obediencia = Arc::<Obediencia>::default();
        let tarea = entorno.spawn(mantener(
            identidad,
            enlace.clone(),
            cambio.clone(),
            aviso.clone(),
            musica.clone(),
            Sentidos { mando: mando.clone(), obediencia: obediencia.clone() },
            red,
        ));
        let voz = Voz { codificador: voz, seq: 0, paquete: BytesMut::with_capacity(RESERVA) };
        let (voz, subida) = (Mutex::new(voz), Mutex::new(subida));
        Ok(Cliente { entorno: Some(entorno), tarea, enlace, cambio, aviso, voz, musica, subida, mando, obediencia })
    }

    /// Busca la PC ya: pregunta por su nombre, si lo sabe, y vuelve a empezar por
    /// la primera dirección. Con la sesión sana no hace nada; una que lleva
    /// [`SILENCIO`] callada se suelta. No toca el micrófono ni lo que se envía.
    pub fn buscar(&self) {
        let mut e = cerrojo(&self.enlace);
        if matches!(e.estado, Estado::Reemplazado | Estado::Olvidado) {
            return;
        }
        if let Some(sesion) = &e.sesion {
            if e.ultima.elapsed() < SILENCIO {
                return;
            }
            // Si la cortó la PC, el motivo es el suyo: cerrarla aquí lo taparía.
            if sesion.corte().is_none() {
                sesion.cerrar();
            }
        }
        (e.toque, e.busqueda) = (Some(Toque::Buscar), Busqueda::Buscando);
        self.aviso.notify_one();
    }

    /// Volvió la red: otra búsqueda como la que empieza sola, sin contarla. Con la
    /// sesión abierta, sin nombre o con la de un toque en marcha no hace nada.
    pub fn volvio_la_red(&self) {
        let mut e = cerrojo(&self.enlace);
        let acabado = matches!(e.estado, Estado::Reemplazado | Estado::Olvidado);
        if acabado || e.sesion.is_some() || e.busqueda == Busqueda::Buscando || e.guardada.nombre.is_empty() {
            return;
        }
        e.toque = Some(Toque::Buscar);
        self.aviso.notify_one();
    }

    /// Termina la búsqueda. Los reintentos de siempre siguen.
    pub fn parar_busqueda(&self) {
        let mut e = cerrojo(&self.enlace);
        // Con la sesión abierta y sin toque pendiente no hay nada que parar: quedaría
        // esperando y pararía la del próximo corte.
        if e.sesion.is_none() || e.toque.is_some() {
            e.toque = Some(Toque::Parar);
            self.aviso.notify_one();
        }
        if e.busqueda == Busqueda::Buscando {
            e.busqueda = Busqueda::Nada;
        }
    }

    pub fn busqueda(&self) -> Busqueda {
        cerrojo(&self.enlace).busqueda
    }

    /// Si la PC sabe limpiar la voz y acercarla.
    pub fn mejora(&self) -> bool {
        let e = cerrojo(&self.enlace);
        e.equipo.map_or(e.mejoraba, mejora)
    }

    /// Qué versión es la PC y qué sabe. `None` si no lo ha dicho.
    pub fn equipo(&self) -> Option<Equipo> {
        cerrojo(&self.enlace).equipo
    }

    /// Si la PC le manda su sonido, contando lo recién pedido. `None` si no ha
    /// dicho que sepa hacerlo (sin conexión, o un programa de antes).
    pub fn parlante(&self) -> Option<bool> {
        let e = cerrojo(&self.enlace);
        e.parlante.map(|suena| e.oir.map_or(suena, |(_, quiere)| quiere))
    }

    /// Pide oír la PC, o dejar de oírla.
    pub fn oir(&self, quiere: bool) {
        let mut e = cerrojo(&self.enlace);
        if e.parlante.is_none() {
            return;
        }
        e.n_oir = e.n_oir.checked_add(1).unwrap_or(1);
        e.oir = Some((e.n_oir, quiere));
        if !quiere {
            cerrojo(&self.musica).vaciar();
        }
        self.cambio.notify_one();
    }

    /// Si la PC se calla mientras se la oye, contando lo recién pedido. `None`
    /// si no ha dicho que sepa hacerlo.
    pub fn solo_celular(&self) -> Option<bool> {
        let e = cerrojo(&self.enlace);
        e.altavoces.map(|solo| e.callar.map_or(solo, |(_, quiere)| quiere))
    }

    /// Pide a la PC que calle mientras se la oye, o que no.
    pub fn callar(&self, quiere: bool) {
        let mut e = cerrojo(&self.enlace);
        if e.altavoces.is_none() {
            return;
        }
        e.n_callar = e.n_callar.checked_add(1).unwrap_or(1);
        e.callar = Some((e.n_callar, quiere));
        self.cambio.notify_one();
    }

    /// Si la PC manda «Por app» y qué apps suenan allí, contando lo recién
    /// elegido. `None` si no ha dicho que sepa hacerlo.
    pub fn apps(&self) -> Option<(bool, Vec<App>)> {
        let e = cerrojo(&self.enlace);
        let (por_app, mut apps) = e.apps.clone()?;
        let Some((_, pedido, ids)) = &e.elegir else { return Some((por_app, apps)) };
        for app in &mut apps {
            app.elegida = ids.contains(&app.id);
        }
        Some((*pedido, apps))
    }

    /// Pide oír todo, o solo estas apps.
    pub fn elegir(&self, por_app: bool, ids: &[u16]) {
        let mut e = cerrojo(&self.enlace);
        if e.apps.is_none() {
            return;
        }
        e.n_elegir = e.n_elegir.checked_add(1).unwrap_or(1);
        e.elegir = Some((e.n_elegir, por_app, ids.to_vec()));
        self.cambio.notify_one();
    }

    /// Si la PC sabe tocar lo que suena en el celular: -1 no ha dicho qué es
    /// (sin conexión, o 0.4.0 o anterior), 0 no, 1 sí.
    pub fn sabe_recibir(&self) -> i32 {
        cerrojo(&self.enlace).equipo.map_or(-1, |e| i32::from(recibe_musica(e)))
    }

    /// Lo que dice la PC de lo que se le manda: bit 0, está sonando; bit 1,
    /// pide parar (hasta que se avisa que ya no se envía). 0 si no ha dicho.
    pub fn recibe(&self) -> i32 {
        let e = cerrojo(&self.enlace);
        e.recibe.map_or(0, |(sonando, parar)| i32::from(sonando) | i32::from(parar != 0 && parar != e.parado) << 1)
    }

    /// Si se envía el sonido, de qué (vacío, de todo) y qué app no deja copiar
    /// (vacío, no se sabe cuál).
    pub fn avisar_envio(&self, enviando: bool, fuente: &str, negada: Option<&str>) {
        let mut e = cerrojo(&self.enlace);
        let seguia = e.envio.as_ref().is_some_and(|envio| envio.enviando);
        // Un «Parar» anterior a este envío, o ya obedecido, no corta.
        if let (false, Some((_, parar))) = (seguia && enviando, e.recibe) {
            e.parado = parar;
        }
        if !enviando {
            e.cola.vaciar();
            // Sin envío la PC no lo confirmaría nunca.
            e.mover = None;
        }
        let envio = Some(Envio { enviando, fuente: fuente.to_string(), negada: negada.map(str::to_string) });
        if e.envio != envio {
            e.envio = envio;
            self.cambio.notify_one();
        }
    }

    /// Si el celular puede cambiar el volumen de lo que le manda a la PC: -1 no
    /// ha dicho qué es, 0 no, 1 sí.
    pub fn sabe_volumen(&self) -> i32 {
        cerrojo(&self.enlace).equipo.map_or(-1, |e| i32::from(mueve_volumen(e)))
    }

    /// Sube o baja esos pasos lo que suena en la PC. Solo mientras se envía, y
    /// si la PC sabe hacerlo y ya dijo a cuánto está.
    pub fn mover_volumen(&self, pasos: i32) {
        let mut e = cerrojo(&self.enlace);
        let enviando = e.envio.as_ref().is_some_and(|envio| envio.enviando);
        // Lo pedido va por delante de lo que diga la PC hasta que lo confirme.
        let desde = e.mover.map(|(_, valor)| valor).or(e.volumen);
        let (true, true, Some(desde)) = (enviando, e.equipo.is_some_and(mueve_volumen), desde) else { return };
        let valor = volumen_pedido(desde, pasos);
        if valor == desde {
            return;
        }
        e.n_mover = e.n_mover.checked_add(1).unwrap_or(1);
        e.mover = Some((e.n_mover, valor));
        self.cambio.notify_one();
    }

    /// Una trama de 10 ms de lo que suena en el celular, en estéreo. Sin
    /// conexión, o si la PC no sabe tocarla, se tira.
    pub fn enviar_musica(&self, pcm: &[i16; MUESTRAS_MUSICA]) {
        if self.sabe_recibir() != 1 {
            return;
        }
        let Some(trama) = cerrojo(&self.subida).trama(pcm) else { return };
        let mut e = cerrojo(&self.enlace);
        let Some(sesion) = e.sesion.clone() else { return };
        e.cola.meter(trama);
        while let Some(trama) = e.cola.sacar(sesion.espacio()) {
            // Si falla, la tarea que mantiene la conexión ya se entera.
            let _ = sesion.enviar(trama);
        }
    }

    /// Unos 10 ms de la PC en `salida`, entrelazados. Devuelve cuántas
    /// muestras; 0 si no toca sonar nada.
    pub fn sonido(&self, salida: &mut [i16]) -> usize {
        if self.parlante() != Some(true) {
            return 0;
        }
        cerrojo(&self.musica).sacar(salida)
    }

    pub fn estado(&self) -> Estado {
        let e = cerrojo(&self.enlace);
        match e.estado {
            Estado::Perdida if e.ultima.elapsed() >= GRACIA => Estado::SinPc,
            otro => otro,
        }
    }

    /// Cuánto hace que no se oye a la PC: al notarse que se perdió ya van unos segundos.
    pub fn callada(&self) -> Duration {
        cerrojo(&self.enlace).ultima.elapsed()
    }

    /// Qué hace la PC con la voz. `None` si todavía no lo ha dicho.
    pub fn pc(&self) -> Option<EnPc> {
        let e = cerrojo(&self.enlace);
        e.pc.map(|pc| match e.pedido {
            Some(p) => EnPc { ajustes: pc.ajustes.aplicar(p.voz, p.campos), ..pc },
            None => pc,
        })
    }

    /// Pide cambiar los `campos` de los ajustes. Sin conexión no hace nada:
    /// quien los guarda es la PC.
    pub fn pedir(&self, campos: Campos, voz: Ajustes) {
        let mut e = cerrojo(&self.enlace);
        // Lo que esta PC no conoce no se le pide: rechazaría el pedido entero.
        let campos = campos & if e.equipo.is_some_and(mejora) { TODOS } else { DE_SIEMPRE };
        if e.estado != Estado::Conectado || campos == 0 {
            return;
        }
        // Lo que aún no se confirma viaja junto con lo nuevo. Elegir un perfil
        // deja sin efecto los valores sueltos que estuvieran pendientes.
        let elige_perfil = campos & PERFIL != 0 && voz.perfil != Perfil::Propio;
        let (campos, voz) = match e.pedido {
            Some(p) if !elige_perfil => (p.campos | campos, p.voz.copiar(voz, campos)),
            _ => (campos, voz),
        };
        e.n = e.n.checked_add(1).unwrap_or(1);
        e.pedido = Some(Pedido { n: e.n, campos, voz });
        self.cambio.notify_one();
    }

    /// Lo que se le cuenta a la PC. Solo interrumpe el latido si cambió.
    pub fn avisar(&self, mic: Mic, nombre: &str) {
        let mut e = cerrojo(&self.enlace);
        if e.mic != mic || e.nombre != nombre {
            (e.mic, e.nombre) = (mic, nombre.to_string());
            self.cambio.notify_one();
        }
    }

    /// Con qué micrófono se escucha, para que la PC lo muestre.
    pub fn avisar_microfono(&self, clase: Clase, respaldo: bool, nombre: &str) {
        let mut e = cerrojo(&self.enlace);
        let nuevo = Some((clase, respaldo, nombre.to_string()));
        if e.microfono != nuevo {
            e.microfono = nuevo;
            self.cambio.notify_one();
        }
    }

    /// Las baterías de este celular y de sus aparatos: la propia va siempre la
    /// primera y, de lo demás, lo que quepa. Se conservan entre conexiones.
    pub fn avisar_baterias(&self, mut baterias: Vec<Bateria>) {
        baterias.sort_by_key(|b| b.aparato != Aparato::Equipo);
        baterias.truncate(MAX_BATERIAS);
        let mut e = cerrojo(&self.enlace);
        if e.baterias != baterias {
            e.baterias = baterias;
            self.cambio.notify_one();
        }
    }

    /// La de la PC. `None` si no la ha dicho o no hay conexión buena.
    pub fn bateria_pc(&self) -> Option<(u8, bool)> {
        let e = cerrojo(&self.enlace);
        e.bateria_pc.filter(|_| e.estado == Estado::Conectado)
    }

    /// Cuántos segundos lleva encendida la PC y, si durmió, cuánto y hace cuánto
    /// que despertó, contados hasta ahora. `None` si aún no lo dijo o no hay
    /// conexión buena.
    pub fn de_pc(&self) -> Option<(u32, Option<(u32, u32)>)> {
        let e = cerrojo(&self.enlace);
        let (encendida, durmio, dicho) = e.de_pc.filter(|_| e.estado == Estado::Conectado)?;
        let van = u32::try_from(dicho.elapsed().as_secs()).unwrap_or(u32::MAX);
        Some((encendida.saturating_add(van), durmio.map(|s| (s.duro, s.hace.saturating_add(van)))))
    }

    /// Bits por segundo de la voz.
    pub fn calidad(&self, bits: i32) {
        // Si la librería no lo admite, se sigue con la calidad anterior.
        let _ = cerrojo(&self.voz).codificador.calidad(bits);
    }

    /// Una trama de 10 ms. Sin conexión se tira: la voz atrasada no sirve.
    pub fn enviar(&self, pcm: &[i16; 480]) {
        let Some(sesion) = cerrojo(&self.enlace).sesion.clone() else {
            return;
        };
        let mut voz = cerrojo(&self.voz);
        let Voz { codificador, seq, paquete } = &mut *voz;
        // La red ya soltó los anteriores: `reserve` recupera su sitio sin pedir más.
        paquete.reserve(CABECERA + MAX_CARGA);
        paquete.extend_from_slice(&Trama::cabecera(*seq));
        paquete.resize(CABECERA + MAX_CARGA, 0);
        match codificador.codificar_en(pcm, &mut paquete[CABECERA..]) {
            Ok(escritos) => {
                paquete.truncate(CABECERA + escritos);
                // Si falla, la tarea que mantiene la conexión ya se entera.
                let _ = sesion.enviar(paquete.split().freeze());
                *seq = seq.wrapping_add(1);
            }
            Err(_) => paquete.clear(),
        }
    }
}

impl Drop for Cliente {
    fn drop(&mut self) {
        // Quien esté esperando un encargo ya no recoge ninguno.
        self.obediencia.permitir(false);
        // Primero se para quien mantiene la conexión, para que no la reabra.
        self.tarea.abort();
        if let Some(sesion) = cerrojo(&self.enlace).sesion.take() {
            sesion.cerrar();
        }
        if let Some(entorno) = self.entorno.take() {
            // Un momento para que el adiós salga: lo manda otra tarea del mismo entorno.
            std::thread::sleep(Duration::from_millis(100));
            entorno.shutdown_timeout(Duration::from_millis(200));
        }
    }
}

/// El control en los dos sentidos: manejar la PC, y que ella maneje lo de aquí.
struct Sentidos {
    mando: Arc<Manejo>,
    obediencia: Arc<Obediencia>,
}

/// Mientras la sesión viva: cuenta cómo está el micrófono y escucha a la PC.
async fn conversar(
    sesion: &Sesion,
    enlace: &Mutex<Enlace>,
    cambio: &Notify,
    musica: &Mutex<Musica>,
    Sentidos { mando, obediencia }: &Sentidos,
) {
    let mut proximo = tokio::time::Instant::now();
    // Las baterías que se le dijeron a la PC en esta conexión, y cuándo.
    let mut contadas = Vec::new();
    let mut contadas_en = Instant::now();
    loop {
        tokio::select! {
            datos = sesion.recibir() => {
                let Ok(datos) = datos else { return };
                if let Ok(trama) = Trama::leer_musica(&datos) {
                    cerrojo(musica).meter(trama);
                    continue;
                }
                match Mensaje::leer(&datos) {
                    Some(Mensaje::Pc { modo, senal, escucha, visto, voz }) => {
                        let mut e = cerrojo(enlace);
                        if e.pedido.is_some_and(|p| p.n == visto) {
                            e.pedido = None;
                        }
                        // Unos ajustes de una PC más nueva no borran los que había.
                        let ajustes = voz.or(e.pc.map(|p| p.ajustes)).unwrap_or_default();
                        e.pc = Some(EnPc { modo, senal, escucha, ajustes });
                        (e.ultima, e.estado) = (Instant::now(), Estado::Conectado);
                    }
                    Some(Mensaje::Parlante { suena, visto }) => {
                        let mut e = cerrojo(enlace);
                        if e.oir.is_some_and(|(n, _)| n == visto) {
                            e.oir = None;
                        }
                        e.parlante = Some(suena);
                        if !suena {
                            cerrojo(musica).vaciar();
                        }
                    }
                    Some(Mensaje::Altavoces { solo_celular, visto }) => {
                        let mut e = cerrojo(enlace);
                        if e.callar.is_some_and(|(n, _)| n == visto) {
                            e.callar = None;
                        }
                        e.altavoces = Some(solo_celular);
                    }
                    Some(Mensaje::Apps { visto, por_app, apps }) => {
                        let mut e = cerrojo(enlace);
                        if e.elegir.as_ref().is_some_and(|(n, ..)| *n == visto) {
                            e.elegir = None;
                        }
                        e.apps = Some((por_app, apps));
                    }
                    Some(Mensaje::Equipo(equipo)) => {
                        cerrojo(enlace).equipo = Some(equipo);
                        mando.equipo(equipo);
                        envios().equipo(equipo);
                    }
                    // Son los mismos en los dos sentidos: cada uno deja los que no le tocan.
                    Some(Mensaje::Control(control)) => {
                        obediencia.oir(&control);
                        mando.oir(control);
                    }
                    // De lo que trae, solo la de la propia PC.
                    Some(Mensaje::Baterias(baterias)) => {
                        let suya = baterias.iter().find(|b| b.aparato == Aparato::Equipo);
                        cerrojo(enlace).bateria_pc = suya.and_then(|b| Some((b.carga?, b.cargando)));
                    }
                    Some(Mensaje::DeEstaPc(suya)) => {
                        let mut e = cerrojo(enlace);
                        e.de_pc = Some((suya.encendida, suya.suspension, Instant::now()));
                        (e.guardada.nombre, e.dichas) = (suya.nombre, suya.direcciones);
                    }
                    Some(Mensaje::Recibe { sonando, parar, volumen }) => {
                        let mut e = cerrojo(enlace);
                        e.recibe = Some((sonando, parar));
                        // El volumen de un aviso que llega tarde ya no vale.
                        let vale = |visto| visto == e.volumen_visto || es_posterior(visto, e.volumen_visto);
                        if let Some((valor, visto)) = volumen.filter(|&(_, visto)| vale(visto)) {
                            // Cambió sin aplicar nada nuevo: movieron la barra de la PC, y gana.
                            let barra = visto == e.volumen_visto && e.volumen.is_some_and(|antes| antes != valor);
                            if barra || e.mover.is_some_and(|(n, _)| n == visto) {
                                e.mover = None;
                            }
                            (e.volumen, e.volumen_visto) = (Some(valor), visto);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            _ = tokio::time::sleep_until(proximo) => {
                let mut e = cerrojo(enlace);
                if e.estado == Estado::Conectado && e.ultima.elapsed() >= SILENCIO {
                    e.estado = Estado::Perdida;
                }
            }
            _ = cambio.notified() => {}
        }
        let (aviso, mejorar, microfono, oir, callar, elegir, envio, volumen, baterias) = {
            let e = cerrojo(enlace);
            let enviando = e.envio.as_ref().is_some_and(|envio| envio.enviando);
            let ritmo = if e.mic == Mic::Encendido || enviando { LATIDO_HABLANDO } else { LATIDO_QUIETO };
            proximo = tokio::time::Instant::now() + ritmo;
            let microfono = e.microfono.clone().map(|(clase, respaldo, nombre)| Mensaje::Microfono {
                clase,
                respaldo,
                nombre,
            });
            let oir = e.oir.map(|(n, quiere)| Mensaje::Oir { n, quiere });
            let callar = e.callar.map(|(n, quiere)| Mensaje::Callar { n, quiere });
            let elegir = e.elegir.clone().map(|(n, por_app, ids)| Mensaje::Elegir { n, por_app, ids });
            // Con algo de lo nuevo, el pedido entero va aparte.
            let (mejorar, pedido) = match e.pedido {
                Some(p) if p.campos & !DE_SIEMPRE != 0 => (Some(Mensaje::Mejorar(p)), None),
                otro => (None, otro),
            };
            let celular = Mensaje::Celular { mic: e.mic, pedido, nombre: e.nombre.clone() };
            // Solo a una PC que sabe recibirlo.
            let envio = e.envio.as_ref().filter(|_| e.equipo.is_some_and(recibe_musica)).map(|envio| {
                let (enviando, fuente, negada) = (envio.enviando, envio.fuente.clone(), envio.negada.clone());
                Mensaje::Envio { enviando, parado: e.parado, fuente, negada }
            });
            let volumen = e.mover.map(|(n, valor)| Mensaje::Volumen { n, valor });
            // Las baterías, solo a quien sabe leerlas y no en cada latido: al
            // saberlo, al cambiar y cada tanto.
            let lee = e.equipo.is_some_and(|pc| pc.capacidades & CAP_BATERIAS != 0);
            let toca = e.baterias != contadas || !contadas.is_empty() && contadas_en.elapsed() >= REPETIR_BATERIAS;
            let baterias = (lee && toca).then(|| {
                (contadas, contadas_en) = (e.baterias.clone(), Instant::now());
                Mensaje::Baterias(contadas.clone())
            });
            (celular, mejorar, microfono, oir, callar, elegir, envio, volumen, baterias)
        };
        // Si no salen, el siguiente latido los repite.
        let capacidades =
            CAP_PARLANTE | CAP_POR_APP | CAP_MUSICA_A_PC | CAP_BATERIAS | CAP_MI_MUSICA | CAP_ENVIAR;
        let soy = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: ANDROID.load(Ordering::Relaxed) });
        // El volumen, tras el envío: sin él la PC no lo atiende.
        let pendientes = mejorar.into_iter().chain(microfono).chain(oir).chain(callar).chain(elegir).chain(envio).chain(volumen);
        let pendientes = pendientes.chain(mando.latido().map(Mensaje::Control)).chain(baterias);
        for aviso in [soy, aviso].into_iter().chain(pendientes) {
            let _ = sesion.enviar(Bytes::from(aviso.codificar()));
        }
    }
}

/// Tras el más largo se vuelve al corto: después de un rato fuera, una dirección
/// que ya no existe no retrasa 10 s a la buena en cada vuelta.
fn plazo_siguiente(plazo: Duration) -> Duration {
    if plazo >= PLAZO_DIRECCION_LENTA { PLAZO_DIRECCION } else { (plazo * 2).min(PLAZO_DIRECCION_LENTA) }
}

/// Lo que se mira mientras se intenta volver.
struct Regreso<'a> {
    enlace: &'a Mutex<Enlace>,
    aviso: &'a Notify,
    red: &'a Red,
    vuelta: Vuelta,
}

impl Regreso<'_> {
    /// Espera a `que` sin dejar de oír a quien conteste por el nombre. `None` si
    /// hay que soltarlo a medias: llegó un toque, o ya no toca `ahora` sino otra.
    async fn atento<T>(&mut self, ahora: Option<SocketAddr>, que: impl Future<Output = T>) -> Option<T> {
        let mut que = pin!(que);
        let ventaja = if ahora.is_some_and(|d| self.vuelta.es_guardada(d)) { VENTAJA } else { Duration::ZERO };
        let hasta = tokio::time::Instant::now() + ventaja;
        loop {
            let otra = self.toca() != ahora;
            tokio::select! {
                // Lo que ya terminó no se tira por algo que llegó a la vez.
                biased;
                hecho = &mut que => return Some(hecho),
                () = hay_toque(self.enlace, self.aviso) => return None,
                () = tokio::time::sleep_until(hasta), if otra => return None,
                () = self.vuelta.oir(self.red) => {}
            }
        }
    }

    /// La dirección a la que le toca; `None`, acabó la vuelta. De paso cuenta si
    /// la búsqueda de la persona terminó.
    fn toca(&mut self) -> Option<SocketAddr> {
        let direccion = self.vuelta.toca();
        let mut e = cerrojo(self.enlace);
        // Con un toque pendiente, la que terminó es la de antes.
        if self.vuelta.acabo() && e.toque.is_none() && e.busqueda == Busqueda::Buscando {
            e.busqueda = Busqueda::SinExito;
        }
        direccion
    }
}

async fn hay_toque(enlace: &Mutex<Enlace>, aviso: &Notify) {
    while cerrojo(enlace).toque.is_none() {
        aviso.notified().await;
    }
}

/// Sin conexión: prueba direcciones, de una en una, hasta entrar. `false` si su PC
/// ya no lo conoce. Al volver se suelta la búsqueda, y con ella su puerto.
async fn volver(identidad: &Identidad, enlace: &Mutex<Enlace>, aviso: &Notify, red: &Red) -> bool {
    let desde = Instant::now();
    // Lo que se le da a cada dirección cuando hay varias.
    let mut plazo = PLAZO_DIRECCION;
    let (huella, vuelta) = {
        let e = cerrojo(enlace);
        // La búsqueda que empieza sola: una por corte, y solo si se sabe el nombre.
        (e.guardada.huella, e.vuelta(!e.guardada.nombre.is_empty()))
    };
    let mut regreso = Regreso { enlace, aviso, red, vuelta };
    loop {
        {
            let mut e = cerrojo(enlace);
            match e.toque.take() {
                Some(Toque::Buscar) => (regreso.vuelta, plazo) = (e.vuelta(true), PLAZO_DIRECCION),
                Some(Toque::Parar) => regreso.vuelta.parar(),
                None => {}
            }
            if e.estado == Estado::Conectando && desde.elapsed() >= PACIENCIA {
                e.estado = Estado::SinPc;
            }
        }
        let Some(direccion) = regreso.toca() else {
            if regreso.atento(None, tokio::time::sleep(REINTENTO)).await.is_some() {
                // Una red lenta no cabe en el plazo corto: cada vuelta en balde lo alarga.
                plazo = plazo_siguiente(plazo);
                regreso.vuelta.otra();
            }
            continue;
        };
        let limite = match regreso.vuelta.es_guardada(direccion) {
            // Con varias, ninguna se lleva el plazo entero.
            true => (!regreso.vuelta.unica()).then_some(plazo),
            false => Some(PLAZO_DIRECCION),
        };
        let intento = async {
            let conectar = conectar(identidad, huella, direccion);
            match limite {
                Some(limite) => tokio::time::timeout(limite, conectar).await.ok(),
                None => Some(conectar.await),
            }
        };
        // Soltar el intento cierra su conexión: nunca hay dos.
        let Some(resultado) = regreso.atento(Some(direccion), intento).await else { continue };
        regreso.vuelta.probada(direccion);
        match resultado {
            Some(Ok(sesion)) => {
                let mut e = cerrojo(enlace);
                e.guardada.al_frente(direccion);
                e.sesion = Some(Arc::new(sesion));
                (e.estado, e.ultima) = (Estado::Conectado, Instant::now());
                e.dejar_de_buscar();
                return true;
            }
            // `conectar` exige la clave de la huella antes de saludar: quien
            // rechaza es su PC. Otro equipo en esa dirección solo es un fallo.
            Some(Err(Error::Rechazado)) => {
                let mut e = cerrojo(enlace);
                e.estado = Estado::Olvidado;
                e.dejar_de_buscar();
                return false;
            }
            _ => {}
        }
    }
}

async fn mantener(
    identidad: Identidad,
    enlace: Arc<Mutex<Enlace>>,
    cambio: Arc<Notify>,
    aviso: Arc<Notify>,
    musica: Arc<Mutex<Musica>>,
    sentidos: Sentidos,
    red: Red,
) {
    loop {
        let abierta = cerrojo(&enlace).sesion.clone();
        if let Some(sesion) = abierta {
            // Lo del control vive lo que la charla: al acabar, se suelta.
            tokio::select! {
                () = conversar(&sesion, &enlace, &cambio, &musica, &sentidos) => {}
                () = sentidos.mando.llevar(&sesion) => {}
                () = sentidos.obediencia.llevar(&sesion) => {}
                // Es de todo el programa: lo que hubiera en marcha se corta al soltar esto.
                () = envios().llevar(&sesion) => {}
            }
            sentidos.mando.cortar();
            sentidos.obediencia.cortar();
            // Al volver no debe sonar lo de antes del corte; quien la oía la pide otra vez.
            cerrojo(&musica).vaciar();
            let mut e = cerrojo(&enlace);
            // Lo que no llegó a la PC se olvida: al volver manda lo suyo.
            (e.sesion, e.pedido, e.parlante, e.oir) = (None, None, None, None);
            (e.altavoces, e.callar) = (None, None);
            (e.apps, e.elegir) = (None, None);
            e.mejoraba = e.equipo.take().map_or(e.mejoraba, mejora);
            (e.bateria_pc, e.de_pc) = (None, None);
            // Lo que el celular está enviando se conserva: se vuelve a contar.
            (e.recibe, e.parado) = (None, 0);
            // La PC cuenta los cambios de volumen de cada conexión desde cero.
            (e.volumen, e.volumen_visto, e.mover, e.n_mover) = (None, 0, None, 0);
            e.cola.vaciar();
            match sesion.corte() {
                Some(Corte::Reemplazado) => e.estado = Estado::Reemplazado,
                Some(Corte::Olvidado) => e.estado = Estado::Olvidado,
                Some(Corte::Salio) => {
                    e.estado = Estado::PcCerrada;
                    continue;
                }
                _ => {
                    // La PC reabre la red o se perdió: el plazo corre desde que se la oyó.
                    e.estado = Estado::Perdida;
                    continue;
                }
            }
            e.dejar_de_buscar();
            return;
        }
        if !volver(&identidad, &enlace, &aviso, &red).await {
            return;
        }
    }
}

#[cfg(test)]
#[path = "buscar_pruebas.rs"]
mod pruebas_de_buscar;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_plazo_se_alarga_y_vuelve_a_ser_corto() {
        let mut plazo = PLAZO_DIRECCION;
        let vueltas = [(); 5].map(|()| {
            let este = plazo.as_millis();
            plazo = plazo_siguiente(plazo);
            este
        });
        assert_eq!(vueltas, [1_500, 3_000, 6_000, 10_000, 1_500]);
    }

    #[test]
    fn solo_el_hilo_de_la_red_nace_con_prioridad_de_sonido() {
        use std::thread::current;
        let puestas = Arc::<Mutex<Vec<_>>>::default();
        let anota = puestas.clone();
        let entorno = entorno_con(move |cual| cerrojo(&anota).push((current().id(), cual))).unwrap();
        let (red, otro) = entorno.block_on(async {
            tokio::spawn(async {
                let red = current().id();
                (red, tokio::task::spawn_blocking(|| current().id()).await.unwrap())
            })
            .await
            .unwrap()
        });
        assert_eq!(*cerrojo(&puestas), [(red, DE_SONIDO), (otro, NORMAL)]);
    }
}
