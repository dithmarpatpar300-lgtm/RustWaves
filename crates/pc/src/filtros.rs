//! Lo que la PC le hace a la voz antes de que suene: cortes de graves y
//! agudos, anti-acople, ruido, nivelado, efectos y un limitador (el volumen lo pone el celular). Se
//! hace aquí para no gastar la batería del celular. Corre en el hilo de
//! sonido: no reserva memoria.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

use audio::{FRECUENCIA, MUESTRAS};
use enlace::voz::{Agudos, Efecto, Graves, Voz};

use crate::acople::AntiAcople;

const F: f32 = FRECUENCIA as f32;
/// Nada sale por encima de esto (−3 dB).
const LIMITE: f32 = 0.708;
/// Lo que queda del ruido cuando nadie habla (unos −24 dB).
const SUELO_RUIDO: f32 = 0.06;
/// Cuánto sigue abierta la puerta tras la última sílaba, en muestras.
const SOSTEN: u32 = FRECUENCIA * 3 / 20;
/// Nivel medio al que se lleva la voz (−20 dB).
const META: f32 = 0.1;
/// Ventana del cambio de tono: 30 ms.
const VENTANA: f32 = 1440.0;
/// Retraso del eco: 220 ms. La línea sirve también para el cambio de tono.
const LINEA: usize = FRECUENCIA as usize * 22 / 100;

/// Filtro de segundo orden.
#[derive(Clone, Copy)]
pub(crate) struct Paso {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Paso {
    /// Deja pasar lo de arriba (`altos`) o lo de abajo de `hz`.
    fn nuevo(hz: f32, altos: bool, q: f32) -> Paso {
        let (sen, cos) = (TAU * hz / F).sin_cos();
        let alfa = sen / (2.0 * q);
        let a0 = 1.0 + alfa;
        let (borde, medio) =
            if altos { ((1.0 + cos) / 2.0, -(1.0 + cos)) } else { ((1.0 - cos) / 2.0, 1.0 - cos) };
        Paso { b: [borde / a0, medio / a0, borde / a0], a: [-2.0 * cos / a0, (1.0 - alfa) / a0], z: [0.0; 2] }
    }

    /// Quita solo una franja estrecha alrededor de `hz`.
    pub(crate) fn muesca(hz: f32) -> Paso {
        let (sen, cos) = (TAU * hz / F).sin_cos();
        let alfa = sen / 60.0;
        let a0 = 1.0 + alfa;
        let medio = -2.0 * cos / a0;
        Paso { b: [1.0 / a0, medio, 1.0 / a0], a: [medio, (1.0 - alfa) / a0], z: [0.0; 2] }
    }

    pub(crate) fn pasar(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// Los restos diminutos hacen lentísimas las cuentas.
    pub(crate) fn asentar(&mut self) {
        for z in &mut self.z {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
    }
}

/// El nivel por debajo del cual se toma por ruido, de −42 a −24 dB. `None` si
/// no se quita nada. La escala es la de la onda que se dibuja, así la raya del
/// límite cae donde de verdad corta.
fn umbral(ruido: u8) -> Option<f32> {
    (ruido > 0).then(|| 10f32.powf((-42.0 + 18.0 * f32::from(ruido.min(100)) / 100.0) / 20.0))
}

/// El corte de graves: segundo orden.
fn corte_graves(hz: f32) -> Paso {
    Paso::nuevo(hz, true, FRAC_1_SQRT_2)
}

/// El corte de agudos: cuarto orden, 24 dB por octava.
fn corte_agudos(hz: f32) -> [Paso; 2] {
    [Paso::nuevo(hz, false, 0.541_196), Paso::nuevo(hz, false, 1.306_563)]
}

pub struct Filtros {
    graves: Paso,
    graves_puesto: Graves,
    agudos: [Paso; 2],
    agudos_puesto: Agudos,
    anti: AntiAcople,
    /// La ganancia del limitador, que baja de golpe y vuelve despacio.
    tope: f32,
    /// La radio: un teléfono solo deja pasar el centro.
    radio: [Paso; 2],
    envolvente: f32,
    abierta: u32,
    puerta: f32,
    nivel: f32,
    linea: Vec<f32>,
    en: usize,
    fase: f32,
    efecto: Efecto,
}

impl Default for Filtros {
    fn default() -> Filtros {
        Filtros {
            graves: corte_graves(100.0),
            graves_puesto: Graves::Hz100,
            agudos: corte_agudos(8_000.0),
            agudos_puesto: Agudos::K8,
            anti: AntiAcople::default(),
            tope: 1.0,
            radio: [Paso::nuevo(400.0, true, FRAC_1_SQRT_2), Paso::nuevo(3000.0, false, FRAC_1_SQRT_2)],
            envolvente: 0.0,
            abierta: 0,
            puerta: 1.0,
            nivel: 1.0,
            linea: vec![0.0; LINEA],
            en: 0,
            fase: 0.0,
            efecto: Efecto::Ninguno,
        }
    }
}

impl Filtros {
    pub fn aplicar(&mut self, voz: &Voz, pcm: &mut [i16; MUESTRAS]) {
        if voz.efecto != self.efecto {
            // Que no suene después lo que quedó del efecto anterior.
            self.linea.fill(0.0);
            (self.en, self.fase, self.efecto) = (0, 0.0, voz.efecto);
        }
        // Aquí, donde suena, la protección no se puede saltar.
        let voz = &voz.protegida();
        // Un filtro que cambia de frecuencia empieza limpio.
        if voz.graves != self.graves_puesto {
            self.graves_puesto = voz.graves;
            if let Some(hz) = voz.graves.hz() {
                self.graves = corte_graves(hz);
            }
        }
        if voz.agudos != self.agudos_puesto {
            self.agudos_puesto = voz.agudos;
            if let Some(hz) = voz.agudos.hz() {
                self.agudos = corte_agudos(hz);
            }
        }
        if !voz.cruda() {
            self.anti.olvidar();
        }
        let umbral = umbral(voz.ruido);
        // Sin nada puesto y sin pasarse del límite, la voz pasa intacta.
        let nada = !voz.cruda()
            && voz.graves == Graves::No
            && voz.agudos == Agudos::No
            && umbral.is_none()
            && !voz.nivelar
            && voz.efecto == Efecto::Ninguno
            && self.tope == 1.0;
        if nada && pcm.iter().all(|x| x.unsigned_abs() <= (LIMITE * 32_767.0) as u16) {
            return;
        }
        let mut t: [f32; MUESTRAS] = std::array::from_fn(|i| f32::from(pcm[i]) / 32_768.0);
        if voz.graves != Graves::No {
            t.iter_mut().for_each(|x| *x = self.graves.pasar(*x));
            self.graves.asentar();
        }
        if voz.cruda() {
            self.anti.aplicar(voz.acople, &mut t);
        }
        if let Some(umbral) = umbral {
            self.quitar_ruido(umbral, &mut t);
        }
        if voz.agudos != Agudos::No {
            for filtro in &mut self.agudos {
                t.iter_mut().for_each(|x| *x = filtro.pasar(*x));
                filtro.asentar();
            }
        }
        if voz.nivelar {
            // Con el micrófono sin filtrar se sube menos: cada subida acerca el pitido.
            self.nivelar(umbral, if voz.cruda() { 2.0 } else { 4.0 }, &mut t);
        }
        match voz.efecto {
            Efecto::Ninguno => {}
            Efecto::Radio => {
                for x in &mut t {
                    let centro = self.radio.iter_mut().fold(*x, |x, f| f.pasar(x));
                    *x = (centro * 3.0).tanh() * 0.55;
                }
                self.radio.iter_mut().for_each(Paso::asentar);
            }
            Efecto::Grave => self.cambiar_tono(0.78, &mut t),
            Efecto::Aguda => self.cambiar_tono(1.35, &mut t),
            Efecto::Eco => self.eco(&mut t),
        }
        self.limitar(&mut t);
        for (destino, x) in pcm.iter_mut().zip(t) {
            *destino = (x * 32_767.0).round() as i16;
        }
    }

    /// El limitador, que va siempre al final.
    fn limitar(&mut self, t: &mut [f32]) {
        for x in t {
            // Baja de golpe, para que nada pase, y vuelve en unos 40 ms.
            let pide = if x.abs() > LIMITE { LIMITE / x.abs() } else { 1.0 };
            self.tope = pide.min(self.tope + (1.0 - self.tope) * 0.000_5);
            if self.tope > 0.999 && pide == 1.0 {
                self.tope = 1.0;
            }
            *x *= self.tope;
        }
    }

    fn quitar_ruido(&mut self, umbral: f32, t: &mut [f32]) {
        for x in t {
            // La envolvente cae en unos 20 ms.
            self.envolvente = x.abs().max(self.envolvente * 0.999);
            if self.envolvente > umbral {
                self.abierta = SOSTEN;
            }
            let meta = if self.abierta > 0 { 1.0 } else { SUELO_RUIDO };
            self.abierta = self.abierta.saturating_sub(1);
            // Abre en 2 ms para no comerse el arranque; cierra despacio.
            self.puerta += (meta - self.puerta) * if meta > self.puerta { 0.01 } else { 0.000_3 };
            *x *= self.puerta;
        }
        if self.envolvente < 1e-15 {
            self.envolvente = 0.0;
        }
    }

    fn nivelar(&mut self, umbral: Option<f32>, sube: f32, t: &mut [f32]) {
        let medio = (t.iter().map(|x| x * x).sum::<f32>() / t.len() as f32).sqrt();
        self.nivel = self.nivel.min(sube);
        let antes = self.nivel;
        // El silencio no se sube: solo se ajusta mientras hay voz.
        if medio > umbral.unwrap_or(0.0).max(0.006) {
            let meta = (META / medio).clamp(0.5, sube);
            // Baja rápido si grita y sube con calma.
            self.nivel += (meta - self.nivel) * if meta < self.nivel { 0.2 } else { 0.03 };
        }
        let paso = (self.nivel - antes) / t.len() as f32;
        for (i, x) in t.iter_mut().enumerate() {
            *x *= antes + paso * i as f32;
        }
    }

    /// Lee la línea de retraso a otra velocidad, con dos puntas que se turnan.
    fn cambiar_tono(&mut self, razon: f32, t: &mut [f32]) {
        let n = self.linea.len();
        for x in t {
            self.linea[self.en] = *x;
            let leer = |retraso: f32| {
                let donde = (self.en + n) as f32 - retraso - 1.0;
                let (i, resto) = (donde as usize, donde.fract());
                self.linea[i % n] * (1.0 - resto) + self.linea[(i + 1) % n] * resto
            };
            let peso = (PI * self.fase).sin().powi(2);
            *x = leer(self.fase * VENTANA) * peso + leer((self.fase + 0.5).fract() * VENTANA) * (1.0 - peso);
            self.fase = (self.fase + (1.0 - razon) / VENTANA).rem_euclid(1.0);
            self.en = (self.en + 1) % n;
        }
    }

    fn eco(&mut self, t: &mut [f32]) {
        for x in t {
            let antes = self.linea[self.en];
            let guardar = *x + antes * 0.4;
            self.linea[self.en] = if guardar.abs() < 1e-15 { 0.0 } else { guardar };
            *x += antes * 0.45;
            self.en = (self.en + 1) % self.linea.len();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::voz::Captura;
    use std::f32::consts::SQRT_2;

    /// Todo apagado.
    fn nada() -> Voz {
        Voz { ruido: 0, graves: Graves::No, ..Voz::default() }
    }

    /// Captura cruda con los cortes más abiertos.
    fn cruda() -> Voz {
        Voz { captura: Captura::SinTratar, graves: Graves::Hz80, agudos: Agudos::K16, ruido: 20, ..Voz::default() }
    }

    /// Pasa `tramas` tramas de un tono y devuelve lo que sale.
    fn pasar(voz: Voz, hz: f32, amplitud: f32, tramas: usize) -> Vec<f32> {
        let mut filtros = Filtros::default();
        let mut salida = Vec::new();
        for n in 0..tramas {
            let mut pcm: [i16; MUESTRAS] = std::array::from_fn(|i| {
                let s = (n * MUESTRAS + i) as f32 / F;
                (amplitud * (TAU * hz * s).sin() * 32_767.0) as i16
            });
            filtros.aplicar(&voz, &mut pcm);
            salida.extend(pcm.iter().map(|m| f32::from(*m) / 32_768.0));
        }
        salida
    }

    /// Nivel medio de la segunda mitad, ya asentado.
    fn medio(s: &[f32]) -> f32 {
        let s = &s[s.len() / 2..];
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    fn en(amplitud: f32) -> f32 {
        amplitud / SQRT_2
    }

    #[test]
    fn sin_nada_puesto_no_toca_una_muestra() {
        // Por debajo del límite de −3 dB.
        let mut pcm: [i16; MUESTRAS] = std::array::from_fn(|i| (i as i16).wrapping_mul(137) / 2);
        let original = pcm;
        Filtros::default().aplicar(&nada(), &mut pcm);
        assert_eq!(pcm, original);
    }

    #[test]
    fn el_volumen_lo_pone_el_celular_y_aqui_no_se_repite() {
        let subido = medio(&pasar(Voz { volumen: 100, ..nada() }, 600.0, 0.2, 50));
        assert!((subido - en(0.2)).abs() < en(0.2) * 0.02, "{subido}");
    }

    #[test]
    fn con_captura_cruda_se_protege_aunque_lo_guardado_no_lo_diga() {
        let suelta = Voz { captura: Captura::SinTratar, graves: Graves::No, ruido: 0, ..Voz::default() };
        assert!(medio(&pasar(suelta, 30.0, 0.5, 100)) < en(0.5) * 0.15);
        assert!(medio(&pasar(suelta, 11_500.0, 0.5, 100)) < en(0.5) * 0.16);
    }

    #[test]
    fn el_retumbo_se_va_y_la_voz_queda() {
        let voz = Voz { graves: Graves::Hz100, ..nada() };
        assert!(medio(&pasar(voz, 30.0, 0.5, 100)) < en(0.5) * 0.15);
        assert!(medio(&pasar(voz, 600.0, 0.5, 100)) > en(0.5) * 0.95);
        // Cuanto más alto el corte, menos queda de un zumbido de 90 Hz.
        let queda = |graves| medio(&pasar(Voz { graves, ..nada() }, 90.0, 0.5, 100));
        assert!(queda(Graves::Hz150) < queda(Graves::Hz100) && queda(Graves::Hz100) < queda(Graves::Hz80));
    }

    #[test]
    fn el_corte_de_agudos_baja_los_tonos_medidos_y_deja_la_voz() {
        let voz = Voz { agudos: Agudos::K8, ..nada() };
        // Entre 10 y 17 dB menos de 10 a 11,5 kHz.
        assert!(medio(&pasar(voz, 10_000.0, 0.5, 50)) < en(0.5) * 0.32);
        assert!(medio(&pasar(voz, 11_500.0, 0.5, 50)) < en(0.5) * 0.16);
        assert!(medio(&pasar(voz, 1_000.0, 0.5, 50)) > en(0.5) * 0.98);
    }

    #[test]
    fn nada_pasa_del_limite() {
        let fuerte = pasar(nada(), 600.0, 0.99, 50);
        let pico = fuerte.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(pico <= LIMITE + 0.001 && pico > LIMITE * 0.98, "{pico}");
    }

    #[test]
    fn el_pitido_cae_solo_con_captura_cruda() {
        assert!(medio(&pasar(cruda(), 9_398.0, 0.5, 200)) < en(0.5) * 0.1);
        let limpia = Voz { captura: Captura::Limpia, ..cruda() };
        assert!(medio(&pasar(limpia, 9_398.0, 0.5, 200)) > en(0.5) * 0.9);
    }

    #[test]
    fn con_captura_cruda_se_sube_menos() {
        let voz = Voz { nivelar: true, ..cruda() };
        let sube = medio(&pasar(voz, 600.0, 0.03, 300)) / en(0.03);
        assert!(sube > 1.6 && sube < 2.05, "{sube}");
    }

    #[test]
    fn el_ruido_bajo_se_apaga_y_la_voz_pasa() {
        let voz = Voz { ruido: 50, ..nada() };
        // −60 dB: por debajo del umbral. −12 dB: voz.
        assert!(medio(&pasar(voz, 600.0, 0.001, 200)) < en(0.001) * 0.2);
        assert!(medio(&pasar(voz, 600.0, 0.25, 200)) > en(0.25) * 0.95);
    }

    #[test]
    fn nivelar_sube_lo_bajo_y_baja_lo_alto() {
        let voz = Voz { nivelar: true, ..nada() };
        assert!(medio(&pasar(voz, 600.0, 0.03, 300)) > en(0.03) * 2.0);
        assert!(medio(&pasar(voz, 600.0, 0.6, 300)) < en(0.6) * 0.6);
        assert_eq!(medio(&pasar(voz, 600.0, 0.0, 50)), 0.0);
    }

    /// La frecuencia que más suena entre 200 y 900 Hz.
    fn dominante(s: &[f32]) -> f32 {
        let fuerza = |hz: f32| {
            let (re, im) = s.iter().enumerate().fold((0.0f32, 0.0f32), |(re, im), (i, x)| {
                let (sen, cos) = (TAU * hz * i as f32 / F).sin_cos();
                (re + x * cos, im + x * sen)
            });
            re * re + im * im
        };
        (40..=180).map(|n| n as f32 * 5.0).max_by(|a, b| fuerza(*a).total_cmp(&fuerza(*b))).unwrap()
    }

    #[test]
    fn grave_y_aguda_cambian_el_tono() {
        for (efecto, razon) in [(Efecto::Grave, 0.78), (Efecto::Aguda, 1.35)] {
            let s = pasar(Voz { efecto, ..nada() }, 500.0, 0.4, 60);
            let hz = dominante(&s[MUESTRAS * 10..]);
            assert!((hz - 500.0 * razon).abs() <= 30.0, "{efecto:?}: {hz} Hz");
        }
    }

    #[test]
    fn el_eco_repite_a_los_220_ms() {
        let voz = Voz { efecto: Efecto::Eco, ..nada() };
        let mut filtros = Filtros::default();
        let mut salida = Vec::new();
        for n in 0..40 {
            let mut pcm = [0i16; MUESTRAS];
            if n == 0 {
                pcm[0] = 16_000;
            }
            filtros.aplicar(&voz, &mut pcm);
            salida.extend_from_slice(&pcm);
        }
        let sonando: Vec<usize> = (0..salida.len()).filter(|i| salida[*i] != 0).collect();
        assert_eq!(sonando, [0, LINEA]);
        // Al quitarlo no queda nada pendiente.
        let mut pcm = [0i16; MUESTRAS];
        filtros.aplicar(&nada(), &mut pcm);
        assert!(filtros.linea.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn la_radio_recorta_los_extremos() {
        let voz = Voz { efecto: Efecto::Radio, ..nada() };
        let centro = medio(&pasar(voz, 1000.0, 0.1, 50));
        assert!(medio(&pasar(voz, 80.0, 0.1, 50)) < centro * 0.2);
        assert!(medio(&pasar(voz, 12_000.0, 0.1, 50)) < centro * 0.2);
    }
}
