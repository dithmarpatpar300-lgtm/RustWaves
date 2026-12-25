//! `setup-rustwaves.exe`: lo que la persona baja. Pide administrador, deja el
//! programa en una carpeta nueva de Archivos de programa (donde nadie sin ese
//! permiso puede tocarlo), lo abre como instalador y borra la carpeta. La
//! ventana y los pasos están en el programa.

#![windows_subsystem = "windows"]

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

static PAQUETE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/paquete.bin"));

enum Fallo {
    Danado,
    Carpeta,
    Arranque,
}

impl Fallo {
    fn texto(&self, es: bool) -> &'static str {
        match (self, es) {
            (Fallo::Danado, true) => "Este instalador está dañado. Vuelve a descargarlo.",
            (Fallo::Danado, false) => "This installer is damaged. Download it again.",
            (Fallo::Carpeta, true) => "No se pudo escribir en Archivos de programa.",
            (Fallo::Carpeta, false) => "Could not write to Program Files.",
            (Fallo::Arranque, true) => "El instalador no pudo arrancar.",
            (Fallo::Arranque, false) => "The installer could not start.",
        }
    }
}

/// Un antivirus puede retener un momento el programa que acaba de cerrarse.
fn borrar(carpeta: &Path) {
    for _ in 0..25 {
        if std::fs::remove_dir_all(carpeta).is_ok() || !carpeta.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// `que` es lo que se le pide al programa que va dentro.
fn instalar(que: &str) -> Result<(), Fallo> {
    let programa = paquete::abrir(PAQUETE).ok_or(Fallo::Danado)?;
    let archivos = paquete::archivos_de_programa().ok_or(Fallo::Carpeta)?;
    let carpeta = archivos.join(format!("RustWaves.instalando-{}", std::process::id()));
    borrar(&carpeta);
    std::fs::create_dir(&carpeta).map_err(|_| Fallo::Carpeta)?;
    let exe = carpeta.join("rustwaves.exe");
    let hecho = std::fs::write(&exe, programa)
        .map_err(|_| Fallo::Carpeta)
        // Desde otra carpeta: la suya se va a borrar.
        .and_then(|()| {
            Command::new(&exe).arg(que).current_dir(&archivos).status().map_err(|_| Fallo::Arranque)
        });
    borrar(&carpeta);
    // Al actualizar, quien abrió este instalador quiere saber cómo fue.
    if que == "--actualizar" && !hecho.as_ref().is_ok_and(|fin| fin.success()) {
        std::process::exit(1);
    }
    hecho.map(|_| ())
}

fn main() {
    // Antes que nada: ninguna DLL de la carpeta de Descargas.
    // SAFETY: es un ajuste de este proceso, sin punteros.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let actualiza = std::env::args().any(|a| a == "--actualizar");
    if let Err(fallo) = instalar(if actualiza { "--actualizar" } else { "--instalar" }) {
        let texto = HSTRING::from(fallo.texto(paquete::en_espanol()));
        // SAFETY: las cadenas viven durante la llamada.
        unsafe { MessageBoxW(None, &texto, w!("RustWaves"), MB_OK | MB_ICONERROR) };
        std::process::exit(1);
    }
}
