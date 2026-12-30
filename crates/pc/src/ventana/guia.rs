//! La primera vez: emparejar, y qué revisar si no conecta.

use std::time::{Duration, Instant};

use eframe::egui::{Align, Align2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::sesion::NoEntro;
use qrcode::{Color, QrCode};

use super::piezas::{self, BUENA, MEDIA, SUAVE, TEXTO, Tono, VOZ, letra, negrita, parrafo, texto, velo};
use super::textos::Textos;
use super::Ventana;
use crate::motor::{FalloCodigo, Orden, VIGENCIA_QR, Vista};

pub(super) const DESCARGAS: &str = "https://github.com/dithmarpatpar300-lgtm/RustWaves/releases";
pub(super) const RECORRIDO: &str = "https://github.com/dithmarpatpar300-lgtm/RustWaves#readme";

/// Abre una dirección en el navegador de la persona.
pub(super) fn abrir_web(direccion: &str) {
    crate::plataforma::abrir_enlace(direccion);
}

/// Cómo va un paso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Estado {
    Pendiente,
    Hecho,
    Falta,
}

/// El número de un paso de «Cómo configurarlo»: en gris, y claro en el que se
/// mira.
pub(super) fn numero_de(ui: &Ui, centro: Pos2, n: usize, estado: Estado, aqui: bool) {
    if estado != Estado::Pendiente {
        return numero(ui, centro, n, estado);
    }
    let (borde, color) = if aqui { (0xe6, TEXTO) } else { (0x5c, Color32::from_rgb(0xcf, 0xcf, 0xcf)) };
    ui.painter().circle_stroke(centro, 12.5, Stroke::new(1.0, Color32::from_gray(borde)));
    texto(ui, centro, Align2::CENTER_CENTER, &n.to_string(), letra(12.5), color);
}

/// El círculo con el número del paso; con palomita si ya está.
fn numero(ui: &Ui, centro: Pos2, n: usize, estado: Estado) {
    let color = match estado {
        Estado::Pendiente => VOZ,
        Estado::Hecho => BUENA,
        Estado::Falta => MEDIA,
    };
    if estado == Estado::Hecho {
        ui.painter().circle_filled(centro, 13.0, color);
        palomita(ui, centro, Color32::BLACK);
    } else {
        ui.painter().circle_stroke(centro, 12.5, Stroke::new(1.0, color));
        texto(ui, centro, Align2::CENTER_CENTER, &n.to_string(), letra(12.5), color);
    }
}

fn palomita(ui: &Ui, centro: Pos2, color: Color32) {
    let puntos = [vec2(-5.0, 0.0), vec2(-1.5, 3.5), vec2(5.0, -3.5)].map(|d| centro + d);
    ui.painter().add(Shape::line(puntos.to_vec(), Stroke::new(2.0, color)));
}

/// Número, título y detalle. Devuelve dónde acaba.
fn paso(ui: &Ui, x: f32, y: f32, ancho: f32, n: usize, que: (&str, &str), estado: Estado) -> f32 {
    numero(ui, pos2(x + 13.0, y + 13.0), n, estado);
    texto(ui, pos2(x + 38.0, y + 9.0), Align2::LEFT_CENTER, que.0, negrita(14.0), TEXTO);
    let color = if estado == Estado::Falta { MEDIA } else { SUAVE };
    let alto = parrafo(ui, pos2(x + 38.0, y + 19.0), ancho - 38.0, que.1, letra(12.5), color);
    y + (19.0 + alto).max(26.0)
}

pub(super) fn codigo(ui: &Ui, caja: Rect, contenido: &str) {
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

/// El hueco punteado que ocupa el sitio del código, con el porqué.
pub(super) fn sin_codigo(ui: &Ui, caja: Rect, que: &str) {
    let esquinas = [caja.left_top(), caja.right_top(), caja.right_bottom(), caja.left_bottom(), caja.left_top()];
    ui.painter().extend(Shape::dashed_line(&esquinas, Stroke::new(1.0, velo(0.25)), 5.0, 4.0));
    let mut trabajo = piezas::trabajo(que, letra(13.0), MEDIA, 176.0);
    trabajo.halign = Align::Center;
    let galera = ui.painter().layout_job(trabajo);
    ui.painter().galley(pos2(caja.center().x, caja.center().y - galera.size().y / 2.0), galera, MEDIA);
}

/// Lo que queda: la barra, con `en` en medio de lo alto, y debajo su renglón.
pub(super) fn tiempo(ui: &Ui, en: Pos2, parte: f32, linea: &str) {
    let barra = Rect::from_min_size(en - vec2(104.0, 0.0), vec2(208.0, 4.0));
    ui.painter().rect_filled(barra, CornerRadius::same(2), Color32::from_rgb(0x22, 0x22, 0x22));
    let llena = Rect::from_min_size(barra.min, vec2(208.0 * parte.min(1.0), 4.0));
    ui.painter().rect_filled(llena, CornerRadius::same(2), VOZ);
    texto(ui, en + vec2(0.0, 22.0), Align2::CENTER_CENTER, linea, letra(12.5), SUAVE);
}

/// Por qué no entró el que leyó el código, mientras el nuevo esté a la vista: vencido
/// ya no sería nuevo.
fn por_que_no_entro(v: &Vista) -> Option<NoEntro> {
    let nuevo = v.invitacion.as_ref().is_some_and(|(_, vence)| *vence > Instant::now());
    v.no_entro.filter(|_| nuevo && !v.sin_red && v.codigo_fallido.is_none())
}

impl Ventana {
    pub(super) fn emparejar(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let izq = Rect::from_min_size(cuerpo.min, vec2(320.0, cuerpo.height()));
        let der = Rect::from_min_max(pos2(izq.max.x + 8.0, cuerpo.min.y), cuerpo.max);
        let borde = Stroke::new(1.0, piezas::FILO);
        ui.painter().rect(izq, CornerRadius::same(8), Color32::BLACK, borde, StrokeKind::Inside);
        piezas::tarjeta(ui, der);
        if let Some(quien) = &v.pregunta {
            return self.pedir_numero(ui, izq, der, t, quien);
        }
        self.codigo_o_porque(ui, izq, t, v);

        let (x, ancho) = (der.min.x + 26.0, der.width() - 52.0);
        let titulo = if self.no_conecta { t.guia.revisa } else { t.guia.emparejar };
        texto(ui, pos2(x, der.min.y + 32.0), Align2::LEFT_CENTER, titulo, negrita(20.0), TEXTO);
        let mut y = der.min.y + 74.0;
        if self.no_conecta {
            for (i, que) in t.guia.revisiones.into_iter().enumerate() {
                y = paso(ui, x, y, ancho, i + 1, que, Estado::Pendiente) + 18.0;
            }
        } else {
            if let Some(por) = por_que_no_entro(v) {
                let (en, que) = (pos2(x, der.min.y + 45.0), t.guia.numero.no_entro(por));
                let alto = piezas::lineas(ui, en, ancho, que, (letra(13.0), 18.0), MEDIA, Align::Min);
                // El que ocupa dos renglones baja los pasos 16.
                y += if alto > 27.0 { alto - 20.0 } else { 0.0 };
            } else {
                texto(ui, pos2(x, der.min.y + 54.0), Align2::LEFT_CENTER, t.guia.una_vez, letra(13.0), SUAVE);
            }
            self.pasos_de_emparejar(ui, x, y, ancho, t, v);
        }

        // El pie: volver, si ya hay alguien emparejado, y las dos ayudas.
        let pie = der.max.y - 24.0;
        let mut izquierda = x;
        if !v.conocidos.is_empty() {
            let zona = Rect::from_min_size(pos2(x, pie - 17.0), vec2(80.0, 34.0));
            if piezas::boton(ui, "volver", zona, t.volver, Tono::Normal) {
                self.fuente.ordenar(Orden::Entendido);
            }
            izquierda = zona.max.x + 14.0;
        }
        let cambiar = if self.no_conecta { t.guia.volver_pasos } else { t.guia.no_conecta };
        if piezas::enlace(ui, "no-conecta", pos2(izquierda, pie), Align2::LEFT_CENTER, cambiar) {
            self.no_conecta = !self.no_conecta;
        }
        if piezas::enlace(ui, "recorrido", pos2(x + ancho, pie), Align2::RIGHT_CENTER, t.guia.recorrido) {
            abrir_web(RECORRIDO);
        }
    }

    fn pasos_de_emparejar(&mut self, ui: &mut Ui, x: f32, mut y: f32, ancho: f32, t: &Textos, v: &Vista) {
        let (red, estado) = match (v.sin_red, v.varias_redes) {
            (true, _) => (t.guia.sin_red, Estado::Falta),
            (false, true) => ((t.guia.red_lista.0, t.redes), Estado::Hecho),
            (false, false) => (t.guia.red_lista, Estado::Hecho),
        };
        y = paso(ui, x, y, ancho, 1, red, estado) + 18.0;
        y = paso(ui, x, y, ancho, 2, t.guia.la_app, Estado::Pendiente) + 2.0;
        if piezas::enlace(ui, "descargas", pos2(x + 38.0, y + 8.0), Align2::LEFT_CENTER, "github.com/…/releases") {
            abrir_web(DESCARGAS);
        }
        y += 34.0;
        y = paso(ui, x, y, ancho, 3, t.guia.leer, Estado::Pendiente) + 18.0;
        paso(ui, x, y, ancho, 4, t.guia.numero.paso, Estado::Pendiente);
    }

    /// La columna del código: el QR con lo que le queda, o por qué no hay.
    fn codigo_o_porque(&mut self, ui: &mut Ui, izq: Rect, t: &Textos, v: &Vista) {
        let x = izq.center().x;
        let caja = Rect::from_center_size(pos2(x, izq.min.y + 176.0), vec2(208.0, 208.0));
        if v.sin_red {
            sin_codigo(ui, caja, t.guia.qr_sin_red);
            return;
        }
        if let Some(fallo) = v.codigo_fallido {
            let que = match fallo {
                FalloCodigo::Guardar => t.fallo_guardar,
                FalloCodigo::Crear => t.fallo_crear,
            };
            sin_codigo(ui, caja, que);
            let zona = Rect::from_center_size(pos2(x, caja.max.y + 34.0), vec2(180.0, 36.0));
            if piezas::boton(ui, "otro-codigo", zona, t.crear, Tono::Principal) {
                self.fuente.ordenar(Orden::Invitar);
            }
            return;
        }
        if let Some((contenido, vence)) = &v.invitacion {
            self.con_codigo(ui, caja, t, contenido, *vence);
        }
    }

    fn con_codigo(&mut self, ui: &mut Ui, caja: Rect, t: &Textos, contenido: &str, vence: Instant) {
        let x = caja.center().x;
        let queda = vence.saturating_duration_since(Instant::now());
        if queda.is_zero() {
            ui.painter().rect_filled(caja, CornerRadius::same(10), velo(0.06));
            texto(ui, caja.center(), Align2::CENTER_CENTER, t.vencido, letra(14.0), SUAVE);
        } else {
            codigo(ui, caja, contenido);
            // El reloj avanza de segundo en segundo.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let segundos = queda.as_secs();
        let (antes, despues) = t.guia.sirve;
        let linea = format!("{antes} {}:{:02} {despues}", segundos / 60, segundos % 60);
        tiempo(ui, pos2(x, caja.max.y + 14.0), queda.as_secs_f32() / VIGENCIA_QR.as_secs_f32(), &linea);
        if piezas::enlace(ui, "nuevo", pos2(x, caja.max.y + 60.0), Align2::CENTER_CENTER, t.crear) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }

    /// Arriba, en qué momento de la primera vez se está.
    pub(super) fn momentos(&self, ui: &Ui, mut x: f32, medio: f32, t: &Textos, v: &Vista) {
        let aqui = usize::from(!v.sin_red);
        for (i, nombre) in t.guia.momentos.into_iter().enumerate() {
            let (color, fuente) = match i.cmp(&aqui) {
                std::cmp::Ordering::Less => (BUENA, letra(12.0)),
                std::cmp::Ordering::Equal => (TEXTO, negrita(12.0)),
                std::cmp::Ordering::Greater => (SUAVE, letra(12.0)),
            };
            let que = if i < aqui { nombre.to_string() } else { format!("{} {nombre}", i + 1) };
            let galera = piezas::galera(ui, &que, fuente, color);
            let marca = if i < aqui { 16.0 } else { 0.0 };
            let caja = Rect::from_min_size(pos2(x, medio - 12.0), vec2(galera.size().x + marca + 20.0, 24.0));
            if i == aqui {
                ui.painter().rect_stroke(caja, CornerRadius::same(12), Stroke::new(1.0, VOZ), StrokeKind::Inside);
            }
            if i < aqui {
                palomita(ui, pos2(caja.min.x + 15.0, medio), color);
            }
            ui.painter().galley(pos2(caja.min.x + 10.0 + marca, medio - galera.size().y / 2.0), galera, color);
            x = caja.max.x + 6.0;
        }
    }
}
