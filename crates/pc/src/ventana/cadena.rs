//! La cadena de «Cómo configurarlo»: los eslabones y el sonido de verdad
//! pasando por ellos.

use eframe::egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::guia::Estado;
use super::parlante::SONIDO;
use super::pasos::{Cadena, Hilo};
use super::piezas::{self, BUENA, MEDIA, SUAVE, TEXTO, con_alfa, letra, negrita, recortado, texto};
use super::senal::{Desde, Sonido, Voz};
use super::voz::{haz_de, tono};
use crate::plataforma::animaciones;

/// Media caja de un eslabón, y a qué altura van.
const MEDIA_CAJA: f32 = 28.0;
const EJE: f32 = 108.0;

/// Dónde va el centro de cada eslabón.
fn centros(cuantos: usize) -> &'static [f32] {
    if cuantos == 4 { &[72.0, 179.0, 285.0, 392.0] } else { &[88.0, 232.0, 376.0] }
}

/// Lo que se oye en `u` del camino: si se pierde, cada vez menos.
fn queda(hilo: Hilo, u: f32) -> f32 {
    if hilo.se_pierde { 1.0 - 0.75 * u } else { 1.0 }
}

/// La línea de lo que espera, de orilla a orilla de cada tramo: seguida si el
/// camino está, a trazos si falta algo.
fn camino(ui: &Ui, xs: &[f32], rotos: &[bool], y: impl Fn(usize) -> f32, (de, hasta): (f32, f32)) {
    for (i, roto) in rotos.iter().enumerate() {
        let (a, b) = (de.max(xs[i] + MEDIA_CAJA), hasta.min(xs[i + 1] - MEDIA_CAJA));
        if b <= a {
            continue;
        }
        let puntos = [pos2(a, y(i)), pos2(b, y(i))];
        if *roto {
            let trazo = Stroke::new(1.5, Color32::from_rgb(0x4a, 0x4a, 0x4a));
            ui.painter().extend(Shape::dashed_line(&puntos, trazo, 4.0, 6.0));
        } else {
            ui.painter().line_segment(puntos, Stroke::new(1.5, Color32::from_rgb(0x3a, 0x3a, 0x3a)));
        }
    }
}

/// El sonido, un solo hilo que pasa por detrás de los eslabones.
fn sonido(ui: &Ui, caja: Rect, xs: &[f32], cadena: &Cadena, voz: &Voz, otro: &Sonido, desde: Desde) {
    let alto = if cadena.hilos.len() > 1 { 13.0 } else { 26.0 };
    for hilo in &cadena.hilos {
        // Dos carriles solo donde van los dos; hacia los oídos, va al centro.
        let y = |tramo: usize| caja.min.y + EJE + if tramo > 0 { hilo.carril } else { 0.0 };
        let (x0, x1) = (xs[hilo.de], xs[hilo.a]);
        let u_de = |x: f32| (x - x0) / (x1 - x0);
        // El sonido cortado se va limpiando; la voz que no puede pasar, no.
        let (estela, apagado, desde) =
            if hilo.voz { (&voz.estela, voz.apagado, desde) } else { (&otro.estela, otro.apagado, otro.desde) };
        let sin_onda = if hilo.voz { !hilo.puede } else { apagado.p >= 1.0 };
        let grises = if hilo.voz && !hilo.puede { [(0.0, 1.0), (0.0, 0.0)] } else { apagado.gris(desde) };
        for (de, hasta) in grises.into_iter().filter(|(de, hasta)| hasta > de) {
            let (a, b) = (x0 + (x1 - x0) * de, x0 + (x1 - x0) * hasta);
            camino(ui, xs, &cadena.rotos, y, (a.min(b), a.max(b)));
        }
        // Lo que queda más allá del hilo también se ve.
        if hilo.a > hilo.de && hilo.a + 1 < xs.len() {
            camino(ui, xs, &cadena.rotos, y, (x1, xs[xs.len() - 1]));
        }
        if sin_onda {
            continue;
        }
        let (menor, mayor) = (hilo.de.min(hilo.a), hilo.de.max(hilo.a));
        // Con carriles distintos va en dos trozos; el cambio lo tapa el eslabón.
        let cortes = if hilo.carril != 0.0 && menor == 0 { vec![(0, 1), (1, mayor)] } else { vec![(menor, mayor)] };
        for (i, j) in cortes {
            let (i, j) = if hilo.a > hilo.de { (i, j) } else { (j, i) };
            let en = |n: usize| pos2(xs[n], y(i.min(j)));
            let parte = (u_de(xs[i]), u_de(xs[j]));
            let h = *hilo;
            let color = move |u: f32| {
                con_alfa(if h.voz { tono(u) } else { SONIDO }, apagado.en_punto(u, desde) * queda(h, u))
            };
            haz_de(ui, en(i), en(j), alto, estela, parte, |u| apagado.en_punto(u, desde), color);
        }
    }
}

/// Los eslabones de `cadena` en lo alto de `caja`, con el del paso `aqui`
/// marcado.
pub(super) fn dibujar(
    ui: &Ui,
    caja: Rect,
    cadena: &Cadena,
    aqui: usize,
    por_wifi: &str,
    (voz, otro, desde): (&Voz, &Sonido, Desde),
) {
    let quietos = centros(cadena.nodos.len());
    let dura = if animaciones() { 0.24 } else { 0.0 };
    let xs: Vec<f32> = cadena
        .nodos
        .iter()
        .zip(quietos)
        .map(|(nodo, x)| caja.min.x + ui.ctx().animate_value_with_time(Id::unique(("eslabon", nodo.nombre)), *x, dura))
        .collect();
    sonido(ui, caja, &xs, cadena, voz, otro, desde);

    let wifi = pos2((xs[cadena.wifi] + xs[cadena.wifi + 1]) / 2.0, caja.min.y + 64.0);
    texto(ui, wifi, Align2::CENTER_CENTER, por_wifi, letra(11.0), SUAVE);
    for (i, (nodo, x)) in cadena.nodos.iter().zip(&xs).enumerate() {
        eslabon(ui, pos2(*x, caja.min.y + EJE), nodo, i == aqui);
    }
}

fn eslabon(ui: &Ui, centro: Pos2, nodo: &super::pasos::Nodo, aqui: bool) {
    let caja = Rect::from_center_size(centro, vec2(MEDIA_CAJA * 2.0, MEDIA_CAJA * 2.0));
    let (borde, color) = match nodo.estado {
        Estado::Hecho => (con_alfa(BUENA, 0.5), BUENA),
        Estado::Falta => (con_alfa(MEDIA, 0.6), MEDIA),
        Estado::Pendiente => (Color32::from_rgb(0x2c, 0x2c, 0x2c), Color32::from_rgb(0x8a, 0x8a, 0x8a)),
    };
    let redondo = CornerRadius::same(16);
    if aqui {
        ui.painter().rect_filled(caja.expand(4.5), CornerRadius::same(20), Color32::from_rgb(0xe6, 0xe6, 0xe6));
        ui.painter().rect_filled(caja.expand(3.0), CornerRadius::same(19), Color32::BLACK);
    }
    let fondo = Color32::from_rgb(0x0e, 0x0e, 0x0e);
    ui.painter().rect(caja, redondo, fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
    piezas::icono(ui, nodo.icono, centro, 24.0, color);
    let bajo = caja.max.y;
    texto(ui, pos2(centro.x, bajo + 16.0), Align2::CENTER_CENTER, nodo.nombre, negrita(12.5), TEXTO);
    // El nombre de un celular puede ser largo.
    let color = if nodo.estado == Estado::Falta { MEDIA } else { SUAVE };
    let galera = recortado(ui, &nodo.detalle, letra(11.0), color, 106.0);
    ui.painter().galley(pos2(centro.x, bajo + 32.0) - galera.size() / 2.0, galera, color);
}
