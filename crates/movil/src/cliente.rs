//! El lado del celular: emparejar, mantener la conexión, mandar la voz y lo
//! que suena en él, y recibir la música de la PC.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use audio::codec::Codificador;
use audio::trama::{CABECERA, Trama};
use audio::{MAX_CARGA, MUESTRAS_MUSICA};
use bytes::{Bytes, BytesMut};
use enlace::Error;
use enlace::estado::{
    App, CAP_MEJORAS, CAP_MUSICA_A_PC, CAP_PARLANTE, CAP_POR_APP, CAP_VOLUMEN, Clase, Equipo, Escucha, LATIDO_HABLANDO,
    LATIDO_QUIETO, Mensaje, Mic, Modo, Pedido, SILENCIO, es_posterior,
};
use enlace::identidad::{Huella, Identidad};
use enlace::invitacion::Invitacion;
use enlace::protocolo::Saludo;
use enlace::sesion::{Corte, Sesion, conectar};
use enlace::voz::{Campos, DE_SIEMPRE, PERFIL, Perfil, TODOS, Voz as Ajustes};
use novedad::Version;
use tokio::runtime::Runtime;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::envio::{Cola, Subida, volumen_pedido};
use crate::mando::Mando;
use crate::musica::Musica;

/// Sin contestar este tiempo al abrir, se avisa que no se encuentra la PC.
const PACIENCIA: Duration = Duration::from_secs(10);
const REINTENTO: Duration = Duration::from_secs(2);
/// Cuánto se sigue hablando sin señal antes de darla por perdida del todo.
pub const GRACIA: Duration = Duration::from_secs(30);

/// Cuántas direcciones de la PC se recuerdan: el wifi, el cable y alguna más.
const MAX_DIRECCIONES: usize = 4;
/// Lo que se espera a cada dirección cuando hay otras que probar.
const PLAZO_DIRECCION: Duration = Duration::from_millis(1500);
/// A lo que llega al alargarse: lo mismo que se le da a una sola.
const PLAZO_DIRECCION_LENTA: Duration = Duration::from_secs(10);

/// La PC emparejada, tal como se guarda en el celular. A la PC la distingue su
/// huella; las direcciones solo dicen dónde buscarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcGuardada {
    pub huella: Huella,
    /// De 1 a [`MAX_DIRECCIONES`], la última que sirvió primero.
    direcciones: Vec<SocketAddr>,
}

impl PcGuardada {
    pub fn nueva(huella: Huella, direccion: SocketAddr) -> PcGuardada {
        PcGuardada { huella, direcciones: vec![direccion] }
    }

    pub fn direcciones(&self) -> &[SocketAddr] {
        &self.direcciones
    }

    /// Pone `direccion` delante; si ya no caben, sale la más vieja.
    fn al_frente(&mut self, direccion: SocketAddr) {
        self.direcciones.retain(|d| *d != direccion);
        self.direcciones.insert(0, direccion);
        self.direcciones.truncate(MAX_DIRECCIONES);
    }

    /// Primera línea, «huella dirección», como siempre; si hay más, van en la
    /// segunda, también tras la huella.
    pub fn a_texto(&self) -> String {
        let mut texto = format!("{} {}", self.huella, self.direcciones[0]);
        if self.direcciones.len() > 1 {
            texto.push_str(&format!("\n{}", self.huella));
            for direccion in &self.direcciones[1..] {
                texto.push_str(&format!(" {direccion}"));
            }
        }
        texto
    }

    pub fn de_texto(texto: &str) -> Result<PcGuardada, Error> {
        let malo = || Error::Formato("PC guardada");
        let (primera, segunda) = texto.split_once('\n').unwrap_or((texto, ""));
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
    /// La música del celular que espera turno.
    cola: Cola,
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
    voz: Mutex<Voz>,
    musica: Arc<Mutex<Musica>>,
    /// La música del celular hacia la PC.
    subida: Mutex<Subida>,
    /// Controlar la PC.
    pub(crate) mando: Arc<Mando>,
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
    /// Usa el texto del QR. Falla si la PC no contesta o no lo acepta. Si es la
    /// PC de `anterior`, la dirección del código se suma a las que ya había.
    pub fn emparejar(
        identidad: Identidad,
        invitacion: &str,
        anterior: Option<PcGuardada>,
    ) -> Result<(Cliente, PcGuardada), Error> {
        let i = Invitacion::from_texto(invitacion)?;
        let mut pc = anterior
            .filter(|pc| pc.huella == i.huella)
            .unwrap_or_else(|| PcGuardada::nueva(i.huella, i.direccion));
        pc.al_frente(i.direccion);
        let entorno = entorno()?;
        let sesion = entorno.block_on(conectar(&identidad, i.huella, i.direccion, Saludo::Emparejar(i.codigo)))?;
        Ok((Cliente::arrancar(entorno, identidad, pc.clone(), Some(sesion))?, pc))
    }

    /// La PC emparejada, con la dirección que sirvió por última vez delante.
    pub fn guardada(&self) -> PcGuardada {
        cerrojo(&self.enlace).guardada.clone()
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
            guardada: pc,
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
            cola: Cola::default(),
        }));
        let cambio = Arc::new(Notify::new());
        let musica = Musica::nueva().map_err(|_| Error::Formato("no se pudo preparar el sonido"))?;
        let musica = Arc::new(Mutex::new(musica));
        let subida = Subida::nueva().map_err(|_| Error::Formato("no se pudo preparar el códec"))?;
        let mando = Arc::<Mando>::default();
        let tarea =
            entorno.spawn(mantener(identidad, enlace.clone(), cambio.clone(), musica.clone(), mando.clone()));
        let voz = Voz { codificador: voz, seq: 0, paquete: BytesMut::with_capacity(RESERVA) };
        let (voz, subida) = (Mutex::new(voz), Mutex::new(subida));
        Ok(Cliente { entorno: Some(entorno), tarea, enlace, cambio, voz, musica, subida, mando })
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
async fn conversar(sesion: &Sesion, enlace: &Mutex<Enlace>, cambio: &Notify, musica: &Mutex<Musica>, mando: &Mando) {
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
                    Some(Mensaje::Equipo(equipo)) => {
                        cerrojo(enlace).equipo = Some(equipo);
                        mando.equipo(equipo);
                    }
                    Some(Mensaje::Control(control)) => mando.oir(control),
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
        let (aviso, mejorar, microfono, oir, callar, elegir, envio, volumen) = {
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
            (celular, mejorar, microfono, oir, callar, elegir, envio, volumen)
        };
        // Si no salen, el siguiente latido los repite.
        let capacidades = CAP_PARLANTE | CAP_POR_APP | CAP_MUSICA_A_PC;
        let soy = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: ANDROID.load(Ordering::Relaxed) });
        // El volumen, tras el envío: sin él la PC no lo atiende.
        let pendientes = mejorar.into_iter().chain(microfono).chain(oir).chain(callar).chain(elegir).chain(envio).chain(volumen);
        let pendientes = pendientes.chain(mando.latido().map(Mensaje::Control));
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

async fn mantener(
    identidad: Identidad,
    enlace: Arc<Mutex<Enlace>>,
    cambio: Arc<Notify>,
    musica: Arc<Mutex<Musica>>,
    mando: Arc<Mando>,
) {
    let mut desde = Instant::now();
    // Lo que se le da a cada dirección cuando hay varias.
    let mut plazo = PLAZO_DIRECCION;
    loop {
        let abierta = cerrojo(&enlace).sesion.clone();
        if let Some(sesion) = abierta {
            // Lo del control vive lo que la charla: al acabar, se suelta.
            tokio::select! {
                () = conversar(&sesion, &enlace, &cambio, &musica, &mando) => {}
                () = mando.llevar(&sesion) => {}
            }
            mando.cortar();
            // La música no sigue sola tras un corte.
            cerrojo(&musica).vaciar();
            let mut e = cerrojo(&enlace);
            // Lo que no llegó a la PC se olvida: al volver manda lo suyo.
            (e.sesion, e.pedido, e.parlante, e.oir) = (None, None, None, None);
            (e.altavoces, e.callar) = (None, None);
            (e.apps, e.elegir) = (None, None);
            e.mejoraba = e.equipo.take().map_or(e.mejoraba, mejora);
            // Lo que el celular está enviando se conserva: se vuelve a contar.
            (e.recibe, e.parado) = (None, 0);
            // La PC cuenta los cambios de volumen de cada conexión desde cero.
            (e.volumen, e.volumen_visto, e.mover, e.n_mover) = (None, 0, None, 0);
            e.cola.vaciar();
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
        // Una vuelta por sus direcciones, de una en una: nunca dos conexiones.
        let pc = cerrojo(&enlace).guardada.clone();
        let unica = pc.direcciones.len() == 1;
        for &direccion in &pc.direcciones {
            let intento = conectar(&identidad, pc.huella, direccion, Saludo::Conocido);
            // Con varias, ninguna se lleva el plazo entero.
            let resultado =
                if unica { Ok(intento.await) } else { tokio::time::timeout(plazo, intento).await };
            match resultado {
                Ok(Ok(sesion)) => {
                    let mut e = cerrojo(&enlace);
                    e.guardada.al_frente(direccion);
                    e.sesion = Some(Arc::new(sesion));
                    (e.estado, e.ultima) = (Estado::Conectado, Instant::now());
                    plazo = PLAZO_DIRECCION;
                    break;
                }
                // `conectar` exige la clave de la huella antes de saludar: quien
                // rechaza es su PC. Otro equipo en esa dirección solo es un fallo.
                Ok(Err(Error::Rechazado)) => {
                    cerrojo(&enlace).estado = Estado::Olvidado;
                    return;
                }
                _ => {
                    let mut e = cerrojo(&enlace);
                    if e.estado == Estado::Conectando && desde.elapsed() >= PACIENCIA {
                        e.estado = Estado::SinPc;
                    }
                }
            }
        }
        if cerrojo(&enlace).sesion.is_none() {
            // Una red lenta no cabe en el plazo corto: cada vuelta en balde lo alarga.
            plazo = plazo_siguiente(plazo);
            tokio::time::sleep(REINTENTO).await;
        }
    }
}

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
}
