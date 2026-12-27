//! La parte grande y negra: la voz, o la señal con sus cifras.

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::estado::Modo;

use super::piezas::{self, Icono, Opcion, SUAVE, TEXTO, letra, negrita, texto, velo, VOZ};
use super::senal::{Reaccion, db};
use super::textos::Textos;
use super::voz::{espectro, hilos, luz, muestras};
use super::{Momento, Pestana, Ventana};
use crate::motor::Orden;

impl Ventana {
    pub(super) fn escena(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, momento: Momento, pista: &str) {
        ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::BLACK);
        if self.ajustes.luz {
            let parte = if self.pestana == Pestana::Voz { 1.0 } else { 0.45 };
            luz(ui, rect.shrink(1.0), &self.voz, parte);
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, piezas::FILO), StrokeKind::Inside);
        // «Parlante» tiene la suya en `parlante.rs`.
        if self.pestana == Pestana::Senal {
            self.cara_senal(ui, rect, t, momento);
        } else {
            self.cara_voz(ui, rect, t, momento, pista);
        }
    }

    fn cara_voz(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, momento: Momento, pista: &str) {
        let x = rect.center().x;
        texto(ui, pos2(x, rect.min.y + 34.0), Align2::CENTER_CENTER, momento.titulo(t), negrita(20.0), TEXTO);
        self.ruta(ui, pos2(x, rect.min.y + 68.0), momento);

        let onda = Rect::from_center_size(pos2(x, rect.min.y + 214.0), vec2(rect.width() - 2.0, 170.0));
        let cortada =
            matches!(momento, Momento::Perdida | Momento::Mudada | Momento::SinRed | Momento::SinEscucha);
        hilos(ui, onda, &self.voz, momento.desde(), cortada);

        let zona = Rect::from_center_size(pos2(x, rect.max.y - 62.0), vec2(336.0, 40.0));
        let opciones = [
            Opcion { texto: t.vivo, icono: Some(Icono::Microfono) },
            Opcion { texto: t.silencio, icono: Some(Icono::MicrofonoMudo) },
            Opcion { texto: t.prueba, icono: Some(Icono::Audifonos) },
        ];
        let modos = [Modo::Vivo, Modo::Silenciado, Modo::Prueba];
        let elegida = self.fuente.mezcla().modo() as usize;
        if let Some(n) = piezas::selector(ui, "modo", zona, &opciones, Some(elegida), momento.manda()) {
            self.fuente.ordenar(Orden::Modo(modos[n]));
        }
        // Con una letra muy ancha, en dos renglones bajo los modos.
        let ancho = rect.width() - 16.0;
        if piezas::galera(ui, pista, letra(13.0), SUAVE).size().x > ancho {
            piezas::equilibrado(ui, pos2(x, rect.max.y - 40.0), ancho, pista, (letra(13.0), 17.0), SUAVE);
        } else {
            texto(ui, pos2(x, rect.max.y - 25.0), Align2::CENTER_CENTER, pista, letra(13.0), SUAVE);
        }
    }

    /// Celular, PC y aplicaciones, con los puntos que corren cuando llega voz.
    fn ruta(&self, ui: &Ui, centro: eframe::egui::Pos2, momento: Momento) {
        let vivo = momento.vivo();
        let color = if vivo { TEXTO } else { SUAVE };
        let fase = self.voz.cuadro as f32 / 36.0;
        for (i, que) in [Icono::Celular, Icono::Pantalla, Icono::Mensaje].into_iter().enumerate() {
            let x = centro.x + (i as f32 - 1.0) * 60.0;
            piezas::icono(ui, que, pos2(x, centro.y), 18.0, color);
            if i == 2 {
                continue;
            }
            for punto in 0..3 {
                // Se encienden al paso de la señal que llega.
                let paso = 0.2 + i as f32 * 0.4 + punto as f32 * 0.1;
                let tono = if vivo && self.voz.apagado.llegada().is_none_or(|(x, _)| x >= paso) {
                    let onda = (fase - punto as f32 * 0.125).rem_euclid(1.0);
                    let brillo = 0.25 + 0.75 * (1.0 - (onda - 0.4).abs() / 0.4).max(0.0);
                    piezas::con_alfa(VOZ, brillo)
                } else {
                    Color32::from_rgb(0x3a, 0x3a, 0x3a)
                };
                ui.painter().circle_filled(pos2(x + 22.0 + punto as f32 * 8.0, centro.y), 2.0, tono);
            }
        }
    }

    fn cara_senal(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, momento: Momento) {
        let dentro = Rect::from_min_max(rect.min + vec2(16.0, 14.0), rect.max - vec2(16.0, 12.0));
        let x = dentro.x_range();
        let cabeza = |ui: &Ui, y: f32, que: &str| {
            texto(ui, pos2(x.min, y + 14.0), Align2::LEFT_CENTER, que, negrita(13.0), TEXTO);
        };

        let zoom = Rect::from_min_size(pos2(x.max - 180.0, dentro.min.y + 1.0), vec2(180.0, 26.0));
        let tiempos = [1, 10, 100];
        let opciones = ["1 ms", "10 ms", "100 ms"].map(|texto| Opcion { texto, icono: None });
        let elegida = tiempos.iter().position(|&ms| ms == self.zoom).unwrap_or(1);
        if let Some(n) = piezas::selector(ui, "zoom", zoom, &opciones, Some(elegida), true) {
            self.zoom = tiempos[n];
        }
        let lienzo = Rect::from_min_size(pos2(x.min, dentro.min.y + 34.0), vec2(dentro.width(), 132.0));
        let cuantas = muestras(ui, lienzo, &self.onda, self.frecuencia, self.zoom, &self.voz);
        cabeza(ui, dentro.min.y, &format!("{} {cuantas}", t.muestras));

        cabeza(ui, lienzo.max.y, t.frecuencias);
        let bandas = Rect::from_min_size(pos2(x.min, lienzo.max.y + 32.0), vec2(dentro.width(), 100.0));
        espectro(ui, bandas, &self.voz);

        let m = self.voz.medida;
        let cifra = |v: f32, signo: bool| {
            if !momento.vivo() {
                "—".to_string()
            } else if signo {
                format!("{v:+.0} dB")
            } else {
                format!("{v:.0} dB")
            }
        };
        let cifras = [(t.nivel, cifra(db(m.nivel), false)), (t.pico, cifra(db(m.pico), false)), (t.cambio, cifra(m.cambio, true))];
        let ancho = (dentro.width() - 16.0) / 3.0;
        for (i, (nombre, valor)) in cifras.iter().enumerate() {
            let caja = Rect::from_min_size(pos2(x.min + i as f32 * (ancho + 8.0), bandas.max.y + 10.0), vec2(ancho, 48.0));
            ui.painter().rect(caja, CornerRadius::same(8), Color32::from_black_alpha(100), Stroke::new(1.0, velo(0.09)), StrokeKind::Inside);
            texto(ui, caja.min + vec2(10.0, 4.0), Align2::LEFT_TOP, nombre, letra(11.5), SUAVE);
            texto(ui, pos2(caja.min.x + 10.0, caja.max.y - 3.0), Align2::LEFT_BOTTOM, valor, piezas::cifra(18.0), TEXTO);
        }

        let pie = dentro.max.y - 13.0;
        texto(ui, pos2(x.min, pie - 7.0), Align2::LEFT_CENTER, t.formato.0, letra(11.5), SUAVE);
        texto(ui, pos2(x.min, pie + 7.0), Align2::LEFT_CENTER, t.formato.1, letra(11.5), SUAVE);
        let zona = Rect::from_min_size(pos2(x.max - 204.0, pie - 13.0), vec2(204.0, 26.0));
        let ritmos = [Reaccion::Suave, Reaccion::Normal, Reaccion::Viva];
        let opciones = [t.suave, t.normal, t.viva].map(|texto| Opcion { texto, icono: None });
        let elegida = ritmos.iter().position(|&r| r == self.ajustes.reaccion).unwrap_or(1);
        if let Some(n) = piezas::selector(ui, "reaccion", zona, &opciones, Some(elegida), true) {
            self.guardar(super::Ajustes { reaccion: ritmos[n], ..self.ajustes });
        }
    }
}
