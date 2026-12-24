//! Cuánto suena cada banda, para que las ondas que se dibujan salgan de lo que
//! de verdad llega.

use crate::filtro::Filtro;

/// Hasta aquí son graves.
const GRAVES_HZ: f32 = 300.0;
/// Desde aquí son agudos.
const AGUDOS_HZ: f32 = 3_000.0;

/// Separa el sonido en graves, medios y agudos. Recuerda lo anterior: hay que
/// usar la misma para cada fuente. No reserva memoria.
#[derive(Clone, Copy)]
pub struct Bandas {
    graves: [Filtro; 2],
    medios: [Filtro; 4],
    agudos: [Filtro; 2],
    /// Por banda: si la última muestra iba por arriba, cuántas muestras hace
    /// que cruzó hacia arriba (si ya cruzó) y el tono que se midió.
    arriba: [bool; 3],
    desde: [Option<u32>; 3],
    tonos: [f32; 3],
}

/// Desde este nivel el tono de una banda se cree; por debajo son restos.
const SE_OYE: f32 = 0.05;

/// Cuarto orden en dos pasadas: con menos, un tono se asoma en la banda vecina.
fn corte(hz: f32, altos: bool) -> [Filtro; 2] {
    [Filtro::nuevo(hz, altos, 0.541_196), Filtro::nuevo(hz, altos, 1.306_563)]
}

impl Default for Bandas {
    fn default() -> Bandas {
        let [a, b] = corte(GRAVES_HZ, true);
        let [c, d] = corte(AGUDOS_HZ, false);
        Bandas {
            graves: corte(GRAVES_HZ, false),
            medios: [a, b, c, d],
            agudos: corte(AGUDOS_HZ, true),
            arriba: [false; 3],
            desde: [None; 3],
            tonos: [0.0; 3],
        }
    }
}

impl Bandas {
    /// Lo que suena en este tramo (mono, de −1 a 1): graves, medios y agudos, cada
    /// uno de 0 (−48 dB o menos) a 1 (−8 dB o más).
    pub fn medir(&mut self, muestras: impl IntoIterator<Item = f32>) -> [f32; 3] {
        let (mut sumas, mut cuantas) = ([0.0f32; 3], 0u32);
        // Los ciclos enteros de cada banda en este tramo, y lo que duraron.
        let (mut ciclos, mut duraron) = ([0u32; 3], [0u32; 3]);
        let pasar = |filtros: &mut [Filtro], x: f32| filtros.iter_mut().fold(x, |x, f| f.pasar(x));
        for x in muestras {
            let salidas = [pasar(&mut self.graves, x), pasar(&mut self.medios, x), pasar(&mut self.agudos, x)];
            for (k, y) in salidas.into_iter().enumerate() {
                sumas[k] += y * y;
                self.desde[k] = self.desde[k].map(|d| d.saturating_add(1));
                if y > 0.0 && !self.arriba[k] {
                    if let Some(d) = self.desde[k].replace(0) {
                        ciclos[k] += 1;
                        duraron[k] = duraron[k].saturating_add(d);
                    } else {
                        self.desde[k] = Some(0);
                    }
                }
                self.arriba[k] = y > 0.0;
            }
            cuantas += 1;
        }
        self.graves.iter_mut().chain(&mut self.medios).chain(&mut self.agudos).for_each(Filtro::asentar);
        let niveles = sumas.map(|suma| {
            let rms = (suma / cuantas.max(1) as f32).sqrt();
            ((20.0 * rms.max(1e-6).log10() + 48.0) / 40.0).clamp(0.0, 1.0)
        });
        for k in 0..3 {
            if niveles[k] > SE_OYE && duraron[k] > 0 {
                self.tonos[k] = (crate::FRECUENCIA * ciclos[k]) as f32 / duraron[k] as f32;
            }
        }
        niveles
    }

    /// El tono que más pesa en cada banda, en Hz; el último que se oyó, o 0.
    pub fn tonos(&self) -> [f32; 3] {
        self.tonos
    }

    /// Los vaivenes por segundo que se dibujan por cada tono. La vibración real
    /// no se puede ver: se reduce, y más agudo sigue siendo más rápido. La regla
    /// vive aquí para que la PC y el celular dibujen igual.
    pub fn ritmos(&self) -> [f32; 3] {
        self.tonos.map(|hz| if hz > 0.0 { (1.5 * (hz.max(60.0) / 60.0).powf(0.62)).min(40.0) } else { 0.0 })
    }
}

#[cfg(test)]
mod pruebas {
    use std::f32::consts::TAU;

    use super::Bandas;
    use crate::FRECUENCIA;

    /// Un segundo de tonos sumados, medido en tramas de 10 ms: la última.
    fn medir(tonos: &[(f32, f32)]) -> [f32; 3] {
        let mut bandas = Bandas::default();
        let muestra = |i: u32| {
            let t = i as f32 / FRECUENCIA as f32;
            tonos.iter().map(|(hz, amplitud)| amplitud * (TAU * hz * t).sin()).sum::<f32>()
        };
        let mut ultima = [0.0; 3];
        for trama in 0..100 {
            ultima = bandas.medir((trama * 480..(trama + 1) * 480).map(muestra));
        }
        ultima
    }

    /// La banda `si` se ve y las otras dos casi no.
    fn solo(niveles: [f32; 3], si: usize) {
        for (i, nivel) in niveles.into_iter().enumerate() {
            let bien = if i == si { nivel > 0.7 } else { nivel < 0.15 };
            assert!(bien, "banda {i}: {niveles:?}");
        }
    }

    #[test]
    fn cada_tono_sale_en_su_banda() {
        solo(medir(&[(100.0, 0.3)]), 0);
        solo(medir(&[(1_000.0, 0.3)]), 1);
        solo(medir(&[(8_000.0, 0.3)]), 2);
    }

    #[test]
    fn dos_tonos_salen_en_sus_dos_bandas() {
        let [graves, medios, agudos] = medir(&[(100.0, 0.3), (8_000.0, 0.3)]);
        assert!(graves > 0.7 && agudos > 0.7 && medios < 0.2, "{graves} {medios} {agudos}");
    }

    #[test]
    fn el_nivel_sigue_a_la_fuerza_del_sonido() {
        let (fuerte, bajo) = (medir(&[(1_000.0, 0.3)])[1], medir(&[(1_000.0, 0.03)])[1]);
        // Diez veces menos son 20 dB: media escala.
        assert!((fuerte - bajo - 0.5).abs() < 0.03, "{fuerte} {bajo}");
    }

    /// Un segundo de un tono, medido en tramas de 10 ms.
    fn oido(hz: f32) -> Bandas {
        let mut bandas = Bandas::default();
        for trama in 0..100 {
            let muestra = |i: u32| 0.3 * (TAU * hz * i as f32 / FRECUENCIA as f32).sin();
            bandas.medir((trama * 480..(trama + 1) * 480).map(muestra));
        }
        bandas
    }

    #[test]
    fn dice_el_tono_de_cada_banda() {
        // A 100 Hz no cabe ni un ciclo entero en una trama: se recuerda entre ellas.
        for (hz, banda) in [(100.0, 0), (1_000.0, 1), (8_000.0, 2)] {
            let tono = oido(hz).tonos()[banda];
            assert!((tono - hz).abs() < hz * 0.05, "{hz}: {tono}");
        }
    }

    #[test]
    fn el_ritmo_que_se_dibuja_sube_con_el_tono() {
        assert_eq!(Bandas::default().ritmos(), [0.0; 3]);
        let (grave, agudo) = (oido(100.0).ritmos()[0], oido(8_000.0).ritmos()[2]);
        // Reducido para que el ojo lo siga: entre 1,5 y 40 vaivenes por segundo.
        assert!(grave > 1.5 && grave < 3.0 && agudo > 25.0 && agudo <= 40.0, "{grave} {agudo}");
    }

    #[test]
    fn sin_sonido_no_hay_onda() {
        assert_eq!(medir(&[]), [0.0; 3]);
        assert_eq!(Bandas::default().medir(std::iter::empty()), [0.0; 3]);
    }
}
