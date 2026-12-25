//! «Cómo configurarlo»: a la izquierda, por dónde pasa el sonido y qué hacer
//! ahora; a la derecha, los pasos según lo que se quiera hacer.

use std::time::{Duration, Instant};

use eframe::egui::{
    Align, Align2, Color32, CornerRadius, Id, Rect, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use super::guia::{Estado, abrir_web, numero_de};
use super::pasos::{self, Cadena, Mando, Paso, Tema};
use super::piezas::{self, Icono, MEDIA, Opcion, SUAVE, TEXTO, VOZ, ancho_de, boton_chico, letra, negrita, texto, velo};
use super::sitios::Pagina;
use super::textos::Textos;
use super::{Momento, Ventana, cadena, llegada, parlante};
use crate::motor::{Orden, Vista};
use crate::plataforma::animaciones;
use crate::{CABLE_SALIDA, plataforma};

const CABLE_WEB: &str = "https://vb-audio.com/Cable/";
/// Lo que mide cada paso de la lista.
const FILA: f32 = 60.0;
/// Lo que tarda la marca en pasar de un paso a otro.
const PASA: f32 = 0.22;

/// La tarjeta negra de la izquierda en la ayuda y en «Acerca de».
pub(super) fn izquierda(ui: &Ui, cuerpo: Rect) -> Rect {
    let rect = Rect::from_min_size(cuerpo.min, vec2(464.0, cuerpo.height()));
    let borde = Stroke::new(1.0, piezas::FILO);
    ui.painter().rect(rect, CornerRadius::same(8), Color32::BLACK, borde, StrokeKind::Inside);
    rect
}

/// La columna de la derecha.
pub(super) fn derecha(cuerpo: Rect) -> Rect {
    Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max)
}

impl Ventana {
    /// Cómo está configurado y qué falta. Se abre con «?», al emparejar y si
    /// falta el cable.
    pub(super) fn configurar(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento) {
        // Donde no se sabe capturar el sonido, solo hay micrófono.
        let tema = if self.captura { self.guia.tema.unwrap_or_else(|| Tema::de(v)) } else { Tema::Microfono };
        let que = pasos::cadena(tema, v, self.fuente.mezcla().modo(), t);
        let visto = self.guia.paso(tema, &que.pasos, ui.input(|i| i.time));
        if self.guia.espera() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let suena = match tema {
            Tema::Microfono => false,
            Tema::Parlante { del_celular: true } => llegada::suena(v),
            _ => parlante::suena(v),
        };
        self.seguir_ondas(ui, suena, &[]);
        if suena {
            ui.ctx().request_repaint_after(super::CUADRO);
        }

        let izq = izquierda(ui, cuerpo);
        texto(ui, pos2(izq.center().x, izq.min.y + 34.0), Align2::CENTER_CENTER, que.titulo, negrita(20.0), TEXTO);
        let sonido = (&self.voz, &self.estela_pc, momento.desde());
        cadena::dibujar(ui, izq, &que, que.pasos[visto].nodo, t.guia.por_wifi, sonido);
        let zona = Rect::from_min_max(pos2(izq.min.x, izq.min.y + 196.0), izq.max);
        piezas::raya(ui, zona.min.x + 24.0..=zona.max.x - 24.0, zona.min.y);
        self.cara_del_paso(ui, zona, &que, visto, t);
        self.lista_de_pasos(ui, derecha(cuerpo), tema, &que, visto, t);
    }

    /// Qué hacer en el paso que se mira, con sus mandos y lo que viene después.
    fn cara_del_paso(&mut self, ui: &mut Ui, zona: Rect, que: &Cadena, n: usize, t: &Textos) {
        let p = t.guia.pasos;
        let (paso, luego) = (&que.pasos[n], pasos::luego(&que.pasos, n));
        // Al pasar a otro paso, entra desde su lado.
        let va = ui.ctx().animate_value_with_time(Id::unique("paso-visto"), n as f32, if animaciones() { PASA } else { 0.0 });
        let falta = n as f32 - va;
        let mut ui = ui.new_child(UiBuilder::new().max_rect(zona));
        ui.set_clip_rect(zona.intersect(ui.clip_rect()));
        ui.multiply_opacity(1.0 - falta.abs().min(1.0));
        let ui = &ui;
        let x = zona.center().x + 32.0 * falta.clamp(-1.0, 1.0);
        let arriba = zona.min.y + if luego.is_some() { 0.0 } else { 20.0 };
        let ancho = zona.width() - 48.0;

        let cual = match paso.estado {
            Estado::Falta => p.falta_cable.to_string(),
            Estado::Hecho => p.listo.to_string(),
            Estado::Pendiente if n + 1 == que.pasos.len() => p.ultimo.to_string(),
            Estado::Pendiente => format!("{} {} {} {}", p.paso, n + 1, p.de, que.pasos.len()),
        };
        let color = if paso.estado == Estado::Falta { MEDIA } else { SUAVE };
        texto(ui, pos2(x, arriba + 24.0), Align2::CENTER_CENTER, &cual, letra(12.0), color);
        texto(ui, pos2(x, arriba + 48.0), Align2::CENTER_CENTER, paso.titulo, negrita(18.0), TEXTO);
        piezas::equilibrado(ui, pos2(x, arriba + 66.0), ancho, &paso.detalle, (letra(13.0), 19.0), SUAVE);
        self.mandos_del_paso(ui, pos2(x, arriba + 148.0), paso, t);

        if let Some(luego) = luego {
            let que = &que.pasos[luego];
            let dicho = format!("{} {}", p.despues, que.corto);
            let largo = ancho_de(ui, &dicho, letra(12.5));
            let zona = Rect::from_center_size(pos2(x, arriba + 208.0), vec2(largo + 44.0, 28.0));
            let (tocado, encima) = piezas::zona(ui, "despues", zona);
            let color = if encima { TEXTO } else { SUAVE };
            if encima {
                ui.painter().rect_filled(zona, CornerRadius::same(14), velo(0.07));
            }
            let en = pos2(zona.min.x + 12.0, zona.center().y);
            texto(ui, en, Align2::LEFT_CENTER, &dicho, letra(12.5), color);
            piezas::icono(ui, Icono::Seguir, pos2(zona.max.x - 19.0, en.y), 14.0, color);
            if tocado {
                self.guia.elegir_paso(que.cual);
            }
        }
    }

    fn mandos_del_paso(&mut self, ui: &Ui, centro: eframe::egui::Pos2, paso: &Paso, t: &Textos) {
        let g = t.guia;
        let copiado = self.copiado.is_some_and(|c| c.elapsed() < Duration::from_millis(1500));
        // Cada uno con su nombre, su ancho y su dibujo.
        let piezas_de_aqui: Vec<(Mando, &str, f32, Option<Icono>)> = paso
            .mandos
            .iter()
            .map(|&mando| {
                let (que, dibujo) = match mando {
                    Mando::NoConecta => (g.no_conecta, None),
                    Mando::SitioCable => (g.sitio_cable, None),
                    Mando::Nivel => return (mando, "", 168.0, None),
                    Mando::EnTuApp(rotulo) => return (mando, rotulo, 156.0, None),
                    Mando::Copiar => return (mando, if copiado { g.nombre_copiado } else { g.nombre_copiar }, 120.0, None),
                    Mando::Oir => (g.pasos.oir, Some(Icono::Altavoz)),
                    Mando::Entendido => return (mando, t.entendido, 112.0, None),
                };
                let hueco = if dibujo.is_some() { 24.0 } else { 0.0 };
                (mando, que, ancho_de(ui, que, letra(14.0)) + 28.0 + hueco, dibujo)
            })
            .collect();
        let todo = piezas_de_aqui.iter().map(|p| p.2).sum::<f32>() + 12.0 * (piezas_de_aqui.len().max(1) - 1) as f32;
        let mut x = centro.x - todo / 2.0;
        for (mando, que, ancho, dibujo) in piezas_de_aqui {
            let zona = Rect::from_min_size(pos2(x, centro.y - 20.0), vec2(ancho, 40.0));
            x = zona.max.x + 12.0;
            match mando {
                Mando::Nivel => nivel(ui, zona, if paso.estado == Estado::Hecho { self.voz.fuerza } else { 0.0 }),
                Mando::EnTuApp(rotulo) => casilla(ui, zona, rotulo),
                _ => {
                    let claro = mando == Mando::Entendido;
                    if boton_chico(ui, &format!("{mando:?}"), zona, que, claro, dibujo, 8) {
                        self.mandar_del_paso(ui, mando);
                    }
                }
            }
        }
    }

    fn mandar_del_paso(&mut self, ui: &Ui, mando: Mando) {
        match mando {
            Mando::NoConecta => self.abrir_pagina(Pagina::Conecta),
            Mando::SitioCable => abrir_web(CABLE_WEB),
            // «Copiado» solo si de verdad llegó al portapapeles.
            Mando::Copiar => {
                if plataforma::copiar(CABLE_SALIDA) {
                    self.copiado = Some(Instant::now());
                    ui.ctx().request_repaint_after(Duration::from_millis(1600));
                }
            }
            Mando::Oir => self.fuente.ordenar(Orden::Parlante(true)),
            Mando::Entendido => self.subir(),
            Mando::Nivel | Mando::EnTuApp(_) => {}
        }
    }

    /// La derecha: qué se quiere hacer, sus pasos y «Acerca de».
    fn lista_de_pasos(&mut self, ui: &Ui, rect: Rect, tema: Tema, que: &Cadena, visto: usize, t: &Textos) {
        if self.captura {
            let temas = [Tema::Microfono, Tema::Parlante { del_celular: false }, Tema::Dos];
            let elegido = match tema {
                Tema::Microfono => 0,
                Tema::Parlante { .. } => 1,
                Tema::Dos => 2,
            };
            let opciones = [t.microfono, t.parlante, t.guia.los_dos].map(|texto| Opcion { texto, icono: None });
            let zona = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
            if let Some(n) = piezas::selector(ui, "tema", zona, &opciones, Some(elegido), true) {
                self.guia.elegir_tema(temas[n]);
            }
        }
        let arriba = if self.captura { 38.0 } else { 0.0 };
        let caja = Rect::from_min_max(pos2(rect.min.x, rect.min.y + arriba), rect.max);
        piezas::tarjeta(ui, caja);
        let mut y = caja.min.y;
        if let Tema::Parlante { del_celular } = tema {
            let zona = Rect::from_min_size(pos2(caja.min.x + 12.0, y + 11.0), vec2(caja.width() - 24.0, 30.0));
            let opciones = t.sentidos.map(|texto| Opcion { texto, icono: None });
            if let Some(n) = piezas::selector(ui, "hacia", zona, &opciones, Some(usize::from(del_celular)), true) {
                self.guia.elegir_tema(Tema::Parlante { del_celular: n == 1 });
            }
            piezas::raya(ui, caja.min.x + 1.0..=caja.max.x - 1.0, y + 52.0);
            y += 56.0;
        }

        let dura = if animaciones() { PASA } else { 0.0 };
        let va = ui.ctx().animate_value_with_time(Id::unique("pomo-pasos"), y + FILA * visto as f32 - rect.min.y, dura);
        let marca = Rect::from_min_size(pos2(caja.min.x + 6.0, rect.min.y + va + 4.0), vec2(caja.width() - 12.0, 52.0));
        ui.painter().rect_filled(marca, CornerRadius::same(8), velo(0.09));
        for (i, paso) in que.pasos.iter().enumerate() {
            let fila = Rect::from_min_size(pos2(caja.min.x, y + FILA * i as f32), vec2(caja.width(), FILA));
            if fila_de_paso(ui, fila, i, paso, i == visto) {
                self.guia.elegir_paso(paso.cual);
            }
        }

        let pie = Rect::from_min_max(pos2(caja.min.x, caja.max.y - 44.0), caja.max);
        piezas::raya(ui, pie.min.x + 1.0..=pie.max.x - 1.0, pie.min.y);
        let (tocado, encima) = piezas::zona(ui, "acerca", pie);
        if encima {
            ui.painter().rect_filled(pie.shrink2(vec2(8.0, 3.0)), CornerRadius::same(6), velo(0.05));
        }
        let en = pos2(pie.min.x + 16.0, pie.center().y);
        let escrito = texto(ui, en, Align2::LEFT_CENTER, t.guia.acerca, letra(13.5), TEXTO);
        if self.version_nueva().is_some() {
            ui.painter().circle_filled(pos2(escrito.max.x + 11.0, en.y), 3.0, VOZ);
        }
        piezas::icono(ui, Icono::Seguir, pos2(pie.max.x - 23.0, en.y), 16.0, SUAVE);
        piezas::aro(ui, "acerca", pie.shrink(3.0), 6);
        if tocado {
            self.abrir_pagina(Pagina::Acerca);
        }
    }

    /// «Si no conecta»: lo mismo que al emparejar, y si ya llegó.
    pub(super) fn si_no_conecta(&mut self, ui: &Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let (g, p) = (t.guia, t.guia.pasos);
        let izq = izquierda(ui, cuerpo);
        texto(ui, pos2(izq.center().x, izq.min.y + 34.0), Align2::CENTER_CENTER, g.revisa, negrita(20.0), TEXTO);
        let x = izq.min.x + 24.0;
        for (i, (nombre, dice)) in g.revisiones.into_iter().enumerate() {
            let arriba = izq.min.y + 72.0 + 112.0 * i as f32;
            if i > 0 {
                piezas::raya(ui, x..=izq.max.x - 24.0, arriba);
            }
            let galera = ui.painter().layout(dice.into(), letra(12.5), SUAVE, 374.0);
            let renglones = galera.rows.len() as f32;
            let medio = arriba + 52.0;
            let alto = 22.0 + 18.0 * renglones;
            numero_de(ui, pos2(x + 13.0, medio), i + 1, Estado::Pendiente, false);
            let y = medio - alto / 2.0;
            texto(ui, pos2(x + 42.0, y + 10.0), Align2::LEFT_CENTER, nombre, negrita(14.0), TEXTO);
            piezas::lineas(ui, pos2(x + 42.0, y + 22.0), 374.0, dice, (letra(12.5), 18.0), SUAVE, Align::Min);
        }

        let der = derecha(cuerpo);
        piezas::tarjeta(ui, der);
        let c = der.center().x;
        let conectado = v.conexion == crate::motor::Conexion::Conectado;
        let color = if conectado { piezas::BUENA } else { Color32::from_rgb(0x8a, 0x8a, 0x8a) };
        let sello = Rect::from_min_size(pos2(c - 36.0, der.min.y + 112.0), vec2(72.0, 72.0));
        let fondo = Color32::from_rgb(0x0e, 0x0e, 0x0e);
        ui.painter().rect(sello, CornerRadius::same(20), fondo, Stroke::new(1.0, color), StrokeKind::Inside);
        piezas::icono(ui, Icono::Celular, sello.center(), 34.0, color);
        let (titulo, dice) =
            if conectado { (p.esta_conectado, super::lado::nombre(v, t)) } else { (p.buscando.0, p.buscando.1) };
        texto(ui, pos2(c, sello.max.y + 27.0), Align2::CENTER_CENTER, titulo, negrita(16.0), TEXTO);
        let galera = piezas::recortado(ui, dice, letra(13.0), SUAVE, der.width() - 24.0);
        ui.painter().galley(pos2(c, sello.max.y + 51.0) - galera.size() / 2.0, galera, SUAVE);
        if conectado {
            let ancho = ancho_de(ui, p.seguir, negrita(13.0)) + 32.0;
            let zona = Rect::from_center_size(pos2(c, sello.max.y + 98.0), vec2(ancho, 36.0));
            if boton_chico(ui, "seguir-guia", zona, p.seguir, true, None, 6) {
                self.subir();
            }
        }
        if piezas::enlace(ui, "recorrido-guia", pos2(c, der.max.y - 29.0), Align2::CENTER_CENTER, g.recorrido) {
            abrir_web(super::guia::RECORRIDO);
        }
    }
}

/// Una fila de la derecha. Devuelve si se tocó.
fn fila_de_paso(ui: &Ui, fila: Rect, i: usize, paso: &Paso, aqui: bool) -> bool {
    let id = format!("paso-{:?}", paso.cual);
    let (tocado, encima) = piezas::zona(ui, &id, fila);
    let dentro = fila.shrink2(vec2(6.0, 4.0));
    if encima && !aqui {
        ui.painter().rect_filled(dentro, CornerRadius::same(8), velo(0.04));
    }
    piezas::aro(ui, &id, dentro, 8);
    let medio = fila.center().y;
    numero_de(ui, pos2(fila.min.x + 29.0, medio), i + 1, paso.estado, aqui);
    let x = fila.min.x + 54.0;
    let (fuente, color) =
        if aqui { (negrita(13.5), TEXTO) } else { (letra(13.5), Color32::from_rgb(0xcf, 0xcf, 0xcf)) };
    texto(ui, pos2(x, medio - 8.0), Align2::LEFT_CENTER, paso.corto, fuente, color);
    let color = if paso.estado == Estado::Falta { MEDIA } else { SUAVE };
    let galera = piezas::recortado(ui, &paso.como, letra(11.5), color, fila.max.x - 14.0 - x);
    ui.painter().galley(pos2(x, medio + 9.0 - galera.size().y / 2.0), galera, color);
    tocado && !aqui
}

/// Lo que hay que elegir en la otra aplicación, dibujado como su casilla.
fn casilla(ui: &Ui, caja: Rect, rotulo: &str) {
    let borde = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
    let fondo = Color32::from_rgb(0x14, 0x14, 0x14);
    ui.painter().rect(caja, CornerRadius::same(8), fondo, borde, StrokeKind::Inside);
    let x = caja.min.x + 11.0;
    texto(ui, pos2(x, caja.min.y + 12.5), Align2::LEFT_CENTER, rotulo, letra(11.0), SUAVE);
    texto(ui, pos2(x, caja.min.y + 28.0), Align2::LEFT_CENTER, CABLE_SALIDA, negrita(12.0), TEXTO);
    let punta = pos2(caja.max.x - 15.0, caja.min.y + 28.0);
    let flecha = [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].map(|d| punta + d);
    ui.painter().add(Shape::line(flecha.to_vec(), Stroke::new(1.5, TEXTO)));
}

/// La barrita que se llena con la voz.
fn nivel(ui: &Ui, caja: Rect, fuerza: f32) {
    let via = Rect::from_center_size(caja.center(), vec2(caja.width(), 6.0));
    ui.painter().rect_filled(via, CornerRadius::same(3), Color32::from_rgb(0x1c, 0x1c, 0x1c));
    let llena = Rect::from_min_size(via.min, vec2(via.width() * fuerza.clamp(0.0, 1.0), 6.0));
    ui.painter().rect_filled(llena, CornerRadius::same(3), VOZ);
}
