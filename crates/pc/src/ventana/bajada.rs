//! La barra de una descarga: los hilos hasta lo que ya llegó, más altos y
//! agudos cuanto más deprisa llega.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Rect, Shape, Stroke, Ui, pos2};

use super::ondas;
use super::piezas::{ENLACE, VOZ, con_alfa, velo};

/// Los MB/s a los que la onda casi no se mueve, y a los que va al máximo.
const LENTO: f32 = 0.1;
const RAPIDO: f32 = 20.0;
/// Cada cuántos segundos se mide la velocidad.
const VENTANA: f64 = 0.25;
/// El largo de media onda de cada hilo, a media fuerza.
const LARGOS: [f32; 3] = [46.0, 23.0, 12.0];

/// De la velocidad, en MB/s, a la fuerza de la onda, de 0 a 1. Sin escalones, y
/// por proporción: las conexiones van de cientos de kB/s a decenas de MB/s.
fn intensidad(megas: f32) -> f32 {
    ((megas.max(LENTO) / LENTO).ln() / (RAPIDO / LENTO).ln()).min(1.0)
}

/// Lo que se sabe de cómo va llegando. La velocidad se mide aquí y no se enseña.
#[derive(Debug, Default)]
pub(super) struct Ritmo {
    /// La última medida: cuándo, y cuántos bytes iban.
    medida: Option<(f64, u64)>,
    megas: f32,
    antes: Option<f64>,
    fuerza: f32,
    fase: f32,
}

impl Ritmo {
    /// Un cuadro a los `ahora` segundos, con los bytes que `van`; `None` cuando
    /// ya no baja nada. Sin `anima`, no vibra.
    pub(super) fn avanzar(&mut self, van: Option<u64>, ahora: f64, anima: bool) {
        let dt = ahora - self.antes.unwrap_or(ahora);
        // Otra descarga, o un rato sin mirarla: nada de lo de antes vale.
        let otra = van.zip(self.medida).is_some_and(|(van, (_, habia))| van < habia);
        if dt > 1.0 || otra {
            *self = Ritmo::default();
        }
        self.antes = Some(ahora);
        match van {
            None => (self.medida, self.megas) = (None, 0.0),
            Some(van) => {
                let (cuando, habia) = *self.medida.get_or_insert((ahora, van));
                if ahora - cuando >= VENTANA {
                    self.megas = ((van - habia) as f64 / (ahora - cuando) / 1e6) as f32;
                    self.medida = Some((ahora, van));
                }
            }
        }
        // Sube rápido y baja suave.
        let meta = intensidad(self.megas);
        let queda: f32 = if meta > self.fuerza { 0.7 } else { 0.88 };
        self.fuerza = meta + (self.fuerza - meta) * queda.powf(dt as f32 / 0.033);
        if anima {
            self.fase = (self.fase + dt as f32 * (1.0 + self.fuerza * 9.0)) % TAU;
        }
    }
}

/// Los tres hilos de `rect.left` hasta lo que ya llegó (`parte`, de 0 a 1) y,
/// delante, una línea tenue.
pub(super) fn barra(ui: &Ui, rect: Rect, parte: f32, ritmo: &Ritmo) {
    let medio = rect.center().y;
    let desde = pos2(rect.min.x, medio);
    let cabeza = pos2(rect.min.x + rect.width() * parte.clamp(0.0, 1.0), medio);
    ui.painter().line_segment([cabeza, pos2(rect.max.x, medio)], Stroke::new(2.0, velo(0.16)));
    // Más deprisa: más alta y más aguda.
    let alto = 1.5 + ritmo.fuerza * 17.0;
    let estira = 1.9 - 1.25 * ritmo.fuerza;
    let largo = cabeza.x - desde.x;
    for (n, ((grosor, alfa), media)) in ondas::HAZ.into_iter().zip(LARGOS).enumerate() {
        let onda = |u: f32| (u * largo / (media * estira) * PI - ritmo.fase + n as f32 * 2.1).sin();
        let puntos = ondas::hilo(desde, cabeza, alto, onda, |_| 1.0);
        ui.painter().add(Shape::line(puntos, Stroke::new(grosor, con_alfa(VOZ, alfa))));
    }
    ui.painter().circle_filled(cabeza, 3.5, ENLACE);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Llega a `megas` MB/s durante `segundos`, a treinta cuadros.
    fn llegar(r: &mut Ritmo, desde: (f64, u64), megas: f64, segundos: f64) -> (f64, u64) {
        let (mut ahora, mut van) = desde;
        for _ in 0..(segundos * 30.0) as u32 {
            ahora += 1.0 / 30.0;
            van += (megas * 1e6 / 30.0) as u64;
            r.avanzar(Some(van), ahora, true);
        }
        (ahora, van)
    }

    #[test]
    fn la_fuerza_sube_con_la_velocidad_y_sin_escalones() {
        assert_eq!(intensidad(0.0), 0.0);
        assert_eq!(intensidad(0.05), 0.0);
        assert_eq!(intensidad(20.0), 1.0);
        assert_eq!(intensidad(500.0), 1.0);
        let pasos: Vec<f32> = [0.2, 0.5, 1.0, 2.0, 5.0, 10.0].into_iter().map(intensidad).collect();
        assert!(pasos.windows(2).all(|p| p[1] - p[0] > 0.05), "{pasos:?}");
    }

    #[test]
    fn deprisa_se_abre_mas_que_despacio_y_parada_se_aquieta() {
        let (mut deprisa, mut despacio) = (Ritmo::default(), Ritmo::default());
        let fin = llegar(&mut deprisa, (0.0, 0), 15.0, 2.0);
        llegar(&mut despacio, (0.0, 0), 0.3, 2.0);
        assert!(deprisa.fuerza > 0.9, "{}", deprisa.fuerza);
        assert!(despacio.fuerza > 0.1 && despacio.fuerza < 0.3, "{}", despacio.fuerza);
        llegar(&mut deprisa, fin, 0.0, 2.0);
        assert!(deprisa.fuerza < 0.02, "{}", deprisa.fuerza);
    }

    #[test]
    fn sin_animaciones_no_vibra_pero_sigue_la_velocidad() {
        let mut quieto = Ritmo::default();
        for cuadro in 1..60u32 {
            quieto.avanzar(Some(u64::from(cuadro) * 200_000), f64::from(cuadro) / 30.0, false);
        }
        assert_eq!(quieto.fase, 0.0);
        assert!(quieto.fuerza > 0.5, "{}", quieto.fuerza);
        // Al instalar ya no baja nada.
        for cuadro in 60..150u32 {
            quieto.avanzar(None, f64::from(cuadro) / 30.0, false);
        }
        assert!(quieto.fuerza < 0.02, "{}", quieto.fuerza);
    }

    #[test]
    fn otra_descarga_empieza_de_nuevo() {
        let mut r = Ritmo::default();
        let fin = llegar(&mut r, (0.0, 0), 15.0, 2.0);
        // Menos bytes que antes: es otra.
        r.avanzar(Some(0), fin.0 + 0.1, true);
        assert_eq!(r.fuerza, 0.0);
        // Y tras un rato sin mirar, tampoco hereda lo de antes.
        let fin = llegar(&mut r, (fin.0 + 0.1, 0), 15.0, 2.0);
        r.avanzar(Some(fin.1), fin.0 + 60.0, true);
        assert_eq!(r.fuerza, 0.0);
    }
}
