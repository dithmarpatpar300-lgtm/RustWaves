//! Lo de fuera de verdad: la sesión con el celular, el hilo de Windows y la
//! captura con la que se mide el baile.

use std::sync::Arc;
use std::time::Duration;

use enlace::control::Control;
use enlace::estado::Mensaje;
use enlace::sesion::Sesion;
use tokio::task::JoinHandle;

use super::baile::Baile;
use super::{Encargo, Fuera, Pedir};
use crate::Mezcla;
use crate::captura::Capturar;

pub struct Salida {
    sesion: Arc<Sesion>,
    mezcla: Arc<Mezcla>,
    capturar: Option<Capturar>,
    caratula: Option<JoinHandle<()>>,
    baile: Option<Baile>,
}

impl Salida {
    pub fn nueva(sesion: Arc<Sesion>, mezcla: Arc<Mezcla>, capturar: Option<Capturar>) -> Salida {
        Salida { sesion, mezcla, capturar, caratula: None, baile: None }
    }
}

impl Fuera for Salida {
    fn enviar(&self, aviso: &Control) {
        // Si no sale, el siguiente aviso lo repite.
        let _ = self.sesion.enviar(Mensaje::Control(aviso.clone()).codificar().into());
    }

    fn caratula(&mut self, numero: u16, imagen: Arc<[u8]>) {
        let sesion = self.sesion.clone();
        self.caratula = Some(tokio::spawn(async move {
            let _ = sesion.enviar_caratula(numero, &imagen).await;
        }));
    }

    fn cortar(&mut self) -> bool {
        self.caratula.take().is_some_and(|tarea| {
            tarea.abort();
            !tarea.is_finished()
        })
    }

    #[cfg(windows)]
    fn abrir(&self, encargo: Encargo, vivo: Arc<()>) -> Pedir {
        super::windows::abrir(encargo, vivo)
    }

    /// En Linux todavía no se sabe: no se anuncia y no hace nada.
    #[cfg(not(windows))]
    fn abrir(&self, _encargo: Encargo, _vivo: Arc<()>) -> Pedir {
        Box::new(|_| ())
    }

    fn bailar(&mut self, vivo: Arc<()>) {
        self.baile = self.capturar.map(|c| Baile::nuevo(self.sesion.clone(), self.mezcla.clone(), c, vivo));
    }

    fn parar_baile(&mut self) {
        self.baile = None;
    }

    fn sin_sonido(&self) -> Duration {
        self.baile.as_ref().map_or(Duration::MAX, Baile::sin_sonido)
    }

    fn oyo(&self) -> bool {
        self.baile.as_ref().is_some_and(Baile::oyo)
    }
}

impl Drop for Salida {
    /// Una sesión que se corta de golpe no deja la carátula viajando.
    fn drop(&mut self) {
        self.cortar();
    }
}
