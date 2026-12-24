//! El motor de la PC: recibe, ordena y hace sonar.

pub mod acople;
pub mod clave;
pub mod consola;
pub mod fichas;
pub mod filtros;
pub mod instalar;
pub mod motor;
pub mod prioridad;
pub mod recepcion;
pub mod red;
mod reproductor;
mod salida;
pub mod ventana;

/// Lo que hay que elegir como micrófono en las aplicaciones.
pub const CABLE_SALIDA: &str = "CABLE Output";

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use audio::colchon::Colchon;
use enlace::estado::{Escucha, Modo};
use enlace::voz::{Campos, Voz};

pub use crate::reproductor::{Reproductor, Testigo};
pub use crate::salida::{CABLE, Destino, Salida, abrir, por_defecto, salidas};

/// Cada cuánto sale una trama.
pub const TRAMA: Duration = Duration::from_millis(10);

/// Donde viven la clave, la lista de confianza y los ajustes.
pub fn carpeta() -> Result<PathBuf, &'static str> {
    let programa = std::env::current_exe().ok();
    let variable = |nombre| std::env::var_os(nombre);
    carpeta_de(programa.as_deref(), variable("LOCALAPPDATA"), variable("COMPUTERNAME"), variable("USERNAME"))
}

/// Con `portable.txt` junto al programa todo queda en `datos\`, a su lado, en
/// una subcarpeta por PC y usuario: la clave va cifrada para un usuario de
/// Windows y en otra PC no se podría abrir.
fn carpeta_de(
    programa: Option<&Path>,
    local: Option<OsString>,
    equipo: Option<OsString>,
    usuario: Option<OsString>,
) -> Result<PathBuf, &'static str> {
    let junto = programa.and_then(Path::parent);
    if let Some(junto) = junto.filter(|c| c.join("portable.txt").is_file()) {
        let mut de_quien = equipo.ok_or("falta COMPUTERNAME")?;
        de_quien.push("-");
        de_quien.push(usuario.ok_or("falta USERNAME")?);
        return Ok(junto.join("datos").join(de_quien));
    }
    Ok(PathBuf::from(local.ok_or("falta LOCALAPPDATA")?).join("RustWaves"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(programa: &Path, equipo: &str) -> PathBuf {
        carpeta_de(Some(programa), Some("local".into()), Some(equipo.into()), Some("ana".into())).unwrap()
    }

    #[test]
    fn la_portable_guarda_junto_al_programa_y_cada_pc_lo_suyo() {
        let raiz = std::env::temp_dir().join(format!("rustwaves-portable-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let programa = raiz.join("rustwaves.exe");

        assert_eq!(de(&programa, "CASA"), Path::new("local").join("RustWaves"), "instalada");

        std::fs::write(raiz.join("portable.txt"), "").unwrap();
        assert_eq!(de(&programa, "CASA"), raiz.join("datos").join("CASA-ana"));
        assert_ne!(de(&programa, "OTRA"), de(&programa, "CASA"));
        std::fs::remove_dir_all(&raiz).unwrap();
    }
}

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
    voz: AtomicU32,
    /// La salida es el cable virtual: la voz llega a las aplicaciones.
    cable: AtomicBool,
    /// Lo último que sonó, para dibujarlo.
    pub muestras: Mutex<Muestras>,
    /// Lo que pase antes no se cuenta.
    calentamiento: Duration,
    cifras: Cifras,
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
}

impl Mezcla {
    pub fn nueva(calentamiento: Duration) -> Mezcla {
        Mezcla {
            inicio: Instant::now(),
            colchon: Mutex::new(Colchon::nuevo()),
            fin: AtomicBool::new(false),
            salida_rota: AtomicBool::new(false),
            fallo_salida: Mutex::new(None),
            modo: AtomicU8::new(Modo::Vivo as u8),
            senal: AtomicU8::new(0),
            voz: AtomicU32::new(Voz::default().empacar()),
            cable: AtomicBool::new(false),
            muestras: Mutex::default(),
            calentamiento,
            cifras: Cifras::default(),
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
        Voz::desempacar(self.voz.load(Ordering::Relaxed)).unwrap_or_default()
    }

    pub fn fijar_voz(&self, voz: Voz) {
        self.voz.store(voz.empacar(), Ordering::Relaxed);
    }

    /// Aplica un cambio sin que se pisen la ventana y el celular. Devuelve cómo
    /// queda.
    pub fn ajustar(&self, pedida: Voz, campos: Campos) -> Voz {
        let cambiar = |n| Voz::desempacar(n).unwrap_or_default().aplicar(pedida, campos);
        let antes = self.voz.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(cambiar(n).empacar()));
        cambiar(antes.unwrap_or_else(|n| n))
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
