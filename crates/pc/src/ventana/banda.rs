//! La onda que va arriba en todo «Ajustes», con «Escucharme»: lo que se mueve
//! abajo se ve y se oye aquí.

use std::time::Instant;

use eframe::egui::{
    Align, Align2, Color32, CornerRadius, Rangef, Rect, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use enlace::estado::{Mic, Modo};
use enlace::identidad::Huella;

use super::hojas::en_linea;
use super::piezas::{self, Icono, TEXTO, letra, negrita, texto, velo};
use super::textos::Textos;
use super::transicion::entre;
use super::voz::{linea, luz_enlace, trazar};
use super::{Momento, Ventana};
use crate::motor::{Orden, PRUEBA, Vista};

const CLARO: Color32 = Color32::from_rgb(0xb0, 0xb0, 0xb0);

/// De quién es la onda y qué se sabe de él.
struct Delante<'a> {
    t: &'a Textos,
    v: &'a Vista,
    momento: Momento,
    elegido: Option<Huella>,
    en_linea: bool,
    /// Lo que se toma por ruido, si esta página lo cambia.
    limite: u8,
}

impl Ventana {
    /// Los segundos que le quedan a «Escucharme».
    fn queda_de_prueba(&mut self, probando: bool) -> Option<u64> {
        if !probando {
            self.prueba_desde = None;
            return None;
        }
        let desde = *self.prueba_desde.get_or_insert_with(Instant::now);
        Some(PRUEBA.saturating_sub(desde.elapsed()).as_secs_f32().ceil().max(1.0) as u64)
    }

    /// La banda del celular elegido, con lo que se toma por ruido en `limite`.
    /// `u`: cuánto lleva del camino desde «Micrófono», de 0 a 1.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn banda_suya(
        &mut self,
        ui: &mut Ui,
        cuerpo: Rect,
        t: &Textos,
        v: &Vista,
        momento: Momento,
        limite: u8,
        u: f32,
    ) {
        let elegido = self.elegido(v);
        let en_linea = en_linea(v, elegido);
        self.banda(ui, cuerpo, &Delante { t, v, momento, elegido, en_linea, limite }, u);
    }

    fn banda(&mut self, ui: &mut Ui, cuerpo: Rect, d: &Delante, u: f32) {
        let casa = Rect::from_min_size(cuerpo.min, vec2(464.0, cuerpo.height()));
        let banda = Rect::from_min_size(cuerpo.min, vec2(cuerpo.width(), 160.0));
        let rect = entre(casa, banda, u);
        let va = |de: f32, a: f32| de + (a - de) * u;
        let (medio, alto, margen) = (rect.min.y + va(233.0, 109.0), va(77.0, 40.0), va(0.0, 24.0));

        let redondo = CornerRadius::same(8);
        ui.painter().rect_filled(rect, redondo, Color32::BLACK);
        if self.ajustes.luz && d.en_linea {
            luz_enlace(ui, rect.shrink(1.0), &self.voz, rect.min.y + rect.height() * 0.48);
        }
        ui.painter().rect_stroke(rect, redondo, Stroke::new(1.0, piezas::FILO), StrokeKind::Inside);
        let (a, b) = (pos2(rect.min.x + margen, medio), pos2(rect.max.x - margen, medio));
        let trazo = Stroke::new(1.0, velo(0.1));
        if d.en_linea {
            linea(ui, a, b, Rangef::new(a.x, b.x), trazo, None, &self.voz.apagado, d.momento.desde());
            if self.voz.apagado.p < 1.0 {
                trazar(ui, a, b, alto, &self.voz, d.momento.desde(), 1.0);
            }
        } else {
            ui.painter().line_segment([a, b], trazo);
        }
        if d.limite > 0 {
            let corre = f32::from(d.limite) / 100.0 * 0.45 * alto;
            for y in [medio - corre, medio + corre] {
                let trazo = Stroke::new(1.0, velo(0.3));
                ui.painter().extend(Shape::dashed_line(&[pos2(a.x, y), pos2(b.x, y)], trazo, 3.0, 6.0));
            }
        }

        // Los textos no viajan: aparecen al llegar.
        let mut ui = ui.new_child(UiBuilder::new().max_rect(banda));
        ui.multiply_opacity((u * 3.0 - 2.0).clamp(0.0, 1.0));
        self.sobre_la_banda(&ui, banda, d);
    }

    fn sobre_la_banda(&mut self, ui: &Ui, banda: Rect, d: &Delante) {
        let (t, h) = (d.t, d.t.hojas);
        let x = banda.min.x + 16.0;
        texto(ui, pos2(x, banda.min.y + 26.0), Align2::LEFT_CENTER, t.suena_asi, negrita(18.0), TEXTO);
        let activo = d.en_linea && d.momento.manda();
        let queda = self.queda_de_prueba(d.momento == Momento::Prueba);
        let pista = match d.elegido {
            None => t.sin_cel.to_string(),
            Some(h) if !d.en_linea || d.v.mic != Mic::Encendido => {
                let que = if d.en_linea { t.probar } else { t.no_esta };
                format!("{}{}{} {que}", t.de_quien.0, d.v.nombre_de(&h), t.de_quien.1)
            }
            Some(_) if queda.is_some() => h.te_oyes.into(),
            Some(_) if d.limite > 0 => h.rayas.into(),
            Some(_) if !d.v.cable => h.sin_cable.into(),
            Some(_) => t.habla.into(),
        };
        let que = queda.map_or_else(|| t.escucharme.to_string(), |s| format!("{} · {s} s", h.parar));
        let ancho = piezas::ancho_de(ui, &que, letra(13.0)) + 62.0;
        let pastilla = Rect::from_min_size(pos2(banda.max.x - 16.0 - ancho, banda.min.y + 13.5), vec2(ancho, 32.0));
        // Con una fuente ancha, lo de la derecha empieza antes.
        let cabe = (pastilla.min.x - 252.0 - x).min(340.0);
        let galera = piezas::recortado(ui, &pista, letra(12.5), CLARO, cabe);
        ui.painter().galley(pos2(x, banda.min.y + 48.0 - galera.size().y / 2.0), galera, CLARO);
        let (tocado, encima) = if activo { piezas::zona(ui, "escucharme", pastilla) } else { (false, false) };
        let apagado = if activo { 1.0 } else { 0.4 };
        let (fondo, color) = if queda.is_some() {
            (Color32::from_rgb(0xf2, 0xf2, 0xf2), Color32::BLACK)
        } else {
            (velo(if encima { 0.1 } else { 0.05 * apagado }), piezas::con_alfa(TEXTO, apagado))
        };
        let borde = Stroke::new(1.0, velo(0.1 * apagado));
        ui.painter().rect(pastilla, CornerRadius::same(16), fondo, borde, StrokeKind::Inside);
        piezas::icono(ui, Icono::Altavoz, pastilla.left_center() + vec2(26.0, 0.0), 16.0, color);
        texto(ui, pastilla.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, &que, letra(13.0), color);
        piezas::aro(ui, "escucharme", pastilla, 16);
        if activo {
            let en = pos2(pastilla.min.x - 12.0, banda.min.y + 14.5);
            piezas::lineas(ui, en, 236.0, h.aviso, (letra(12.0), 16.0), CLARO, Align::Max);
        }
        if tocado {
            self.fuente.ordenar(Orden::Modo(if queda.is_some() { Modo::Vivo } else { Modo::Prueba }));
        }
    }
}
