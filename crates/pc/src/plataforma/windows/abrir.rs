//! Abrir una dirección o una carpeta, sin que la ventana espere, y COM, que hace
//! falta para eso.

use std::ffi::OsString;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::thread;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{FOLDERID_Windows, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

use crate::plataforma::es_direccion;

/// COM en este hilo mientras viva. Lo que se cree con él se suelta antes.
pub struct Com(bool);

impl Com {
    pub fn nuevo() -> Com {
        // SAFETY: sin más argumentos que el modo. Si el hilo ya lo tenía puesto de
        // otra manera falla, sirve igual y no hay nada que devolver.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: cierra el que abrió `nuevo` en este mismo hilo.
            unsafe { CoUninitialize() };
        }
    }
}

/// Un hilo corto para una sola cosa. Si no se pudo crear, no se hace.
pub(super) fn aparte(nombre: &str, que: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new().name(nombre.into()).spawn(que);
}

/// Abre una dirección ya comprobada con lo que la persona use para eso.
pub fn abrir_enlace(direccion: &str) {
    if !es_direccion(direccion) {
        return;
    }
    let direccion = HSTRING::from(direccion);
    aparte("abrir", move || {
        let _com = Com::nuevo();
        // SAFETY: las cadenas viven durante la llamada, que espera a que se abra.
        unsafe { ShellExecuteW(None, w!("open"), &direccion, None, None, SW_SHOWNORMAL) };
    });
}

/// Abre esa carpeta en el Explorador. Solo carpetas: un archivo lo ejecutaría.
pub fn mostrar(carpeta: &Path) {
    let carpeta = carpeta.to_path_buf();
    aparte("mostrar", move || {
        let Some(windows) = paquete::carpeta_conocida(&FOLDERID_Windows) else { return };
        if carpeta.is_absolute() && carpeta.is_dir() {
            // Siempre entre comillas: el Explorador parte la ruta por las comas.
            let mut ruta = OsString::from("\"");
            ruta.push(&carpeta);
            ruta.push("\"");
            let _ = Command::new(windows.join("explorer.exe")).raw_arg(ruta).spawn();
        }
    });
}
