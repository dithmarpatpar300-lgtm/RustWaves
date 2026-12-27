//! Los aparatos unidos al celular, al pie de la escena de «Celulares»: qué son,
//! su carga y lo que se sabe de ella.

use std::sync::Arc;

use eframe::egui::{Align2, Color32, CornerRadius, FontId, Galley, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::aparatos::{Aparato, Bateria, Falta};

use super::piezas::{self, Icono, SUAVE, TEXTO, cifra, letra};
use super::textos::Textos;

const ANCHO: f32 = 212.0;
const ALTO: f32 = 48.0;
const HUECO: f32 = 8.0;
/// El rayo del estuche, con su hueco.
const RAYO: f32 = 11.0;
const FONDO: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
const BORDE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
const DIBUJO: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
const CARGA: Color32 = Color32::from_rgb(0xcf, 0xcf, 0xcf);

/// «2 h 20 min», «2 h», «15 min».
fn en_horas(minutos: u16) -> String {
    match (minutos / 60, minutos % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Un texto entero y el mismo más corto, para donde no quepa.
type Dicho = [String; 2];

fn sin_corto(que: impl Into<String>) -> Dicho {
    let que = que.into();
    [que.clone(), que]
}

/// Lo que le falta para llenarse. Lo estimado se dice en minutos hasta las dos
/// horas: «unos» no va con una sola.
fn dice_falta(falta: Falta, t: &Textos) -> Dicho {
    let Falta { minutos, estimado } = falta;
    let [una, varios, unos, unas] = t.falta;
    let ((antes, despues), corto, cuanto) = match (estimado, minutos) {
        (_, 1) | (false, 60) => (una, "", en_horas(minutos)),
        (false, _) => (varios, "", en_horas(minutos)),
        (true, ..120) => (unos, t.falta_corta.0, format!("{minutos} min")),
        (true, _) => (unas, t.falta_corta.1, en_horas(minutos)),
    };
    [format!("{antes}{cuanto}{despues}"), format!("{corto}{cuanto}")]
}

/// Lo que se dice de algo que está cargando: con 100 %, nada, porque ya está lleno.
pub(super) fn dice_carga(carga: u8, cargando: bool, falta: Option<Falta>, t: &Textos) -> Option<Dicho> {
    (cargando && carga < 100).then(|| falta.map_or_else(|| sin_corto(t.cargando), |f| dice_falta(f, t)))
}

/// El entero si cabe en `ancho`; si no, el corto, y más pequeño si hace falta: es
/// un dato y no se corta. La letra la pone cada equipo y las hay muy anchas.
pub(super) fn que_quepa(ui: &Ui, dicho: &Dicho, fuente: FontId, color: Color32, ancho: f32) -> Arc<Galley> {
    for que in dicho {
        let galera = piezas::recortado(ui, que, fuente.clone(), color, ancho);
        if !galera.elided {
            return galera;
        }
    }
    let ocupa = piezas::ancho_de(ui, &dicho[1], fuente.clone());
    let justa = FontId { size: (fuente.size * ancho / ocupa * 0.97).max(9.0), ..fuente };
    piezas::recortado(ui, &dicho[1], justa, color, ancho)
}

/// La segunda línea de un aparato, vacía si no hay nada que decir, y si detrás va
/// el rayo del estuche.
fn nota(b: &Bateria, t: &Textos) -> (Dicho, bool) {
    let Some(carga) = b.carga else { return (sin_corto(t.aparato_conectado), false) };
    if let Some(dice) = dice_carga(carga, b.cargando, b.falta, t) {
        return (dice, false);
    }
    if b.hace >= 60 {
        let (horas, (antes, despues)) = (b.hace / 60, t.hace);
        let cuanto = if horas < 24 { format!("{horas} h") } else { format!("{} d", horas / 24) };
        return (sin_corto(format!("{antes}{cuanto}{despues}")), false);
    }
    match b.estuche {
        Some(e) => (sin_corto(format!("{}{}{}", t.estuche.0, e.carga, t.estuche.1)), e.cargando),
        None => (Dicho::default(), false),
    }
}

fn dibujo(aparato: Aparato) -> Icono {
    match aparato {
        Aparato::Audifonos => Icono::Audifonos,
        Aparato::Mouse => Icono::Raton,
        Aparato::Teclado => Icono::Teclado,
        Aparato::Mando => Icono::Mando,
        Aparato::Reloj => Icono::Pulsera,
        Aparato::Equipo | Aparato::Lapiz | Aparato::Otro => Icono::Aparato,
    }
}

/// Las fichas, en dos columnas alrededor de `centro` y desde `arriba`; una sola,
/// centrada.
pub(super) fn fichas(ui: &Ui, centro: f32, arriba: f32, aparatos: &[Bateria], t: &Textos) {
    let izq = if aparatos.len() == 1 { centro - ANCHO / 2.0 } else { centro - HUECO / 2.0 - ANCHO };
    for (i, b) in aparatos.iter().enumerate() {
        let en = pos2(izq + (i % 2) as f32 * (ANCHO + HUECO), arriba + (i / 2) as f32 * (ALTO + HUECO));
        ficha(ui, Rect::from_min_size(en, vec2(ANCHO, ALTO)), b, t);
    }
}

fn ficha(ui: &Ui, rect: Rect, b: &Bateria, t: &Textos) {
    ui.painter().rect(rect, CornerRadius::same(10), FONDO, Stroke::new(1.0, BORDE), StrokeKind::Inside);
    let y = rect.center().y;
    piezas::icono(ui, dibujo(b.aparato), pos2(rect.min.x + 21.0, y), 18.0, DIBUJO);
    let mut der = rect.max.x - 12.0;
    if let Some(carga) = b.carga {
        let dato = (carga, b.cargando);
        der = piezas::bateria(ui.painter(), pos2(der, y), Align2::RIGHT_CENTER, dato, cifra(12.0), CARGA).min.x - 8.0;
    }
    // El nombre que no cabe acaba en puntos, sin pisar la pila.
    let x = rect.min.x + 38.0;
    let poner = |galera: Arc<Galley>, color: Color32, y: f32| {
        let caja = Align2::LEFT_CENTER.anchor_size(pos2(x, y), galera.size());
        ui.painter().galley(caja.min, galera, color);
        caja.max.x
    };
    let (nota, rayo) = nota(b, t);
    let nombre = piezas::recortado(ui, &b.nombre, letra(12.0), TEXTO, der - x);
    if nota[0].is_empty() {
        poner(nombre, TEXTO, y);
        return;
    }
    poner(nombre, TEXTO, y - 8.0);
    let hasta = if rayo { der - RAYO } else { der };
    let fin = poner(que_quepa(ui, &nota, letra(11.5), SUAVE, hasta - x), SUAVE, y + 8.0);
    if rayo {
        piezas::rayo(ui, pos2(fin + RAYO - 8.0, y + 8.0));
    }
}

#[cfg(test)]
mod pruebas {
    use enlace::aparatos::Estuche;

    use super::super::textos::Idioma;
    use super::*;

    #[test]
    fn lo_que_falta_se_dice_como_lo_diria_una_persona() {
        let dice = |minutos, estimado, idioma: Idioma| dice_falta(Falta { minutos, estimado }, idioma.textos());
        for (minutos, estimado, es, en) in [
            (15, true, ["faltan unos 15 min", "unos 15 min"], ["about 15 min left", "about 15 min"]),
            (60, true, ["faltan unos 60 min", "unos 60 min"], ["about 60 min left", "about 60 min"]),
            (140, true, ["faltan unas 2 h 20 min", "unas 2 h 20 min"], ["about 2 h 20 min left", "about 2 h 20 min"]),
            (140, false, ["faltan 2 h 20 min", "2 h 20 min"], ["2 h 20 min left", "2 h 20 min"]),
            (120, false, ["faltan 2 h", "2 h"], ["2 h left", "2 h"]),
            (65, false, ["faltan 1 h 5 min", "1 h 5 min"], ["1 h 5 min left", "1 h 5 min"]),
            (60, false, ["falta 1 h", "1 h"], ["1 h left", "1 h"]),
            (1, false, ["falta 1 min", "1 min"], ["1 min left", "1 min"]),
            (1440, false, ["faltan 24 h", "24 h"], ["24 h left", "24 h"]),
        ] {
            assert_eq!(dice(minutos, estimado, Idioma::Es), es);
            assert_eq!(dice(minutos, estimado, Idioma::En), en);
        }
    }

    #[test]
    fn de_un_aparato_se_dice_lo_primero_que_valga() {
        let falta = Some(Falta { minutos: 15, estimado: true });
        let estuche = |cargando| Some(Estuche { carga: 100, cargando });
        let base = Bateria { aparato: Aparato::Reloj, nombre: "Fit3".into(), ..Bateria::propia(86, false) };
        let todo = Bateria { cargando: true, falta, hace: 180, estuche: estuche(true), ..base.clone() };
        for (b, es, en, rayo) in [
            (Bateria { carga: None, ..todo.clone() }, "conectado", "connected", false),
            (todo.clone(), "faltan unos 15 min", "about 15 min left", false),
            (Bateria { falta: None, ..todo.clone() }, "cargando", "charging", false),
            // Lleno ya no carga, aunque siga en el cargador.
            (Bateria { carga: Some(100), hace: 0, ..todo.clone() }, "estuche 100 %", "case 100%", true),
            (Bateria { cargando: false, falta: None, ..todo.clone() }, "hace 3 h", "3 h ago", false),
            (Bateria { hace: 60, ..base.clone() }, "hace 1 h", "1 h ago", false),
            (Bateria { hace: 47 * 60, ..base.clone() }, "hace 1 d", "1 d ago", false),
            (Bateria { hace: 48 * 60, ..base.clone() }, "hace 2 d", "2 d ago", false),
            (Bateria { hace: 59, estuche: estuche(false), ..base.clone() }, "estuche 100 %", "case 100%", false),
            (base, "", "", false),
        ] {
            for (idioma, dice) in [(Idioma::Es, es), (Idioma::En, en)] {
                let ([entero, _], con_rayo) = nota(&b, idioma.textos());
                assert_eq!((entero.as_str(), con_rayo), (dice, rayo));
            }
        }
    }
}
