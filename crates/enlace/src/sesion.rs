//! La conexión cifrada: la PC escucha, el celular conecta y viajan datagramas.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use bytes::Bytes;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{
    ClientConfig, Connection, ConnectionError, Endpoint, SendStream, ServerConfig, TransportConfig,
    TransportErrorCode, VarInt,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

use crate::Error;
use crate::confianza::Confianza;
use crate::identidad::{Huella, Identidad};
use crate::invitacion::{Invitacion, Pendiente, resumir};
use crate::protocolo::{ACEPTADO, MAX_SALUDO, RECHAZADO, Saludo, codificar, leer};
use crate::red::es_local;
use crate::tls::{CualquierEquipo, SoloEstaPc, proveedor};
use crate::ventana::{Freno, TOPE, Ventanas};

mod caratula;
mod entrega;
mod numero;

pub use caratula::MAX_CARATULA;
pub use numero::{INTENTOS, NoEntre, NoEntro, PLAZO_NUMERO, Pide, Quiere, emparejar};
use numero::{EnEspera, Paso, Pregunta, negar};

/// Lo que se ofrece al abrir la conexión; vale la primera que tengan los dos. Con la
/// 2 se empareja con número. Le sirve al celular, para saber si la PC lo sabe pedir:
/// ella no se fía de lo acordado, sino de lo que trae el saludo.
const ALPN: [&[u8]; 2] = [b"rustwaves/2", b"rustwaves/1"];
const NOMBRE: &str = "rustwaves";
/// Plazos para el apretón de manos y, después, para el saludo.
const PLAZO_TLS: Duration = Duration::from_secs(2);
const PLAZO_SALUDO: Duration = Duration::from_secs(3);
const PLAZO_CONECTAR: Duration = Duration::from_secs(10);
/// Pausa antes de reintentar cuando la PC está ocupada.
const REINTENTO: Duration = Duration::from_millis(200);
/// Conexiones sin autorizar que se atienden a la vez, en total y por dirección.
const PENDIENTES: usize = 4;
const PENDIENTES_POR_IP: usize = 2;
/// Datagramas que caben, como mucho, en la cola de recepción.
const MAX_EN_COLA: usize = 64 * 1024;
/// Tope de ritmo por sesión; la voz y la música suman unos 200 por segundo.
const MAX_POR_SEGUNDO: f64 = 400.0;
/// Lo que el wifi retuvo llega de golpe y no es exceso: caben los 10 s de sonido
/// que aguanta una sesión callada.
const MAX_DE_GOLPE: f64 = 2000.0;
/// Lo que pueden llevar de camino los canales mientras no hay un archivo: caben
/// varias carátulas.
const POR_CANALES: u64 = 1024 * 1024;
/// El primer byte de una trama de voz y el de una de música (`audio`).
const SONIDO: [u8; 2] = [1, 3];
/// Sin una trama este tiempo, ya no hay sonido que cuidar.
const SIN_SONIDO: Duration = Duration::from_secs(1);

/// El motivo que escribe la otra parte no pasa a nuestros mensajes.
fn perdida(e: ConnectionError) -> Error {
    fallo(match e {
        ConnectionError::TimedOut => "la otra parte dejó de responder",
        ConnectionError::LocallyClosed => "la conexión ya estaba cerrada",
        ConnectionError::ApplicationClosed(_) | ConnectionError::ConnectionClosed(_) => {
            "la otra parte cerró la conexión"
        }
        _ => "se perdió la conexión",
    })
}

fn fallo(e: impl std::fmt::Display) -> Error {
    Error::Conexion(e.to_string())
}

/// `caratulas`: cuántas puede mandarnos a la vez la otra parte.
fn transporte(caratulas: u32) -> Arc<TransportConfig> {
    let mut t = TransportConfig::default();
    t.max_concurrent_bidi_streams(VarInt::from_u32(1));
    t.max_concurrent_uni_streams(VarInt::from_u32(caratulas));
    // Es también lo más que ocupa aquí quien mande algo antes de tiempo.
    t.stream_receive_window(VarInt::from_u32(TOPE as u32));
    t.send_window(POR_CANALES);
    t.datagram_receive_buffer_size(Some(64 * 1024));
    // Con la red atascada se tira lo más viejo: el sonido atrasado no sirve, y
    // con el megabyte de fábrica la música quedaría un minuto por detrás.
    t.datagram_send_buffer_size(8 * 1024);
    t.congestion_controller_factory(Arc::new(Ventanas));
    t.keep_alive_interval(Some(Duration::from_secs(2)));
    t.max_idle_timeout(Some(VarInt::from_u32(10_000).into()));
    Arc::new(t)
}

fn config_servidor(identidad: &Identidad) -> Result<ServerConfig, Error> {
    let mut tls = rustls::ServerConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(fallo)?
        .with_client_cert_verifier(Arc::new(CualquierEquipo))
        .with_single_cert(
            vec![identidad.certificado.clone()],
            PrivateKeyDer::Pkcs8(identidad.clave.clone_key()),
        )
        .map_err(fallo)?;
    tls.alpn_protocols = ALPN.map(<[u8]>::to_vec).to_vec();
    let mut config = ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls).map_err(fallo)?));
    config.transport_config(transporte(0));
    // La dirección se revisó al entrar: una sesión no puede mudarse después.
    config.migration(false);
    config.max_incoming(16);
    config.incoming_buffer_size_total(1024 * 1024);
    Ok(config)
}

/// Configuración del lado que conecta: solo acepta a la PC con `huella_pc`.
pub fn configuracion_cliente(identidad: &Identidad, huella_pc: Huella) -> Result<ClientConfig, Error> {
    let mut tls = rustls::ClientConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(fallo)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SoloEstaPc(huella_pc)))
        .with_client_auth_cert(
            vec![identidad.certificado.clone()],
            PrivateKeyDer::Pkcs8(identidad.clave.clone_key()),
        )
        .map_err(fallo)?;
    tls.alpn_protocols = ALPN.map(<[u8]>::to_vec).to_vec();
    let mut config = ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).map_err(fallo)?));
    config.transport_config(transporte(1));
    Ok(config)
}

/// Códigos de cierre. El 0 es una despedida corriente; los demás le dicen al
/// celular qué hacer.
const CIERRE_OLVIDADO: u32 = 1;
const CIERRE_REEMPLAZADO: u32 = 2;
const CIERRE_SALIO: u32 = 3;

/// Por qué terminó una sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corte {
    /// Otro celular tomó el lugar.
    Reemplazado,
    /// La PC dejó de confiar en este.
    Olvidado,
    /// La persona cerró el programa de la PC.
    Salio,
    /// La otra parte se despidió (la app se cerró o la PC reabre la red).
    Adios,
    /// La red dejó de responder.
    Otro,
}

/// Cuántos datagramas se admiten todavía; el permiso se junta con el tiempo.
struct Ritmo {
    permiso: f64,
    visto: Instant,
}

impl Ritmo {
    fn nuevo(ahora: Instant) -> Ritmo {
        Ritmo { permiso: MAX_POR_SEGUNDO, visto: ahora }
    }

    fn admite(&mut self, ahora: Instant) -> bool {
        let pasado = ahora.saturating_duration_since(self.visto).as_secs_f64();
        self.visto = ahora;
        self.permiso = (self.permiso + pasado * MAX_POR_SEGUNDO).min(MAX_DE_GOLPE);
        let admite = self.permiso >= 1.0;
        if admite {
            self.permiso -= 1.0;
        }
        admite
    }
}

/// Una conexión autorizada.
pub struct Sesion {
    conexion: Connection,
    par: Huella,
    por_codigo: bool,
    ritmo: Mutex<Ritmo>,
    abierta: Instant,
    /// Cuándo pasó la última trama de sonido, en milisegundos desde `abierta`
    /// y sumando uno; 0, ninguna.
    sonido: AtomicU64,
}

impl Sesion {
    fn nueva(conexion: Connection, par: Huella) -> Sesion {
        let ahora = Instant::now();
        let ritmo = Mutex::new(Ritmo::nuevo(ahora));
        Sesion { conexion, par, por_codigo: false, ritmo, abierta: ahora, sonido: AtomicU64::new(0) }
    }

    fn en_ms(&self) -> u64 {
        self.abierta.elapsed().as_millis() as u64 + 1
    }

    fn anotar_sonido(&self, datos: &[u8]) {
        if datos.first().is_some_and(|b| SONIDO.contains(b)) {
            self.sonido.store(self.en_ms(), Relaxed);
        }
    }

    /// Si pasó voz o música hace menos de un segundo, en cualquier sentido.
    pub fn hay_sonido(&self) -> bool {
        let ultima = self.sonido.load(Relaxed);
        ultima != 0 && self.en_ms().saturating_sub(ultima) < SIN_SONIDO.as_millis() as u64
    }

    /// Lo tiene quien manda un archivo, mientras lo manda.
    pub(crate) fn con_archivo(&self) -> Frenado<'_> {
        let freno = Freno::de(self.conexion.congestion_state());
        if let Some(freno) = &freno {
            freno.empezar();
        }
        let frenado = Frenado { sesion: self, freno };
        frenado.ajustar();
        frenado
    }

    /// En la PC: el equipo acaba de entrar canjeando una invitación.
    pub fn por_codigo(&self) -> bool {
        self.por_codigo
    }

    pub fn enviar(&self, datos: Bytes) -> Result<(), Error> {
        self.anotar_sonido(&datos);
        self.conexion.send_datagram(datos).map_err(fallo)
    }

    /// Cuántos bytes caben en la cola de envío sin tirar nada.
    pub fn espacio(&self) -> usize {
        self.conexion.datagram_send_buffer_space()
    }

    /// Lo que pase del tope de ritmo se tira.
    pub async fn recibir(&self) -> Result<Bytes, Error> {
        loop {
            let datos = self.conexion.read_datagram().await.map_err(perdida)?;
            // quinn entrega lo que quedó en cola aunque ya esté cerrada; aquí no.
            if let Some(motivo) = self.conexion.close_reason() {
                return Err(perdida(motivo));
            }
            if cerrojo(&self.ritmo).admite(Instant::now()) {
                self.anotar_sonido(&datos);
                return Ok(datos);
            }
        }
    }

    /// Huella del equipo del otro lado.
    pub fn par(&self) -> Huella {
        self.par
    }

    pub fn cerrar(&self) {
        self.conexion.close(VarInt::from_u32(0), b"adios");
    }

    /// Cierra avisando que otro equipo tomó el lugar.
    pub fn reemplazar(&self) {
        self.conexion.close(VarInt::from_u32(CIERRE_REEMPLAZADO), b"reemplazado");
    }

    /// `None` mientras la sesión sigue abierta.
    pub fn corte(&self) -> Option<Corte> {
        Some(match self.conexion.close_reason()? {
            ConnectionError::ApplicationClosed(c) => match u64::from(c.error_code) as u32 {
                CIERRE_OLVIDADO => Corte::Olvidado,
                CIERRE_REEMPLAZADO => Corte::Reemplazado,
                CIERRE_SALIO => Corte::Salio,
                _ => Corte::Adios,
            },
            _ => Corte::Otro,
        })
    }
}

impl Drop for Sesion {
    fn drop(&mut self) {
        self.cerrar();
    }
}

/// Un archivo en marcha: el sonido va primero. Al soltarse todo queda como antes.
pub(crate) struct Frenado<'a> {
    sesion: &'a Sesion,
    freno: Option<Arc<Freno>>,
}

impl Frenado<'_> {
    /// Antes de cada trozo. `true` si hay sonido, y por eso va más lento.
    pub(crate) fn ajustar(&self) -> bool {
        let hay = self.sesion.hay_sonido();
        if let Some(freno) = &self.freno {
            freno.hay_sonido(hay);
            // También con la red callada: si no, al volver el wifi saldría de
            // golpe todo lo escrito, por delante de la voz.
            self.sesion.conexion.set_send_window(freno.extra());
        }
        hay
    }
}

impl Drop for Frenado<'_> {
    fn drop(&mut self) {
        if let Some(freno) = &self.freno {
            freno.acabar();
        }
        self.sesion.conexion.set_send_window(POR_CANALES);
    }
}

/// Lo que la PC recuerda entre conexiones, bajo un solo cerrojo para que
/// autorizar y olvidar no se crucen.
struct Estado {
    confianza: Confianza,
    pendiente: Option<Pendiente>,
    /// El celular nuevo por el que se está preguntando.
    pregunta: Option<Pregunta>,
    /// El número de la última pregunta.
    ultima: u32,
    /// Lo que hay para contestarla.
    plazo: Duration,
    /// Se publica siempre con el cerrojo tomado, para que salga en orden.
    pide: watch::Sender<Pide>,
    abiertas: Vec<(Huella, Connection)>,
}

impl Estado {
    fn nuevo(confianza: Confianza) -> Estado {
        Estado {
            confianza,
            pendiente: None,
            pregunta: None,
            ultima: 0,
            plazo: PLAZO_NUMERO,
            pide: watch::Sender::default(),
            abiertas: Vec::new(),
        }
    }

    fn autorizar(&mut self, saludo: Saludo, par: Huella, conexion: &Connection) -> Result<Paso, Error> {
        let paso = match saludo {
            Saludo::Conocido if self.confianza.contiene(&par) => Paso::Entra,
            Saludo::Conocido => Paso::No(RECHAZADO),
            Saludo::Emparejar { codigo, nombre } => self.emparejar(&codigo, nombre, par, conexion)?,
        };
        if matches!(paso, Paso::Entra) {
            self.abrir(par, conexion.clone());
        }
        Ok(paso)
    }

    /// Desde aquí `olvidar` sabe qué cortar.
    fn abrir(&mut self, par: Huella, conexion: Connection) {
        self.abiertas.retain(|(_, c)| c.close_reason().is_none());
        self.abiertas.push((par, conexion));
    }
}

fn cerrojo<T>(dato: &Mutex<T>) -> MutexGuard<'_, T> {
    // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
    dato.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Servidor {
    punto: Endpoint,
    huella: Huella,
    direccion: SocketAddr,
    estado: Arc<Mutex<Estado>>,
    listas: tokio::sync::Mutex<mpsc::Receiver<Result<Sesion, Error>>>,
}

impl Servidor {
    /// Escucha en `direccion`, que debe ser de la red local (no `0.0.0.0`).
    /// Necesita un entorno de ejecución de tokio en marcha.
    pub fn abrir(identidad: Identidad, confianza: Confianza, direccion: SocketAddr) -> Result<Servidor, Error> {
        if !es_local(direccion.ip()) {
            return Err(Error::Formato("la dirección no es de la red local"));
        }
        let punto = Endpoint::server(config_servidor(&identidad)?, direccion)?;
        let direccion = punto.local_addr()?;
        let estado = Arc::new(Mutex::new(Estado::nuevo(confianza)));
        let (entrega, listas) = mpsc::channel(PENDIENTES);
        tokio::spawn(escuchar(punto.clone(), estado.clone(), entrega));
        Ok(Servidor {
            punto,
            huella: identidad.huella(),
            direccion,
            estado,
            listas: tokio::sync::Mutex::new(listas),
        })
    }

    pub fn direccion(&self) -> SocketAddr {
        self.direccion
    }

    /// Los equipos emparejados.
    pub fn conocidos(&self) -> Vec<Huella> {
        cerrojo(&self.estado).confianza.lista()
    }

    /// Crea una invitación nueva; anula la anterior y a quien la hubiera leído.
    pub fn invitar(&self) -> Result<Invitacion, Error> {
        let (pendiente, codigo) = Pendiente::nueva(Instant::now())?;
        let mut estado = cerrojo(&self.estado);
        estado.anular();
        estado.pendiente = Some(pendiente);
        Ok(Invitacion { direccion: self.direccion, huella: self.huella, codigo })
    }

    /// Anula la invitación que estuviera esperando, por ejemplo al cerrar el QR, y a
    /// quien la hubiera leído.
    pub fn cancelar_invitacion(&self) {
        cerrojo(&self.estado).anular();
    }

    /// Espera la siguiente sesión autorizada. Devuelve un error de disco si un
    /// emparejamiento válido no se pudo guardar.
    pub async fn aceptar(&self) -> Result<Sesion, Error> {
        self.listas.lock().await.recv().await.ok_or_else(|| fallo("el servidor se cerró"))?
    }

    /// Corta las sesiones avisando que el programa se cierra, para que el
    /// celular apague el micrófono. Después ya no admite a nadie: un celular
    /// que volviera antes de salir se quedaría sin saber por qué se cortó.
    pub fn despedir(&self) {
        let mut estado = cerrojo(&self.estado);
        self.punto.close(VarInt::from_u32(CIERRE_SALIO), b"salio");
        estado.anular();
    }

    /// Corta las sesiones y suelta la lista de confianza, aunque alguien
    /// retenga todavía el servidor.
    pub fn cerrar(&self) {
        let mut estado = cerrojo(&self.estado);
        self.punto.close(VarInt::from_u32(0), b"cerrado");
        estado.anular();
        estado.confianza.soltar();
    }

    /// Deja de confiar en un equipo, corta sus sesiones y anula la invitación.
    pub fn olvidar(&self, huella: &Huella) -> Result<(), Error> {
        let mut estado = cerrojo(&self.estado);
        estado.anular();
        // Se corta primero: un fallo de disco no puede dejar la sesión viva.
        estado.abiertas.retain(|(h, conexion)| {
            if h == huella {
                conexion.close(VarInt::from_u32(CIERRE_OLVIDADO), b"olvidado");
            }
            h != huella
        });
        estado.confianza.olvidar(huella)
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.cerrar();
    }
}

/// Si queda cupo para una conexión sin autorizar más desde `ip`.
fn hay_cupo(pendientes: &[IpAddr], ip: IpAddr) -> bool {
    pendientes.len() < PENDIENTES && pendientes.iter().filter(|p| **p == ip).count() < PENDIENTES_POR_IP
}

async fn escuchar(
    punto: Endpoint,
    estado: Arc<Mutex<Estado>>,
    entrega: mpsc::Sender<Result<Sesion, Error>>,
) {
    let pendientes: Arc<Mutex<Vec<IpAddr>>> = Arc::default();
    while let Some(entrante) = punto.accept().await {
        let ip = entrante.remote_address().ip();
        if !es_local(ip) {
            entrante.ignore();
            continue;
        }
        // Antes de gastar un cupo, quien llama demuestra que recibe en esa dirección.
        if !entrante.remote_address_validated() {
            // Solo falla si ya estaba validada, y no lo está.
            let _ = entrante.retry();
            continue;
        }
        {
            let mut lista = cerrojo(&pendientes);
            if !hay_cupo(&lista, ip) {
                // Sin fila: el que conecta vuelve a intentar.
                entrante.refuse();
                continue;
            }
            lista.push(ip);
        }
        let (pendientes, estado, entrega) = (pendientes.clone(), estado.clone(), entrega.clone());
        tokio::spawn(async move {
            let sesion = atender(entrante, &estado).await;
            {
                let mut lista = cerrojo(&pendientes);
                if let Some(i) = lista.iter().position(|p| *p == ip) {
                    lista.swap_remove(i);
                }
            }
            // Quien espera a que escriban su número ya no ocupa un cupo.
            let (sesion, preguntada) = match sesion {
                Ok(Atendida::Entra(sesion)) => (Ok(sesion), None),
                Ok(Atendida::Espera(espera)) => {
                    let n = espera.n();
                    (espera.esperar().await, Some(n))
                }
                Err(e) => (Err(e), None),
            };
            // Si nadie recoge las sesiones, la nueva se suelta (y se cierra).
            let llego = matches!(sesion, Ok(_) | Err(Error::Disco(_))) && entrega.try_send(sesion).is_ok();
            if let Some(n) = preguntada.filter(|_| !llego) {
                cerrojo(&estado).no_llego(n);
            }
        });
    }
}

/// Una conexión entrante que ya saludó.
enum Atendida {
    Entra(Sesion),
    /// La PC tiene que escribir su número.
    Espera(EnEspera),
}

/// Apretón de manos, saludo y autorización de una conexión entrante.
/// Si falla o vence un plazo, soltar la conexión la cierra.
async fn atender(entrante: quinn::Incoming, estado: &Arc<Mutex<Estado>>) -> Result<Atendida, Error> {
    let conexion = timeout(PLAZO_TLS, entrante)
        .await
        .map_err(|_| Error::Rechazado)?
        .map_err(fallo)?;
    timeout(PLAZO_SALUDO, saludar(conexion, estado))
        .await
        .map_err(|_| Error::Rechazado)?
}

async fn saludar(conexion: Connection, estado: &Arc<Mutex<Estado>>) -> Result<Atendida, Error> {
    let par = conexion
        .peer_identity()
        .and_then(|i| i.downcast::<Vec<CertificateDer<'static>>>().ok())
        .and_then(|c| c.first().map(|c| Huella::de(c)))
        .ok_or(Error::Rechazado)?;
    let (mut envio, mut recibo) = conexion.accept_bi().await.map_err(perdida)?;
    let saludo = leer(&recibo.read_to_end(MAX_SALUDO).await.map_err(fallo)?)?;
    let por_codigo = matches!(saludo, Saludo::Emparejar { .. });
    let paso = cerrojo(estado).autorizar(saludo, par, &conexion)?;
    match paso {
        Paso::Entra => {}
        Paso::No(motivo) => {
            negar(&mut envio, motivo).await?;
            return Err(Error::Rechazado);
        }
        // Lo primero que hace es mandar el número: aquí no se espera nada más.
        Paso::Pregunta(espera) => {
            return Ok(Atendida::Espera(EnEspera::nueva(espera, par, conexion, envio, estado.clone())));
        }
    }
    // Desde aquí, si algo falla, al soltar la sesión la conexión se cierra.
    let mut sesion = Sesion::nueva(conexion, par);
    sesion.por_codigo = por_codigo;
    dejar_entrar(&sesion, &mut envio).await?;
    Ok(Atendida::Entra(sesion))
}

/// Tira lo que llegó antes de estar autorizado y dice que sí, en ese orden.
async fn dejar_entrar(sesion: &Sesion, envio: &mut SendStream) -> Result<(), Error> {
    for _ in 0..MAX_EN_COLA {
        if !matches!(timeout(Duration::ZERO, sesion.conexion.read_datagram()).await, Ok(Ok(_))) {
            break;
        }
    }
    envio.write_all(&[ACEPTADO]).await.map_err(fallo)?;
    envio.finish().map_err(fallo)
}

#[cfg(test)]
#[path = "sesion_pruebas.rs"]
mod pruebas;

/// Por dónde se sale hacia `direccion`, que debe ser de la red local.
fn salida(direccion: SocketAddr) -> Result<Endpoint, Error> {
    if !es_local(direccion.ip()) {
        return Err(Error::Formato("la dirección no es de la red local"));
    }
    let propia: SocketAddr = if direccion.is_ipv4() {
        (std::net::Ipv4Addr::UNSPECIFIED, 0).into()
    } else {
        (std::net::Ipv6Addr::UNSPECIFIED, 0).into()
    };
    Ok(Endpoint::client(propia)?)
}

/// Abre la conexión cifrada. Con la PC ocupada, insiste.
async fn llegar(punto: &Endpoint, config: ClientConfig, direccion: SocketAddr) -> Result<Connection, Error> {
    loop {
        match punto.connect_with(config.clone(), direccion, NOMBRE).map_err(fallo)?.await {
            Ok(conexion) => return Ok(conexion),
            Err(ConnectionError::ConnectionClosed(c))
                if c.error_code == TransportErrorCode::CONNECTION_REFUSED =>
            {
                tokio::time::sleep(REINTENTO).await;
            }
            Err(e) => return Err(perdida(e)),
        }
    }
}

/// Vuelve con la PC de huella `huella_pc`, que ya conoce a este equipo.
pub async fn conectar(identidad: &Identidad, huella_pc: Huella, direccion: SocketAddr) -> Result<Sesion, Error> {
    let punto = salida(direccion)?;
    let config = configuracion_cliente(identidad, huella_pc)?;
    let intento = async {
        let conexion = llegar(&punto, config, direccion).await?;
        let (mut envio, mut recibo) = conexion.open_bi().await.map_err(perdida)?;
        envio.write_all(&codificar(&Saludo::Conocido)).await.map_err(fallo)?;
        envio.finish().map_err(fallo)?;
        match recibo.read_to_end(1).await.map_err(fallo)?[..] {
            [ACEPTADO] => Ok(Sesion::nueva(conexion, huella_pc)),
            _ => Err(Error::Rechazado),
        }
    };
    timeout(PLAZO_CONECTAR, intento).await.map_err(|_| fallo("se agotó el plazo"))?
}
