//! Los dibujos de la voz: la luz, los hilos, las muestras y las frecuencias.

use std::f32::consts::{PI, TAU};

use eframe::egui::epaint::{PathShape, PathStroke, RectShape};
use eframe::egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, Id, Pos2, Rangef, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2, vec2,
};

use super::ondas::{HAZ, en_boton, hilo};
use super::piezas::{con_alfa, letra, texto, velo};
use super::parlante::SONIDO;
use super::senal::{Apagado, BANDAS, Desde, Estela, F0, F1, Sonido, Voz};
use crate::EN_PANTALLA;

const TONOS: [Color32; 3] =
    [Color32::from_rgb(206, 48, 30), Color32::from_rgb(247, 76, 0), Color32::from_rgb(255, 150, 40)];

/// El degradado de Rust en `x` (0 a 1).
pub fn tono(x: f32) -> Color32 {
    let (tramo, f) = if x < 0.5 { (0, x * 2.0) } else { (1, x * 2.0 - 1.0) };
    TONOS[tramo].lerp_to_gamma(TONOS[tramo + 1], f.clamp(0.0, 1.0))
}

/// Lado de la mancha de luz guardada como textura.
const HALO: usize = 128;

/// La mancha en blanco: llena en el centro, 0,38 a 0,55 del radio y nada en el
/// borde. Se crea una vez.
fn halo(ctx: &Context) -> TextureId {
    let id = Id::unique("halo");
    if let Some(textura) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return textura.id();
    }
    let medio = (HALO as f32 - 1.0) / 2.0;
    let pixeles = (0..HALO * HALO)
        .map(|i| {
            let d = vec2((i % HALO) as f32 - medio, (i / HALO) as f32 - medio).length() / medio;
            let a = if d < 0.55 { 1.0 - d / 0.55 * 0.62 } else { (1.0 - d).max(0.0) / 0.45 * 0.38 };
            Color32::from_white_alpha((a * 255.0).round() as u8)
        })
        .collect();
    let textura = ctx.load_texture("halo", ColorImage::new([HALO, HALO], pixeles), TextureOptions::LINEAR);
    let numero = textura.id();
    ctx.data_mut(|d| d.insert_temp(id, textura));
    numero
}

/// Una mancha de color que se desvanece hacia fuera, dentro de una caja de
/// esquinas redondeadas.
fn foco(ui: &Ui, dentro: Rect, redondez: u8, centro: Pos2, radios: (f32, f32), color: Color32, alfa: f32) {
    if alfa < 0.01 {
        return;
    }
    // Del centro de la textura al centro de su último punto.
    let k = 0.5 - 0.5 / HALO as f32;
    let uv = |p: Pos2| pos2(0.5 + (p.x - centro.x) / radios.0 * k, 0.5 + (p.y - centro.y) / radios.1 * k);
    let forma = RectShape::filled(dentro, CornerRadius::same(redondez), con_alfa(color, alfa))
        .with_texture(halo(ui.ctx()), Rect::from_min_max(uv(dentro.min), uv(dentro.max)));
    ui.painter().add(forma);
}

/// La luz blanca de abajo mientras un equipo oye al otro. `queda` la atenúa.
pub fn luz_sonido(ui: &Ui, rect: Rect, queda: f32) {
    let centro = pos2(rect.center().x, rect.min.y + rect.height() * 1.1);
    let radios = (rect.width() * 0.84, rect.height() * 0.5);
    foco(ui, rect, 7, centro, radios, SONIDO, 0.16 * queda);
}

/// La luz que responde a la voz. `parte` la atenúa (detrás de las cifras).
pub fn luz(ui: &Ui, rect: Rect, voz: &Voz, parte: f32) {
    let (w, h) = (rect.width(), rect.height());
    let queda = parte * voz.apagado.presente();
    let en = |y: f32| pos2(rect.center().x, rect.min.y + h * y);
    let (g, f, a) = (voz.graves, voz.fuerza, voz.agudos);
    // La escena tiene esquinas de 8; dentro de su borde quedan en 7.
    let mancha = |y: f32, radios: (f32, f32), color: Color32, alfa: f32| foco(ui, rect, 7, en(y), radios, color, alfa);
    mancha(1.04, (w * (0.6 + 0.5 * g), h * (0.22 + 0.28 * g)), TONOS[0], (g * 0.95).min(0.75) * queda);
    mancha(0.54, (w * (0.45 + 0.25 * f), h * (0.14 + 0.16 * f)), TONOS[1], (f * 0.42).min(0.34) * queda);
    mancha(0.02, (w * 0.6, h * 0.2), TONOS[2], (a * 0.6).min(0.45) * queda);
    if parte < 1.0 {
        return;
    }
    for anillo in &voz.anillos {
        let radios = vec2(w * (0.12 + 0.48 * anillo), h * (0.05 + 0.24 * anillo));
        let puntos = (0..64)
            .map(|i| {
                let (s, c) = (i as f32 / 64.0 * TAU).sin_cos();
                en(0.54) + vec2(c * radios.x, s * radios.y)
            })
            .collect();
        let color = con_alfa(TONOS[2], (1.0 - anillo) * 0.3 * queda);
        ui.painter().with_clip_rect(rect).add(PathShape::closed_line(puntos, Stroke::new(1.5, color)));
    }
}

/// El color del punto de luz que va delante de la señal.
const CHISPA: Color32 = Color32::from_rgb(255, 190, 120);

/// Un punto de luz de radio `radio` sobre una línea.
fn punto_de_luz(ui: &Ui, en: Pos2, radio: f32, color: Color32, alfa: f32) {
    let dentro = Rect::from_center_size(en, Vec2::splat(radio * 2.0));
    foco(ui, dentro, 0, en, (radio, radio), color, alfa);
}

/// La línea gris de `a` a `b`, a trazos si se da (largo, hueco). `sobre` es el
/// ancho que recorre la señal: la línea solo se ve donde la señal no está, y
/// al volver lleva una luz tenue en la punta.
#[allow(clippy::too_many_arguments)]
pub fn linea(ui: &Ui, a: Pos2, b: Pos2, sobre: Rangef, trazo: Stroke, rayas: Option<(f32, f32)>, apagado: &Apagado, desde: Desde) {
    let en = |x: f32| sobre.min + x * sobre.span();
    let regreso = apagado.regreso();
    for (de, hasta) in apagado.gris(desde) {
        if hasta <= de {
            continue;
        }
        let ventana = Rect::from_x_y_ranges(en(de)..=en(hasta), a.y - 3.0..=a.y + 3.0);
        // Se recorta la línea entera, así las rayas no se corren al crecer.
        let pintor = ui.painter().with_clip_rect(ventana.intersect(ui.clip_rect()));
        match rayas {
            Some((largo, hueco)) => {
                pintor.extend(Shape::dashed_line(&[a, b], trazo, largo, hueco));
            }
            None => {
                pintor.line_segment([a, b], trazo);
            }
        }
        let Some(t) = regreso else { continue };
        for punta in [de, hasta] {
            if punta > 0.0 && punta < 1.0 {
                let x = en(punta).clamp(a.x, b.x);
                punto_de_luz(ui, pos2(x, a.y), 10.0, Color32::from_rgb(210, 210, 210), 0.55 * (1.0 - t));
            }
        }
    }
}

/// Los hilos tumbados, a lo ancho de `rect`, con su línea de base.
pub fn hilos(ui: &Ui, rect: Rect, voz: &Voz, desde: Desde, sin_senal: bool) {
    let medio = rect.center().y;
    let (a, b) = (pos2(rect.min.x + 24.0, medio), pos2(rect.max.x - 24.0, medio));
    let trazo = Stroke::new(1.5, Color32::from_rgb(0x2e, 0x2e, 0x2e));
    linea(ui, a, b, rect.x_range(), trazo, sin_senal.then_some((4.0, 7.0)), &voz.apagado, desde);
    let apagado = voz.apagado;
    if apagado.p >= 1.0 {
        return;
    }
    let (a, b) = (pos2(rect.min.x, medio), pos2(rect.max.x, medio));
    trazar(ui, a, b, rect.height() / 2.0 - 8.0, voz, desde, 1.0);
    frente(ui, (a, b), &apagado, desde, CHISPA);
}

/// El frente de la limpieza: un punto de luz que recorre la línea.
fn frente(ui: &Ui, (a, b): (Pos2, Pos2), apagado: &Apagado, desde: Desde, color: Color32) {
    let f = apagado.p * 1.35 - 0.2;
    if f > 0.0 && f < 1.0 {
        let lugares: &[f32] = match desde {
            Desde::Celular => &[f],
            Desde::Pc => &[1.0 - f],
            Desde::Ambos => &[f / 2.0, 1.0 - f / 2.0],
        };
        for x in lugares {
            punto_de_luz(ui, a + (b - a) * *x, 14.0, color, (1.0 - apagado.p) * 0.9);
        }
    }
}

/// El haz del sonido, de `a` (donde suena) a `b`: entra, viaja y, al cortarlo,
/// se limpia desde la punta de quien lo cortó. Después vuelve la línea.
pub fn haz_sonido(ui: &Ui, a: Pos2, b: Pos2, alto: f32, sonido: &Sonido) {
    let (apagado, desde) = (sonido.apagado, sonido.desde);
    let trazo = Stroke::new(1.5, Color32::from_rgb(0x33, 0x33, 0x33));
    linea(ui, a, b, Rangef::new(a.x, b.x), trazo, None, &apagado, desde);
    if apagado.p >= 1.0 {
        return;
    }
    let color = move |u: f32| con_alfa(SONIDO, apagado.en_punto(u, desde));
    haz(ui, a, b, alto, &sonido.estela, |u| apagado.en_punto(u, desde), color);
    if let Some((x, brillo)) = apagado.llegada() {
        punto_de_luz(ui, a + (b - a) * x, 16.0, SONIDO, brillo);
    }
    frente(ui, (a, b), &apagado, desde, SONIDO);
}

/// El haz de la voz, de `a` (el celular) a `b`. Lo nuevo entra por `a` y viaja
/// hacia `b`. Cortada la voz, se limpia desde el lado que cortó.
#[allow(clippy::too_many_arguments)]
pub fn trazar(ui: &Ui, a: Pos2, b: Pos2, alto: f32, voz: &Voz, desde: Desde, fuerte: f32) {
    let apagado = voz.apagado;
    let color = move |x: f32| con_alfa(tono(x), apagado.en_punto(x, desde) * fuerte);
    haz(ui, a, b, alto, &voz.estela, |u| apagado.en_punto(u, desde), color);
    if let Some((x, brillo)) = apagado.llegada() {
        punto_de_luz(ui, a + (b - a) * x, 16.0, CHISPA, brillo * fuerte);
    }
}

/// Los tres hilos de un haz, de `a` (donde suena) a `b`, cada uno con su halo.
/// `color` va según el punto del camino, de 0 a 1.
pub fn haz(
    ui: &Ui,
    a: Pos2,
    b: Pos2,
    alto: f32,
    estela: &Estela,
    cuanto: impl Fn(f32) -> f32,
    color: impl Fn(f32) -> Color32 + Copy + Send + Sync + 'static,
) {
    haz_de(ui, a, b, alto, estela, (0.0, 1.0), cuanto, color);
}

/// Como `haz`, solo con el trozo del camino que se diga: así un mismo haz sigue
/// al otro lado de algo. `cuanto` y `color` van según el camino entero.
#[allow(clippy::too_many_arguments)]
pub fn haz_de(
    ui: &Ui,
    a: Pos2,
    b: Pos2,
    alto: f32,
    estela: &Estela,
    (de, hasta): (f32, f32),
    cuanto: impl Fn(f32) -> f32,
    color: impl Fn(f32) -> Color32 + Copy + Send + Sync + 'static,
) {
    let del_todo = move |u: f32| de + (hasta - de) * u;
    let cuanto = |u: f32| cuanto(del_todo(u));
    let color = move |u: f32| color(del_todo(u));
    let largo = b - a;
    let cuadrado = largo.length_sq().max(1.0);
    // Primero los finos: el de graves queda encima.
    for (k, (grosor, alfa)) in HAZ.into_iter().enumerate().rev() {
        let puntos = hilo(a, b, alto, |u| estela.cuerda(k, del_todo(u)), cuanto);
        for (ancho, fuerza) in [(grosor * 3.5, alfa * 0.14), (grosor, alfa)] {
            let trazo = PathStroke::new_uv(ancho, move |_, p| {
                color(((p - a).dot(largo) / cuadrado).clamp(0.0, 1.0)).gamma_multiply(fuerza)
            });
            ui.painter().add(PathShape::line(puntos.clone(), trazo));
        }
    }
}

/// La luz de las vistas del enlace: un foco naranja a la altura `eje` y otro
/// rojo abajo.
pub fn luz_enlace(ui: &Ui, rect: Rect, voz: &Voz, eje: f32) {
    let (w, h, f) = (rect.width(), rect.height(), voz.fuerza);
    let queda = voz.apagado.presente();
    let centro = pos2(rect.center().x, eje);
    // El bloque tiene esquinas de 12; dentro de su borde quedan en 11.
    foco(ui, rect, 11, centro, (w * (0.45 + 0.25 * f), h * (0.14 + 0.16 * f)), TONOS[1], (f * 0.42).min(0.34) * queda);
    let bajo = pos2(rect.center().x, rect.min.y + h * 1.04);
    foco(ui, rect, 11, bajo, (w * (0.55 + 0.3 * f), h * 0.24), TONOS[0], (f * 0.55).min(0.5) * queda);
}

/// Un punto del contorno de un cuadrado de medio lado `m` y esquinas de radio
/// `r`, con su normal. `s` va de 0 a 1 y empieza en el centro del lado derecho.
fn contorno(m: f32, r: f32, s: f32) -> (Vec2, Vec2) {
    let a = m - r;
    let arco = r * PI / 2.0;
    // Medio lado, esquina, lado, esquina, lado, esquina, lado, esquina, medio.
    let largos = [a, arco, 2.0 * a, arco, 2.0 * a, arco, 2.0 * a, arco, a];
    let mut s = s * largos.iter().sum::<f32>();
    let mut tramo = 0;
    while tramo < 8 && s > largos[tramo] {
        s -= largos[tramo];
        tramo += 1;
    }
    let curva = |cx: f32, cy: f32, desde: f32| {
        let (sen, cos) = (desde + s / r).sin_cos();
        (vec2(cx + r * cos, cy + r * sen), vec2(cos, sen))
    };
    match tramo {
        0 => (vec2(m, s), vec2(1.0, 0.0)),
        1 => curva(a, a, 0.0),
        2 => (vec2(a - s, m), vec2(0.0, 1.0)),
        3 => curva(-a, a, PI / 2.0),
        4 => (vec2(-m, a - s), vec2(-1.0, 0.0)),
        5 => curva(-a, -a, PI),
        6 => (vec2(-a + s, -m), vec2(0.0, -1.0)),
        7 => curva(a, -a, PI * 1.5),
        _ => (vec2(m, -a + s), vec2(1.0, 0.0)),
    }
}

/// El recuadro de un extremo del enlace. No se mueve: baila su borde, quieto
/// justo donde se une al hilo (`a_la_izquierda` si el hilo sale por ese lado).
pub fn recuadro(ui: &Ui, centro: Pos2, a_la_izquierda: bool, bandas: [f32; 3], voz: &Voz, baila: bool) {
    const MEDIO: f32 = 32.0;
    const RADIO: f32 = 16.0;
    let amplitud = bandas.into_iter().fold(0.0, f32::max);
    let caja = Rect::from_center_size(centro, vec2(MEDIO * 2.0, MEDIO * 2.0));
    let borde = Stroke::new(1.0, velo(0.14));
    ui.painter().rect(caja, CornerRadius::same(RADIO as u8), velo(0.05), borde, StrokeKind::Inside);
    let fuerza = (amplitud * 3.0).min(1.0);
    if fuerza < 0.02 {
        return;
    }
    let giro = if a_la_izquierda { -1.0 } else { 1.0 };
    let ondula = if baila { 6.0 } else { 0.0 };
    // Una línea nítida y su eco: con más, el borde se emborrona.
    for (desfase, alfa, grosor, sentido) in [(0.0, 1.0, 1.6, -1.0), (2.1, 0.4, 1.0, 1.0)] {
        let puntos: Vec<Pos2> = (0..192)
            .map(|i| {
                let u = i as f32 / 192.0;
                let (en, normal) = contorno(MEDIO, RADIO, u);
                let fase = desfase + sentido * voz.cuadro as f32 * 0.14;
                let en = en + normal * (ondula * (PI * u).sin() * en_boton(bandas, u, fase));
                centro + vec2(en.x * giro, en.y)
            })
            .collect();
        let capas: &[(f32, f32)] = if desfase == 0.0 { &[(6.0, 0.12), (grosor, alfa)] } else { &[(grosor, alfa)] };
        for &(ancho, alfa) in capas {
            let (izquierda, total) = (caja.min.x, caja.width());
            let trazo = PathStroke::new_uv(ancho, move |_, p| {
                con_alfa(tono(((p.x - izquierda) / total).clamp(0.0, 1.0)), alfa * fuerza)
            });
            ui.painter().add(PathShape::closed_line(puntos.clone(), trazo));
        }
    }
}

/// Las muestras que caben en `ms` milisegundos, como un osciloscopio.
pub fn muestras(ui: &Ui, rect: Rect, onda: &[f32; EN_PANTALLA], frecuencia: u32, ms: u32, voz: &Voz) -> usize {
    let n = EN_PANTALLA;
    let cuantas = (frecuencia as usize * ms as usize / 1000).clamp(2, n);
    let mut ini = n - cuantas;
    if ms < 100 {
        // Se engancha en el golpe más alto reciente, así la figura no salta.
        let cima = (n.saturating_sub(1600)..n - cuantas).max_by(|a, b| onda[*a].total_cmp(&onda[*b])).unwrap_or(ini);
        ini = cima.saturating_sub(cuantas / 4).min(n - cuantas);
    }
    let tramo = &onda[ini..ini + cuantas];
    let pico = tramo.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let mut tope = 1.0f32;
    while tope / 2.0 >= pico && tope > 1.0 / 64.0 {
        tope /= 2.0;
    }
    let vigor = voz.apagado.presente();
    let medio = rect.center().y;
    let y = |v: f32| medio - v * vigor / tope * (rect.height() / 2.0 - 9.0);
    let x = |i: usize| rect.min.x + i as f32 / (cuantas - 1) as f32 * rect.width();
    let pintor = ui.painter().with_clip_rect(rect);
    for v in [1.0, 0.0, -1.0] {
        pintor.hline(rect.x_range(), medio - v * (rect.height() / 2.0 - 9.0), Stroke::new(1.0, velo(0.1)));
    }
    let color = if voz.apagado.p > 0.7 { Color32::from_rgb(0x55, 0x55, 0x55) } else { TONOS[1] };
    if ms == 100 {
        let columnas = rect.width() as usize;
        for px in 0..columnas {
            let (a, b) = (px * cuantas / columnas, (px + 1) * cuantas / columnas);
            let (min, max) = tramo[a..b.max(a + 1)].iter().fold((1.0f32, -1.0f32), |(i, s), &m| (i.min(m), s.max(m)));
            pintor.vline(rect.min.x + px as f32 + 0.5, y(max)..=y(min) + 1.0, Stroke::new(1.0, color));
        }
    } else {
        let puntos: Vec<Pos2> = tramo.iter().enumerate().map(|(i, &m)| pos2(x(i), y(m))).collect();
        if ms == 1 {
            for p in &puntos {
                pintor.vline(p.x, p.y.min(medio)..=p.y.max(medio), Stroke::new(1.0, con_alfa(TONOS[1], 0.45)));
            }
        }
        let trazo = if ms == 1 { velo(0.55) } else { color };
        pintor.add(Shape::line(puntos.clone(), Stroke::new(1.5, trazo)));
        if ms == 1 {
            for p in puntos {
                pintor.circle_filled(p, 2.4, TONOS[2]);
            }
        }
    }
    let gris = Color32::from_rgb(0x8a, 0x8a, 0x8a);
    let alto = (tope * 32767.0).round() as i32;
    texto(ui, rect.left_top() + vec2(2.0, 0.0), Align2::LEFT_TOP, &format!("+{alto}"), letra(10.5), gris);
    texto(ui, rect.left_bottom() + vec2(2.0, 0.0), Align2::LEFT_BOTTOM, &format!("−{alto}"), letra(10.5), gris);
    cuantas
}

pub fn espectro(ui: &Ui, rect: Rect, voz: &Voz) {
    let base = rect.max.y - 16.0;
    let ancho = rect.width() / BANDAS as f32;
    let vigor = voz.apagado.presente();
    for (b, valor) in voz.bandas.iter().enumerate() {
        let alto = (valor * vigor * (rect.height() - 18.0)).max(2.0);
        let x = rect.min.x + b as f32 * ancho;
        let barra = Rect::from_min_max(pos2(x + 1.0, base - alto), pos2(x + ancho - 1.0, base));
        ui.painter().rect_filled(barra, CornerRadius::ZERO, tono((b as f32 + 0.5) / BANDAS as f32));
    }
    let gris = Color32::from_rgb(0x8a, 0x8a, 0x8a);
    for (f, nombre) in [(100.0f32, "100 Hz"), (300.0, "300"), (1000.0, "1 kHz"), (3000.0, "3 kHz"), (10000.0, "10 kHz")] {
        let x = (f / F0).ln() / (F1 / F0).ln() * rect.width();
        texto(ui, pos2(rect.min.x + x.max(18.0), rect.max.y), Align2::CENTER_BOTTOM, nombre, letra(10.5), gris);
    }
}
