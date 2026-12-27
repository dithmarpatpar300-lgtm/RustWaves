//! Las ventanas de instalar y quitar, según la maqueta 15. Solo dibujan el
//! `Estado` que les da la `Obra` y le mandan órdenes.

use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand, pos2, vec2,
};

use super::textos::Textos;
use super::{Cable, Fallo, Hecho, Motivo, Paso};
use crate::ventana::letras::{self, Letras, Muestra};
use crate::ventana::piezas::{
    self, BUENA, FILO, SUAVE, TEXTO, Tono, VOZ, boton, enlace, fuerte, letra, negrita, parrafo, texto, velo,
};
use crate::plataforma;
use crate::ventana::textos::Idioma;

pub const TAMANO: [f32; 2] = [480.0, 400.0];
const LICENCIA: &str = include_str!("../../../../LICENSE");
const CLARO: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);
const PENDIENTE: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
/// Unos 30 cuadros por segundo mientras algo se mueve.
const CUADRO: Duration = Duration::from_millis(33);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Elegir,
    Instalando { paso: Paso, bytes: u64, con_cable: bool },
    Hecho(Hecho),
    Fallo(Fallo),
    Quitar,
    Quitando,
    Quitado(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Instalar { cable: bool },
    Cancelar,
    Reintentar,
    Reiniciar,
    Abrir,
    Web,
    Desinstalar { datos: bool },
}

/// Quien hace el trabajo: el de verdad, o uno de mentira para las pruebas.
pub trait Obra {
    fn hay_cable(&self) -> bool;
    fn estado(&self) -> Estado;
    fn ordenar(&self, orden: Orden);
}

pub struct Ventana {
    obra: Box<dyn Obra>,
    mica: bool,
    idioma: Idioma,
    /// La casilla de la pantalla: el cable al instalar, los datos al quitar.
    marcada: bool,
    licencia: bool,
}

impl Ventana {
    pub fn nueva(cc: &eframe::CreationContext, obra: Box<dyn Obra>, idioma: Idioma) -> Ventana {
        letras::poner(&cc.egui_ctx, Letras::default(), Muestra::Nada);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
        Ventana::con(obra, idioma, plataforma::mica())
    }

    pub(super) fn con(obra: Box<dyn Obra>, idioma: Idioma, mica: bool) -> Ventana {
        // Al instalar la casilla nace marcada; al quitar, sin marcar.
        let marcada = obra.estado() == Estado::Elegir;
        Ventana { obra, mica, idioma, marcada, licencia: false }
    }

    /// Un cuadro entero. Aparte de `eframe`, así las pruebas lo pueden tocar.
    pub(super) fn dibujar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let estado = self.obra.estado();
        let t = self.idioma.instalador();
        if ctx.input(|i| i.viewport().close_requested()) && !self.puede_cerrar(&estado) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }

        let todo = ui.max_rect();
        let fondo = Color32::from_rgba_unmultiplied(30, 28, 30, if self.mica { 64 } else { 255 });
        ui.painter().rect(todo, CornerRadius::same(8), fondo, Stroke::new(1.0, velo(0.12)), StrokeKind::Inside);
        self.barra(ui, Rect::from_min_size(todo.min, vec2(todo.width(), 40.0)), t, &estado);

        let panel = Rect::from_min_max(pos2(todo.min.x + 8.0, todo.min.y + 40.0), todo.max - vec2(8.0, 8.0));
        ui.painter().rect(panel, CornerRadius::same(8), Color32::BLACK, Stroke::new(1.0, FILO), StrokeKind::Inside);
        let zona = panel.shrink2(vec2(20.0, 18.0));
        match &estado {
            Estado::Elegir if self.licencia => self.ver_licencia(ui, zona, t),
            Estado::Elegir => self.elegir(ui, zona, t),
            Estado::Instalando { paso: Paso::Cable, .. } => esperar(ui, zona, t),
            Estado::Instalando { paso, bytes, con_cable } => self.instalando(ui, zona, t, *paso, *bytes, *con_cable),
            Estado::Hecho(hecho) => self.hecho(ui, zona, t, *hecho),
            Estado::Fallo(fallo) => fallar(ui, zona, t, fallo),
            Estado::Quitar => self.quitar(ui, zona, t),
            Estado::Quitando => _ = titulo(ui, zona, t.quitando),
            Estado::Quitado(fallos) => quitado(ui, zona, t, fallos),
        }
        if matches!(estado, Estado::Instalando { .. } | Estado::Quitando) {
            ctx.request_repaint_after(CUADRO);
        }
    }

    /// A mitad de un paso que no se puede cortar, la ventana no se cierra; una
    /// descarga sí se cancela.
    fn puede_cerrar(&self, estado: &Estado) -> bool {
        match estado {
            Estado::Instalando { paso: Paso::Descarga, .. } => {
                self.obra.ordenar(Orden::Cancelar);
                false
            }
            Estado::Instalando { .. } | Estado::Quitando => false,
            _ => true,
        }
    }

    fn barra(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, estado: &Estado) {
        let mover = ui.interact(rect, egui::Id::unique("barra"), Sense::drag());
        if mover.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let medio = rect.center().y;
        piezas::hilo_min(ui, pos2(rect.min.x + 22.0, medio), 16.0, VOZ);
        let quitando = matches!(estado, Estado::Quitar | Estado::Quitando | Estado::Quitado(_));
        let nombre = if quitando { t.quitar_titulo } else { t.instalar_titulo };
        texto(ui, pos2(rect.min.x + 38.0, medio), Align2::LEFT_CENTER, nombre, letra(12.0), TEXTO);

        let cerrar = Rect::from_center_size(pos2(rect.max.x - 25.0, medio), vec2(38.0, 30.0));
        let (tocado, encima) = piezas::zona(ui, "cerrar", cerrar);
        if encima {
            ui.painter().rect_filled(cerrar, CornerRadius::same(5), Color32::from_rgb(0xc4, 0x2b, 0x1c));
        }
        let trazo = Stroke::new(1.0, if encima { TEXTO } else { SUAVE });
        let c = cerrar.center();
        ui.painter().line_segment([c - vec2(4.5, 4.5), c + vec2(4.5, 4.5)], trazo);
        ui.painter().line_segment([c - vec2(4.5, -4.5), c + vec2(4.5, -4.5)], trazo);
        if tocado {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        // El idioma se elige antes de empezar.
        if matches!(estado, Estado::Elegir | Estado::Quitar) {
            let zona = Rect::from_center_size(pos2(cerrar.min.x - 44.0, medio), vec2(72.0, 24.0));
            let opciones = ["ES", "EN"].map(|texto| piezas::Opcion { texto, icono: None });
            let elegida = usize::from(self.idioma == Idioma::En);
            if let Some(n) = piezas::selector(ui, "idioma", zona, &opciones, Some(elegida), true) {
                self.idioma = if n == 0 { Idioma::Es } else { Idioma::En };
            }
        }
    }

    fn elegir(&mut self, ui: &mut Ui, zona: Rect, t: &Textos) {
        let mut y = titulo(ui, zona, concat!("RustWaves ", env!("CARGO_PKG_VERSION")));
        y += parrafo(ui, pos2(zona.min.x, y), zona.width(), t.resumen, letra(13.5), SUAVE) + 14.0;

        let ya = self.obra.hay_cable();
        let (que, detalle) = if ya { (t.cable_ya, None) } else { (t.cable, Some(t.cable_que)) };
        let (abajo, toco) = casilla(ui, zona, y, que, detalle, self.marcada && !ya, !ya, 22.0);
        // El aviso de VB-Audio va siempre, esté o no el cable.
        let en = pos2(zona.min.x + 38.0, abajo - 16.0);
        let dicho = texto(ui, en, Align2::LEFT_CENTER, t.donationware, letra(12.0), SUAVE);
        if enlace(ui, "vb", pos2(dicho.max.x + 5.0, en.y), Align2::LEFT_CENTER, "www.vb-cable.com") {
            self.obra.ordenar(Orden::Web);
        } else if toco {
            self.marcada = !self.marcada;
        }

        let medio = zona.max.y - 18.0;
        let dicho = texto(ui, pos2(zona.min.x, medio), Align2::LEFT_CENTER, t.aceptas, letra(12.0), SUAVE);
        if enlace(ui, "licencia", pos2(dicho.max.x + 5.0, medio), Align2::LEFT_CENTER, t.licencia) {
            self.licencia = true;
        }
        if pie(ui, zona, &[("instalar", t.instalar, Tono::Principal)]) == Some("instalar") {
            self.obra.ordenar(Orden::Instalar { cable: self.marcada && !ya });
        }
    }

    fn ver_licencia(&mut self, ui: &mut Ui, zona: Rect, t: &Textos) {
        // No cabe entera: se desplaza, sin pasar por debajo del botón.
        let hueco = Rect::from_min_max(zona.min, pos2(zona.max.x, zona.max.y - 46.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(hueco), |ui| {
            egui::ScrollArea::vertical().max_height(hueco.height()).show(ui, |ui| {
                ui.label(egui::RichText::new(licencia_seguida()).size(11.5).color(SUAVE));
            });
        });
        if pie(ui, zona, &[("volver", t.volver, Tono::Normal)]) == Some("volver") {
            self.licencia = false;
        }
    }

    fn instalando(&mut self, ui: &mut Ui, zona: Rect, t: &Textos, paso: Paso, bytes: u64, con_cable: bool) {
        let mut y = titulo(ui, zona, t.instalando);
        let cual = match paso {
            Paso::Programa => 0,
            Paso::Cortafuegos => 1,
            Paso::Descarga => 2,
            Paso::Cable => 3,
        };
        let mut pasos = vec![t.paso_programa, t.paso_cortafuegos];
        if con_cable {
            pasos.extend([t.paso_descarga, (t.paso_cable, t.paso_cable)]);
        }
        for (i, (haciendo, hecho)) in pasos.into_iter().enumerate() {
            let que = if i < cual { hecho } else { haciendo };
            y += renglon(ui, pos2(zona.min.x, y), que, i.cmp(&cual));
        }
        if paso != Paso::Descarga {
            return;
        }
        y += 8.0;
        let total = super::CABLE.bytes;
        barra_de(ui, zona, y, 0.0, bytes as f32 / total as f32);
        let coma = |n: u64| {
            let cifra = format!("{:.1}", n as f64 / 1e6);
            if self.idioma == Idioma::Es { cifra.replace('.', ",") } else { cifra }
        };
        let cuanto = format!("{} {} {} MB · download.vb-audio.com", coma(bytes), t.de, coma(total));
        texto(ui, pos2(zona.min.x, y + 20.0), Align2::LEFT_CENTER, &cuanto, letra(12.0), SUAVE);
        if pie(ui, zona, &[("cancelar", t.cancelar, Tono::Normal)]) == Some("cancelar") {
            self.obra.ordenar(Orden::Cancelar);
        }
    }

    fn hecho(&mut self, ui: &mut Ui, zona: Rect, t: &Textos, hecho: Hecho) {
        let falta = match hecho.cable {
            Cable::Falta(Motivo::Descarga) => Some(t.falta_descarga),
            Cable::Falta(Motivo::Huella) => Some(t.falta_huella),
            Cable::Falta(Motivo::SinInstalar) => Some(t.falta_instalar),
            Cable::Falta(Motivo::Cancelado) => Some(t.falta_cancelado),
            Cable::Falta(Motivo::NoServido) => Some(t.falta_servir),
            Cable::Falta(Motivo::NoAbierto) => Some(t.falta_abrir),
            _ => None,
        };
        let mut y = titulo(ui, zona, if falta.is_some() { t.instalado } else { t.listo });
        let mut linea = |ui: &Ui, que: &str, color: Color32| {
            y += parrafo(ui, pos2(zona.min.x, y), zona.width(), que, letra(13.5), color) + 10.0;
        };
        match (hecho.cable, falta) {
            (_, Some(motivo)) => {
                linea(ui, motivo, TEXTO);
                linea(ui, t.sin_el, SUAVE);
            }
            (Cable::Instalado, _) => {
                linea(ui, t.reinicia, TEXTO);
                linea(ui, t.microfono, SUAVE);
            }
            (Cable::NoPedido, _) => linea(ui, t.sin_cable, TEXTO),
            _ => linea(ui, t.puesto, TEXTO),
        }
        if !hecho.cortafuegos {
            linea(ui, t.sin_regla, VOZ);
        }

        let botones: &[(&str, &str, Tono)] = if falta.is_some() {
            if enlace_boton(ui, zona, t.web) {
                self.obra.ordenar(Orden::Web);
            }
            &[("terminar", t.terminar, Tono::Normal), ("reintentar", t.reintentar, Tono::Principal)]
        } else if hecho.cable == Cable::Instalado {
            &[("terminar", t.mas_tarde, Tono::Normal), ("reiniciar", t.reiniciar, Tono::Principal)]
        } else {
            &[("terminar", t.terminar, Tono::Normal), ("abrir", t.abrir, Tono::Principal)]
        };
        let orden = match pie(ui, zona, botones) {
            Some("reintentar") => return self.obra.ordenar(Orden::Reintentar),
            Some("reiniciar") => Some(Orden::Reiniciar),
            Some("abrir") => Some(Orden::Abrir),
            Some(_) => None,
            None => return,
        };
        if let Some(orden) = orden {
            self.obra.ordenar(orden);
        }
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }

    fn quitar(&mut self, ui: &mut Ui, zona: Rect, t: &Textos) {
        let y = titulo(ui, zona, t.quitar);
        let detalle = Some(t.borrar_datos_que);
        let (abajo, toco) = casilla(ui, zona, y, t.borrar_datos, detalle, self.marcada, true, 0.0);
        if toco {
            self.marcada = !self.marcada;
        }
        parrafo(ui, pos2(zona.min.x, abajo + 14.0), zona.width(), t.cable_queda, letra(12.0), SUAVE);
        match pie(ui, zona, &[("cancelar", t.cancelar, Tono::Normal), ("quitar", t.desinstalar, Tono::Principal)]) {
            Some("quitar") => self.obra.ordenar(Orden::Desinstalar { datos: self.marcada }),
            Some(_) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }
}

impl eframe::App for Ventana {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.dibujar(ui);
    }
}

/// La licencia sin los cortes de línea del archivo, que aquí partirían mal.
fn licencia_seguida() -> String {
    let parrafos: Vec<String> = LICENCIA.replace('\r', "").split("\n\n").map(|p| p.replace('\n', " ")).collect();
    parrafos.join("\n\n").trim_end().to_string()
}

/// El título del panel. Devuelve dónde sigue.
fn titulo(ui: &Ui, zona: Rect, que: &str) -> f32 {
    texto(ui, zona.min, Align2::LEFT_TOP, que, negrita(20.0), TEXTO).max.y + 12.0
}

/// Una casilla con su explicación, en su recuadro. `sobra` deja sitio abajo.
/// Devuelve el borde de abajo y si se tocó.
#[allow(clippy::too_many_arguments)]
fn casilla(
    ui: &Ui,
    zona: Rect,
    y: f32,
    que: &str,
    detalle: Option<&str>,
    puesta: bool,
    activa: bool,
    sobra: f32,
) -> (f32, bool) {
    let x = zona.min.x + 38.0;
    let ancho = zona.max.x - 12.0 - x;
    let galera = |que: &str, fuente, color| piezas::galera_en(ui, que, fuente, color, ancho);
    let cabeza = galera(que, negrita(13.5), if activa { TEXTO } else { SUAVE });
    let cuerpo = detalle.map(|d| galera(d, letra(12.0), SUAVE));
    let alto = 22.0 + cabeza.size().y + cuerpo.as_ref().map_or(0.0, |c| c.size().y) + sobra;
    let rect = Rect::from_min_size(pos2(zona.min.x, y), vec2(zona.width(), alto));
    piezas::tarjeta(ui, rect);
    let toco = activa && piezas::zona(ui, "casilla", rect).0;

    let cuadro = Rect::from_min_size(pos2(zona.min.x + 12.0, y + 13.0), vec2(16.0, 16.0));
    let borde = Stroke::new(1.0, if puesta { CLARO } else { Color32::from_rgb(0x55, 0x55, 0x55) });
    let relleno = if puesta { CLARO } else { Color32::TRANSPARENT };
    ui.painter().rect(cuadro, CornerRadius::same(4), relleno, borde, StrokeKind::Inside);
    if puesta {
        let c = cuadro.center();
        let trazo = Stroke::new(2.0, Color32::BLACK);
        ui.painter().line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0)], trazo);
        ui.painter().line_segment([c + vec2(-1.0, 3.0), c + vec2(4.0, -3.0)], trazo);
    }
    let alto_cabeza = cabeza.size().y;
    ui.painter().galley(pos2(x, y + 11.0), cabeza, TEXTO);
    if let Some(cuerpo) = cuerpo {
        ui.painter().galley(pos2(x, y + 12.0 + alto_cabeza), cuerpo, SUAVE);
    }
    (rect.max.y, toco)
}

/// Un paso de la lista: hecho, en curso o por hacer. Devuelve su alto.
fn renglon(ui: &Ui, en: egui::Pos2, que: &str, cuando: std::cmp::Ordering) -> f32 {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let (punto, color) = match cuando {
        Less => (BUENA, TEXTO),
        Equal => (VOZ, TEXTO),
        Greater => (PENDIENTE, SUAVE),
    };
    let centro = en + vec2(4.0, 10.0);
    if cuando == Equal {
        ui.painter().circle_filled(centro, 7.0, piezas::con_alfa(VOZ, 0.25));
    }
    ui.painter().circle_filled(centro, 4.0, punto);
    texto(ui, en + vec2(18.0, 10.0), Align2::LEFT_CENTER, que, letra(13.5), color);
    26.0
}

/// La barra de avance: el tramo encendido va de `desde` a `hasta`, de 0 a 1.
fn barra_de(ui: &Ui, zona: Rect, y: f32, desde: f32, hasta: f32) {
    let via = Rect::from_min_size(pos2(zona.min.x, y), vec2(zona.width(), 6.0));
    ui.painter().rect_filled(via, CornerRadius::same(3), velo(0.14));
    let x = |a: f32| via.min.x + via.width() * a.clamp(0.0, 1.0);
    let llena = Rect::from_min_max(pos2(x(desde), via.min.y), pos2(x(hasta), via.max.y));
    ui.painter().rect_filled(llena, CornerRadius::same(3), VOZ);
}

fn esperar(ui: &mut Ui, zona: Rect, t: &Textos) {
    let mut y = titulo(ui, zona, t.sigue);
    y += parrafo(ui, pos2(zona.min.x, y), zona.width(), t.pulsa, letra(13.5), TEXTO) + 8.0;
    y += parrafo(ui, pos2(zona.min.x, y), zona.width(), t.esperamos, letra(13.5), SUAVE) + 14.0;
    // No se sabe cuánto falta: un tramo que va y viene.
    let fase = (ui.input(|i| i.time) / 2.4).fract() as f32;
    let en = (1.0 - (2.0 * fase - 1.0).abs()) * 0.66;
    barra_de(ui, zona, y, en, en + 0.34);
    y += 18.0;
    y += renglon(ui, pos2(zona.min.x, y), t.bajado, std::cmp::Ordering::Less);
    renglon(ui, pos2(zona.min.x, y), t.paso_cable, std::cmp::Ordering::Equal);
}

fn fallar(ui: &mut Ui, zona: Rect, t: &Textos, fallo: &Fallo) {
    let y = titulo(ui, zona, t.fallo);
    let motivo = match fallo {
        Fallo::PorMsi => t.por_msi,
        Fallo::Sistema(detalle) => detalle,
    };
    parrafo(ui, pos2(zona.min.x, y), zona.width(), motivo, letra(13.5), TEXTO);
    if pie(ui, zona, &[("cerrar", t.cerrar, Tono::Normal)]).is_some() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
}

fn quitado(ui: &mut Ui, zona: Rect, t: &Textos, fallos: &[String]) {
    let y = titulo(ui, zona, if fallos.is_empty() { t.quitado } else { t.quitado_mal });
    parrafo(ui, pos2(zona.min.x, y), zona.width(), &fallos.join("\n"), letra(12.0), SUAVE);
    if pie(ui, zona, &[("terminar", t.terminar, Tono::Principal)]).is_some() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
}

/// Los botones de abajo, a la derecha y en orden. Devuelve el que se tocó.
fn pie<'a>(ui: &Ui, zona: Rect, botones: &[(&'a str, &str, Tono)]) -> Option<&'a str> {
    let mut x = zona.max.x;
    let mut tocado = None;
    for &(id, que, tono) in botones.iter().rev() {
        let ancho = (piezas::ancho_de(ui, que, fuerte(14.0)) + 32.0).max(110.0);
        let rect = Rect::from_min_size(pos2(x - ancho, zona.max.y - 36.0), vec2(ancho, 36.0));
        if boton(ui, id, rect, que, tono) {
            tocado = Some(id);
        }
        x = rect.min.x - 8.0;
    }
    tocado
}

/// El botón que va solo, abajo a la izquierda.
fn enlace_boton(ui: &Ui, zona: Rect, que: &str) -> bool {
    let ancho = piezas::ancho_de(ui, que, letra(14.0)) + 28.0;
    let rect = Rect::from_min_size(pos2(zona.min.x, zona.max.y - 36.0), vec2(ancho, 36.0));
    boton(ui, "web", rect, que, Tono::Normal)
}

#[cfg(test)]
#[path = "toques.rs"]
mod toques;
