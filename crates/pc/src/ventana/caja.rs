//! La caja de «Enviar», sobre la ventana oscurecida: lo que se pregunta antes de
//! mandar algo y lo que llega del celular. Solo dibuja y dice qué se tocó.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Align2, Area, Color32, CornerRadius, Event, Galley, Id, Key, Order, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, UiBuilder, pos2, vec2,
};
use enlace::archivos::Archivo;
use enlace::tipo::{Donde, Tipo, tipo};

use super::piezas::{self, ENLACE, Icono, SUAVE, TEXTO, cifra, formato, fuerte, letra, negrita, normal, oscura, velo};
use super::textos::Idioma;
use crate::plataforma::animaciones;

/// Donde se decide de qué tipo es algo en esta PC.
pub(super) const AQUI: Donde = if cfg!(windows) { Donde::Windows } else { Donde::Linux };

const ANCHO: f32 = 384.0;
const AIRE: f32 = 24.0;
/// El ancho de una nota.
pub(super) const DENTRO: f32 = ANCHO - 2.0 * AIRE;
/// Lo que se escribe en la fila de lo peligroso, entre su dibujo y su interruptor.
pub(super) const APARTE: f32 = DENTRO - 24.0 - 28.0 - 46.0;
/// Lo que se deja ver siempre del final de un nombre: ahí está su tipo.
const FINAL: usize = 20;
/// Lo mismo en un solo renglón: «… (99).docx».
const FINAL_CORTO: usize = 12;
/// Lo que se ve de una lista larga; el resto se desplaza.
const LISTA: f32 = 184.0;
/// Lo menos que queda de ella si la caja no cabe: una fila, con letra muy grande.
const LISTA_CORTA: f32 = 36.0;
const FILA: f32 = 32.0;
const RENGLON: f32 = 20.0;
/// Lo que tarda en aparecer.
const APARECE: f32 = 0.2;
/// Cuánto se ve lo que no se puede tocar.
const APAGADA: f32 = 0.45;
const OJO: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);
const NOTA: Color32 = Color32::from_rgb(0xb0, 0xb0, 0xb0);
const ESCRITO: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);

/// Una fila de una lista: dibujo, texto y, a la derecha, su peso.
pub(super) struct Fila {
    pub icono: Icono,
    /// En trozos; los de `true`, más claros: el dominio de un enlace, el final de
    /// un programa. Pasa de renglón si no cabe.
    pub trozos: Vec<(String, bool)>,
    pub peso: String,
    /// En lugar del peso, un enlace naranja: «Ver».
    pub ver: Option<&'static str>,
}

impl Fila {
    pub(super) fn nueva(icono: Icono, que: impl Into<String>, peso: impl Into<String>) -> Fila {
        Fila { icono, trozos: vec![(que.into(), false)], peso: peso.into(), ver: None }
    }

    /// Un archivo con su nombre entero, y su final siempre a la vista.
    pub(super) fn de(archivo: &Archivo, idioma: Idioma) -> Fila {
        let icono = icono_de(tipo(&archivo.nombre, AQUI));
        Fila::nueva(icono, archivo.nombre.clone(), peso(archivo.tamano, idioma))
    }
}

/// Lo que va entre el título y los botones, de arriba abajo.
pub(super) enum Parte<'a> {
    Lista(Vec<Fila>),
    /// Lo que de verdad es, en grande y en rojo.
    Tipo(&'a str),
    Nota(&'a str),
    /// «Ver la lista».
    Ver(&'a str),
    /// Lo peligroso entre otras cosas, con su interruptor.
    Aparte { que: &'a str, nota: &'a str, puesto: bool },
    /// Opciones grandes, una debajo de otra. `false`: apagada, ni se toca ni toma el
    /// teclado.
    Escoge(&'a [(Icono, &'a str, bool)]),
    /// Una captura; `None` mientras se prepara.
    Imagen(Option<&'a TextureHandle>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Toque {
    Gris,
    Claro,
    /// La × o Escape no: solo la ×.
    Cerrar,
    /// El enlace subrayado de abajo.
    Baja,
    /// «Ver la lista» o «Ver el resumen».
    Ver,
    /// El «Ver» de una fila.
    Destapar,
    Aparte,
    Escoge(usize),
    /// Lo oscurecido, fuera de la caja.
    Fuera,
}

#[derive(Default)]
pub(super) struct Caja<'a> {
    /// Distinto por cada cosa que se enseña: al cambiar, aparece de nuevo.
    pub id: &'a str,
    pub titulo: &'a str,
    /// Con el signo de alerta y el borde rojo.
    pub fuerte: bool,
    /// Los segundos que quedan, arriba a la derecha.
    pub quedan: Option<u64>,
    /// La ×, si no hay cuenta atrás.
    pub cerrar: bool,
    pub partes: Vec<Parte<'a>>,
    /// Los botones, de izquierda a derecha. El claro es el principal.
    pub gris: Option<&'a str>,
    pub claro: Option<&'a str>,
    pub baja: Option<&'a str>,
    /// Nada se puede tocar todavía.
    pub quieta: bool,
    /// Los botones se ven apagados.
    pub apagada: bool,
    /// Lo que recibe el teclado al salir: «gris», «claro», «cerrar», «escoge0»…
    pub foco: Option<&'a str>,
}

/// Lo que mide cada parte, ya con su aire de arriba.
struct Medida {
    aire: f32,
    alto: f32,
    /// Lo que mediría entera, si es una lista.
    entera: f32,
    filas: Vec<Arc<Galley>>,
}

impl Caja<'_> {
    /// La dibuja en medio de `sitio`, que queda oscurecido y sin tocar.
    pub(super) fn dibujar(&self, ui: &Ui, sitio: Rect) -> Option<Toque> {
        let mut toque = None;
        let area = Area::new(Id::unique("caja")).order(Order::Foreground).fixed_pos(sitio.min).constrain(false);
        // Lo oscurecido se toca, pero el teclado no se para en él.
        area.sense(Sense::CLICK | Sense::DRAG).fade_in(false).show(ui.ctx(), |ui| {
            let (_, fondo) = ui.allocate_exact_size(sitio.size(), Sense::CLICK);
            ui.multiply_opacity(self.aparece(ui));
            ui.painter().rect_filled(sitio, CornerRadius::same(8), Color32::from_black_alpha(187));
            let caja = self.caja(ui, sitio, &mut toque);
            let fuera = fondo.interact_pointer_pos().is_some_and(|p| !caja.contains(p));
            if toque.is_none() && !self.quieta && fondo.clicked() && fuera {
                toque = Some(Toque::Fuera);
            }
        });
        toque
    }

    /// Cuánto se ve ya. Con «menos movimiento», entera.
    fn aparece(&self, ui: &Ui) -> f32 {
        let (guardado, suyo) = (Id::unique("caja-aparece"), Id::unique(self.id));
        let (ahora, pase) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
        let antes = ui.data(|d| d.get_temp(guardado));
        let (quien, desde, visto, con_foco) = antes.unwrap_or((suyo, f64::NEG_INFINITY, 0u64, false));
        // La misma caja que en el pase anterior sigue donde iba.
        let sigue = quien == suyo && visto + 2 >= pase;
        let nuevo = if animaciones() { ahora } else { f64::NEG_INFINITY };
        let desde = if sigue { desde } else { nuevo };
        // En el pase que solo la mide, y quieta, sus botones aún no pueden tomar el
        // teclado.
        let toma = !(sigue && con_foco) && !ui.is_sizing_pass() && !self.quieta;
        if toma && let Some(cual) = self.foco {
            ui.memory_mut(|m| m.request_focus(Id::unique(format!("caja-{cual}"))));
        }
        // Si vuelve a quedarse quieta lo pierden, y después lo toman otra vez.
        let con_foco = toma || sigue && con_foco && !self.quieta;
        ui.data_mut(|d| d.insert_temp(guardado, (suyo, desde, pase, con_foco)));
        let u = ((ahora - desde) as f32 / APARECE).clamp(0.0, 1.0);
        if u < 1.0 {
            ui.ctx().request_repaint();
        }
        1.0 - (1.0 - u).powi(3)
    }

    fn zona(&self, ui: &Ui, cual: &str, rect: Rect, redondez: u8) -> (bool, bool) {
        if self.quieta {
            return (false, false);
        }
        let id = format!("caja-{cual}");
        let (tocado, encima) = piezas::zona(ui, &id, rect);
        piezas::aro(ui, &id, rect, redondez);
        // Una tecla que no se ha soltado viene de lo que había antes.
        let repite = |e: &Event| matches!(e, Event::Key { key: Key::Enter | Key::Space, repeat: true, .. });
        (tocado && !ui.input(|i| i.events.iter().any(repite)), encima)
    }

    fn medir(&self, ui: &Ui, parte: &Parte, antes: Option<&Parte>) -> Medida {
        let mut filas = Vec::new();
        let (aire, alto) = match parte {
            Parte::Lista(lista) => {
                filas = lista.iter().map(|f| renglones(ui, f)).collect();
                let aire = if matches!(antes, Some(Parte::Lista(_) | Parte::Aparte { .. })) { 8.0 } else { 12.0 };
                (aire, 8.0 + filas.iter().map(|g| alto_de(g)).sum::<f32>())
            }
            Parte::Tipo(que) => (12.0, alto_en(ui, que, negrita(15.0), 22.0, DENTRO)),
            Parte::Nota(que) => {
                let aire = if matches!(antes, Some(Parte::Tipo(_))) { 4.0 } else { 12.0 };
                (aire, alto_en(ui, que, letra(13.0), RENGLON, DENTRO))
            }
            Parte::Ver(_) => (8.0, RENGLON),
            Parte::Aparte { que, nota, .. } => {
                let alto = |que: &str, fuente| alto_en(ui, que, fuente, 18.0, APARTE);
                (8.0, 20.0 + alto(que, fuerte(13.0)) + alto(nota, letra(12.5)))
            }
            Parte::Escoge(cuales) => (16.0, 56.0 * cuales.len() as f32 - 8.0),
            Parte::Imagen(_) => (12.0, 120.0),
        };
        let visto = if matches!(parte, Parte::Lista(_)) { alto.min(LISTA) } else { alto };
        Medida { aire, alto: visto, entera: alto, filas }
    }

    fn caja(&self, ui: &mut Ui, sitio: Rect, toque: &mut Option<Toque>) -> Rect {
        let lado = if self.quedan.is_some() || self.cerrar { 56.0 } else { 0.0 };
        let titulo = en_renglones(ui, self.titulo, negrita(16.0), 24.0, DENTRO - lado, TEXTO);
        let mut medidas: Vec<Medida> = Vec::new();
        for (i, parte) in self.partes.iter().enumerate() {
            medidas.push(self.medir(ui, parte, i.checked_sub(1).map(|i| &self.partes[i])));
        }
        // Dos botones que no caben juntos van uno debajo de otro.
        let botones: Vec<_> = [(self.gris, false, Toque::Gris), (self.claro, true, Toque::Claro)]
            .into_iter()
            .filter_map(|(que, claro, toque)| Some((que?, claro, toque)))
            .collect();
        let medio = (DENTRO - 8.0) / 2.0;
        let cabe = |que: &str| piezas::ancho_de(ui, que, fuerte(13.5)) <= medio - 16.0;
        let juntos = botones.len() == 2 && botones.iter().all(|b| cabe(b.0));
        let pisos = if juntos { 1 } else { botones.len() } as f32;
        let alerta = if self.fuerte { 52.0 } else { 0.0 };
        let pie = (if pisos > 0.0 { 8.0 + 48.0 * pisos } else { 0.0 }) + if self.baja.is_some() { 32.0 } else { 0.0 };
        let fijo = 2.0 * AIRE + alerta + titulo.size().y + pie;
        let suma = |medidas: &[Medida]| fijo + medidas.iter().map(|m| m.aire + m.alto).sum::<f32>();
        // Lo que no cabe se le quita a las listas, que se desplazan.
        for i in 0..medidas.len() {
            let sobra = suma(&medidas) - (sitio.height() - 16.0);
            if sobra > 0.0 && matches!(self.partes[i], Parte::Lista(_)) {
                medidas[i].alto = (medidas[i].alto - sobra).max(LISTA_CORTA.min(medidas[i].alto));
            }
        }

        let caja = Rect::from_center_size(sitio.center(), vec2(ANCHO, suma(&medidas).round()));
        let caja = caja.translate(vec2(0.0, (caja.min.y.round() - caja.min.y).max(sitio.min.y - caja.min.y)));
        let borde = if self.fuerte { Color32::from_rgb(0x7a, 0x2f, 0x2f) } else { Color32::from_rgb(0x3b, 0x3b, 0x3b) };
        let fondo = Color32::from_rgb(0x24, 0x24, 0x24);
        ui.painter().rect(caja, CornerRadius::same(12), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
        let (izq, der) = (caja.min.x + AIRE, caja.max.x - AIRE);
        let mut y = caja.min.y + AIRE;

        if self.fuerte {
            let signo = Rect::from_min_size(pos2(izq, y), vec2(40.0, 40.0));
            ui.painter().rect_filled(signo, CornerRadius::same(10), Color32::from_rgb(0x3a, 0x16, 0x16));
            piezas::icono(ui, Icono::Alerta, signo.center(), 22.0, OJO);
            y += alerta;
        }
        let arriba = pos2(der, caja.min.y + AIRE + 12.0);
        if let Some(quedan) = self.quedan {
            let que = piezas::texto(ui, arriba, Align2::RIGHT_CENTER, &format!("{quedan} s"), cifra(12.5), SUAVE);
            piezas::icono(ui, Icono::Hora, pos2(que.min.x - 10.5, arriba.y), 13.0, SUAVE);
        } else if self.cerrar {
            let zona = Rect::from_center_size(pos2(der - 7.0, arriba.y), vec2(28.0, 28.0));
            let (tocado, encima) = self.zona(ui, "cerrar", zona, 6);
            if encima {
                ui.painter().rect_filled(zona, CornerRadius::same(6), velo(0.08));
            }
            piezas::icono(ui, Icono::Cerrar, zona.center(), 14.0, if encima { TEXTO } else { SUAVE });
            if tocado {
                *toque = Some(Toque::Cerrar);
            }
        }
        let alto = titulo.size().y;
        ui.painter().galley(pos2(izq, y), titulo, TEXTO);
        y += alto;

        for (n, (parte, medida)) in self.partes.iter().zip(&medidas).enumerate() {
            y += medida.aire;
            let zona = Rect::from_min_size(pos2(izq, y), vec2(DENTRO, medida.alto));
            y += medida.alto;
            if let Some(tocado) = self.parte(ui, n, zona, parte, medida) {
                *toque = Some(tocado);
            }
        }

        if !botones.is_empty() {
            y += 16.0;
        }
        for (i, (que, claro, cual)) in botones.iter().enumerate() {
            let zona = if juntos {
                Rect::from_min_size(pos2(izq + (medio + 8.0) * i as f32, y), vec2(medio, 40.0))
            } else {
                Rect::from_min_size(pos2(izq, y + 48.0 * i as f32), vec2(DENTRO, 40.0))
            };
            if self.boton(ui, zona, que, *claro) {
                *toque = Some(*cual);
            }
        }
        if let Some(que) = self.baja {
            let en = pos2(caja.center().x, caja.max.y - AIRE - 10.0);
            let galera = piezas::galera(ui, que, letra(12.5), SUAVE);
            let rect = Align2::CENTER_CENTER.anchor_size(en, galera.size());
            let (tocado, encima) = self.zona(ui, "baja", rect.expand(4.0), 4);
            let color = if encima { TEXTO } else { SUAVE };
            ui.painter().hline(rect.x_range(), rect.max.y + 1.0, Stroke::new(1.0, color));
            ui.painter().galley_with_override_text_color(rect.min, galera, color);
            if tocado {
                *toque = Some(Toque::Baja);
            }
        }
        caja
    }

    fn boton(&self, ui: &Ui, rect: Rect, que: &str, claro: bool) -> bool {
        let (tocado, encima) = self.zona(ui, if claro { "claro" } else { "gris" }, rect, 20);
        let (fondo, color) = match (claro, encima) {
            (true, false) => (Color32::from_rgb(0xf2, 0xf2, 0xf2), Color32::from_rgb(0x11, 0x11, 0x11)),
            (true, true) => (TEXTO, Color32::from_rgb(0x11, 0x11, 0x11)),
            (false, false) => (Color32::from_rgb(0x38, 0x38, 0x38), TEXTO),
            (false, true) => (Color32::from_rgb(0x44, 0x44, 0x44), TEXTO),
        };
        let mut pintor = ui.painter().clone();
        if self.apagada {
            pintor.multiply_opacity(APAGADA);
        }
        pintor.rect_filled(rect, CornerRadius::same(20), fondo);
        let fuente = if claro { oscura(13.5) } else { normal(13.5) };
        piezas::texto_con(&pintor, rect.center(), Align2::CENTER_CENTER, que, fuente, color);
        // El aro va encima del relleno.
        piezas::aro(ui, if claro { "caja-claro" } else { "caja-gris" }, rect.expand(3.0), 23);
        tocado
    }

    fn parte(&self, ui: &mut Ui, n: usize, zona: Rect, parte: &Parte, medida: &Medida) -> Option<Toque> {
        match parte {
            Parte::Lista(filas) => return self.lista(ui, n, zona, filas, medida),
            Parte::Tipo(que) => {
                let color = Color32::from_rgb(0xff, 0x80, 0x80);
                ui.painter().galley(zona.min, en_renglones(ui, que, negrita(15.0), 22.0, DENTRO, color), color);
            }
            Parte::Nota(que) => {
                ui.painter().galley(zona.min, en_renglones(ui, que, letra(13.0), RENGLON, DENTRO, NOTA), NOTA);
            }
            Parte::Ver(que) => {
                let galera = piezas::galera(ui, que, letra(13.0), ENLACE);
                let rect = Align2::LEFT_CENTER.anchor_size(zona.left_center(), galera.size());
                let (tocado, encima) = self.zona(ui, "ver", rect.expand(4.0), 4);
                ui.painter().galley(rect.min, galera, ENLACE);
                if encima {
                    ui.painter().hline(rect.x_range(), rect.max.y - 1.0, Stroke::new(1.0, ENLACE));
                }
                return tocado.then_some(Toque::Ver);
            }
            Parte::Aparte { que, nota, puesto } => {
                ui.painter().rect_filled(zona, CornerRadius::same(8), Color32::from_rgb(0x2a, 0x1a, 0x1a));
                piezas::icono(ui, Icono::Alerta, pos2(zona.min.x + 21.0, zona.center().y), 18.0, OJO);
                let x = zona.min.x + 40.0;
                let que = en_renglones(ui, que, fuerte(13.0), 18.0, APARTE, TEXTO);
                let bajo = zona.min.y + 10.0 + que.size().y;
                ui.painter().galley(pos2(x, zona.min.y + 10.0), que, TEXTO);
                ui.painter().galley(pos2(x, bajo), en_renglones(ui, nota, letra(12.5), 18.0, APARTE, NOTA), NOTA);
                let llave = zona.shrink2(vec2(12.0, 0.0));
                let mide = Rect::from_center_size(pos2(llave.max.x - 18.0, llave.center().y), vec2(36.0, 20.0));
                // Sin poder tocarla, solo se pinta.
                if self.quieta {
                    ui.scope_builder(UiBuilder::new().max_rect(zona), |ui| {
                        ui.disable();
                        ui.set_opacity(1.0);
                        piezas::interruptor(ui, "caja-aparte", llave, *puesto);
                    });
                } else {
                    let tocado = piezas::interruptor(ui, "caja-aparte", llave, *puesto);
                    piezas::aro(ui, "caja-aparte", mide.expand(3.0), 13);
                    return tocado.then_some(Toque::Aparte);
                }
            }
            Parte::Escoge(cuales) => {
                let mut tocado = None;
                for (i, (icono, que, vale)) in cuales.iter().enumerate() {
                    let fila = Rect::from_min_size(zona.min + vec2(0.0, 56.0 * i as f32), vec2(DENTRO, 48.0));
                    let mut dentro = ui.new_child(UiBuilder::new().max_rect(fila));
                    dentro.multiply_opacity(if *vale { 1.0 } else { APAGADA });
                    let ui = &dentro;
                    let (toco, encima) = if *vale { self.zona(ui, &format!("escoge{i}"), fila, 8) } else { (false, false) };
                    let tono = if encima { 0x3a } else { 0x30 };
                    ui.painter().rect_filled(fila, CornerRadius::same(8), Color32::from_rgb(tono, tono, tono));
                    piezas::icono(ui, *icono, pos2(fila.min.x + 25.0, fila.center().y), 18.0, TEXTO);
                    let en = pos2(fila.min.x + 46.0, fila.center().y);
                    piezas::texto(ui, en, Align2::LEFT_CENTER, que, normal(14.0), TEXTO);
                    piezas::aro(ui, &format!("caja-escoge{i}"), fila, 8);
                    if toco {
                        tocado = Some(Toque::Escoge(i));
                    }
                }
                return tocado;
            }
            Parte::Imagen(imagen) => {
                let filo = Stroke::new(1.0, Color32::from_rgb(0x3b, 0x3b, 0x3b));
                let fondo = Color32::from_rgb(0x1a, 0x1a, 0x1a);
                ui.painter().rect(zona, CornerRadius::same(8), fondo, filo, StrokeKind::Inside);
                if let Some(imagen) = imagen {
                    // Entera, tan grande como quepa.
                    let (hueco, mide) = (zona.shrink(8.0), imagen.resolution_vec2());
                    let escala = (hueco.width() / mide.x).min(hueco.height() / mide.y);
                    let donde = Rect::from_center_size(zona.center(), mide * escala);
                    let todo = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(imagen.id(), donde, todo, Color32::WHITE);
                }
            }
        }
        None
    }

    fn lista(&self, ui: &mut Ui, n: usize, zona: Rect, filas: &[Fila], medida: &Medida) -> Option<Toque> {
        ui.painter().rect_filled(zona, CornerRadius::same(8), Color32::from_rgb(0x1a, 0x1a, 0x1a));
        let dentro = zona.shrink2(vec2(0.0, 4.0));
        let mut tocado = None;
        ui.scope_builder(UiBuilder::new().max_rect(dentro), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let barra = &mut ui.spacing_mut().scroll;
            (barra.bar_width, barra.floating_width, barra.floating_allocated_width) = (4.0, 4.0, 0.0);
            (barra.bar_outer_margin, barra.handle_min_length, barra.fade.strength) = (4.0, 24.0, 0.0);
            // Siempre a la vista: dice que hay más.
            (barra.dormant_handle_opacity, barra.active_handle_opacity, barra.interact_handle_opacity) = (1.0, 1.0, 1.0);
            (barra.active_background_opacity, barra.interact_background_opacity) = (0.0, 0.0);
            let colores = ui.visuals_mut();
            colores.widgets.inactive.bg_fill = Color32::from_rgb(0x6a, 0x6a, 0x6a);
            colores.widgets.hovered.bg_fill = Color32::from_rgb(0x8a, 0x8a, 0x8a);
            colores.widgets.active.bg_fill = Color32::from_rgb(0xb0, 0xb0, 0xb0);
            let area = ScrollArea::vertical().id_salt((self.id, n)).auto_shrink(false).min_scrolled_height(0.0);
            area.show(ui, |ui| {
                if medida.entera > medida.alto {
                    // Con el teclado, las flechas la mueven.
                    let veces = |k: Key| ui.input(|i| i.num_presses(k)) as f32;
                    let baja = veces(Key::ArrowDown) - veces(Key::ArrowUp);
                    if baja != 0.0 {
                        ui.scroll_with_delta(vec2(0.0, -FILA * baja));
                    }
                }
                for (fila, escrito) in filas.iter().zip(&medida.filas) {
                    let (rect, _) = ui.allocate_exact_size(vec2(DENTRO, alto_de(escrito)), Sense::hover());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let arriba = rect.min.y + FILA / 2.0;
                    let color = if matches!(fila.icono, Icono::Alerta) { OJO } else { SUAVE };
                    piezas::icono(ui, fila.icono, pos2(rect.min.x + 20.0, arriba), 16.0, color);
                    let y = rect.center().y - escrito.size().y / 2.0;
                    ui.painter().galley(pos2(rect.min.x + 38.0, y), escrito.clone(), ESCRITO);
                    let en = pos2(rect.max.x - 12.0, arriba);
                    if let Some(ver) = fila.ver {
                        let galera = piezas::galera(ui, ver, letra(13.0), ENLACE);
                        let mide = Align2::RIGHT_CENTER.anchor_size(en, galera.size());
                        if self.zona(ui, "destapar", mide.expand(4.0), 4).0 {
                            tocado = Some(Toque::Destapar);
                        }
                        ui.painter().galley(mide.min, galera, ENLACE);
                    } else {
                        piezas::texto(ui, en, Align2::RIGHT_CENTER, &fila.peso, cifra(13.0), SUAVE);
                    }
                }
            });
        });
        tocado
    }
}

fn alto_de(escrito: &Galley) -> f32 {
    if escrito.rows.len() > 1 { escrito.size().y + 12.0 } else { FILA.max(escrito.size().y + 8.0) }
}

/// El texto de una fila, en los renglones que pida.
fn renglones(ui: &Ui, fila: &Fila) -> Arc<Galley> {
    let derecha = match fila.ver {
        Some(ver) => piezas::ancho_de(ui, ver, letra(13.0)),
        None => piezas::ancho_de(ui, &fila.peso, cifra(13.0)),
    };
    let hueco = if derecha > 0.0 { derecha + 10.0 } else { 0.0 };
    let mut trabajo = LayoutJob::default();
    trabajo.wrap.max_width = DENTRO - 38.0 - 12.0 - hueco;
    for (que, clara) in &fila.trozos {
        let (fuente, color) = if *clara { (fuerte(13.0), TEXTO) } else { (letra(13.0), ESCRITO) };
        let alto = RENGLON.max(fuente.size * 1.23);
        let como = eframe::egui::TextFormat { line_height: Some(alto), valign: Align::Center, ..formato(fuente, color) };
        trabajo.append(que, 0.0, como);
    }
    ui.painter().layout_job(trabajo)
}

fn en_renglones(ui: &Ui, que: &str, fuente: eframe::egui::FontId, alto: f32, ancho: f32, color: Color32) -> Arc<Galley> {
    let mut trabajo = LayoutJob::default();
    trabajo.wrap.max_width = ancho;
    let alto = alto.max(fuente.size * 1.23);
    let como = eframe::egui::TextFormat { line_height: Some(alto), valign: Align::Center, ..formato(fuente, color) };
    trabajo.append(que, 0.0, como);
    ui.painter().layout_job(trabajo)
}

/// Lo que quepa en dos renglones, sin lo de en medio: el final siempre se ve.
pub(super) fn en_dos(ui: &Ui, que: &str, fuente: &eframe::egui::FontId, ancho: f32) -> String {
    let cabe = |que: &str| en_renglones(ui, que, fuente.clone(), RENGLON, ancho, TEXTO).rows.len() <= 2;
    if cabe(que) {
        return que.into();
    }
    let letras = que.chars().count();
    let tras: String = que.chars().skip(letras.saturating_sub(FINAL)).collect();
    let corto = |n: usize| format!("{}…{tras}", que.chars().take(n).collect::<String>().trim_end());
    // Cuántas del principio: entre las que caben seguro y las que no.
    let (mut si, mut no) = (0, letras.saturating_sub(FINAL));
    while si + 1 < no {
        let medio = (si + no) / 2;
        if cabe(&corto(medio)) { si = medio } else { no = medio }
    }
    corto(si)
}

/// Lo que quepa en un renglón, sin lo de en medio: su final siempre se ve.
pub(super) fn en_uno(ui: &Ui, que: &str, fuente: &eframe::egui::FontId, ancho: f32) -> String {
    let mide = |que: &str| piezas::ancho_de(ui, que, fuente.clone());
    if mide(que) <= ancho {
        return que.into();
    }
    let corte = que.chars().count().saturating_sub(FINAL_CORTO);
    let mut tras: String = que.chars().skip(corte).collect();
    // Con una letra muy ancha, ni ese final cabe entero.
    while mide(&format!("…{tras}")) > ancho && !tras.is_empty() {
        tras.remove(0);
    }
    let principio: String = que.chars().take(corte).collect();
    piezas::acortado(ui, &format!("{principio}…"), fuente, ancho - mide(&tras)) + &tras
}

fn alto_en(ui: &Ui, que: &str, fuente: eframe::egui::FontId, alto: f32, ancho: f32) -> f32 {
    en_renglones(ui, que, fuente, alto, ancho, TEXTO).size().y
}

pub(super) fn icono_de(tipo: Tipo) -> Icono {
    match tipo {
        Tipo::Foto => Icono::Foto,
        Tipo::Video => Icono::Video,
        Tipo::Musica => Icono::Nota,
        Tipo::Programa | Tipo::App => Icono::Ejecutable,
        _ => Icono::Archivo,
    }
}

/// «4,2 MB», «86 MB», «1,1 GB». Con un decimal solo si dice algo.
pub(super) fn peso(bytes: u64, idioma: Idioma) -> String {
    let (cuanto, unidad) = match bytes {
        0..950_000 => ((bytes as f64 / 1e3).ceil(), "KB"),
        950_000..999_500_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    let escrito = if cuanto >= 99.95 { format!("{cuanto:.0}") } else { format!("{cuanto:.1}") };
    let escrito = escrito.strip_suffix(".0").map_or(escrito.clone(), Into::into);
    format!("{} {unidad}", if idioma == Idioma::Es { escrito.replace('.', ",") } else { escrito })
}

/// Una fila por tipo, con cuántos hay y lo que pesan juntos.
pub(super) fn resumen<'a>(archivos: impl Iterator<Item = &'a Archivo>, idioma: Idioma) -> Vec<Fila> {
    // Lo que en esta PC es ajeno, en el celular puede ser una app.
    let suyo = |a: &Archivo| match tipo(&a.nombre, AQUI) {
        Tipo::DeOtroSistema if tipo(&a.nombre, Donde::Android) == Tipo::App => Tipo::App,
        otro => otro,
    };
    // Se arma en cada cuadro: saber de qué tipo es cada uno cuesta, y se mira una vez.
    let (mut grupos, mut fotos, mut videos) = ([(0_usize, 0_u64); 6], false, false);
    for a in archivos {
        let tipo = suyo(a);
        let grupo = match tipo {
            Tipo::Foto | Tipo::Video => 0,
            Tipo::Musica => 1,
            Tipo::Documento | Tipo::Pdf | Tipo::Macros => 2,
            Tipo::Programa => 4,
            Tipo::App => 5,
            _ => 3,
        };
        (fotos, videos) = (fotos || tipo == Tipo::Foto, videos || tipo == Tipo::Video);
        let (cuantos, pesan) = &mut grupos[grupo];
        (*cuantos, *pesan) = (*cuantos + 1, *pesan + a.tamano);
    }
    let filas = grupos.into_iter().enumerate().filter_map(|(n, (cuantos, pesan))| {
        let es = |uno: &'static str, varios: &'static str| if cuantos == 1 { uno } else { varios };
        let (icono, en_es, en_en) = match n {
            0 if !videos => (Icono::Foto, es("foto", "fotos"), es("photo", "photos")),
            0 if !fotos => (Icono::Video, es("video", "videos"), es("video", "videos")),
            0 => (Icono::Foto, "fotos y videos", "photos and videos"),
            1 => (Icono::Nota, es("canción", "canciones"), es("song", "songs")),
            2 => (Icono::Archivo, es("documento", "documentos"), es("document", "documents")),
            3 => (Icono::Archivo, es("archivo", "archivos"), es("file", "files")),
            4 => (Icono::Ejecutable, es("programa", "programas"), es("program", "programs")),
            _ => (Icono::Ejecutable, es("app", "apps"), es("app", "apps")),
        };
        let que = if idioma == Idioma::Es { en_es } else { en_en };
        (cuantos > 0).then(|| Fila::nueva(icono, format!("{cuantos} {que}"), peso(pesan, idioma)))
    });
    filas.collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dichas(archivos: &[(&str, u64)], idioma: Idioma) -> Vec<(String, String)> {
        let archivos: Vec<_> = archivos.iter().map(|(n, t)| Archivo { nombre: (*n).into(), tamano: *t }).collect();
        resumen(archivos.iter(), idioma).into_iter().map(|f| (f.trozos[0].0.clone(), f.peso)).collect()
    }

    #[test]
    fn los_pesos_se_escriben_como_en_la_maqueta() {
        for (bytes, dice) in [
            (0, "0 KB"),
            (1, "1 KB"),
            (820_000, "820 KB"),
            (949_999, "950 KB"),
            (1_000_000, "1 MB"),
            (4_200_000, "4,2 MB"),
            (12_400_000, "12,4 MB"),
            (86_000_000, "86 MB"),
            (99_960_000, "100 MB"),
            (240_300_000, "240 MB"),
            (999_600_000, "1 GB"),
            (1_100_000_000, "1,1 GB"),
        ] {
            assert_eq!(peso(bytes, Idioma::Es), dice, "{bytes}");
        }
        assert_eq!(peso(4_200_000, Idioma::En), "4.2 MB");
    }

    #[test]
    fn muchos_se_agrupan_por_tipo_y_en_orden() {
        let cosas = [("a.zip", 1_000_000), ("b.jpg", 2_000_000), ("c.mp4", 3_000_000), ("d.mp3", 4_000_000), ("e.pdf", 5_000_000)];
        let par = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            dichas(&cosas, Idioma::Es),
            [par("2 fotos y videos", "5 MB"), par("1 canción", "4 MB"), par("1 documento", "5 MB"), par("1 archivo", "1 MB")]
        );
        let cosas = [("a.jpg", 1_000_000), ("b.jpg", 1_000_000), ("c.apk", 9_000_000)];
        assert_eq!(dichas(&cosas, Idioma::Es), [par("2 fotos", "2 MB"), par("1 app", "9 MB")]);
        assert_eq!(dichas(&cosas, Idioma::En)[0], par("2 photos", "2 MB"));
        assert_eq!(dichas(&[("v.mov", 1_000_000)], Idioma::Es), [par("1 video", "1 MB")]);
    }

    /// Se arma en cada cuadro: con cien archivos no se puede repasar la lista una y otra vez.
    #[test]
    fn el_resumen_mira_cada_archivo_una_vez() {
        let nombres = ["b.jpg", "c.mp4", "d.mp3", "e.pdf", "a.zip", "p.exe", "q.apk"];
        let archivos: Vec<_> =
            (0..100).map(|i| Archivo { nombre: nombres[i % nombres.len()].into(), tamano: 1_000_000 }).collect();
        let mirados = std::cell::Cell::new(0);
        let filas = resumen(archivos.iter().inspect(|_| mirados.set(mirados.get() + 1)), Idioma::Es);
        assert_eq!(filas.len(), 6);
        assert_eq!(mirados.get(), archivos.len());
    }
}
