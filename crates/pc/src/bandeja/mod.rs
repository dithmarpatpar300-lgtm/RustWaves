//! RustWaves junto al reloj: el icono, en un hilo con su ventana oculta. Por
//! ella llegan los clics, y lo que piden otros procesos: que se muestre, al
//! abrirlo por segunda vez, y que se cierre del todo, al instalar o quitar. Lo de
//! la isla de Radixdot va aparte, en `isla`.

mod cartel;
mod icono;
mod isla;
mod marco;
mod teclado;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFY_ICON_MESSAGE,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW,
    FindWindowExW, FindWindowW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId, HICON,
    IsWindowVisible, KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SM_CXSMICON, SMTO_ABORTIFHUNG, SYSTEM_METRICS_INDEX, SendMessageTimeoutW, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_ENDSESSION,
    WM_HOTKEY, WM_TIMER, WM_USER, WNDCLASSW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

pub use self::marco::{Marco, con_titulo, tapar};
use crate::atajo::{Cartel, Cual, Teclas};
use crate::cerrojo;
use crate::plataforma::portapapeles;
use crate::ventana::{Estado, Evento, Lugar, ParaIsla, Reloj};

const CLASE: PCWSTR = w!("RustWavesBandeja");
/// Lo que manda el icono, y lo que se le pide a su hilo.
const DEL_ICONO: u32 = WM_APP + 1;
const CAMBIO: u32 = WM_APP + 2;
const AVISO: u32 = WM_APP + 3;
const QUITAR: u32 = WM_APP + 4;
/// Los atajos: registrar las teclas de uno, enseñar su cartelito y hacer sonar su
/// tono. En `w` van los modificadores y, 16 bits más arriba, cuál es.
const ATAJO: u32 = WM_APP + 5;
const CARTEL: u32 = WM_APP + 6;
const TONO: u32 = WM_APP + 7;
/// Hay algo nuevo que contarle a la isla.
const ISLA: u32 = WM_APP + 8;
/// El reloj que reintenta poner el icono. La isla tiene los suyos.
const DEL_REINTENTO: usize = 1;
/// Intro sobre el icono, que en `windows` no viene.
const NIN_KEYSELECT: u32 = WM_USER + 1;
/// Cada cuánto se reintenta poner un icono que Windows no aceptó.
const REINTENTO: u32 = 3000;
/// Lo que se espera a que conteste el RustWaves ya abierto.
const PLAZO: u32 = 2000;
/// Lo que se espera a otra copia que está abriendo o cerrándose.
const TURNO: Duration = Duration::from_secs(8);
/// En `WM_ENDSESSION`: un instalador necesita el programa cerrado.
const ENDSESSION_CLOSEAPP: isize = 1;
/// Con lo que contesta que se va a mostrar.
const HECHO: isize = 1;

/// Los mensajes que Windows da por su nombre, iguales en todos los procesos.
struct Mensajes {
    mostrar: u32,
    salir: u32,
    /// La barra de tareas acaba de nacer: hay que volver a poner el icono.
    barra: u32,
}

fn mensajes() -> &'static Mensajes {
    static UNA_VEZ: OnceLock<Mensajes> = OnceLock::new();
    UNA_VEZ.get_or_init(|| {
        // SAFETY: nombres fijos terminados en cero.
        let de = |nombre| unsafe { RegisterWindowMessageW(nombre) };
        Mensajes {
            mostrar: de(w!("RustWaves.mostrar")),
            salir: de(w!("RustWaves.salir")),
            barra: de(w!("TaskbarCreated")),
        }
    })
}

/// Lo que se le dice a Windows del icono. Aparte, para probarlo sin ponerlo.
type Shell = Box<dyn Fn(NOTIFY_ICON_MESSAGE, &NOTIFYICONDATAW) -> bool + Send + Sync>;

/// Lo que comparten la ventana y el hilo del icono.
struct Comun {
    shell: Shell,
    /// Despierta a la ventana: hay algo que atender.
    despertar: Box<dyn Fn() + Send + Sync>,
    llega: mpsc::Sender<Evento>,
    dicho: Mutex<(Estado, String)>,
    aviso: Mutex<Aviso>,
    /// El dibujo del último aviso. Windows lo lee después de aceptarlo: si ya no
    /// está, no enseña el aviso y no dice nada.
    dibujo: Mutex<Dibujo>,
    /// Lo que dice el cartelito del atajo.
    cartel: Mutex<(Cartel, String)>,
    isla: isla::Canal,
    puesto: AtomicBool,
    cerrando: AtomicBool,
}

/// Sin texto, quita el que hubiera.
#[derive(Default, Clone)]
struct Aviso {
    titulo: String,
    que: String,
    /// Si Windows no puede enseñarlo ahora, que no lo guarde para después.
    ya: bool,
}

#[derive(Default)]
struct Dibujo(HICON);

// SAFETY: un icono no es de ningún hilo; aquí solo se guarda y se destruye.
unsafe impl Send for Dibujo {}

impl Drop for Dibujo {
    fn drop(&mut self) {
        // SAFETY: se creó aquí y nadie más lo destruye; con uno vacío no hace nada.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

impl Comun {
    fn pedir(&self, que: Evento) {
        let _ = self.llega.send(que);
        (self.despertar)();
    }

    /// Pone el icono, o lo cambia si ya está. Si Windows no lo acepta, porque
    /// aún no hay barra de tareas, se reintenta.
    fn poner(&self, ventana: HWND) {
        let (estado, linea) = cerrojo(&self.dicho).clone();
        // SAFETY: consultas sobre una ventana de este hilo.
        let lado = unsafe { medida(ventana, SM_CXSMICON) };
        let icono = icono::crear(lado, estado).unwrap_or_default();
        let mut ficha = ficha(ventana);
        ficha.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        ficha.uCallbackMessage = DEL_ICONO;
        ficha.hIcon = icono;
        copiar(&format!("RustWaves\n{linea}"), &mut ficha.szTip);
        let puesto = self.puesto.load(Ordering::Relaxed);
        // Cambiarlo, también si ya estaba y Windows no lo dijo a tiempo.
        let esta = (!puesto && (self.shell)(NIM_ADD, &ficha)) || (self.shell)(NIM_MODIFY, &ficha);
        // Sin su versión, los clics llegan de otra forma y no se entenderían.
        ficha.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        self.anotar(ventana, esta && (puesto || (self.shell)(NIM_SETVERSION, &ficha)));
        // SAFETY: se creó aquí y Windows ya hizo su copia.
        let _ = unsafe { DestroyIcon(icono) };
    }

    fn anotar(&self, ventana: HWND, puesto: bool) {
        self.puesto.store(puesto, Ordering::Relaxed);
        // SAFETY: un reloj de una ventana de este hilo; quitar uno que no hay no
        // hace nada.
        unsafe {
            if puesto {
                let _ = KillTimer(Some(ventana), DEL_REINTENTO);
            } else {
                SetTimer(Some(ventana), DEL_REINTENTO, REINTENTO, None);
            }
        }
    }

    fn avisar(&self, ventana: HWND) {
        let Aviso { titulo, que, ya } = cerrojo(&self.aviso).clone();
        let icono = icono::logo().unwrap_or_default();
        let mut ficha = ficha(ventana);
        ficha.uFlags = if ya { NIF_INFO | NIF_REALTIME } else { NIF_INFO };
        ficha.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        ficha.hBalloonIcon = icono;
        copiar(&titulo, &mut ficha.szInfoTitle);
        copiar(&que, &mut ficha.szInfo);
        (self.shell)(NIM_MODIFY, &ficha);
        *cerrojo(&self.dibujo) = Dibujo(icono);
    }

    /// Lo que se hizo con el icono, en su versión 4: el gesto va en la mitad
    /// baja de `l` y el sitio en `w`.
    fn tocado(&self, ventana: HWND, w: WPARAM, l: LPARAM) {
        let evento = match l.0 as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => Evento::Abrir,
            // Cada mitad lleva su signo: hay monitores a la izquierda del primero.
            WM_CONTEXTMENU => Evento::Menu(lugar((i32::from(w.0 as i16), i32::from((w.0 >> 16) as i16)))),
            _ => return,
        };
        // Quien recibe el clic puede ponerse al frente; se toma ya, porque la
        // ventana tarda un poco y el permiso se pierde.
        // SAFETY: es la ventana de este hilo.
        let _ = unsafe { SetForegroundWindow(ventana) };
        self.pedir(evento);
    }
}

/// Suelta las teclas que hubiera con ese número y, si `tecla` no es cero, pide
/// esas a Windows. No se vigila el teclado: avisa él, y solo de ellas.
fn registrar(ventana: HWND, numero: i32, mods: usize, tecla: isize) -> bool {
    // SAFETY: es la ventana de este hilo y no hay punteros.
    unsafe {
        let _ = UnregisterHotKey(Some(ventana), numero);
        let mods = HOT_KEY_MODIFIERS(mods as u32) | MOD_NOREPEAT;
        tecla == 0 || RegisterHotKey(Some(ventana), numero, mods, tecla as u32).is_ok()
    }
}

/// # Safety
/// `ventana` tiene que ser una ventana de este hilo.
unsafe fn medida(ventana: HWND, cual: SYSTEM_METRICS_INDEX) -> usize {
    // SAFETY: dos consultas sin punteros.
    let lado = unsafe { GetSystemMetricsForDpi(cual, GetDpiForWindow(ventana)) };
    usize::try_from(lado).ok().filter(|l| (8..=256).contains(l)).unwrap_or(16)
}

fn ficha(ventana: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: ventana, uID: 1, ..Default::default() }
}

/// Copia lo que quepa, terminado en cero y sin partir una letra.
fn copiar(texto: &str, en: &mut [u16]) {
    let mut n = 0;
    for letra in texto.chars() {
        let mut par = [0; 2];
        let par = letra.encode_utf16(&mut par);
        if n + par.len() >= en.len() {
            break;
        }
        en[n..n + par.len()].copy_from_slice(par);
        n += par.len();
    }
    en[n] = 0;
}

/// El monitor de ese sitio: su área útil y su escala.
pub fn lugar(en: (i32, i32)) -> Lugar {
    let mut ficha = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut x, mut y) = (96, 96);
    // SAFETY: la ficha lleva su tamaño y las salidas viven durante la llamada.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: en.0, y: en.1 }, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut ficha);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    let area = ficha.rcWork;
    Lugar { en, area: [area.left, area.top, area.right, area.bottom], escala: x as f32 / 96.0 }
}

unsafe extern "system" fn atender(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: ahí se deja un `Comun` que vive más que la ventana, o hay cero.
    let comun = unsafe { (GetWindowLongPtrW(ventana, GWLP_USERDATA) as *const Comun).as_ref() };
    let Some(comun) = comun else {
        // SAFETY: lo de cualquier ventana.
        return unsafe { DefWindowProcW(ventana, mensaje, w, l) };
    };
    let suyos = mensajes();
    match mensaje {
        DEL_ICONO => comun.tocado(ventana, w, l),
        CAMBIO => comun.poner(ventana),
        AVISO => comun.avisar(ventana),
        WM_TIMER if w.0 == DEL_REINTENTO => comun.poner(ventana),
        ATAJO => return LRESULT(isize::from(registrar(ventana, (w.0 >> 16) as i32, w.0 & 0xFFFF, l.0))),
        WM_HOTKEY if w.0 == Cual::Enviar as usize => comun.pedir(Evento::LoCopiado),
        WM_HOTKEY => comun.pedir(Evento::Atajo),
        CARTEL => {
            let (cual, texto) = cerrojo(&comun.cartel).clone();
            cartel::mostrar(cual, &texto);
        }
        TONO => cartel::sonar(cerrojo(&comun.cartel).0),
        QUITAR => {
            cartel::quitar();
            comun.isla.despedirse(ventana);
            (comun.shell)(NIM_DELETE, &ficha(ventana));
            // SAFETY: es de este hilo.
            let _ = unsafe { DestroyWindow(ventana) };
        }
        // Nadie ve esta ventana: quien pide cerrarla quiere cerrar el programa,
        // también un instalador de antes, que se lo pide a todas.
        WM_CLOSE => comun.pedir(Evento::Cerrar),
        // Lo mismo si se lo pide Windows para instalar encima.
        WM_ENDSESSION if w.0 != 0 && l.0 & ENDSESSION_CLOSEAPP != 0 => comun.pedir(Evento::Cerrar),
        // SAFETY: termina la cola de este hilo.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        m if m == suyos.salir => comun.pedir(Evento::Cerrar),
        m if m == suyos.barra => {
            comun.puesto.store(false, Ordering::Relaxed);
            comun.poner(ventana);
        }
        m if m == suyos.mostrar => {
            if comun.cerrando.load(Ordering::Relaxed) {
                return LRESULT(0);
            }
            // El otro proceso acaba de dar su permiso.
            // SAFETY: es la ventana de este hilo.
            let _ = unsafe { SetForegroundWindow(ventana) };
            comun.pedir(Evento::Abrir);
            return LRESULT(HECHO);
        }
        _ if isla::atender(comun, ventana, mensaje, w, l) => {}
        // SAFETY: lo demás, como cualquier ventana.
        _ => return unsafe { DefWindowProcW(ventana, mensaje, w, l) },
    }
    LRESULT(0)
}

/// Lo que distingue a esta copia de otra con sus propios datos. Windows busca
/// los títulos sin mirar las mayúsculas, como las rutas.
fn titulo(carpeta: &Path) -> HSTRING {
    HSTRING::from(carpeta.as_os_str())
}

pub struct Bandeja {
    ventana: isize,
    comun: Arc<Comun>,
    llegan: mpsc::Receiver<Evento>,
    hilo: Option<JoinHandle<()>>,
}

impl Bandeja {
    /// Pone el icono de la copia que guarda sus datos en `carpeta`. `despertar`
    /// se llama desde otro hilo cuando hay algo que atender, y `nivel` dice lo
    /// fuerte que suena la voz, de 0 a 100.
    pub fn nueva(
        carpeta: &Path,
        nivel: impl Fn() -> u8 + Send + Sync + 'static,
        despertar: impl Fn() + Send + Sync + 'static,
    ) -> Option<Bandeja> {
        // SAFETY: la ficha lleva su tamaño y vive durante la llamada.
        let shell: Shell = Box::new(|que, ficha| unsafe { Shell_NotifyIconW(que, ficha) }.as_bool());
        Bandeja::con(carpeta, shell, isla::Fuera::de_verdad(nivel), despertar)
    }

    fn con(
        carpeta: &Path,
        shell: Shell,
        isla: Option<isla::Fuera>,
        despertar: impl Fn() + Send + Sync + 'static,
    ) -> Option<Bandeja> {
        let (llega, llegan) = mpsc::channel();
        let comun = Arc::new(Comun {
            shell,
            despertar: Box::new(despertar),
            llega,
            dicho: Mutex::new((Estado::Nadie, String::new())),
            aviso: Mutex::default(),
            dibujo: Mutex::default(),
            cartel: Mutex::new((Cartel::Encender, String::new())),
            isla: isla::Canal::nuevo(isla),
            puesto: AtomicBool::new(false),
            cerrando: AtomicBool::new(false),
        });
        let (suyo, titulo) = (comun.clone(), titulo(carpeta));
        let (lista, espera) = mpsc::channel();
        let hilo = thread::Builder::new().name("bandeja".into()).spawn(move || {
            // SAFETY: la clase y su función viven lo que el programa. La ventana
            // es de este hilo, que atiende sus mensajes, y no sobrevive a `suyo`:
            // la cola solo termina cuando la ventana ya no está.
            unsafe {
                let tipo = WNDCLASSW { lpfnWndProc: Some(atender), lpszClassName: CLASE, ..Default::default() };
                RegisterClassW(&tipo);
                let nada = WINDOW_EX_STYLE(0);
                let Ok(ventana) = CreateWindowExW(nada, CLASE, &titulo, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
                else {
                    return;
                };
                SetWindowLongPtrW(ventana, GWLP_USERDATA, Arc::as_ptr(&suyo) as isize);
                let _ = lista.send(ventana.0 as isize);
                suyo.isla.anunciar(ventana);
                let mut mensaje = MSG::default();
                while GetMessageW(&mut mensaje, None, 0, 0).0 > 0 {
                    DispatchMessageW(&mensaje);
                }
            }
        });
        let ventana = espera.recv().ok()?;
        Some(Bandeja { ventana, comun, llegan, hilo: hilo.ok() })
    }

    fn mandar(&self, mensaje: u32) {
        // SAFETY: solo se deja un mensaje en la cola del hilo del icono.
        let _ = unsafe { PostMessageW(Some(HWND(self.ventana as *mut _)), mensaje, WPARAM(0), LPARAM(0)) };
    }
}

impl Bandeja {
    fn poner_aviso(&self, titulo: &str, que: &str, ya: bool) {
        *cerrojo(&self.comun.aviso) = Aviso { titulo: titulo.into(), que: que.into(), ya };
        self.mandar(AVISO);
    }
}

impl Reloj for Bandeja {
    fn puesto(&self) -> bool {
        self.comun.puesto.load(Ordering::Relaxed)
    }

    fn evento(&self) -> Option<Evento> {
        self.llegan.try_recv().ok()
    }

    fn contar(&mut self, estado: Estado, linea: &str) {
        let mut dicho = cerrojo(&self.comun.dicho);
        if (dicho.0, dicho.1.as_str()) != (estado, linea) {
            *dicho = (estado, linea.to_string());
            drop(dicho);
            self.mandar(CAMBIO);
        }
    }

    fn avisar(&self, titulo: &str, que: &str) {
        self.poner_aviso(titulo, que, false);
    }

    fn avisar_ya(&self, titulo: &str, que: &str) {
        self.poner_aviso(titulo, que, true);
    }

    fn retirar_aviso(&self) {
        self.poner_aviso("", "", false);
    }

    fn despedirse(&self) {
        self.comun.cerrando.store(true, Ordering::Relaxed);
    }

    fn atajo(&self, cual: Cual, teclas: Option<Teclas>) -> bool {
        let (mods, tecla) = teclas.map_or((0, 0), |t| {
            let puestas = [(t.ctrl, MOD_CONTROL), (t.alt, MOD_ALT), (t.shift, MOD_SHIFT), (t.win, MOD_WIN)];
            let mods = puestas.iter().filter(|p| p.0).fold(0, |todas, p| todas | p.1.0);
            (mods as usize, t.tecla as isize)
        });
        let mods = mods | (cual as usize) << 16;
        // Se espera la respuesta: hay que decir si las teclas están libres.
        // SAFETY: la ventana vive lo que `self` y su hilo solo atiende mensajes.
        let dicho = unsafe {
            SendMessageW(HWND(self.ventana as *mut _), ATAJO, Some(WPARAM(mods)), Some(LPARAM(tecla)))
        };
        dicho.0 != 0
    }

    fn pulsada(&self) -> Option<Teclas> {
        teclado::pulsada()
    }

    fn escribe(&self, teclas: Teclas) -> Option<char> {
        teclado::escribe(teclas)
    }

    fn apretadas(&self, teclas: &[u16]) -> bool {
        teclado::apretadas(teclas)
    }

    fn al_frente(&self) {
        // SAFETY: solo se nombra la ventana oculta, que vive lo que `self`.
        let _ = unsafe { SetForegroundWindow(HWND(self.ventana as *mut _)) };
    }

    fn hay_copiado(&self) -> bool {
        portapapeles::hay_algo()
    }

    fn cartel(&self, cartel: Cartel, texto: &str) {
        {
            let mut dicho = cerrojo(&self.comun.cartel);
            *dicho = (cartel, texto.into());
        }
        self.mandar(CARTEL);
    }

    fn tono(&self, cartel: Cartel) {
        cerrojo(&self.comun.cartel).0 = cartel;
        self.mandar(TONO);
    }

    fn isla(&self) -> bool {
        self.comun.isla.conectada().is_some()
    }

    fn isla_a_la_vista(&self) -> bool {
        // SAFETY: solo pregunta; con una que ya no está contesta que no.
        self.comun.isla.conectada().is_some_and(|isla| unsafe { IsWindowVisible(isla) }.as_bool())
    }

    fn contar_a_la_isla(&self, estado: &ParaIsla) {
        if self.comun.isla.contar(estado) {
            self.mandar(ISLA);
        }
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        // SAFETY: la ventana vive hasta que atiende este mensaje.
        unsafe { SendMessageW(HWND(self.ventana as *mut _), QUITAR, None, None) };
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

/// Deja a esta como la única copia abierta con esos datos. `false` si ya había
/// otra, que se muestra. A la que aún está abriendo o cerrándose se la espera.
pub fn ser_la_unica(carpeta: &Path) -> bool {
    let mut huella = DefaultHasher::new();
    carpeta.to_string_lossy().to_lowercase().hash(&mut huella);
    let nombre = HSTRING::from(format!(r"Local\RustWaves.{:016x}", huella.finish()));
    // SAFETY: el nombre vive durante la llamada. El turno no se suelta: es de
    // este proceso hasta que termina.
    let turno = unsafe { CreateMutexW(None, false, &nombre) };
    let limite = Instant::now() + TURNO;
    loop {
        if despertar_a_la_otra(carpeta) {
            return false;
        }
        // SAFETY: es un manejador propio y abierto.
        let ocupado = turno.as_ref().is_ok_and(|t| unsafe { WaitForSingleObject(*t, 100) } == WAIT_TIMEOUT);
        if !ocupado || Instant::now() >= limite {
            return true;
        }
    }
}

/// Si ya hay un RustWaves abierto con esos datos, le pide que se muestre.
/// `false` si no lo hay o no contesta.
fn despertar_a_la_otra(carpeta: &Path) -> bool {
    // SAFETY: las cadenas viven durante las llamadas y las salidas son propias.
    unsafe {
        let Ok(otra) = FindWindowW(CLASE, &titulo(carpeta)) else { return false };
        let mut proceso = 0;
        GetWindowThreadProcessId(otra, Some(&mut proceso));
        // Este proceso lo abrió la persona: su permiso de ponerse al frente pasa
        // al otro.
        let _ = AllowSetForegroundWindow(proceso);
        let mut dicho = 0;
        let nada = (WPARAM(0), LPARAM(0));
        SendMessageTimeoutW(otra, mensajes().mostrar, nada.0, nada.1, SMTO_ABORTIFHUNG, PLAZO, Some(&mut dicho));
        dicho as isize == HECHO
    }
}

/// Pide a ese proceso que termine del todo. `false` si no tiene icono: la 0.5.0
/// y las de antes se cierran por su ventana.
pub fn pedir_salida(proceso: u32) -> bool {
    // SAFETY: solo se deja un mensaje; si la ventana ya no está, no pasa nada.
    ventana_de(proceso)
        .is_some_and(|una| unsafe { PostMessageW(Some(una), mensajes().salir, WPARAM(0), LPARAM(0)) }.is_ok())
}

/// Si ese proceso es un RustWaves con su icono.
pub fn es_rustwaves(proceso: u32) -> bool {
    ventana_de(proceso).is_some()
}

fn ventana_de(proceso: u32) -> Option<HWND> {
    let mut ventana = None;
    // SAFETY: cada ventana se usa solo para preguntar de quién es.
    unsafe {
        while let Ok(una) = FindWindowExW(None, ventana, CLASE, None) {
            let mut suyo = 0;
            GetWindowThreadProcessId(una, Some(&mut suyo));
            if suyo == proceso {
                return Some(una);
            }
            ventana = Some(una);
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfoExW, ICONINFOEXW};
    use super::*;

    /// Lo que se le habría dicho a Windows: qué, su letrero y su aviso.
    type Dichos = mpsc::Receiver<(NOTIFY_ICON_MESSAGE, String, String)>;

    fn leer(letras: &[u16]) -> String {
        String::from_utf16_lossy(letras.split(|c| *c == 0).next().unwrap())
    }

    /// Un icono que no se pone en ningún sitio. `acepta` es lo que contesta
    /// Windows al ponerlo.
    fn de_mentira(cual: &str, acepta: Arc<AtomicBool>) -> (Bandeja, Dichos, PathBuf) {
        let carpeta = PathBuf::from(format!(r"C:\Prueba\{cual}-{}", std::process::id()));
        let (dice, dichos) = mpsc::channel();
        let shell: Shell = Box::new(move |que, ficha| {
            let _ = dice.send((que, leer(&ficha.szTip), leer(&ficha.szInfo)));
            acepta.load(Ordering::Relaxed)
        });
        (Bandeja::con(&carpeta, shell, None, || {}).expect("sin ventana"), dichos, carpeta)
    }

    fn siguiente(dichos: &Dichos) -> (NOTIFY_ICON_MESSAGE, String, String) {
        dichos.recv_timeout(Duration::from_secs(5)).expect("no se le dijo nada a Windows")
    }

    fn mandar(b: &Bandeja, mensaje: u32, w: usize, l: isize) -> isize {
        // SAFETY: la ventana vive lo que `b`.
        unsafe { SendMessageW(HWND(b.ventana as *mut _), mensaje, Some(WPARAM(w)), Some(LPARAM(l))).0 }
    }

    #[test]
    fn el_icono_se_pone_cambia_avisa_y_se_quita() {
        let (mut b, dichos, _) = de_mentira("icono", Arc::new(AtomicBool::new(true)));
        assert!(!b.puesto());
        b.contar(Estado::Habla, "Micrófono encendido");
        assert_eq!(siguiente(&dichos), (NIM_ADD, "RustWaves\nMicrófono encendido".into(), String::new()));
        assert_eq!(siguiente(&dichos).0, NIM_SETVERSION);
        // Lo mismo otra vez no llega a Windows; lo distinto, sí.
        b.contar(Estado::Habla, "Micrófono encendido");
        b.contar(Estado::Ojo, "Señal baja");
        assert_eq!(siguiente(&dichos), (NIM_MODIFY, "RustWaves\nSeñal baja".into(), String::new()));
        assert!(b.puesto());
        b.avisar("Sigue", "Junto al reloj");
        assert_eq!(siguiente(&dichos).2, "Junto al reloj");
        // Al nacer otra barra de tareas, se pone de nuevo.
        mandar(&b, mensajes().barra, 0, 0);
        assert_eq!(siguiente(&dichos).0, NIM_ADD);
        assert_eq!(siguiente(&dichos).0, NIM_SETVERSION);
        drop(b);
        assert_eq!(siguiente(&dichos).0, NIM_DELETE);
    }

    #[test]
    fn el_dibujo_del_aviso_sigue_vivo_despues_de_pedirlo() {
        let (dice, dibujos) = mpsc::channel();
        let shell: Shell = Box::new(move |_, ficha| {
            let _ = dice.send(ficha.hBalloonIcon.0 as isize);
            true
        });
        let carpeta = PathBuf::from(format!(r"C:\Prueba\dibujo-{}", std::process::id()));
        let b = Bandeja::con(&carpeta, shell, None, || {}).expect("sin ventana");
        b.avisar("Sigue", "Junto al reloj");
        let dibujo = dibujos.recv_timeout(Duration::from_secs(5)).expect("no se avisó");
        // Vuelve cuando el hilo del icono ya acabó con el aviso.
        mandar(&b, WM_TIMER, 1, 0);
        // SAFETY: solo pregunta; con uno que ya no está contesta cero.
        let vivo = |d: isize| unsafe { GetIconInfoExW(HICON(d as *mut _), &mut info()) }.as_bool();
        assert!(vivo(dibujo), "Windows lo lee después");
        drop(b);
        assert!(!vivo(dibujo), "y al cerrar se suelta");
    }

    #[test]
    fn la_pregunta_no_se_guarda_para_despues_y_se_puede_quitar() {
        let (dice, dichos) = mpsc::channel();
        let shell: Shell = Box::new(move |_, ficha| {
            let _ = dice.send((ficha.uFlags, leer(&ficha.szInfoTitle), leer(&ficha.szInfo)));
            true
        });
        let b = Bandeja::con(Path::new(r"C:\Prueba\pregunta"), shell, None, || {}).expect("sin ventana");
        let dicho = || dichos.recv_timeout(Duration::from_secs(5)).expect("no se avisó");
        b.avisar_ya("Pixel 8 quiere enviarte 3 fotos", "Tienes 1 minuto.");
        let (que, titulo, texto) = dicho();
        assert_eq!(que, NIF_INFO | NIF_REALTIME);
        assert_eq!((titulo.as_str(), texto.as_str()), ("Pixel 8 quiere enviarte 3 fotos", "Tienes 1 minuto."));
        b.retirar_aviso();
        assert_eq!(dicho(), (NIF_INFO, String::new(), String::new()), "sin texto, Windows lo quita");
        b.avisar("Batería baja", "15 %");
        assert_eq!(dicho().0, NIF_INFO, "los demás esperan su turno");
    }

    fn info() -> ICONINFOEXW {
        ICONINFOEXW { cbSize: size_of::<ICONINFOEXW>() as u32, ..Default::default() }
    }

    #[test]
    fn sin_barra_de_tareas_no_se_da_por_puesto_hasta_que_nace() {
        let acepta = Arc::new(AtomicBool::new(false));
        let (mut b, _dichos, _) = de_mentira("barra", acepta.clone());
        b.contar(Estado::Bien, "Señal buena");
        mandar(&b, WM_TIMER, 1, 0);
        assert!(!b.puesto());
        acepta.store(true, Ordering::Relaxed);
        mandar(&b, mensajes().barra, 0, 0);
        assert!(b.puesto());
    }

    #[test]
    fn un_icono_que_entro_sin_decirlo_no_cuenta_hasta_entender_los_clics() {
        // Windows tarda: dice que no lo puso, pero está.
        let version = Arc::new(AtomicBool::new(false));
        let (acepta, (dice, dichos)) = (version.clone(), mpsc::channel());
        let shell: Shell = Box::new(move |que, _| {
            let _ = dice.send(que);
            que == NIM_MODIFY || que == NIM_SETVERSION && acepta.load(Ordering::Relaxed)
        });
        let mut b = Bandeja::con(Path::new(r"C:\Prueba\tarde"), shell, None, || {}).expect("sin ventana");
        b.contar(Estado::Bien, "Señal buena");
        mandar(&b, WM_TIMER, 1, 0);
        assert!(!b.puesto(), "la X no puede esconderla con un icono sordo");
        dichos.try_iter().for_each(drop);
        version.store(true, Ordering::Relaxed);
        mandar(&b, WM_TIMER, 1, 0);
        assert!(b.puesto());
        // El reintento de verdad puede colarse antes: no tiene por qué ser lo último.
        assert!(dichos.try_iter().any(|que| que == NIM_SETVERSION));
    }

    #[test]
    fn la_segunda_espera_a_la_que_aun_esta_abriendo() {
        let carpeta = PathBuf::from(format!(r"C:\Prueba\turno-{}", std::process::id()));
        assert!(ser_la_unica(&carpeta));
        // Otro hilo hace de otro proceso: el turno es de quien lo tomó.
        let suya = carpeta.clone();
        let segunda = thread::spawn(move || ser_la_unica(&suya));
        thread::sleep(Duration::from_millis(300));
        assert!(!segunda.is_finished(), "no la esperó");
        let b = Bandeja::con(&carpeta, Box::new(|_, _| true), None, || {}).expect("sin ventana");
        assert!(!segunda.join().unwrap());
        assert_eq!(b.evento(), Some(Evento::Abrir));
    }

    #[test]
    fn los_gestos_del_icono_y_quien_pide_cerrar() {
        // `tocado` se prueba sin ventana: así no intenta ponerse al frente.
        let (b, _dichos, _) = de_mentira("gestos", Arc::new(AtomicBool::new(true)));
        let tocar = |gesto: u32, w: usize| {
            b.comun.tocado(HWND::default(), WPARAM(w), LPARAM((gesto | 1 << 16) as isize));
            b.evento()
        };
        for gesto in [NIN_SELECT, NIN_KEYSELECT, NIN_BALLOONUSERCLICK] {
            assert_eq!(tocar(gesto, 0), Some(Evento::Abrir));
        }
        assert_eq!(tocar(0x0200, 0), None, "mover el ratón no es nada");
        // (−5, 7): el signo se conserva.
        let Some(Evento::Menu(lugar)) = tocar(WM_CONTEXTMENU, 0x0007_FFFB) else { panic!("sin menú") };
        assert_eq!(lugar.en, (-5, 7));
        assert!(lugar.escala >= 1.0 && lugar.area[0] < lugar.area[2] && lugar.area[1] < lugar.area[3]);
        // Quien cierra ventanas a ciegas cierra el programa, no solo lo esconde.
        mandar(&b, WM_CLOSE, 0, 0);
        assert_eq!(b.evento(), Some(Evento::Cerrar));
        mandar(&b, WM_ENDSESSION, 1, ENDSESSION_CLOSEAPP);
        assert_eq!(b.evento(), Some(Evento::Cerrar));
        mandar(&b, WM_ENDSESSION, 0, ENDSESSION_CLOSEAPP);
        assert_eq!(b.evento(), None, "al final no se cierra");
        mandar(&b, mensajes().salir, 0, 0);
        assert_eq!(b.evento(), Some(Evento::Cerrar));
    }

    #[test]
    fn se_halla_la_otra_abierta_solo_con_sus_mismos_datos() {
        // Ni las mayúsculas ni la que se está cerrando cuentan como otra.
        let (b, _dichos, carpeta) = de_mentira("otra", Arc::new(AtomicBool::new(true)));
        let busca = |titulo_de: &Path| unsafe { FindWindowW(CLASE, &titulo(titulo_de)) }.map(|v| v.0 as isize).ok();
        assert_eq!(busca(&carpeta), Some(b.ventana));
        assert_eq!(busca(Path::new(&carpeta.to_string_lossy().to_uppercase())), Some(b.ventana));
        assert_eq!(busca(&carpeta.join("portable")), None);
        assert!(!despertar_a_la_otra(&carpeta.join("portable")));
        b.despedirse();
        assert!(!despertar_a_la_otra(&carpeta), "se está cerrando");
        assert_eq!(b.evento(), None);
        // La del 0 no es de nadie.
        assert!(!pedir_salida(0));
    }

    #[test]
    fn el_atajo_avisa_y_unas_teclas_ocupadas_no_se_toman() {
        let (b, _dichos, _) = de_mentira("atajo", Arc::new(AtomicBool::new(true)));
        let (otra, _, _) = de_mentira("atajo-otra", Arc::new(AtomicBool::new(true)));
        // Unas que no usa nadie: se toman un instante de verdad.
        let teclas = Teclas { ctrl: true, alt: true, shift: true, win: false, tecla: 0x87 };
        assert!(b.atajo(Cual::Silencio, Some(teclas)));
        assert!(!otra.atajo(Cual::Silencio, Some(teclas)), "ya las tiene la primera");
        mandar(&b, WM_HOTKEY, 1, 0);
        assert_eq!(b.evento(), Some(Evento::Atajo));
        // Al soltarlas quedan libres.
        assert!(b.atajo(Cual::Silencio, None));
        assert!(otra.atajo(Cual::Silencio, Some(teclas)));
        assert!(otra.atajo(Cual::Silencio, None));
    }

    #[test]
    fn las_dos_combinaciones_van_cada_una_con_su_numero() {
        let (b, _dichos, _) = de_mentira("dos", Arc::new(AtomicBool::new(true)));
        let (otra, _, _) = de_mentira("dos-otra", Arc::new(AtomicBool::new(true)));
        // Unas que no usa nadie, y que no son las de la otra prueba.
        let con = |tecla| Teclas { ctrl: true, alt: true, shift: true, win: false, tecla };
        let (f22, f23) = (con(0x85), con(0x86));
        let libre = |teclas| otra.atajo(Cual::Silencio, Some(teclas)) && otra.atajo(Cual::Silencio, None);
        assert!(b.atajo(Cual::Silencio, Some(f22)) && b.atajo(Cual::Enviar, Some(f23)));
        assert!(!libre(f22) && !libre(f23), "están las dos puestas");
        assert!(b.atajo(Cual::Silencio, None));
        assert!(libre(f22) && !libre(f23), "soltar una deja la otra");
        assert!(b.atajo(Cual::Enviar, None));
        assert!(libre(f23));
        for (numero, evento) in [(1, Evento::Atajo), (2, Evento::LoCopiado)] {
            mandar(&b, WM_HOTKEY, numero, 0);
            assert_eq!(b.evento(), Some(evento));
        }
    }

    #[test]
    fn un_letrero_largo_se_corta_sin_partir_una_letra() {
        let mut sitio = [9u16; 4];
        copiar("ab😀", &mut sitio);
        assert_eq!(leer(&sitio), "ab");
        copiar("abcdef", &mut sitio);
        assert_eq!(leer(&sitio), "abc");
    }
}
