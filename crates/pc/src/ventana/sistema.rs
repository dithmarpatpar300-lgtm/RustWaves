//! Lo que se le pide a Windows: el fondo translúcido de la ventana, abrirse al
//! iniciar sesión y avisar de un fallo sin consola.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetWindowTextW, MB_ICONERROR, MB_OK, MessageBoxW,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

fn poner(ventana: HWND, que: DWMWINDOWATTRIBUTE, valor: i32) -> bool {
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

/// Si Windows abre al iniciar sesión **este** programa: la instalada y la
/// portable comparten la entrada, y ninguna debe mostrar ni borrar la de la otra.
pub fn inicia_con_windows() -> bool {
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
    let largo = orden.iter().position(|c| *c == 0).unwrap_or(0);
    let Ok(programa) = std::env::current_exe() else { return false };
    leido.is_ok() && apunta_a(&String::from_utf16_lossy(&orden[..largo]), &programa)
}

fn apunta_a(orden: &str, programa: &Path) -> bool {
    orden.trim_matches('"').to_lowercase() == programa.to_string_lossy().to_lowercase()
}

/// Apunta (o borra) este programa en lo que Windows abre al iniciar sesión.
pub fn iniciar_con_windows(si: bool) {
    if !si {
        // SAFETY: nombres fijos terminados en cero.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUTA, NOMBRE) };
        return;
    }
    let Ok(programa) = std::env::current_exe() else { return };
    // Entre comillas: la carpeta puede tener espacios.
    let orden: Vec<u16> = format!("\"{}\"", programa.display()).encode_utf16().chain([0]).collect();
    // SAFETY: se pasan los bytes de `orden`, que vive durante la llamada.
    let _ = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, RUTA, NOMBRE, REG_SZ.0, Some(orden.as_ptr().cast()), (orden.len() * 2) as u32)
    };
}

pub fn avisar_fallo(que: &str) {
    // SAFETY: las cadenas viven durante la llamada.
    unsafe { MessageBoxW(None, &HSTRING::from(que), w!("RustWaves"), MB_OK | MB_ICONERROR) };
}

#[cfg(test)]
mod pruebas {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};

    use super::*;

    fn ventana(titulo: PCWSTR) -> HWND {
        let clase = w!("STATIC");
        // SAFETY: clase de Windows y cadenas fijas; se destruye en la prueba.
        unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), clase, titulo, WS_POPUP, 0, 0, 16, 16, None, None, None, None)
        }
        .expect("ventana")
    }

    #[test]
    fn el_arranque_de_otra_copia_no_cuenta_como_propio() {
        let este = Path::new(r"C:\Archivos de programa\RustWaves\rustwaves.exe");
        assert!(apunta_a("\"c:\\archivos de programa\\rustwaves\\RustWaves.exe\"", este));
        assert!(!apunta_a("\"E:\\portable\\rustwaves.exe\"", este));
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
