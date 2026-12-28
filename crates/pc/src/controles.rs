//! Los controles de música de Windows, para la del celular: aquí se ponen y de
//! aquí llegan sus botones y las teclas de música del teclado. A qué programa le
//! tocan las teclas lo reparte Windows. Qué enseñar lo decide la ventana.
//!
//! Van en un hilo suyo: quien contesta es otro proceso, y si tarda no puede
//! parar el dibujo.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton as Boton, SystemMediaTransportControlsButtonPressedEventArgs as Pulsado,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref, Result as Hecho, factory};

use crate::manejada::Toque;
use crate::ventana::{Controles, Puestos};

/// Los de una ventana de este programa.
pub struct DeWindows {
    pide: Sender<Option<Puestos>>,
    toques: Receiver<Toque>,
}

impl DeWindows {
    /// No se ve nada hasta que se pongan. `despertar` se llama desde otro hilo
    /// cuando hay un toque que atender.
    pub fn nuevos(ventana: isize, despertar: impl Fn() + Send + Sync + 'static) -> DeWindows {
        let (pide, llegan) = mpsc::channel();
        let (a, toques) = mpsc::channel();
        let pulsado = move |boton| {
            if let Some(toque) = toque_de(boton) {
                let _ = a.send(toque);
                despertar();
            }
        };
        // Sin hilo no hay controles, y lo demás sigue igual.
        let _ = thread::Builder::new().name("controles".into()).spawn(move || correr(ventana, &llegan, pulsado));
        DeWindows { pide, toques }
    }
}

impl Controles for DeWindows {
    fn poner(&self, que: Option<Puestos>) {
        let _ = self.pide.send(que);
    }

    fn toque(&self) -> Option<Toque> {
        self.toques.try_recv().ok()
    }
}

fn toque_de(boton: Boton) -> Option<Toque> {
    match boton {
        Boton::Play => Some(Toque::Seguir),
        Boton::Pause => Some(Toque::Pausar),
        Boton::Previous => Some(Toque::Anterior),
        Boton::Next => Some(Toque::Siguiente),
        _ => None,
    }
}

fn correr(ventana: isize, llegan: &Receiver<Option<Puestos>>, pulsado: impl Fn(Boton) + Send + Sync + 'static) {
    // SAFETY: COM se abre en este hilo, que no tiene ventanas.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut asa: Option<Asa> = None;
    let mut pulsado = Some(pulsado);
    while let Ok(que) = llegan.recv() {
        // Si se juntaron varios cambios, vale el último.
        let que = llegan.try_iter().last().unwrap_or(que);
        // Se piden una sola vez, y solo si hay algo que enseñar.
        if que.is_some()
            && let Some(pulsado) = pulsado.take()
        {
            asa = Asa::nueva(HWND(ventana as *mut _), pulsado).ok();
        }
        if let Some(asa) = &asa {
            let _ = que.map_or_else(|| asa.quitar(), |que| asa.poner(&que));
        }
    }
}

/// Los controles ya pedidos a Windows. Al soltarla se quitan.
struct Asa {
    suyos: SystemMediaTransportControls,
    aviso: i64,
}

impl Asa {
    fn nueva(ventana: HWND, pulsado: impl Fn(Boton) + Send + 'static) -> Hecho<Asa> {
        let de_ventana = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        // SAFETY: es una ventana de este programa; si ya no está, contesta con un error.
        let suyos: SystemMediaTransportControls = unsafe { de_ventana.GetForWindow(ventana) }?;
        let aviso = suyos.ButtonPressed(&TypedEventHandler::new(move |_, que: Ref<Pulsado>| {
            if let Some(que) = que.as_ref() {
                pulsado(que.Button()?);
            }
            Ok(())
        }))?;
        Ok(Asa { suyos, aviso })
    }

    /// Se activan al final: así nunca salen vacíos.
    fn poner(&self, que: &Puestos) -> Hecho<()> {
        let (suyos, m) = (&self.suyos, que.mandos);
        let ficha = suyos.DisplayUpdater()?;
        ficha.SetType(MediaPlaybackType::Music)?;
        let datos = ficha.MusicProperties()?;
        datos.SetTitle(&HSTRING::from(&que.titulo))?;
        datos.SetArtist(&HSTRING::from(&que.artista))?;
        ficha.Update()?;
        suyos.SetIsPlayEnabled(m.pausa)?;
        suyos.SetIsPauseEnabled(m.pausa)?;
        suyos.SetIsPreviousEnabled(m.anterior)?;
        suyos.SetIsNextEnabled(m.siguiente)?;
        suyos.SetPlaybackStatus(if m.suena { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })?;
        suyos.SetIsEnabled(true)
    }

    fn quitar(&self) -> Hecho<()> {
        self.suyos.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
        self.suyos.SetIsEnabled(false)?;
        let ficha = self.suyos.DisplayUpdater()?;
        ficha.ClearAll()?;
        ficha.Update()
    }
}

impl Drop for Asa {
    fn drop(&mut self) {
        let _ = self.quitar();
        let _ = self.suyos.RemoveButtonPressed(self.aviso);
    }
}

/// Si ese programa con música es RustWaves: lo que enseña es del celular, y no de
/// la PC. Se mira cómo lo identifica Windows, que a un programa sin nombre propio
/// lo llama por su archivo, solo o con su carpeta. `este`: cómo se llama el
/// archivo de este, por si alguien le cambió el nombre a la portable.
pub fn es_rustwaves(id: &str, este: &str) -> bool {
    let archivo = id.rsplit(['\\', '/']).next().unwrap_or(id);
    ["rustwaves.exe", este].iter().any(|suyo| archivo.eq_ignore_ascii_case(suyo))
}

/// Cómo se llama el archivo de este programa.
pub fn este_archivo() -> String {
    let ruta = std::env::current_exe().unwrap_or_default();
    ruta.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

#[cfg(test)]
mod pruebas;
