//! «Idioma y ventana»: lo que solo cambia esta ventana.

use eframe::egui::{Rect, vec2};

use super::Ventana;
use super::ajustes::Ajustes;
use super::hojas::{ANCHO, ARRIBA, MITAD, Mesa};
use super::piezas::raya;
use super::senal::Reaccion;
use super::textos::Idioma;
use crate::plataforma;

/// Lo que mide cada fila de una tarjeta de dos.
const FILA: f32 = 75.5;

impl Ventana {
    pub(super) fn hoja_ventana(&mut self, m: &Mesa) {
        let (t, h, a) = (m.t, m.t.hojas, self.ajustes);
        m.rotulo_de_pc(168.0, h.como_se_ve);

        let caja = m.tarjeta(0.0, ARRIBA, MITAD, 152.0);
        let entre = |caja: Rect| raya(m.ui, caja.min.x + 16.0..=caja.max.x - 16.0, caja.min.y + FILA);
        m.nombre(caja, 38.0, t.idioma);
        let zona = Rect::from_min_size(caja.min + vec2(172.0, 22.0), vec2(184.0, 32.0));
        let elegida = usize::from(a.idioma == Idioma::En);
        if let Some(n) = m.selector("lengua", zona, &["Español", "English"], elegida, true, 0..2) {
            let idioma = if n == 0 { Idioma::Es } else { Idioma::En };
            self.guardar(Ajustes { idioma, ..a });
        }
        entre(caja);
        let fila = caja.translate(vec2(0.0, FILA));
        m.nombre(fila, 30.0, t.inicio);
        m.nota(fila, 16.0, 47.0, 280.0, h.al_entrar);
        if m.interruptor("arranque", fila, 38.0, self.inicio) {
            plataforma::iniciar_con_la_sesion(!self.inicio);
            // Se vuelve a leer: se enseña lo que quedó, no lo que se pidió.
            self.inicio = plataforma::inicia_con_la_sesion();
        }

        let caja = m.tarjeta(MITAD + 8.0, ARRIBA, MITAD, 152.0);
        m.nombre(caja, 30.0, t.luz);
        m.nota(caja, 16.0, 47.0, 280.0, h.luz);
        if m.interruptor("luz", caja, 38.0, a.luz) {
            self.guardar(Ajustes { luz: !a.luz, ..a });
        }
        entre(caja);
        let fila = caja.translate(vec2(0.0, FILA));
        m.nombre(fila, 30.0, t.bordes);
        m.nota(fila, 16.0, 47.0, 280.0, h.bordes);
        if m.interruptor("bordes", fila, 38.0, a.bordes) {
            self.guardar(Ajustes { bordes: !a.bordes, ..a });
        }

        let caja = m.tarjeta(0.0, 356.0, ANCHO, 76.0);
        m.nombre(caja, 30.5, t.reaccion);
        m.nota(caja, 16.0, 46.5, 400.0, h.reaccion);
        let zona = Rect::from_min_size(caja.min + vec2(472.0, 22.0), vec2(264.0, 32.0));
        let ritmos = [Reaccion::Suave, Reaccion::Normal, Reaccion::Viva];
        let elegida = ritmos.iter().position(|&r| r == a.reaccion).unwrap_or(1);
        if let Some(n) = m.selector("ritmo", zona, &[t.suave, t.normal, t.viva], elegida, true, 0..3) {
            self.guardar(Ajustes { reaccion: ritmos[n], ..a });
        }
    }
}
