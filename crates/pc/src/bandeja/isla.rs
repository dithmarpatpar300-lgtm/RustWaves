//! La conversación con la isla de Radixdot, otro programa de esta misma sesión
//! de Windows, por mensajes entre ventanas. Corre toda en el hilo del icono, que
//! duerme hasta que algo cambia. Por aquí no viaja sonido ni se puede encender el
//! micrófono. El contrato: `docs/superpowers/specs/2026-12-25-version-0-5-2-design.md`, §4.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType, TokenElevationTypeFull,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, HWND_BROADCAST, KillTimer, PostMessageW, RegisterWindowMessageW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, SetForegroundWindow, SetTimer, WM_COPYDATA, WM_TIMER,
};
use windows::core::w;

use super::{Comun, ISLA};
use crate::cerrojo;
use crate::ventana::{Evento, Idioma, MicDicho, ParaIsla, Pide};

/// La versión del contrato. Con otra no hay conexión, y no se dice nada.
const VERSION: isize = 1;
/// La clase que tiene que tener la ventana que se presenta. Solo se comprueba:
/// Radixdot tiene más de una, así que nunca se busca por ella.
const CLASE: &str = "Radixdot";
/// Lo que va en `dwData` con el estado.
const ESTADO: usize = 0x5257_0001;
/// Lo que se espera a que la isla conteste, lo que se tarda en volver a
/// intentarlo y cuántas veces seguidas sin respuesta se le aguantan.
const PLAZO: u32 = 200;
const OTRA_VEZ: u32 = 1000;
const INTENTOS: u8 = 3;
/// Cada cuánto se manda el nivel, como mucho.
const COMPAS: u32 = 100;
/// Los relojes de la ventana; el 1 es el del icono.
const REINTENTO: usize = 2;
const NIVEL: usize = 3;
/// Lo que cabe de cada nombre, en bytes. Con dos, el mensaje no llega ni de
/// lejos a los 4096 del contrato.
const TOPE: usize = 256;

struct Mensajes {
    abierto: u32,
    isla: u32,
    adios: u32,
    pide: u32,
    quiero_nivel: u32,
    nivel: u32,
}

fn mensajes() -> &'static Mensajes {
    static UNA_VEZ: OnceLock<Mensajes> = OnceLock::new();
    UNA_VEZ.get_or_init(|| {
        // SAFETY: nombres fijos terminados en cero.
        let de = |nombre| unsafe { RegisterWindowMessageW(nombre) };
        Mensajes {
            abierto: de(w!("RustWaves.abierto")),
            isla: de(w!("RustWaves.isla")),
            adios: de(w!("RustWaves.isla.adios")),
            pide: de(w!("RustWaves.pide")),
            quiero_nivel: de(w!("RustWaves.quiero_nivel")),
            nivel: de(w!("RustWaves.nivel")),
        }
    })
}

/// Con qué se abre el canal.
pub(super) struct Fuera {
    /// A quién se le dice que RustWaves abrió: a todas las ventanas, o a la de
    /// mentira en las pruebas.
    anuncio: isize,
    /// Lo fuerte que suena la voz ahora, de 0 a 100.
    nivel: Box<dyn Fn() -> u8 + Send + Sync>,
}

impl Fuera {
    /// El de verdad. Con permiso de administrador no hay canal.
    pub(super) fn de_verdad(nivel: impl Fn() -> u8 + Send + Sync + 'static) -> Option<Fuera> {
        (!con_permiso()).then(|| Fuera { anuncio: HWND_BROADCAST.0 as isize, nivel: Box::new(nivel) })
    }
}

/// Si este proceso corre con el permiso de administrador que da Windows al
/// pedirlo. Si no se puede saber, como si lo tuviera.
fn con_permiso() -> bool {
    let mut cual = TOKEN_ELEVATION_TYPE::default();
    let mut ficha = HANDLE::default();
    // SAFETY: las salidas son propias y del tamaño que se dice; la ficha se
    // cierra aquí.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut ficha).is_err() {
            return true;
        }
        let (en, mide) = ((&raw mut cual).cast::<c_void>(), size_of::<TOKEN_ELEVATION_TYPE>() as u32);
        let leido = GetTokenInformation(ficha, TokenElevationType, Some(en), mide, &mut 0);
        let _ = CloseHandle(ficha);
        leido.is_err() || cual == TokenElevationTypeFull
    }
}

/// La isla guardada: la última que se presentó.
struct Isla {
    ventana: isize,
    /// Envíos seguidos sin respuesta.
    fallos: u8,
    quiere_nivel: bool,
    /// El último que se le mandó.
    nivel: Option<u8>,
}

struct Dentro {
    isla: Option<Isla>,
    /// El estado vigente, ya escrito; vacío si aún no se le ha contado.
    texto: String,
    por_mandar: bool,
    /// En ese estado, el micrófono está en vivo.
    vivo: bool,
    idioma: Idioma,
    /// El reloj del nivel está en marcha.
    midiendo: bool,
}

/// Cómo acabó un envío.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dicho {
    Recibido,
    /// Contestó otra cosa.
    Otra,
    /// No contestó a tiempo, o ya no está.
    Nada,
}

/// El canal. Ningún cerrojo se tiene mientras se espera a la isla: Windows puede
/// meter en medio otro mensaje a esta misma ventana.
pub(super) struct Canal {
    /// Sin esto no existe: ni se anuncia ni atiende a nadie.
    fuera: Option<Fuera>,
    dentro: Mutex<Dentro>,
}

impl Canal {
    pub(super) fn nuevo(fuera: Option<Fuera>) -> Canal {
        let dentro = Dentro {
            isla: None,
            texto: String::new(),
            por_mandar: false,
            vivo: false,
            idioma: Idioma::Es,
            midiendo: false,
        };
        Canal { fuera, dentro: Mutex::new(dentro) }
    }

    /// Dice que RustWaves abrió: la isla que lo oiga se presenta.
    pub(super) fn anunciar(&self, ventana: HWND) {
        if let Some(fuera) = &self.fuera {
            avisar_que_abrio(ventana, fuera.anuncio);
        }
    }

    /// La ventana de la isla, si hay una ahora mismo.
    pub(super) fn conectada(&self) -> Option<HWND> {
        let isla = cerrojo(&self.dentro).isla.as_ref().map(|i| i.ventana);
        isla.filter(|i| es_radixdot(*i)).map(|i| HWND(i as *mut _))
    }

    /// Anota cómo está todo. `true` si cambió y hay que mandarlo.
    pub(super) fn contar(&self, estado: &ParaIsla) -> bool {
        let texto = escribir(estado);
        let mut d = cerrojo(&self.dentro);
        if d.isla.is_none() || d.texto == texto {
            return false;
        }
        (d.texto, d.por_mandar) = (texto, true);
        (d.vivo, d.idioma) = (estado.mic == MicDicho::Vivo, estado.idioma);
        true
    }

    /// `true` si se guarda esa isla: falta contarle cómo está todo.
    fn presentar(&self, ventana: HWND, isla: isize, version: isize) -> bool {
        if !es_radixdot(isla) {
            return false;
        }
        let mut d = cerrojo(&self.dentro);
        let vale = version == VERSION;
        if vale || d.isla.as_ref().is_some_and(|i| i.ventana == isla) {
            d.olvidar(ventana);
        }
        if vale {
            d.isla = Some(Isla { ventana: isla, fallos: 0, quiere_nivel: false, nivel: None });
        }
        vale
    }

    /// Si es la guardada y sigue siendo ella.
    fn es_la_suya(&self, isla: isize) -> bool {
        cerrojo(&self.dentro).isla.as_ref().is_some_and(|i| i.ventana == isla) && es_radixdot(isla)
    }

    fn mandar(&self, ventana: HWND, otra_vez: bool) {
        let (isla, texto) = {
            let mut d = cerrojo(&self.dentro);
            // Si está fallando, lo nuevo espera al siguiente intento.
            let Some(isla) = d.isla.as_ref().filter(|i| otra_vez || i.fallos == 0).map(|i| i.ventana) else { return };
            if !std::mem::take(&mut d.por_mandar) {
                return;
            }
            (isla, d.texto.clone())
        };
        let dicho = decir(ventana, isla, &texto);
        let mut d = cerrojo(&self.dentro);
        // Mientras se esperaba pudo irse, o cerrarse esta ventana.
        let Some(suya) = d.isla.as_mut().filter(|i| i.ventana == isla) else { return };
        match dicho {
            Dicho::Recibido => suya.fallos = 0,
            // No quiere saber nada: decirle que hay alguien la haría volver.
            Dicho::Otra => d.olvidar(ventana),
            Dicho::Nada if !es_radixdot(isla) => d.olvidar(ventana),
            Dicho::Nada => {
                suya.fallos += 1;
                if suya.fallos >= INTENTOS {
                    d.olvidar(ventana);
                    // Está colgada: al revivir lo lee, se presenta y se pone al día.
                    avisar_que_abrio(ventana, isla);
                } else {
                    d.por_mandar = true;
                    // SAFETY: un reloj de una ventana de este hilo.
                    unsafe { SetTimer(Some(ventana), REINTENTO, OTRA_VEZ, None) };
                }
            }
        }
    }

    /// Pone en marcha o para el reloj del nivel, según haga falta.
    fn seguir_nivel(&self, ventana: HWND) {
        let mut d = cerrojo(&self.dentro);
        let vivo = d.vivo;
        let toca = d.isla.as_ref().is_some_and(|i| i.quiere_nivel && vivo);
        if toca == d.midiendo {
            return;
        }
        d.midiendo = toca;
        // SAFETY: un reloj de una ventana de este hilo.
        unsafe {
            if toca {
                SetTimer(Some(ventana), NIVEL, COMPAS, None);
                return;
            }
            let _ = KillTimer(Some(ventana), NIVEL);
        }
        // Al callar, las ondas bajan del todo.
        if let Some(isla) = &mut d.isla
            && isla.nivel.take().is_some_and(|n| n > 0)
            && isla.quiere_nivel
        {
            mandar_nivel(ventana, isla.ventana, 0);
        }
    }

    fn medir(&self, ventana: HWND) {
        let Some(fuera) = &self.fuera else { return };
        // Pudo callarse sin que este reloj lo sepa aún.
        self.seguir_nivel(ventana);
        if !cerrojo(&self.dentro).midiendo {
            return;
        }
        let nivel = (fuera.nivel)().min(100);
        let mut d = cerrojo(&self.dentro);
        let Some(isla) = d.isla.as_mut().filter(|i| i.nivel != Some(nivel)) else { return };
        isla.nivel = Some(nivel);
        if !es_radixdot(isla.ventana) || !mandar_nivel(ventana, isla.ventana, nivel) {
            d.olvidar(ventana);
        }
    }

    /// Lo último, antes de que esta ventana desaparezca: ya no hay celular ni
    /// micrófono.
    pub(super) fn despedirse(&self, ventana: HWND) {
        let (isla, texto) = {
            let mut d = cerrojo(&self.dentro);
            let texto = escribir(&ParaIsla::nadie(d.idioma));
            // Si ya se le dijo, no se repite.
            let dicho = d.texto == texto && !d.por_mandar;
            let isla = d.isla.as_ref().filter(|_| !dicho).map(|i| i.ventana);
            d.olvidar(ventana);
            (isla, texto)
        };
        if let Some(isla) = isla {
            decir(ventana, isla, &texto);
        }
    }
}

impl Dentro {
    fn olvidar(&mut self, ventana: HWND) {
        (self.isla, self.por_mandar, self.vivo, self.midiendo) = (None, false, false, false);
        self.texto.clear();
        for reloj in [REINTENTO, NIVEL] {
            // SAFETY: es de una ventana de este hilo; quitar uno que no hay no
            // hace nada.
            let _ = unsafe { KillTimer(Some(ventana), reloj) };
        }
    }
}

/// Lo que llega a la ventana del icono, si es de esta conversación.
pub(super) fn atender(comun: &Comun, ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> bool {
    let canal = &comun.isla;
    if canal.fuera.is_none() {
        return false;
    }
    let suyos = mensajes();
    match mensaje {
        ISLA => canal.mandar(ventana, false),
        WM_TIMER if w.0 == REINTENTO => {
            // SAFETY: es de una ventana de este hilo.
            let _ = unsafe { KillTimer(Some(ventana), REINTENTO) };
            canal.mandar(ventana, true);
        }
        WM_TIMER if w.0 == NIVEL => {
            canal.medir(ventana);
            return true;
        }
        m if m == suyos.isla => {
            if canal.presentar(ventana, w.0 as isize, l.0) {
                // Lo que se le cuenta lo sabe la ventana.
                (comun.despertar)();
            }
        }
        m if m == suyos.adios => {
            if canal.es_la_suya(w.0 as isize) {
                cerrojo(&canal.dentro).olvidar(ventana);
            }
        }
        m if m == suyos.quiero_nivel => {
            if canal.es_la_suya(w.0 as isize)
                && let Some(isla) = &mut cerrojo(&canal.dentro).isla
            {
                isla.quiere_nivel = l.0 == 1;
            }
        }
        m if m == suyos.pide => {
            if let Some(evento) = pedido(w.0).filter(|_| canal.es_la_suya(l.0)) {
                if evento == Evento::Abrir {
                    // La isla acaba de dar su permiso, que se pierde enseguida.
                    // SAFETY: es la ventana de este hilo.
                    let _ = unsafe { SetForegroundWindow(ventana) };
                }
                comun.pedir(evento);
            }
            return true;
        }
        _ => return false,
    }
    canal.seguir_nivel(ventana);
    true
}

/// Las órdenes del contrato. No hay ninguna para encender el micrófono.
fn pedido(orden: usize) -> Option<Evento> {
    Some(match orden {
        1 => Evento::Isla(Pide::Callar),
        2 => Evento::Isla(Pide::Hablar),
        3 => Evento::Isla(Pide::Oir),
        4 => Evento::Isla(Pide::DejarDeOir),
        5 => Evento::Isla(Pide::PararMusica),
        6 => Evento::Abrir,
        _ => return None,
    })
}

/// Si esa ventana existe y es de esa clase, letra por letra.
fn es_radixdot(ventana: isize) -> bool {
    let mut clase = [0; 32];
    // SAFETY: solo pregunta; con una que ya no está contesta cero.
    let largo = unsafe { GetClassNameW(HWND(ventana as *mut _), &mut clase) };
    clase[..largo.max(0) as usize].iter().copied().eq(CLASE.encode_utf16())
}

fn avisar_que_abrio(ventana: HWND, a: isize) {
    let (w, l) = (WPARAM(ventana.0 as usize), LPARAM(VERSION));
    // SAFETY: solo deja un mensaje, sin punteros.
    let _ = unsafe { PostMessageW(Some(HWND(a as *mut _)), mensajes().abierto, w, l) };
}

fn mandar_nivel(ventana: HWND, isla: isize, nivel: u8) -> bool {
    let (w, l) = (WPARAM(nivel.into()), LPARAM(ventana.0 as isize));
    // SAFETY: solo deja un mensaje, sin punteros.
    unsafe { PostMessageW(Some(HWND(isla as *mut _)), mensajes().nivel, w, l) }.is_ok()
}

/// Le manda el estado y espera su respuesta, como mucho `PLAZO`.
fn decir(ventana: HWND, isla: isize, texto: &str) -> Dicho {
    if !es_radixdot(isla) {
        return Dicho::Nada;
    }
    let dato = COPYDATASTRUCT { dwData: ESTADO, cbData: texto.len() as u32, lpData: texto.as_ptr() as *mut _ };
    let (w, l) = (WPARAM(ventana.0 as usize), LPARAM(&raw const dato as isize));
    let mut dicho = 0;
    // SAFETY: Windows copia el texto antes de entregarlo, y los dos viven durante
    // la llamada.
    let llego = unsafe {
        SendMessageTimeoutW(HWND(isla as *mut _), WM_COPYDATA, w, l, SMTO_ABORTIFHUNG, PLAZO, Some(&mut dicho))
    };
    match (llego.0, dicho) {
        (0, _) => Dicho::Nada,
        (_, 1) => Dicho::Recibido,
        _ => Dicho::Otra,
    }
}

/// Un dato por línea.
fn escribir(e: &ParaIsla) -> String {
    let mic = match e.mic {
        MicDicho::Apagado => "apagado",
        MicDicho::Vivo => "vivo",
        MicDicho::Silencio => "silencio",
    };
    let idioma = match e.idioma {
        Idioma::Es => "es",
        Idioma::En => "en",
    };
    format!(
        "celular={}\nsenal={}\nmic={mic}\npc_en_celular={}\nmusica={}\nmusica_de={}\nidioma={idioma}",
        limpio(&e.celular),
        e.senal,
        u8::from(e.pc_en_celular),
        u8::from(e.musica),
        limpio(&e.musica_de),
    )
}

/// Un nombre que cabe y no puede pasar por otra línea. Viene de otro aparato.
fn limpio(nombre: &str) -> String {
    let mut limpio = String::new();
    for letra in nombre.chars() {
        let salta = letra.is_control() || matches!(letra, '\u{2028}' | '\u{2029}');
        let letra = if salta { ' ' } else { letra };
        if limpio.len() + letra.len_utf8() > TOPE {
            break;
        }
        limpio.push(letra);
    }
    limpio
}

#[cfg(test)]
mod pruebas;
