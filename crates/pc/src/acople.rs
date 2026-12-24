//! Anti-acople: un tono estrecho que se queda en la misma frecuencia es el
//! pitido de un bucle. Se le pone una muesca y se quita cuando el tono se va.
//! Corre en el hilo de sonido: no reserva memoria.

use std::f32::consts::TAU;

use audio::{FRECUENCIA, MUESTRAS};
use enlace::voz::Acople;

use audio::filtro::Filtro;

/// Lo que se mira cada vez: 21 ms, con bandas de 47 Hz.
const N: usize = 1024;
const BANDA: f32 = FRECUENCIA as f32 / N as f32;
const MUESCAS: usize = 4;
/// Cuánto dura una muesca sin que se vuelva a oír su tono: 3 s.
const SUELTA: u32 = 300;
/// Un tono por debajo de −40 dB no molesta.
const SUELO: f32 = 0.01 * N as f32 / 4.0;
/// Cuántas veces tiene que sobresalir de sus vecinas (14 dB). La voz, con sus
/// armónicos seguidos, no llega.
const SOBRESALE: f32 = 25.0;
/// Hasta aquí llegan los armónicos fuertes de la voz.
const HASTA_LA_VOZ: f32 = 4_000.0;

#[derive(Clone, Copy)]
struct Muesca {
    filtro: Filtro,
    banda: usize,
    /// Tramas seguidas sin oír su tono.
    sola: u32,
}

pub struct AntiAcople {
    anillo: Vec<f32>,
    ventana: Vec<f32>,
    giros: Vec<(f32, f32)>,
    re: Vec<f32>,
    im: Vec<f32>,
    potencia: Vec<f32>,
    muescas: [Option<Muesca>; MUESCAS],
    /// La banda del candidato y cuántas tramas lleva ahí.
    seguido: (usize, u32),
}

impl Default for AntiAcople {
    fn default() -> AntiAcople {
        let angulo = |i: usize| TAU * i as f32 / N as f32;
        AntiAcople {
            anillo: vec![0.0; N],
            ventana: (0..N).map(|i| 0.5 - 0.5 * angulo(i).cos()).collect(),
            giros: (0..N / 2).map(|i| (angulo(i).cos(), -angulo(i).sin())).collect(),
            re: vec![0.0; N],
            im: vec![0.0; N],
            potencia: vec![0.0; N / 2],
            muescas: [None; MUESCAS],
            seguido: (0, 0),
        }
    }
}

impl AntiAcople {
    pub fn olvidar(&mut self) {
        self.anillo.fill(0.0);
        self.muescas = [None; MUESCAS];
        self.seguido = (0, 0);
    }

    pub fn aplicar(&mut self, fuerza: Acople, t: &mut [f32; MUESTRAS]) {
        // «Firme» mira desde más abajo y espera menos.
        let (desde_hz, espera) = match fuerza {
            Acople::Suave => (2_000.0, 30),
            Acople::Firme => (500.0, 20),
        };
        self.escuchar(t);
        self.cuidar_muescas();
        self.buscar((desde_hz / BANDA) as usize, espera);
        for muesca in self.muescas.iter_mut().flatten() {
            t.iter_mut().for_each(|x| *x = muesca.filtro.pasar(*x));
            muesca.filtro.asentar();
        }
    }

    /// El espectro de lo último que entró, antes de ponerle nada.
    fn escuchar(&mut self, t: &[f32; MUESTRAS]) {
        self.anillo.copy_within(MUESTRAS.., 0);
        self.anillo[N - MUESTRAS..].copy_from_slice(t);
        for i in 0..N {
            // Cada muestra va ya a su sitio de la transformada (bits al revés).
            let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
            self.re[j] = self.anillo[i] * self.ventana[i];
            self.im[j] = 0.0;
        }
        let mut largo = 2;
        while largo <= N {
            let (mitad, salto) = (largo / 2, N / largo);
            for inicio in (0..N).step_by(largo) {
                for k in 0..mitad {
                    let (c, s) = self.giros[k * salto];
                    let (a, b) = (inicio + k, inicio + k + mitad);
                    let (re, im) = (self.re[b] * c - self.im[b] * s, self.re[b] * s + self.im[b] * c);
                    (self.re[b], self.im[b]) = (self.re[a] - re, self.im[a] - im);
                    (self.re[a], self.im[a]) = (self.re[a] + re, self.im[a] + im);
                }
            }
            largo *= 2;
        }
        for (k, p) in self.potencia.iter_mut().enumerate() {
            *p = self.re[k] * self.re[k] + self.im[k] * self.im[k];
        }
    }

    /// Si en la banda `k` hay un tono suelto.
    fn es_tono(&self, k: usize) -> bool {
        let p = self.potencia[k];
        if p < SUELO * SUELO {
            return false;
        }
        let (mut suma, mut cuantas) = (0.0, 0);
        let desde = k.saturating_sub(20);
        for (j, &otra) in self.potencia.iter().enumerate().take((k + 21).min(N / 2)).skip(desde) {
            if j.abs_diff(k) > 3 {
                suma += otra;
                cuantas += 1;
            }
        }
        p * cuantas as f32 > SOBRESALE * suma
    }

    /// Si la banda `k` tiene al lado otro pico: es un armónico de una voz, no
    /// un pitido, que suena solo.
    fn en_familia(&self, k: usize) -> bool {
        let p = &self.potencia;
        // Los restos de la ventana quedan 31 dB por debajo; aquí se piden 25.
        let piso = p[k] / 300.0;
        (k.saturating_sub(26).max(1)..(k + 27).min(N / 2 - 1))
            .any(|j| j.abs_diff(k) >= 3 && p[j] > piso && p[j] > p[j - 1] && p[j] >= p[j + 1])
    }

    fn cuidar_muescas(&mut self) {
        for i in 0..MUESCAS {
            let Some(mut muesca) = self.muescas[i] else { continue };
            let k = muesca.banda;
            let sigue = (k - 1..=k + 1).any(|k| self.es_tono(k));
            muesca.sola = if sigue { 0 } else { muesca.sola + 1 };
            self.muescas[i] = (muesca.sola <= SUELTA).then_some(muesca);
        }
    }

    fn buscar(&mut self, desde: usize, espera: u32) {
        // Lo que ya tiene muesca no tapa a un segundo tono.
        let libre = |k: usize| self.muescas.iter().flatten().all(|m| m.banda.abs_diff(k) > 2);
        let cima = (desde..N / 2 - 1)
            .filter(|&k| libre(k))
            .max_by(|a, b| self.potencia[*a].total_cmp(&self.potencia[*b]));
        let voz = |k: usize| (k as f32) * BANDA < HASTA_LA_VOZ && self.en_familia(k);
        let Some(k) = cima.filter(|&k| self.es_tono(k) && !voz(k)) else {
            self.seguido = (0, 0);
            return;
        };
        let veces = if self.seguido.0.abs_diff(k) <= 1 { self.seguido.1 + 1 } else { 1 };
        self.seguido = (k, veces);
        if veces < espera {
            return;
        }
        // La frecuencia exacta está entre bandas: se afina con las de al lado.
        let [a, b, c] = [k - 1, k, k + 1].map(|k| self.potencia[k].max(1e-12).ln());
        let resto = (0.5 * (a - c) / (a - 2.0 * b + c)).clamp(-0.5, 0.5);
        let nueva = Muesca { filtro: Filtro::muesca((k as f32 + resto) * BANDA), banda: k, sola: 0 };
        // Un hueco libre o, si no queda, la que más tiempo lleva callada.
        let i = (0..MUESCAS)
            .max_by_key(|&i| self.muescas[i].map_or(u32::MAX, |m| m.sola))
            .unwrap_or(0);
        self.muescas[i] = Some(nueva);
        self.seguido = (0, 0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Pasa `tramas` de lo que dé `onda(segundo)` y devuelve el nivel de las
    /// últimas veinte.
    fn pasar(anti: &mut AntiAcople, fuerza: Acople, tramas: usize, onda: impl Fn(f32) -> f32) -> f32 {
        let mut suma = 0.0;
        for n in 0..tramas {
            let mut t: [f32; MUESTRAS] =
                std::array::from_fn(|i| onda((n * MUESTRAS + i) as f32 / FRECUENCIA as f32));
            anti.aplicar(fuerza, &mut t);
            if n + 20 >= tramas {
                suma += t.iter().map(|x| x * x).sum::<f32>();
            }
        }
        (suma / (20 * MUESTRAS) as f32).sqrt()
    }

    fn tono(hz: f32) -> impl Fn(f32) -> f32 {
        move |s| 0.5 * (TAU * hz * s).sin()
    }

    const ENTERO: f32 = 0.353;

    #[test]
    fn un_pitido_sostenido_cae_a_los_pocos_decimos() {
        for hz in [2_500.0, 9_398.0, 11_590.0] {
            let mut anti = AntiAcople::default();
            assert!(pasar(&mut anti, Acople::Suave, 25, tono(hz)) > ENTERO * 0.9, "{hz}: antes de tiempo");
            let queda = pasar(&mut anti, Acople::Suave, 100, tono(hz));
            assert!(queda < ENTERO * 0.1, "{hz} Hz: queda {queda}");
        }
    }

    #[test]
    fn suave_deja_los_medios_y_firme_no() {
        let mut anti = AntiAcople::default();
        assert!(pasar(&mut anti, Acople::Suave, 150, tono(900.0)) > ENTERO * 0.95);
        let mut anti = AntiAcople::default();
        assert!(pasar(&mut anti, Acople::Firme, 150, tono(900.0)) < ENTERO * 0.1);
    }

    /// Una vocal quieta: armónicos de `f0` realzados por sus tres formantes.
    fn vocal(f0: f32, formantes: [f32; 3]) -> impl Fn(f32) -> f32 {
        move |s| {
            (1..)
                .map(|n| n as f32 * f0)
                .take_while(|hz| *hz < 5_000.0)
                .map(|hz| {
                    let realce: f32 = formantes.iter().map(|f| 1.0 / (1.0 + ((hz - f) / 90.0).powi(2))).sum();
                    (realce + 0.02) * (TAU * hz * s).sin()
                })
                .sum::<f32>()
                * 0.15
        }
    }

    #[test]
    fn una_vocal_sostenida_no_se_toca() {
        let vocales = [
            [730.0, 1090.0, 2440.0],
            [530.0, 1840.0, 2480.0],
            [270.0, 2290.0, 3010.0],
            [570.0, 840.0, 2410.0],
            [300.0, 870.0, 2240.0],
        ];
        for fuerza in [Acople::Suave, Acople::Firme] {
            for f0 in [120.0, 220.0, 350.0, 440.0, 600.0] {
                for formantes in vocales {
                    let mut anti = AntiAcople::default();
                    pasar(&mut anti, fuerza, 150, vocal(f0, formantes));
                    let puestas = anti.muescas.iter().flatten().count();
                    assert_eq!(puestas, 0, "{fuerza:?}, {f0} Hz, {formantes:?}");
                }
            }
        }
    }

    #[test]
    fn una_voz_con_armonicos_que_se_mueve_no_se_toca() {
        // Fundamental de 180 Hz que sube y baja, con sus armónicos hasta 5 kHz.
        let voz = |s: f32| {
            let fase = TAU * 180.0 * s - 12.0 * (TAU * 2.0 * s).cos();
            (1..28).map(|n| (fase * n as f32).sin() / n as f32).sum::<f32>() * 0.2
        };
        let mut anti = AntiAcople::default();
        pasar(&mut anti, Acople::Firme, 300, voz);
        assert!(anti.muescas.iter().all(Option::is_none));
    }

    #[test]
    fn dos_tonos_caen_los_dos_y_la_muesca_se_suelta_sola() {
        let mut anti = AntiAcople::default();
        let dos = |s: f32| 0.4 * (TAU * 4_000.0 * s).sin() + 0.3 * (TAU * 9_000.0 * s).sin();
        assert!(pasar(&mut anti, Acople::Suave, 200, dos) < 0.04);
        assert_eq!(anti.muescas.iter().flatten().count(), 2);
        pasar(&mut anti, Acople::Suave, SUELTA as usize + 10, |_| 0.0);
        assert!(anti.muescas.iter().all(Option::is_none));
    }
}
