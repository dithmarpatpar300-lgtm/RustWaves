//! El motor de la PC: recibe, ordena y hace sonar.

pub mod acople;
pub mod actualizar;
pub mod atajo;
#[cfg(windows)]
pub mod bandeja;
pub mod captura;
#[cfg(test)]
mod carpeta_de_prueba;
#[cfg(test)]
#[path = "../../enlace/tests/comun/emparejar.rs"]
mod emparejar_de_prueba;
pub mod clave;
pub mod conecta;
pub mod consola;
#[cfg(windows)]
mod controles;
pub mod envio;
pub mod fichas;
pub mod filtros;
#[cfg(windows)]
pub mod instalar;
mod limpieza;
mod mando;
pub mod manejada;
pub mod motor;
mod musica;
mod plataforma;
mod porapp;
pub mod prioridad;
mod propia;
pub mod recepcion;
mod recibidos;
pub mod red;
mod reproductor;
mod salida;
#[cfg(test)]
mod secuencias;
mod silencio;
pub mod ventana;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use audio::colchon::Colchon;
use audio::trama::Trama;
use enlace::estado::{App, Escucha, Modo};
use enlace::identidad::Huella;
use enlace::voz::{Campos, Voz};
use tokio::sync::Notify;

use crate::captura::{Fuente, Toma};

pub use crate::plataforma::{CABLE_SALIDA, al_apagar, carpeta};
pub use crate::reproductor::{Reproductor, Testigo};
pub use crate::salida::{Aparato, CABLE, Destino, Salida, abrir, por_defecto, salidas};

/// Cada cuánto sale una trama.
pub const TRAMA: Duration = Duration::from_millis(10);
/// Sin voz este tiempo, el celular ya no habla.
const CALLA_VOZ: Duration = Duration::from_secs(1);

/// Cifras del sonido. El hilo de sonido las escribe sin cerrojos.
#[derive(Default)]
struct Cifras {
    nivel: AtomicU64,
    objetivo: AtomicU64,
    factor: AtomicU64,
    sonadas: AtomicU64,
    perdidas: AtomicU64,
    vacios: AtomicU64,
    bloque: AtomicU64,
    salida_us: AtomicU64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Estado {
    pub nivel: u64,
    pub objetivo: u64,
    pub factor: f64,
    pub sonadas: u64,
    pub perdidas: u64,
    pub vacios: u64,
    /// Muestras que pide la salida de una vez; 0 sin dispositivo.
    pub bloque: u64,
    /// Lo que la salida tarda en sonar lo que se le entrega, según Windows.
    pub salida_ms: f64,
}

/// Lo que comparten quien recibe y quien hace sonar.
pub struct Mezcla {
    pub inicio: Instant,
    pub colchon: Mutex<Colchon>,
    /// Cuándo llegó voz por última vez, en ms desde `inicio`; 0, nunca.
    ultima_voz: AtomicU64,
    /// Empieza a llegar voz: el aviso de que se encendió el micrófono pudo perderse.
    pub(crate) empieza_voz: Notify,
    pub fin: AtomicBool,
    /// La salida de sonido dejó de funcionar y hay que abrirla de nuevo.
    pub salida_rota: AtomicBool,
    /// Por qué se rompió, para contarlo desde fuera del hilo de sonido.
    pub fallo_salida: Mutex<Option<String>>,
    /// Qué se hace con la voz que llega.
    modo: AtomicU8,
    /// Cómo llega, de 0 (sin medir) a 3 (buena).
    senal: AtomicU8,
    /// Los ajustes de voz del celular conectado, empaquetados.
    voz: AtomicU64,
    /// La salida es el cable virtual: la voz llega a las aplicaciones.
    cable: AtomicBool,
    /// Se quiere mandar al celular lo que suena en la PC.
    parlante: AtomicBool,
    /// El parlante lo apagó el celular, y no la PC.
    lo_dejo: AtomicBool,
    /// Cómo suena lo que se le manda, para dibujarlo.
    ondas: Mutex<Ondas>,
    /// Cuándo miró la ventana los medidores de las apps por última vez.
    mirada: Mutex<Option<Instant>>,
    /// Cambió qué apps se quieren: se aplica en el momento.
    pub eleccion: Notify,
    /// El colchón de lo que suena en el celular.
    pub colchon_musica: Mutex<Colchon>,
    /// La salida de esa música dejó de funcionar y hay que abrirla de nuevo.
    pub musica_rota: AtomicBool,
    /// El celular dice que está mandando su sonido.
    llega_musica: AtomicBool,
    /// Hay una salida abierta tocándolo.
    musica_sonando: AtomicBool,
    volumen_musica: AtomicU8,
    /// Lo movió la barra o el celular: se guarda y se enseña en el momento.
    pub volumen_movido: Notify,
    /// El número del último «Parar» de esta sesión; 0, ninguno.
    parar_musica: AtomicU16,
    /// Empezó o dejó de llegar: la salida se abre o se cierra en el momento.
    pub envio: Notify,
    /// Mientras el celular la oiga, la PC se queda en silencio.
    solo_celular: AtomicBool,
    /// El celular conectado que puede controlar esta PC. Va con su huella: el
    /// que llega después nunca hereda el permiso del anterior.
    permitido: Mutex<Option<Huella>>,
    /// Se dio o se quitó: la sesión se entera en el momento.
    pub permiso: Notify,
    /// RustWaves tiene callada la salida de la PC por «Solo el celular».
    callada: AtomicBool,
    /// Lo toma quien vaya a mover volúmenes de Windows: que el celular no mueva
    /// uno mientras «Por app» o «Solo el celular» lo están bajando.
    pub volumenes: Mutex<()>,
    /// Los hilos y las capturas del mando que aún no acaban.
    vivos: mando::Vivos,
    /// La música del celular, manejada desde aquí.
    manejada: manejada::Acceso,
    /// Lo de «Enviar»: uno por programa, sobrevive a las conexiones.
    traspaso: Arc<envio::Traspaso>,
    /// Lo de «Por app».
    apps: Mutex<Apps>,
    /// Lo que se le cuenta al celular de esta PC.
    propia: Mutex<propia::Propia>,
    /// Lo último que sonó, para dibujarlo.
    pub muestras: Mutex<Muestras>,
    /// Lo que pase antes no se cuenta.
    calentamiento: Duration,
    cifras: Cifras,
}

/// Graves, medios y agudos del último trozo mandado, entero y por app.
#[derive(Default)]
struct Ondas {
    cuando: Option<Instant>,
    todo: [f32; 3],
    /// A qué ritmo vibra cada banda al dibujarla.
    ritmos: [f32; 3],
    apps: Vec<(u16, [f32; 3])>,
}

impl Ondas {
    /// Sin trozos nuevos no hay sonido: lo viejo no se dibuja.
    fn vigentes(&self) -> bool {
        self.cuando.is_some_and(|t| t.elapsed() < VIGENTE)
    }
}

/// Lo que vale una medida del sonido.
const VIGENTE: Duration = Duration::from_millis(150);
/// Lo que se sigue midiendo tras la última mirada de la ventana.
const MIRANDO: Duration = Duration::from_millis(500);

/// Qué se manda «Por app»: lo que se quiere, y lo que hay ahora.
#[derive(Default)]
struct Apps {
    por_app: bool,
    elegidas: BTreeSet<u16>,
    /// Las que suenan, con lo fuerte que suena cada una.
    lista: Vec<(App, f32)>,
    tomas: Vec<Toma>,
    /// El programa de cada una, para su icono. No sale de esta PC.
    rutas: BTreeMap<u16, String>,
}

/// Muestras que se guardan para la ventana: algo más de 170 ms.
pub const EN_PANTALLA: usize = 8192;

/// Un anillo con lo último que sonó.
pub struct Muestras {
    anillo: Box<[f32; EN_PANTALLA]>,
    proximo: usize,
    /// Cuántas se han anotado en total: si no crece, no hay sonido nuevo.
    pub total: u64,
    pub frecuencia: u32,
}

impl Default for Muestras {
    fn default() -> Muestras {
        Muestras { anillo: Box::new([0.0; EN_PANTALLA]), proximo: 0, total: 0, frecuencia: audio::FRECUENCIA }
    }
}

impl Muestras {
    pub fn anotar(&mut self, nuevas: &[f32], frecuencia: u32) {
        for &m in nuevas {
            self.anillo[self.proximo] = m;
            self.proximo = (self.proximo + 1) % EN_PANTALLA;
        }
        self.total += nuevas.len() as u64;
        self.frecuencia = frecuencia;
    }

    /// Las `EN_PANTALLA` últimas, de la más vieja a la más nueva.
    pub fn copiar(&self, destino: &mut [f32; EN_PANTALLA]) {
        let (nuevas, viejas) = self.anillo.split_at(self.proximo);
        destino[..viejas.len()].copy_from_slice(viejas);
        destino[viejas.len()..].copy_from_slice(nuevas);
    }

    /// Lo fuerte que sonó la última décima de segundo, con la escala de las
    /// ondas: 0 con −48 dB o menos y 100 con −8 dB o más.
    fn nivel(&self) -> u8 {
        let tramo = (self.frecuencia as usize / 10).clamp(1, EN_PANTALLA);
        let suma: f32 = (1..=tramo).map(|k| self.anillo[(self.proximo + EN_PANTALLA - k) % EN_PANTALLA].powi(2)).sum();
        let db = 10.0 * (suma / tramo as f32).max(1e-10).log10();
        (((db + 48.0) / 40.0).clamp(0.0, 1.0) * 100.0).round() as u8
    }
}

impl Mezcla {
    /// Una trama de voz del celular.
    pub(crate) fn meter_voz(&self, trama: Trama) {
        let ahora = self.inicio.elapsed();
        cerrojo(&self.colchon).meter(trama, ahora);
        let llegaba = self.llega_voz();
        self.ultima_voz.store((ahora.as_millis() as u64).max(1), Ordering::Relaxed);
        if !llegaba {
            self.empieza_voz.notify_one();
        }
    }

    /// Si está llegando voz: el celular la manda sin parar mientras el micrófono
    /// está encendido.
    pub(crate) fn llega_voz(&self) -> bool {
        let ultima = self.ultima_voz.load(Ordering::Relaxed);
        ultima != 0 && self.inicio.elapsed() < Duration::from_millis(ultima) + CALLA_VOZ
    }

    pub fn nueva(calentamiento: Duration) -> Mezcla {
        Mezcla {
            inicio: Instant::now(),
            colchon: Mutex::new(Colchon::nuevo()),
            ultima_voz: AtomicU64::new(0),
            empieza_voz: Notify::new(),
            fin: AtomicBool::new(false),
            salida_rota: AtomicBool::new(false),
            fallo_salida: Mutex::new(None),
            modo: AtomicU8::new(Modo::Vivo as u8),
            senal: AtomicU8::new(0),
            voz: AtomicU64::new(Voz::default().empacar_todo()),
            cable: AtomicBool::new(false),
            parlante: AtomicBool::new(false),
            lo_dejo: AtomicBool::new(false),
            ondas: Mutex::default(),
            mirada: Mutex::default(),
            eleccion: Notify::new(),
            colchon_musica: Mutex::new(Colchon::largo()),
            musica_rota: AtomicBool::new(false),
            llega_musica: AtomicBool::new(false),
            musica_sonando: AtomicBool::new(false),
            volumen_musica: AtomicU8::new(musica::Ajustes::default().volumen),
            volumen_movido: Notify::new(),
            parar_musica: AtomicU16::new(0),
            envio: Notify::new(),
            solo_celular: AtomicBool::new(false),
            permitido: Mutex::default(),
            permiso: Notify::new(),
            callada: AtomicBool::new(false),
            volumenes: Mutex::default(),
            vivos: mando::Vivos::default(),
            manejada: manejada::Acceso::default(),
            traspaso: envio::Traspaso::nuevo(),
            apps: Mutex::default(),
            propia: Mutex::default(),
            muestras: Mutex::default(),
            calentamiento,
            cifras: Cifras::default(),
        }
    }

    /// Quien pregunte lo fuerte que suena la voz, de 0 a 100: 0 en silencio o si
    /// no sonó nada desde la pregunta anterior. El hilo del sonido no lo espera.
    pub fn medidor(self: &Arc<Mezcla>) -> impl Fn() -> u8 + Send + Sync + 'static {
        let (mezcla, oidas) = (self.clone(), AtomicU64::new(0));
        move || {
            let muestras = cerrojo(&mezcla.muestras);
            let nuevas = oidas.swap(muestras.total, Ordering::Relaxed) != muestras.total;
            if nuevas && mezcla.modo() != Modo::Silenciado { muestras.nivel() } else { 0 }
        }
    }

    pub fn modo(&self) -> Modo {
        match self.modo.load(Ordering::Relaxed) {
            1 => Modo::Silenciado,
            2 => Modo::Prueba,
            _ => Modo::Vivo,
        }
    }

    pub fn fijar_modo(&self, modo: Modo) {
        self.modo.store(modo as u8, Ordering::Relaxed);
    }

    pub fn senal(&self) -> u8 {
        self.senal.load(Ordering::Relaxed)
    }

    pub fn fijar_senal(&self, senal: u8) {
        self.senal.store(senal, Ordering::Relaxed);
    }

    pub fn voz(&self) -> Voz {
        Voz::desempacar_todo(self.voz.load(Ordering::Relaxed)).unwrap_or_default()
    }

    pub fn fijar_voz(&self, voz: Voz) {
        self.voz.store(voz.empacar_todo(), Ordering::Relaxed);
    }

    /// Aplica un cambio sin que se pisen la ventana y el celular. Devuelve cómo
    /// queda.
    pub fn ajustar(&self, pedida: Voz, campos: Campos) -> Voz {
        let cambiar = |n| Voz::desempacar_todo(n).unwrap_or_default().aplicar(pedida, campos);
        let antes = self.voz.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(cambiar(n).empacar_todo()));
        cambiar(antes.unwrap_or_else(|n| n))
    }

    pub fn parlante(&self) -> bool {
        self.parlante.load(Ordering::Relaxed)
    }

    pub fn fijar_parlante(&self, parlante: bool) {
        self.lo_dejo.store(false, Ordering::Relaxed);
        self.parlante.store(parlante, Ordering::Relaxed);
    }

    pub fn llega_musica(&self) -> bool {
        self.llega_musica.load(Ordering::Relaxed)
    }

    /// Anota si el celular manda su sonido y devuelve lo que había. Al cambiar,
    /// el colchón se vacía: lo que llegó tarde no es del envío que empieza.
    pub fn fijar_llega_musica(&self, llega: bool) -> bool {
        let antes = self.llega_musica.swap(llega, Ordering::Relaxed);
        if antes != llega {
            *cerrojo(&self.colchon_musica) = Colchon::largo();
            self.envio.notify_one();
        }
        antes
    }

    /// Cada sesión empieza sin música y sin ningún «Parar»: si no, un celular
    /// que reconecta se apagaría solo.
    pub fn reiniciar_musica(&self) {
        self.parar_musica.store(0, Ordering::Relaxed);
        self.fijar_llega_musica(false);
        *cerrojo(&self.colchon_musica) = Colchon::largo();
    }

    /// Pide al celular que deje de enviar. El 0 es «ninguno»: se salta.
    pub fn parar_musica(&self) {
        let sube = |n: u16| Some(n.checked_add(1).unwrap_or(1));
        let _ = self.parar_musica.try_update(Ordering::Relaxed, Ordering::Relaxed, sube);
    }

    /// El celular pidió dejar de oír la PC.
    pub(crate) fn dejar_de_oir(&self) {
        self.fijar_parlante(false);
        self.lo_dejo.store(true, Ordering::Relaxed);
    }

    pub(crate) fn lo_dejo_el_celular(&self) -> bool {
        self.lo_dejo.load(Ordering::Relaxed)
    }

    /// Lo que hay que contarle al celular de su música: si suena y el último
    /// «Parar».
    pub(crate) fn recibe(&self) -> (bool, u16) {
        let sonando = self.llega_musica() && self.musica_sonando.load(Ordering::Relaxed);
        (sonando, self.parar_musica.load(Ordering::Relaxed))
    }

    pub(crate) fn fijar_musica_sonando(&self, sonando: bool) {
        self.musica_sonando.store(sonando, Ordering::Relaxed);
    }

    pub fn volumen_musica(&self) -> u8 {
        self.volumen_musica.load(Ordering::Relaxed)
    }

    /// Lo mueven la barra y las teclas del celular: gana lo último.
    pub fn fijar_volumen_musica(&self, volumen: u8) {
        self.volumen_musica.store(volumen.min(100), Ordering::Relaxed);
        self.volumen_movido.notify_one();
    }

    pub fn solo_celular(&self) -> bool {
        self.solo_celular.load(Ordering::Relaxed)
    }

    pub fn fijar_solo_celular(&self, solo: bool) {
        self.solo_celular.store(solo, Ordering::Relaxed);
    }

    /// Qué celular puede controlar esta PC; `None`, ninguno.
    pub fn permitir(&self, cual: Option<Huella>) {
        let antes = std::mem::replace(&mut *cerrojo(&self.permitido), cual);
        if antes != cual {
            self.permiso.notify_one();
        }
    }

    pub fn puede(&self, celular: &Huella) -> bool {
        cerrojo(&self.permitido).as_ref() == Some(celular)
    }

    /// Hace algo solo si ese celular puede. Mientras dura no se le puede quitar
    /// el permiso: al volver de [`Mezcla::permitir`] ya no sale nada más. Con una
    /// excepción: el salto en foobar2000 que ya había empezado, que no lo retiene
    /// porque su ventana puede tardar (`mando::saltar_en_su_ventana`).
    pub fn si_puede(&self, celular: &Huella, hacer: impl FnOnce()) {
        let permitido = cerrojo(&self.permitido);
        if permitido.as_ref() == Some(celular) {
            hacer();
        }
    }

    pub fn callada(&self) -> bool {
        self.callada.load(Ordering::Relaxed)
    }

    pub fn fijar_callada(&self, callada: bool) {
        self.callada.store(callada, Ordering::Relaxed);
    }

    /// Si se manda «Por app» en lugar de todo.
    pub fn por_app(&self) -> bool {
        cerrojo(&self.apps).por_app
    }

    pub fn fijar_por_app(&self, por_app: bool) {
        cerrojo(&self.apps).por_app = por_app;
        self.eleccion.notify_one();
    }

    /// Manda esa app al celular, o la deja en la PC.
    pub fn elegir_app(&self, id: u16, al_celular: bool) {
        let mut apps = cerrojo(&self.apps);
        if al_celular {
            apps.elegidas.insert(id);
        } else {
            apps.elegidas.remove(&id);
        }
        self.eleccion.notify_one();
    }

    /// Lo que pide el celular, de una vez.
    pub fn elegir(&self, por_app: bool, ids: &[u16]) {
        let mut apps = cerrojo(&self.apps);
        (apps.por_app, apps.elegidas) = (por_app, ids.iter().copied().collect());
        self.eleccion.notify_one();
    }

    pub fn elegidas(&self) -> BTreeSet<u16> {
        cerrojo(&self.apps).elegidas.clone()
    }

    /// Las apps que hay, marcadas como se quieren ahora, y lo fuerte que suenan.
    pub fn lista_de_apps(&self) -> Vec<(App, f32)> {
        let apps = cerrojo(&self.apps);
        let marcar = |(app, nivel): &(App, f32)| {
            (App { elegida: apps.elegidas.contains(&app.id), ..app.clone() }, *nivel)
        };
        apps.lista.iter().map(marcar).collect()
    }

    /// Lo que la última mirada al mezclador dejó listo.
    pub fn publicar_apps(&self, lista: Vec<(App, f32)>, tomas: Vec<Toma>) {
        let mut apps = cerrojo(&self.apps);
        (apps.lista, apps.tomas) = (lista, tomas);
    }

    pub fn publicar_rutas(&self, rutas: BTreeMap<u16, String>) {
        cerrojo(&self.apps).rutas = rutas;
    }

    pub fn ruta_de(&self, id: u16) -> Option<String> {
        cerrojo(&self.apps).rutas.get(&id).cloned()
    }

    /// Qué hay que capturar.
    pub fn fuente(&self) -> Fuente {
        let apps = cerrojo(&self.apps);
        if apps.por_app { Fuente::Apps(apps.tomas.clone()) } else { Fuente::Todo }
    }

    /// Lo que se acaba de mandar: entero y, en «Por app», cada una.
    pub fn anotar_ondas(&self, todo: [f32; 3], ritmos: [f32; 3], apps: &[(u16, [f32; 3])]) {
        let mut ondas = cerrojo(&self.ondas);
        (ondas.cuando, ondas.todo, ondas.ritmos) = (Some(Instant::now()), todo, ritmos);
        ondas.apps.clear();
        ondas.apps.extend_from_slice(apps);
    }

    /// Graves, medios y agudos de lo que se está mandando, y sus ritmos.
    pub fn onda_pc(&self) -> ([f32; 3], [f32; 3]) {
        let ondas = cerrojo(&self.ondas);
        if ondas.vigentes() { (ondas.todo, ondas.ritmos) } else { Default::default() }
    }

    /// Los de una app que se está capturando; `None` si no se captura.
    pub fn onda_app(&self, id: u16) -> Option<[f32; 3]> {
        let ondas = cerrojo(&self.ondas);
        let suyas = ondas.apps.iter().filter(|(app, _)| *app == id && ondas.vigentes()).map(|(_, b)| *b);
        suyas.reduce(|a, b| std::array::from_fn(|i| a[i].max(b[i])))
    }

    /// La ventana está dibujando los medidores de las apps.
    pub fn mirar(&self) {
        *cerrojo(&self.mirada) = Some(Instant::now());
    }

    pub fn mirando(&self) -> bool {
        cerrojo(&self.mirada).is_some_and(|t| t.elapsed() < MIRANDO)
    }

    /// Lo fuerte que suena ahora cada una, sin volver a mirar la lista.
    pub fn publicar_niveles(&self, niveles: &[(u16, f32)]) {
        for (app, nivel) in &mut cerrojo(&self.apps).lista {
            if let Some((_, nuevo)) = niveles.iter().find(|(id, _)| *id == app.id) {
                *nivel = *nuevo;
            }
        }
    }

    pub fn fijar_cable(&self, cable: bool) {
        self.cable.store(cable, Ordering::Relaxed);
    }

    /// Dónde suena ahora la voz.
    pub fn escucha(&self) -> Escucha {
        if self.modo() != Modo::Prueba && self.cable.load(Ordering::Relaxed) {
            Escucha::Apps
        } else {
            Escucha::Altavoces
        }
    }

    fn anotar_salida(&self, muestras: usize, retraso: Duration) {
        self.cifras.bloque.store(muestras as u64, Ordering::Relaxed);
        self.cifras.salida_us.store(retraso.as_micros() as u64, Ordering::Relaxed);
    }

    pub fn estado(&self) -> Estado {
        let c = &self.cifras;
        Estado {
            nivel: c.nivel.load(Ordering::Relaxed),
            objetivo: c.objetivo.load(Ordering::Relaxed),
            factor: f64::from_bits(c.factor.load(Ordering::Relaxed)),
            sonadas: c.sonadas.load(Ordering::Relaxed),
            perdidas: c.perdidas.load(Ordering::Relaxed),
            vacios: c.vacios.load(Ordering::Relaxed),
            bloque: c.bloque.load(Ordering::Relaxed),
            salida_ms: c.salida_us.load(Ordering::Relaxed) as f64 / 1000.0,
        }
    }
}

pub fn cerrojo<T>(dato: &Mutex<T>) -> MutexGuard<'_, T> {
    dato.lock().unwrap_or_else(|e| e.into_inner())
}

/// Como [`cerrojo`], sin esperar: `None` si lo tiene otro.
fn si_libre<T>(dato: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match dato.try_lock() {
        Ok(libre) => Some(libre),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Llama a `paso` cada `periodo` hasta que se pida el fin. Si el hilo se
/// atrasa, los pasos pendientes salen seguidos.
pub fn a_compas(mezcla: &Mezcla, periodo: Duration, mut paso: impl FnMut()) {
    let mut proximo = Instant::now();
    while !mezcla.fin.load(Ordering::Relaxed) {
        paso();
        proximo += periodo;
        thread::sleep(proximo.saturating_duration_since(Instant::now()));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_medidor_sigue_a_la_voz_y_calla_en_silencio_o_sin_nada_nuevo() {
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let medir = mezcla.medidor();
        let sonar = |fuerte: f32| cerrojo(&mezcla.muestras).anotar(&vec![fuerte; 4800], 48_000);
        assert_eq!(medir(), 0);
        sonar(1.0);
        assert_eq!(medir(), 100);
        assert_eq!(medir(), 0, "lo viejo no cuenta");
        // −28 dB: la mitad de la escala.
        sonar(0.0398);
        assert_eq!(medir(), 50);
        sonar(0.001);
        assert_eq!(medir(), 0);
        // En silencio la voz se sigue anotando para la ventana.
        mezcla.fijar_modo(Modo::Silenciado);
        sonar(1.0);
        assert_eq!(medir(), 0);
    }
}
