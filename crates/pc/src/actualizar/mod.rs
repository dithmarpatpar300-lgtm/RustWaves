//! Buscar versiones nuevas en la PC: cuándo, con qué y lo que se recuerda.
//! Va en su propio hilo y no toca el sonido.

mod copia;
mod red;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use novedad::{
    Aviso, MAX_TEXTO, Memoria, Novedad, Version, claves, coincide, decidir, direccion, direccion_de, leer, recordar,
};

pub use copia::{Copia, SETUP, copia_de};
#[cfg(windows)]
pub(crate) use copia::misma_ruta;
#[cfg(windows)]
pub(crate) use red::leer_hasta;
pub use red::{Curl, Red, SinRed};

use crate::cerrojo;

/// Donde el programa dice su versión al mostrar su ventana: quien acaba de
/// actualizarlo sabe así que abrió bien.
pub const ABIERTO: &str = "abierto.txt";
const MEMORIA: &str = "novedades.txt";
/// El último `version.txt` que ofreció algo: se vuelve a comprobar al abrir.
pub const ANUNCIADA: &str = "anunciada.txt";
/// Donde se baja la versión nueva, dentro de los datos.
pub const DESCARGAS: &str = "descargas";
/// La versión que se mandó instalar, hasta que la persona vea cómo fue. Quien
/// hace el cambio le añade [`PROBADA`] cuando llega a abrir la nueva.
const INTENTO: &str = "intento.txt";
const PROBADA: &str = "probada";

/// Apunta, en los datos de `carpeta`, que se va a probar a abrir la nueva. Sin
/// un intento anotado no hay nada que apuntar.
pub fn anotar_prueba(carpeta: &Path) {
    let ruta = carpeta.join(INTENTO);
    if let Some(version) = std::fs::read_to_string(&ruta).ok().and_then(|t| t.lines().next().map(str::to_string)) {
        let _ = std::fs::write(ruta, format!("{version}\n{PROBADA}"));
    }
}
/// Si en este rato el instalador no cerró el programa, no llegó a instalar.
const PACIENCIA: Duration = Duration::from_secs(60);
/// Lo que se espera tras abrir antes de buscar, y cada cuánto se mira luego.
const AL_ABRIR: Duration = Duration::from_secs(60);
const DESPUES: Duration = Duration::from_secs(60 * 60);

/// Segundos desde 1970.
pub fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// Escribe aparte y renombra: queda lo viejo o lo nuevo, nunca a medias.
fn escribir(ruta: &Path, datos: &[u8]) -> std::io::Result<()> {
    let temporal = ruta.with_extension("tmp");
    let mut archivo = std::fs::File::create(&temporal)?;
    archivo.write_all(datos)?;
    archivo.sync_all()?;
    drop(archivo);
    std::fs::rename(temporal, ruta)
}

/// Lo que la ventana enseña.
#[derive(Debug, Clone, Default)]
pub struct Vista {
    pub memoria: Memoria,
    /// La persona ha pedido buscar y aún no hay respuesta.
    pub buscando: bool,
    /// Lo último que se supo.
    pub aviso: Option<Aviso>,
    /// La búsqueda que pidió la persona no llegó.
    pub sin_red: bool,
    pub cambio: Cambio,
    /// Cuál fue el último pedido: la respuesta a uno anterior ya no vale.
    turno: u64,
    /// Lo mismo para las actualizaciones.
    turno_cambio: u64,
    /// La persona ya dijo que sí aunque se corte el sonido.
    aunque_corte: bool,
}

/// Cómo va, o cómo fue, la actualización que pidió la persona.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Cambio {
    #[default]
    Ninguno,
    Bajando {
        van: u64,
        total: u64,
    },
    /// Ya bajada y comprobada, pero mientras tanto empezó algo que se
    /// cortaría: se vuelve a preguntar.
    Espera,
    /// Comprobado: se pide permiso y se instala.
    Instalando,
    /// No llegó entera o no es la anunciada: sigue la de antes.
    Fallo,
    /// Llegó bien, pero el instalador no llegó a instalarla.
    NoInstalo,
    /// En la carpeta de la portable no hay sitio o no se puede escribir.
    SinSitio,
    /// La nueva ya abrió, con lo que trae.
    Hecho(Option<Novedad>),
    /// La nueva no abrió y volvió la de antes.
    Volvio,
}

impl Vista {
    /// La versión por la que hay que poner el punto.
    pub fn nueva(&self, instalada: Version) -> Option<Version> {
        self.memoria.nueva(instalada)
    }

    /// Si aún se espera la respuesta a ese pedido.
    fn espera(&self, turno: u64) -> bool {
        self.buscando && self.turno == turno
    }
}

/// Lo que comparten la ventana y el hilo. Lo que la ventana cambia queda hecho
/// al momento, aunque haya una búsqueda esperando a la red.
struct Comun {
    carpeta: PathBuf,
    vista: Mutex<Vista>,
}

impl Comun {
    fn vista(&self) -> MutexGuard<'_, Vista> {
        cerrojo(&self.vista)
    }

    fn guardar(&self, memoria: &Memoria) {
        let _ = escribir(&self.carpeta.join(MEMORIA), memoria.a_texto().as_bytes());
    }

    /// Anota un pedido de la persona y devuelve cuál es.
    fn pedir(&self) -> u64 {
        let mut vista = self.vista();
        vista.turno += 1;
        (vista.buscando, vista.sin_red) = (true, false);
        vista.turno
    }

    /// Corta la búsqueda o la descarga.
    fn cancelar(&self) {
        let mut vista = self.vista();
        vista.buscando = false;
        if matches!(vista.cambio, Cambio::Bajando { .. } | Cambio::Espera) {
            vista.cambio = Cambio::Ninguno;
        }
    }

    /// Deja la descarga a la vista al momento, antes de que el hilo la tome.
    fn pedir_cambio(&self, aunque_corte: bool) {
        let mut vista = self.vista();
        vista.turno_cambio += 1;
        (vista.cambio, vista.aunque_corte) = (Cambio::Bajando { van: 0, total: 0 }, aunque_corte);
    }

    /// La persona ya vio cómo fue.
    fn entendido(&self) {
        self.vista().cambio = Cambio::Ninguno;
        let _ = std::fs::remove_file(self.carpeta.join(INTENTO));
    }

    fn automatica(&self, sola: bool) {
        let mut vista = self.vista();
        vista.memoria.buscar_sola = sola;
        self.guardar(&vista.memoria);
    }

    fn omitir(&self) {
        let mut vista = self.vista();
        vista.memoria.omitir();
        if let Some(Aviso::Hay { omitida, .. }) = &mut vista.aviso {
            *omitida = true;
        }
        self.guardar(&vista.memoria);
    }
}

/// Lo que hace el hilo, sin el hilo: así se prueba.
struct Nucleo<R> {
    red: R,
    claves: [[u8; 32]; 2],
    instalada: Version,
    paciencia: Duration,
    /// Lo que se baja para actualizar esta copia.
    archivo: &'static str,
    /// Si cerrar ahora cortaría algún sonido o un envío.
    en_uso: Box<dyn Fn() -> bool + Send>,
    /// Si algún proceso está cambiando el programa.
    en_marcha: Box<dyn Fn() -> bool + Send>,
    comun: Arc<Comun>,
}

impl<R: Red> Nucleo<R> {
    fn nuevo(red: R, claves: [[u8; 32]; 2], instalada: Version, carpeta: PathBuf) -> Nucleo<R> {
        let texto = std::fs::read_to_string(carpeta.join(MEMORIA)).unwrap_or_default();
        let mut memoria = Memoria::de_texto(&texto);
        let guardado = std::fs::read(carpeta.join(ANUNCIADA)).unwrap_or_default();
        let aviso = recordar(&mut memoria, &guardado, &claves, instalada);
        let mut vista = Vista { memoria, aviso, ..Vista::default() };
        let anotado = std::fs::read_to_string(carpeta.join(INTENTO)).unwrap_or_default();
        let mut lineas = anotado.lines();
        if let Some(intento) = lineas.next().and_then(|l| l.parse::<Version>().ok()) {
            vista.cambio = if instalada >= intento {
                Cambio::Hecho(leer(&guardado, &claves).ok().filter(|n| n.version == instalada))
            } else if lineas.next() == Some(PROBADA) {
                Cambio::Volvio
            } else {
                // No se llegó a probar la nueva: no se le echa la culpa.
                Cambio::NoInstalo
            };
        }
        let comun = Arc::new(Comun { carpeta, vista: Mutex::new(vista) });
        let (en_uso, en_marcha) = (Box::new(|| false), Box::new(|| false));
        Nucleo { red, claves, instalada, paciencia: PACIENCIA, archivo: SETUP, en_uso, en_marcha, comun }
    }

    /// Baja lo anunciado, lo comprueba y pide con `lanzar` que se instale.
    /// `lanzar` recibe el archivo; si no puede, dice en qué queda.
    fn actualizar(&self, lanzar: &mut Lanzar) {
        let turno = {
            let vista = self.comun.vista();
            // Cancelada antes de empezar.
            if !matches!(vista.cambio, Cambio::Bajando { .. }) {
                return;
            }
            vista.turno_cambio
        };
        let fin = self.bajar_e_instalar(turno, lanzar);
        let mut vista = self.comun.vista();
        // Si mientras tanto la persona pidió otra, manda esa.
        if vista.turno_cambio == turno {
            vista.cambio = fin;
        }
    }

    /// Deja de anotar el intento, salvo que otra ventana esté actualizando.
    fn olvidar_intento(&self) {
        if !(self.en_marcha)() {
            let _ = std::fs::remove_file(self.comun.carpeta.join(INTENTO));
        }
    }

    fn bajar_e_instalar(&self, turno: u64, lanzar: &mut Lanzar) -> Cambio {
        // Si la persona canceló, la vista ya no dice «bajando» de este pedido.
        let sigue = |vista: &Vista| vista.turno_cambio == turno && matches!(vista.cambio, Cambio::Bajando { .. });
        let nombre = self.archivo;
        let (version, anunciado) = match &self.comun.vista().aviso {
            Some(Aviso::Hay { novedad, .. }) => {
                (novedad.version, novedad.archivos.iter().find(|a| a.nombre == nombre).cloned())
            }
            _ => return Cambio::Ninguno,
        };
        let Some(anunciado) = anunciado else { return Cambio::Fallo };
        let carpeta = self.comun.carpeta.join(DESCARGAS);
        let (parte, entero) = (carpeta.join(format!("{nombre}.parte")), carpeta.join(nombre));
        let _ = std::fs::create_dir_all(&carpeta);
        let _ = std::fs::remove_file(&parte);
        let total = anunciado.tamano;
        let es_lo_anunciado = |ruta: &Path| std::fs::read(ruta).is_ok_and(|datos| coincide(&anunciado, &datos));
        // Lo ya bajado que sigue siendo lo anunciado no se baja otra vez.
        if !es_lo_anunciado(&entero) {
            let llegado = self.red.bajar_a(&direccion_de(version, nombre), &parte, total, &mut |van| {
                let mut vista = self.comun.vista();
                let seguir = sigue(&vista);
                if seguir {
                    vista.cambio = Cambio::Bajando { van, total };
                }
                seguir
            });
            let cancelado = !sigue(&self.comun.vista());
            let bien = llegado.is_ok()
                && !cancelado
                && es_lo_anunciado(&parte)
                && std::fs::rename(&parte, &entero).is_ok();
            if !bien {
                let _ = std::fs::remove_file(&parte);
                return if cancelado { Cambio::Ninguno } else { Cambio::Fallo };
            }
        }
        // Se pregunta sin el cerrojo puesto, y bajo él se decide: después de
        // «instalando» ya no se puede cancelar.
        let corta = (self.en_uso)();
        {
            let mut vista = self.comun.vista();
            if !sigue(&vista) {
                return Cambio::Ninguno;
            }
            if corta && !vista.aunque_corte {
                return Cambio::Espera;
            }
            if std::fs::write(self.comun.carpeta.join(INTENTO), version.to_string()).is_err() {
                return Cambio::Fallo;
            }
            vista.cambio = Cambio::Instalando;
        }
        if let Err(queda) = lanzar(&entero) {
            self.olvidar_intento();
            return queda;
        }
        // Este programa se cierra para que lo cambien; si sigue cuando ya nadie
        // lo está cambiando, no se instaló.
        thread::sleep(self.paciencia);
        while (self.en_marcha)() {
            thread::sleep(self.paciencia.min(Duration::from_secs(1)));
        }
        self.olvidar_intento();
        Cambio::NoInstalo
    }

    /// Si ya toca buscar sin que nadie lo pida.
    fn sola(&self, ahora: u64) {
        if self.comun.vista().memoria.toca(ahora) {
            self.buscar(ahora, None);
        }
    }

    fn a_mano(&self, ahora: u64, turno: u64) {
        self.buscar(ahora, Some(turno));
    }

    /// `pedido` es el turno de la persona; sin él es la búsqueda de cada día,
    /// que no toca lo que la persona esté esperando.
    fn buscar(&self, ahora: u64, pedido: Option<u64>) {
        // Un pedido cancelado o repetido ya no sale a la red.
        if pedido.is_some_and(|turno| !self.comun.vista().espera(turno)) {
            return;
        }
        let llegado = self.red.bajar(direccion(), MAX_TEXTO);
        let mut vista = self.comun.vista();
        vista.memoria.intento = ahora;
        // Si la persona canceló mientras llegaba, no se le enseña.
        if pedido.is_none_or(|turno| vista.espera(turno)) {
            match llegado {
                Ok(texto) => {
                    let aviso = decidir(&mut vista.memoria, leer(&texto, &self.claves), self.instalada);
                    // Sin que nadie buscara, una respuesta mala no quita lo que había.
                    if pedido.is_some() || aviso != Aviso::NoValida {
                        vista.memoria.ultima = ahora;
                        if matches!(aviso, Aviso::Hay { .. }) {
                            let _ = escribir(&self.comun.carpeta.join(ANUNCIADA), &texto);
                        }
                        (vista.aviso, vista.sin_red) = (Some(aviso), false);
                    }
                }
                Err(SinRed) => vista.sin_red |= pedido.is_some(),
            }
            if pedido.is_some() {
                vista.buscando = false;
            }
        }
        self.comun.guardar(&vista.memoria);
    }
}

/// Lo que la ventana usa para buscar; una de mentira sirve para probarla.
pub trait Busqueda {
    fn vista(&self) -> Vista;
    fn copia(&self) -> Copia;
    fn buscar(&self);
    fn cancelar(&self);
    /// Si se busca una vez al día.
    fn automatica(&self, sola: bool);
    fn omitir(&self);
    /// Baja e instala la versión anunciada. Sin `aunque_corte`, si al acabar de
    /// bajar se cortaría algo se queda en [`Cambio::Espera`].
    fn actualizar(&self, aunque_corte: bool);
    /// La persona ya vio cómo fue la actualización.
    fn entendido(&self);
}

enum Pedido {
    Buscar(u64),
    Actualizar,
}

/// Pone en marcha el cambio con el archivo ya comprobado; si no puede, dice en
/// qué queda.
type Lanzar<'a> = dyn FnMut(&Path) -> Result<(), Cambio> + 'a;

/// En qué queda una portable que no pudo dejar puesta la nueva.
#[cfg(any(windows, test))]
fn queda_de(fallo: &std::io::Error) -> Cambio {
    use std::io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem, StorageFull};
    match fallo.kind() {
        StorageFull | PermissionDenied | ReadOnlyFilesystem => Cambio::SinSitio,
        _ => Cambio::NoInstalo,
    }
}

/// La instalada pide permiso; la portable deja el programa nuevo al lado.
fn lanzar(copia: Copia, archivo: &Path) -> Result<(), Cambio> {
    #[cfg(windows)]
    match copia {
        Copia::Instalada => crate::instalar::pedir_actualizacion().map_err(|_| Cambio::Ninguno),
        Copia::Portable => crate::instalar::lanzar_relevo(archivo).map_err(|e| queda_de(&e)),
        Copia::Msi | Copia::Suelta => Err(Cambio::Ninguno),
    }
    // En Linux todo se actualiza desde la página.
    #[cfg(not(windows))]
    {
        let _ = (copia, archivo);
        Err(Cambio::Ninguno)
    }
}

pub struct Actualizador {
    comun: Arc<Comun>,
    copia: Copia,
    pedidos: Sender<Pedido>,
}

impl Actualizador {
    /// `None` si este programa no lleva claves: no hay nada que creer.
    /// `avisar` se llama cuando llega algo; `en_uso` dice si cerrar ahora
    /// cortaría algún sonido o un envío.
    pub fn nuevo(
        carpeta: PathBuf,
        en_uso: Box<dyn Fn() -> bool + Send>,
        avisar: Box<dyn Fn() + Send>,
    ) -> Option<Actualizador> {
        let mut nucleo = Nucleo::nuevo(Curl, claves()?, Version::ESTA, carpeta);
        let copia = crate::plataforma::copia();
        nucleo.archivo = copia.archivo().unwrap_or(SETUP);
        nucleo.en_uso = en_uso;
        #[cfg(windows)]
        {
            nucleo.en_marcha = Box::new(crate::instalar::actualizando);
        }
        let comun = nucleo.comun.clone();
        let (pedidos, llegan) = mpsc::channel();
        thread::spawn(move || {
            let mut espera = AL_ABRIR;
            loop {
                match llegan.recv_timeout(espera) {
                    Ok(Pedido::Buscar(turno)) => nucleo.a_mano(ahora(), turno),
                    Ok(Pedido::Actualizar) => nucleo.actualizar(&mut |archivo| lanzar(copia, archivo)),
                    Err(RecvTimeoutError::Timeout) => {
                        nucleo.sola(ahora());
                        espera = DESPUES;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                avisar();
            }
        });
        Some(Actualizador { comun, copia, pedidos })
    }
}

impl Busqueda for Actualizador {
    fn vista(&self) -> Vista {
        self.comun.vista().clone()
    }

    fn copia(&self) -> Copia {
        self.copia
    }

    fn buscar(&self) {
        let turno = self.comun.pedir();
        let _ = self.pedidos.send(Pedido::Buscar(turno));
    }

    fn actualizar(&self, aunque_corte: bool) {
        self.comun.pedir_cambio(aunque_corte);
        let _ = self.pedidos.send(Pedido::Actualizar);
    }

    fn entendido(&self) {
        self.comun.entendido();
    }

    fn cancelar(&self) {
        self.comun.cancelar();
    }

    fn automatica(&self, sola: bool) {
        self.comun.automatica(sola);
    }

    fn omitir(&self) {
        self.comun.omitir();
    }
}

#[cfg(test)]
pub(crate) mod pruebas;
