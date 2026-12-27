//! «Tus fuentes»: todas las instaladas en esta PC, cada nombre con su propia
//! letra, y un buscador. Solo se dibujan las que se ven.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use eframe::egui::{
    Align2, Color32, CornerRadius, Frame, Id, Rangef, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};

use super::Ventana;
use super::hojas::{ANCHO, ARRIBA};
use super::letras::{self, Fuente};
use super::piezas::{self, FILO, Icono, SUAVE, TEXTO, letra, negrita, normal, texto, velo};
use super::textos::Textos;

const FILA: f32 = 44.0;
const HUECO: f32 = 8.0;
/// Dónde empieza la lista y hasta dónde llega.
const LISTA: f32 = ARRIBA + 12.0;
const ALTO: f32 = 224.0;
/// La barra y su aire, a la derecha.
const BARRA: f32 = 12.0;
const CAMPO: f32 = 248.0;
/// Lo que se dedica en un cuadro a dibujar nombres nuevos.
const RATO: Duration = Duration::from_millis(6);
/// Cuántos nombres dibujados se guardan.
const GUARDADOS: usize = 60;

/// Lo que se sabe mientras se mira la página; al salir se suelta.
pub(super) struct TusFuentes {
    /// Cada una, y cómo se busca.
    todas: Vec<(&'static str, String)>,
    busca: String,
    /// La lista tiene que empezar aquí en el cuadro siguiente.
    baja: Option<f32>,
    letreros: BTreeMap<&'static str, (TextureHandle, Rect)>,
    /// Los puntos por unidad con que se dibujaron.
    puntos: f32,
}

impl TusFuentes {
    fn nueva(elegida: &str) -> TusFuentes {
        let todas: Vec<_> = letras::instaladas().into_iter().map(|n| (n, llano(n))).collect();
        // Con la elegida a la vista, y un poco de la de antes.
        let cual = todas.iter().position(|(n, _)| *n == elegida).unwrap_or(0);
        let baja = Some(((cual / 2) as f32 - 1.0).max(0.0) * (FILA + HUECO));
        TusFuentes { todas, busca: String::new(), baja, letreros: BTreeMap::new(), puntos: 0.0 }
    }

    fn halladas(&self) -> Vec<&'static str> {
        let busca = llano(self.busca.trim());
        self.todas.iter().filter(|(_, llana)| llana.contains(&busca)).map(|(n, _)| *n).collect()
    }
}

/// Sin mayúsculas ni tildes.
fn llano(que: &str) -> String {
    let llana = |c| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    };
    que.to_lowercase().chars().map(llana).collect()
}

impl Ventana {
    pub(super) fn hoja_otra(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos) {
        let suya = self.ajustes.letras.fuente(self.parte).nombre();
        let mut tus = self.tus_fuentes.take().unwrap_or_else(|| TusFuentes::nueva(suya));
        cabeza(ui, cuerpo, t, &mut tus);

        let zona = Rect::from_min_size(cuerpo.min + vec2(0.0, LISTA), vec2(ANCHO, ALTO));
        let halladas = tus.halladas();
        if halladas.is_empty() {
            let borde = Stroke::new(1.0, FILO);
            ui.painter().rect(zona, CornerRadius::same(8), velo(0.03), borde, StrokeKind::Inside);
            let (que, como) = t.letras.ninguna;
            texto(ui, zona.center() - vec2(0.0, 11.0), Align2::CENTER_CENTER, que, negrita(14.0), TEXTO);
            texto(ui, zona.center() + vec2(0.0, 11.0), Align2::CENTER_CENTER, como, letra(13.0), SUAVE);
        } else if let Some(nombre) = lista(ui, zona, &mut tus, &halladas, suya) {
            let letras = self.ajustes.letras.tuya().con_fuente(self.parte, Fuente::elegida(nombre));
            self.elegir_letras(letras);
        }
        self.tus_fuentes = Some(tus);
    }
}

/// Cuántas hay, a quién le cambia y el buscador.
fn cabeza(ui: &mut Ui, cuerpo: Rect, t: &Textos, tus: &mut TusFuentes) {
    let campo = Rect::from_min_size(cuerpo.min + vec2(ANCHO - CAMPO, LISTA - HUECO - 32.0), vec2(CAMPO, 32.0));
    let y = campo.center().y;
    let nombre = texto(ui, pos2(cuerpo.min.x + 4.0, y), Align2::LEFT_CENTER, t.letras.tus, negrita(13.0), TEXTO);
    let mut cuantas = tus.todas.len().to_string();
    if !tus.busca.trim().is_empty() {
        cuantas = format!("{} {} {cuantas}", tus.halladas().len(), t.letras.de);
    }
    texto(ui, pos2(nombre.max.x + 8.0, y), Align2::LEFT_CENTER, &cuantas, letra(13.0), SUAVE);
    let alcance = texto(ui, pos2(campo.min.x - 16.0, y), Align2::RIGHT_CENTER, t.solo_pc, letra(12.0), SUAVE);
    piezas::icono(ui, Icono::Pantalla, pos2(alcance.min.x - 13.0, y), 14.0, SUAVE);

    let id = Id::unique("busca-fuente");
    let borde = if ui.memory(|m| m.has_focus(id)) { Color32::from_rgb(0x8a, 0x8a, 0x8a) } else { FILO };
    ui.painter().rect(campo, CornerRadius::same(8), velo(0.06), Stroke::new(1.0, borde), StrokeKind::Inside);
    piezas::icono(ui, Icono::Lupa, pos2(campo.min.x + 20.0, y), 16.0, SUAVE);
    let editor = TextEdit::singleline(&mut tus.busca)
        .id(id)
        .frame(Frame::NONE)
        .font(normal(14.0))
        .hint_text(RichText::new(t.letras.buscar).font(normal(14.0)).color(SUAVE))
        .char_limit(40);
    let dentro = Rect::from_min_max(pos2(campo.min.x + 36.0, campo.min.y + 6.0), pos2(campo.max.x - 32.0, campo.max.y - 6.0));
    let cambio = ui.put(dentro, editor).changed();
    let borrar = Rect::from_center_size(pos2(campo.max.x - 16.0, y), vec2(24.0, 24.0));
    let mut borrado = false;
    if !tus.busca.is_empty() {
        let (tocado, encima) = piezas::zona(ui, "borra-fuente", borrar);
        let trazo = Stroke::new(1.5, if encima { TEXTO } else { SUAVE });
        if encima {
            ui.painter().rect_filled(borrar, CornerRadius::same(6), velo(0.1));
        }
        let aspa = Rect::from_center_size(borrar.center(), vec2(8.0, 8.0));
        ui.painter().line_segment([aspa.left_top(), aspa.right_bottom()], trazo);
        ui.painter().line_segment([aspa.right_top(), aspa.left_bottom()], trazo);
        piezas::aro(ui, "borra-fuente", borrar, 6);
        borrado = tocado;
    }
    if borrado {
        tus.busca.clear();
        ui.memory_mut(|m| m.request_focus(id));
    }
    if cambio || borrado {
        tus.baja = Some(0.0);
    }
}

/// Las halladas, de dos en dos. Devuelve la que se toca.
fn lista(
    ui: &mut Ui,
    zona: Rect,
    tus: &mut TusFuentes,
    halladas: &[&'static str],
    suya: &str,
) -> Option<&'static str> {
    let empieza = Instant::now();
    let puntos = ui.ctx().pixels_per_point();
    if tus.puntos != puntos {
        (tus.puntos, tus.letreros) = (puntos, BTreeMap::new());
    }
    let columna = (ANCHO - BARRA - HUECO) / 2.0;
    let mut tocada = None;
    ui.scope_builder(UiBuilder::new().max_rect(zona), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let barra = &mut ui.spacing_mut().scroll;
        barra.floating = false;
        (barra.bar_width, barra.bar_inner_margin, barra.bar_outer_margin) = (4.0, BARRA - 4.0, 0.0);
        (barra.handle_min_length, barra.foreground_color) = (24.0, false);
        barra.fade.strength = 0.0;
        let colores = ui.visuals_mut();
        colores.extreme_bg_color = Color32::TRANSPARENT;
        colores.widgets.inactive.bg_fill = velo(0.28);
        colores.widgets.hovered.bg_fill = velo(0.4);
        colores.widgets.active.bg_fill = velo(0.5);

        let mut area = ScrollArea::vertical().id_salt("tus-fuentes").auto_shrink(false);
        if let Some(baja) = tus.baja.take() {
            area = area.vertical_scroll_offset(baja);
        }
        area.show_viewport(ui, |ui, se_ve| {
            let filas = halladas.len().div_ceil(2);
            let alto = filas as f32 * (FILA + HUECO) - HUECO;
            let (todo, _) = ui.allocate_exact_size(vec2(2.0 * columna + HUECO, alto), Sense::hover());
            // Una más por cada lado, para que el tabulador pueda seguir.
            let desde = ((se_ve.min.y / (FILA + HUECO)) as usize).saturating_sub(1);
            let hasta = ((se_ve.max.y / (FILA + HUECO)) as usize + 2).min(filas);
            let vistas = desde * 2..(hasta * 2).min(halladas.len());
            for i in vistas.clone() {
                let nombre = halladas[i];
                let en = vec2((columna + HUECO) * (i % 2) as f32, (FILA + HUECO) * (i / 2) as f32);
                let caja = Rect::from_min_size(todo.min + en, vec2(columna, FILA));
                if fila(ui, caja, nombre, nombre == suya) {
                    tocada = Some(nombre);
                }
                if !ui.is_rect_visible(caja) {
                    continue;
                }
                // Los que no dé tiempo, en el cuadro siguiente.
                if !tus.letreros.contains_key(nombre) {
                    if empieza.elapsed() > RATO {
                        ui.ctx().request_repaint();
                        continue;
                    }
                    let suyo = letras::letrero(ui.ctx(), nombre, 16.0, columna - 72.0);
                    let textura = ui.ctx().load_texture(nombre, suyo.imagen, TextureOptions::LINEAR);
                    tus.letreros.insert(nombre, (textura, suyo.en));
                }
                let (textura, suyo) = &tus.letreros[nombre];
                let en = pos2(caja.min.x + 16.0, caja.center().y) + suyo.min.to_vec2();
                // Justo en un punto de la pantalla, o se vería borroso.
                let en = pos2((en.x * puntos).round(), (en.y * puntos).round()) / puntos;
                let entera = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().image(textura.id(), Rect::from_min_size(en, suyo.size()), entera, TEXTO);
            }
            if tus.letreros.len() > GUARDADOS {
                tus.letreros.retain(|nombre, _| halladas[vistas.clone()].contains(nombre));
            }
        });
    });
    tocada
}

fn fila(ui: &Ui, caja: Rect, nombre: &str, esta: bool) -> bool {
    let id = format!("fuente {nombre}");
    let tocada = piezas::opcion(ui, &id, caja, esta);
    piezas::radio(ui, pos2(caja.max.x - 24.0, caja.center().y), esta);
    // Con el tabulador se puede llegar a una que aún no se ve entera.
    let entera = Rangef::new(ui.clip_rect().min.y, ui.clip_rect().max.y);
    let suya = Id::unique(id.as_str());
    let llega = ui.memory(|m| m.has_focus(suya) && !m.had_focus_last_frame(suya));
    if llega && !(entera.contains(caja.min.y) && entera.contains(caja.max.y)) {
        ui.scroll_to_rect(caja, None);
    }
    tocada
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_busca_sin_mirar_mayusculas_ni_tildes() {
        let nombres = ["Émile Ñandú", "Fira Code", "Fira Sans"];
        let mut tus = TusFuentes {
            todas: nombres.map(|n| (n, llano(n))).to_vec(),
            busca: String::new(),
            baja: None,
            letreros: BTreeMap::new(),
            puntos: 1.0,
        };
        for (busca, quedan) in [("", 3), ("FIRA", 2), (" emile nandu ", 1), ("ñ", 2), ("zz", 0)] {
            tus.busca = busca.into();
            assert_eq!(tus.halladas().len(), quedan, "{busca}");
        }
    }
}
