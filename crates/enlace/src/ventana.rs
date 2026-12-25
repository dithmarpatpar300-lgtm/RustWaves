//! Cuánto sonido puede ir de camino sin que la otra parte lo confirme.
//!
//! El control de fábrica (Cubic) está hecho para archivos: tras un corte del
//! wifi espera una confirmación antes de mandar más, y el sonido sigue callado
//! varios segundos con la red ya buena.

use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};

use quinn::congestion::{Controller, ControllerFactory};

/// Con la red andando. Voz y música suman unos 40 KB por segundo: caben 300 ms
/// de ida y vuelta. Más grande, en un wifi lento la música atrasaría la voz.
const NORMAL: u64 = 16 * 1024;
/// Con la red callada se sigue mandando, así lo primero que pase ya es sonido
/// nuevo. Cubre los 10 s que tarda en darse por perdida la conexión.
const ANCHA: u64 = 512 * 1024;
/// Sin confirmaciones durante este tiempo, la red está callada.
const CALLADA: Duration = Duration::from_millis(200);

/// Guarda la hora de la última confirmación.
#[derive(Clone)]
struct Ventana(Instant);

impl Ventana {
    fn bytes(&self, ahora: Instant) -> u64 {
        if ahora.saturating_duration_since(self.0) > CALLADA { ANCHA } else { NORMAL }
    }
}

impl Controller for Ventana {
    fn on_end_acks(&mut self, ahora: Instant, _: u64, _: bool, _: Option<u64>) {
        self.0 = ahora;
    }

    // El ritmo lo pone el sonido: mandar menos por una pérdida solo lo cortaría.
    fn on_congestion_event(&mut self, _: Instant, _: Instant, _: bool, _: u64) {}

    fn on_mtu_update(&mut self, _: u16) {}

    /// Mira el reloj aquí y no al mandar: con la ventana llena no se manda
    /// nada, y nunca se abriría.
    fn window(&self) -> u64 {
        self.bytes(Instant::now())
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(self.clone())
    }

    fn initial_window(&self) -> u64 {
        NORMAL
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

pub(crate) struct Ventanas;

impl ControllerFactory for Ventanas {
    fn build(self: Arc<Self>, ahora: Instant, _: u16) -> Box<dyn Controller> {
        Box::new(Ventana(ahora))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_abre_con_la_red_callada_y_una_confirmacion_la_cierra() {
        let inicio = Instant::now();
        let ms = |n| inicio + Duration::from_millis(n);
        let mut v = Ventana(inicio);
        assert_eq!(v.bytes(ms(200)), NORMAL);
        assert_eq!(v.bytes(ms(201)), ANCHA);
        // Abierta siempre, en un wifi lento la música taparía la voz.
        v.on_end_acks(ms(210), 0, false, Some(2));
        assert_eq!(v.bytes(ms(410)), NORMAL);
        assert_eq!(v.bytes(ms(411)), ANCHA);
    }
}
