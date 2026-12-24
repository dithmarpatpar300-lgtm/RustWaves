//! Las dos pantallas que guían: emparejar y cómo se usa.

use std::time::{Duration, Instant};

use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Align2, Color32, CornerRadius, FontId, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use qrcode::{Color, QrCode};

use super::lado::{huella_corta, nombre};
use super::piezas::{self, Icono, MEDIA, SUAVE, TEXTO, Tono, VOZ, letra, negrita, parrafo, texto, velo};
use super::textos::Textos;
use super::Ventana;
use crate::motor::{FalloCodigo, Orden, VIGENCIA_QR, Vista};

const AUTOR: &str = "dithmarpatpar300-lgtm";
const WEB: &str = "https://github.com/dithmarpatpar300-lgtm";

/// El código a la izquierda y lo que hay que leer a la derecha.
fn paneles(ui: &Ui, cuerpo: Rect) -> (Rect, Rect) {
    let izq = Rect::from_min_size(cuerpo.min, vec2(320.0, cuerpo.height()));
    let der = Rect::from_min_max(pos2(izq.max.x + 8.0, cuerpo.min.y), cuerpo.max);
    let borde = Stroke::new(1.0, piezas::FILO);
    ui.painter().rect(izq, CornerRadius::same(8), Color32::BLACK, borde, StrokeKind::Inside);
    piezas::tarjeta(ui, der);
    (izq, der)
}

/// Tres pasos numerados. Devuelve dónde acaban.
fn pasos(ui: &Ui, x: f32, mut y: f32, ancho: f32, lineas: [&str; 3]) -> f32 {
    for (i, linea) in lineas.into_iter().enumerate() {
        let galera = ui.painter().layout(linea.to_string(), letra(14.0), TEXTO, ancho - 40.0);
        let alto = galera.size().y.max(28.0);
        let centro = pos2(x + 14.0, y + alto / 2.0);
        ui.painter().circle_stroke(centro, 13.5, Stroke::new(1.0, VOZ));
        texto(ui, centro, Align2::CENTER_CENTER, &(i + 1).to_string(), letra(13.0), VOZ);
        ui.painter().galley(pos2(x + 40.0, y + (alto - galera.size().y) / 2.0), galera, TEXTO);
        y += alto + 14.0;
    }
    y
}

fn codigo(ui: &Ui, caja: Rect, contenido: &str) {
    ui.painter().rect_filled(caja, CornerRadius::same(10), Color32::WHITE);
    let Ok(qr) = QrCode::new(contenido) else { return };
    let lado = qr.width();
    let puntos = ui.ctx().pixels_per_point();
    // Módulos de píxeles enteros: la cámara lee mejor los bordes limpios.
    let modulo = ((caja.width() - 24.0) * puntos / lado as f32).floor() / puntos;
    let origen = caja.center() - vec2(modulo, modulo) * lado as f32 / 2.0;
    let origen = pos2((origen.x * puntos).round() / puntos, (origen.y * puntos).round() / puntos);
    for (i, color) in qr.to_colors().into_iter().enumerate() {
        if color == Color::Dark {
            let en = origen + vec2((i % lado) as f32, (i / lado) as f32) * modulo;
            ui.painter().rect_filled(Rect::from_min_size(en, vec2(modulo, modulo)), CornerRadius::ZERO, Color32::BLACK);
        }
    }
}

/// El celular que acaba de entrar.
fn emparejado(ui: &Ui, izq: Rect, t: &Textos, v: &Vista) {
    let centro = izq.center();
    ui.painter().circle(centro - vec2(0.0, 52.0), 46.0, piezas::con_alfa(VOZ, 0.16), Stroke::new(1.0, VOZ));
    piezas::icono(ui, Icono::Celular, centro - vec2(0.0, 52.0), 44.0, VOZ);
    let titulo = format!("{} {}", nombre(v, t), t.listo_titulo);
    texto(ui, centro + vec2(0.0, 24.0), Align2::CENTER_CENTER, &titulo, negrita(18.0), TEXTO);
    if let Some(huella) = huella_corta(v) {
        let linea = format!("{} {huella}", t.huella);
        texto(ui, centro + vec2(0.0, 50.0), Align2::CENTER_CENTER, &linea, letra(13.0), SUAVE);
    }
}

/// Qué es RustWaves, qué versión y quién lo hizo.
fn acerca(ui: &Ui, izq: Rect, t: &Textos) {
    let c = izq.center();
    let en = |dy: f32| pos2(c.x, c.y + dy);
    let linea = |dy: f32, que: &str, fuente: FontId, color: Color32| {
        texto(ui, en(dy), Align2::CENTER_CENTER, que, fuente, color);
    };
    piezas::hilo_min(ui, en(-97.0), 72.0, VOZ);
    linea(-35.0, "RustWaves", negrita(20.0), TEXTO);
    linea(-10.0, &format!("{} {}", t.version, env!("CARGO_PKG_VERSION")), letra(13.0), SUAVE);
    linea(8.0, t.libre, letra(13.0), SUAVE);
    piezas::raya(ui, c.x - 80.0..=c.x + 80.0, c.y + 40.0);
    linea(72.0, t.hecho_por, letra(13.0), SUAVE);
    linea(97.0, AUTOR, negrita(16.0), TEXTO);

    let galera = ui.painter().layout_no_wrap(WEB.trim_start_matches("https://").to_string(), letra(13.0), TEXTO);
    let rect = Align2::CENTER_CENTER.anchor_size(en(123.0), galera.size());
    let (tocado, encima) = piezas::zona(ui, "web", rect.expand(4.0));
    ui.painter().galley(rect.min, galera, TEXTO);
    ui.painter().hline(rect.x_range(), rect.max.y, Stroke::new(1.0, velo(if encima { 1.0 } else { 0.4 })));
    if tocado {
        // Windows abre la dirección en el navegador de la persona.
        let _ = std::process::Command::new("explorer").arg(WEB).spawn();
    }
}

impl Ventana {
    pub(super) fn emparejar(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let (izq, der) = paneles(ui, cuerpo);
        match (v.codigo_fallido, &v.invitacion) {
            (Some(fallo), _) => self.sin_codigo(ui, izq, t, fallo),
            (None, Some((contenido, vence))) => self.con_codigo(ui, izq, t, contenido, *vence),
            (None, None) => {}
        }

        let (x, ancho) = (der.min.x + 26.0, der.width() - 52.0);
        texto(ui, pos2(x, der.min.y + 66.0), Align2::LEFT_CENTER, t.emp_titulo, negrita(20.0), TEXTO);
        let alto = parrafo(ui, pos2(x, der.min.y + 86.0), ancho, t.emp_sub, letra(13.0), SUAVE);
        let y = pasos(ui, x, der.min.y + 86.0 + alto + 18.0, ancho, [t.p1, t.p2, t.p3]);
        let alto = parrafo(ui, pos2(x, y + 4.0), ancho, t.emp_nota, letra(13.0), SUAVE);
        if v.varias_redes {
            parrafo(ui, pos2(x, y + alto + 14.0), ancho, t.redes, letra(13.0), MEDIA);
        }
        if !v.conocidos.is_empty() {
            let zona = Rect::from_min_size(pos2(x, der.max.y - 58.0), vec2(96.0, 34.0));
            if piezas::boton(ui, "volver", zona, t.volver, Tono::Normal) {
                self.fuente.ordenar(Orden::Entendido);
            }
        }
    }

    /// En el sitio del código, por qué no lo hay.
    fn sin_codigo(&mut self, ui: &mut Ui, izq: Rect, t: &Textos, fallo: FalloCodigo) {
        let caja = Rect::from_center_size(pos2(izq.center().x, izq.min.y + 188.0), vec2(208.0, 208.0));
        let esquinas = [caja.left_top(), caja.right_top(), caja.right_bottom(), caja.left_bottom(), caja.left_top()];
        ui.painter().extend(Shape::dashed_line(&esquinas, Stroke::new(1.0, velo(0.25)), 5.0, 4.0));
        let que = match fallo {
            FalloCodigo::Guardar => t.fallo_guardar,
            FalloCodigo::Crear => t.fallo_crear,
        };
        let mut trabajo = LayoutJob::simple(que.to_string(), letra(14.0), MEDIA, 176.0);
        trabajo.halign = Align::Center;
        let galera = ui.painter().layout_job(trabajo);
        ui.painter().galley(pos2(caja.center().x, caja.center().y - galera.size().y / 2.0), galera, MEDIA);
        let zona = Rect::from_center_size(pos2(caja.center().x, caja.max.y + 34.0), vec2(180.0, 36.0));
        if piezas::boton(ui, "otro-codigo", zona, t.crear, Tono::Principal) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }

    fn con_codigo(&mut self, ui: &mut Ui, izq: Rect, t: &Textos, contenido: &str, vence: Instant) {
        let x = izq.center().x;
        let queda = vence.saturating_duration_since(Instant::now());

        let caja = Rect::from_center_size(pos2(x, izq.min.y + 164.0), vec2(208.0, 208.0));
        if queda.is_zero() {
            ui.painter().rect_filled(caja, CornerRadius::same(10), velo(0.06));
            texto(ui, caja.center(), Align2::CENTER_CENTER, t.vencido, letra(14.0), SUAVE);
        } else {
            codigo(ui, caja, contenido);
            // El reloj avanza de segundo en segundo.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let barra = Rect::from_min_size(pos2(caja.min.x, caja.max.y + 14.0), vec2(208.0, 4.0));
        ui.painter().rect_filled(barra, CornerRadius::same(2), Color32::from_rgb(0x22, 0x22, 0x22));
        let parte = queda.as_secs_f32() / VIGENCIA_QR.as_secs_f32();
        let llena = Rect::from_min_size(barra.min, vec2(208.0 * parte.min(1.0), 4.0));
        ui.painter().rect_filled(llena, CornerRadius::same(2), VOZ);
        let segundos = queda.as_secs();
        let linea = format!("{} {}:{:02}", t.sirve, segundos / 60, segundos % 60);
        texto(ui, pos2(x, barra.max.y + 18.0), Align2::CENTER_CENTER, &linea, letra(13.0), SUAVE);
        if piezas::enlace(ui, "nuevo", pos2(x, barra.max.y + 42.0), Align2::CENTER_CENTER, t.crear) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }

    /// Cómo se usa. A la izquierda, el celular que se acaba de emparejar o,
    /// desde «?», qué es RustWaves y quién lo hizo.
    pub(super) fn listo(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let (izq, der) = paneles(ui, cuerpo);
        if v.recien {
            emparejado(ui, izq, t, v);
        } else {
            acerca(ui, izq, t);
        }

        let (x, ancho) = (der.min.x + 26.0, der.width() - 52.0);
        // Las dos columnas quedan centradas: se mide antes de dibujar.
        let medir = |que: &str, fuente: FontId| ui.painter().layout(que.to_string(), fuente, TEXTO, ancho).size().y;
        let lineas = [t.u1, t.u2, t.u3];
        let de_pasos: f32 = lineas
            .iter()
            .map(|l| ui.painter().layout(l.to_string(), letra(14.0), TEXTO, ancho - 40.0).size().y.max(28.0) + 14.0)
            .sum();
        let alto_total = 52.0 + de_pasos + 4.0 + medir(t.eco, letra(13.0)) + 22.0 + 36.0;
        let arriba = (der.center().y - alto_total / 2.0).round();

        texto(ui, pos2(x, arriba + 14.0), Align2::LEFT_CENTER, t.como, negrita(20.0), TEXTO);
        let y = pasos(ui, x, arriba + 52.0, ancho, lineas);
        let alto = parrafo(ui, pos2(x, y + 4.0), ancho, t.eco, letra(13.0), SUAVE);
        let zona = Rect::from_min_size(pos2(x, y + alto + 26.0), vec2(120.0, 36.0));
        if piezas::boton(ui, "entendido", zona, t.entendido, Tono::Principal) {
            self.ayuda = false;
            if v.recien {
                self.fuente.ordenar(Orden::Entendido);
            }
        }
    }
}
