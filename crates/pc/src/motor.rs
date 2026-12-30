//! Lo que hace la PC, lo muestre una ventana o una consola: escucha, hace
//! sonar, vigila la red y la salida, y deja una `Vista` de cómo está todo.

use std::error::Error;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use enlace::aparatos::{self, Bateria, Falta, MAX_BATERIAS};
use enlace::confianza::Confianza;
use enlace::estado::{Clase, Equipo, Mic, Modo};
use enlace::identidad::Huella;
use enlace::sesion::{Corte, NoEntro, Pide, Quiere, Servidor};
use enlace::voz::{Campos, Voz};
use novedad::Version;
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::captura;
use crate::conecta::{Ocupante, quien_ocupa, sigue_abierta};
use crate::envio;
use crate::fichas::{self, Fecha, Fichas};
use crate::manejada::{Cancion, Manejada, Toque};
use crate::musica;
use crate::plataforma::{self, Microfono};
use crate::porapp::{PorApp, Sesiones, Turno};
use crate::propia;
use crate::recepcion::{Aviso, atender};
use crate::red::{PUERTO, direccion_local, direcciones_privadas, donde_escuchar};
use crate::salida::{abrir_musica, destino_de_musica, general, salidas_de_musica, suena_por_el_cable};
use crate::silencio::{self, Altavoces, Salidas, Silencio};
use crate::{Aparato, CABLE, Destino, Estado, Mezcla, Salida, abrir, cerrojo, clave, por_defecto, prioridad, salidas, si_libre};

/// Lo que dura una prueba de micrófono.
pub const PRUEBA: Duration = Duration::from_secs(8);
/// Lo que vale un código de emparejamiento (lo mismo que en `enlace`).
pub const VIGENCIA_QR: Duration = Duration::from_secs(120);
/// Lo que se espera a la sesión del que acertó el número antes de quitar la pregunta.
const LLEGA: Duration = Duration::from_secs(3);
/// Para que la despedida salga antes de cerrar.
const DESPEDIDA: Duration = Duration::from_millis(150);
/// Para que el disco borre lo que quedara a medias antes de cerrar.
const BORRAR: Duration = Duration::from_secs(2);
/// Cada cuánto se mira si la PC debe quedar en silencio.
const VIGIA: Duration = Duration::from_millis(250);
/// Cada cuánto se leen los medidores de las apps mientras la ventana los mira.
const MEDIDOR: Duration = Duration::from_millis(33);
/// Cuántas vueltas del reloj pasan entre dos revisiones del micrófono propio.
const REVISION: u32 = 2;
/// Los aparatos del celular que se enseñan.
const APARATOS: usize = MAX_BATERIAS - 1;
/// Desde qué versión el celular busca solo a la PC que cambió de dirección.
const BUSCA_LA_PC: Version = Version { mayor: 0, menor: 6, parche: 4 };

/// Si tras revisar el micrófono propio hay que abrir la salida otra vez.
/// `puesto` es si está y si se acaba de poner; `cable`, si la voz va a él, y
/// `elegida`, si la salida la eligió la persona.
fn toca_reabrir(puesto: Option<(bool, bool)>, cable: bool, elegida: bool) -> bool {
    puesto.is_some_and(|(esta, recien)| recien || !elegida && esta != cable)
}

/// Si en esta vuelta del reloj se miran otra vez las salidas para la música.
/// En Linux, con ella `abierta`, siempre: al quitar la salida, el sistema pasa
/// el sonido a otra sin avisar, y puede ser la muda del micrófono.
fn toca_mirar(vuelta: u32, abierta: bool, en_linux: bool) -> bool {
    vuelta == 0 || en_linux && abierta
}

/// Si en esta vuelta se busca otra vez el cable virtual: puede faltar un momento
/// y volver. Con la voz sonando en él, si se va ya se rompe la salida. En Linux
/// lo cuida la revisión del micrófono propio.
fn toca_buscar_cable(vuelta: u32, elegida: bool, modo: Modo, en_el_cable: bool, en_windows: bool) -> bool {
    en_windows && vuelta == 0 && !elegida && modo != Modo::Prueba && !en_el_cable
}

/// Lo que se deja abierta la salida de la voz cuando ya no hace falta.
const SOBRA: Duration = Duration::from_secs(5);

/// Si la salida de la voz hace falta ahora.
fn hace_falta(vista: &Vista, modo: Modo) -> bool {
    modo == Modo::Prueba || vista.conexion == Conexion::Conectado && vista.mic == Mic::Encendido
}

/// Si hay que abrir (`Some(true)`) o soltar la salida de la voz; `sobra`, lo que
/// lleva sin hacer falta.
fn toca_salida(falta: bool, sobra: Duration, abierta: bool) -> Option<bool> {
    match (falta, abierta) {
        (true, false) => Some(true),
        (false, true) if sobra >= SOBRA => Some(false),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conexion {
    #[default]
    Esperando,
    Conectado,
    /// Dejó de oírse sin despedirse.
    Perdida,
    /// El celular se despidió.
    Fuera,
    /// La PC cambió de dirección y el celular que estaba la busca solo.
    Mudada,
}

/// Lo que pasa con la música del celular.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Llegada {
    /// No ha enviado nada en esta sesión.
    #[default]
    Espera,
    Suena,
    /// Suena, pero una app no se deja copiar (vacío, no se sabe cuál).
    Negada(String),
    /// Enviaba y dejó de hacerlo.
    Cortado,
}

/// Por qué no hay un código que enseñar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FalloCodigo {
    /// El celular leyó el código, pero no se pudo recordar.
    Guardar,
    Crear,
}

/// Cómo está todo, para mostrarlo.
#[derive(Debug, Clone, Default)]
pub struct Vista {
    pub conexion: Conexion,
    pub mic: Mic,
    /// Con qué micrófono escucha, si está de respaldo y el nombre del
    /// Bluetooth; `None` si no lo dijo (una app de antes).
    pub usado: Option<(Clase, bool, String)>,
    /// Qué versión corre el celular: `None`, aún no se sabe; `Some(None)`,
    /// una app 0.4.0 o anterior.
    pub equipo: Option<Option<Equipo>>,
    /// La batería del celular: la carga y si está cargando; `None`, no la dijo.
    pub bateria: Option<(u8, bool)>,
    /// Lo que le falta para llenarse, si carga y se sabe.
    pub falta: Option<Falta>,
    /// Los aparatos unidos a él, sin la suya.
    pub aparatos: Vec<Bateria>,
    /// Lo que se sabe de cada celular.
    pub fichas: Fichas,
    pub huella: Option<Huella>,
    /// Dónde escucha la PC.
    pub direccion: Option<SocketAddr>,
    /// Esta PC dice un nombre por el que se la puede buscar en la red.
    pub con_nombre: bool,
    /// El texto del QR y cuándo vence.
    pub invitacion: Option<(String, Instant)>,
    /// Quién leyó el código y espera a que se escriba su número.
    pub pregunta: Option<Quiere>,
    /// Por qué no entró el último que lo leyó.
    pub no_entro: Option<NoEntro>,
    /// Se acaba de emparejar un celular.
    pub recien: bool,
    pub conocidos: Vec<Huella>,
    /// La voz va al cable virtual.
    pub cable: bool,
    /// Windows saca su sonido por el cable: las llamadas lo oirían todo.
    pub por_cable: bool,
    /// La PC no está en ninguna red.
    pub sin_red: bool,
    /// Hay red, pero no se puede atender al celular.
    pub sin_escucha: bool,
    /// El puerto lo tiene otro, y quién.
    pub ocupado: Option<Ocupante>,
    /// No hay salida de sonido que abrir.
    pub sin_salida: bool,
    /// Se le está mandando al celular el sonido de la PC.
    pub parlante: bool,
    /// El celular ha dicho que lo oye.
    pub oido: bool,
    /// Se pidió, pero no se pudo capturar.
    pub sin_captura: bool,
    /// Lo que pasa con la música del celular, y de qué es (vacío, de todo).
    pub llegada: Llegada,
    pub fuente_musica: String,
    /// La que suena en el celular, para manejarla desde aquí.
    pub manejada: Manejada,
    /// Qué es, si se sabe algo de ella.
    pub cancion: Option<Arc<Cancion>>,
    /// El volumen de esa música, de 0 a 100 (80 de fábrica).
    pub volumen_musica: u8,
    /// Por dónde suena (su `id`) y por dónde puede sonar. Se miran mientras
    /// llega.
    pub salida_musica: Option<String>,
    pub salidas_musica: Vec<Aparato>,
    /// Llega música y no hay dónde tocarla.
    pub sin_salida_musica: bool,
    /// Hay más de una red: el código puede apuntar a la que no es.
    pub varias_redes: bool,
    pub codigo_fallido: Option<FalloCodigo>,
    /// Olvidados que aún no se pudo quitar del disco: se reintenta.
    pub sin_olvidar: Vec<Huella>,
    /// No se pudo ni abrir la lista: el celular sigue siendo de confianza.
    pub no_se_olvido: bool,
    /// Lo de «Enviar». Lo pone al día [`Motor::vista`].
    pub envio: envio::Vista,
}

impl Vista {
    /// Si cerrar el programa ahora cortaría algún sonido.
    pub fn suena(&self) -> bool {
        self.conexion == Conexion::Conectado && (self.mic != Mic::Apagado || self.parlante || self.llega())
    }

    /// Si el celular está mandando su música.
    pub(crate) fn llega(&self) -> bool {
        matches!(self.llegada, Llegada::Suena | Llegada::Negada(_))
    }

    /// Si enviaba, se cortó; si no, todo sigue como estaba.
    fn cortar_llegada(&mut self) {
        if self.llega() {
            self.llegada = Llegada::Cortado;
        }
    }

    /// El celular conectado o el último que lo estuvo; con la PC recién abierta, el que
    /// se vio más tarde. Es el que se enseña y al que se le envía.
    pub fn ultimo(&self) -> Option<Huella> {
        let visto = |h: &Huella| self.fichas.get(h).and_then(|f| f.visto);
        self.huella.or_else(|| self.conocidos.iter().copied().max_by_key(visto))
    }

    /// Cómo se llama, o algo legible si no lo dijo o vino en blanco.
    pub fn nombre_de(&self, huella: &Huella) -> &str {
        self.fichas.get(huella).map_or("Android", |f| f.como_se_llama())
    }

    /// Anota que se le acaba de ver.
    fn visto(&mut self, huella: Huella) {
        self.fichas.entry(huella).or_default().visto = Some(Fecha::ahora());
    }

    /// Si el celular que estaba busca esta PC por su cuenta al perderla.
    pub(crate) fn la_busca_solo(&self) -> bool {
        let sabe = self.equipo.flatten().is_some_and(|e| e.version >= BUSCA_LA_PC);
        self.huella.is_some() && self.con_nombre && sabe
    }

    /// La escucha se cerró: `cambio`, porque la PC tiene otra dirección. Si no,
    /// o si nadie la busca, es como si no hubiera estado nadie. `true` si la
    /// ficha del celular cambió y hay que guardarla.
    fn cerrar_escucha(&mut self, cambio: bool) -> bool {
        let estaba = matches!(self.conexion, Conexion::Conectado | Conexion::Perdida | Conexion::Mudada);
        (self.mic, self.invitacion, self.codigo_fallido) = (Mic::Apagado, None, None);
        (self.pregunta, self.no_entro) = (None, None);
        let Some(huella) = self.huella.filter(|_| cambio && estaba && self.la_busca_solo()) else {
            self.conexion = Conexion::Esperando;
            return false;
        };
        let recien = self.conexion == Conexion::Conectado;
        self.conexion = Conexion::Mudada;
        self.soltar();
        if recien {
            self.visto(huella);
        }
        recien
    }

    /// Lo que solo vale con el celular conectado.
    fn soltar(&mut self) {
        (self.mic, self.usado) = (Mic::Apagado, None);
        (self.parlante, self.oido) = (false, false);
        self.fijar_baterias(&[]);
        self.cortar_llegada();
    }

    /// Las que acaba de decir el celular: la suya, si viene, y las de sus aparatos.
    fn fijar_baterias(&mut self, dichas: &[Bateria]) {
        let (propias, ajenas): (Vec<&Bateria>, _) =
            dichas.iter().partition(|b| b.aparato == aparatos::Aparato::Equipo);
        let propia = propias.first();
        self.bateria = propia.and_then(|b| Some((b.carga?, b.cargando)));
        self.falta = propia.and_then(|b| b.falta);
        // Lo viejo se enseña por horas: con los minutos, la ventana se dibujaría
        // cada minuto sin que cambie nada.
        let por_horas = |b: &Bateria| Bateria { hace: b.hace / 60 * 60, ..b.clone() };
        self.aparatos = ajenas.into_iter().take(APARATOS).map(por_horas).collect();
    }

    /// Del que se acaba de olvidar no queda nada, si era el que estaba.
    fn soltar_olvidado(&mut self, huella: Huella) {
        if self.huella == Some(huella) {
            (self.huella, self.conexion, self.mic) = (None, Conexion::Esperando, Mic::Apagado);
            self.llegada = Llegada::Espera;
            self.fijar_baterias(&[]);
        }
    }

    /// Lo que no llegó al disco y toca reintentar. Con un código o una pregunta en
    /// pantalla, nada: olvidar los anularía.
    fn por_olvidar(&self) -> Vec<Huella> {
        let libre = self.invitacion.is_none() && self.pregunta.is_none();
        if libre { self.sin_olvidar.clone() } else { Vec::new() }
    }

    /// La persona pide otro código: lo del anterior ya no se cuenta.
    fn invitar_de_nuevo(&mut self) {
        (self.pregunta, self.no_entro) = (None, None);
    }

    /// La persona cierra el código, la pregunta o el aviso que hubiera.
    fn entendido(&mut self) {
        self.invitar_de_nuevo();
        (self.invitacion, self.recien) = (None, false);
        (self.codigo_fallido, self.no_se_olvido) = (None, false);
    }

    /// Lo que cambia con quien quiere emparejarse. Al acertar, la pregunta sigue a la
    /// vista hasta que llegue su sesión.
    fn aplicar_pide(&mut self, pide: Pide) {
        match pide {
            Pide::Pregunta(quien) => {
                (self.pregunta, self.no_entro, self.invitacion) = (Some(quien), None, None);
            }
            Pide::Entro => {}
            Pide::Acabo(por) => (self.pregunta, self.no_entro) = (None, Some(por)),
            Pide::Nadie => self.pregunta = None,
        }
    }

    /// Lo que cambia cuando la recepción avisa de algo.
    pub fn aplicar(&mut self, aviso: &Aviso) {
        match aviso {
            // De la sesión que se cerró al cambiar de dirección, y llega tarde.
            Aviso::SinNoticias | Aviso::Desconectado(..) if self.conexion == Conexion::Mudada => {}
            Aviso::Conectado(huella, por_codigo) => {
                if !self.conocidos.contains(huella) {
                    self.conocidos.push(*huella);
                }
                if *por_codigo {
                    // Volvió a emparejarse: ya no hay que olvidarlo.
                    self.sin_olvidar.retain(|h| h != huella);
                    // El código ya se gastó al leerlo: puede no quedar ninguno a la vista.
                    (self.invitacion, self.pregunta, self.no_entro) = (None, None, None);
                    self.recien = true;
                }
                (self.conexion, self.mic, self.huella) = (Conexion::Conectado, Mic::Apagado, Some(*huella));
                (self.codigo_fallido, self.usado) = (None, None);
                (self.parlante, self.oido, self.sin_captura) = (false, false, false);
                // Del celular anterior no se hereda la versión ni las baterías.
                self.equipo = None;
                self.fijar_baterias(&[]);
                (self.llegada, self.fuente_musica) = (Llegada::Espera, String::new());
                self.visto(*huella);
                // De quien ya estaba emparejado sin ficha no se inventa la fecha.
                if *por_codigo {
                    let ficha = self.fichas.entry(*huella).or_default();
                    // Emparejar otra vez no trae el permiso de antes.
                    (ficha.emparejado, ficha.controla) = (ficha.visto, false);
                }
            }
            // Lo último que manda un celular recién olvidado no cuenta.
            Aviso::Celular(..)
            | Aviso::Microfono(..)
            | Aviso::Voz(_)
            | Aviso::Equipo(_)
            | Aviso::Baterias(_)
            | Aviso::Envio { .. }
                if self.huella.is_none() => {}
            Aviso::Envio { enviando: true, fuente, negada } => {
                self.llegada = negada.clone().map_or(Llegada::Suena, Llegada::Negada);
                self.fuente_musica.clone_from(fuente);
            }
            Aviso::Envio { enviando: false, .. } => self.cortar_llegada(),
            Aviso::Equipo(equipo) => self.equipo = Some(*equipo),
            Aviso::Baterias(dichas) => self.fijar_baterias(dichas),
            Aviso::Celular(mic, nombre) => {
                (self.conexion, self.mic) = (Conexion::Conectado, *mic);
                if let Some(huella) = self.huella.filter(|_| !nombre.is_empty()) {
                    self.fichas.entry(huella).or_default().nombre.clone_from(nombre);
                }
            }
            Aviso::Microfono(clase, respaldo, nombre) => self.usado = Some((*clase, *respaldo, nombre.clone())),
            Aviso::Voz(voz) => {
                if let Some(huella) = self.huella {
                    self.fichas.entry(huella).or_default().voz = *voz;
                }
            }
            Aviso::Parlante(suena, lo_oye) => {
                let hay = self.huella.is_some();
                (self.parlante, self.oido) = (*suena && hay, *lo_oye && hay);
                self.sin_captura &= !suena;
            }
            Aviso::SinCaptura(_) => (self.parlante, self.oido, self.sin_captura) = (false, false, true),
            Aviso::SinNoticias => self.conexion = Conexion::Perdida,
            // De un celular olvidado no queda nada que mostrar.
            Aviso::Desconectado(huella, corte) if self.conocidos.contains(huella) => {
                self.conexion = if *corte == Corte::Adios { Conexion::Fuera } else { Conexion::Perdida };
                self.soltar();
                self.visto(*huella);
            }
            Aviso::Desconectado(..) => {}
            // El código ya se gastó: no se vuelve a enseñar.
            Aviso::NoSeGuardo(_) => {
                (self.invitacion, self.pregunta, self.no_entro) = (None, None, None);
                self.codigo_fallido = Some(FalloCodigo::Guardar);
            }
        }
    }
}

/// Con el puerto ocupado casi siempre es otra copia abierta (la instalada y la
/// portable guardan sus datos aparte, pero escuchan en el mismo sitio).
fn sin_puerto(e: enlace::Error) -> Box<dyn Error> {
    match e {
        enlace::Error::Disco(io) if io.kind() == std::io::ErrorKind::AddrInUse => PuertoOcupado.into(),
        otro => otro.into(),
    }
}

/// El puerto lo tiene otro. No impide abrir: la página «¿Por qué no conecta?» lo
/// dice y el reloj lo toma cuando quede libre.
#[derive(Debug)]
struct PuertoOcupado;

impl std::fmt::Display for PuertoOcupado {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ya hay un RustWaves abierto")
    }
}

impl Error for PuertoOcupado {}

/// Otro RustWaves que tenía el puerto. Mientras siga abierto es suyo: esta copia
/// no se lo quita cuando lo suelta un momento, al cambiar de red o al
/// actualizarse.
struct Cedido {
    a: u32,
    /// Cuándo se le vio abierto por última vez.
    visto: Instant,
}

/// Lo que se le espera al que se cerró, por si es que vuelve.
const VUELVE: Duration = Duration::from_secs(3);

impl Cedido {
    fn de(quien: Option<Ocupante>) -> Option<Cedido> {
        match quien {
            Some(Ocupante::Copia(a)) => Some(Cedido { a, visto: Instant::now() }),
            _ => None,
        }
    }

    fn vale(&mut self, sigue: impl Fn(u32) -> bool, ahora: Instant) -> bool {
        if sigue(self.a) {
            self.visto = ahora;
        }
        ahora.duration_since(self.visto) < VUELVE
    }
}

/// Anota quién tiene el puerto, o que no lo tiene nadie.
fn anotar_ocupado(compartido: &Compartido, quien: Option<Ocupante>) {
    if cerrojo(&compartido.vista).ocupado != quien {
        compartido.cambiar(|v| v.ocupado = quien);
    }
}

/// Sin escucha, la lista de confianza se abre aparte.
fn confianza(carpeta: &Path) -> Result<Confianza, enlace::Error> {
    Confianza::cargar(&carpeta.join("confianza.txt"))
}

/// Olvida un celular, con la PC escuchando o no. `Err` si ni se pudo abrir la
/// lista; si no, cómo quedó y si llegó al disco.
#[allow(clippy::type_complexity)]
fn olvidar(
    servidor: Option<&Servidor>,
    carpeta: &Path,
    huella: &Huella,
) -> Result<(Vec<Huella>, Result<(), enlace::Error>), enlace::Error> {
    if let Some(servidor) = servidor {
        let guardado = servidor.olvidar(huella);
        return Ok((servidor.conocidos(), guardado));
    }
    let mut confianza = confianza(carpeta)?;
    let guardado = confianza.olvidar(huella);
    Ok((confianza.lista(), guardado))
}

/// El olvido ya está en disco: se borra también su ficha.
fn borrar_ficha(compartido: &Compartido, carpeta: &Path, huella: &Huella) {
    if cerrojo(&compartido.vista).fichas.remove(huella).is_some() {
        compartido.sin_guardar.store(true, Ordering::Relaxed);
        compartido.guardar_fichas(carpeta);
    }
}

/// Cambia los ajustes de un celular, conectado o no.
fn ajustar(vista: &mut Vista, mezcla: &Mezcla, huella: Huella, pedida: Voz, campos: Campos) -> bool {
    if !vista.conocidos.contains(&huella) {
        return false;
    }
    let de_la_mezcla = vista.huella == Some(huella);
    let ficha = vista.fichas.entry(huella).or_default();
    // Del conectado manda la mezcla: el celular puede estar pidiendo a la vez.
    ficha.voz = if de_la_mezcla { mezcla.ajustar(pedida, campos) } else { ficha.voz.aplicar(pedida, campos) };
    true
}

/// Da o quita a un celular el permiso de controlar la PC, conectado o no.
/// `false` si no es uno de los emparejados.
fn permitir(vista: &mut Vista, mezcla: &Mezcla, huella: Huella, controla: bool) -> bool {
    if !vista.conocidos.contains(&huella) {
        return false;
    }
    vista.fichas.entry(huella).or_default().controla = controla;
    if vista.huella == Some(huella) {
        mezcla.permitir(controla.then_some(huella));
    }
    true
}

/// Si se recibe lo que mande un celular, conectado o no. `false` si no es uno de
/// los emparejados.
fn recibir(vista: &mut Vista, mezcla: &Mezcla, huella: Huella, recibe: bool) -> bool {
    if !vista.conocidos.contains(&huella) {
        return false;
    }
    vista.fichas.entry(huella).or_default().no_recibe = !recibe;
    mezcla.traspaso.envios.permitir(huella, recibe);
    true
}

/// Llegó algo de ese celular; `true` si es lo primero y hay que guardarlo.
fn anotar_recibido(vista: &mut Vista, huella: Huella) -> bool {
    vista.fichas.get_mut(&huella).is_some_and(|f| !std::mem::replace(&mut f.ya_recibio, true))
}

/// La PC se calla solo con el celular oyéndola, y nunca durante una prueba, que
/// suena en sus altavoces.
fn toca_callar(vista: &Vista, mezcla: &Mezcla) -> bool {
    let oida = vista.conexion == Conexion::Conectado && vista.oido;
    // Con «Por app» la PC sigue sonando con lo que no se manda.
    oida && mezcla.solo_celular() && !mezcla.por_app() && mezcla.modo() != Modo::Prueba
}

/// Si hay que mirar el mezclador, y si ahora se bajan las apps elegidas. Sin
/// «Parlante» no se mira: no cuesta nada.
fn toca_por_app(vista: &Vista, mezcla: &Mezcla, pendiente: bool) -> (bool, bool) {
    let conectado = vista.conexion == Conexion::Conectado;
    let mirar = conectado && vista.parlante || mezcla.por_app() || pendiente;
    (mirar, conectado && vista.oido && mezcla.por_app())
}

/// Mira el mezclador, baja o devuelve lo que toque y publica la lista. `false` si
/// el celular está moviendo un volumen: queda por hacer, sin esperarlo.
fn mirar_apps(por_app: &mut PorApp<Sesiones>, mezcla: &Mezcla, compartido: &Compartido) -> bool {
    let (mirar, activo) = toca_por_app(&cerrojo(&compartido.vista), mezcla, por_app.pendiente());
    let Some(_volumenes) = si_libre(&mezcla.volumenes) else { return false };
    let turno = if mirar { por_app.seguir(activo, &mezcla.elegidas(), Instant::now()) } else { Turno::default() };
    for id in turno.soltadas {
        mezcla.elegir_app(id, false);
    }
    let antes = mezcla.lista_de_apps();
    mezcla.publicar_rutas(por_app.rutas());
    mezcla.publicar_apps(turno.apps, turno.tomas);
    // Los niveles se mueven solos: la ventana solo se despierta con ellos.
    if mezcla.lista_de_apps() != antes {
        (compartido.oyente.cambio)();
    }
    true
}

/// Pone al día cómo está la música del celular; solo avisa si cambió.
fn seguir_manejada(mezcla: &Mezcla, compartido: &Compartido) {
    let (ahora, cancion) = mezcla.que_suena();
    let mut v = cerrojo(&compartido.vista);
    // Si es la misma y va por donde se esperaba, se deja la que había.
    let otra = v.cancion.as_deref() != cancion.as_ref();
    if otra {
        v.cancion = cancion.map(Arc::new);
    }
    let cambio = std::mem::replace(&mut v.manejada, ahora) != ahora || otra;
    drop(v);
    if cambio {
        (compartido.oyente.cambio)();
    }
}

/// Calla la salida de la PC o la devuelve. Si el celular está moviendo un
/// volumen no lo espera: se hace en la vuelta siguiente.
fn seguir_silencio<A: Altavoces>(silencio: &mut Silencio<A>, mezcla: &Mezcla, callar: bool) {
    // Se dice antes de callarla, y nadie mueve su volumen entretanto: un celular
    // que lo moviera quitaría el silencio.
    let Some(_volumenes) = si_libre(&mezcla.volumenes) else { return };
    mezcla.fijar_callada(callar);
    // La persona quitó el silencio en Windows: se le hace caso.
    if silencio.seguir(callar) {
        mezcla.fijar_solo_celular(false);
        mezcla.fijar_callada(false);
    }
}

/// De 1 (entrecortada) a 3 (buena) según lo que sonó y lo que faltó.
pub fn calidad(sonadas: u64, fallos: u64) -> u8 {
    if sonadas + fallos == 0 {
        return 1;
    }
    match fallos * 100 / (sonadas + fallos).max(1) {
        0 => 3,
        1..=4 => 2,
        _ => 1,
    }
}

pub enum Orden {
    Modo(Modo),
    /// Mandar al celular el sonido de la PC, o dejar de hacerlo.
    Parlante(bool),
    /// Si la PC se queda en silencio mientras el celular la oye.
    SoloCelular(bool),
    /// Mandar solo las apps elegidas, o todo.
    PorApp(bool),
    /// Mandar esa app al celular, o dejarla en la PC.
    ElegirApp(u16, bool),
    /// A qué volumen suena la música del celular, de 0 a 100.
    VolumenMusica(u8),
    /// Por qué salida suena, con el `id` de [`Vista::salidas_musica`].
    SalidaMusica(String),
    /// Pedir al celular que deje de enviar.
    PararMusica,
    /// Algo para la música que suena en el celular.
    Tocar(Toque),
    /// Crear un código de emparejamiento nuevo.
    Invitar,
    /// El número que se escribió para la pregunta con ese `n`.
    Numero(u32, [u8; 4]),
    /// «No es mi celular», a la pregunta con ese `n`.
    NoEsMio(u32),
    /// Cerrar el aviso de recién emparejado, el código o la pregunta.
    Entendido,
    Olvidar(Huella),
    /// Cambiar los `Campos` de los ajustes de voz de un celular.
    Ajustar(Huella, Voz, Campos),
    /// Si ese celular puede controlar esta PC.
    Controla(Huella, bool),
    /// Si se recibe lo que mande ese celular.
    Recibe(Huella, bool),
    /// Algo de «Enviar».
    Envio(envio::Pide),
    /// Ponerle a un celular el nombre que la persona quiera; vacío, el suyo.
    Renombrar(Huella, String),
    Salir,
}

/// El número de emparejar que hay en un texto: cuatro cifras y, si acaso, espacios.
pub fn cifras(texto: &str) -> Option<[u8; 4]> {
    let junto: Vec<u8> = texto.split_whitespace().flat_map(str::bytes).collect();
    junto.try_into().ok().filter(|c: &[u8; 4]| c.iter().all(u8::is_ascii_digit))
}

#[derive(Default, Clone)]
pub struct Opciones {
    pub salida: Option<String>,
    pub ip: Option<IpAddr>,
    /// Donde viven la clave y la lista de confianza.
    pub carpeta: PathBuf,
    /// Abrir sin enseñar la ventana, solo junto al reloj.
    pub escondida: bool,
    /// No hay dónde enseñar lo de «Enviar»: ni se anuncia ni se recibe.
    pub sin_enviar: bool,
}

/// Lo que avisa hacia fuera: que la vista cambió, o algo que contar.
pub struct Oyente {
    pub cambio: Box<dyn Fn() + Send + Sync>,
    pub decir: Box<dyn Fn(String) + Send + Sync>,
}

struct Compartido {
    vista: Mutex<Vista>,
    oyente: Oyente,
    /// Las fichas cambiaron y aún no están en disco.
    sin_guardar: AtomicBool,
    /// El celular encendió su micrófono: la salida se abre en el momento, para
    /// no perder el principio de la voz.
    habla: Notify,
}

impl Compartido {
    fn nuevo(oyente: Oyente) -> Compartido {
        Compartido { vista: Mutex::default(), oyente, sin_guardar: AtomicBool::new(false), habla: Notify::new() }
    }

    /// El disco se toca de vez en cuando y sin el cerrojo: ni el dibujo ni el
    /// sonido lo esperan.
    fn guardar_fichas(&self, carpeta: &Path) {
        if self.sin_guardar.swap(false, Ordering::Relaxed) {
            let fichas = cerrojo(&self.vista).fichas.clone();
            // Si no se pudo, se reintenta la próxima vez.
            if fichas::guardar(carpeta, &fichas).is_err() {
                self.sin_guardar.store(true, Ordering::Relaxed);
            }
        }
    }

    fn cambiar(&self, como: impl FnOnce(&mut Vista)) {
        como(&mut cerrojo(&self.vista));
        (self.oyente.cambio)();
    }

    fn decir(&self, linea: impl Into<String>) {
        (self.oyente.decir)(linea.into());
    }

    /// Pone una señal de la vista y avisa solo si de verdad cambió.
    fn marcar(&self, cual: fn(&mut Vista) -> &mut bool, valor: bool) {
        let antes = std::mem::replace(cual(&mut cerrojo(&self.vista)), valor);
        if antes != valor {
            (self.oyente.cambio)();
        }
    }
}

/// Algún sonido, o un envío en marcha o esperando, que esa vista no lleva puesto.
pub(crate) fn en_uso(vista: &Mutex<Vista>, traspaso: &envio::Traspaso) -> bool {
    // En su línea: la vista ya está suelta cuando se mira el envío.
    let suena = cerrojo(vista).suena();
    let envio = traspaso.ver();
    suena || envio.a_medias() || envio.esperando()
}

pub struct Motor {
    compartido: Arc<Compartido>,
    ordenes: mpsc::UnboundedSender<Orden>,
    pub mezcla: Arc<Mezcla>,
    hilo: Option<thread::JoinHandle<()>>,
    /// Se corta cuando el hilo ya salió y lo devolvió todo.
    fin: Arc<Mutex<std::sync::mpsc::Receiver<()>>>,
}

impl Motor {
    /// Vuelve cuando la PC ya escucha y suena, o con el motivo si no se pudo.
    pub fn arrancar(opciones: Opciones, oyente: Oyente) -> Result<Motor, String> {
        let compartido = Arc::new(Compartido::nuevo(oyente));
        let mut mezcla = Mezcla::nueva(Duration::ZERO);
        if opciones.sin_enviar {
            mezcla.traspaso = envio::Traspaso::sin_ventana();
        }
        let mezcla = Arc::new(mezcla);
        let suyo = compartido.clone();
        mezcla.traspaso.escuchar(move |llego| {
            if llego.is_some_and(|h| anotar_recibido(&mut cerrojo(&suyo.vista), h)) {
                suyo.sin_guardar.store(true, Ordering::Relaxed);
            }
            (suyo.oyente.cambio)();
        });
        envio::barrer();
        let (ordenes, recibe) = mpsc::unbounded_channel();
        let (listo, arranque) = std::sync::mpsc::channel();
        let (suyo, suya) = (compartido.clone(), mezcla.clone());
        let (terminado, fin) = std::sync::mpsc::channel::<()>();
        let hilo = thread::spawn(move || {
            let _terminado = terminado;
            let traspaso = suya.traspaso.clone();
            let resultado = prioridad::entorno()
                .map_err(|e| e.to_string())
                .and_then(|entorno| {
                    entorno.block_on(correr(opciones, suyo, suya, recibe, &listo)).map_err(|e| e.to_string())
                });
            if let Err(e) = resultado {
                let _ = listo.send(Err(e));
            }
            // Con las conexiones ya cerradas y el sonido devuelto.
            traspaso.esperar(BORRAR);
        });
        arranque.recv().map_err(|_| "no arrancó".to_string())??;
        Ok(Motor { compartido, ordenes, mezcla, hilo: Some(hilo), fin: Arc::new(Mutex::new(fin)) })
    }

    /// Lo que se llama cuando el programa se va a cerrar sin pasar por `Drop`:
    /// pide salir y vuelve cuando los volúmenes y el silencio ya se devolvieron.
    pub fn despedida(&self) -> impl Fn() + Send + Sync + 'static {
        let (ordenes, fin) = (self.ordenes.clone(), self.fin.clone());
        move || {
            let _ = ordenes.send(Orden::Salir);
            // Windows da pocos segundos.
            let _ = cerrojo(&fin).recv_timeout(Duration::from_secs(4));
        }
    }

    pub fn vista(&self) -> Vista {
        let vista = cerrojo(&self.compartido.vista).clone();
        Vista { envio: self.mezcla.traspaso.ver(), ..vista }
    }

    /// Si cerrar ahora cortaría algo, para preguntarlo fuera de la ventana.
    pub fn en_uso(&self) -> impl Fn() -> bool + Send + 'static {
        let (compartido, traspaso) = (self.compartido.clone(), self.mezcla.traspaso.clone());
        move || en_uso(&compartido.vista, &traspaso)
    }

    pub fn ordenar(&self, orden: Orden) {
        // Si el motor ya salió, no queda a quién ordenar.
        let _ = self.ordenes.send(orden);
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        self.ordenar(Orden::Salir);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

/// El servidor abierto y quien lo atiende.
struct Escucha {
    servidor: Arc<Servidor>,
    tarea: JoinHandle<()>,
    /// Lo que pasa con quien quiere emparejarse.
    pide: watch::Receiver<Pide>,
    /// Cuándo acertó el que está por llegar.
    entro: Option<Instant>,
}

impl Escucha {
    fn abrir(
        carpeta: &std::path::Path,
        ip: IpAddr,
        mezcla: &Arc<Mezcla>,
        compartido: &Arc<Compartido>,
    ) -> Result<Escucha, Box<dyn Error>> {
        let identidad = clave::cargar_o_crear(carpeta)?;
        let mut confianza = confianza(carpeta).map_err(|e| match e {
            enlace::Error::EnUso => "ya hay un RustWaves abierto".into(),
            otro => Box::<dyn Error>::from(otro),
        })?;
        // Antes de escuchar: lo olvidado no vuelve porque el disco no lo sepa.
        for huella in &cerrojo(&compartido.vista).sin_olvidar {
            let _ = confianza.olvidar(huella);
        }
        let direccion = SocketAddr::new(ip, PUERTO);
        let servidor = Arc::new(Servidor::abrir(identidad, confianza, direccion).map_err(sin_puerto)?);
        // Antes de que entre nadie; las demás las suma `anunciar`.
        mezcla.fijar_direcciones(servidor.direccion().ip(), &[]);
        let suyo = compartido.clone();
        let sonido = mezcla.clone();
        let lista = servidor.clone();
        let tarea = tokio::spawn(atender(servidor.clone(), mezcla.clone(), captura::CAPTURAR, move |aviso| {
            match &aviso {
                Aviso::SinCaptura(motivo) => suyo.decir(format!("No se pudo capturar el sonido: {motivo}")),
                Aviso::Conectado(h, _) => suyo.decir(format!("Conectado: {h}")),
                Aviso::Desconectado(h, _) => suyo.decir(format!("Se desconectó: {h}")),
                Aviso::NoSeGuardo(e) => suyo.decir(format!("No se pudo guardar el emparejamiento: {e}")),
                Aviso::Celular(..) | Aviso::Microfono(..) | Aviso::Voz(_) | Aviso::Parlante(..) | Aviso::SinNoticias => {}
                Aviso::Equipo(_) | Aviso::Envio { .. } | Aviso::Baterias(_) => {}
            }
            // Uno que se olvidó mientras entraba ya no cuenta.
            if let Aviso::Conectado(huella, _) = &aviso
                && !lista.conocidos().contains(huella)
            {
                return;
            }
            let por_codigo = matches!(aviso, Aviso::Conectado(_, true));
            // El latido repite lo mismo: solo se avisa si algo cambió.
            let mut vista = cerrojo(&suyo.vista);
            let de = |v: &Vista| v.huella.and_then(|h| v.fichas.get(&h).cloned());
            let antes = (vista.conexion, vista.mic, vista.huella, vista.codigo_fallido);
            let usado = vista.usado.clone();
            let parlante = (vista.parlante, vista.oido, vista.sin_captura);
            let (equipo, bateria, falta) = (vista.equipo, vista.bateria, vista.falta);
            let aparatos = vista.aparatos.clone();
            let musica = (vista.llegada.clone(), vista.fuente_musica.clone());
            let ficha = de(&vista);
            // La voz se relee con el cerrojo: la ventana pudo cambiarla después.
            let aviso = match aviso {
                Aviso::Voz(_) => Aviso::Voz(sonido.voz()),
                otro => otro,
            };
            let hacia_falta = hace_falta(&vista, sonido.modo());
            vista.aplicar(&aviso);
            if !hacia_falta && hace_falta(&vista, sonido.modo()) {
                suyo.habla.notify_one();
            }
            let ahora = de(&vista);
            // Antes de que salga la primera respuesta: los ajustes de este celular
            // y si puede controlar la PC o mandarle algo.
            if let (Aviso::Conectado(huella, _), Some(f)) = (&aviso, &ahora) {
                sonido.fijar_voz(f.voz);
                sonido.permitir(f.controla.then_some(*huella));
                sonido.traspaso.envios.permitir(*huella, !f.no_recibe);
            }
            if ficha != ahora || por_codigo {
                suyo.sin_guardar.store(true, Ordering::Relaxed);
            }
            let cambio = ficha != ahora
                || por_codigo
                || usado != vista.usado
                || equipo != vista.equipo
                || (bateria, falta) != (vista.bateria, vista.falta)
                || aparatos != vista.aparatos
                || musica.0 != vista.llegada
                || musica.1 != vista.fuente_musica
                || parlante != (vista.parlante, vista.oido, vista.sin_captura)
                || antes != (vista.conexion, vista.mic, vista.huella, vista.codigo_fallido);
            drop(vista);
            if cambio {
                (suyo.oyente.cambio)();
            }
        }));
        let con_nombre = propia::se_puede_buscar(mezcla.de_esta_pc());
        compartido.cambiar(|v| {
            v.direccion = Some(servidor.direccion());
            v.con_nombre = con_nombre;
            v.conocidos = servidor.conocidos();
        });
        let pide = servidor.pide();
        Ok(Escucha { servidor, tarea, pide, entro: None })
    }

    /// Pone al día lo que pasa con quien quiere emparejarse.
    fn seguir_pide(&mut self, compartido: &Compartido) {
        // Copiado y suelto antes de llamar al servidor o tomar la vista: con él en la
        // mano se esperarían el uno al otro.
        let pide = self.pide.borrow_and_update().clone();
        self.entro = (pide == Pide::Entro).then(Instant::now);
        // Si acertó y se cayó justo después, ya está en la lista: tiene que verse.
        let conocidos = (pide == Pide::Nadie).then(|| self.servidor.conocidos());
        let acabo = matches!(pide, Pide::Acabo(_));
        compartido.cambiar(|v| {
            v.aplicar_pide(pide);
            if let Some(conocidos) = conocidos {
                v.conocidos = conocidos;
            }
        });
        if acabo {
            self.invitar(compartido);
        }
    }

    /// El que acertó no llegó a entrar: la pregunta no se queda puesta.
    fn quitar_entro(&mut self, ahora: Instant, compartido: &Compartido) {
        if self.entro.take_if(|desde| ahora.duration_since(*desde) >= LLEGA).is_some() {
            compartido.cambiar(|v| v.pregunta = None);
        }
    }

    /// Anula el código y la pregunta. Un final de antes que aún no se atendió ya no
    /// cuenta: crearía un código que nadie pidió, quizá con la ventana escondida.
    fn cancelar(&mut self, compartido: &Compartido) {
        self.servidor.cancelar_invitacion();
        self.pide.mark_unchanged();
        self.entro = None;
        let conocidos = self.servidor.conocidos();
        cerrojo(&compartido.vista).conocidos = conocidos;
    }

    /// Espera a que se suelten el puerto y el archivo de confianza.
    async fn cerrar(self) {
        // La tarea de la sesión retiene al servidor: sin esto seguiría viva.
        self.servidor.cerrar();
        self.tarea.abort();
        let _ = self.tarea.await;
    }

    /// Crea un código. Por qué no entró el anterior se queda: se lee junto al nuevo.
    fn invitar(&self, compartido: &Compartido) {
        match self.servidor.invitar() {
            Ok(i) => compartido.cambiar(|v| {
                v.invitacion = Some((i.to_texto(), Instant::now() + VIGENCIA_QR));
                (v.recien, v.codigo_fallido) = (false, None);
            }),
            Err(e) => {
                compartido.decir(format!("No se pudo crear el código: {e}"));
                compartido.cambiar(|v| (v.invitacion, v.codigo_fallido) = (None, Some(FalloCodigo::Crear)));
            }
        }
    }
}

/// A dónde iría la voz ahora, y anota si es el cable: se sabe también con la
/// salida cerrada.
fn buscar_destino(
    mezcla: &Mezcla,
    nombre: &Option<String>,
    compartido: &Compartido,
) -> Result<Destino, Box<dyn Error>> {
    let habitual = match nombre {
        Some(n) => Destino::Nombrada(n.clone()),
        None => por_defecto(&salidas()?),
    };
    // Si la salida la eligió la persona, no se le reclama el cable.
    let cable = nombre.is_some() || matches!(&habitual, Destino::Nombrada(n) if n == CABLE);
    mezcla.fijar_cable(cable);
    compartido.marcar(|v| &mut v.cable, cable);
    Ok(habitual)
}

fn abrir_salida(
    mezcla: &Arc<Mezcla>,
    nombre: &Option<String>,
    compartido: &Compartido,
) -> Result<Salida, Box<dyn Error>> {
    let habitual = buscar_destino(mezcla, nombre, compartido)?;
    // Probar es oírse en los altavoces de la propia PC.
    let destino = if mezcla.modo() == Modo::Prueba { Destino::Altavoz } else { habitual };
    abrir(mezcla, destino, None)
}

/// La salida de la voz: abierta solo mientras hace falta, porque una salida en
/// marcha puede impedir que la PC se suspenda.
#[derive(Default)]
struct SalidaVoz {
    abierta: Option<Salida>,
    /// No se suelta nunca. En Linux: con el micrófono propio callado, el
    /// servidor de sonido lo entrega en trozos de 2 segundos a quien lo grabe.
    siempre: bool,
    /// Desde cuándo no hace falta.
    sobra: Option<Instant>,
    /// Para no repetir en cada vuelta que no se pudo abrir.
    dicho: bool,
}

impl SalidaVoz {
    /// La abre o la suelta según haga falta. Si no se abre, el reloj del motor lo
    /// reintenta. Sin `puede` no se abre todavía.
    fn seguir(
        &mut self,
        puede: bool,
        ahora: Instant,
        mezcla: &Arc<Mezcla>,
        nombre: &Option<String>,
        compartido: &Compartido,
    ) {
        let falta = self.siempre || mezcla.llega_voz() || hace_falta(&cerrojo(&compartido.vista), mezcla.modo());
        self.sobra = (!falta).then(|| self.sobra.unwrap_or(ahora));
        let lleva = self.sobra.map_or(Duration::ZERO, |desde| ahora.duration_since(desde));
        match toca_salida(falta, lleva, self.abierta.is_some()) {
            Some(true) if puede => match abrir_salida(mezcla, nombre, compartido) {
                Ok(abierta) => {
                    (self.abierta, self.dicho) = (Some(abierta), false);
                    compartido.decir("Salida de sonido abierta.");
                }
                Err(e) => {
                    if !std::mem::replace(&mut self.dicho, true) {
                        compartido.decir(format!("Sin salida de sonido: {e}. Se reintenta."));
                    }
                }
            },
            Some(false) => self.abierta = None,
            _ => {}
        }
        compartido.marcar(|v| &mut v.sin_salida, falta && self.abierta.is_none());
    }
}

/// Abre, cambia o cierra la salida de la música según lo que llegue. `mirar`:
/// releer qué salidas hay.
fn seguir_musica(
    abierta: &mut Option<(String, Salida)>,
    elegida: Option<&str>,
    mirar: bool,
    mezcla: &Arc<Mezcla>,
    compartido: &Compartido,
) {
    if !mezcla.llega_musica() {
        *abierta = None;
        mezcla.musica_rota.store(false, Ordering::Relaxed);
        mezcla.fijar_musica_sonando(false);
        compartido.marcar(|v| &mut v.sin_salida_musica, false);
        return;
    }
    if mezcla.musica_rota.swap(false, Ordering::Relaxed) {
        *abierta = None;
        compartido.decir("Falló la salida de la música.");
    }
    if mirar || abierta.is_none() {
        let hay = salidas_de_musica();
        let destino = destino_de_musica(elegida, general().as_deref(), &hay);
        if abierta.as_ref().map(|(id, _)| id) != destino.as_ref() {
            // La anterior se cierra antes de abrir la otra.
            drop(abierta.take());
            *abierta = destino.clone().and_then(|id| abrir_musica(mezcla, &id).ok().map(|salida| (id, salida)));
        }
        let mut vista = cerrojo(&compartido.vista);
        let cambio = vista.salidas_musica != hay || vista.salida_musica != destino;
        (vista.salidas_musica, vista.salida_musica) = (hay, destino);
        drop(vista);
        if cambio {
            (compartido.oyente.cambio)();
        }
    }
    mezcla.fijar_musica_sonando(abierta.is_some());
    compartido.marcar(|v| &mut v.sin_salida_musica, abierta.is_none());
}

/// Anota y enseña el volumen de la música, lo haya movido la barra o el
/// celular; `true` si cambió y hay que guardarlo.
fn anotar_volumen(mezcla: &Mezcla, ajustes: &mut musica::Ajustes, compartido: &Compartido) -> bool {
    let volumen = mezcla.volumen_musica();
    if volumen == ajustes.volumen {
        return false;
    }
    ajustes.volumen = volumen;
    compartido.cambiar(|v| v.volumen_musica = volumen);
    true
}

fn anunciar(escucha: &Escucha, ip_elegida: bool, mezcla: &Mezcla, compartido: &Compartido) {
    compartido.decir(format!("RustWaves escucha en {}.", escucha.servidor.direccion()));
    contar_redes(escucha, ip_elegida, mezcla, compartido);
}

/// Pone al día en qué redes está la PC: lo que se le dice al celular y si se
/// avisa de que hay varias.
fn contar_redes(escucha: &Escucha, ip_elegida: bool, mezcla: &Mezcla, compartido: &Compartido) {
    let privadas = direcciones_privadas();
    // Con una elegida a mano, en las demás no se escucharía nunca.
    mezcla.fijar_direcciones(escucha.servidor.direccion().ip(), if ip_elegida { &[] } else { &privadas });
    let varias = !ip_elegida && privadas.len() > 1;
    compartido.marcar(|v| &mut v.varias_redes, varias);
    if varias {
        let lista: Vec<String> = privadas.iter().map(ToString::to_string).collect();
        compartido.decir(format!(
            "Ojo: esta PC tiene varias redes ({}). Si el celular no llega o hay una VPN, usa --ip.",
            lista.join(", ")
        ));
    }
}

async fn correr(
    o: Opciones,
    compartido: Arc<Compartido>,
    mezcla: Arc<Mezcla>,
    mut ordenes: mpsc::UnboundedReceiver<Orden>,
    listo: &std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), Box<dyn Error>> {
    // Al iniciar Windows puede no haber red todavía: el reloj la espera.
    let mut ip = o.ip.or_else(direccion_local);
    // Con cuál se sale a la red, que puede no ser donde se escucha.
    let mut ruta = ip.filter(|_| o.ip.is_none());
    // Antes de escuchar: el primero que entre ya encuentra sus ajustes.
    let fichas = fichas::cargar(&o.carpeta);
    let mut ajustes = musica::cargar(&o.carpeta);
    mezcla.fijar_volumen_musica(ajustes.volumen);
    compartido.cambiar(|v| (v.fichas, v.volumen_musica) = (fichas, ajustes.volumen));
    let mut escucha = match ip.map(|ip| Escucha::abrir(&o.carpeta, ip, &mezcla, &compartido)).transpose() {
        Err(e) if e.is::<PuertoOcupado>() => None,
        otro => otro?,
    };
    // Con el candado de la escucha ya tomado. Va antes que `voz`: al cerrar
    // primero se corta el sonido y después se quita el micrófono.
    let microfono = Arc::new(Microfono::nuevo(&o.carpeta));
    microfono.asegurar();
    // Las revisiones van aparte: si el servidor de sonido tarda, ni «Olvidar»
    // ni «Salir» lo esperan.
    let mut revision: Option<JoinHandle<Option<(bool, bool)>>> = None;
    let mut sin_revisar = 0;
    // La ventana lo dice desde el principio; si no se supo, el reloj lo repite.
    let _ = buscar_destino(&mezcla, &o.salida, &compartido);
    let mut voz = SalidaVoz { siempre: cfg!(target_os = "linux"), ..SalidaVoz::default() };
    voz.seguir(true, Instant::now(), &mezcla, &o.salida, &compartido);
    // La de la música solo se abre mientras el celular envía; las salidas se
    // vuelven a mirar cada cinco vueltas del reloj, o según `toca_mirar`.
    let mut musica_abierta: Option<(String, Salida)> = None;
    let mut vueltas = 0;
    let mut ajustes_sin_guardar = false;
    // Sin red la lista se puede ver y olvidar igual.
    if escucha.is_none() && let Ok(c) = confianza(&o.carpeta) {
        compartido.cambiar(|v| v.conocidos = c.lista());
    }
    compartido.marcar(|v| &mut v.sin_red, ip.is_none());
    compartido.marcar(|v| &mut v.sin_escucha, ip.is_some() && escucha.is_none());
    let ocupado = (ip.is_some() && escucha.is_none()).then(|| quien_ocupa(PUERTO));
    let mut cedido = Cedido::de(ocupado);
    anotar_ocupado(&compartido, ocupado);
    if let Some(e) = &escucha {
        anunciar(e, o.ip.is_some(), &mezcla, &compartido);
        if e.servidor.conocidos().is_empty() {
            e.invitar(&compartido);
        }
    }
    let _ = listo.send(Ok(()));

    // Después de escuchar. Una copia que comparte la carpeta no llega aquí (la
    // para el icono), y la que abre sin puerto tiene la suya: ninguna devuelve
    // el silencio que puso otra.
    let mut silencio = Silencio::nuevo(Salidas, &o.carpeta);
    let mut recordado = silencio::recordado(&o.carpeta);
    mezcla.fijar_solo_celular(recordado);
    let mut vigia = tokio::time::interval(VIGIA);
    // Al despertar la PC no se ponen al día las vueltas que no dio dormida.
    vigia.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut por_app = PorApp::nuevo(Sesiones::default(), &o.carpeta);
    // El mezclador se mira una vuelta de cada dos.
    let mut media = false;
    // Quedó por mirar: se hace en la siguiente, toque o no.
    let mut sin_mirar = false;
    let mut medidor = tokio::time::interval(MEDIDOR);
    // Tras un rato sin mirar no se ponen al día las vueltas perdidas.
    medidor.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut reloj = tokio::time::interval(Duration::from_secs(1));
    reloj.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut antes = Estado::default();
    // Si en la vuelta anterior el micrófono ya estaba encendido.
    let mut hablaba = false;
    // Para no repetir en cada vuelta que no se pudo abrir.
    let mut dicho_red = false;
    // Cuándo acaba la prueba y a qué modo se vuelve.
    let mut prueba: Option<(tokio::time::Instant, Modo)> = None;
    loop {
        let fin_prueba = prueba.map(|p| p.0);
        tokio::select! {
            orden = ordenes.recv() => match (orden, &mut escucha) {
                (Some(Orden::Modo(modo)), _) => {
                    let previo = mezcla.modo();
                    if modo == previo {
                        continue;
                    }
                    prueba = (modo == Modo::Prueba).then(|| (tokio::time::Instant::now() + PRUEBA, previo));
                    // El cable se suelta antes: ni un bloque de la prueba llega a las aplicaciones.
                    // Y al acabarla, los altavoces antes de volver al cable.
                    if modo == Modo::Prueba || previo == Modo::Prueba {
                        voz.abierta = None;
                    }
                    mezcla.fijar_modo(modo);
                    voz.seguir(true, Instant::now(), &mezcla, &o.salida, &compartido);
                    (compartido.oyente.cambio)();
                }
                // La sesión abierta lo recoge enseguida y avisa de cómo quedó.
                (Some(Orden::Parlante(si)), _) => mezcla.fijar_parlante(si),
                (Some(Orden::SoloCelular(solo)), _) => {
                    mezcla.fijar_solo_celular(solo);
                    (compartido.oyente.cambio)();
                }
                (Some(Orden::PorApp(si)), _) => {
                    mezcla.fijar_por_app(si);
                    (compartido.oyente.cambio)();
                }
                (Some(Orden::ElegirApp(id, si)), _) => {
                    mezcla.elegir_app(id, si);
                    (compartido.oyente.cambio)();
                }
                // Se anota abajo, igual que el que pide el celular.
                (Some(Orden::VolumenMusica(volumen)), _) => mezcla.fijar_volumen_musica(volumen),
                (Some(Orden::SalidaMusica(id)), _) => {
                    (ajustes.salida, ajustes_sin_guardar) = (Some(id), true);
                    seguir_musica(&mut musica_abierta, ajustes.salida.as_deref(), true, &mezcla, &compartido);
                }
                // La sesión abierta se lo dice al celular enseguida.
                (Some(Orden::PararMusica), _) => mezcla.parar_musica(),
                (Some(Orden::Tocar(toque)), _) => {
                    mezcla.tocar(toque);
                    seguir_manejada(&mezcla, &compartido);
                }
                (Some(Orden::Invitar), Some(e)) => {
                    cerrojo(&compartido.vista).invitar_de_nuevo();
                    e.invitar(&compartido);
                }
                (Some(Orden::Numero(n, cifras)), Some(e)) => e.servidor.contestar(n, cifras),
                (Some(Orden::NoEsMio(n)), Some(e)) => e.servidor.no_es_mio(n),
                (Some(Orden::Entendido), e) => {
                    if let Some(e) = e {
                        e.cancelar(&compartido);
                    }
                    compartido.cambiar(Vista::entendido);
                }
                (Some(Orden::Olvidar(huella)), e) => {
                    // Lo primero, y aunque luego no se pudiera olvidar.
                    if permitir(&mut cerrojo(&compartido.vista), &mezcla, huella, false) {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                    }
                    mezcla.traspaso.olvidar(&huella);
                    let hecho = olvidar(e.as_ref().map(|e| &*e.servidor), &o.carpeta, &huella);
                    compartido.cambiar(|v| {
                        v.no_se_olvido = hecho.is_err();
                        let Ok((conocidos, guardado)) = &hecho else { return };
                        v.conocidos.clone_from(conocidos);
                        v.sin_olvidar.retain(|h| *h != huella);
                        if guardado.is_err() {
                            v.sin_olvidar.push(huella);
                        }
                        v.soltar_olvidado(huella);
                    });
                    match &hecho {
                        Ok((_, Ok(()))) => {
                            borrar_ficha(&compartido, &o.carpeta, &huella);
                            compartido.decir(format!("Olvidado: {huella}"));
                        }
                        Ok((_, Err(falla))) => compartido.decir(format!(
                            "Desconectado, pero no se pudo guardar ({falla}): se reintenta."
                        )),
                        Err(falla) => compartido.decir(format!("No se pudo olvidar: {falla}")),
                    }
                }
                (Some(Orden::Ajustar(huella, pedida, campos)), _) => {
                    let mut vista = cerrojo(&compartido.vista);
                    let hecho = ajustar(&mut vista, &mezcla, huella, pedida, campos);
                    drop(vista);
                    if hecho {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        (compartido.oyente.cambio)();
                    }
                }
                (Some(Orden::Controla(huella, si)), _) => {
                    let hecho = permitir(&mut cerrojo(&compartido.vista), &mezcla, huella, si);
                    if hecho {
                        // Sin esperar al reloj: quitado, no debe volver tras un corte.
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        compartido.guardar_fichas(&o.carpeta);
                        (compartido.oyente.cambio)();
                    }
                }
                (Some(Orden::Recibe(huella, si)), _) => {
                    let hecho = recibir(&mut cerrojo(&compartido.vista), &mezcla, huella, si);
                    if hecho {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        compartido.guardar_fichas(&o.carpeta);
                        (compartido.oyente.cambio)();
                    }
                }
                // Lo que toque el disco va a su hilo.
                (Some(Orden::Envio(que)), _) => {
                    // En su línea: la vista ya está suelta cuando el envío avisa.
                    let ultimo = cerrojo(&compartido.vista).ultimo();
                    mezcla.traspaso.hacer_para(ultimo, que);
                }
                (Some(Orden::Renombrar(huella, nombre)), _) => {
                    let mut vista = cerrojo(&compartido.vista);
                    let conocido = vista.conocidos.contains(&huella);
                    if conocido {
                        vista.fichas.entry(huella).or_default().apodo = fichas::apodo(&nombre);
                    }
                    drop(vista);
                    if conocido {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        (compartido.oyente.cambio)();
                    }
                }
                (Some(Orden::Salir) | None, e) => {
                    // El disco empieza ya a borrar lo que quedara a medias.
                    mezcla.traspaso.cortar();
                    if let Some(e) = e {
                        // El celular apaga su micrófono al enterarse.
                        e.servidor.despedir();
                        tokio::time::sleep(DESPEDIDA).await;
                    }
                    break;
                }
                (Some(_), None) => compartido.decir("Sin red por ahora."),
            },
            // Sin escucha no hay a quién seguir: encendida giraría sin parar.
            Ok(()) = async { escucha.as_mut().expect("escucha").pide.changed().await }, if escucha.is_some() => {
                if let Some(e) = &mut escucha {
                    e.seguir_pide(&compartido);
                }
            }
            _ = tokio::time::sleep_until(fin_prueba.unwrap_or_else(tokio::time::Instant::now)), if fin_prueba.is_some() => {
                if let Some((_, previo)) = prueba.take() {
                    voz.abierta = None;
                    mezcla.fijar_modo(previo);
                    voz.seguir(true, Instant::now(), &mezcla, &o.salida, &compartido);
                    (compartido.oyente.cambio)();
                }
            }
            puesto = async { revision.as_mut().expect("revisión").await }, if revision.is_some() => {
                (revision, sin_revisar) = (None, 0);
                let cable = cerrojo(&compartido.vista).cable;
                if toca_reabrir(puesto.ok().flatten(), cable, o.salida.is_some()) {
                    voz.abierta = None;
                    voz.seguir(true, Instant::now(), &mezcla, &o.salida, &compartido);
                    (compartido.oyente.cambio)();
                }
            }
            // Con una revisión a medias la abre el reloj, cuando acabe.
            () = compartido.habla.notified() => {
                voz.seguir(revision.is_none(), Instant::now(), &mezcla, &o.salida, &compartido);
            }
            () = mezcla.empieza_voz.notified() => {
                voz.seguir(revision.is_none(), Instant::now(), &mezcla, &o.salida, &compartido);
            }
            _ = vigia.tick() => {
                let callar = toca_callar(&cerrojo(&compartido.vista), &mezcla);
                seguir_silencio(&mut silencio, &mezcla, callar);
                // La cambie quien la cambie (ventana, celular o Windows), aquí
                // se anota y se enseña.
                if mezcla.solo_celular() != recordado {
                    recordado = mezcla.solo_celular();
                    silencio::recordar(&o.carpeta, recordado);
                    (compartido.oyente.cambio)();
                }
                // Lo que el celular no confirma se da por perdido sin que nadie avise.
                seguir_manejada(&mezcla, &compartido);
                media = !media;
                if media || sin_mirar {
                    sin_mirar = !mirar_apps(&mut por_app, &mezcla, &compartido);
                }
            }
            _ = mezcla.eleccion.notified() => sin_mirar = !mirar_apps(&mut por_app, &mezcla, &compartido),
            () = mezcla.manejada.cambio.notified() => seguir_manejada(&mezcla, &compartido),
            // Empezó o dejó de llegar: no se espera al reloj.
            _ = mezcla.envio.notified() => {
                vueltas = 0;
                seguir_musica(&mut musica_abierta, ajustes.salida.as_deref(), true, &mezcla, &compartido);
            }
            _ = mezcla.volumen_movido.notified() => {
                ajustes_sin_guardar |= anotar_volumen(&mezcla, &mut ajustes, &compartido);
            }
            _ = medidor.tick(), if mezcla.mirando() => mezcla.publicar_niveles(&por_app.niveles()),
            _ = reloj.tick() => {
                mezcla.mirar_sueno();
                mezcla.traspaso.mirar_espera(plataforma::relojes().0);
                // Red: se reabre si la escucha murió o si la PC cambió de dirección.
                let sale = if o.ip.is_none() { direccion_local() } else { None };
                let nueva = o.ip.or_else(|| donde_escuchar(ip, sale));
                let muerta = escucha.as_ref().is_none_or(|e| e.tarea.is_finished());
                let cede = cedido.as_mut().is_some_and(|c| c.vale(sigue_abierta, Instant::now()));
                if let Some(nueva) = nueva.filter(|n| !cede && (muerta || Some(*n) != ip)) {
                    if let Some(vieja) = escucha.take() {
                        vieja.cerrar().await;
                        compartido.cambiar(|v| {
                            if v.cerrar_escucha(Some(nueva) != ip) {
                                compartido.sin_guardar.store(true, Ordering::Relaxed);
                            }
                        });
                    }
                    match Escucha::abrir(&o.carpeta, nueva, &mezcla, &compartido) {
                        Ok(e) => {
                            ip = Some(nueva);
                            dicho_red = false;
                            anunciar(&e, o.ip.is_some(), &mezcla, &compartido);
                            if e.servidor.conocidos().is_empty() {
                                e.invitar(&compartido);
                            }
                            escucha = Some(e);
                            cedido = None;
                            anotar_ocupado(&compartido, None);
                        }
                        Err(e) => {
                            let ocupado = e.is::<PuertoOcupado>().then(|| quien_ocupa(PUERTO));
                            cedido = Cedido::de(ocupado);
                            anotar_ocupado(&compartido, ocupado);
                            if !std::mem::replace(&mut dicho_red, true) {
                                compartido.decir(format!("Sin red: {e}. Se reintenta."));
                            }
                        }
                    }
                }
                // Una VPN encendida o apagada sin mover la escucha.
                if std::mem::replace(&mut ruta, sale) != sale && let Some(e) = &escucha {
                    contar_redes(e, o.ip.is_some(), &mezcla, &compartido);
                }
                if nueva.is_none() {
                    anotar_ocupado(&compartido, None);
                } else if let Some(c) = cedido.as_ref().filter(|_| cede) {
                    anotar_ocupado(&compartido, Some(Ocupante::Copia(c.a)));
                }
                compartido.marcar(|v| &mut v.sin_red, nueva.is_none());
                compartido.marcar(|v| &mut v.sin_escucha, nueva.is_some() && escucha.is_none());

                if let Some(e) = &mut escucha {
                    e.quitar_entro(Instant::now(), &compartido);
                }
                let pendientes = cerrojo(&compartido.vista).por_olvidar();
                for huella in pendientes {
                    let servidor = escucha.as_ref().map(|e| &*e.servidor);
                    if matches!(olvidar(servidor, &o.carpeta, &huella), Ok((_, Ok(())))) {
                        borrar_ficha(&compartido, &o.carpeta, &huella);
                        compartido.cambiar(|v| v.sin_olvidar.retain(|h| *h != huella));
                        compartido.decir("Olvido guardado.");
                    }
                }
                compartido.guardar_fichas(&o.carpeta);
                // Si no se pudo, se reintenta en la vuelta siguiente.
                if ajustes_sin_guardar {
                    ajustes_sin_guardar = musica::guardar(&o.carpeta, &ajustes).is_err();
                }

                // Una salida de música rota o sin abrir se reintenta aquí.
                vueltas = (vueltas + 1) % 5;
                let mirar = toca_mirar(vueltas, musica_abierta.is_some(), cfg!(target_os = "linux"));
                seguir_musica(&mut musica_abierta, ajustes.salida.as_deref(), mirar, &mezcla, &compartido);

                if mezcla.salida_rota.swap(false, Ordering::Relaxed) {
                    if let Some(fallo) = cerrojo(&mezcla.fallo_salida).take() {
                        compartido.decir(format!("Falló la salida de sonido: {fallo}"));
                    }
                    voz.abierta = None;
                    // El servidor de sonido pudo reiniciarse y olvidar el micrófono.
                    sin_revisar = REVISION;
                }
                // Alguien pudo quitar el micrófono o dejarlo como salida.
                sin_revisar += 1;
                if microfono.propio() && revision.is_none() && sin_revisar >= REVISION {
                    let suyo = microfono.clone();
                    revision = Some(tokio::task::spawn_blocking(move || suyo.asegurar()));
                }
                let en_el_cable = voz.abierta.is_some() && cerrojo(&compartido.vista).cable;
                if toca_buscar_cable(vueltas, o.salida.is_some(), mezcla.modo(), en_el_cable, cfg!(windows))
                    && matches!(buscar_destino(&mezcla, &o.salida, &compartido), Ok(Destino::Nombrada(_)))
                {
                    // Volvió: la voz deja los altavoces.
                    voz.abierta = None;
                }
                // Con una revisión a medias se espera: la voz iría a los altavoces.
                voz.seguir(revision.is_none(), Instant::now(), &mezcla, &o.salida, &compartido);
                compartido.marcar(|v| &mut v.por_cable, suena_por_el_cable());

                let ahora = mezcla.estado();
                let vista = cerrojo(&compartido.vista);
                let (conexion, mic) = (vista.conexion, vista.mic);
                drop(vista);
                let senal = match (conexion, mic) {
                    // Recién encendido no hay un segundo entero que medir.
                    (Conexion::Conectado, Mic::Encendido) if hablaba => calidad(
                        ahora.sonadas - antes.sonadas,
                        ahora.perdidas - antes.perdidas + ahora.vacios - antes.vacios,
                    ),
                    (Conexion::Conectado, _) => 3,
                    _ => 0,
                };
                hablaba = conexion == Conexion::Conectado && mic == Mic::Encendido;
                antes = ahora;
                if senal != mezcla.senal() {
                    mezcla.fijar_senal(senal);
                    (compartido.oyente.cambio)();
                }
            }
        }
    }
    compartido.guardar_fichas(&o.carpeta);
    // El último pudo moverse justo antes de salir.
    if anotar_volumen(&mezcla, &mut ajustes, &compartido) || ajustes_sin_guardar {
        let _ = musica::guardar(&o.carpeta, &ajustes);
    }
    mezcla.fin.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::estado::Mensaje;
    use enlace::identidad::Identidad;

    fn huella() -> Huella {
        Identidad::nueva().unwrap().huella()
    }

    /// Un reloj que lo dijo hace esos minutos.
    fn reloj(hace: u16) -> Bateria {
        Bateria { aparato: aparatos::Aparato::Reloj, hace, nombre: "Fit3".into(), ..Bateria::propia(71, false) }
    }

    #[test]
    fn entrar_con_el_codigo_lo_cierra_y_reconectar_no() {
        let conocido = huella();
        let mut v = Vista {
            conocidos: vec![conocido],
            invitacion: Some(("qr".into(), Instant::now())),
            ..Vista::default()
        };
        v.aplicar(&Aviso::Conectado(conocido, false));
        assert!(v.invitacion.is_some() && !v.recien);
        // También si ese celular ya se conocía: el código ya se gastó.
        v.aplicar(&Aviso::Conectado(conocido, true));
        assert!(v.invitacion.is_none() && v.recien);
        assert_eq!(v.conocidos.len(), 1);
    }

    #[test]
    fn la_version_del_celular_no_pasa_a_otro() {
        let mut v = Vista::default();
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert_eq!(v.equipo, None);
        v.aplicar(&Aviso::Equipo(None));
        assert_eq!(v.equipo, Some(None));
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert_eq!(v.equipo, None);
    }

    #[test]
    fn despedirse_no_es_perder_la_senal() {
        let h = huella();
        let mut v = Vista::default();
        v.aplicar(&Aviso::Conectado(h, false));
        v.aplicar(&Aviso::Celular(Mic::Encendido, "SM".into()));
        assert_eq!((v.conexion, v.mic), (Conexion::Conectado, Mic::Encendido));
        assert_eq!(v.fichas[&h].nombre, "SM");
        v.aplicar(&Aviso::SinNoticias);
        assert_eq!(v.conexion, Conexion::Perdida);
        // Un latido sin nombre no borra el que ya se sabía.
        v.aplicar(&Aviso::Celular(Mic::Llamada, String::new()));
        assert_eq!((v.conexion, v.fichas[&h].nombre.as_str()), (Conexion::Conectado, "SM"));
        v.aplicar(&Aviso::Desconectado(h, Corte::Adios));
        assert_eq!((v.conexion, v.mic), (Conexion::Fuera, Mic::Apagado));
        v.aplicar(&Aviso::Desconectado(h, Corte::Otro));
        assert_eq!(v.conexion, Conexion::Perdida);
    }

    /// Con un celular de esa versión conectado, en una PC con nombre.
    fn con_el(version: [u8; 3]) -> (Vista, Huella) {
        let (h, [mayor, menor, parche]) = (huella(), version);
        let mut v = Vista { con_nombre: true, ..Vista::default() };
        v.aplicar(&Aviso::Conectado(h, false));
        let version = Version { mayor, menor, parche };
        v.aplicar(&Aviso::Equipo(Some(Equipo { version, capacidades: 0, android: 0 })));
        v.aplicar(&Aviso::Celular(Mic::Encendido, "Pixel 8".into()));
        (v, h)
    }

    #[test]
    fn al_cambiar_de_direccion_no_se_olvida_al_celular_que_la_busca() {
        for version in [[0, 6, 4], [0, 7, 0], [1, 0, 0]] {
            let (mut v, h) = con_el(version);
            v.aplicar(&Aviso::Baterias(vec![Bateria::propia(62, false), reloj(0)]));
            v.aplicar(&Aviso::Parlante(true, true));
            v.aplicar(&Aviso::Envio { enviando: true, fuente: String::new(), negada: None });
            v.fichas.get_mut(&h).unwrap().visto = None;
            assert!(v.cerrar_escucha(true), "hay que guardar cuándo se le vio");
            assert_eq!((v.conexion, v.mic, v.huella), (Conexion::Mudada, Mic::Apagado, Some(h)), "{version:?}");
            assert_eq!((v.nombre_de(&h), v.bateria, v.aparatos.len()), ("Pixel 8", None, 0));
            assert!(v.fichas[&h].visto.is_some() && !v.parlante && !v.oido && !v.suena());
            assert_eq!(v.llegada, Llegada::Cortado);
            // Y si cambia otra vez antes de que llegue, sigue igual.
            assert!(!v.cerrar_escucha(true));
            assert_eq!(v.conexion, Conexion::Mudada);
            // Al volver, todo empieza apagado.
            v.aplicar(&Aviso::Conectado(h, false));
            assert_eq!((v.conexion, v.mic, v.parlante), (Conexion::Conectado, Mic::Apagado, false));
        }
    }

    #[test]
    fn tambien_si_se_acababa_de_perder() {
        for perder in [|_| Aviso::SinNoticias, |h| Aviso::Desconectado(h, Corte::Otro)] {
            let (mut v, h) = con_el([0, 6, 4]);
            v.aplicar(&perder(h));
            assert!(v.la_busca_solo());
            v.fichas.get_mut(&h).unwrap().visto = None;
            // Se le vio antes, no ahora.
            assert!(!v.cerrar_escucha(true) && v.fichas[&h].visto.is_none());
            assert_eq!((v.conexion, v.huella), (Conexion::Mudada, Some(h)));
        }
    }

    #[test]
    fn si_nadie_la_busca_queda_como_siempre() {
        let espera = |mut v: Vista, cambio, que: &str| {
            assert!(!v.cerrar_escucha(cambio), "{que}");
            assert_eq!((v.conexion, v.mic), (Conexion::Esperando, Mic::Apagado), "{que}");
        };
        espera(con_el([0, 6, 3]).0, true, "uno de antes");
        let (mut v, _) = con_el([0, 6, 4]);
        v.aplicar(&Aviso::Equipo(None));
        espera(v, true, "0.4.0 o anterior");
        espera(Vista { con_nombre: false, ..con_el([0, 6, 4]).0 }, true, "sin nombre en la red");
        espera(Vista { con_nombre: true, ..Vista::default() }, true, "sin celular");
        espera(con_el([0, 6, 4]).0, false, "se cayó la escucha, con la misma dirección");
        let (mut v, h) = con_el([0, 6, 4]);
        v.aplicar(&Aviso::Desconectado(h, Corte::Adios));
        espera(v, true, "se había despedido");
    }

    /// La sesión vieja puede avisar su final cuando la escucha ya se cerró.
    #[test]
    fn lo_que_la_sesion_vieja_avisa_tarde_no_borra_que_cambio_de_direccion() {
        let (mut v, h) = con_el([0, 6, 4]);
        v.cerrar_escucha(true);
        for tarde in [Aviso::SinNoticias, Aviso::Desconectado(h, Corte::Otro), Aviso::Desconectado(h, Corte::Adios)] {
            v.aplicar(&tarde);
            assert_eq!((v.conexion, v.huella), (Conexion::Mudada, Some(h)));
        }
    }

    #[test]
    fn olvidarlo_mientras_la_busca_no_deja_nada() {
        let (mut v, h) = con_el([0, 6, 4]);
        v.cerrar_escucha(true);
        v.soltar_olvidado(Huella([9; 32]));
        assert_eq!((v.conexion, v.huella), (Conexion::Mudada, Some(h)), "se olvidó a otro");
        v.soltar_olvidado(h);
        assert_eq!((v.conexion, v.huella, v.la_busca_solo()), (Conexion::Esperando, None, false));
        v.cerrar_escucha(true);
        assert_eq!(v.conexion, Conexion::Esperando);
    }

    #[test]
    fn el_microfono_se_olvida_al_cambiar_de_sesion() {
        let h = huella();
        let mut v = Vista::default();
        let buds = Aviso::Microfono(Clase::Bluetooth, false, "Buds".into());
        // De un celular que no está no queda nada.
        v.aplicar(&buds);
        assert_eq!(v.usado, None);
        v.aplicar(&Aviso::Conectado(h, false));
        v.aplicar(&buds);
        assert_eq!(v.usado, Some((Clase::Bluetooth, false, "Buds".into())));
        v.aplicar(&Aviso::Desconectado(h, Corte::Adios));
        assert_eq!(v.usado, None);
        v.aplicar(&buds);
        v.aplicar(&Aviso::Conectado(h, false));
        assert_eq!(v.usado, None);
    }

    #[test]
    fn la_musica_del_celular_se_cuenta_segun_lo_que_dice() {
        let h = huella();
        let envio = |enviando, negada: Option<&str>| Aviso::Envio {
            enviando,
            fuente: "Spotify".into(),
            negada: negada.map(str::to_string),
        };
        let mut v = Vista::default();
        // De un celular que no está no queda nada.
        v.aplicar(&envio(true, None));
        assert_eq!(v.llegada, Llegada::Espera);
        v.aplicar(&Aviso::Conectado(h, false));
        // Sin haber enviado nunca, no hay nada que se corte.
        v.aplicar(&envio(false, None));
        assert_eq!((v.llegada.clone(), v.suena()), (Llegada::Espera, false));
        v.aplicar(&envio(true, None));
        assert_eq!((v.llegada.clone(), v.fuente_musica.as_str()), (Llegada::Suena, "Spotify"));
        assert!(v.suena(), "cerrar o actualizar lo cortaría");
        v.aplicar(&envio(true, Some("")));
        assert_eq!(v.llegada, Llegada::Negada(String::new()));
        v.aplicar(&envio(true, Some("Netflix")));
        assert_eq!(v.llegada, Llegada::Negada("Netflix".into()));
        assert!(v.suena());
        v.aplicar(&envio(false, None));
        assert_eq!((v.llegada.clone(), v.suena()), (Llegada::Cortado, false));
        v.aplicar(&envio(false, None));
        assert_eq!(v.llegada, Llegada::Cortado, "el latido lo repite");
        v.aplicar(&envio(true, None));
        v.aplicar(&Aviso::Desconectado(h, Corte::Otro));
        assert_eq!(v.llegada, Llegada::Cortado);
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert_eq!((v.llegada, v.fuente_musica.as_str()), (Llegada::Espera, ""));
    }

    #[test]
    fn la_bateria_es_la_de_la_conexion_de_ahora() {
        let h = huella();
        let falta = Some(Falta { minutos: 140, estimado: false });
        let dice = Aviso::Baterias(vec![reloj(0), Bateria { falta, ..Bateria::propia(62, true) }]);
        let todo = |v: &Vista| (v.bateria, v.falta, v.aparatos.clone());
        let nada = (None, None, Vec::new());
        let mut v = Vista::default();
        // La que llega de uno ya olvidado no cuenta.
        v.aplicar(&dice);
        assert_eq!(todo(&v), nada);
        v.aplicar(&Aviso::Conectado(h, false));
        v.aplicar(&dice);
        assert_eq!(todo(&v), (Some((62, true)), falta, vec![reloj(0)]));
        // Cada aviso trae la lista entera.
        v.aplicar(&Aviso::Baterias(vec![Bateria::propia(63, true)]));
        assert_eq!(todo(&v), (Some((63, true)), None, Vec::new()));
        v.aplicar(&Aviso::Baterias(Vec::new()));
        assert_eq!(todo(&v), nada);
        // Ni la de la sesión anterior ni la de la que se acaba.
        for fin in [Aviso::Conectado(h, false), Aviso::Desconectado(h, Corte::Otro)] {
            v.aplicar(&dice);
            v.aplicar(&fin);
            assert_eq!(todo(&v), nada);
            v.aplicar(&Aviso::Conectado(h, false));
        }
        v.aplicar(&dice);
        v.soltar_olvidado(h);
        assert_eq!(todo(&v), nada);
    }

    #[test]
    fn de_los_aparatos_caben_cuatro_y_lo_viejo_va_por_horas() {
        let mut v = Vista::default();
        v.aplicar(&Aviso::Conectado(huella(), false));
        v.aplicar(&Aviso::Baterias(vec![reloj(0), reloj(59), reloj(60), reloj(185), reloj(0)]));
        assert_eq!(v.aparatos.iter().map(|b| b.hace).collect::<Vec<_>>(), [0, 0, 60, 180]);
        // Pasa un minuto y la vista es la misma: no hay nada que dibujar.
        let antes = v.aparatos.clone();
        v.aplicar(&Aviso::Baterias(vec![reloj(1), reloj(58), reloj(61), reloj(186)]));
        assert_eq!(v.aparatos, antes);
    }

    #[test]
    fn un_emparejamiento_sin_guardar_se_ve_hasta_que_entra_otro() {
        let mut v = Vista { invitacion: Some(("qr".into(), Instant::now())), ..Vista::default() };
        v.aplicar(&Aviso::NoSeGuardo(enlace::Error::EnUso));
        assert_eq!(v.codigo_fallido, Some(FalloCodigo::Guardar));
        assert!(v.invitacion.is_none(), "el código gastado no vuelve");
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert_eq!(v.codigo_fallido, None);
    }

    fn quien(n: u32) -> Quiere {
        Quiere { n, nombre: "Pixel".into(), vence: Instant::now() + Duration::from_secs(60), quedan: 3 }
    }

    /// Con una pregunta puesta y con el aviso de otra, para ver qué se toca.
    fn con_todo() -> Vista {
        Vista { pregunta: Some(quien(1)), no_entro: Some(NoEntro::Tres), ..Vista::default() }
    }

    #[test]
    fn la_pregunta_y_sus_finales_cambian_solo_lo_suyo() {
        let mut v = Vista {
            invitacion: Some(("qr".into(), Instant::now())),
            no_entro: Some(NoEntro::Tiempo),
            ..Vista::default()
        };
        let q = quien(1);
        v.aplicar_pide(Pide::Pregunta(q.clone()));
        assert_eq!((v.pregunta.as_ref(), v.no_entro), (Some(&q), None));
        assert!(v.invitacion.is_none(), "el código ya se gastó");
        // Al acertar sigue a la vista hasta que llegue su sesión.
        v.aplicar_pide(Pide::Entro);
        assert_eq!(v.pregunta, Some(q.clone()));
        v.aplicar_pide(Pide::Acabo(NoEntro::SeFue));
        assert_eq!((v.pregunta.take(), v.no_entro), (None, Some(NoEntro::SeFue)));
        v.pregunta = Some(q);
        v.aplicar_pide(Pide::Nadie);
        assert_eq!((v.pregunta, v.no_entro), (None, Some(NoEntro::SeFue)));
    }

    #[test]
    fn el_que_acierta_es_recien_llegado_antes_o_despues_de_que_se_publique() {
        let h = huella();
        for antes in [true, false] {
            let mut v = con_todo();
            v.no_entro = None;
            if antes {
                v.aplicar_pide(Pide::Entro);
            }
            v.aplicar(&Aviso::Conectado(h, true));
            if !antes {
                v.aplicar_pide(Pide::Entro);
            }
            assert!(v.recien && v.pregunta.is_none() && v.no_entro.is_none(), "{antes}");
        }
        // Sin código ni pregunta a la vista, también.
        let mut v = Vista { no_entro: Some(NoEntro::Tres), ..Vista::default() };
        v.aplicar(&Aviso::Conectado(h, true));
        assert!(v.recien && v.no_entro.is_none());
    }

    #[test]
    fn uno_de_la_lista_que_vuelve_no_toca_la_pregunta_y_no_poder_guardar_si() {
        let mut v = con_todo();
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert!(v.pregunta.is_some() && v.no_entro.is_some() && !v.recien);
        v.aplicar(&Aviso::NoSeGuardo(enlace::Error::EnUso));
        assert!(v.pregunta.is_none() && v.no_entro.is_none());
        assert_eq!(v.codigo_fallido, Some(FalloCodigo::Guardar));
        let mut v = con_todo();
        v.cerrar_escucha(true);
        assert!(v.pregunta.is_none() && v.no_entro.is_none(), "la escucha se fue con ella");
    }

    #[test]
    fn otro_codigo_y_entendido_quitan_lo_del_anterior() {
        let invitacion = Some(("qr".into(), Instant::now()));
        let mut v = Vista { invitacion: invitacion.clone(), ..con_todo() };
        v.invitar_de_nuevo();
        assert!(v.pregunta.is_none() && v.no_entro.is_none() && v.invitacion.is_some());
        let mut v = Vista { invitacion, recien: true, codigo_fallido: Some(FalloCodigo::Crear), ..con_todo() };
        v.entendido();
        assert!(v.pregunta.is_none() && v.no_entro.is_none() && v.invitacion.is_none());
        assert!(!v.recien && v.codigo_fallido.is_none());
    }

    #[test]
    fn el_olvido_pendiente_espera_a_que_acabe_la_pregunta() {
        let h = huella();
        let mut v = Vista { sin_olvidar: vec![h], pregunta: Some(quien(1)), ..Vista::default() };
        assert!(v.por_olvidar().is_empty());
        (v.pregunta, v.invitacion) = (None, Some(("qr".into(), Instant::now())));
        assert!(v.por_olvidar().is_empty());
        v.invitacion = None;
        assert_eq!(v.por_olvidar(), [h]);
    }

    #[test]
    fn solo_valen_cuatro_cifras_justas() {
        assert_eq!(cifras("0421"), Some(*b"0421"));
        assert_eq!(cifras(" 48\t2 1\n"), Some(*b"4821"));
        for mala in ["", "482", "48213", "48a1", "-482", "٤٨", "４821"] {
            assert_eq!(cifras(mala), None, "{mala}");
        }
    }

    /// La escucha de verdad con celulares de verdad: cada final, y lo que queda a la
    /// vista.
    #[test]
    fn la_escucha_pregunta_por_quien_lee_el_codigo() {
        use enlace::invitacion::Invitacion;
        use enlace::sesion::{NoEntre, emparejar};
        use std::future::pending;

        async fn llega(e: &mut Escucha, compartido: &Compartido) {
            let cambia = tokio::time::timeout(Duration::from_secs(5), e.pide.changed());
            cambia.await.expect("no se publicó nada").unwrap();
            e.seguir_pide(compartido);
        }

        let carpeta = std::env::temp_dir().join(format!("rustwaves-numero-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        prioridad::entorno().unwrap().block_on(async {
            let compartido = Arc::new(Compartido::nuevo(Oyente { cambio: Box::new(|| {}), decir: Box::new(|_| {}) }));
            let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
            let ip = "127.0.0.3".parse().unwrap();
            let mut e = Escucha::abrir(&carpeta, ip, &mezcla, &compartido).unwrap();
            let ver = || cerrojo(&compartido.vista).clone();
            let codigo = |v: &Vista| v.invitacion.clone().map(|(texto, _)| texto);
            e.invitar(&compartido);

            // Un celular nuevo lee lo que hay a la vista y enseña su número.
            let lee = |texto: String| {
                let (dice, numero) = tokio::sync::oneshot::channel();
                let tarea = tokio::spawn(async move {
                    let (yo, i) = (Identidad::nueva().unwrap(), Invitacion::from_texto(&texto).unwrap());
                    let decir = move |cifras| dice.send(cifras).unwrap();
                    emparejar(&yo, &i, "Pixel 8", decir, pending()).await
                });
                (tarea, numero)
            };

            // «No es mi celular»: código nuevo, y por qué.
            let primero = codigo(&ver()).unwrap();
            let (tarea, numero) = lee(primero.clone());
            llega(&mut e, &compartido).await;
            numero.await.unwrap();
            let v = ver();
            let q = v.pregunta.clone().unwrap();
            assert!(q.nombre == "Pixel 8" && v.invitacion.is_none() && v.conocidos.is_empty());
            e.servidor.no_es_mio(q.n);
            llega(&mut e, &compartido).await;
            assert!(matches!(tarea.await.unwrap(), Err(NoEntre::Rechazado)));
            let v = ver();
            assert!(v.pregunta.is_none() && v.no_entro == Some(NoEntro::NoEsMio));
            let segundo = codigo(&v).unwrap();
            assert_ne!(segundo, primero);

            // Escondida justo cuando acaba: el final sin atender no crea otro código.
            let (tarea, numero) = lee(segundo);
            llega(&mut e, &compartido).await;
            numero.await.unwrap();
            e.servidor.no_es_mio(ver().pregunta.unwrap().n);
            e.cancelar(&compartido);
            assert!(!e.pide.has_changed().unwrap());
            assert!(tarea.await.unwrap().is_err());

            // El bueno: entra, y si su sesión no llegara, la pregunta se quita sola.
            e.invitar(&compartido);
            let (tarea, numero) = lee(codigo(&ver()).unwrap());
            llega(&mut e, &compartido).await;
            let n = ver().pregunta.unwrap().n;
            // Lo que ve la ventana no lleva el número: con un campo más, esto no compila.
            let numero = numero.await.unwrap();
            let Quiere { n: _, nombre, vence: _, quedan: _ } = ver().pregunta.unwrap();
            assert_eq!((nombre.as_str(), ver().invitacion.is_none()), ("Pixel 8", true));
            e.servidor.contestar(n, numero);
            llega(&mut e, &compartido).await;
            assert!(e.entro.is_some());
            let sesion = tarea.await.unwrap().expect("entró");
            sesion.recibir().await.unwrap();
            let v = ver();
            assert!(v.recien && v.pregunta.is_none() && v.no_entro.is_none() && v.conocidos.len() == 1);
            cerrojo(&compartido.vista).pregunta = Some(quien(n));
            let desde = e.entro.unwrap();
            e.quitar_entro(desde + LLEGA - Duration::from_millis(1), &compartido);
            assert!(ver().pregunta.is_some());
            e.quitar_entro(desde + LLEGA, &compartido);
            assert!(ver().pregunta.is_none() && e.entro.is_none());

            // Nadie: la lista se relee, por si acertó y se cayó justo después.
            cerrojo(&compartido.vista).conocidos.clear();
            e.invitar(&compartido);
            let (tarea, numero) = lee(codigo(&ver()).unwrap());
            llega(&mut e, &compartido).await;
            numero.await.unwrap();
            e.servidor.cancelar_invitacion();
            llega(&mut e, &compartido).await;
            let v = ver();
            assert!(v.pregunta.is_none() && v.no_entro.is_none() && v.conocidos.len() == 1);
            assert!(matches!(tarea.await.unwrap(), Err(NoEntre::Vencido)));
            e.cerrar().await;
        });
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn emparejar_de_nuevo_anula_el_olvido_pendiente_y_un_olvidado_no_se_ve() {
        let h = huella();
        let mut v = Vista { sin_olvidar: vec![h], ..Vista::default() };
        v.aplicar(&Aviso::Celular(Mic::Encendido, "tarde".into()));
        v.aplicar(&Aviso::Voz(Voz::default()));
        assert_eq!((v.conexion, v.fichas.len()), (Conexion::Esperando, 0));
        v.aplicar(&Aviso::Conectado(h, true));
        assert!(v.sin_olvidar.is_empty());
        v.aplicar(&Aviso::Celular(Mic::Apagado, "  ".into()));
        assert_eq!(v.nombre_de(&h), "Android");
    }

    #[test]
    fn cada_celular_tiene_sus_ajustes_y_un_desconocido_ninguno() {
        use enlace::voz::{VOLUMEN, Voz};

        let (conectado, otro) = (Huella([1; 32]), Huella([2; 32]));
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut v = Vista { conocidos: vec![conectado, otro], ..Vista::default() };
        v.aplicar(&Aviso::Conectado(conectado, true));
        assert!(v.fichas[&conectado].emparejado.is_some());
        let alto = Voz { volumen: 90, ..Voz::default() };
        // El del otro no toca lo que está sonando.
        assert!(ajustar(&mut v, &mezcla, otro, alto, VOLUMEN));
        assert_eq!((v.fichas[&otro].voz.volumen, mezcla.voz().volumen), (90, 50));
        assert!(ajustar(&mut v, &mezcla, conectado, alto, VOLUMEN));
        assert_eq!((v.fichas[&conectado].voz.volumen, mezcla.voz().volumen), (90, 90));
        assert!(!ajustar(&mut v, &mezcla, Huella([3; 32]), alto, VOLUMEN));
        assert_eq!(v.fichas.len(), 2);
    }

    #[test]
    fn el_permiso_es_de_cada_celular_y_emparejar_otra_vez_lo_quita() {
        let (uno, otro) = (Huella([1; 32]), Huella([2; 32]));
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut v = Vista { conocidos: vec![uno, otro], huella: Some(uno), ..Vista::default() };
        assert!(!mezcla.puede(&uno), "de fábrica, no");
        assert!(permitir(&mut v, &mezcla, uno, true));
        assert!(mezcla.puede(&uno) && !mezcla.puede(&otro));
        // El de uno que no está conectado se anota y no toca lo de ahora.
        assert!(permitir(&mut v, &mezcla, otro, true));
        assert!(v.fichas[&otro].controla && mezcla.puede(&uno) && !mezcla.puede(&otro));
        assert!(permitir(&mut v, &mezcla, uno, false));
        assert!(!mezcla.puede(&uno));
        assert!(!permitir(&mut v, &mezcla, Huella([3; 32]), true));
        assert_eq!(v.fichas.len(), 2);
        // Volver sin código lo conserva; con código, no.
        v.aplicar(&Aviso::Conectado(otro, false));
        assert!(v.fichas[&otro].controla);
        v.aplicar(&Aviso::Conectado(otro, true));
        assert!(!v.fichas[&otro].controla);
    }

    #[test]
    fn recibir_se_apaga_por_celular_y_la_primera_vez_se_anota_una_vez() {
        let (uno, ajeno) = (Huella([1; 32]), Huella([3; 32]));
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut v = Vista { conocidos: vec![uno], ..Vista::default() };
        v.aplicar(&Aviso::Conectado(uno, true));
        assert!(!v.fichas[&uno].no_recibe && !v.fichas[&uno].ya_recibio, "de fábrica se recibe");
        assert!(recibir(&mut v, &mezcla, uno, false));
        assert!(!recibir(&mut v, &mezcla, ajeno, false));
        assert!(v.fichas[&uno].no_recibe && !v.fichas.contains_key(&ajeno));
        // Emparejarse otra vez no lo enciende.
        v.aplicar(&Aviso::Conectado(uno, true));
        assert!(v.fichas[&uno].no_recibe);
        assert!(recibir(&mut v, &mezcla, uno, true) && !v.fichas[&uno].no_recibe);
        assert!(anotar_recibido(&mut v, uno) && !anotar_recibido(&mut v, uno));
        assert!(!anotar_recibido(&mut v, ajeno));
        assert!(v.fichas[&uno].ya_recibio);
    }

    #[test]
    fn el_ultimo_es_el_conectado_o_el_que_se_vio_mas_tarde() {
        let [uno, dos, tres] = [1, 2, 3].map(|n| Huella([n; 32]));
        let mut v = Vista { conocidos: vec![uno, dos, tres], ..Vista::default() };
        assert_eq!(Vista::default().ultimo(), None);
        let el = |mes, dia, hora| Some(Fecha { anio: 2026, mes, dia, hora, minuto: 5 });
        for (h, visto) in [(uno, el(12, 28, 23)), (dos, el(12, 29, 1)), (tres, None)] {
            v.fichas.entry(h).or_default().visto = visto;
        }
        assert_eq!(v.ultimo(), Some(dos));
        v.huella = Some(tres);
        assert_eq!(v.ultimo(), Some(tres), "el de ahora");
    }

    #[test]
    fn quitado_el_permiso_no_sale_nada_mas() {
        let (h, mezcla) = (Huella([1; 32]), Mezcla::nueva(Duration::ZERO));
        let mut salio = 0;
        mezcla.si_puede(&h, || salio += 1);
        mezcla.permitir(Some(h));
        mezcla.si_puede(&h, || salio += 1);
        mezcla.si_puede(&Huella([2; 32]), || salio += 1);
        mezcla.permitir(None);
        mezcla.si_puede(&h, || salio += 1);
        assert_eq!(salio, 1);
    }

    #[test]
    fn olvidar_sin_escucha_distingue_lo_hecho_de_lo_que_no() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-olvidar-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let (a, b) = (Huella([1; 32]), Huella([2; 32]));
        let mut c = confianza(&carpeta).unwrap();
        c.recordar(a).unwrap();
        c.recordar(b).unwrap();
        // Con la lista tomada por otro no se olvida nada.
        assert!(olvidar(None, &carpeta, &a).is_err());
        drop(c);
        // Si el disco no deja escribir, se dice.
        std::fs::create_dir(carpeta.join("confianza.tmp")).unwrap();
        let (quedan, guardado) = olvidar(None, &carpeta, &a).unwrap();
        assert!(quedan == [b] && guardado.is_err());
        assert_eq!(confianza(&carpeta).unwrap().lista(), [a, b]);
        std::fs::remove_dir(carpeta.join("confianza.tmp")).unwrap();
        assert!(olvidar(None, &carpeta, &a).unwrap().1.is_ok());
        assert_eq!(confianza(&carpeta).unwrap().lista(), [b]);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn al_cerrar_la_escucha_se_corta_al_celular() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-cerrar-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        prioridad::entorno().unwrap().block_on(async {
            let oyente = Oyente { cambio: Box::new(|| {}), decir: Box::new(|_| {}) };
            let compartido = Arc::new(Compartido::nuevo(oyente));
            let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
            let ip = "127.0.0.1".parse().unwrap();
            let escucha = Escucha::abrir(&carpeta, ip, &mezcla, &compartido).unwrap();
            let i = escucha.servidor.invitar().unwrap();
            let celular = Identidad::nueva().unwrap();
            let sesion = crate::emparejar_de_prueba::con(&escucha.servidor, &celular, &i).await.unwrap();
            // Ya atendida: llega lo primero que cuenta la PC.
            sesion.recibir().await.unwrap();
            // Enciende su micrófono: la salida de la voz se entera sin el reloj.
            for mic in [Mic::Apagado, Mic::Encendido] {
                let aviso = Mensaje::Celular { mic, pedido: None, nombre: "Prueba".into() };
                sesion.enviar(aviso.codificar().into()).unwrap();
            }
            let habla = tokio::time::timeout(Duration::from_secs(2), compartido.habla.notified());
            assert!(habla.await.is_ok(), "no se avisó de que habla");

            // Como al cambiar de red con el celular conectado.
            escucha.cerrar().await;
            let corte = async { while sesion.recibir().await.is_ok() {} };
            assert!(tokio::time::timeout(Duration::from_secs(2), corte).await.is_ok(), "la sesión sigue viva");
            // La lista quedó libre: se atiende enseguida en la dirección nueva.
            let otra = "127.0.0.2".parse().unwrap();
            Escucha::abrir(&carpeta, otra, &mezcla, &compartido).unwrap().cerrar().await;
        });
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn el_puerto_ocupado_se_dice_como_otra_copia_abierta() {
        let ocupado = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let fallo = std::net::UdpSocket::bind(ocupado.local_addr().unwrap()).unwrap_err();
        let dicho = sin_puerto(enlace::Error::Disco(fallo));
        assert_eq!(dicho.to_string(), "ya hay un RustWaves abierto");
        // Con este el programa abre igual.
        assert!(dicho.is::<PuertoOcupado>());
    }

    #[test]
    fn a_otra_copia_abierta_no_se_le_quita_el_puerto() {
        assert!(Cedido::de(Some(Ocupante::Otro)).is_none() && Cedido::de(None).is_none());
        let mut cedido = Cedido::de(Some(Ocupante::Copia(7))).expect("la otra copia");
        let luego = cedido.visto + Duration::from_secs(3600);
        assert!(cedido.vale(|p| p == 7, luego), "sigue abierta");
        // Al cerrarse se le espera un poco, por si se estaba actualizando.
        assert!(cedido.vale(|_| false, luego + VUELVE / 2));
        assert!(!cedido.vale(|_| false, luego + VUELVE));
    }

    #[test]
    fn la_pc_solo_se_calla_mientras_el_celular_la_oye() {
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut v = Vista { conexion: Conexion::Conectado, oido: true, ..Vista::default() };
        assert!(!toca_callar(&v, &mezcla), "de fábrica suena en los dos");
        mezcla.fijar_solo_celular(true);
        assert!(toca_callar(&v, &mezcla));
        mezcla.fijar_modo(Modo::Prueba);
        assert!(!toca_callar(&v, &mezcla));
        mezcla.fijar_modo(Modo::Vivo);
        v.conexion = Conexion::Perdida;
        assert!(!toca_callar(&v, &mezcla), "sin el celular, vuelve a sonar");
        (v.conexion, v.oido) = (Conexion::Conectado, false);
        assert!(!toca_callar(&v, &mezcla));
    }

    /// Mientras el celular mueve un volumen, el motor sigue: ni lo espera ni da
    /// por hecho lo que no hizo.
    #[test]
    fn el_motor_no_espera_a_quien_mueve_un_volumen() {
        struct Nada;
        impl Altavoces for Nada {
            fn por_defecto(&self) -> Option<silencio::Defecto> {
                None
            }
            fn mudo(&self, _id: &str) -> Option<bool> {
                None
            }
            fn poner_mudo(&self, _id: &str, _mudo: bool) -> bool {
                false
            }
        }
        let oyente = Oyente { cambio: Box::new(|| {}), decir: Box::new(|_| {}) };
        let compartido = Compartido::nuevo(oyente);
        let mezcla = Mezcla::nueva(Duration::ZERO);
        // No existe: ni hay nada que devolver ni se anota nada.
        let carpeta = std::env::temp_dir().join(format!("rustwaves-motor-{}", std::process::id()));
        let mut por_app = PorApp::nuevo(Sesiones::default(), &carpeta);
        let mut silencio = Silencio::nuevo(Nada, &carpeta);

        let moviendo = cerrojo(&mezcla.volumenes);
        assert!(!mirar_apps(&mut por_app, &mezcla, &compartido), "quedó por mirar");
        seguir_silencio(&mut silencio, &mezcla, true);
        assert!(!mezcla.callada());
        drop(moviendo);
        assert!(mirar_apps(&mut por_app, &mezcla, &compartido));
        seguir_silencio(&mut silencio, &mezcla, true);
        assert!(mezcla.callada());
    }

    #[test]
    fn el_volumen_se_anota_lo_mueva_quien_lo_mueva() {
        let oyente = Oyente { cambio: Box::new(|| {}), decir: Box::new(|_| {}) };
        let compartido = Compartido::nuevo(oyente);
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut ajustes = musica::Ajustes::default();
        assert!(!anotar_volumen(&mezcla, &mut ajustes, &compartido), "sin cambios no se toca el disco");
        prioridad::entorno().unwrap().block_on(async {
            // Dos seguidos, como con la tecla mantenida: queda el último.
            mezcla.fijar_volumen_musica(85);
            mezcla.fijar_volumen_musica(90);
            let aviso = tokio::time::timeout(Duration::from_secs(1), mezcla.volumen_movido.notified());
            assert!(aviso.await.is_ok(), "el motor no se entera");
        });
        assert!(anotar_volumen(&mezcla, &mut ajustes, &compartido), "hay que guardarlo");
        assert_eq!((ajustes.volumen, cerrojo(&compartido.vista).volumen_musica), (90, 90));
        assert!(!anotar_volumen(&mezcla, &mut ajustes, &compartido));
    }

    #[test]
    fn la_ventana_se_repinta_solo_si_cambio_lo_del_celular() {
        use crate::manejada::Turno;
        use enlace::control::{Caso, Control, Medio};
        use enlace::estado::CAP_MI_MUSICA;
        use std::sync::atomic::AtomicUsize;

        let veces = Arc::new(AtomicUsize::new(0));
        let suyas = veces.clone();
        let cambio = Box::new(move || {
            suyas.fetch_add(1, Ordering::Relaxed);
        });
        let oyente = Oyente { cambio, decir: Box::new(|_| {}) };
        let compartido = Compartido::nuevo(oyente);
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let mirar = || {
            seguir_manejada(&mezcla, &compartido);
            (veces.load(Ordering::Relaxed), cerrojo(&compartido.vista).manejada)
        };
        let turno = Turno::nuevo(mezcla.clone());
        assert_eq!(mirar(), (0, Manejada::Nada));
        turno.equipo(Some(Equipo { version: Version::ESTA, capacidades: CAP_MI_MUSICA, android: 0 }));
        turno.oir(&Control::Permiso { puede: true, visto: 0, caso: Caso::Espera });
        assert_eq!(mirar(), (0, Manejada::Nada));
        // El celular lo repite cada segundo, y la canción avanza.
        for va in [0, 1_000, 2_000] {
            turno.oir(&Control::Medio(Some(Medio { suena: true, va, ..Medio::default() })));
            let (veces, manejada) = mirar();
            assert!(veces == 1 && matches!(manejada, Manejada::Hay(m) if m.suena), "{veces}, {manejada:?}");
        }
        // Tampoco cuenta que avance una con título y duración; otra canción o un
        // salto, sí.
        for (titulo, va, espera) in [("Una", 5_000, 2), ("Una", 5_100, 2), ("Otra", 5_200, 3), ("Otra", 60_000, 4)] {
            let (titulo, dura) = (titulo.to_string(), 200_000);
            turno.oir(&Control::Medio(Some(Medio { suena: true, va, dura, titulo, ..Medio::default() })));
            assert_eq!(mirar().0, espera, "{va}");
        }
        assert_eq!(cerrojo(&compartido.vista).cancion.as_ref().map(|c| c.titulo.as_str()), Some("Otra"));
        drop(turno);
        assert_eq!(mirar(), (5, Manejada::Nada));
        assert!(cerrojo(&compartido.vista).cancion.is_none());
    }

    #[test]
    fn la_salida_se_reabre_solo_si_el_microfono_cambio() {
        // Recién puesto: la que hubiera abierta ya no es la suya.
        assert!(toca_reabrir(Some((true, true)), true, false));
        assert!(toca_reabrir(Some((true, true)), true, true));
        // Se abrió sin él, o ya no está y la ventana aún dice que sí.
        assert!(toca_reabrir(Some((true, false)), false, false));
        assert!(toca_reabrir(Some((false, false)), true, false));
        // Como estaba, sin saber nada o con una salida elegida: no se corta.
        assert!(!toca_reabrir(Some((true, false)), true, false));
        assert!(!toca_reabrir(Some((false, false)), false, false));
        assert!(!toca_reabrir(Some((false, false)), true, true));
        assert!(!toca_reabrir(None, false, false));
    }

    #[test]
    fn la_salida_de_la_voz_hace_falta_con_el_microfono_encendido_o_en_prueba() {
        let con = |conexion, mic| Vista { conexion, mic, ..Vista::default() };
        let hablando = con(Conexion::Conectado, Mic::Encendido);
        // En silencio también: se quita de un toque.
        assert!(hace_falta(&hablando, Modo::Vivo) && hace_falta(&hablando, Modo::Silenciado));
        assert!(hace_falta(&Vista::default(), Modo::Prueba), "la prueba, aun sin celular");
        for sobra in [
            Vista::default(),
            con(Conexion::Conectado, Mic::Apagado),
            con(Conexion::Conectado, Mic::Llamada),
            con(Conexion::Perdida, Mic::Encendido),
        ] {
            assert!(!hace_falta(&sobra, Modo::Vivo), "{:?} {:?}", sobra.conexion, sobra.mic);
        }
    }

    #[test]
    fn la_salida_de_la_voz_se_abre_ya_y_se_suelta_a_los_cinco_segundos() {
        let poco = SOBRA - Duration::from_millis(1);
        assert_eq!(toca_salida(true, Duration::ZERO, false), Some(true));
        assert_eq!(toca_salida(true, Duration::ZERO, true), None);
        assert_eq!(toca_salida(false, poco, true), None, "un corte breve no la cierra");
        assert_eq!(toca_salida(false, SOBRA, true), Some(false));
        // Ni se abre ni se reintenta sin falta.
        assert_eq!((toca_salida(false, poco, false), toca_salida(false, SOBRA, false)), (None, None));
    }

    #[test]
    fn sin_hacer_falta_se_suelta_y_no_se_dice_que_no_hay_salida() {
        let compartido = Compartido::nuevo(Oyente { cambio: Box::new(|| {}), decir: Box::new(|_| {}) });
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        // Un nombre que no tiene ninguna: así no se abre nada de verdad.
        let nombre = Some("ninguna salida se llama así".to_string());
        let inicio = Instant::now();
        let mut voz = SalidaVoz { abierta: Some(Salida::Muda), ..SalidaVoz::default() };
        let mut seguir = |segundos, mic| {
            {
                let mut vista = cerrojo(&compartido.vista);
                (vista.conexion, vista.mic) = (Conexion::Conectado, mic);
            }
            voz.seguir(true, inicio + Duration::from_secs(segundos), &mezcla, &nombre, &compartido);
            (voz.abierta.is_some(), cerrojo(&compartido.vista).sin_salida)
        };
        assert_eq!(seguir(0, Mic::Apagado), (true, false));
        assert_eq!(seguir(4, Mic::Apagado), (true, false));
        // Vuelve a hablar: la cuenta empieza otra vez.
        assert_eq!(seguir(5, Mic::Encendido), (true, false));
        assert_eq!(seguir(6, Mic::Apagado), (true, false));
        assert_eq!(seguir(10, Mic::Apagado), (true, false));
        assert_eq!(seguir(11, Mic::Apagado), (false, false), "si no hace falta, no se echa de menos");
        assert_eq!(seguir(12, Mic::Encendido), (false, true), "hacía falta y no abrió");
        assert_eq!(seguir(13, Mic::Apagado), (false, false));
        // Se perdió el aviso de que se encendió: basta con que llegue su voz.
        mezcla.meter_voz(audio::trama::Trama { seq: 1, carga: Vec::new() });
        assert_eq!(seguir(14, Mic::Apagado), (false, true));
        // La que no se suelta nunca, como en Linux.
        let mut voz = SalidaVoz { abierta: Some(Salida::Muda), siempre: true, ..SalidaVoz::default() };
        for segundos in [0, 60] {
            voz.seguir(true, inicio + Duration::from_secs(segundos), &mezcla, &nombre, &compartido);
            assert!(voz.abierta.is_some());
        }
    }

    #[test]
    fn el_cable_que_falta_se_busca_cada_cinco_vueltas() {
        let vueltas = |elegida, modo, en_el_cable, en_windows| {
            (0..5).filter(|v| toca_buscar_cable(*v, elegida, modo, en_el_cable, en_windows)).count()
        };
        // Con la voz en los altavoces o con la salida cerrada.
        assert_eq!(vueltas(false, Modo::Vivo, false, true), 1);
        assert_eq!(vueltas(false, Modo::Vivo, true, true), 0, "ya suena en él");
        assert_eq!(vueltas(true, Modo::Vivo, false, true), 0, "la salida la eligió la persona");
        assert_eq!(vueltas(false, Modo::Prueba, false, true), 0, "la prueba suena en los altavoces");
        assert_eq!(vueltas(false, Modo::Vivo, false, false), 0, "en Linux lo ve la revisión");
    }

    #[test]
    fn en_linux_las_salidas_se_miran_en_cada_vuelta_mientras_suena() {
        assert!((0..5).all(|vuelta| toca_mirar(vuelta, true, true)));
        for (abierta, en_linux) in [(true, false), (false, true), (false, false)] {
            let miradas = (0..5).filter(|vuelta| toca_mirar(*vuelta, abierta, en_linux));
            assert_eq!(miradas.count(), 1, "abierta {abierta}, Linux {en_linux}");
        }
    }

    #[test]
    fn la_senal_baja_con_los_fallos() {
        assert_eq!(calidad(100, 0), 3);
        assert_eq!(calidad(98, 2), 2);
        assert_eq!(calidad(90, 10), 1);
        assert_eq!(calidad(0, 100), 1);
        // Con el micrófono encendido, que no suene nada no es buena señal.
        assert_eq!(calidad(0, 0), 1);
    }
}
