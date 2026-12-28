//! Las ondas del parlante: su forma sale de los graves, medios y agudos de lo
//! que de verdad suena. Sin sonido, quietas.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{Pos2, Rect, vec2};

/// Cada banda con su largo en un aro: lóbulos largos los graves y cortos los
/// agudos. Se divide la distancia por esto.
const EN_ARO: [f32; 3] = [13.0, 6.0, 3.0];
/// Lo que avanza el aro por segundo. La vibración real no se puede ver.
const PASO: f32 = 7.0;
/// Las vueltas de cada banda en el borde de un botón.
const EN_BOTON: [f32; 3] = [3.0, 7.0, 15.0];
/// Los tres hilos de un haz, iguales aquí y en el celular: el grosor y la fuerza
/// del de graves, el de medios y el de agudos.
pub(super) const HAZ: [(f32, f32); 3] = [(2.8, 1.0), (1.7, 0.8), (1.1, 0.6)];
/// Puntos con que se traza un hilo: uno por muestra de su cuerda.
const TRAZOS: usize = super::senal::CUERDA - 1;

/// Sube rápido y baja suave, igual se redibuje lo que se redibuje; `dt` en
/// segundos.
pub(super) fn suavizar(antes: [f32; 3], ahora: [f32; 3], dt: f32) -> [f32; 3] {
    std::array::from_fn(|i| {
        let queda: f32 = if ahora[i] > antes[i] { 0.45 } else { 0.86 };
        let nuevo = ahora[i] + (antes[i] - ahora[i]) * queda.powf(dt / 0.033);
        if nuevo < 0.002 { 0.0 } else { nuevo }
    })
}

/// Cuánto se aparta una línea en el punto `s`, de −1 a 1: las tres bandas
/// guardan su proporción.
fn empuje(bandas: [f32; 3], largos: [f32; 3], s: f32, fase: f32) -> f32 {
    let ondas: f32 = bandas.iter().zip(largos).map(|(b, largo)| b * (s / largo - fase).sin()).sum();
    ondas / bandas.iter().sum::<f32>().max(1.0)
}

/// Un hilo de `a` (donde suena) a `b`, que se abre hasta `alto` a cada lado y se
/// afina en las puntas. `cuerda` dice cuánto se aparta en cada punto del camino
/// (0 en `a`, 1 en `b`), de −1 a 1, y `cuanto`, qué parte queda allí.
pub(super) fn hilo(
    a: Pos2,
    b: Pos2,
    alto: f32,
    cuerda: impl Fn(f32) -> f32,
    cuanto: impl Fn(f32) -> f32,
) -> Vec<Pos2> {
    let camino = b - a;
    let normal = vec2(-camino.y, camino.x) / camino.length().max(1.0);
    (0..=TRAZOS)
        .map(|i| {
            let u = i as f32 / TRAZOS as f32;
            let vientre = ((PI * u).sin() * 1.5).min(1.0) * cuanto(u);
            a + camino * u + normal * (cuerda(u) * alto * vientre)
        })
        .collect()
}

/// Lo que mide cada onda del tiempo de una canción, hasta dónde se aparta y en
/// cuánto se afinan sus puntas: como en el celular.
const EN_TIEMPO: [f32; 3] = [26.0, 13.0, 7.0];
const VAIVEN: f32 = 5.0;
const PUNTA: f32 = 16.0;

/// Lo ya sonado de una canción, de `a` hacia la derecha: una raya que ondula con
/// sus bandas.
pub(super) fn tiempo(a: Pos2, largo: f32, bandas: [f32; 3], fase: f32) -> Vec<Pos2> {
    // Un punto por píxel: con menos, la onda más corta sale a picos.
    let pasos = largo.round().max(1.0) as usize;
    (0..=pasos)
        .map(|i| {
            let x = largo * i as f32 / pasos as f32;
            let punta = (x.min(largo - x) / PUNTA).min(1.0);
            a + vec2(x, VAIVEN * punta * empuje(bandas, EN_TIEMPO.map(|onda| onda / TAU), x, fase))
        })
        .collect()
}

/// Cuánto se aparta el borde de un botón en `u` de su vuelta, de −1 a 1.
pub(super) fn en_boton(bandas: [f32; 3], u: f32, fase: f32) -> f32 {
    empuje(bandas, EN_BOTON.map(|vueltas| 1.0 / (TAU * vueltas)), u, -fase)
}

/// El contorno de un recuadro de esquinas `radio` que baila según sus bandas en
/// el instante `t`, sin apartarse más de `vaiven`.
pub(super) fn aro(rect: Rect, radio: f32, bandas: [f32; 3], vaiven: f32, t: f32) -> Vec<Pos2> {
    // Cada punto con su salida hacia fuera: lados rectos y cuartos de vuelta.
    let dentro = rect.shrink(radio);
    let mut contorno = Vec::new();
    let lados = [
        (vec2(0.0, -1.0), dentro.left_top(), vec2(1.0, 0.0), dentro.width(), dentro.right_top()),
        (vec2(1.0, 0.0), dentro.right_top(), vec2(0.0, 1.0), dentro.height(), dentro.right_bottom()),
        (vec2(0.0, 1.0), dentro.right_bottom(), vec2(-1.0, 0.0), dentro.width(), dentro.left_bottom()),
        (vec2(-1.0, 0.0), dentro.left_bottom(), vec2(0.0, -1.0), dentro.height(), dentro.left_top()),
    ];
    for (n, (fuera, desde, sigue, largo, esquina)) in lados.into_iter().enumerate() {
        let tramos = (largo / 3.0).ceil().max(1.0) as usize;
        contorno.extend((0..tramos).map(|i| (desde + sigue * (largo * i as f32 / tramos as f32), fuera)));
        contorno.extend((0..8).map(|i| {
            let (sen, cos) = ((n as f32 - 1.0 + i as f32 / 8.0) * FRAC_PI_2).sin_cos();
            (esquina, vec2(cos, sen))
        }));
    }
    let mut recorrido = 0.0;
    let mut antes = contorno[0].0 + contorno[0].1 * radio;
    contorno
        .into_iter()
        .map(|(base, fuera)| {
            let en = base + fuera * radio;
            recorrido += en.distance(antes);
            antes = en;
            en + fuera * empuje(bandas, EN_ARO, recorrido, t * PASO) * vaiven
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use eframe::egui::{Rect, pos2, vec2};

    use super::{aro, hilo, suavizar};

    fn caja() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 60.0))
    }

    fn marco(puntos: &[eframe::egui::Pos2]) -> Rect {
        puntos.iter().fold(Rect::NOTHING, |mut r, p| {
            r.extend_with(*p);
            r
        })
    }

    fn cerca(a: Rect, b: Rect) -> bool {
        (a.min - b.min).length() < 0.1 && (a.max - b.max).length() < 0.1
    }

    #[test]
    fn sin_sonido_el_aro_es_el_recuadro() {
        assert!(cerca(marco(&aro(caja(), 12.0, [0.0; 3], 2.5, 1.7)), caja()));
    }

    #[test]
    fn el_aro_baila_sin_salirse_de_su_vaiven() {
        let quieto = aro(caja(), 12.0, [0.0; 3], 2.5, 0.0);
        for t in 0..200 {
            let baila = aro(caja(), 12.0, [1.0; 3], 2.5, t as f32 * 0.05);
            assert!(caja().expand(2.51).contains_rect(marco(&baila)));
            let lo_mas = quieto.iter().zip(&baila).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(lo_mas > 1.0, "{lo_mas}");
        }
    }

    #[test]
    fn el_hilo_se_abre_lo_que_dice_su_cuerda_y_se_afina_en_las_puntas() {
        let raya = |lado: f32| hilo(pos2(0.0, 100.0), pos2(320.0, 100.0), 70.0, |_| lado, |_| 1.0);
        assert_eq!(marco(&raya(0.0)).height(), 0.0);
        let abierta = raya(0.5);
        // En el medio, lo que dice la cuerda; en las puntas, nada.
        assert!((abierta[abierta.len() / 2].y - 135.0).abs() < 0.1, "{:?}", abierta[abierta.len() / 2]);
        assert!((abierta[0].y - 100.0).abs() < 0.1 && (abierta[abierta.len() - 1].y - 100.0).abs() < 0.1);
        assert!(marco(&raya(1.0)).height() <= 70.0 + 0.1);
    }

    #[test]
    fn el_hilo_solo_se_abre_donde_hay_sonido_y_va_de_punta_a_punta() {
        // De pie, de abajo arriba, con sonido solo junto al origen.
        let cerca = |u: f32| if u < 0.3 { 1.0 } else { 0.0 };
        let puntos = hilo(pos2(50.0, 300.0), pos2(50.0, 0.0), 40.0, cerca, |_| 1.0);
        assert!((puntos[0] - pos2(50.0, 300.0)).length() < 0.1);
        assert!((puntos[puntos.len() - 1] - pos2(50.0, 0.0)).length() < 0.1);
        assert!(puntos.iter().any(|p| (p.x - 50.0).abs() > 10.0));
        assert!(puntos.iter().filter(|p| p.y < 200.0).all(|p| (p.x - 50.0).abs() < 0.1));
    }

    #[test]
    fn sube_rapido_baja_suave_y_acaba_quieta() {
        let sube = suavizar([0.0; 3], [1.0; 3], 0.033)[0];
        let baja = 1.0 - suavizar([1.0; 3], [0.0; 3], 0.033)[0];
        assert!(sube > 0.5 && baja < 0.2, "{sube} {baja}");
        let mut onda = [1.0; 3];
        for _ in 0..90 {
            onda = suavizar(onda, [0.0; 3], 0.033);
        }
        assert_eq!(onda, [0.0; 3]);
        // Redibujar el doble de veces no la apaga el doble de rápido.
        let dos = suavizar(suavizar([1.0; 3], [0.0; 3], 0.0165), [0.0; 3], 0.0165);
        assert!((dos[0] - suavizar([1.0; 3], [0.0; 3], 0.033)[0]).abs() < 0.001);
    }
}
