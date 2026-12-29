//! La música de Windows, por sus avisos, y sus volúmenes. Todo en un hilo que se
//! abre cuando el celular mira y se acaba cuando deja de mirar.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use enlace::control::{Fuente, MAX_MEDIOS, Medio, Orden, Volumen};
use enlace::sesion::MAX_CARATULA;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Reproductor,
    GlobalSystemMediaTransportControlsSessionManager as Gestor,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Propiedades,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Marcha,
};
use windows::Storage::Streams::{
    Buffer, DataReader, InMemoryRandomAccessStream, InputStreamOptions,
};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
use windows::core::{HSTRING, Result as Hecho};

use super::foobar;
use super::{
    Barras, Encargo, Pedido, Pedir, Sonando, al_celular, cabe, escoger, legible, mover_programa, saltar_en_su_ventana,
    se_empieza,
};
use crate::cerrojo;
use crate::controles::{es_rustwaves, este_archivo};
use crate::porapp::{Mezclador, Sesiones, copiado};

/// Lo que se le cree a un salto si el programa no cuenta su sitio nuevo.
const SALTO_VALE: Duration = Duration::from_secs(10);
/// Cada cuánto se miran los volúmenes, y si algo suena.
const VOLUMENES: Duration = Duration::from_millis(250);
/// Cada cuánto se mira por dónde va foobar2000, que no avisa.
const FOOBAR: Duration = Duration::from_secs(1);
/// Lo que se espera a que Windows entregue sus controles, y una carátula.
const PLAZO: Duration = Duration::from_secs(2);
/// Una carátula que tarda más que esto se quedó colgada en el programa: las
/// llamadas con las que empieza no tienen plazo.
const COLGADA: Duration = Duration::from_secs(3);
/// Una imagen que pase de esto se queda sin leer.
const MAX_IMAGEN: u64 = 8 * 1024 * 1024;
const MAX_LADO: u32 = 8192;
/// Los tamaños que se prueban hasta que quepa.
const LADOS: [u32; 3] = [320, 240, 160];
/// Lo que ya se oye en el medidor de la salida (-80 dB).
const SE_OYE: f32 = 0.0001;
/// De 1601, donde empieza la hora de Windows, a 1970.
const DESDE_1601: Duration = Duration::from_secs(11_644_473_600);
/// Si el programa no dice nada que se pueda leer.
const SIN_NOMBRE: &str = "Audio";

enum Suceso {
    Pedido(Pedido),
    /// Se abrió o se cerró un programa con música.
    Programas,
    /// Cambió algo que se vuelve a leer entero.
    Cambio,
    Datos(u16, Hecho<Propiedades>),
    /// Ese programa movió su canción a esos milisegundos; se le pidió entonces.
    Salto(u16, u32, Instant),
    /// La imagen de esa canción; `None` si no se pudo.
    Caratula(u32, Option<Vec<u8>>),
}

pub fn abrir(encargo: Encargo, vivo: Arc<()>) -> Pedir {
    let (a, llegan) = mpsc::channel();
    let suyo = a.clone();
    let hilo = move || {
        correr(encargo, suyo, &llegan);
        drop(vivo);
    };
    // Si no hay hilo, la foto se queda vacía y al celular no se le cuenta nada.
    let _ = thread::Builder::new().name("mando".into()).spawn(hilo);
    Box::new(move |pedido| {
        let _ = a.send(Suceso::Pedido(pedido));
    })
}

fn correr(encargo: Encargo, avisan: Sender<Suceso>, llegan: &Receiver<Suceso>) {
    // SAFETY: COM se abre en este hilo, que no tiene ventanas.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut mirador = Mirador::nuevo(encargo, avisan);
    loop {
        let suceso = match mirador.proxima {
            Some(cuando) => llegan.recv_timeout(cuando.saturating_duration_since(Instant::now())),
            None => llegan.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match suceso {
            Ok(primero) => {
                // Un cambio de canción llega en varios avisos: se cuenta una vez.
                for suceso in std::iter::once(primero).chain(llegan.try_iter()) {
                    if matches!(suceso, Suceso::Pedido(Pedido::Cerrar)) {
                        return;
                    }
                    mirador.atender(suceso);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        mirador.publicar();
    }
}

/// Espera a que Windows termine, pero no más allá de `fin`.
fn esperar<T: 'static>(
    fin: Instant,
    empezar: impl FnOnce(Box<dyn FnOnce(Hecho<T>) + Send>) -> Hecho<()>,
) -> Option<T> {
    struct Pasa<T>(T);
    // SAFETY: lo que entregan estas llamadas son objetos de Windows que valen en
    // cualquier hilo (ágiles); aquí solo pasan del que termina al que espera.
    unsafe impl<T> Send for Pasa<T> {}

    let (a, llega) = mpsc::channel::<Pasa<Hecho<T>>>();
    empezar(Box::new(move |hecho| {
        let _ = a.send(Pasa(hecho));
    }))
    .ok()?;
    llega.recv_timeout(fin.saturating_duration_since(Instant::now())).ok()?.0.ok()
}

#[derive(Clone, Default)]
struct Datos {
    titulo: String,
    artista: String,
    /// De donde sale la carátula, si trae.
    con_imagen: Option<Propiedades>,
}

/// Un programa con música, con sus avisos puestos mientras exista.
struct Oido {
    id: u16,
    aumid: String,
    nombre: String,
    datos: Datos,
    /// A dónde se le hizo saltar, y cuándo: hay programas que tardan en decirlo.
    salto: Option<(u32, Instant)>,
    reproductor: Reproductor,
    /// Solo en foobar2000: por dónde va, sacado de su ventana.
    reloj: Option<foobar::Reloj>,
    avisos: [Option<i64>; 3],
}

impl Oido {
    fn nuevo(id: u16, aumid: String, nombre: String, datos: Datos, reproductor: Reproductor, a: &Sender<Suceso>) -> Oido {
        let (de_datos, de_marcha, de_linea) = (a.clone(), a.clone(), a.clone());
        let avisos = [
            reproductor.MediaPropertiesChanged(&TypedEventHandler::new(move |quien: windows::core::Ref<Reproductor>, _| {
                if let Some(quien) = quien.as_ref() {
                    pedir_datos(id, quien, &de_datos);
                }
                Ok(())
            })),
            reproductor.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                let _ = de_marcha.send(Suceso::Cambio);
                Ok(())
            })),
            reproductor.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = de_linea.send(Suceso::Cambio);
                Ok(())
            })),
        ]
        .map(Result::ok);
        pedir_datos(id, &reproductor, a);
        let reloj = foobar::es_foobar(&aumid).then(foobar::Reloj::default);
        Oido { id, aumid, nombre, datos, salto: None, reproductor, reloj, avisos }
    }

    fn suena(&self) -> bool {
        self.marcha() == Some(Marcha::Playing)
    }

    fn marcha(&self) -> Option<Marcha> {
        self.reproductor.GetPlaybackInfo().ok()?.PlaybackStatus().ok()
    }

    /// Lo que se controla, con los botones que el programa permite.
    fn sonando(&self, caratula: u16, ahora: Instant) -> Option<Sonando> {
        let info = self.reproductor.GetPlaybackInfo().ok()?;
        let suena = info.PlaybackStatus().ok()? == Marcha::Playing;
        let botones = info.Controls().ok()?;
        let (de_windows, de_su_ventana) = (self.linea(), self.de_su_ventana(ahora));
        let (va, dura, edad) = de_su_ventana.or(de_windows).unwrap_or_default();
        let marca = ahora.checked_sub(edad);
        let (va, marca) = match self.salto {
            Some((ms, cuando)) if marca < Some(cuando) && ahora < cuando + SALTO_VALE => (ms, Some(cuando)),
            _ => (va, marca),
        };
        let medio = Medio {
            id: self.id,
            suena,
            pausa: if suena { botones.IsPauseEnabled() } else { botones.IsPlayEnabled() }.unwrap_or(false),
            anterior: botones.IsPreviousEnabled().unwrap_or(false),
            siguiente: botones.IsNextEnabled().unwrap_or(false),
            salta: dura != 0 && (de_su_ventana.is_some() || botones.IsPlaybackPositionEnabled().unwrap_or(false)),
            caratula,
            va,
            dura,
            programa: self.nombre.clone(),
            titulo: self.datos.titulo.clone(),
            artista: self.datos.artista.clone(),
        };
        Some(Sonando { medio, marca })
    }

    /// Como `linea`, si el programa no se lo dice a Windows y se sabe leer.
    fn de_su_ventana(&self, ahora: Instant) -> Option<(u32, u32, Duration)> {
        let reloj = self.reloj.as_ref()?;
        // Con un complemento sí lo dice, y mejor.
        if self.linea().is_some_and(|(_, dura, _)| dura != 0) {
            return None;
        }
        reloj.leer(ahora)
    }

    /// Lo que hay que pedirle a Windows para ir a `ms`, si el programa deja; no
    /// más allá de lo que dura.
    fn sitio(&self, ms: u32) -> Option<i64> {
        let (_, dura, _) = self.linea()?;
        let deja = self.reproductor.GetPlaybackInfo().ok()?.Controls().ok()?.IsPlaybackPositionEnabled().ok()?;
        let desde = self.reproductor.GetTimelineProperties().ok()?.StartTime().ok()?.Duration;
        (deja && dura != 0).then_some(desde + i64::from(ms.min(dura)) * 10_000)
    }

    /// Por dónde iba, cuánto dura y hace cuánto que el programa lo dijo.
    fn linea(&self) -> Option<(u32, u32, Duration)> {
        let linea = self.reproductor.GetTimelineProperties().ok()?;
        let desde = linea.StartTime().ok()?.Duration;
        let en_ms = |t: i64| u32::try_from((t - desde).max(0) / 10_000).unwrap_or(u32::MAX);
        let (va, dura) = (en_ms(linea.Position().ok()?.Duration), en_ms(linea.EndTime().ok()?.Duration));
        let marca = u64::try_from(linea.LastUpdatedTime().ok()?.UniversalTime).ok()?;
        let hoy = SystemTime::now().duration_since(UNIX_EPOCH).ok()? + DESDE_1601;
        let edad = hoy.saturating_sub(Duration::from_nanos(marca.saturating_mul(100)));
        // Sin marca saldría de 1601.
        let edad = if edad > Duration::from_secs(86_400) { Duration::ZERO } else { edad };
        Some((va, dura, edad))
    }
}

impl Drop for Oido {
    fn drop(&mut self) {
        let [datos, marcha, linea] = self.avisos;
        let _ = datos.map(|a| self.reproductor.RemoveMediaPropertiesChanged(a));
        let _ = marcha.map(|a| self.reproductor.RemovePlaybackInfoChanged(a));
        let _ = linea.map(|a| self.reproductor.RemoveTimelinePropertiesChanged(a));
    }
}

/// El título y lo demás llegan cuando el programa conteste: no se le espera.
fn pedir_datos(id: u16, reproductor: &Reproductor, a: &Sender<Suceso>) {
    let a = a.clone();
    let listo = move |hecho| {
        let _ = a.send(Suceso::Datos(id, hecho));
    };
    let _ = reproductor.TryGetMediaPropertiesAsync().and_then(|pedido| pedido.when(listo));
}

/// Los controles de Windows, con los avisos de qué programas hay.
struct Musica {
    gestor: Gestor,
    /// Cómo se llama el archivo de este programa, para no contarse a sí mismo.
    este: String,
    avisos: [Option<i64>; 2],
}

impl Musica {
    fn abrir(a: &Sender<Suceso>) -> Option<Musica> {
        let gestor = esperar(Instant::now() + PLAZO, |listo| Gestor::RequestAsync()?.when(listo))?;
        let (de_programas, de_actual) = (a.clone(), a.clone());
        let avisos = [
            gestor.SessionsChanged(&TypedEventHandler::new(move |_, _| {
                let _ = de_programas.send(Suceso::Programas);
                Ok(())
            })),
            gestor.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                let _ = de_actual.send(Suceso::Cambio);
                Ok(())
            })),
        ]
        .map(Result::ok);
        Some(Musica { gestor, este: este_archivo(), avisos })
    }

    /// Los de la PC. RustWaves también pone los suyos, pero son los del celular:
    /// contárselos sería enseñarle su propia música como si sonara aquí.
    fn abiertos(&self) -> Vec<(String, Reproductor)> {
        let Ok(lista) = self.gestor.GetSessions() else { return Vec::new() };
        (0..lista.Size().unwrap_or(0))
            .filter_map(|i| lista.GetAt(i).ok())
            .filter_map(|r| Some((r.SourceAppUserModelId().ok()?.to_string(), r)))
            .filter(|(aumid, _)| !es_rustwaves(aumid, &self.este))
            .collect()
    }

    fn el_de_windows(&self) -> Option<String> {
        Some(self.gestor.GetCurrentSession().ok()?.SourceAppUserModelId().ok()?.to_string())
    }
}

impl Drop for Musica {
    fn drop(&mut self) {
        let [programas, actual] = self.avisos;
        let _ = programas.map(|a| self.gestor.RemoveSessionsChanged(a));
        let _ = actual.map(|a| self.gestor.RemoveCurrentSessionChanged(a));
    }
}

struct Mirador {
    encargo: Encargo,
    avisan: Sender<Suceso>,
    // Antes que `musica`: cada uno quita sus avisos primero.
    oidos: Vec<Oido>,
    musica: Option<Musica>,
    salidas: Option<IMMDeviceEnumerator>,
    mezclador: Sesiones,
    barras: Barras,
    hoja: bool,
    medir: bool,
    elegido: u16,
    /// Cuándo toca mirar los volúmenes; `None` si nadie los mira.
    proxima: Option<Instant>,
    /// De qué canción es la carátula: cambia con cada una.
    cancion: Option<(u16, String, String)>,
    turno: u32,
    caratula: Option<(u16, Arc<[u8]>)>,
    por_leer: bool,
    /// Desde cuándo se está leyendo una.
    leyendo: Option<Instant>,
}

impl Mirador {
    fn nuevo(encargo: Encargo, avisan: Sender<Suceso>) -> Mirador {
        let musica = Musica::abrir(&avisan);
        // SAFETY: COM ya está abierto en este hilo.
        let salidas = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
        let mut mirador = Mirador {
            encargo,
            avisan,
            oidos: Vec::new(),
            musica,
            salidas,
            mezclador: Sesiones::default(),
            barras: Barras::default(),
            hoja: false,
            medir: false,
            elegido: 0,
            proxima: None,
            cancion: None,
            turno: 0,
            caratula: None,
            por_leer: false,
            leyendo: None,
        };
        mirador.releer_programas();
        mirador
    }

    fn atender(&mut self, suceso: Suceso) {
        match suceso {
            Suceso::Pedido(Pedido::Mirar { hoja, programa, medir }) => {
                if (hoja && !self.hoja) || (medir && !self.medir) {
                    self.proxima = Some(Instant::now());
                }
                (self.hoja, self.medir, self.elegido) = (hoja, medir, programa);
            }
            Suceso::Pedido(Pedido::Mandar { n, programa, orden, limite }) => self.mandar(n, programa, orden, limite),
            Suceso::Pedido(Pedido::Mover { n, programa, valor }) => self.mover(n, programa, valor),
            Suceso::Programas => self.releer_programas(),
            Suceso::Datos(id, Ok(propiedades)) => {
                if let Some(oido) = self.oidos.iter_mut().find(|o| o.id == id) {
                    let texto = |t: Hecho<HSTRING>| t.map(|t| t.to_string()).unwrap_or_default();
                    let titulo = texto(propiedades.Title());
                    if titulo != oido.datos.titulo {
                        oido.salto = None;
                    }
                    oido.datos = Datos {
                        titulo,
                        artista: texto(propiedades.Artist()),
                        con_imagen: Some(propiedades).filter(|p| p.Thumbnail().is_ok()),
                    };
                    self.por_leer |= self.cancion.as_ref().is_some_and(|(de, ..)| *de == id);
                }
            }
            Suceso::Salto(id, ms, cuando) => {
                if let Some(oido) = self.oidos.iter_mut().find(|o| o.id == id) {
                    oido.salto = Some((ms, cuando));
                }
            }
            Suceso::Caratula(turno, imagen) => {
                self.leyendo = None;
                if turno == self.turno {
                    self.caratula = imagen.map(|i| (cerrojo(&self.encargo.memoria).numero_de(&i), i.into()));
                }
            }
            Suceso::Pedido(Pedido::Cerrar) | Suceso::Cambio | Suceso::Datos(_, Err(_)) => {}
        }
    }

    /// Los programas con música que hay ahora. Los que siguen conservan su
    /// nombre y lo que sonaba mientras se vuelve a preguntar.
    fn releer_programas(&mut self) {
        let Some(musica) = &self.musica else { return };
        let mut viejos = std::mem::take(&mut self.oidos);
        let mut nuevos: Vec<Oido> = Vec::new();
        for (aumid, reproductor) in musica.abiertos() {
            // Dos ventanas del mismo programa se cuentan aparte.
            let vez = nuevos.iter().filter(|o| o.aumid == aumid).count();
            let id = cerrojo(&self.encargo.memoria).medio(&format!("{aumid}\t{vez}"));
            let (nombre, datos) = match viejos.iter_mut().find(|o| o.id == id) {
                Some(viejo) => (std::mem::take(&mut viejo.nombre), std::mem::take(&mut viejo.datos)),
                None => (nombre_de(&aumid, &self.mezclador), Datos::default()),
            };
            nuevos.push(Oido::nuevo(id, aumid, nombre, datos, reproductor, &self.avisan));
        }
        self.oidos = nuevos;
    }

    fn actual(&self) -> Option<&Oido> {
        let ids: Vec<u16> = self.oidos.iter().map(|o| o.id).collect();
        let abiertos: Vec<(u16, &str)> = self.oidos.iter().map(|o| (o.id, o.aumid.as_str())).collect();
        let antes = self.cancion.as_ref().map(|(id, ..)| *id);
        let suena = |id| self.oidos.iter().any(|o| o.id == id && o.suena());
        let de_windows =
            self.musica.as_ref().and_then(|m| de_la_pc(&m.el_de_windows()?, &m.este, &abiertos, antes, suena));
        let id = escoger(&ids, de_windows, self.elegido)?;
        self.oidos.iter().find(|o| o.id == id)
    }

    fn mandar(&self, n: u16, programa: u16, orden: Orden, limite: Instant) {
        let (foto, aviso) = (self.encargo.foto.clone(), self.encargo.aviso.clone());
        let contestar = move |hizo_caso| {
            cerrojo(&foto).orden = Some((n, hizo_caso));
            aviso.notify_one();
        };
        let suyo = if programa == 0 { self.actual() } else { self.oidos.iter().find(|o| o.id == programa) };
        let (mut pedido, mut a_mano, cuando) = (None, None, Instant::now());
        if let Some(oido) = suyo.filter(|_| se_empieza(&self.encargo.memoria, n, limite, cuando)) {
            let (mezcla, par) = (&self.encargo.mezcla, &self.encargo.par);
            if let Orden::IrA(ms) = orden {
                let es_de_esos = || oido.de_su_ventana(cuando).is_some();
                a_mano = saltar_en_su_ventana(mezcla, par, es_de_esos, |puede| foobar::ir_a(ms, puede));
            }
            if a_mano.is_none() {
                mezcla.si_puede(par, || {
                    pedido = match orden {
                        Orden::Pausar => oido.reproductor.TryPauseAsync().ok(),
                        Orden::Seguir => oido.reproductor.TryPlayAsync().ok(),
                        Orden::Anterior => oido.reproductor.TrySkipPreviousAsync().ok(),
                        Orden::Siguiente => oido.reproductor.TrySkipNextAsync().ok(),
                        Orden::IrA(ms) => {
                            oido.sitio(ms).and_then(|s| oido.reproductor.TryChangePlaybackPositionAsync(s).ok())
                        }
                    };
                });
            }
        }
        let a_mano = a_mano.unwrap_or(false);
        let salto = suyo.map(|o| o.id).zip(if let Orden::IrA(ms) = orden { Some(ms) } else { None });
        let avisan = self.avisan.clone();
        match pedido {
            // Si no contesta, quien espera se cansa solo.
            Some(pedido) => drop(pedido.when(move |hecho| {
                let hecho = hecho.unwrap_or(false);
                if let Some((id, ms)) = salto.filter(|_| hecho) {
                    let _ = avisan.send(Suceso::Salto(id, ms, cuando));
                }
                contestar(hecho);
            })),
            None => {
                if let Some((id, ms)) = salto.filter(|_| a_mano) {
                    let _ = self.avisan.send(Suceso::Salto(id, ms, cuando));
                }
                contestar(a_mano);
            }
        }
    }

    /// Mueve una barra si se puede. Lo que no se puede mover se da por atendido:
    /// el celular ve cómo quedó.
    fn mover(&mut self, n: u16, programa: u16, valor: u8) {
        let (mezcla, par, valor) = (&self.encargo.mezcla, &self.encargo.par, valor.min(100));
        {
            // Que «Por app» y «Solo el celular» no cambien nada entretanto.
            let _volumenes = cerrojo(&mezcla.volumenes);
            if programa != 0 {
                let clave = cerrojo(&self.encargo.memoria).clave_de_barra(programa);
                if let Some(clave) = clave {
                    mover_programa(&self.mezclador, mezcla, par, &clave, valor);
                }
            } else if !mezcla.callada()
                && let Some(volumen) = self.salida().and_then(|s| toda(&s))
            {
                // SAFETY: la interfaz es válida; sin contexto de quien cambia.
                mezcla.si_puede(par, || unsafe {
                    let _ = volumen.SetMasterVolumeLevelScalar(f32::from(valor) / 100.0, std::ptr::null());
                    let _ = volumen.SetMute(false, std::ptr::null());
                });
            }
        }
        self.encargo.movido = n;
        self.proxima = Some(Instant::now());
    }

    /// La salida de Windows de ahora: puede cambiar en cualquier momento.
    fn salida(&self) -> Option<IMMDevice> {
        // SAFETY: la interfaz es válida.
        unsafe { self.salidas.as_ref()?.GetDefaultAudioEndpoint(eRender, eMultimedia) }.ok()
    }

    fn publicar(&mut self) {
        let ahora = Instant::now();
        self.mirar_volumenes(ahora);
        self.seguir_caratula();
        let numero = self.caratula.as_ref().map_or(0, |(n, _)| *n);
        let sonando = self.actual().and_then(|o| o.sonando(numero, ahora));
        let medios = self.oidos.iter().take(MAX_MEDIOS).map(|o| Fuente {
            id: o.id,
            suena: o.suena(),
            programa: o.nombre.clone(),
            titulo: o.datos.titulo.clone(),
        });
        let medios = medios.collect();
        {
            let mut foto = cerrojo(&self.encargo.foto);
            (foto.sonando, foto.medios, foto.caratula) = (sonando, medios, self.caratula.clone());
            foto.lista = true;
        }
        self.encargo.aviso.notify_one();
    }

    fn mirar_volumenes(&mut self, ahora: Instant) {
        if !(self.hoja || self.medir) {
            let sin_avisos = self.actual().is_some_and(|o| o.reloj.is_some());
            self.proxima = sin_avisos.then(|| ahora + FOOBAR);
            return;
        }
        if self.proxima.is_some_and(|t| t > ahora) {
            return;
        }
        self.proxima = Some(ahora + VOLUMENES);
        let salida = self.salida();
        let suena = self.medir && salida.as_ref().is_some_and(|s| pico(s) > SE_OYE);
        let hoja = self.hoja.then(|| {
            let sesiones = self.mezclador.sesiones();
            let al_celular = al_celular(&self.encargo.mezcla);
            let mut memoria = cerrojo(&self.encargo.memoria);
            let programas = self.barras.leer(&sesiones, &al_celular, &mut memoria, ahora);
            (salida.as_ref().and_then(volumen_de), programas)
        });
        let mut foto = cerrojo(&self.encargo.foto);
        foto.suena = suena;
        foto.movido = hoja.is_some().then_some(self.encargo.movido);
        (foto.pc, foto.programas) = hoja.unwrap_or_default();
    }

    /// Si es otra canción suelta la carátula que había, y lee la nueva aparte:
    /// una lenta no retrasa las órdenes. Solo se leen dos a la vez si una se colgó.
    fn seguir_caratula(&mut self) {
        let actual = self.actual().map(|o| (o.id, o.datos.clone()));
        let cancion = actual.as_ref().map(|(id, d)| (*id, d.titulo.clone(), d.artista.clone()));
        if cancion != self.cancion {
            (self.cancion, self.caratula, self.por_leer) = (cancion, None, true);
            self.turno = self.turno.wrapping_add(1);
        }
        if !self.por_leer {
            return;
        }
        let Some(viva) = toca_leer(self.leyendo, &self.encargo.mezcla.vivos.caratulas, Instant::now()) else { return };
        self.por_leer = false;
        let Some(con_imagen) = actual.and_then(|(_, d)| d.con_imagen) else {
            self.caratula = None;
            return;
        };
        let (turno, a) = (self.turno, self.avisan.clone());
        let leer = move || {
            let imagen = leer_caratula(&con_imagen);
            drop(viva);
            let _ = a.send(Suceso::Caratula(turno, imagen));
        };
        self.leyendo = thread::Builder::new().name("caratula".into()).spawn(leer).is_ok().then(Instant::now);
    }
}

/// El de la PC, según a quién señala Windows. Cuando lo último que sonó es la
/// música del celular señala a RustWaves, que aquí no cuenta: vale uno que suene
/// y, si ninguno, el que ya se controlaba `antes`, para que pausarlo no lo cambie
/// por otro.
fn de_la_pc(
    senala: &str,
    este: &str,
    abiertos: &[(u16, &str)],
    antes: Option<u16>,
    suena: impl Fn(u16) -> bool,
) -> Option<u16> {
    let cual = if es_rustwaves(senala, este) {
        abiertos.iter().min_by_key(|(id, _)| (!suena(*id), Some(*id) != antes))
    } else {
        abiertos.iter().find(|(_, aumid)| *aumid == senala)
    };
    cual.map(|(id, _)| *id)
}

/// Si se puede leer otra carátula: la anterior acabó o se dio por colgada, y no
/// hay ya otra colgada.
fn toca_leer(leyendo: Option<Instant>, vivas: &Arc<()>, ahora: Instant) -> Option<Arc<()>> {
    if leyendo.is_some_and(|desde| ahora.duration_since(desde) < COLGADA) {
        return None;
    }
    cabe(vivas)
}

fn toda(salida: &IMMDevice) -> Option<IAudioEndpointVolume> {
    // SAFETY: activa en una salida válida la interfaz que se pide por su tipo.
    unsafe { salida.Activate(CLSCTX_ALL, None) }.ok()
}

fn volumen_de(salida: &IMMDevice) -> Option<Volumen> {
    let volumen = toda(salida)?;
    // SAFETY: la interfaz es válida.
    let (nivel, mudo) = unsafe { (volumen.GetMasterVolumeLevelScalar().ok()?, volumen.GetMute().ok()?.as_bool()) };
    Some(Volumen { valor: (nivel.clamp(0.0, 1.0) * 100.0).round() as u8, mudo })
}

fn pico(salida: &IMMDevice) -> f32 {
    // SAFETY: activa en una salida válida la interfaz que se pide por su tipo.
    unsafe {
        let medidor = salida.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None);
        medidor.and_then(|m| m.GetPeakValue()).unwrap_or(0.0)
    }
}

/// El nombre que «Por app» enseña para ese programa; si no está sonando, el del
/// menú Inicio; si no, lo que se pueda leer del suyo.
fn nombre_de(aumid: &str, mezclador: &Sesiones) -> String {
    let leido = legible(aumid);
    let exe = leido.as_ref().map(|l| format!("\\{}.exe", l.to_lowercase()));
    let en_el_mezclador = exe.and_then(|exe| {
        let sesiones = mezclador.sesiones();
        sesiones.into_iter().find(|s| s.clave.ends_with(&exe)).map(|s| s.nombre)
    });
    en_el_mezclador.or_else(|| del_menu(aumid)).or(leido).unwrap_or_else(|| SIN_NOMBRE.into())
}

fn del_menu(aumid: &str) -> Option<String> {
    let ruta = HSTRING::from(format!("shell:AppsFolder\\{aumid}"));
    // SAFETY: el texto es de COM y `copiado` lo libera.
    let nombre = unsafe {
        let programa: IShellItem = SHCreateItemFromParsingName(&ruta, None).ok()?;
        copiado(programa.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)?
    };
    (!nombre.trim().is_empty() && nombre != aumid && !nombre.contains('\\')).then_some(nombre)
}

fn leer_caratula(con_imagen: &Propiedades) -> Option<Vec<u8>> {
    let fin = Instant::now() + PLAZO;
    let miniatura = con_imagen.Thumbnail().ok()?;
    let origen = esperar(fin, |listo| miniatura.OpenReadAsync()?.when(listo))?;
    let peso = origen.Size().ok().filter(|p| (1..=MAX_IMAGEN).contains(p))? as u32;
    let sitio = Buffer::Create(peso).ok()?;
    let leido = esperar(fin, |listo| origen.ReadAsync(&sitio, peso, InputStreamOptions::None)?.when(listo))?;
    let copia = InMemoryRandomAccessStream::new().ok()?;
    esperar(fin, |listo| copia.WriteAsync(&leido)?.when(listo))?;
    copia.Seek(0).ok()?;
    achicar(&copia, fin)
}

/// La imagen, a lo sumo de 320 puntos de lado y en un JPEG que quepa. `None` si
/// está dañada, es enorme o Windows tarda.
fn achicar(imagen: &InMemoryRandomAccessStream, fin: Instant) -> Option<Vec<u8>> {
    let leida = esperar(fin, |listo| BitmapDecoder::CreateAsync(imagen)?.when(listo))?;
    let (ancho, alto) = (leida.PixelWidth().ok()?, leida.PixelHeight().ok()?);
    if !(1..=MAX_LADO).contains(&ancho) || !(1..=MAX_LADO).contains(&alto) {
        return None;
    }
    LADOS.iter().find_map(|lado| {
        let (w, h) = a_medida(ancho, alto, *lado);
        let cambio = BitmapTransform::new().ok()?;
        cambio.SetScaledWidth(w).ok()?;
        cambio.SetScaledHeight(h).ok()?;
        cambio.SetInterpolationMode(BitmapInterpolationMode::Fant).ok()?;
        let (como, alfa) = (BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore);
        let (giro, color) = (ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::ColorManageToSRgb);
        let puntos = esperar(fin, |listo| {
            leida.GetPixelDataTransformedAsync(como, alfa, &cambio, giro, color)?.when(listo)
        })?;
        let puntos = puntos.DetachPixelData().ok()?;
        let salida = InMemoryRandomAccessStream::new().ok()?;
        let tipo = BitmapEncoder::JpegEncoderId().ok()?;
        let jpeg = esperar(fin, |listo| BitmapEncoder::CreateAsync(tipo, &salida)?.when(listo))?;
        jpeg.SetPixelData(como, alfa, w, h, 96.0, 96.0, &puntos).ok()?;
        esperar(fin, |listo| jpeg.FlushAsync()?.when(listo))?;
        let peso = salida.Size().ok().filter(|p| (1..=MAX_CARATULA as u64).contains(p))? as u32;
        salida.Seek(0).ok()?;
        let sitio = Buffer::Create(peso).ok()?;
        let leido = esperar(fin, |listo| salida.ReadAsync(&sitio, peso, InputStreamOptions::None)?.when(listo))?;
        let mut bytes = vec![0; leido.Length().ok()? as usize];
        DataReader::FromBuffer(&leido).ok()?.ReadBytes(&mut bytes).ok()?;
        Some(bytes)
    })
}

/// Lo que mide la imagen para que quepa en `lado`, sin agrandarla.
fn a_medida(ancho: u32, alto: u32, lado: u32) -> (u32, u32) {
    let mayor = ancho.max(alto);
    if mayor <= lado {
        return (ancho, alto);
    }
    let escala = |n: u32| (n * lado / mayor).max(1);
    (escala(ancho), escala(alto))
}

#[cfg(test)]
mod pruebas {
    use enlace::identidad::Huella;

    use super::*;
    use crate::Mezcla;

    fn en_memoria(bytes: &[u8]) -> InMemoryRandomAccessStream {
        let imagen = InMemoryRandomAccessStream::new().unwrap();
        let escribe = windows::Storage::Streams::DataWriter::new().unwrap();
        escribe.WriteBytes(bytes).unwrap();
        let bufer = escribe.DetachBuffer().unwrap();
        esperar(Instant::now() + PLAZO, |listo| imagen.WriteAsync(&bufer)?.when(listo)).unwrap();
        imagen.Seek(0).unwrap();
        imagen
    }

    /// Un BMP de 24 bits con ruido: lo que peor se comprime.
    fn bmp(ancho: u32, alto: u32) -> Vec<u8> {
        let fila = (ancho * 3).next_multiple_of(4);
        let mut bytes = b"BM".to_vec();
        bytes.extend((54 + fila * alto).to_le_bytes());
        bytes.extend([0; 4]);
        for n in [54, 40, ancho, alto, 1 | 24 << 16, 0, fila * alto, 0, 0, 0, 0] {
            bytes.extend(n.to_le_bytes());
        }
        let mut azar = 1u32;
        bytes.extend((0..fila * alto).map(|_| {
            azar = azar.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (azar >> 24) as u8
        }));
        bytes
    }

    /// El ancho y el alto que dice el JPEG.
    fn mide(jpeg: &[u8]) -> (u32, u32) {
        let leida = esperar(Instant::now() + PLAZO, |l| BitmapDecoder::CreateAsync(&en_memoria(jpeg))?.when(l)).unwrap();
        (leida.PixelWidth().unwrap(), leida.PixelHeight().unwrap())
    }

    #[test]
    fn la_caratula_cabe_no_se_agranda_y_una_danada_no_es_nada() {
        let fin = || Instant::now() + Duration::from_secs(20);
        let grande = achicar(&en_memoria(&bmp(900, 600)), fin()).expect("no salió");
        assert!(grande.starts_with(&[0xFF, 0xD8]) && grande.len() <= MAX_CARATULA, "{}", grande.len());
        let (w, h) = mide(&grande);
        assert!(w <= 320 && w * 2 / 3 == h, "{w} x {h}");
        let chica = achicar(&en_memoria(&bmp(64, 48)), fin()).expect("no salió");
        assert_eq!(mide(&chica), (64, 48));
        assert!(achicar(&en_memoria(b"esto no es una imagen"), fin()).is_none());
        assert!(achicar(&en_memoria(&bmp(900, 600)[..200]), fin()).is_none_or(|j| j.len() <= MAX_CARATULA));
        assert!(achicar(&en_memoria(&bmp(MAX_LADO + 1, 1)), fin()).is_none());
    }

    #[test]
    fn se_achica_sin_deformar() {
        assert_eq!(a_medida(640, 640, 320), (320, 320));
        assert_eq!(a_medida(1280, 720, 320), (320, 180));
        assert_eq!(a_medida(300, 200, 320), (300, 200));
        assert_eq!(a_medida(8000, 1, 320), (320, 1));
    }

    #[test]
    fn si_windows_senala_a_rustwaves_se_controla_otro_de_la_pc() {
        let abiertos = [(1, "Chrome"), (2, "Spotify.exe"), (3, "foobar2000.exe")];
        let cual = |senala, antes, suenan: &[u16]| de_la_pc(senala, "ondas.exe", &abiertos, antes, |id| suenan.contains(&id));
        for propia in ["rustwaves.exe", r"D:\Descargas\ondas.exe"] {
            assert_eq!(cual(propia, None, &[2]), Some(2), "el que suena");
            assert_eq!(cual(propia, Some(1), &[2]), Some(2), "aunque antes fuera otro");
            assert_eq!(cual(propia, Some(3), &[2, 3]), Some(3), "si suenan dos, el de antes");
            assert_eq!(cual(propia, Some(2), &[]), Some(2), "en pausa no se cambia");
            assert_eq!(cual(propia, Some(9), &[]), Some(1), "el de antes ya no está");
            assert_eq!(de_la_pc(propia, "ondas.exe", &[], Some(2), |_| false), None);
        }
        // Al que señala de verdad se le hace caso, suene o no.
        assert_eq!(cual("Spotify.exe", Some(3), &[1]), Some(2));
        assert_eq!(cual("otro.exe", Some(3), &[1]), None);
    }

    /// Con la música de verdad: solo a mano (`--ignored`). No cambia nada y no
    /// imprime ni títulos ni artistas.
    #[test]
    #[ignore = "lee la música y los volúmenes de esta PC"]
    fn lee_lo_que_suena_en_esta_pc() {
        let (par, mezcla) = (Huella([1; 32]), Arc::new(Mezcla::nueva(Duration::ZERO)));
        let foto = Arc::<std::sync::Mutex<super::super::Foto>>::default();
        let encargo = Encargo {
            foto: foto.clone(),
            memoria: Arc::default(),
            aviso: Arc::default(),
            mezcla,
            par,
            movido: 0,
        };
        let vivo = Arc::new(());
        let pedir = abrir(encargo, vivo.clone());
        pedir(Pedido::Mirar { hoja: true, programa: 0, medir: true });
        thread::sleep(Duration::from_secs(4));
        let vista = cerrojo(&foto).clone();
        let si = |b: bool| if b { "sí" } else { "no" };
        println!("{} programas con música", vista.medios.len());
        for m in &vista.medios {
            let legible = !m.programa.contains(['\\', '!', '_']) && m.programa != SIN_NOMBRE;
            println!("  {}: suena {}, nombre legible {}, con título {}", m.id, si(m.suena), si(legible), si(!m.titulo.is_empty()));
        }
        if let Some(Sonando { medio: m, marca }) = &vista.sonando {
            println!("se controla {}: pausa {}, anterior {}, siguiente {}", m.id, si(m.pausa), si(m.anterior), si(m.siguiente));
            println!("  dura {} s, con marca {}", m.dura / 1000, si(marca.is_some()));
        }
        let peso = vista.caratula.as_ref().map(|(n, i)| (*n, i.len(), mide(i)));
        println!("carátula (número, bytes, medida): {peso:?}");
        println!("volumen de la PC leído {}, {} programas con barra", si(vista.pc.is_some()), vista.programas.len());
        println!("algo suena {}", si(vista.suena));
        // Al cerrarlo suelta todo: solo queda esta mano en la foto.
        pedir(Pedido::Cerrar);
        thread::sleep(Duration::from_millis(500));
        assert!(vista.lista);
        assert_eq!((Arc::strong_count(&foto), Arc::strong_count(&vivo)), (1, 1), "el hilo sigue vivo");
    }

    /// Pone unos segundos los controles de música de RustWaves, desde una ventana
    /// escondida, y los toca como los tocaría Windows: solo a mano (`--ignored`),
    /// porque los enseña todo programa que mire la música, como Radixdot. No
    /// toca los de nadie más.
    #[test]
    #[ignore = "pone unos controles de música en esta PC"]
    fn los_controles_de_rustwaves_salen_responden_y_no_se_leen_como_musica_de_la_pc() {
        use crate::controles::DeWindows;
        use crate::manejada::{Mandos, Toque};
        use crate::ventana::{Controles, Puestos};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
            WS_OVERLAPPEDWINDOW,
        };
        use windows::core::w;

        /// Atiende la ventana hasta que se cumpla; `false` si no llega.
        fn hasta(mut listo: impl FnMut() -> bool) -> bool {
            let fin = Instant::now() + Duration::from_secs(4);
            while Instant::now() < fin {
                let mut mensaje = MSG::default();
                // SAFETY: los mensajes de este hilo, a sus ventanas.
                unsafe {
                    while PeekMessageW(&mut mensaje, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&mensaje);
                    }
                }
                if listo() {
                    return true;
                }
                thread::sleep(Duration::from_millis(20));
            }
            false
        }

        // SAFETY: una ventana de este hilo, de una clase de Windows, que no se enseña.
        let ventana = unsafe {
            let (nada, como) = (WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW);
            CreateWindowExW(nada, w!("STATIC"), w!("RustWaves"), como, 0, 0, 100, 100, None, None, None, None)
        }
        .unwrap();
        let (a, _llegan) = mpsc::channel();
        let musica = Musica::abrir(&a).expect("sin controles de Windows");
        // La suya, entre todas las que hay.
        let suya = || -> Option<Reproductor> {
            let lista = musica.gestor.GetSessions().ok()?;
            (0..lista.Size().ok()?).filter_map(|i| lista.GetAt(i).ok()).find(|r| {
                r.SourceAppUserModelId().is_ok_and(|id| es_rustwaves(&id.to_string(), &musica.este))
            })
        };
        let marcha = || suya()?.GetPlaybackInfo().ok()?.PlaybackStatus().ok();
        assert!(suya().is_none(), "ya había uno abierto");

        let controles = DeWindows::nuevos(ventana.0 as isize, || {});
        let (volumen, pasos, ondas, callo) = (None, 0, false, false);
        let mandos = Mandos { suena: true, pausa: true, anterior: false, siguiente: true, volumen, pasos, ondas, callo };
        let que = Puestos { titulo: "Música del celular".into(), artista: "Pixel 8".into(), mandos };
        controles.poner(Some(que.clone()));
        assert!(hasta(|| marcha() == Some(Marcha::Playing)), "no salieron");
        let id = suya().unwrap().SourceAppUserModelId().unwrap().to_string();
        println!("Windows la llama por su archivo: {}", id.eq_ignore_ascii_case(&musica.este));
        assert!(musica.abiertos().iter().all(|(otro, _)| *otro != id), "se lee a sí misma");
        let dice = || {
            let datos = esperar(Instant::now() + PLAZO, |l| suya().unwrap().TryGetMediaPropertiesAsync()?.when(l))?;
            Some((datos.Title().ok()?.to_string(), datos.Artist().ok()?.to_string()))
        };
        assert_eq!(dice(), Some(("Música del celular".into(), "Pixel 8".into())));
        let botones = suya().unwrap().GetPlaybackInfo().unwrap().Controls().unwrap();
        assert!(botones.IsPauseEnabled().unwrap() && botones.IsNextEnabled().unwrap());
        assert!(!botones.IsPreviousEnabled().unwrap(), "ese no lo hay");

        let mut toques = Vec::new();
        for (n, pedir) in [Reproductor::TryPauseAsync, Reproductor::TrySkipNextAsync].into_iter().enumerate() {
            let _ = pedir(&suya().unwrap());
            assert!(hasta(|| {
                toques.extend(controles.toque());
                toques.len() > n
            }));
        }
        assert_eq!(toques, [Toque::Pausar, Toque::Siguiente]);

        controles.poner(Some(Puestos { mandos: Mandos { suena: false, ..mandos }, ..que.clone() }));
        assert!(hasta(|| marcha() == Some(Marcha::Paused)), "no pasó a pausa");
        controles.poner(None);
        assert!(hasta(|| suya().is_none()), "no se quitaron");
        // Se pueden volver a poner, y al soltarlos se van.
        controles.poner(Some(que));
        assert!(hasta(|| marcha() == Some(Marcha::Playing)), "no volvieron");
        assert_eq!(dice(), Some(("Música del celular".into(), "Pixel 8".into())));
        drop(controles);
        assert!(hasta(|| suya().is_none()), "se quedaron puestos");
        // SAFETY: la creó este hilo.
        let _ = unsafe { DestroyWindow(ventana) };
    }

    #[test]
    fn una_caratula_colgada_no_deja_sin_las_demas_ni_acumula_hilos() {
        let (vivas, ahora) = (Arc::new(()), Instant::now());
        let colgada = toca_leer(None, &vivas, ahora).expect("la primera");
        let justo_antes = ahora + COLGADA - Duration::from_millis(1);
        assert!(toca_leer(Some(ahora), &vivas, justo_antes).is_none(), "nunca dos a la vez");
        let otra = toca_leer(Some(ahora), &vivas, ahora + COLGADA).expect("sin carátulas para siempre");
        // La segunda también se cuelga: ya no se abre ninguna más.
        assert!(toca_leer(Some(ahora), &vivas, ahora + COLGADA * 100).is_none());
        // Con una colgada, las demás siguen saliendo de una en una.
        drop(otra);
        assert!(toca_leer(None, &vivas, ahora).is_some());
        drop(colgada);
    }
}
