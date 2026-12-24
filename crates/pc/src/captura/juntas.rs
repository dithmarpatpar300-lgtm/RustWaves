//! Junta lo capturado de varias apps en un solo sonido, amplificando cada una.

use std::collections::VecDeque;

use audio::MUESTRAS_MUSICA;
use audio::bandas::Bandas;

/// Lo que se espera a las demás antes de sacar un trozo.
const COLCHON: usize = MUESTRAS_MUSICA;
/// Lo que se guarda de cada una como mucho: 100 ms.
const TOPE: usize = MUESTRAS_MUSICA * 10;
/// Amplificado nunca pasa de la escala: si la supera de largo, a esa app le
/// subieron el volumen y lo capturado sería un estruendo.
const ESTRUENDO: f32 = 2.0;

pub(crate) struct Juntas {
    colas: Vec<Cola>,
}

/// Lo de una app: lo que falta sacar y cómo sonó su último trozo.
struct Cola {
    app: u16,
    ganancia: f32,
    cola: VecDeque<f32>,
    bandas: Bandas,
    medida: [f32; 3],
}

impl Juntas {
    /// De cada una, su número de app y por cuánto se multiplica.
    pub(crate) fn nuevas(tomas: impl IntoIterator<Item = (u16, f32)>) -> Juntas {
        let cola = |(app, ganancia)| {
            Cola { app, ganancia, cola: VecDeque::new(), bandas: Bandas::default(), medida: [0.0; 3] }
        };
        Juntas { colas: tomas.into_iter().map(cola).collect() }
    }

    /// Cómo sonó cada una en el último trozo sacado.
    pub(crate) fn medidas(&self) -> Vec<(u16, [f32; 3])> {
        self.colas.iter().map(|c| (c.app, c.medida)).collect()
    }

    pub(crate) fn meter(&mut self, cual: usize, muestras: &[f32]) {
        let Cola { ganancia, cola, .. } = &mut self.colas[cual];
        let estruendo = muestras.iter().any(|m| (m * *ganancia).abs() > ESTRUENDO);
        cola.extend(muestras.iter().map(|m| if estruendo { 0.0 } else { m * *ganancia }));
        cola.drain(..cola.len().saturating_sub(TOPE));
    }

    /// Un trozo, si alguna ya trajo de sobra.
    pub(crate) fn sacar(&mut self) -> Option<[i16; MUESTRAS_MUSICA]> {
        let hay = self.colas.iter().any(|c| c.cola.len() >= MUESTRAS_MUSICA + COLCHON);
        hay.then(|| self.resto())
    }

    /// Un trozo con lo que haya, relleno de silencio.
    pub(crate) fn resto(&mut self) -> [i16; MUESTRAS_MUSICA] {
        let mut suma = [0.0f32; MUESTRAS_MUSICA];
        for Cola { cola, bandas, medida, .. } in &mut self.colas {
            // Los dos lados en uno, para medir; lo que falte es silencio.
            let mut uno = [0.0f32; MUESTRAS_MUSICA / 2];
            for (i, (s, m)) in suma.iter_mut().zip(cola.drain(..cola.len().min(MUESTRAS_MUSICA))).enumerate() {
                *s += m;
                uno[i / 2] += m / 2.0;
            }
            *medida = bandas.medir(uno);
        }
        // La conversión ya recorta lo que se pasa de la escala.
        suma.map(|m| (m * 32_767.0) as i16)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const BAJO: f32 = 0.00001;

    fn trozo(valor: f32) -> Vec<f32> {
        vec![valor; MUESTRAS_MUSICA]
    }

    #[test]
    fn amplifica_cada_una_y_las_suma() {
        let mut j = Juntas::nuevas([(1, 1.0 / BAJO), (2, 0.5 / BAJO)]);
        j.meter(0, &trozo(0.25 * BAJO));
        j.meter(1, &trozo(0.5 * BAJO));
        assert_eq!(j.sacar(), None, "aún no hay de sobra");
        j.meter(0, &trozo(0.25 * BAJO));
        let salido = j.sacar().expect("ya hay");
        assert!(salido.iter().all(|&m| (16_380..=16_386).contains(&m)), "{}", salido[0]);
        // De la primera queda un trozo; la segunda va callada.
        assert!((8_190..=8_193).contains(&j.resto()[0]));
        assert_eq!(j.resto(), [0; MUESTRAS_MUSICA]);
    }

    #[test]
    fn una_app_sin_bajar_no_llega_como_estruendo() {
        let mut j = Juntas::nuevas([(1, 1.0 / BAJO)]);
        j.meter(0, &trozo(0.3));
        assert_eq!(j.resto(), [0; MUESTRAS_MUSICA]);
    }

    #[test]
    fn lo_que_se_pasa_se_recorta_y_no_da_la_vuelta() {
        let mut j = Juntas::nuevas([(1, 1.0), (2, 1.0)]);
        j.meter(0, &trozo(0.9));
        j.meter(1, &trozo(0.9));
        assert_eq!(j.resto()[0], i16::MAX);
    }

    #[test]
    fn cada_app_se_mide_por_su_lado() {
        let tono = |hz: f32| -> Vec<f32> {
            (0..2 * MUESTRAS_MUSICA)
                .map(|i| 0.3 * (std::f32::consts::TAU * hz * (i / 2) as f32 / 48_000.0).sin())
                .collect()
        };
        let mut j = Juntas::nuevas([(4, 1.0), (9, 1.0)]);
        j.meter(0, &tono(100.0));
        j.meter(1, &tono(8_000.0));
        for _ in 0..2 {
            j.resto();
        }
        let [(a, [graves, _, sin_agudos]), (b, [sin_graves, _, agudos])] = j.medidas()[..] else { panic!("dos") };
        assert_eq!((a, b), (4, 9));
        assert!(graves > 0.6 && agudos > 0.6, "{graves} {agudos}");
        assert!(sin_agudos < 0.15 && sin_graves < 0.15, "{sin_agudos} {sin_graves}");
        // Sin más sonido, su onda se queda quieta.
        j.resto();
        j.resto();
        assert!(j.medidas().iter().all(|(_, b)| b.iter().all(|&n| n < 0.05)), "{:?}", j.medidas());
    }

    #[test]
    fn no_guarda_de_mas() {
        let mut j = Juntas::nuevas([(1, 1.0)]);
        for _ in 0..100 {
            j.meter(0, &trozo(0.1));
        }
        assert_eq!(j.colas[0].cola.len(), TOPE);
    }
}
