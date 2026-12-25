//! Las piezas de la maqueta, dibujadas a mano: colores, texto, botones,
//! selectores de vidrio, interruptores e iconos.

use eframe::egui::epaint::{CubicBezierShape, PathShape, PathStroke};
use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

pub const TEXTO: Color32 = Color32::WHITE;
pub const SUAVE: Color32 = Color32::from_rgb(0xa3, 0xa3, 0xa3);
pub const VOZ: Color32 = Color32::from_rgb(0xf7, 0x4c, 0x00);
pub const ENLACE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x4d);
pub const BUENA: Color32 = Color32::from_rgb(0x3d, 0xdc, 0x84);
pub const MEDIA: Color32 = Color32::from_rgb(0xff, 0xc8, 0x3d);
pub const BAJA: Color32 = Color32::from_rgb(0xff, 0x52, 0x52);
pub const NADA: Color32 = Color32::from_rgb(0x6b, 0x6b, 0x6b);

/// Blanco muy transparente, para rayas, capas y bordes.
pub fn velo(alfa: f32) -> Color32 {
    Color32::from_white_alpha((alfa * 255.0) as u8)
}

pub fn con_alfa(color: Color32, alfa: f32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (alfa.clamp(0.0, 1.0) * 255.0) as u8)
}

/// La letra de Windows; si no está, queda la de egui.
pub fn letras(ui: &eframe::egui::Context) {
    let mut fuentes = FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let normal = fuentes.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut negrita = normal.clone();
    for (nombre, archivo) in [("segoe", "segoeui.ttf"), ("segoe-sb", "seguisb.ttf")] {
        let Ok(datos) = std::fs::read(format!("{windir}\\Fonts\\{archivo}")) else { continue };
        fuentes.font_data.insert(nombre.into(), FontData::from_owned(datos).into());
        if nombre == "segoe" {
            fuentes.families.entry(FontFamily::Proportional).or_default().insert(0, nombre.into());
        } else {
            negrita.insert(0, nombre.into());
        }
    }
    fuentes.families.insert(FontFamily::Name("negrita".into()), negrita);
    ui.set_fonts(fuentes);
}

pub fn letra(tam: f32) -> FontId {
    FontId::proportional(tam)
}

pub fn negrita(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name("negrita".into()))
}

/// Escribe una línea y devuelve lo que ocupó.
pub fn texto(ui: &Ui, en: Pos2, ancla: Align2, que: &str, fuente: FontId, color: Color32) -> Rect {
    ui.painter().text(en, ancla, que, fuente, color)
}

/// Texto que puede pasar de línea, sin salirse de `ancho`. Devuelve su alto.
pub fn parrafo(ui: &Ui, en: Pos2, ancho: f32, que: &str, fuente: FontId, color: Color32) -> f32 {
    let galera = ui.painter().layout(que.to_string(), fuente, color, ancho);
    let alto = galera.size().y;
    ui.painter().galley(en, galera, color);
    alto
}

/// Una zona que se puede tocar. Devuelve si la tocaron y si el ratón está encima.
pub fn zona(ui: &Ui, id: &str, rect: Rect) -> (bool, bool) {
    let r = ui.interact(rect, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    (r.clicked(), r.hovered())
}

pub fn tarjeta(ui: &Ui, rect: Rect) {
    ui.painter().rect(rect, CornerRadius::same(8), velo(0.045), Stroke::new(1.0, FILO), StrokeKind::Inside);
}

pub fn raya(ui: &Ui, x: std::ops::RangeInclusive<f32>, y: f32) {
    ui.painter().hline(x, y, Stroke::new(1.0, velo(0.09)));
}

/// Un texto naranja que hace algo.
pub fn enlace(ui: &Ui, id: &str, en: Pos2, ancla: Align2, que: &str) -> bool {
    let galera = ui.painter().layout_no_wrap(que.to_string(), letra(13.0), ENLACE);
    let rect = ancla.anchor_size(en, galera.size());
    let (tocado, encima) = zona(ui, id, rect.expand(4.0));
    ui.painter().galley(rect.min, galera, ENLACE);
    if encima {
        ui.painter().hline(rect.x_range(), rect.max.y - 1.0, Stroke::new(1.0, ENLACE));
    }
    tocado
}

#[derive(Debug, Clone, Copy)]
pub enum Tono {
    Normal,
    /// Lo que se espera que se toque.
    Principal,
    /// Lo mismo, en blanco: el naranja queda para la voz.
    Claro,
}

pub fn boton(ui: &Ui, id: &str, rect: Rect, que: &str, tono: Tono) -> bool {
    let (tocado, encima) = zona(ui, id, rect);
    let (fondo, color) = match tono {
        Tono::Normal => (velo(if encima { 0.09 } else { 0.045 }), TEXTO),
        Tono::Principal => (if encima { ENLACE } else { VOZ }, Color32::BLACK),
        Tono::Claro => (if encima { TEXTO } else { CLARO }, Color32::BLACK),
    };
    let borde = Stroke::new(1.0, if matches!(tono, Tono::Normal) { FILO } else { velo(0.09) });
    ui.painter().rect(rect, CornerRadius::same(6), fondo, borde, StrokeKind::Inside);
    let fuente = if matches!(tono, Tono::Normal) { letra(14.0) } else { negrita(14.0) };
    texto(ui, rect.center(), Align2::CENTER_CENTER, que, fuente, color);
    tocado
}

/// Lo puesto se ve claro y neutro: el naranja es solo la voz.
const CLARO: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);

pub fn interruptor(ui: &Ui, id: &str, en: Rect, puesto: bool) -> bool {
    let rect = Rect::from_min_size(pos2(en.max.x - 36.0, en.center().y - 10.0), vec2(36.0, 20.0));
    let (tocado, _) = zona(ui, id, rect);
    let avance = ui.ctx().animate_bool_with_time(Id::unique((id, "bola")), puesto, 0.15);
    let (fondo, bola) = if puesto { (CLARO, Color32::BLACK) } else { (velo(0.14), TEXTO) };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fondo);
    ui.painter().circle_filled(pos2(rect.min.x + 10.0 + 16.0 * avance, rect.center().y), 7.0, bola);
    tocado
}

/// Una barra de 0 a 100 en `rect`. Devuelve el valor nuevo si se movió.
pub fn deslizante(ui: &Ui, id: &str, rect: Rect, valor: u8, activo: bool) -> Option<u8> {
    let apagado = if activo { 1.0 } else { 0.4 };
    let via = Rect::from_center_size(rect.center(), vec2(rect.width(), 3.0));
    let x = via.min.x + 7.0 + (via.width() - 14.0) * f32::from(valor) / 100.0;
    ui.painter().rect_filled(via, CornerRadius::same(2), velo(0.14 * apagado));
    let llena = Rect::from_min_max(via.min, pos2(x, via.max.y));
    ui.painter().rect_filled(llena, CornerRadius::same(2), con_alfa(CLARO, apagado));
    ui.painter().circle_filled(pos2(x, via.center().y), 7.0, con_alfa(TEXTO, apagado));
    if !activo {
        return None;
    }
    let r = ui.interact(rect, Id::unique(id), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let en = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked())?;
    let nuevo = ((en.x - via.min.x - 7.0) / (via.width() - 14.0) * 100.0).round().clamp(0.0, 100.0) as u8;
    (nuevo != valor).then_some(nuevo)
}

pub struct Opcion<'a> {
    pub texto: &'a str,
    pub icono: Option<Icono>,
}

/// El borde de paneles, tarjetas y botones: gris entero, para que se note.
pub const FILO: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);

/// Vidrio neutro: un poco de blanco, borde fino y sombra.
pub fn vidrio(ui: &Ui, rect: Rect, redondez: u8, apagado: f32) {
    let pintor = ui.painter();
    let esquinas = CornerRadius::same(redondez);
    pintor.rect_filled(rect.translate(vec2(0.0, 2.0)), esquinas, Color32::from_black_alpha((70.0 * apagado) as u8));
    pintor.rect(rect, esquinas, velo(0.11 * apagado), Stroke::new(1.0, velo(0.08 * apagado)), StrokeKind::Inside);
}

/// El selector de vidrio: la pieza que marca se desliza hasta la elegida, si
/// hay alguna. Devuelve la que se tocó.
pub fn selector(ui: &Ui, id: &str, rect: Rect, opciones: &[Opcion], elegida: Option<usize>, activo: bool) -> Option<usize> {
    selector_desde(ui, id, rect, opciones, elegida, activo, 0)
}

/// Como `selector`, con las opciones anteriores a `desde` apagadas.
pub fn selector_desde(
    ui: &Ui,
    id: &str,
    rect: Rect,
    opciones: &[Opcion],
    elegida: Option<usize>,
    activo: bool,
    desde: usize,
) -> Option<usize> {
    let pintor = ui.painter();
    let apagado = if activo { 1.0 } else { 0.4 };
    let redondo = |r: Rect| (r.height() / 2.0) as u8;
    let fondo = Stroke::new(1.0, velo(0.08 * apagado));
    pintor.rect(rect, CornerRadius::same(redondo(rect)), velo(0.05 * apagado), fondo, StrokeKind::Inside);
    let dentro = rect.shrink(3.0);
    let ancho = dentro.width() / opciones.len() as f32;
    if let Some(elegida) = elegida {
        let posicion = ui.ctx().animate_value_with_time(Id::unique((id, "pomo")), elegida as f32, 0.28);
        // Se estira mientras viaja, como una gota.
        let estirado = (posicion - posicion.round()).abs() * 14.0;
        let pomo = Rect::from_min_size(
            dentro.min + vec2(ancho * posicion - estirado / 2.0, estirado / 8.0),
            vec2(ancho + estirado, dentro.height() - estirado / 4.0),
        );
        vidrio(ui, pomo, redondo(pomo), apagado);
    }

    let mut tocada = None;
    for (i, o) in opciones.iter().enumerate() {
        let celda = Rect::from_min_size(dentro.min + vec2(ancho * i as f32, 0.0), vec2(ancho, dentro.height()));
        let esta = elegida == Some(i);
        let puede = activo && i >= desde;
        let (toco, encima) = if puede { zona(ui, &format!("{id}{i}"), celda) } else { (false, false) };
        if toco && !esta {
            tocada = Some(i);
        }
        let color = if esta || encima {
            TEXTO
        } else if i < desde {
            Color32::from_rgb(0x4d, 0x4d, 0x4d)
        } else {
            Color32::from_rgb(0x9a, 0x9a, 0x9a)
        };
        let color = con_alfa(color, apagado);
        let tam = if rect.height() < 34.0 { 12.0 } else { 13.5 };
        let fuente = if esta { negrita(tam) } else { letra(tam) };
        let galera = pintor.layout_no_wrap(o.texto.to_string(), fuente, color);
        // El punto ocupa menos que un dibujo.
        let (hueco, medio) = match o.icono {
            Some(Icono::Punto(_)) => (12.0, 3.0),
            Some(_) => (22.0, 8.0),
            None => (0.0, 0.0),
        };
        let mut x = celda.center().x - (galera.size().x + hueco) / 2.0;
        if let Some(que) = o.icono {
            icono(ui, que, pos2(x + medio, celda.center().y), 16.0, color);
            x += hueco;
        }
        pintor.galley(pos2(x, celda.center().y - galera.size().y / 2.0), galera, color);
    }
    tocada
}

/// Un punto de color con su halo.
pub fn punto(ui: &Ui, en: Pos2, color: Color32) {
    for (radio, alfa) in [(9.0, 0.10), (6.5, 0.22)] {
        ui.painter().circle_filled(en, radio, con_alfa(color, alfa));
    }
    ui.painter().circle_filled(en, 4.5, color);
}

#[derive(Debug, Clone, Copy)]
pub enum Icono {
    Celular,
    Pantalla,
    Mensaje,
    Microfono,
    MicrofonoMudo,
    Audifonos,
    Ayuda,
    Altavoz,
    Tuerca,
    Enchufe,
    /// Los sellos de «Actualizaciones».
    Bien,
    Lupa,
    Web,
    Alerta,
    Bajar,
    /// Ida y vuelta: lo que se comparte con el otro equipo.
    Compartido,
    /// El punto de «encendido» de una pestaña, del color que se diga.
    Punto(Color32),
}

/// El signo «Hilos» en su versión pequeña: dos hilos cruzados.
pub fn hilo_min(ui: &Ui, centro: Pos2, lado: f32, color: Color32) {
    let e = lado / 48.0;
    let p = |(x, y): (f32, f32)| centro + vec2((x - 24.0) * e, (y - 24.0) * e);
    let uno: [[(f32, f32); 4]; 3] = [
        [(4.0, 24.0), (11.0, 24.0), (13.0, 9.0), (19.0, 9.0)],
        [(19.0, 9.0), (25.0, 9.0), (26.0, 39.0), (32.0, 39.0)],
        [(32.0, 39.0), (38.0, 39.0), (38.0, 24.0), (44.0, 24.0)],
    ];
    let otro: [[(f32, f32); 4]; 3] = [
        [(4.0, 24.0), (11.0, 24.0), (13.0, 36.0), (19.0, 36.0)],
        [(19.0, 36.0), (25.0, 36.0), (26.0, 12.0), (32.0, 12.0)],
        [(32.0, 12.0), (38.0, 12.0), (38.0, 24.0), (44.0, 24.0)],
    ];
    for (tramos, ancho, alfa) in [(otro, 4.0, 0.5), (uno, 5.5, 1.0)] {
        for tramo in tramos {
            ui.painter().add(CubicBezierShape::from_points_stroke(
                tramo.map(p),
                false,
                Color32::TRANSPARENT,
                PathStroke::new(ancho * e, con_alfa(color, alfa)),
            ));
        }
    }
}

/// Iconos de trazo sobre una rejilla de 24, como los de la maqueta.
pub fn icono(ui: &Ui, que: Icono, centro: Pos2, lado: f32, color: Color32) {
    let e = lado / 24.0;
    let p = |x: f32, y: f32| centro + Vec2::new((x - 12.0) * e, (y - 12.0) * e);
    let trazo = Stroke::new(1.7 * e.max(0.75), color);
    let pintor = ui.painter();
    let linea = |puntos: &[(f32, f32)]| {
        pintor.add(Shape::line(puntos.iter().map(|&(x, y)| p(x, y)).collect(), trazo));
    };
    let caja = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let rect = Rect::from_min_max(p(x, y), p(x + w, y + h));
        pintor.rect_stroke(rect, CornerRadius::same((r * e) as u8), trazo, StrokeKind::Middle);
    };
    // Media vuelta de radio `r` hacia abajo (`abajo`) o hacia arriba.
    let arco = |cx: f32, cy: f32, r: f32, abajo: bool| {
        let k = r * 1.333 * if abajo { 1.0 } else { -1.0 };
        pintor.add(CubicBezierShape::from_points_stroke(
            [p(cx - r, cy), p(cx - r, cy + k), p(cx + r, cy + k), p(cx + r, cy)],
            false,
            Color32::TRANSPARENT,
            PathStroke::new(trazo.width, color),
        ));
    };
    match que {
        Icono::Bien => linea(&[(5.0, 13.0), (9.0, 17.0), (19.0, 7.0)]),
        Icono::Lupa => {
            pintor.circle_stroke(p(11.0, 11.0), 6.0 * e, trazo);
            linea(&[(20.0, 20.0), (15.5, 15.5)]);
        }
        Icono::Web => {
            linea(&[(14.0, 5.0), (19.0, 5.0), (19.0, 10.0)]);
            linea(&[(19.0, 5.0), (11.0, 13.0)]);
            linea(&[(10.0, 6.0), (6.0, 6.0), (6.0, 18.0), (18.0, 18.0), (18.0, 14.0)]);
        }
        Icono::Bajar => {
            linea(&[(12.0, 4.0), (12.0, 15.0)]);
            linea(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            linea(&[(5.0, 20.0), (19.0, 20.0)]);
        }
        Icono::Alerta => {
            linea(&[(12.0, 4.0), (3.0, 20.0), (21.0, 20.0), (12.0, 4.0)]);
            linea(&[(12.0, 10.0), (12.0, 14.0)]);
            linea(&[(12.0, 16.5), (12.0, 17.5)]);
        }
        Icono::Celular => {
            caja(7.0, 3.0, 10.0, 18.0, 2.0);
            linea(&[(11.0, 18.0), (13.0, 18.0)]);
        }
        Icono::Pantalla => {
            caja(3.0, 5.0, 18.0, 12.0, 1.0);
            linea(&[(8.0, 21.0), (16.0, 21.0)]);
            linea(&[(12.0, 17.0), (12.0, 21.0)]);
        }
        Icono::Mensaje => {
            pintor.add(PathShape::closed_line(
                [(4.0, 6.0), (20.0, 6.0), (20.0, 16.0), (10.0, 16.0), (6.0, 19.0), (6.0, 16.0), (4.0, 16.0)]
                    .iter()
                    .map(|&(x, y)| p(x, y))
                    .collect(),
                trazo,
            ));
        }
        Icono::Microfono | Icono::MicrofonoMudo => {
            caja(9.0, 3.0, 6.0, 11.0, 3.0);
            arco(12.0, 11.0, 7.0, true);
            linea(&[(12.0, 18.0), (12.0, 21.0)]);
            if matches!(que, Icono::MicrofonoMudo) {
                linea(&[(4.0, 4.0), (20.0, 20.0)]);
            }
        }
        Icono::Audifonos => {
            arco(12.0, 12.0, 8.0, false);
            linea(&[(4.0, 12.0), (4.0, 14.0)]);
            linea(&[(20.0, 12.0), (20.0, 14.0)]);
            caja(4.0, 14.0, 3.0, 5.0, 0.0);
            caja(17.0, 14.0, 3.0, 5.0, 0.0);
        }
        Icono::Ayuda => {
            linea(&[(8.0, 8.8), (8.7, 6.4), (10.6, 4.9), (13.0, 4.8), (15.0, 6.0), (16.0, 8.2), (15.5, 10.6), (13.9, 12.3), (12.6, 13.4), (12.0, 15.0)]);
            linea(&[(12.0, 19.0), (12.0, 19.5)]);
        }
        Icono::Altavoz => {
            linea(&[(3.6, 9.0), (3.6, 15.0), (7.6, 15.0), (12.6, 19.0), (12.6, 5.0), (7.6, 9.0), (3.6, 9.0)]);
            linea(&[(15.6, 9.0), (16.9, 10.4), (17.4, 12.0), (16.9, 13.6), (15.6, 15.0)]);
            linea(&[(18.1, 6.5), (20.0, 9.0), (20.8, 12.0), (20.0, 15.0), (18.1, 17.5)]);
        }
        Icono::Tuerca => {
            pintor.circle_stroke(p(12.0, 12.0), 3.0 * e, trazo);
            // Ocho dientes calculados, para que quede simétrica y centrada.
            let dientes = (0..8).flat_map(|n| {
                [(-17.0f32, 6.8f32), (-10.0, 9.0), (10.0, 9.0), (17.0, 6.8)].map(|(g, r)| {
                    let (sen, cos) = (n as f32 * 45.0 + g).to_radians().sin_cos();
                    p(12.0 + r * cos, 12.0 + r * sen)
                })
            });
            pintor.add(PathShape::closed_line(dientes.collect(), trazo));
        }
        Icono::Enchufe => {
            linea(&[(9.0, 3.0), (9.0, 8.0)]);
            linea(&[(15.0, 3.0), (15.0, 8.0)]);
            linea(&[(7.0, 8.0), (17.0, 8.0), (17.0, 12.0), (15.5, 15.5), (12.0, 17.0), (8.5, 15.5), (7.0, 12.0), (7.0, 8.0)]);
            linea(&[(12.0, 17.0), (12.0, 21.0)]);
        }
        Icono::Compartido => {
            linea(&[(7.0, 4.0), (3.0, 8.0), (7.0, 12.0)]);
            linea(&[(3.0, 8.0), (17.0, 8.0)]);
            linea(&[(17.0, 12.0), (21.0, 16.0), (17.0, 20.0)]);
            linea(&[(21.0, 16.0), (7.0, 16.0)]);
        }
        Icono::Punto(propio) => {
            pintor.circle_filled(centro, 3.0, propio);
        }
    }
}
