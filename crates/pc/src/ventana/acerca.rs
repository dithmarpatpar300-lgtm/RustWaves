//! «Acerca de RustWaves»: qué es, quién lo hizo y, al lado, sus versiones.

use eframe::egui::{Align2, Color32, Rangef, Rect, Stroke, Ui, pos2};

use super::actualizar::WEB;
use super::configurar::{derecha, izquierda};
use super::guia::abrir_web;
use super::piezas::{self, SUAVE, TEXTO, VOZ, con_alfa, letra, negrita, raya, texto};
use super::textos::Textos;
use super::voz::{haz_de, tono};
use super::{Momento, Ventana};
use crate::motor::Vista;

const AUTOR: &str = "Dithmar Pat Par";
/// A qué altura va el signo, y su medio ancho.
const EJE: f32 = 100.0;
const SIGNO: f32 = 38.0;

impl Ventana {
    pub(super) fn acerca(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let izq = izquierda(ui, cuerpo);
        self.voz_del_signo(ui, izq, momento);
        let x = izq.center().x;
        let linea = |y: f32, que: &str, fuente, color| {
            texto(ui, pos2(x, izq.min.y + y), Align2::CENTER_CENTER, que, fuente, color);
        };
        piezas::hilo_min(ui, pos2(x, izq.min.y + EJE), 80.0, VOZ);
        linea(168.0, "RustWaves", negrita(24.0), TEXTO);
        linea(199.0, &format!("{} {}", t.version, env!("CARGO_PKG_VERSION")), letra(13.0), SUAVE);
        linea(219.0, t.libre, letra(13.0), SUAVE);
        raya(ui, x - 100.0..=x + 100.0, izq.min.y + 256.0);
        linea(287.0, t.hecho_por, letra(13.0), SUAVE);
        linea(309.0, AUTOR, negrita(17.0), TEXTO);
        let web = WEB.trim_start_matches("https://");
        if piezas::enlace(ui, "web", pos2(x, izq.min.y + 334.0), Align2::CENTER_CENTER, web) {
            abrir_web(WEB);
        }
        self.versiones(ui, derecha(cuerpo), t, v);
    }

    /// La voz entra por un lado del signo y sale por el otro.
    fn voz_del_signo(&self, ui: &Ui, izq: Rect, momento: Momento) {
        let (y, desde, apagado) = (izq.min.y + EJE, momento.desde(), self.voz.apagado);
        let todo = Rangef::new(izq.min.x + 24.0, izq.max.x - 24.0);
        let medio = izq.center().x;
        for (x0, x1) in [(todo.min, medio - SIGNO), (medio + SIGNO, todo.max)] {
            let u = |x: f32| (x - todo.min) / todo.span();
            let (de, hasta) = (u(x0), u(x1));
            for (g0, g1) in apagado.gris(desde) {
                let (a, b) = (x0.max(todo.min + g0 * todo.span()), x1.min(todo.min + g1 * todo.span()));
                if b > a {
                    let gris = Stroke::new(1.5, Color32::from_rgb(0x2e, 0x2e, 0x2e));
                    ui.painter().line_segment([pos2(a, y), pos2(b, y)], gris);
                }
            }
            if apagado.p < 1.0 {
                // Cada lado lleva el degradado entero.
                let color = move |u: f32| con_alfa(tono((u - de) / (hasta - de)), apagado.en_punto(u, desde));
                let cuanto = |u: f32| apagado.en_punto(u, desde);
                haz_de(ui, pos2(x0, y), pos2(x1, y), 34.0, &self.voz.estela, (de, hasta), cuanto, color);
            }
        }
    }
}
