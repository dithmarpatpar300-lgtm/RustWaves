//! «Efectos de voz» y «Conexión».

use std::f32::consts::PI;

use eframe::egui::{Align, Align2, Color32, Rect, Shape, Stroke, vec2};
use enlace::voz::{CALIDAD, Calidad, EFECTO, Efecto, RESPUESTA, Respuesta, Voz as AjustesVoz};

use super::hojas::{ARRIBA, Cambio, MITAD, Mesa};
use super::piezas::{self, BUENA, NADA, SUAVE, TEXTO, letra, negrita, recortado, texto};

/// La forma de una voz con cada efecto, en `x` de 0 a 1.
fn forma(efecto: Efecto, x: f32) -> f32 {
    let borde = (PI * x).sin();
    match efecto {
        Efecto::Ninguno => (18.8 * x).sin() * borde,
        Efecto::Radio => ((30.08 * x).sin() * 5.0).tanh() * 0.55 * (2.0 * borde).min(1.0),
        Efecto::Grave => (9.4 * x).sin() * borde,
        Efecto::Aguda => (37.6 * x).sin() * borde * 0.85,
        Efecto::Eco => {
            let u = (3.0 * x).fract();
            (4.0 * PI * u).sin() * (PI * u).sin() * [1.0, 0.5, 0.22][((3.0 * x) as usize).min(2)]
        }
    }
}

impl Mesa<'_> {
    pub(super) fn efectos(&self) -> Cambio {
        let h = self.t.hojas;
        let mut cambio = None;
        self.rotulo_de_voz(h.elige_efecto);
        for (i, (efecto, que)) in Efecto::TODOS.into_iter().zip(h.efectos).enumerate() {
            let caja = self.en(152.0 * i as f32, ARRIBA, 144.0, 236.0);
            let elegido = self.voz.efecto == efecto;
            if self.opcion(&format!("efecto{i}"), caja, que, elegido, 151.0) {
                cambio = Some((AjustesVoz { efecto, ..self.voz }, EFECTO));
            }
            let color = if elegido { TEXTO } else { Color32::from_rgb(0x6e, 0x6e, 0x6e) };
            let puntos = (0..=112u8).map(|x| {
                caja.min + vec2(16.0 + f32::from(x), 74.0 - 17.0 * forma(efecto, f32::from(x) / 112.0))
            });
            self.ui.painter().add(Shape::line(puntos.collect(), Stroke::new(1.8, color)));
        }
        cambio
    }

    pub(super) fn conexion(&self) -> Cambio {
        let (h, voz) = (self.t.hojas, self.voz);
        let mut cambio = None;
        self.rotulo_de_voz(h.retraso);
        if let Some(n) = self.tres("respuesta", h.respuestas, voz.respuesta as usize) {
            cambio = Some((AjustesVoz { respuesta: Respuesta::TODAS[n], ..voz }, RESPUESTA));
        }
        let caja = self.tarjeta(0.0, 318.0, MITAD, 114.0);
        self.nombre(caja, 25.5, h.calidad);
        let zona = Rect::from_min_size(caja.min + vec2(16.0, 38.0), vec2(MITAD - 32.0, 30.0));
        let calidad = voz.calidad as usize;
        if let Some(n) = self.selector("calidad", zona, &h.calidades.map(|c| c.0), calidad, true, 0..3) {
            cambio = Some((AjustesVoz { calidad: Calidad::TODAS[n], ..voz }, CALIDAD));
        }
        self.nota(caja, 16.0, 83.0, MITAD - 32.0, h.calidades[calidad].1);

        // De qué celular se habla, y cómo está.
        let caja = self.tarjeta(MITAD + 8.0, 318.0, MITAD, 114.0);
        piezas::punto(self.ui, caja.min + vec2(25.5, 24.5), if self.en_linea { BUENA } else { NADA });
        let nombre = self.elegido.map_or_else(String::new, |e| self.v.nombre_de(&e).to_string());
        let galera = recortado(self.ui, &nombre, negrita(13.5), TEXTO, 200.0);
        let en = caja.min + vec2(40.0, 25.5);
        let (ancho, alto) = (galera.size().x, galera.size().y);
        self.ui.painter().galley(en - vec2(0.0, alto / 2.0), galera, TEXTO);
        let como = if self.en_linea { h.conectado } else { self.t.sin_conexion };
        texto(self.ui, en + vec2(ancho + 10.0, 0.0), Align2::LEFT_CENTER, como, letra(13.5), SUAVE);
        let fuente = (letra(12.5), 17.0);
        let en = caja.min + vec2(16.0, 42.0);
        piezas::lineas(self.ui, en, MITAD - 32.0, self.t.solo_celular, fuente, SUAVE, Align::Min);
        cambio
    }
}
