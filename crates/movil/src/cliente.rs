//! El lado del celular: emparejar, mantener la conexión, mandar la voz y
//! recibir la música.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use audio::MAX_CARGA;
use audio::codec::Codificador;
use audio::trama::{CABECERA, Trama};
use bytes::{Bytes, BytesMut};
use enlace::Error;
use enlace::estado::{
    App, CAP_PARLANTE, CAP_POR_APP, Clase, Equipo, Escucha, LATIDO_HABLANDO, LATIDO_QUIETO, Mensaje, Mic, Modo,
    Pedido, SILENCIO,
};
use enlace::identidad::{Huella, Identidad};
use enlace::invitacion::Invitacion;
use enlace::protocolo::Saludo;
use enlace::sesion::{Corte, Sesion, conectar};
use enlace::voz::{Campos, PERFIL, Perfil, TODOS, Voz as Ajustes};
use novedad::Version;
use tokio::runtime::Runtime;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::musica::Musica;

/// Sin contestar este tiempo al abrir, se avisa que no se encuentra la PC.
const PACIENCIA: Duration = Duration::from_secs(10);
const REINTENTO: Duration = Duration::from_secs(2);
/// Cuánto se sigue hablando sin señal antes de darla por perdida del todo.
pub const GRACIA: Duration = Duration::from_secs(30);

/// La PC emparejada, tal como se guarda en el celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcGuardada {
    pub huella: Huella,
    pub direccion: SocketAddr,
}

impl PcGuardada {
    pub fn a_texto(&self) -> String {
        format!("{} {}", self.huella, self.direccion)
    }

    pub fn de_texto(texto: &str) -> Result<PcGuardada, Error> {
        let malo = || Error::Formato("PC guardada");
        let (huella, direccion) = texto.split_once(' ').ok_or_else(malo)?;
        Ok(PcGuardada { huella: huella.parse()?, direccion: direccion.parse().map_err(|_| malo())? })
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
}

pub struct Cliente {
    entorno: Option<Runtime>,
    /// La tarea que mantiene la conexión.
    tarea: JoinHandle<()>,
    enlace: Arc<Mutex<Enlace>>,
    /// Hay algo nuevo que contarle a la PC.
    cambio: Arc<Notify>,
    voz: Mutex<Voz>,
    musica: Arc<Mutex<Musica>>,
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

fn entorno() -> Result<Runtime, Error> {
    Ok(tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?)
}

impl Cliente {
    /// Usa el texto del QR. Falla si la PC no contesta o no lo acepta.
    pub fn emparejar(identidad: Identidad, invitacion: &str) -> Result<(Cliente, PcGuardada), Error> {
        let i = Invitacion::from_texto(invitacion)?;
        let pc = PcGuardada { huella: i.huella, direccion: i.direccion };
        let entorno = entorno()?;
        let sesion = entorno.block_on(conectar(&identidad, i.huella, i.direccion, Saludo::Emparejar(i.codigo)))?;
        Ok((Cliente::arrancar(entorno, identidad, pc, Some(sesion))?, pc))
    }

    /// Con una PC ya emparejada. No espera: el resultado se ve en `estado`.
    pub fn reconectar(identidad: Identidad, pc: PcGuardada) -> Result<Cliente, Error> {
        Cliente::arrancar(entorno()?, identidad, pc, None)
    }

    fn arrancar(
        entorno: Runtime,
        identidad: Identidad,
        pc: PcGuardada,
        sesion: Option<Sesion>,
    ) -> Result<Cliente, Error> {
        let voz = Codificador::nuevo().map_err(|_| Error::Formato("no se pudo preparar el códec"))?;
        let sesion = sesion.map(Arc::new);
        let estado = if sesion.is_some() { Estado::Conectado } else { Estado::Conectando };
        let enlace = Arc::new(Mutex::new(Enlace {
            estado,
            sesion,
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
        }));
        let cambio = Arc::new(Notify::new());
        let musica = Musica::nueva().map_err(|_| Error::Formato("no se pudo preparar el sonido"))?;
        let musica = Arc::new(Mutex::new(musica));
        let tarea = entorno.spawn(mantener(identidad, pc, enlace.clone(), cambio.clone(), musica.clone()));
        let voz = Voz { codificador: voz, seq: 0, paquete: BytesMut::with_capacity(RESERVA) };
        Ok(Cliente { entorno: Some(entorno), tarea, enlace, cambio, voz: Mutex::new(voz), musica })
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
        let campos = campos & TODOS;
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

/// Mientras la sesión viva: cuenta cómo está el micrófono y escucha a la PC.
async fn conversar(sesion: &Sesion, enlace: &Mutex<Enlace>, cambio: &Notify, musica: &Mutex<Musica>) {
    let mut proximo = tokio::time::Instant::now();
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
                    Some(Mensaje::Equipo(equipo)) => cerrojo(enlace).equipo = Some(equipo),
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
        let (aviso, microfono, oir, callar, elegir) = {
            let e = cerrojo(enlace);
            let ritmo = if e.mic == Mic::Encendido { LATIDO_HABLANDO } else { LATIDO_QUIETO };
            proximo = tokio::time::Instant::now() + ritmo;
            let microfono = e.microfono.clone().map(|(clase, respaldo, nombre)| Mensaje::Microfono {
                clase,
                respaldo,
                nombre,
            });
            let oir = e.oir.map(|(n, quiere)| Mensaje::Oir { n, quiere });
            let callar = e.callar.map(|(n, quiere)| Mensaje::Callar { n, quiere });
            let elegir = e.elegir.clone().map(|(n, por_app, ids)| Mensaje::Elegir { n, por_app, ids });
            let celular = Mensaje::Celular { mic: e.mic, pedido: e.pedido, nombre: e.nombre.clone() };
            (celular, microfono, oir, callar, elegir)
        };
        // Si no salen, el siguiente latido los repite.
        let soy = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades: CAP_PARLANTE | CAP_POR_APP });
        for aviso in [soy, aviso].into_iter().chain(microfono).chain(oir).chain(callar).chain(elegir) {
            let _ = sesion.enviar(Bytes::from(aviso.codificar()));
        }
    }
}

async fn mantener(
    identidad: Identidad,
    pc: PcGuardada,
    enlace: Arc<Mutex<Enlace>>,
    cambio: Arc<Notify>,
    musica: Arc<Mutex<Musica>>,
) {
    let mut desde = Instant::now();
    loop {
        let abierta = cerrojo(&enlace).sesion.clone();
        if let Some(sesion) = abierta {
            conversar(&sesion, &enlace, &cambio, &musica).await;
            // La música no sigue sola tras un corte.
            cerrojo(&musica).vaciar();
            let mut e = cerrojo(&enlace);
            // Lo que no llegó a la PC se olvida: al volver manda lo suyo.
            (e.sesion, e.pedido, e.parlante, e.oir) = (None, None, None, None);
            (e.altavoces, e.callar) = (None, None);
            (e.apps, e.elegir) = (None, None);
            e.equipo = None;
            desde = Instant::now();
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
            return;
        }
        match conectar(&identidad, pc.huella, pc.direccion, Saludo::Conocido).await {
            Ok(sesion) => {
                let mut e = cerrojo(&enlace);
                e.sesion = Some(Arc::new(sesion));
                (e.estado, e.ultima) = (Estado::Conectado, Instant::now());
            }
            Err(Error::Rechazado) => {
                cerrojo(&enlace).estado = Estado::Olvidado;
                return;
            }
            Err(_) => {
                {
                    let mut e = cerrojo(&enlace);
                    if e.estado == Estado::Conectando && desde.elapsed() >= PACIENCIA {
                        e.estado = Estado::SinPc;
                    }
                }
                tokio::time::sleep(REINTENTO).await;
            }
        }
    }
}
