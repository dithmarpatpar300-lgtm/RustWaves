//! Las seis cifras con que se dibuja un sonido, y cómo salen de los trozos
//! sueltos que da Android de lo que suena en este celular. Nada del sonido se
//! guarda: de un trozo a otro solo se recuerda el ritmo de cada banda.

use std::f32::consts::TAU;

use audio::FRECUENCIA;
use audio::bandas::Bandas;

/// Lo que se añade para compensar los bordes suavizados: quitan 4,3 dB.
const COMPENSA: f32 = 1.633;

pub(crate) struct Ondas {
    ritmos: [f32; 3],
}

impl Default for Ondas {
    fn default() -> Ondas {
        // El más lento que se dibuja: un grave que no cabe entero en un trozo no
        // dice su tono, y sin ritmo la cuerda quedaría quieta.
        Ondas { ritmos: [1.5; 3] }
    }
}

impl Ondas {
    /// `onda`: muestras de 8 bits sin signo, con el cero en 128. `milihercios`,
    /// a cuántas por segundo; 0, no se sabe.
    pub(crate) fn medir(&mut self, onda: &[u8], milihercios: i32) -> [u8; 6] {
        // `Bandas` supone 48 kHz. Con 44,1 los cortes se corren un 8 %, que no se ve;
        // con el doble o más se toma una muestra de cada tantas.
        let normal = FRECUENCIA * 1_000;
        let cada = ((milihercios.max(0).cast_unsigned() + normal / 2) / normal).clamp(1, 4) as usize;
        let cuantas = onda.len().div_ceil(cada);
        let muestras = || onda.iter().step_by(cada).map(|&m| (f32::from(m) - 128.0) / 128.0);
        // Un silencio puede no caer justo en 128.
        let centro = muestras().sum::<f32>() / cuantas.max(1) as f32;
        // Los trozos no son seguidos: el salto de uno a otro sonaría a agudo. Cada
        // uno se mide aparte y con los bordes en cero.
        let borde = |i: usize| (0.5 - 0.5 * (TAU * i as f32 / cuantas as f32).cos()) * COMPENSA;
        let mut bandas = Bandas::default();
        let niveles = bandas.medir(muestras().enumerate().map(|(i, m)| (m - centro) * borde(i)));
        for (suyo, nuevo) in self.ritmos.iter_mut().zip(bandas.ritmos()) {
            if nuevo > 0.0 {
                *suyo = nuevo;
            }
        }
        empacar(niveles, self.ritmos)
    }
}

/// Las alturas de graves, medios y agudos, de 0 a 255, y sus ritmos en sextos.
/// Es lo que espera quien dibuja, aquí y en la PC.
pub(crate) fn empacar(niveles: [f32; 3], ritmos: [f32; 3]) -> [u8; 6] {
    let [g, m, a] = niveles.map(|n| (n * 255.0).round() as u8);
    let [rg, rm, ra] = ritmos.map(|r| (r * 6.0).round() as u8);
    [g, m, a, rg, rm, ra]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un segundo de un tono como lo da Android: 20 trozos con huecos en medio.
    /// Lo peor de cada banda: la suya, lo más bajo; las otras, lo más alto.
    fn a_saltos(hz: f32, por_segundo: u32, banda: usize) -> ([u8; 3], [u8; 3]) {
        let mut ondas = Ondas::default();
        let (mut peor, mut ritmos) = (std::array::from_fn(|k| if k == banda { 255 } else { 0 }), [0; 3]);
        for trozo in 0..20u32 {
            // 37 muestras de más, para que cada uno empiece en otro sitio del tono.
            let desde = trozo * (por_segundo / 20 + 37);
            let muestra = |i: u32| {
                let t = (desde + i) as f32 / por_segundo as f32;
                (128.0 + 100.0 * (TAU * hz * t).sin()).round() as u8
            };
            let onda: Vec<u8> = (0..1024).map(muestra).collect();
            let [g, m, a, rg, rm, ra] = ondas.medir(&onda, por_segundo.cast_signed() * 1_000);
            for (k, nivel) in [g, m, a].into_iter().enumerate() {
                peor[k] = if k == banda { nivel.min(peor[k]) } else { nivel.max(peor[k]) };
            }
            ritmos = [rg, rm, ra];
        }
        (peor, ritmos)
    }

    #[test]
    fn cada_tono_sale_en_su_banda_aunque_llegue_a_saltos() {
        for por_segundo in [44_100, 48_000, 96_000] {
            let mut antes = 0;
            for (banda, hz) in [100.0, 1_000.0, 8_000.0].into_iter().enumerate() {
                let (niveles, ritmos) = a_saltos(hz, por_segundo, banda);
                for (k, nivel) in niveles.into_iter().enumerate() {
                    // En 10 o 20 ms un tono siempre se asoma algo a la banda vecina.
                    let bien = if k == banda { nivel > 180 } else { nivel < 128 };
                    assert!(bien, "{hz} Hz a {por_segundo}: {niveles:?}");
                }
                // Más agudo, más rápido.
                assert!(ritmos[banda] > antes, "{hz} Hz a {por_segundo}: {ritmos:?}");
                antes = ritmos[banda];
            }
        }
    }

    #[test]
    fn el_silencio_da_cero() {
        // También el que no cae en el centro, y lo que no trae nada.
        for onda in [&[128; 1024][..], &[127; 1024], &[0; 1024], &[]] {
            for milihercios in [48_000_000, 0, -1, i32::MAX] {
                let [g, m, a, ..] = Ondas::default().medir(onda, milihercios);
                assert_eq!([g, m, a], [0; 3]);
            }
        }
    }

    #[test]
    fn un_grave_que_no_cabe_entero_tambien_se_mueve() {
        let onda: Vec<u8> = (0..1024).map(|i| (128.0 + 100.0 * (TAU * 40.0 * i as f32 / 48_000.0).sin()) as u8).collect();
        let [graves, .., grave, _, _] = Ondas::default().medir(&onda, 48_000_000);
        assert!(graves > 150 && grave > 0, "{graves} {grave}");
    }

    #[test]
    fn se_empaca_como_en_la_pc() {
        assert_eq!(empacar([0.0, 0.5, 1.0], [1.0, 0.5, 2.0]), [0, 128, 255, 6, 3, 12]);
    }
}
