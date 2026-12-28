//! La ventana del menú, puesta en su sitio. `winit` la coloca con la escala del
//! monitor en que nace, que puede no ser el del icono, y la apuntaría en la
//! barra de tareas: aquí se mueve por puntos de la pantalla y se enseña ya
//! pintada, sin destello.

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOW_LONG_PTR_INDEX,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_SYSMENU,
};
use windows::core::BOOL;

use crate::plataforma::poner;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Paso {
    /// Aún no se ha tocado su ventana.
    Nace,
    /// En su sitio y tapada, a falta del primer cuadro.
    Tapada,
    ALaVista,
}

pub struct Marco {
    titulo: Vec<u16>,
    ventana: isize,
    paso: Paso,
}

/// Lo que se busca entre las ventanas del hilo, y la hallada.
struct Busca<'a> {
    titulo: &'a [u16],
    hallada: Option<HWND>,
}

unsafe extern "system" fn mirar(ventana: HWND, busca: LPARAM) -> BOOL {
    // SAFETY: apunta al `Busca` de `hallar`, que espera a que termine.
    let busca = unsafe { &mut *(busca.0 as *mut Busca) };
    let mut titulo = [0u16; 32];
    // SAFETY: escribe como mucho lo que cabe en `titulo`.
    let largo = unsafe { GetWindowTextW(ventana, &mut titulo) }.max(0) as usize;
    if titulo[..largo] == *busca.titulo {
        busca.hallada = Some(ventana);
    }
    busca.hallada.is_none().into()
}

fn hallar(titulo: &[u16]) -> Option<HWND> {
    let mut busca = Busca { titulo, hallada: None };
    // SAFETY: la llamada es síncrona y `busca` sigue vivo mientras dura.
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(mirar), LPARAM((&raw mut busca) as isize));
    }
    busca.hallada
}

/// La ventana de este hilo con ese título.
pub fn con_titulo(titulo: &str) -> Option<isize> {
    hallar(&titulo.encode_utf16().collect::<Vec<_>>()).map(|v| v.0 as isize)
}

/// Tapa o destapa la ventana de este hilo con ese título: tapada, para Windows
/// está a la vista, pero no se ve.
pub fn tapar(titulo: &str, si: bool) {
    if let Some(ventana) = con_titulo(titulo) {
        poner(HWND(ventana as *mut _), DWMWA_CLOAK, si.into());
    }
}

impl Marco {
    pub fn nuevo(titulo: &str) -> Marco {
        Marco { titulo: titulo.encode_utf16().collect(), ventana: 0, paso: Paso::Nace }
    }

    fn suya(&self) -> HWND {
        HWND(self.ventana as *mut _)
    }

    fn estilo(&self, cual: WINDOW_LONG_PTR_INDEX, quita: u32, pone: u32) {
        // SAFETY: es una ventana de este hilo, y se cambian solo esos estilos.
        unsafe {
            let antes = GetWindowLongPtrW(self.suya(), cual);
            let ahora = antes & !(quita as isize) | pone as isize;
            if antes != ahora {
                SetWindowLongPtrW(self.suya(), cual, ahora);
            }
        }
    }

    /// Lleva la ventana a esa caja (izquierda, arriba, ancho, alto). Se llama en
    /// cada cuadro del menú, desde su hilo; `true` cuando ya se ve. Mientras no,
    /// quien llama le pide a `winit` que la enseñe: si no lo hizo él, la esconde
    /// en cuanto le cambia algo.
    pub fn seguir(&mut self, caja: [i32; 4]) -> bool {
        if self.paso == Paso::Nace {
            let Some(ventana) = hallar(&self.titulo) else { return false };
            self.ventana = ventana.0 as isize;
            // Tapada ya cuenta como visible, y se pinta sin esperas.
            poner(ventana, DWMWA_CLOAK, 1);
            poner(ventana, DWMWA_WINDOW_CORNER_PREFERENCE, 2);
        }
        // Ni en la barra de tareas ni con el botón de cerrar de Windows, que se
        // trasluce. `winit` vuelve a poner los suyos al enseñarla.
        self.estilo(GWL_EXSTYLE, WS_EX_APPWINDOW.0, WS_EX_TOOLWINDOW.0);
        self.estilo(GWL_STYLE, WS_SYSMENU.0, 0);
        let [x, y, ancho, alto] = caja;
        let mut esta = RECT::default();
        // SAFETY: es una ventana de este hilo y la salida es propia.
        let leida = unsafe { GetWindowRect(self.suya(), &mut esta) }.is_ok();
        if !leida || [esta.left, esta.top, esta.right - esta.left, esta.bottom - esta.top] != caja {
            // SAFETY: es una ventana de este hilo.
            let _ = unsafe {
                SetWindowPos(self.suya(), None, x, y, ancho, alto, SWP_NOZORDER | SWP_NOACTIVATE)
            };
        }
        match self.paso {
            Paso::Nace => self.paso = Paso::Tapada,
            Paso::Tapada => {
                self.paso = Paso::ALaVista;
                poner(self.suya(), DWMWA_CLOAK, 0);
                // Con el teclado, para cerrarse al perderlo.
                // SAFETY: es una ventana de este hilo.
                let _ = unsafe { SetForegroundWindow(self.suya()) };
            }
            Paso::ALaVista => {}
        }
        self.paso == Paso::ALaVista
    }

    /// Se va al instante; la ventana se destruye en el siguiente cuadro de la app.
    pub fn esconder(&mut self) {
        if self.paso != Paso::Nace {
            poner(self.suya(), DWMWA_CLOAK, 1);
            // SAFETY: es una ventana de este hilo; si ya no está, no hace nada.
            let _ = unsafe { ShowWindow(self.suya(), SW_HIDE) };
        }
    }
}
