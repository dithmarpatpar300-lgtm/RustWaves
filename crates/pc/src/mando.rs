//! Lo que un celular con permiso ve y mueve de esta PC: la música y los
//! volúmenes, y nada más. Aquí se decide; quien habla con Windows es `windows`,
//! en un hilo que solo existe mientras ese celular está mirando.
//!
//! Los títulos, los artistas y las carátulas no salen de la memoria: nada de lo
//! que los lleva se puede imprimir desde aquí.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use enlace::control::{Caso, Control, MAX_PROGRAMAS, Medio, Mira, Orden, Programa, Volumen};
use enlace::estado::{SILENCIO, es_posterior};
use enlace::identidad::Huella;
use tokio::sync::Notify;

use crate::porapp::{BAJADO, Mezclador, RECIENTE, Sesion};
use crate::{Mezcla, cerrojo};

mod baile;
#[cfg(windows)]
mod foobar;
mod salida;
#[cfg(windows)]
mod windows;

pub use self::salida::Salida;

/// Lo que se repite aunque no cambie, por si se perdió.
const CADA: Duration = Duration::from_secs(1);
/// Lo que se espera a que el programa haga caso: con la PC llena tarda. El
/// celular espera 2,5 s, y ahí tiene que caber también la noticia.
const PLAZO: Duration = Duration::from_secs(2);
/// Lo más seguido que se atienden órdenes y que se mueve una barra.
const ORDENES_POR_SEGUNDO: usize = 10;
const ENTRE_MOVIDAS: Duration = Duration::from_millis(100);
/// Sin sonido este rato, se deja de medir para el baile.
const SIN_SONIDO: Duration = Duration::from_secs(2);
/// Lo menos que pasa entre abrir el hilo de Windows, o la captura del baile, y
/// abrir el siguiente: el celular decide cuándo mira, pero no cuántos hay.
const ENTRE_APERTURAS: Duration = Duration::from_millis(500);
/// Lo que se espera tras una captura que no oyó nada: algo suena, pero no donde
/// se puede medir.
const TRAS_SORDA: Duration = Duration::from_secs(5);

/// Lo que se le pide al hilo que habla con Windows.
#[derive(Clone, Copy, PartialEq)]
pub enum Pedido {
    /// `medir`: además, si algo suena en la PC.
    Mirar { hoja: bool, programa: u16, medir: bool },
    /// Pasado `limite` ya no se obedece.
    Mandar { n: u16, programa: u16, orden: Orden, limite: Instant },
    Mover { n: u16, programa: u16, valor: u8 },
    Cerrar,
}

/// Lo que suena, con la marca de por dónde iba.
#[derive(Clone, Default)]
pub struct Sonando {
    /// Aquí `va` es la posición en `marca`.
    pub medio: Medio,
    pub marca: Option<Instant>,
}

impl Sonando {
    fn ahora(&self, ahora: Instant) -> Medio {
        let pasado = self.marca.filter(|_| self.medio.suena).map_or(0, |m| ahora.saturating_duration_since(m).as_millis());
        let va = self.medio.va.saturating_add(u32::try_from(pasado).unwrap_or(u32::MAX));
        let tope = if self.medio.dura == 0 { u32::MAX } else { self.medio.dura };
        Medio { va: va.min(tope), ..self.medio.clone() }
    }
}

/// Lo último que el hilo vio en Windows.
#[derive(Clone, Default)]
pub struct Foto {
    /// Ya miró una vez: antes no se sabe si no hay nada.
    pub lista: bool,
    pub sonando: Option<Sonando>,
    pub medios: Vec<enlace::control::Fuente>,
    pub pc: Option<Volumen>,
    pub programas: Vec<Programa>,
    /// El último `Mover` atendido; `None` si aún no se miraron los volúmenes.
    pub movido: Option<u16>,
    /// Qué pasó con la última orden.
    pub orden: Option<(u16, bool)>,
    pub caratula: Option<(u16, Arc<[u8]>)>,
    /// Algo suena en la PC, sea o no música.
    pub suena: bool,
}

/// Los números que valen toda la conexión, aunque el hilo se cierre y vuelva.
#[derive(Default)]
pub struct Memoria {
    medios: BTreeMap<String, u16>,
    barras: BTreeMap<String, u16>,
    /// El de la última carátula, y de qué imagen es.
    caratula: (u16, u64),
    /// El de la última orden que llegó; sin conexión, ninguna.
    orden: Option<u16>,
}

fn numerar(ids: &mut BTreeMap<String, u16>, clave: &str) -> u16 {
    if let Some(id) = ids.get(clave) {
        return *id;
    }
    let id = u16::try_from(ids.len() + 1).unwrap_or(u16::MAX);
    ids.insert(clave.to_string(), id);
    id
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Memoria {
    pub fn medio(&mut self, clave: &str) -> u16 {
        numerar(&mut self.medios, clave)
    }

    pub fn clave_de_barra(&self, id: u16) -> Option<String> {
        self.barras.iter().find(|(_, suyo)| **suyo == id).map(|(clave, _)| clave.clone())
    }

    /// Un número nuevo, y nunca 0, solo si la imagen es otra.
    pub fn numero_de(&mut self, imagen: &[u8]) -> u16 {
        let mut suma = DefaultHasher::new();
        imagen.hash(&mut suma);
        let (numero, de) = self.caratula;
        if numero == 0 || de != suma.finish() {
            self.caratula = (numero.checked_add(1).unwrap_or(1), suma.finish());
        }
        self.caratula.0
    }
}

/// Lo que se lleva el hilo que habla con Windows.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Encargo {
    pub foto: Arc<Mutex<Foto>>,
    pub memoria: Arc<Mutex<Memoria>>,
    /// Hay algo nuevo en la foto.
    pub aviso: Arc<Notify>,
    pub mezcla: Arc<Mezcla>,
    pub par: Huella,
    /// El último `Mover` de antes de abrirlo.
    pub movido: u16,
}

/// Por donde se le pide algo al hilo. No espera.
pub type Pedir = Box<dyn Fn(Pedido) + Send>;

/// Lo que sigue abierto de cada cosa, también de sesiones anteriores: cada uno
/// se lleva una copia de la suya y la suelta al acabar.
#[derive(Default)]
pub struct Vivos {
    hilos: Arc<()>,
    capturas: Arc<()>,
    #[cfg_attr(not(windows), allow(dead_code))]
    caratulas: Arc<()>,
}

/// La copia para uno nuevo. `None` si, además del viejo que está acabando, ya hay
/// otro: lo que Windows no deja acabar no se acumula.
fn cabe(vivos: &Arc<()>) -> Option<Arc<()>> {
    (Arc::strong_count(vivos) <= 2).then(|| vivos.clone())
}

/// Lo que está fuera de lo que aquí se decide.
pub trait Fuera {
    fn enviar(&self, aviso: &Control);
    fn caratula(&mut self, numero: u16, imagen: Arc<[u8]>);
    /// Corta la que se esté mandando; `true` si no había terminado.
    fn cortar(&mut self) -> bool;
    /// `vivo` se suelta cuando el hilo acaba de verdad.
    fn abrir(&self, encargo: Encargo, vivo: Arc<()>) -> Pedir;
    /// Empieza a medir el sonido de la PC para el baile. `vivo` se suelta cuando
    /// la captura acaba de verdad.
    fn bailar(&mut self, vivo: Arc<()>);
    fn parar_baile(&mut self);
    /// Cuánto hace que no se oye nada en lo que se mide.
    fn sin_sonido(&self) -> Duration;
    /// Si llegó a oírse algo.
    fn oyo(&self) -> bool;
}

/// El hilo abierto: al soltarlo, se acaba.
struct Hilo {
    pedir: Pedir,
    foto: Arc<Mutex<Foto>>,
    pedido: Option<Pedido>,
}

impl Drop for Hilo {
    fn drop(&mut self) {
        (self.pedir)(Pedido::Cerrar);
    }
}

/// Lo último que se mandó de cada cosa. El medio, sin por dónde va.
#[derive(Default)]
struct Dicho {
    medio: Option<Control>,
    medios: Option<Control>,
    volumenes: Option<Control>,
    cuando: Option<Instant>,
}

/// Lo que un celular pide y lo que se le cuenta, mientras dure su sesión.
pub struct Mando<F: Fuera> {
    fuera: F,
    mezcla: Arc<Mezcla>,
    par: Huella,
    /// Avisa de que hay algo nuevo que contar.
    pub aviso: Arc<Notify>,
    memoria: Arc<Mutex<Memoria>>,
    hilo: Option<Hilo>,
    /// Lo último que se le dijo de su permiso.
    puede: bool,
    mira: Mira,
    baile: bool,
    programa: u16,
    oido: Instant,
    /// La última orden atendida, qué pasó y hasta cuándo se la espera.
    visto: u16,
    caso: Caso,
    limite: Instant,
    ordenes: VecDeque<Instant>,
    /// La última barra movida, cuándo, y la que espera su turno.
    movido: u16,
    movida: Option<Instant>,
    por_mover: Option<(u16, u16, u8)>,
    dicho: Dicho,
    caratula: u16,
    bailando: bool,
    /// Antes de esto no se abre otro hilo ni otra captura.
    abrir_desde: Instant,
    bailar_desde: Instant,
}

impl<F: Fuera> Mando<F> {
    pub fn nuevo(fuera: F, mezcla: Arc<Mezcla>, par: Huella) -> Mando<F> {
        let ahora = Instant::now();
        Mando {
            fuera,
            mezcla,
            par,
            aviso: Arc::default(),
            memoria: Arc::default(),
            hilo: None,
            puede: false,
            mira: Mira::Nada,
            baile: false,
            programa: 0,
            oido: ahora,
            visto: 0,
            caso: Caso::Espera,
            limite: ahora,
            ordenes: VecDeque::new(),
            movido: 0,
            movida: None,
            por_mover: None,
            dicho: Dicho::default(),
            caratula: 0,
            bailando: false,
            abrir_desde: ahora,
            bailar_desde: ahora,
        }
    }

    /// Un aviso del celular.
    pub fn recibir(&mut self, control: Control, ahora: Instant) {
        // El permiso se mira en cada orden, no solo al conectar.
        self.revisar(ahora);
        match control {
            Control::Mirar { que, baile, programa } => {
                (self.mira, self.baile, self.programa, self.oido) = (que, baile, programa, ahora);
                self.contar_permiso();
            }
            Control::Mandar { n, programa, orden } => {
                if es_posterior(n, self.visto) && self.cabe_otra(ahora) {
                    self.ordenes.push_back(ahora);
                    (self.visto, self.caso, self.limite) = (n, Caso::Espera, ahora + PLAZO);
                    cerrojo(&self.memoria).orden = Some(n);
                    self.pedir(Pedido::Mandar { n, programa, orden, limite: self.limite });
                }
                // También el repetido: así deja de repetirlo.
                self.contar_permiso();
            }
            Control::Mover { n, programa, valor } => {
                let ultima = self.por_mover.map_or(self.movido, |(n, ..)| n);
                if self.hilo.is_some() && self.mira == Mira::Hoja && es_posterior(n, ultima) {
                    self.por_mover = Some((n, programa, valor));
                }
                self.dicho.volumenes = None;
            }
            // Lo demás lo dice la PC.
            _ => return,
        }
        self.revisar(ahora);
    }

    /// Si se puede atender una orden más: hay quien la haga y no son demasiadas.
    fn cabe_otra(&mut self, ahora: Instant) -> bool {
        while self.ordenes.front().is_some_and(|t| ahora.duration_since(*t) >= Duration::from_secs(1)) {
            self.ordenes.pop_front();
        }
        self.hilo.is_some() && self.ordenes.len() < ORDENES_POR_SEGUNDO
    }

    fn pedir(&self, pedido: Pedido) {
        if let Some(hilo) = &self.hilo {
            (hilo.pedir)(pedido);
        }
    }

    fn contar_permiso(&self) {
        // Sin permiso no se cuenta ni qué pasó con lo último que pidió.
        let (visto, caso) = if self.puede { (self.visto, self.caso) } else { (0, Caso::Espera) };
        self.fuera.enviar(&Control::Permiso { puede: self.puede, visto, caso });
    }

    /// Todo lo que no es el permiso sale por aquí, y solo si puede.
    fn enviar(&self, aviso: &Control) {
        self.mezcla.si_puede(&self.par, || self.fuera.enviar(aviso));
    }

    /// Lo que cambió desde la última vez, o lo que toca repetir.
    pub fn revisar(&mut self, ahora: Instant) {
        let puede = self.mezcla.puede(&self.par);
        if puede != self.puede {
            self.puede = puede;
            if !puede {
                self.cerrar();
            }
            self.contar_permiso();
        }
        if !puede || self.mira == Mira::Nada || ahora.duration_since(self.oido) >= SILENCIO {
            self.cerrar();
            return;
        }
        if self.hilo.is_none() {
            // Si aún no toca, se vuelve a mirar en la siguiente revisión con lo
            // último que pidió; el celular repite lo que no se le confirma.
            let Some(vivo) = cabe(&self.mezcla.vivos.hilos).filter(|_| ahora >= self.abrir_desde) else { return };
            self.abrir_desde = ahora + ENTRE_APERTURAS;
            self.hilo = Some(self.abrir(vivo));
        }
        let Some(hilo) = &mut self.hilo else { return };
        // El celular ya recibe el sonido de la PC: eso lo mide él solo. Y el
        // suyo, cuando suena aquí, no es de la PC: la captura no lo oye.
        let baila = self.baile && !self.mezcla.parlante() && !self.mezcla.llega_musica();
        let pedido = Pedido::Mirar { hoja: self.mira == Mira::Hoja, programa: self.programa, medir: baila };
        if hilo.pedido.replace(pedido) != Some(pedido) {
            (hilo.pedir)(pedido);
        }
        let foto = cerrojo(&hilo.foto).clone();

        if let Some((n, programa, valor)) = self.por_mover
            && self.movida.is_none_or(|t| ahora.duration_since(t) >= ENTRE_MOVIDAS)
        {
            (self.por_mover, self.movido, self.movida) = (None, n, Some(ahora));
            self.pedir(Pedido::Mover { n, programa, valor });
        }
        self.seguir_orden(&foto, ahora);
        self.seguir_baile(baila, &foto, ahora);
        if foto.lista {
            self.contar(&foto, ahora);
        }
    }

    fn abrir(&self, vivo: Arc<()>) -> Hilo {
        let foto = Arc::<Mutex<Foto>>::default();
        let (mezcla, par) = (self.mezcla.clone(), self.par);
        let (memoria, aviso) = (self.memoria.clone(), self.aviso.clone());
        let encargo = Encargo { foto: foto.clone(), memoria, aviso, mezcla, par, movido: self.movido };
        Hilo { pedir: self.fuera.abrir(encargo, vivo), foto, pedido: None }
    }

    fn seguir_orden(&mut self, foto: &Foto, ahora: Instant) {
        if self.visto == 0 || self.caso != Caso::Espera {
            return;
        }
        self.caso = match foto.orden.filter(|(n, _)| *n == self.visto) {
            Some((_, true)) => Caso::Hecho,
            Some((_, false)) => Caso::SinRespuesta,
            None if ahora >= self.limite => Caso::SinRespuesta,
            None => return,
        };
        self.contar_permiso();
    }

    fn seguir_baile(&mut self, baila: bool, foto: &Foto, ahora: Instant) {
        if self.bailando {
            if baila && self.fuera.sin_sonido() < SIN_SONIDO {
                return;
            }
            if baila && !self.fuera.oyo() {
                self.bailar_desde = ahora + TRAS_SORDA;
            }
            self.bailando = false;
            self.fuera.parar_baile();
        } else if baila
            && foto.suena
            && ahora >= self.bailar_desde
            && let Some(vivo) = cabe(&self.mezcla.vivos.capturas)
        {
            (self.bailando, self.bailar_desde) = (true, ahora + ENTRE_APERTURAS);
            self.fuera.bailar(vivo);
        }
    }

    fn contar(&mut self, foto: &Foto, ahora: Instant) {
        let todo = self.dicho.cuando.is_none_or(|t| ahora.duration_since(t) >= CADA);
        if todo {
            self.dicho = Dicho { cuando: Some(ahora), ..Dicho::default() };
        }
        let sin_va = Control::Medio(foto.sonando.as_ref().map(|s| Medio { va: 0, ..s.medio.clone() }));
        if self.dicho.medio.as_ref() != Some(&sin_va) {
            self.enviar(&Control::Medio(foto.sonando.as_ref().map(|s| s.ahora(ahora))));
            self.dicho.medio = Some(sin_va);
        }
        if self.mira == Mira::Hoja {
            let medios = Control::Medios(foto.medios.clone());
            if self.dicho.medios.as_ref() != Some(&medios) {
                self.enviar(&medios);
                self.dicho.medios = Some(medios);
            }
        }
        if let Some(visto) = foto.movido.filter(|_| self.mira == Mira::Hoja) {
            let volumenes = Control::Volumenes {
                visto,
                pc: foto.pc,
                solo_celular: self.mezcla.callada(),
                programas: foto.programas.clone(),
            };
            if self.dicho.volumenes.as_ref() != Some(&volumenes) {
                self.enviar(&volumenes);
                self.dicho.volumenes = Some(volumenes);
            }
        }
        // La de otra canción, o la de una que ya no tiene, no sigue viajando.
        let numero = foto.caratula.as_ref().map_or(0, |(n, _)| *n);
        if numero != self.caratula {
            let a_medias = self.fuera.cortar();
            match &foto.caratula {
                Some((n, imagen)) => {
                    self.caratula = *n;
                    let (fuera, imagen) = (&mut self.fuera, imagen.clone());
                    self.mezcla.si_puede(&self.par, || fuera.caratula(*n, imagen));
                }
                // Si llegó entera no se vuelve a mandar cuando sea la misma.
                None if a_medias => self.caratula = 0,
                None => {}
            }
        }
    }

    /// Deja de mirar: no queda nada abierto ni viajando.
    fn cerrar(&mut self) {
        if std::mem::take(&mut self.bailando) {
            self.fuera.parar_baile();
        }
        if self.hilo.take().is_none() {
            return;
        }
        self.fuera.cortar();
        (self.dicho, self.caratula, self.por_mover) = (Dicho::default(), 0, None);
        if self.visto != 0 && self.caso == Caso::Espera {
            self.caso = Caso::SinRespuesta;
        }
    }
}

/// Al irse la sesión, también de golpe, el permiso se va con ella: el siguiente
/// celular trae el suyo. Y lo que se quedó en la cola no se hace: el mismo celular
/// puede volver enseguida y pedir otra.
impl<F: Fuera> Drop for Mando<F> {
    fn drop(&mut self) {
        self.mezcla.permitir(None);
        cerrojo(&self.memoria).orden = None;
        self.cerrar();
    }
}

/// Qué programa se controla: el que eligió la persona mientras siga abierto; si
/// no, el que señala Windows.
#[cfg_attr(not(windows), allow(dead_code))]
fn escoger(abiertos: &[u16], de_windows: Option<u16>, elegido: u16) -> Option<u16> {
    Some(elegido).filter(|e| abiertos.contains(e)).or(de_windows.filter(|w| abiertos.contains(w)))
}

/// Un nombre que se pueda leer a partir del que Windows le da al programa, que
/// puede ser una ruta, un paquete o un número. `None` si no hay ninguno.
#[cfg_attr(not(windows), allow(dead_code))]
fn legible(id: &str) -> Option<String> {
    let (paquete, app) = id.rsplit_once('!').unwrap_or((id, id));
    // «App» es el nombre de fábrica: dice más el del paquete.
    let uno = if app.eq_ignore_ascii_case("app") { paquete } else { app };
    let uno = uno.rsplit(['\\', '/']).next()?;
    let uno = if app == id || app.eq_ignore_ascii_case("app") { uno.split('_').next()? } else { uno };
    let sin_exe = uno.len().checked_sub(4).and_then(|n| uno.split_at_checked(n));
    let uno = sin_exe.filter(|(_, fin)| fin.eq_ignore_ascii_case(".exe")).map_or(uno, |(antes, _)| antes);
    let uno = uno.rsplit('.').next()?.trim();
    let crudo = uno.len() >= 8 && uno.chars().all(|c| c.is_ascii_hexdigit() || "{}-".contains(c));
    (!uno.is_empty() && !crudo).then(|| uno.to_string())
}

/// Los programas de la hoja con su barra.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
struct Barras {
    sonaron: BTreeMap<String, Instant>,
    /// Lo que tenían antes de que RustWaves los bajara.
    tenian: BTreeMap<String, u8>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Barras {
    fn leer(
        &mut self,
        sesiones: &[Sesion],
        al_celular: &BTreeSet<String>,
        memoria: &mut Memoria,
        ahora: Instant,
    ) -> Vec<Programa> {
        let mut lista: Vec<Programa> = Vec::new();
        for s in sesiones {
            // También a cero o en silencio: desde el celular se vuelve a subir.
            if s.sonando {
                self.sonaron.insert(s.clave.clone(), ahora);
            }
            let bajado = lo_bajamos(s);
            if !bajado {
                self.tenian.insert(s.clave.clone(), (s.volumen * 100.0).round() as u8);
            }
            if self.sonaron.get(&s.clave).is_none_or(|t| ahora.duration_since(*t) > RECIENTE) {
                continue;
            }
            let valor = self.tenian.get(&s.clave).copied().unwrap_or(100);
            let en_celular = bajado || al_celular.contains(&s.clave);
            let id = numerar(&mut memoria.barras, &s.clave);
            match lista.iter_mut().find(|p| p.id == id) {
                Some(p) => {
                    p.volumen = Volumen { valor: p.volumen.valor.max(valor), mudo: p.volumen.mudo && s.mudo };
                    p.en_celular |= en_celular;
                }
                None => {
                    let volumen = Volumen { valor, mudo: s.mudo };
                    lista.push(Programa { id, volumen, en_celular, nombre: s.nombre.clone() });
                }
            }
        }
        lista.sort_by(|a, b| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()).then(a.id.cmp(&b.id)));
        lista.truncate(MAX_PROGRAMAS);
        lista
    }
}

/// Si el volumen de esa sesión lo tiene bajado «Por app».
fn lo_bajamos(s: &Sesion) -> bool {
    s.volumen > 0.0 && s.volumen <= BAJADO
}

/// Las sesiones de un programa que se pueden mover: ninguna si una de ellas se
/// está oyendo en el celular.
#[cfg_attr(not(windows), allow(dead_code))]
fn movibles<'a>(sesiones: &'a [Sesion], al_celular: &BTreeSet<String>, clave: &str) -> Vec<&'a str> {
    let suyas = || sesiones.iter().filter(|s| s.clave == clave);
    if al_celular.contains(clave) || suyas().any(lo_bajamos) {
        return Vec::new();
    }
    suyas().map(|s| s.id.as_str()).collect()
}

/// Mueve las sesiones de un programa. Buscarlas puede tardar y no retiene el
/// permiso; se mira en cada una, justo al moverla.
#[cfg_attr(not(windows), allow(dead_code))]
fn mover_programa(mezclador: &impl Mezclador, mezcla: &Mezcla, par: &Huella, clave: &str, valor: u8) {
    let sesiones = mezclador.sesiones();
    for id in movibles(&sesiones, &al_celular(mezcla), clave) {
        mezcla.si_puede(par, || {
            mezclador.poner_volumen(id, f32::from(valor) / 100.0);
            // Como en el mezclador de Windows: subirla se tiene que oír.
            if valor > 0 {
                mezclador.quitar_silencio(id);
            }
        });
    }
}

/// Si una orden que esperaba su turno todavía se empieza: ni se pasó de tarde, ni
/// se fue su conexión, ni llegó otra detrás. El celular solo manda otra cuando dio esa por perdida, y con
/// las dos se saltarían dos canciones.
#[cfg_attr(not(windows), allow(dead_code))]
fn se_empieza(memoria: &Mutex<Memoria>, n: u16, limite: Instant, ahora: Instant) -> bool {
    ahora < limite && cerrojo(memoria).orden == Some(n)
}

/// Salta en un programa que solo se mueve tocando su ventana: `leer` dice si es
/// de esos, y si no, `None`. Una ventana ocupada tarda, y con el permiso
/// retenido esperaría también la voz: no se retiene, y `tocar` lo mira justo antes
/// del toque. Si se quita en ese instante, ese salto acaba igual.
#[cfg_attr(not(windows), allow(dead_code))]
fn saltar_en_su_ventana(
    mezcla: &Mezcla,
    par: &Huella,
    leer: impl FnOnce() -> bool,
    tocar: impl FnOnce(&dyn Fn() -> bool) -> bool,
) -> Option<bool> {
    leer().then(|| tocar(&|| mezcla.puede(par)))
}

/// Los programas que se mandan al celular con «Por app», estén ya bajados o no.
#[cfg_attr(not(windows), allow(dead_code))]
fn al_celular(mezcla: &Mezcla) -> BTreeSet<String> {
    if !(mezcla.parlante() && mezcla.por_app()) {
        return BTreeSet::new();
    }
    mezcla.elegidas().into_iter().filter_map(|id| mezcla.ruta_de(id)).collect()
}

#[cfg(test)]
mod pruebas;
