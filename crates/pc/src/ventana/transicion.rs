//! El paso de una página a otra: corto, y sin estorbar al toque siguiente. Con
//! «menos movimiento» en el sistema, no hay.

use eframe::egui::{Context, CornerRadius, Rect, Stroke, StrokeKind, Ui};

use super::piezas::velo;
use super::sitios::{Hoja, Pagina};
use crate::plataforma::animaciones;

/// Lo que tarda cada cosa, en segundos.
const ABRE: f32 = 0.22;
const CIERRA: f32 = 0.20;
const APARECE: f32 = 0.14;
const ESPERA: f32 = 0.08;
const TITULO: f32 = 0.18;
const ONDA_ENTRA: f32 = 0.26;
const ONDA_SALE: f32 = 0.20;
/// Lo que sigue clara la ficha de la que se vuelve.
const FICHA: f32 = 0.45;

/// Qué se veía antes y qué ahora.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Paso {
    de: Option<Pagina>,
    a: Option<Pagina>,
    /// Se entra, y no se vuelve.
    entra: bool,
    empezo: f64,
    /// La onda viaja entre «Micrófono» y la banda de arriba.
    con_onda: bool,
}

#[derive(Debug, Default)]
pub(super) struct Transito {
    paso: Option<Paso>,
    visto: (Option<Pagina>, usize),
    /// Dónde está la ficha de cada página en la portada.
    fichas: Vec<(Hoja, Rect)>,
}

/// Empieza rápido y llega despacio.
fn llega(u: f32) -> f32 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3)
}

pub(super) fn entre(a: Rect, b: Rect, u: f32) -> Rect {
    a.lerp_towards(&b, u)
}

impl Transito {
    /// Anota la página que toca; si cambió, empieza el paso. `en_onda`: debajo
    /// está la onda de «Micrófono».
    pub(super) fn seguir(&mut self, ctx: &Context, pagina: Option<Pagina>, hondo: usize, en_onda: bool) {
        let (de, antes) = std::mem::replace(&mut self.visto, (pagina, hondo));
        if de == pagina {
            return;
        }
        let ajustes = |p| matches!(p, Some(Pagina::Ajustes(_)));
        let con_onda = en_onda && ((de.is_none() && ajustes(pagina)) || (ajustes(de) && pagina.is_none()));
        let empezo = ctx.input(|i| i.time);
        self.paso = animaciones().then_some(Paso { de, a: pagina, entra: hondo > antes, empezo, con_onda });
    }

    /// El paso en marcha y los segundos que lleva.
    fn va(&self, ctx: &Context) -> Option<(Paso, f32)> {
        let paso = self.paso?;
        let lleva = (ctx.input(|i| i.time) - paso.empezo) as f32;
        (lleva < FICHA).then(|| {
            ctx.request_repaint();
            (paso, lleva)
        })
    }

    /// Cuánto se corre el título y cuánto se ve.
    pub(super) fn titulo(&self, ctx: &Context) -> (f32, f32) {
        let Some((paso, lleva)) = self.va(ctx) else { return (0.0, 1.0) };
        let u = llega(lleva / TITULO);
        let lado = if paso.entra { 1.0 } else { -1.0 };
        (16.0 * lado * (1.0 - u), u)
    }

    /// Cuánto se ve ya la página.
    pub(super) fn pagina(&self, ctx: &Context) -> f32 {
        let Some((paso, lleva)) = self.va(ctx) else { return 1.0 };
        // Dentro de los ajustes espera a que crezca la ficha.
        let dentro = matches!((paso.de, paso.a), (Some(Pagina::Ajustes(_)), Some(Pagina::Ajustes(_))));
        ((lleva - if dentro { ESPERA } else { 0.0 }) / APARECE).clamp(0.0, 1.0)
    }

    /// Dónde va la onda entre `casa` y `banda`: 0 en la primera, 1 en la segunda.
    pub(super) fn onda(&self, ctx: &Context) -> Option<f32> {
        let (paso, lleva) = self.va(ctx).filter(|(p, _)| p.con_onda)?;
        let (dura, u) = if paso.a.is_some() { (ONDA_ENTRA, llega(lleva / ONDA_ENTRA)) } else { (ONDA_SALE, 1.0 - llega(lleva / ONDA_SALE)) };
        (lleva < dura).then_some(u)
    }

    pub(super) fn anotar_ficha(&mut self, hoja: Hoja, rect: Rect) {
        self.fichas.retain(|(h, _)| *h != hoja);
        self.fichas.push((hoja, rect));
    }

    /// Lo clara que queda la ficha de la que se vuelve.
    pub(super) fn vuelve(&self, ctx: &Context, hoja: Hoja) -> f32 {
        match self.va(ctx) {
            Some((paso, lleva)) if !paso.entra && paso.de == Some(Pagina::Ajustes(hoja)) => 1.0 - lleva / FICHA,
            _ => 0.0,
        }
    }

    /// La ficha que crece hasta ser la página, o la página que vuelve a su ficha.
    pub(super) fn ficha(&self, ui: &Ui, pagina: Rect) {
        let Some((paso, lleva)) = self.va(ui.ctx()) else { return };
        let (Some(Pagina::Ajustes(de)), Some(Pagina::Ajustes(a))) = (paso.de, paso.a) else { return };
        let (cual, dura) = if paso.entra { (a, ABRE) } else { (de, CIERRA) };
        let Some((_, ficha)) = self.fichas.iter().find(|(h, _)| *h == cual).filter(|_| lleva < dura) else { return };
        let u = llega(lleva / dura);
        let rect = entre(*ficha, pagina, if paso.entra { u } else { 1.0 - u });
        let queda = if paso.entra { 1.0 - u } else { 1.0 };
        let borde = Stroke::new(1.0, velo(0.2 * queda));
        ui.painter().rect(rect, CornerRadius::same(8), velo(0.07 * queda), borde, StrokeKind::Inside);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_llega_deprisa_y_nada_pasa_de_300_ms() {
        assert_eq!((llega(0.0), llega(1.0), llega(3.0)), (0.0, 1.0, 1.0));
        assert!(llega(0.5) > 0.8);
        for dura in [ABRE, CIERRA, ESPERA + APARECE, TITULO, ONDA_ENTRA, ONDA_SALE] {
            assert!(dura <= 0.3, "{dura}");
        }
    }
}
