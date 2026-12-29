//! «Archivos y fotos»: el selector de Windows.

use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FileOpenDialog,
    IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::Result;

use super::abrir::{Com, aparte};

/// Deja elegir varios archivos y llama a `listo` con ellos, desde otro hilo;
/// vacío si la persona cerró sin elegir. `duena` es la ventana que queda detrás.
pub fn elegir(duena: Option<isize>, listo: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    aparte("selector", move || {
        let elegidos = {
            let _com = Com::nuevo();
            preguntar(duena).unwrap_or_default()
        };
        listo(elegidos);
    });
}

fn preguntar(duena: Option<isize>) -> Result<Vec<PathBuf>> {
    // SAFETY: clase de Windows, en un hilo con COM. Cada ruta la reserva Windows y
    // se libera tras copiarla. Si la ventana ya no existe, `Show` falla.
    unsafe {
        let selector: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let como = selector.GetOptions()?;
        selector.SetOptions(
            como | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT,
        )?;
        selector.Show(duena.map(|v| HWND(v as *mut _)))?;
        let elegidos = selector.GetResults()?;
        let mut rutas = Vec::new();
        for i in 0..elegidos.GetCount()? {
            let ruta = elegidos.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            // Tal cual: un nombre puede llevar letras que no son texto válido.
            rutas.push(std::os::windows::ffi::OsStringExt::from_wide(ruta.as_wide()));
            CoTaskMemFree(Some(ruta.0.cast_const().cast()));
        }
        Ok(rutas.into_iter().map(|r: std::ffi::OsString| r.into()).collect())
    }
}
