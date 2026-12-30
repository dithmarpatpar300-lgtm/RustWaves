//! Las piezas de la maqueta, dibujadas a mano: colores, texto, botones,
//! selectores de vidrio, interruptores e iconos.

use std::sync::Arc;

use eframe::egui::epaint::{CubicBezierShape, PathShape, PathStroke};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Align, Align2, Color32, Context, CornerRadius, CursorIcon, Event, EventFilter, FontId, Galley, Id, Key, Painter, Pos2,
    Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::letras;
pub use super::letras::{cifra, codigo, fuerte, letra, marca, negrita, normal, oscura};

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

/// Cómo va lo escrito con esa letra. Todo pasa por aquí: la cursiva no se le
/// puede pedir a la letra sola.
pub fn formato(fuente: FontId, color: Color32) -> TextFormat {
    TextFormat { italics: letras::inclinada(&fuente), font_id: fuente, color, ..Default::default() }
}

/// Un texto que pasa de línea al llegar a `ancho`.
pub fn trabajo(que: &str, fuente: FontId, color: Color32, ancho: f32) -> LayoutJob {
    let mut trabajo = LayoutJob::default();
    trabajo.wrap.max_width = ancho;
    trabajo.append(que, 0.0, formato(fuente, color));
    trabajo
}

/// Una línea lista para escribir.
pub fn galera(ui: &Ui, que: &str, fuente: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_job(trabajo(que, fuente, color, f32::INFINITY))
}

/// Lo mismo, en los renglones que pida `ancho`.
pub fn galera_en(ui: &Ui, que: &str, fuente: FontId, color: Color32, ancho: f32) -> Arc<Galley> {
    ui.painter().layout_job(trabajo(que, fuente, color, ancho))
}

/// Escribe una línea y devuelve lo que ocupó.
pub fn texto(ui: &Ui, en: Pos2, ancla: Align2, que: &str, fuente: FontId, color: Color32) -> Rect {
    texto_con(ui.painter(), en, ancla, que, fuente, color)
}

/// Lo mismo, con un pintor que recorta.
pub fn texto_con(pintor: &Painter, en: Pos2, ancla: Align2, que: &str, fuente: FontId, color: Color32) -> Rect {
    let galera = pintor.layout_job(trabajo(que, fuente, color, f32::INFINITY));
    let caja = ancla.anchor_size(en, galera.size());
    pintor.galley(caja.min, galera, color);
    caja
}

/// Un párrafo con su fuente y alto de línea, desde lo alto de `en`. Con
/// `lado` en el centro o al final, `en` marca el centro o la derecha. Devuelve
/// su alto.
pub fn lineas(ui: &Ui, en: Pos2, ancho: f32, que: &str, (fuente, alto): (FontId, f32), color: Color32, lado: Align) -> f32 {
    let galera = en_lineas(ui, que, (fuente, alto), color, ancho, lado);
    let ocupa = galera.size().y;
    ui.painter().galley(en, galera, color);
    ocupa
}

fn en_lineas(ui: &Ui, que: &str, (fuente, alto): (FontId, f32), color: Color32, ancho: f32, lado: Align) -> Arc<Galley> {
    let mut trabajo = LayoutJob { halign: lado, ..Default::default() };
    trabajo.wrap.max_width = ancho;
    // Una letra agrandada necesita más aire entre renglones.
    let alto = alto.max(fuente.size * 1.23);
    let formato = TextFormat { line_height: Some(alto), valign: Align::Center, ..formato(fuente, color) };
    trabajo.append(que, 0.0, formato);
    ui.painter().layout_job(trabajo)
}

/// Como `lineas`, centrado y con los renglones de largo parecido.
pub fn equilibrado(ui: &Ui, en: Pos2, ancho: f32, que: &str, fuente: (FontId, f32), color: Color32) -> f32 {
    let filas = |ancho: f32| en_lineas(ui, que, fuente.clone(), color, ancho, Align::Center).rows.len();
    let hay = filas(ancho);
    let (mut corto, mut largo) = (ancho / hay.max(1) as f32 * 0.8, ancho);
    while hay > 1 && largo - corto > 4.0 {
        let medio = (corto + largo) / 2.0;
        if filas(medio) > hay { corto = medio } else { largo = medio }
    }
    lineas(ui, en, largo, que, fuente, color, Align::Center)
}

/// Una línea lista para escribir: lo que no quepa en `ancho` acaba en puntos
/// suspensivos.
pub fn recortado(ui: &Ui, que: &str, fuente: FontId, color: Color32, ancho: f32) -> Arc<Galley> {
    let mut trabajo = trabajo(que, fuente, color, ancho);
    trabajo.break_on_newline = false;
    trabajo.wrap = TextWrapping::truncate_at_width(ancho);
    ui.painter().layout_job(trabajo)
}

/// Texto que puede pasar de línea, sin salirse de `ancho`. Devuelve su alto.
pub fn parrafo(ui: &Ui, en: Pos2, ancho: f32, que: &str, fuente: FontId, color: Color32) -> f32 {
    let galera = galera_en(ui, que, fuente, color, ancho);
    let alto = galera.size().y;
    ui.painter().galley(en, galera, color);
    alto
}

/// El aro de lo elegido con el teclado.
pub const ARO: Stroke = Stroke { width: 1.5, color: TEXTO };

/// Anota si lo último que se usó fue el teclado o el ratón.
pub fn seguir_teclado(ctx: &Context) {
    let (tecla, raton) = ctx.input(|i| {
        (i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. })), i.pointer.any_pressed())
    });
    if tecla || raton {
        anotar_teclado(ctx, !raton);
    }
}

pub fn anotar_teclado(ctx: &Context, si: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("con-teclado"), si));
}

/// Rodea lo que tiene el teclado; con el ratón no hace falta.
pub fn aro(ui: &Ui, id: &str, rect: Rect, redondez: u8) {
    let con_teclado = ui.data(|d| d.get_temp(Id::unique("con-teclado"))).unwrap_or(false);
    if con_teclado && ui.memory(|m| m.has_focus(Id::unique(id))) {
        ui.painter().rect_stroke(rect, CornerRadius::same(redondez), ARO, StrokeKind::Inside);
    }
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

/// El fondo de algo que se elige. Devuelve si se tocó.
pub fn opcion(ui: &Ui, id: &str, caja: Rect, elegida: bool) -> bool {
    let (tocado, encima) = zona(ui, id, caja);
    let (fondo, borde) = if elegida {
        (velo(0.1), Color32::from_rgb(0x8a, 0x8a, 0x8a))
    } else {
        (velo(if encima { 0.09 } else { 0.045 }), FILO)
    };
    ui.painter().rect(caja, CornerRadius::same(8), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
    aro(ui, id, caja, 8);
    tocado && !elegida
}

pub fn radio(ui: &Ui, en: Pos2, elegida: bool) {
    let (radio, trazo) = if elegida {
        (3.0, Stroke::new(5.0, Color32::from_rgb(0xf2, 0xf2, 0xf2)))
    } else {
        (6.5, Stroke::new(1.5, Color32::from_rgb(0x66, 0x66, 0x66)))
    };
    ui.painter().circle_stroke(en, radio, trazo);
}

/// Un nombre que pone la persona o su equipo, con puntos suspensivos si no cabe.
pub fn acortado(ui: &Ui, que: &str, fuente: &FontId, ancho: f32) -> String {
    let cabe = |que: &str| galera(ui, que, fuente.clone(), TEXTO).size().x <= ancho;
    let mut corto = que.to_string();
    while !cabe(&corto) {
        let queda = corto.chars().count().saturating_sub(2);
        corto = que.chars().take(queda).collect::<String>().trim_end().to_string() + "…";
        if queda == 0 {
            break;
        }
    }
    corto
}

/// Un texto naranja que hace algo.
pub fn enlace(ui: &Ui, id: &str, en: Pos2, ancla: Align2, que: &str) -> bool {
    let galera = galera(ui, que, letra(13.0), ENLACE);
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
}

pub fn boton(ui: &Ui, id: &str, rect: Rect, que: &str, tono: Tono) -> bool {
    let (tocado, encima) = zona(ui, id, rect);
    let (fondo, color) = match tono {
        Tono::Normal => (velo(if encima { 0.09 } else { 0.045 }), TEXTO),
        Tono::Principal => (if encima { ENLACE } else { VOZ }, Color32::BLACK),
    };
    let borde = Stroke::new(1.0, if matches!(tono, Tono::Normal) { FILO } else { velo(0.09) });
    ui.painter().rect(rect, CornerRadius::same(6), fondo, borde, StrokeKind::Inside);
    let fuente = if matches!(tono, Tono::Normal) { letra(14.0) } else { oscura(14.0) };
    texto(ui, rect.center(), Align2::CENTER_CENTER, que, fuente, color);
    tocado
}

/// Un botón gris o blanco con letra de 13, y su dibujo delante si lleva.
/// `redondez` es la de sus esquinas.
pub fn boton_chico(ui: &Ui, id: &str, rect: Rect, que: &str, claro: bool, dibujo: Option<Icono>, redondez: u8) -> bool {
    let (tocado, encima) = zona(ui, id, rect);
    let (fondo, borde, color) = if claro {
        (if encima { TEXTO } else { CLARO }, velo(0.09), Color32::BLACK)
    } else {
        (velo(if encima { 0.09 } else { 0.045 }), FILO, TEXTO)
    };
    ui.painter().rect(rect, CornerRadius::same(redondez), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
    let galera = galera(ui, que, if claro { oscura(13.0) } else { letra(13.0) }, color);
    let hueco = if dibujo.is_some() { 24.0 } else { 0.0 };
    let izq = rect.center().x - (galera.size().x + hueco) / 2.0;
    if let Some(dibujo) = dibujo {
        icono(ui, dibujo, pos2(izq + 8.0, rect.center().y), 16.0, color);
    }
    ui.painter().galley(pos2(izq + hueco, rect.center().y - galera.size().y / 2.0), galera, color);
    aro(ui, id, rect, redondez);
    tocado
}

/// Lo que ocupa a lo ancho una línea.
pub fn ancho_de(ui: &Ui, que: &str, fuente: FontId) -> f32 {
    galera(ui, que, fuente, TEXTO).size().x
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

/// Lo que mueve una barra cada toque de flecha.
const POR_TECLA: i16 = 5;

/// Una barra de 0 a 100 en `rect`, con el ratón o, tras tocarla o llegar a ella
/// con el tabulador, con las flechas. Devuelve el valor nuevo si se movió.
pub fn deslizante(ui: &Ui, id: &str, rect: Rect, valor: u8, activo: bool) -> Option<u8> {
    deslizante_a_pasos(ui, id, rect, valor, activo, 0)
}

/// El paso más cercano a `valor`, de 0 a 100, en un volumen de `pasos`.
fn paso_de(valor: u8, pasos: u8) -> i16 {
    (f32::from(valor) * f32::from(pasos) / 100.0).round() as i16
}

/// Como `deslizante`, para un volumen que solo tiene `pasos`: con menos de cien
/// no se para entre dos, y cada flecha es uno. Con 0, no se sabe cuántos son.
pub fn deslizante_a_pasos(ui: &Ui, id: &str, rect: Rect, valor: u8, activo: bool, pasos: u8) -> Option<u8> {
    let a_pasos = (1..100).contains(&pasos);
    let en_paso = |paso: i16| (f32::from(paso) * 100.0 / f32::from(pasos)).round() as u8;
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
    if r.clicked() || r.drag_started() {
        r.request_focus();
    }
    aro(ui, id, Rect::from_center_size(pos2(x, via.center().y), vec2(20.0, 20.0)), 10);
    let nuevo = match r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked()) {
        Some(en) => ((en.x - via.min.x - 7.0) / (via.width() - 14.0) * 100.0).round().clamp(0.0, 100.0) as u8,
        None if r.has_focus() => {
            // Con ella elegida, las flechas no saltan a otro control.
            let flechas = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..EventFilter::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(r.id, flechas));
            let veces = |teclas: [Key; 2]| ui.input(|i| teclas.map(|k| i.num_presses(k)).iter().sum::<usize>() as i16);
            let flechas = veces([Key::ArrowRight, Key::ArrowUp]) - veces([Key::ArrowLeft, Key::ArrowDown]);
            if a_pasos {
                en_paso((paso_de(valor, pasos) + flechas).clamp(0, i16::from(pasos)))
            } else {
                (i16::from(valor) + flechas * POR_TECLA).clamp(0, 100) as u8
            }
        }
        None => return None,
    };
    if a_pasos {
        // Se comparan los pasos: el celular puede redondear los suyos de otra forma.
        let paso = paso_de(nuevo, pasos);
        return (paso != paso_de(valor, pasos)).then_some(en_paso(paso));
    }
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
    selector_de(ui, id, rect, opciones, elegida, activo, 0..opciones.len())
}

/// Como `selector`, con las opciones que no están entre `cuales` apagadas.
pub fn selector_de(
    ui: &Ui,
    id: &str,
    rect: Rect,
    opciones: &[Opcion],
    elegida: Option<usize>,
    activo: bool,
    cuales: std::ops::Range<usize>,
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
        let puede = activo && cuales.contains(&i);
        let (toco, encima) = if puede { zona(ui, &format!("{id}{i}"), celda) } else { (false, false) };
        if toco && !esta {
            tocada = Some(i);
        }
        let color = if esta || encima {
            TEXTO
        } else if !cuales.contains(&i) {
            Color32::from_rgb(0x4d, 0x4d, 0x4d)
        } else {
            Color32::from_rgb(0x9a, 0x9a, 0x9a)
        };
        let color = con_alfa(color, apagado);
        let tam = if rect.height() < 34.0 { 12.0 } else { 13.5 };
        let fuente = if esta { fuerte(tam) } else { normal(tam) };
        let galera = galera(ui, o.texto, fuente, color);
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

/// Lo que va delante de la cifra de una batería: la pila y su hueco.
const PILA: f32 = 28.0;

/// Lo más que ocupa una batería escrita: con ese sitio, lo de al lado no se mueve.
pub fn ancho_de_bateria(ui: &Ui, fuente: FontId) -> f32 {
    PILA + ancho_de(ui, "100 %", fuente)
}

/// Una pila rellena según la carga y su cifra: con un rayo si está cargando; en
/// rojo si está baja y sin cargar. Devuelve lo que ocupó.
pub fn bateria(pintor: &Painter, en: Pos2, ancla: Align2, dato: (u8, bool), fuente: FontId, color: Color32) -> Rect {
    let (carga, cargando) = dato;
    let galera = pintor.layout_job(trabajo(&format!("{carga} %"), fuente, color, f32::INFINITY));
    let caja = ancla.anchor_size(en, vec2(PILA + galera.size().x, galera.size().y));
    let origen = pos2(caja.min.x, caja.center().y - 8.0);
    let p = |x: f32, y: f32| origen + vec2(x, y);
    let trazo = Stroke::new(1.3, color);
    pintor.rect_stroke(Rect::from_min_max(p(1.0, 3.0), p(19.0, 13.0)), 2.5, trazo, StrokeKind::Middle);
    pintor.line_segment([p(22.0, 6.5), p(22.0, 9.5)], trazo);
    let lleno = if carga <= super::bateria::BAJA && !cargando { BAJA } else { color };
    pintor.rect_filled(Rect::from_min_size(p(3.0, 5.0), vec2(14.0 * f32::from(carga) / 100.0, 6.0)), 1.0, lleno);
    if cargando {
        let rayo = vec![p(11.0, 1.5), p(7.5, 8.5), p(12.5, 8.5), p(9.0, 14.5)];
        pintor.add(Shape::line(rayo, Stroke::new(1.8, BUENA)));
    }
    pintor.galley(pos2(caja.min.x + PILA, caja.center().y - galera.size().y / 2.0), galera, color);
    caja
}

/// El rayo verde de «cargando» para lo que va en letras, de 8 × 12, desde el
/// medio de su izquierda.
pub fn rayo(ui: &Ui, en: Pos2) {
    let p = |x: f32, y: f32| en + vec2(x, y - 6.0);
    // Dos mitades: entero no es convexo.
    for mitad in [
        vec![p(4.8, 0.8), p(1.0, 6.8), p(3.8, 6.8), p(4.2, 5.2)],
        vec![p(3.8, 6.8), p(3.2, 11.2), p(7.0, 5.2), p(4.2, 5.2)],
    ] {
        ui.painter().add(PathShape::convex_polygon(mitad, BUENA, Stroke::NONE));
    }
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
    /// Dos hojas: copiar al portapapeles.
    Copiar,
    /// La punta de lo que abre una lista, y el cuadrado de «Parar».
    Abajo,
    Alto,
    /// Ida y vuelta: lo que se comparte con el otro equipo.
    Compartido,
    /// Las puntas de volver y de entrar.
    Volver,
    Seguir,
    /// Los de las fichas de «Ajustes».
    Info,
    Ruido,
    Efecto,
    Conexion,
    Idioma,
    Teclado,
    /// «Aa».
    Letras,
    /// Los del menú junto al reloj: una ventana, los ajustes y apagar.
    Programa,
    Perillas,
    Apagar,
    /// Los aparatos del celular: un reloj, un mouse, un mando de juegos y
    /// cualquier otro que vaya sin cable.
    Pulsera,
    Raton,
    Mando,
    Aparato,
    /// El cable USB.
    Usb,
    /// Los de la música: una nota, sus botones y el altavoz con poco volumen.
    Nota,
    Previa,
    Pausa,
    Tocar,
    Siguiente,
    AltavozBajo,
    /// Los de «Enviar»: lo que viaja, un ejecutable, el antivirus y el minuto.
    Subir,
    Archivo,
    Foto,
    Video,
    Escrito,
    Clave,
    Enlace,
    Ejecutable,
    Escudo,
    Hora,
    Cerrar,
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
        Icono::Teclado => {
            caja(3.0, 6.0, 18.0, 12.0, 2.0);
            for x in [7.0, 11.0, 15.0] {
                linea(&[(x, 10.0), (x + 1.0, 10.0)]);
            }
            linea(&[(8.0, 14.0), (16.0, 14.0)]);
        }
        Icono::Pulsera => {
            caja(6.0, 6.0, 12.0, 12.0, 3.5);
            linea(&[(9.0, 6.0), (9.6, 2.5), (14.4, 2.5), (15.0, 6.0)]);
            linea(&[(9.0, 18.0), (9.6, 21.5), (14.4, 21.5), (15.0, 18.0)]);
            linea(&[(12.0, 9.5), (12.0, 12.0), (13.5, 13.5)]);
        }
        Icono::Raton => {
            caja(6.0, 3.0, 12.0, 18.0, 6.0);
            linea(&[(12.0, 7.0), (12.0, 11.0)]);
        }
        Icono::Mando => {
            // El contorno: cada esquina, su centro, su radio y de qué a qué ángulo.
            let esquinas = [
                (17.0, 12.0, 5.0, -90.0f32, 0.0),
                (19.0, 14.0, 3.0, 0.0, 146.0),
                (5.0, 14.0, 3.0, 34.0, 180.0),
                (7.0, 12.0, 5.0, 180.0, 270.0),
            ];
            let mut borde = Vec::new();
            for (i, (cx, cy, r, de, a)) in esquinas.into_iter().enumerate() {
                if i == 2 {
                    borde.extend([p(15.0, 14.0), p(9.0, 14.0)]);
                }
                borde.extend((0..=8u8).map(|n| {
                    let (sen, cos) = (de + (a - de) * f32::from(n) / 8.0).to_radians().sin_cos();
                    p(cx + r * cos, cy + r * sen)
                }));
            }
            pintor.add(PathShape::closed_line(borde, trazo));
            linea(&[(7.0, 9.5), (7.0, 12.5)]);
            linea(&[(5.5, 11.0), (8.5, 11.0)]);
            linea(&[(16.0, 11.0), (17.0, 11.0)]);
        }
        Icono::Aparato => {
            // Una caja con dos ondas en su esquina.
            caja(3.0, 10.0, 11.0, 11.0, 2.0);
            for radio in [4.0f32, 8.0] {
                let punto = |i: u8| {
                    let (sen, cos) = (f32::from(i) * 11.25f32).to_radians().sin_cos();
                    (14.0 + radio * sen, 10.0 - radio * cos)
                };
                linea(&(0..=8).map(punto).collect::<Vec<_>>());
            }
        }
        Icono::Bien => linea(&[(5.0, 13.0), (9.0, 17.0), (19.0, 7.0)]),
        Icono::Subir => {
            linea(&[(12.0, 16.0), (12.0, 4.0)]);
            linea(&[(7.0, 9.0), (12.0, 4.0), (17.0, 9.0)]);
            linea(&[(5.0, 20.0), (19.0, 20.0)]);
        }
        Icono::Archivo => {
            linea(&[(6.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (6.0, 21.0), (6.0, 2.5)]);
            linea(&[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0)]);
        }
        Icono::Foto => {
            caja(3.0, 5.0, 18.0, 14.0, 2.0);
            linea(&[(4.0, 17.0), (9.0, 12.0), (13.0, 16.0), (16.0, 13.0), (20.0, 17.0)]);
            pintor.circle_stroke(p(15.5, 9.5), 1.2 * e, trazo);
        }
        Icono::Video => {
            caja(3.0, 5.0, 18.0, 14.0, 2.0);
            pintor.add(PathShape::closed_line(vec![p(10.0, 9.0), p(15.0, 12.0), p(10.0, 15.0)], trazo));
        }
        Icono::Escrito => {
            for (y, hasta) in [(6.0, 19.0), (11.0, 19.0), (16.0, 14.0)] {
                linea(&[(5.0, y), (hasta, y)]);
            }
        }
        Icono::Clave => {
            pintor.circle_stroke(p(8.0, 15.0), 4.0 * e, trazo);
            linea(&[(11.0, 12.0), (19.0, 4.0)]);
            linea(&[(16.0, 7.0), (18.5, 9.5)]);
        }
        Icono::Enlace => {
            // Dos eslabones, cada uno el otro dado la vuelta.
            let punto = |cx: f32, cy: f32, grados: f32| {
                let (sen, cos) = grados.to_radians().sin_cos();
                (cx + 4.0 * cos, cy + 4.0 * sen)
            };
            let mut uno: Vec<_> = (0..=6u8).map(|i| punto(12.85, 11.2, 135.0 - 15.0 * f32::from(i))).collect();
            uno.extend((0..=12u8).map(|i| punto(15.85, 8.15, 45.0 - 15.0 * f32::from(i))));
            uno.push((12.0, 6.3));
            linea(&uno);
            linea(&uno.iter().map(|&(x, y)| (24.0 - x, 24.0 - y)).collect::<Vec<_>>());
        }
        Icono::Ejecutable => {
            caja(3.0, 4.0, 18.0, 16.0, 2.0);
            linea(&[(3.0, 9.0), (21.0, 9.0)]);
            linea(&[(7.0, 13.0), (9.5, 15.0), (7.0, 17.0)]);
            linea(&[(12.5, 17.0), (16.0, 17.0)]);
        }
        Icono::Escudo => {
            let lado = [(19.0, 6.0), (19.0, 11.0), (18.4, 14.2), (17.0, 16.8), (14.8, 19.2)];
            let mut borde = vec![p(12.0, 3.0)];
            borde.extend(lado.map(|(x, y)| p(x, y)));
            borde.push(p(12.0, 21.0));
            borde.extend(lado.iter().rev().map(|&(x, y)| p(24.0 - x, y)));
            pintor.add(PathShape::closed_line(borde, trazo));
        }
        Icono::Hora => {
            pintor.circle_stroke(centro, 9.0 * e, trazo);
            linea(&[(12.0, 7.0), (12.0, 12.0), (15.0, 14.0)]);
        }
        Icono::Cerrar => {
            linea(&[(5.0, 5.0), (19.0, 19.0)]);
            linea(&[(19.0, 5.0), (5.0, 19.0)]);
        }
        Icono::Lupa => {
            pintor.circle_stroke(p(11.0, 11.0), 6.0 * e, trazo);
            linea(&[(20.0, 20.0), (15.5, 15.5)]);
        }
        Icono::Web => {
            linea(&[(14.0, 5.0), (19.0, 5.0), (19.0, 10.0)]);
            linea(&[(19.0, 5.0), (11.0, 13.0)]);
            linea(&[(10.0, 6.0), (6.0, 6.0), (6.0, 18.0), (18.0, 18.0), (18.0, 14.0)]);
        }
        Icono::Copiar => {
            caja(8.0, 8.0, 12.0, 13.0, 2.0);
            linea(&[(4.6, 16.4), (4.0, 15.0), (4.0, 5.0), (5.0, 4.0), (15.0, 4.0), (16.0, 5.0)]);
        }
        Icono::Bajar => {
            linea(&[(12.0, 4.0), (12.0, 15.0)]);
            linea(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            linea(&[(5.0, 20.0), (19.0, 20.0)]);
        }
        Icono::Abajo => linea(&[(8.0, 10.0), (12.0, 14.0), (16.0, 10.0)]),
        Icono::Alto => caja(7.0, 7.0, 10.0, 10.0, 2.0),
        Icono::Programa => {
            caja(3.0, 5.0, 18.0, 14.0, 2.0);
            linea(&[(3.0, 9.0), (21.0, 9.0)]);
        }
        Icono::Perillas => {
            for (y, x) in [(7.0, 16.0), (17.0, 8.0)] {
                pintor.circle_stroke(p(x, y), 2.5 * e, trazo);
                linea(&[(4.0, y), (x - 3.0, y)]);
                linea(&[(x + 3.0, y), (20.0, y)]);
            }
        }
        Icono::Apagar => {
            linea(&[(12.0, 3.0), (12.0, 12.0)]);
            // Casi una vuelta, abierta por arriba.
            let punto = |i: u8| {
                let (sen, cos) = (45.4 + f32::from(i) * 269.2 / 24.0).to_radians().sin_cos();
                (12.0 + 8.0 * sen, 12.5 - 8.0 * cos)
            };
            linea(&(0..=24).map(punto).collect::<Vec<_>>());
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
        Icono::Altavoz | Icono::AltavozBajo => {
            linea(&[(3.6, 9.0), (3.6, 15.0), (7.6, 15.0), (12.6, 19.0), (12.6, 5.0), (7.6, 9.0), (3.6, 9.0)]);
            linea(&[(15.6, 9.0), (16.9, 10.4), (17.4, 12.0), (16.9, 13.6), (15.6, 15.0)]);
            if matches!(que, Icono::Altavoz) {
                linea(&[(18.1, 6.5), (20.0, 9.0), (20.8, 12.0), (20.0, 15.0), (18.1, 17.5)]);
            }
        }
        Icono::Nota => {
            linea(&[(9.0, 18.0), (9.0, 6.0), (19.0, 4.0), (19.0, 16.0)]);
            for (x, y) in [(6.5, 18.0), (16.5, 16.0)] {
                pintor.circle_stroke(p(x, y), 2.5 * e, trazo);
            }
        }
        Icono::Pausa => {
            for x in [8.5, 15.5] {
                let palo = Rect::from_min_max(p(x - 1.6, 3.9), p(x + 1.6, 20.1));
                pintor.rect_filled(palo, CornerRadius::same((1.6 * e).round() as u8), color);
            }
        }
        Icono::Tocar => {
            pintor.add(PathShape::convex_polygon(vec![p(8.0, 5.0), p(19.0, 12.0), p(8.0, 19.0)], color, trazo));
        }
        Icono::Previa | Icono::Siguiente => {
            // La una es la otra en un espejo.
            let x = |x: f32| if matches!(que, Icono::Previa) { 24.0 - x } else { x };
            // En el orden que pide el relleno, también en el espejo.
            let mut punta = vec![p(x(6.0), 6.0), p(x(15.0), 12.0), p(x(6.0), 18.0)];
            if matches!(que, Icono::Previa) {
                punta.reverse();
            }
            pintor.add(PathShape::convex_polygon(punta, color, trazo));
            let palo = Rect::from_x_y_ranges(p(x(18.0) - 1.1, 0.0).x..=p(x(18.0) + 1.1, 0.0).x, p(0.0, 4.9).y..=p(0.0, 19.1).y);
            pintor.rect_filled(palo, CornerRadius::same(e.round() as u8), color);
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
        Icono::Usb => {
            linea(&[(12.0, 21.0), (12.0, 4.0)]);
            linea(&[(9.0, 7.0), (12.0, 3.0), (15.0, 7.0)]);
            linea(&[(12.0, 17.0), (7.0, 14.0), (7.0, 11.0)]);
            linea(&[(12.0, 14.0), (17.0, 11.0), (17.0, 8.0)]);
            pintor.circle_stroke(p(7.0, 10.0), 1.2 * e, trazo);
            caja(16.0, 6.0, 2.0, 2.0, 0.0);
        }
        Icono::Volver => linea(&[(14.0, 6.0), (8.0, 12.0), (14.0, 18.0)]),
        Icono::Seguir => linea(&[(10.0, 6.0), (16.0, 12.0), (10.0, 18.0)]),
        Icono::Info => {
            pintor.circle_stroke(centro, 8.5 * e, trazo);
            linea(&[(12.0, 11.0), (12.0, 16.0)]);
            linea(&[(12.0, 7.6), (12.0, 8.4)]);
        }
        Icono::Ruido => {
            for (x, medio) in [(4.0, 2.0), (8.0, 5.0), (12.0, 8.0), (16.0, 4.0), (20.0, 1.5)] {
                linea(&[(x, 12.0 - medio), (x, 12.0 + medio)]);
            }
        }
        Icono::Efecto => {
            // Una voz que sube cada vez más y se calla de golpe.
            let hitos = [(2.5, 12.0), (6.8, 6.5), (11.2, 18.0), (15.6, 3.5), (19.0, 12.0), (21.5, 12.0)];
            let onda = |i: u8| {
                let (tramo, u) = (usize::from(i / 8), f32::from(i % 8) / 8.0);
                let ((x0, y0), (x1, y1)) = (hitos[tramo], hitos[tramo + 1]);
                let sube = (1.0 - (u * std::f32::consts::PI).cos()) / 2.0;
                (x0 + (x1 - x0) * u, y0 + (y1 - y0) * sube)
            };
            let mut puntos: Vec<_> = (0..40).map(onda).collect();
            puntos.push(hitos[5]);
            linea(&puntos);
        }
        Icono::Conexion => {
            // Tres arcos sobre el mismo punto.
            for radio in [3.5f32, 7.8, 12.0] {
                let punto = |i: i8| {
                    let (sen, cos) = (f32::from(i) * 5.6f32).to_radians().sin_cos();
                    (12.0 + radio * sen, 18.6 - radio * cos)
                };
                linea(&(-8..=8).map(punto).collect::<Vec<_>>());
            }
            linea(&[(12.0, 18.9), (12.0, 19.7)]);
        }
        Icono::Idioma => {
            pintor.circle_stroke(centro, 9.0 * e, trazo);
            linea(&[(3.0, 12.0), (21.0, 12.0)]);
            for lado in [-1.0, 1.0] {
                let punto = |i: u8| {
                    let g = f32::from(i) / 16.0 * std::f32::consts::PI;
                    (12.0 + lado * 3.75 * g.sin(), 12.0 - 9.0 * g.cos())
                };
                linea(&(0..=16).map(punto).collect::<Vec<_>>());
            }
        }
        Icono::Letras => {
            linea(&[(2.0, 18.0), (7.2, 5.5), (12.4, 18.0)]);
            linea(&[(3.9, 13.6), (10.5, 13.6)]);
            pintor.circle_stroke(p(18.0, 14.6), 3.3 * e, trazo);
            linea(&[(21.3, 10.8), (21.3, 18.2)]);
        }
        Icono::Punto(propio) => {
            pintor.circle_filled(centro, 3.0, propio);
        }
    }
}
