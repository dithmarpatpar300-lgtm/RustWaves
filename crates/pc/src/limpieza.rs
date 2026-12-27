//! «Limpiar mientras hablas» y «De lejos»: una pieza que distingue la voz del
//! ruido (`nnnoiseless`) y, tras ella, una subida que solo aprende cuando esa
//! pieza dice que alguien habla. Encendida suma 10 ms de retraso. Corre en el
//! hilo de sonido: no reserva memoria.

use audio::MUESTRAS;
use nnnoiseless::DenoiseState;

/// La pieza trabaja con la escala de los enteros de 16 bits.
const ESCALA: f32 = 32_768.0;
/// Las primeras tramas tras encender salen a medias: mientras, suena la de siempre.
const CALENTAR: u8 = 3;
/// Desde aquí se da por voz lo que entra (de 0 a 1).
const HAY_VOZ: f32 = 0.6;
/// Lo que además tiene que sobresalir del fondo (6 dB): la pieza a veces toma
/// por voz un siseo parejo, y eso no se sube.
const SOBRESALE: f32 = 2.0;
/// Nivel medio al que se lleva la voz (−20 dB), como «Igualar la voz».
const META: f32 = 0.1;
/// Cuánto puede pasar una trama de lo aprendido (8 dB, lo de una sílaba fuerte)
/// sin que se tome por alguien que se acercó.
const SE_ACERCA: f32 = 2.5;

const _: () = assert!(DenoiseState::FRAME_SIZE == MUESTRAS);

pub struct Limpieza {
    pieza: Box<DenoiseState<'static>>,
    /// Tramas seguidas con la pieza encendida, hasta [`CALENTAR`]; 0, apagada.
    calor: u8,
    /// Lo que sube «De lejos» y el nivel de la voz que lleva aprendido.
    ganancia: f32,
    medio: f32,
    /// El fondo: lo más bajo que entró hace poco.
    fondo: f32,
}

impl Default for Limpieza {
    fn default() -> Limpieza {
        let mut pieza = DenoiseState::new();
        // Deja lista la pieza. Sus tablas son de cada hilo: el de sonido las
        // prepara en su primera trama (0,14 ms).
        let ruido: [f32; MUESTRAS] = std::array::from_fn(|i| ((i * 7919) % 2001) as f32 - 1000.0);
        pieza.process_frame(&mut [0.0; MUESTRAS], &ruido);
        Limpieza { pieza, calor: 0, ganancia: 1.0, medio: 0.0, fondo: 1.0 }
    }
}

fn medio(t: &[f32]) -> f32 {
    (t.iter().map(|x| x * x).sum::<f32>() / t.len() as f32).sqrt()
}

impl Limpieza {
    /// Si apagada no le queda nada por hacer a la trama siguiente.
    pub fn quieta(&self) -> bool {
        self.calor == 0 && self.ganancia == 1.0
    }

    /// `sube`: cuánto puede subir «De lejos»; `None`, apagado.
    pub fn aplicar(&mut self, limpiar: bool, sube: Option<f32>, t: &mut [f32; MUESTRAS]) {
        if !limpiar && self.quieta() {
            return;
        }
        let entrada = medio(t);
        let mut habla = 0.0;
        if limpiar || self.calor > 0 {
            let entra = t.map(|x| x * ESCALA);
            let mut sale = [0.0; MUESTRAS];
            habla = self.pieza.process_frame(&mut sale, &entra);
            // Cuánto de lo limpio suena al empezar y al acabar esta trama: al
            // encender y al apagar se cruza, sin chasquido.
            let lista = self.calor == CALENTAR;
            let desde = if lista { 1.0 } else { 0.0 };
            self.calor = if limpiar { (self.calor + 1).min(CALENTAR) } else { 0 };
            let hasta = if self.calor == CALENTAR { 1.0 } else { 0.0 };
            for (i, x) in t.iter_mut().enumerate() {
                let limpia = desde + (hasta - desde) * i as f32 / MUESTRAS as f32;
                *x += (sale[i] / ESCALA - *x) * limpia;
            }
        }
        // Baja al momento y sube unos 2 dB por segundo: entre sílabas se corrige.
        // Un silencio de verdad, como el de un corte, no dice nada del fondo.
        if entrada > 1e-4 {
            self.fondo = entrada.min(self.fondo * 1.002);
        }
        self.acercar(sube, habla > HAY_VOZ && entrada > self.fondo * SOBRESALE, t);
    }

    fn acercar(&mut self, sube: Option<f32>, habla: bool, t: &mut [f32; MUESTRAS]) {
        let antes = self.ganancia;
        match sube {
            // Solo mira el volumen cuando hay voz: del ruido no aprende.
            Some(sube) if habla => {
                let ahora = medio(t);
                self.medio = if self.medio == 0.0 { ahora } else { self.medio + (ahora - self.medio) * 0.05 };
                let cerca = ahora / SE_ACERCA;
                let meta = (META / self.medio.max(cerca).max(1e-5)).clamp(0.5, sube);
                // Baja rápido, más si se acercó de golpe, y sube con calma.
                let paso = if meta >= self.ganancia { 0.05 } else if cerca > self.medio { 0.5 } else { 0.2 };
                self.ganancia += (meta - self.ganancia) * paso;
            }
            Some(sube) => self.ganancia = self.ganancia.min(sube),
            // Al apagarlo vuelve a lo normal en esta misma trama.
            None => (self.ganancia, self.medio) = (1.0, 0.0),
        }
        if antes == 1.0 && self.ganancia == 1.0 {
            return;
        }
        let paso = (self.ganancia - antes) / MUESTRAS as f32;
        for (i, x) in t.iter_mut().enumerate() {
            *x *= antes + paso * i as f32;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use audio::FRECUENCIA;
    use std::f32::consts::TAU;

    /// Ruido parejo y siempre el mismo.
    struct Azar(u32);

    impl Azar {
        fn uno(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
        }
    }

    /// Un ventilador: el siseo sin sus agudos.
    fn ventilador(n: usize, nivel: f32) -> Vec<f32> {
        let (mut azar, mut grave) = (Azar(99), 0.0);
        (0..n)
            .map(|_| {
                grave += (azar.uno() * nivel - grave) * 0.05;
                grave
            })
            .collect()
    }

    /// Algo que la pieza toma por voz: armónicos de un tono que se mueve, con
    /// dos zonas fuertes como las de una vocal, en sílabas.
    fn voz(n: usize, nivel: f32) -> Vec<f32> {
        let f = FRECUENCIA as f32;
        let mut fase = 0.0f32;
        (0..n)
            .map(|i| {
                let s = i as f32 / f;
                let tono = 130.0 + 25.0 * (TAU * 0.7 * s).sin();
                fase = (fase + tono / f).fract();
                let suma: f32 = (1..26)
                    .map(|k| {
                        let hz = k as f32 * tono;
                        let zona = |c: f32, a: f32| (-((hz - c) / a).powi(2)).exp();
                        (TAU * fase * k as f32).sin() * (zona(600.0, 250.0) + 0.5 * zona(1500.0, 300.0) + 0.05)
                    })
                    .sum();
                let silaba = (TAU * 2.0 * s).sin().max(0.0).sqrt();
                suma * silaba * nivel
            })
            .collect()
    }

    fn pasar(l: &mut Limpieza, limpiar: bool, sube: Option<f32>, s: &[f32]) -> Vec<f32> {
        let mut salida = Vec::with_capacity(s.len());
        for trama in s.as_chunks::<MUESTRAS>().0 {
            let mut t = *trama;
            l.aplicar(limpiar, sube, &mut t);
            salida.extend(t);
        }
        salida
    }

    const SEGUNDO: usize = FRECUENCIA as usize;

    #[test]
    fn apagada_no_toca_nada() {
        let s = voz(SEGUNDO, 0.1);
        assert_eq!(pasar(&mut Limpieza::default(), false, None, &s), s);
    }

    #[test]
    fn el_ruido_se_va_y_la_voz_queda() {
        let ruido = ventilador(SEGUNDO * 6, 0.1);
        let sale = pasar(&mut Limpieza::default(), true, None, &ruido);
        assert!(medio(&sale[SEGUNDO * 3..]) < medio(&ruido) * 0.1, "{}", medio(&sale[SEGUNDO * 3..]));
        let v = voz(SEGUNDO * 4, 0.1);
        let sale = pasar(&mut Limpieza::default(), true, None, &v);
        let queda = medio(&sale[SEGUNDO..]) / medio(&v[SEGUNDO..]);
        assert!(queda > 0.7 && queda < 1.2, "{queda}");
    }

    #[test]
    fn de_lejos_sube_una_voz_debil_hasta_su_sitio() {
        let v = voz(SEGUNDO * 12, 0.01);
        let entra = medio(&v[SEGUNDO * 8..]);
        let sale = medio(&pasar(&mut Limpieza::default(), true, Some(16.0), &v)[SEGUNDO * 8..]);
        assert!(sale > entra * 5.0 && sale < META * 1.6, "{entra} -> {sale}");
        // Con menos permiso sube menos.
        let menos = medio(&pasar(&mut Limpieza::default(), true, Some(4.0), &v)[SEGUNDO * 8..]);
        assert!(menos < entra * 4.1 && menos > entra * 2.0, "{entra} -> {menos}");
    }

    #[test]
    fn al_acercarse_de_golpe_no_se_satura() {
        let trama = |nivel: f32| -> [f32; MUESTRAS] {
            std::array::from_fn(|i| nivel * (TAU * 200.0 * i as f32 / FRECUENCIA as f32).sin())
        };
        let mut l = Limpieza::default();
        (0..1_000).for_each(|_| l.acercar(Some(16.0), true, &mut trama(0.01)));
        assert!(l.ganancia > 10.0);
        for n in 0..10 {
            let mut t = trama(0.3);
            l.acercar(Some(16.0), true, &mut t);
            assert!(n < 5 || medio(&t) < 0.4, "trama {n}: {}", medio(&t));
        }
    }

    #[test]
    fn un_minuto_de_ruido_solo_no_lo_hace_subir() {
        // Con este siseo la pieza dice a ratos que hay voz.
        let mut azar = Azar(7);
        let siseo: Vec<f32> = (0..SEGUNDO * 30).map(|_| azar.uno() * 0.006).collect();
        for ruido in [ventilador(SEGUNDO * 30, 0.06), siseo] {
            let mut l = Limpieza::default();
            pasar(&mut l, true, Some(16.0), &ruido);
            assert_eq!(l.ganancia, 1.0);
        }
    }

    #[test]
    fn encender_y_apagar_no_chasquea() {
        let f = FRECUENCIA as f32;
        let tono = |n: usize| -> [f32; MUESTRAS] {
            std::array::from_fn(|i| 0.1 * (TAU * 200.0 * (n * MUESTRAS + i) as f32 / f).sin())
        };
        let mut l = Limpieza { ganancia: 8.0, ..Limpieza::default() };
        let mut antes = 0.0f32;
        for n in 0..60 {
            let mut t = tono(n);
            let puesta = (10..30).contains(&n);
            l.aplicar(puesta, (n < 1 || puesta).then_some(8.0), &mut t);
            for x in t {
                // Entre dos muestras, un tono de 200 Hz subido ×8 no salta más que esto.
                assert!((x - antes).abs() < 0.05, "trama {n}: {antes} -> {x}");
                antes = x;
            }
        }
        assert!(l.quieta());
    }
}
