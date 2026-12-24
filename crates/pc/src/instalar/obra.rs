//! La obra de verdad: cada orden de la ventana corre en su hilo sobre Windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use eframe::egui;

use super::real::{self, Windows};
use super::ventana::{Estado, Obra, Orden};
use super::{CABLE, Cable, Fallo, Hecho, Paso, Sistema, desinstalar, instalar, poner_cable};
use crate::cerrojo;

const WEB: &str = "https://www.vb-cable.com";

pub struct DeVerdad {
    estado: Arc<Mutex<Estado>>,
    cancelar: Arc<AtomicBool>,
    ctx: egui::Context,
    hay_cable: bool,
}

impl DeVerdad {
    pub fn nueva(ctx: egui::Context, inicial: Estado, hay_cable: bool) -> DeVerdad {
        DeVerdad { estado: Arc::new(Mutex::new(inicial)), cancelar: Arc::default(), ctx, hay_cable }
    }

    /// Corre `trabajo` aparte; lo que devuelve es el estado final.
    fn aparte(&self, primero: Estado, trabajo: impl FnOnce(&mut Windows, &Marcha) -> Estado + Send + 'static) {
        self.cancelar.store(false, Ordering::Relaxed);
        *cerrojo(&self.estado) = primero;
        let marcha = Marcha { estado: self.estado.clone(), cancelar: self.cancelar.clone(), ctx: self.ctx.clone() };
        thread::spawn(move || {
            let fin = match Windows::nuevo() {
                Ok(mut windows) => trabajo(&mut windows, &marcha),
                Err(e) => Estado::Fallo(Fallo::Sistema(e)),
            };
            marcha.poner(fin);
        });
    }
}

/// Lo que el hilo de trabajo comparte con la ventana.
struct Marcha {
    estado: Arc<Mutex<Estado>>,
    cancelar: Arc<AtomicBool>,
    ctx: egui::Context,
}

impl Marcha {
    fn poner(&self, estado: Estado) {
        *cerrojo(&self.estado) = estado;
        self.ctx.request_repaint();
    }

    fn avisar(&self, con_cable: bool) -> impl FnMut(Paso, u64) -> bool + '_ {
        move |paso, bytes| {
            self.poner(Estado::Instalando { paso, bytes, con_cable });
            !self.cancelar.load(Ordering::Relaxed)
        }
    }
}

impl Obra for DeVerdad {
    fn hay_cable(&self) -> bool {
        self.hay_cable
    }

    fn estado(&self) -> Estado {
        cerrojo(&self.estado).clone()
    }

    fn ordenar(&self, orden: Orden) {
        match orden {
            Orden::Instalar { cable } => {
                let primero = Estado::Instalando { paso: Paso::Programa, bytes: 0, con_cable: cable };
                self.aparte(primero, move |windows, marcha| {
                    match instalar(windows, cable.then_some(&CABLE), &mut marcha.avisar(cable)) {
                        Ok(hecho) => Estado::Hecho(hecho),
                        Err(fallo) => Estado::Fallo(fallo),
                    }
                });
            }
            Orden::Reintentar => {
                let cortafuegos = !matches!(self.estado(), Estado::Hecho(Hecho { cortafuegos: false, .. }));
                let primero = Estado::Instalando { paso: Paso::Descarga, bytes: 0, con_cable: true };
                self.aparte(primero, move |windows, marcha| {
                    let cable = poner_cable(windows, &CABLE, &mut marcha.avisar(true));
                    let cable = if cable == Cable::YaEstaba { Cable::Instalado } else { cable };
                    Estado::Hecho(Hecho { cable, cortafuegos })
                });
            }
            Orden::Desinstalar { datos } => {
                self.aparte(Estado::Quitando, move |windows, _| Estado::Quitado(desinstalar(windows, datos)));
            }
            Orden::Cancelar => self.cancelar.store(true, Ordering::Relaxed),
            // Si alguno falla, la persona lo ve: no se abre o no se reinicia.
            Orden::Reiniciar => _ = real::reiniciar(),
            Orden::Abrir => {
                if let Ok(windows) = Windows::nuevo() {
                    let _ = real::abrir_sin_permiso(windows.programa().as_os_str());
                }
            }
            Orden::Web => _ = real::abrir_sin_permiso(WEB.as_ref()),
        }
    }
}

/// Lo que se sabe antes de abrir la ventana de instalar.
pub fn hay_cable() -> bool {
    Windows::nuevo().is_ok_and(|w| w.hay_cable())
}
