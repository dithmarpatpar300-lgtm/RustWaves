//! Lo que se le pide a Windows: el idioma, la carpeta, la hora y las
//! direcciones; proteger la clave; el fondo translúcido de la ventana, abrirse
//! al iniciar sesión, el portapapeles y avisar de un fallo sin consola.

mod fuentes;

use std::ffi::OsString;
use std::fs::File;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HLOCAL, HWND, LPARAM, LRESULT, LocalFree, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC,
};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW, GetTickCount64};
use windows::Win32::System::Threading::{GetCurrentThreadId, SetProcessShutdownParameters};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DispatchMessageW, EnumThreadWindows, GetIconInfo, GetMessageW,
    GetWindowTextW, HICON, ICONINFO, MB_ICONERROR, MB_OK, MSG, MessageBoxW, RegisterClassW, WINDOW_EX_STYLE,
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use cpal::traits::DeviceTrait;

use crate::fichas::Fecha;
use crate::ventana::ESCONDIDO;

pub use self::fuentes::*;

/// El icono que Windows enseña para ese programa: su lado y sus puntos en RGBA.
pub fn icono_de(ruta: &str) -> Option<(usize, Vec<u8>)> {
    if !Path::new(ruta).is_absolute() || !Path::new(ruta).is_file() {
        return None;
    }
    let ruta = HSTRING::from(ruta);
    let mut ficha = SHFILEINFOW::default();
    // SAFETY: `ficha` lleva su tamaño; el icono que entrega se destruye aquí.
    unsafe {
        let pedido = SHGFI_ICON | SHGFI_LARGEICON;
        let tam = size_of::<SHFILEINFOW>() as u32;
        if SHGetFileInfoW(&ruta, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut ficha), tam, pedido) == 0 {
            return None;
        }
        let puntos = puntos_del_icono(ficha.hIcon);
        let _ = DestroyIcon(ficha.hIcon);
        puntos
    }
}

/// # Safety
/// `icono` tiene que ser un icono válido.
pub unsafe fn puntos_del_icono(icono: HICON) -> Option<(usize, Vec<u8>)> {
    let mut partes = ICONINFO::default();
    // SAFETY: Windows entrega dos mapas de bits que se sueltan aquí; cada lectura
    // cabe en `puntos`, del tamaño que se le declara.
    unsafe {
        GetIconInfo(icono, &mut partes).ok()?;
        let leer = || {
            let mut mapa = BITMAP::default();
            let tam = size_of::<BITMAP>() as i32;
            if GetObjectW(partes.hbmColor.into(), tam, Some((&raw mut mapa).cast())) != tam {
                return None;
            }
            let lado = usize::try_from(mapa.bmWidth).ok().filter(|l| (1..=256).contains(l))?;
            let mut pedido = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: lado as i32,
                    // En negativo: la primera fila es la de arriba.
                    biHeight: -(lado as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut puntos = vec![0u8; lado * lado * 4];
            let pantalla = GetDC(None);
            let leidas = GetDIBits(
                pantalla,
                partes.hbmColor,
                0,
                lado as u32,
                Some(puntos.as_mut_ptr().cast()),
                &mut pedido,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, pantalla);
            // Los iconos sin transparencia (todo el canal a cero) se dejan a la letra.
            (leidas as usize == lado && puntos.chunks(4).any(|p| p[3] != 0)).then_some((lado, puntos))
        };
        let leido = leer();
        let _ = DeleteObject(partes.hbmColor.into());
        let _ = DeleteObject(partes.hbmMask.into());
        leido.map(|(lado, mut puntos)| {
            // Windows los da como azul, verde, rojo.
            puntos.chunks_mut(4).for_each(|p| p.swap(0, 2));
            (lado, puntos)
        })
    }
}

/// La entrada del cable virtual (VB-CABLE): lo que llega sale por «CABLE
/// Output», que las demás aplicaciones usan como micrófono.
pub const CABLE: &str = "CABLE Input";

/// Lo que hay que elegir como micrófono en las aplicaciones.
pub const CABLE_SALIDA: &str = "CABLE Output";

pub fn anfitrion() -> Result<cpal::Host, cpal::Error> {
    Ok(cpal::default_host())
}

pub fn nombre(salida: &cpal::Device) -> String {
    salida.description().map(|x| x.name().to_string()).unwrap_or_default()
}

/// En Windows toda salida sirve para oírse.
pub fn se_oye(_salida: &cpal::Device) -> bool {
    true
}

/// El formato propio de la salida, como Windows lo da.
pub fn formato(salida: &cpal::Device) -> Result<(cpal::StreamConfig, cpal::SampleFormat), cpal::Error> {
    let config = salida.default_output_config()?;
    let formato = config.sample_format();
    Ok((config.into(), formato))
}

/// En Windows el micrófono lo pone VB-CABLE: no hay nada que crear ni quitar.
pub struct Microfono;

impl Microfono {
    pub fn nuevo(_carpeta: &Path) -> Microfono {
        Microfono
    }

    /// El cable lo instala la persona: aquí no hay nada que cuidar.
    pub fn propio(&self) -> bool {
        false
    }

    pub fn asegurar(&self) -> Option<(bool, bool)> {
        None
    }
}

/// Crea la carpeta de datos.
pub fn crear_carpeta(carpeta: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(carpeta)
}

/// Lee el archivo de la clave, todavía cifrada.
pub fn leer_clave(ruta: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(ruta)
}

/// Si Windows está en español.
pub fn en_espanol() -> bool {
    paquete::en_espanol()
}

/// Qué clase de copia está corriendo.
pub fn copia() -> crate::actualizar::Copia {
    let programa = std::env::current_exe().unwrap_or_default();
    let archivos = paquete::archivos_de_programa();
    crate::actualizar::copia_de(&programa, archivos.as_deref(), crate::instalar::hay_msi())
}

/// El `curl` de Windows, por su ruta y sin consola.
pub fn curl() -> Option<std::process::Command> {
    use std::os::windows::process::CommandExt;
    let sistema = paquete::carpeta_conocida(&windows::Win32::UI::Shell::FOLDERID_System)?;
    let mut orden = std::process::Command::new(sistema.join("curl.exe"));
    // CREATE_NO_WINDOW.
    orden.creation_flags(0x0800_0000);
    Some(orden)
}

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

/// La hora del reloj de la PC.
pub fn ahora() -> Fecha {
    // SAFETY: no recibe nada y devuelve una estructura por valor.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let corto = |n: u16| u8::try_from(n).unwrap_or_default();
    Fecha { anio: t.wYear, mes: corto(t.wMonth), dia: corto(t.wDay), hora: corto(t.wHour), minuto: corto(t.wMinute) }
}

/// Cuánto lleva encendida esta PC y cuánto de eso ha estado despierta.
pub fn relojes() -> (Duration, Duration) {
    let mut despierta = 0;
    // SAFETY: la primera no recibe nada; la segunda escribe un número en `despierta`.
    let encendida = unsafe {
        let _ = QueryUnbiasedInterruptTime(&mut despierta);
        GetTickCount64()
    };
    // El segundo viene en décimas de microsegundo.
    (Duration::from_millis(encendida), Duration::from_micros(despierta / 10))
}

/// La batería de esta PC: de 0 a 100 y si se está cargando. `None` si no tiene
/// o no se sabe.
pub fn bateria() -> Option<(u8, bool)> {
    let mut energia = SYSTEM_POWER_STATUS::default();
    // SAFETY: Windows solo escribe en `energia`, que vive durante la llamada.
    unsafe { GetSystemPowerStatus(&mut energia) }.ok()?;
    de_la_energia(energia.BatteryFlag, energia.BatteryLifePercent)
}

/// `estado` en 255 es «no se sabe», y se mira antes que sus bits: 128, sin
/// batería; 8, cargando. Una carga de más de 100 tampoco se sabe.
fn de_la_energia(estado: u8, carga: u8) -> Option<(u8, bool)> {
    (estado != 255 && estado & 128 == 0 && carga <= 100).then_some((carga, estado & 8 != 0))
}

/// El nombre por el que esta PC contesta en la red; vacío si no se sabe.
pub fn nombre_en_la_red() -> String {
    let mut texto = [0u16; 256];
    let mut largo = texto.len() as u32;
    // SAFETY: `texto` y su tamaño, `largo`, viven durante la llamada.
    let dicho = unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(texto.as_mut_ptr())), &mut largo) };
    dicho.map(|()| String::from_utf16_lossy(&texto[..largo as usize])).unwrap_or_default()
}

/// Las direcciones de esta PC, sin filtrar.
pub fn direcciones() -> Vec<IpAddr> {
    let Ok(nombre) = std::env::var("COMPUTERNAME") else {
        return Vec::new();
    };
    let Ok(halladas) = (nombre.as_str(), 0).to_socket_addrs() else {
        return Vec::new();
    };
    halladas.map(|d| d.ip()).collect()
}

/// Cifra o descifra `datos` con la clave del usuario de Windows.
pub fn proteger(datos: &[u8], cifrar: bool) -> windows::core::Result<Vec<u8>> {
    let entrada = CRYPT_INTEGER_BLOB {
        cbData: datos.len() as u32,
        pbData: datos.as_ptr().cast_mut(),
    };
    let mut salida = CRYPT_INTEGER_BLOB { cbData: 0, pbData: ptr::null_mut() };
    // SAFETY: `entrada` apunta a `datos`, que vive durante la llamada y Windows
    // no la escribe; `salida` la reserva Windows y se libera aquí mismo.
    unsafe {
        if cifrar {
            CryptProtectData(&entrada, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)?;
        } else {
            CryptUnprotectData(&entrada, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)?;
        }
        let copia = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(salida.pbData.cast())));
        Ok(copia)
    }
}

/// El archivo donde se escribe la clave antes de darle su nombre.
pub fn crear(ruta: &Path) -> std::io::Result<File> {
    File::create(ruta)
}

/// Da a `temporal` su nombre definitivo sin pisar lo que ya esté. No usa un
/// enlace duro: las memorias en FAT32 o exFAT no los tienen.
pub fn colocar(temporal: &Path, ruta: &Path) -> std::io::Result<()> {
    let (de, a) = (HSTRING::from(temporal.as_os_str()), HSTRING::from(ruta.as_os_str()));
    // SAFETY: las cadenas viven durante la llamada. Sin `REPLACE_EXISTING`,
    // falla si ya hay una.
    unsafe { MoveFileExW(&de, &a, MOVEFILE_WRITE_THROUGH) }
        // Los 16 bits bajos son el error de Windows, que dice de qué clase es.
        .map_err(|e| std::io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
}

/// Cambia cómo muestra Windows esa ventana. `false` si no sabe hacerlo.
pub fn poner(ventana: HWND, que: DWMWINDOWATTRIBUTE, valor: i32) -> bool {
    // SAFETY: se pasa un entero de 4 bytes y su tamaño.
    unsafe { DwmSetWindowAttribute(ventana, que, (&raw const valor).cast(), 4) }.is_ok()
}

/// Si es la ventana de la app: el hilo tiene además otras ocultas, y con el
/// fondo puesto se verían.
fn es_de_la_app(ventana: HWND) -> bool {
    let mut titulo = [0u16; 16];
    // SAFETY: escribe como mucho lo que cabe en `titulo`.
    let largo = unsafe { GetWindowTextW(ventana, &mut titulo) };
    titulo[..largo.max(0) as usize].iter().copied().eq("RustWaves".encode_utf16())
}

unsafe extern "system" fn vestir(ventana: HWND, hecho: LPARAM) -> BOOL {
    if !es_de_la_app(ventana) {
        return true.into();
    }
    poner(ventana, DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
    // Esquinas redondas y Mica Alt. No se extiende el marco: Windows pintaría
    // sus propios botones debajo de los nuestros.
    poner(ventana, DWMWA_WINDOW_CORNER_PREFERENCE, 2);
    if poner(ventana, DWMWA_SYSTEMBACKDROP_TYPE, 4) {
        // SAFETY: `hecho` apunta al `bool` de `mica`, que espera a que termine.
        unsafe { *(hecho.0 as *mut bool) = true };
    }
    true.into()
}

/// Pone el fondo translúcido a la ventana de la app en este hilo. `false` si
/// este Windows no lo tiene y hay que pintar un fondo liso.
pub fn mica() -> bool {
    let mut hecho = false;
    // SAFETY: la llamada es síncrona y `hecho` sigue vivo mientras dura.
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(vestir), LPARAM((&raw mut hecho) as isize));
    }
    hecho
}

const RUTA: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NOMBRE: PCWSTR = w!("RustWaves");

/// Lo que Windows abre como RustWaves al iniciar sesión; vacío si nada.
fn orden_de_inicio() -> String {
    let mut orden = [0u16; 1024];
    let mut bytes = size_of_val(&orden) as u32;
    // SAFETY: `orden` tiene los `bytes` que se declaran.
    let leido = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUTA,
            NOMBRE,
            RRF_RT_REG_SZ,
            None,
            Some(orden.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    let largo = orden.iter().position(|c| *c == 0).filter(|_| leido.is_ok()).unwrap_or(0);
    String::from_utf16_lossy(&orden[..largo])
}

/// Si Windows abre al iniciar sesión **este** programa: la instalada y la
/// portable comparten la entrada, y ninguna debe mostrar ni borrar la de la otra.
pub fn inicia_con_la_sesion() -> bool {
    std::env::current_exe().is_ok_and(|programa| apunta_a(&orden_de_inicio(), &programa).is_some())
}

/// Si esa orden abre `programa`, y si lo abre ya escondido: hasta la 0.5.0 no.
fn apunta_a(orden: &str, programa: &Path) -> Option<bool> {
    let (abre, escondido) = match orden.strip_suffix(ESCONDIDO) {
        Some(abre) => (abre.trim_end(), true),
        None => (orden, false),
    };
    (abre.trim_matches('"').to_lowercase() == programa.to_string_lossy().to_lowercase()).then_some(escondido)
}

/// Entre comillas: la carpeta puede tener espacios.
fn para_abrir(programa: &Path) -> String {
    format!("\"{}\" {ESCONDIDO}", programa.display())
}

/// La entrada que dejó una versión de antes abría la ventana; desde ahora, solo
/// su icono. No la crea ni toca la de otra copia.
pub fn renovar_inicio() {
    if std::env::current_exe().is_ok_and(|programa| apunta_a(&orden_de_inicio(), &programa) == Some(false)) {
        iniciar_con_la_sesion(true);
    }
}

/// Apunta (o borra) este programa en lo que Windows abre al iniciar sesión.
pub fn iniciar_con_la_sesion(si: bool) {
    if !si {
        // SAFETY: nombres fijos terminados en cero.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUTA, NOMBRE) };
        return;
    }
    let Ok(programa) = std::env::current_exe() else { return };
    let orden: Vec<u16> = para_abrir(&programa).encode_utf16().chain([0]).collect();
    // SAFETY: se pasan los bytes de `orden`, que vive durante la llamada.
    let _ = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, RUTA, NOMBRE, REG_SZ.0, Some(orden.as_ptr().cast()), (orden.len() * 2) as u32)
    };
}

/// Qué Windows es, con su compilación: «Windows 11 (26100)».
pub fn sistema() -> String {
    let mut valor = [0u16; 16];
    let mut bytes = size_of_val(&valor) as u32;
    let clave = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let destino = Some(valor.as_mut_ptr().cast());
    let nombre = w!("CurrentBuildNumber");
    // SAFETY: `valor` tiene los `bytes` que se declaran.
    let leido = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, clave, nombre, RRF_RT_REG_SZ, None, destino, Some(&raw mut bytes)) };
    let largo = valor.iter().position(|c| *c == 0).filter(|_| leido.is_ok()).unwrap_or(0);
    match String::from_utf16_lossy(&valor[..largo]).parse::<u32>() {
        // Windows 11 empezó en la 22000.
        Ok(n) => format!("Windows {} ({n})", if n >= 22_000 { 11 } else { 10 }),
        Err(_) => "Windows".into(),
    }
}

/// Si aquí se puede copiar al portapapeles: si no, «Copiar» no se muestra.
pub const COPIA: bool = true;

/// Deja `texto` en el portapapeles de Windows. `false` si no se pudo: otro
/// programa lo puede tener abierto.
pub fn copiar(texto: &str) -> bool {
    let letras: Vec<u16> = texto.encode_utf16().chain([0]).collect();
    // SAFETY: el bloque tiene sitio para `letras` entero. Si Windows lo acepta
    // pasa a ser suyo; si no, se libera aquí.
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let puesto = EmptyClipboard().is_ok()
            && GlobalAlloc(GMEM_MOVEABLE, letras.len() * 2).is_ok_and(|bloque| {
                let destino = GlobalLock(bloque).cast::<u16>();
                if !destino.is_null() {
                    destino.copy_from_nonoverlapping(letras.as_ptr(), letras.len());
                    let _ = GlobalUnlock(bloque);
                    if SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(bloque.0))).is_ok() {
                        return true;
                    }
                }
                let _ = GlobalFree(Some(bloque));
                false
            });
        let _ = CloseClipboard();
        puesto
    }
}

/// Si Windows deja animar («Efectos de animación»).
pub fn animaciones() -> bool {
    let mut si = BOOL(1);
    // SAFETY: esta consulta escribe un `BOOL` donde se le dice.
    let leido = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut si).cast()), Default::default())
    };
    leido.is_err() || si.as_bool()
}

pub fn avisar_fallo(que: &str) {
    // SAFETY: las cadenas viven durante la llamada.
    unsafe { MessageBoxW(None, &HSTRING::from(que), w!("RustWaves"), MB_OK | MB_ICONERROR) };
}

/// Lo que hay que hacer antes de que Windows cierre el programa.
static AL_CERRAR: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

fn cerrar() {
    if let Some(devolver) = AL_CERRAR.get() {
        devolver();
    }
}

/// Windows solo pregunta esto a ventanas de primer nivel.
unsafe extern "system" fn de_apagado(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensaje {
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if w.0 != 0 {
                cerrar();
            }
            LRESULT(0)
        }
        // SAFETY: lo demás, como cualquier ventana.
        _ => unsafe { DefWindowProcW(ventana, mensaje, w, l) },
    }
}

/// Ctrl+C o cerrar la consola. Con `false`, Windows cierra como siempre.
unsafe extern "system" fn de_consola(_: u32) -> BOOL {
    cerrar();
    BOOL(0)
}

/// El más alto de los que Windows deja a una app: se cierra antes que las otras.
const ANTES_QUE_LAS_DEMAS: u32 = 0x3FF;

/// Llama a `devolver` cuando Windows va a cerrar el programa sin esperarlo: al
/// apagar o cerrar la sesión, al cerrar la consola o con Ctrl+C. Una vez por
/// proceso. Devuelve la ventana oculta que recibe el aviso.
pub fn al_apagar(devolver: impl Fn() + Send + Sync + 'static) -> Option<isize> {
    AL_CERRAR.set(Box::new(devolver)).ok()?;
    // SAFETY: un número y ninguna bandera. Si Windows no lo da, queda el suyo.
    let _ = unsafe { SetProcessShutdownParameters(ANTES_QUE_LAS_DEMAS, 0) };
    // SAFETY: la función vive lo que el programa. Sin consola no hace nada.
    let _ = unsafe { SetConsoleCtrlHandler(Some(de_consola), true) };
    let (lista, espera) = mpsc::channel();
    thread::Builder::new().name("apagado".into()).spawn(move || {
        let clase = w!("RustWavesApagado");
        // SAFETY: la clase y su función viven lo que el programa; la ventana es
        // de este hilo, que atiende sus mensajes.
        unsafe {
            let tipo = WNDCLASSW { lpfnWndProc: Some(de_apagado), lpszClassName: clase, ..Default::default() };
            RegisterClassW(&tipo);
            let Ok(oculta) = CreateWindowExW(WINDOW_EX_STYLE(0), clase, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
            else {
                return;
            };
            let _ = lista.send(oculta.0 as isize);
            let mut mensaje = MSG::default();
            while GetMessageW(&mut mensaje, None, 0, 0).0 > 0 {
                DispatchMessageW(&mensaje);
            }
        }
    })
    .ok()?;
    espera.recv().ok()
}

#[cfg(test)]
mod pruebas {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::Win32::System::Threading::GetProcessShutdownParameters;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, SendMessageW};

    use super::*;

    fn de(programa: &Path, equipo: &str) -> PathBuf {
        carpeta_de(Some(programa), Some("local".into()), Some(equipo.into()), Some("ana".into())).unwrap()
    }

    #[test]
    fn solo_se_dice_la_bateria_que_se_sabe() {
        // Sin cargar, cargando, los dos topes y los bits de «alta» y «baja».
        assert_eq!(de_la_energia(0, 62), Some((62, false)));
        assert_eq!(de_la_energia(8, 62), Some((62, true)));
        assert_eq!(de_la_energia(1, 100), Some((100, false)));
        assert_eq!(de_la_energia(4 | 2, 0), Some((0, false)));
        // Sin batería, sin saberse (aunque tenga el bit de cargando) y sin carga.
        for (estado, carga) in [(128, 62), (128, 255), (255, 62), (0, 101), (0, 255), (8, 255)] {
            assert_eq!(de_la_energia(estado, carga), None, "{estado} {carga}");
        }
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

    fn ventana(titulo: PCWSTR) -> HWND {
        let clase = w!("STATIC");
        // SAFETY: clase de Windows y cadenas fijas; se destruye en la prueba.
        unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), clase, titulo, WS_POPUP, 0, 0, 16, 16, None, None, None, None)
        }
        .expect("ventana")
    }

    #[test]
    fn al_apagar_windows_se_devuelve_antes_de_contestar() {
        static VECES: AtomicUsize = AtomicUsize::new(0);
        let oculta = al_apagar(|| {
            VECES.fetch_add(1, Ordering::SeqCst);
        });
        let oculta = HWND(oculta.expect("sin ventana") as *mut _);
        let decir = |mensaje, sigue: usize| {
            // SAFETY: la ventana vive lo que el proceso.
            unsafe { SendMessageW(oculta, mensaje, Some(WPARAM(sigue)), Some(LPARAM(0))).0 }
        };
        assert_eq!(decir(WM_QUERYENDSESSION, 0), 1, "no se frena el apagado");
        // Si al final no se apaga, no se toca nada.
        decir(WM_ENDSESSION, 0);
        assert_eq!(VECES.load(Ordering::SeqCst), 0);
        decir(WM_ENDSESSION, 1);
        assert_eq!(VECES.load(Ordering::SeqCst), 1);
        // Windows cierra de mayor a menor nivel, y las demás van en 0x280: una
        // app ya cerrada no puede recuperar su volumen.
        let (mut nivel, mut banderas) = (0u32, 0u32);
        // SAFETY: dos salidas propias.
        unsafe { GetProcessShutdownParameters(&mut nivel, &mut banderas) }.expect("sin nivel");
        assert_eq!(nivel, ANTES_QUE_LAS_DEMAS);
    }

    #[test]
    fn el_arranque_de_otra_copia_no_cuenta_como_propio() {
        let este = Path::new(r"C:\Archivos de programa\RustWaves\rustwaves.exe");
        assert_eq!(apunta_a("\"c:\\archivos de programa\\rustwaves\\RustWaves.exe\"", este), Some(false));
        assert_eq!(apunta_a("\"E:\\portable\\rustwaves.exe\"", este), None);
        assert_eq!(apunta_a("\"E:\\portable\\rustwaves.exe\" --escondido", este), None);
        assert_eq!(apunta_a("", este), None);
    }

    #[test]
    fn lo_que_se_apunta_abre_escondido_y_se_reconoce() {
        let este = Path::new(r"C:\Archivos de programa\RustWaves\rustwaves.exe");
        assert_eq!(para_abrir(este), r#""C:\Archivos de programa\RustWaves\rustwaves.exe" --escondido"#);
        assert_eq!(apunta_a(&para_abrir(este), este), Some(true));
    }

    fn pegado() -> Option<String> {
        // SAFETY: se lee mientras el portapapeles está abierto y bloqueado, y
        // solo hasta el primer cero.
        unsafe {
            OpenClipboard(None).ok()?;
            let leido = GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok().and_then(|dato| {
                let bloque = HGLOBAL(dato.0);
                let inicio = GlobalLock(bloque).cast::<u16>();
                if inicio.is_null() {
                    return None;
                }
                let largo = (0..).take_while(|i| *inicio.add(*i) != 0).count();
                let texto = String::from_utf16_lossy(std::slice::from_raw_parts(inicio, largo));
                let _ = GlobalUnlock(bloque);
                Some(texto)
            });
            let _ = CloseClipboard();
            leido
        }
    }

    #[test]
    fn cada_programa_tiene_su_icono() {
        let explorador = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("explorer.exe");
        let (lado, puntos) = icono_de(explorador.to_str().unwrap()).expect("sin icono");
        assert_eq!(puntos.len(), lado * lado * 4);
        assert!(puntos.chunks(4).any(|p| p[3] == 255) && puntos.chunks(4).any(|p| p[3] == 0), "sin recorte");
        // Sin ruta completa o sin programa se usa la letra.
        assert!(icono_de("explorer.exe").is_none());
        assert!(icono_de(r"C:\no\existe.exe").is_none());
    }

    /// Pisa el portapapeles de quien la corre: solo a mano (`--ignored`).
    #[test]
    #[ignore = "pisa el portapapeles"]
    fn copiar_llega_al_portapapeles() {
        assert!(copiar("CABLE Output · ñ"), "no se pudo copiar");
        assert_eq!(pegado().as_deref(), Some("CABLE Output · ñ"));
    }

    /// La biblioteca de ventanas crea otra de 16×16, sin título, en la esquina:
    /// con el fondo puesto se vería como un cuadrito. Pide Windows 11.
    #[test]
    fn solo_se_viste_la_ventana_de_la_app() {
        let ajena = ventana(w!(""));
        assert!(!mica(), "se vistió una ventana que no es la de la app");
        let propia = ventana(w!("RustWaves"));
        assert!(mica());
        for v in [ajena, propia] {
            // SAFETY: la creó este hilo.
            let _ = unsafe { DestroyWindow(v) };
        }
    }
}
