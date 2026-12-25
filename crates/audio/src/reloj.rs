//! Ajuste de reloj: el celular y la PC no cuentan el tiempo igual, así que el
//! sonido se estira o se encoge muy poco para que el colchón no crezca ni se
//! vacíe.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Adjustable, Async, FixedAsync, PolynomialDegree, Resampler};

use crate::{Error, FRECUENCIA, MUESTRAS};

/// Lo máximo que se cambia la velocidad: 0,5 %, que no se nota.
const TOPE: f64 = 0.005;
/// Ganancias del control, por trama.
const PROPORCIONAL: f64 = 0.001;
const INTEGRAL: f64 = 2.5e-7;
/// Cuánto pesa cada lectura nueva del nivel.
const SUAVIZADO: f64 = 0.01;

fn libreria(e: impl std::fmt::Display) -> Error {
    Error::Libreria(e.to_string())
}

pub struct Reloj {
    remuestreo: Async<f32>,
    /// Muestras de salida por cada muestra de entrada, sin corrección.
    base: f64,
    /// Desvío del nivel respecto del objetivo, suavizado.
    desvio: f64,
    acumulado: f64,
    factor: f64,
    /// 1 para la voz; 2, entrelazados, para la música.
    canales: usize,
    /// Se reservan una vez: corregir corre en el hilo de sonido.
    entrada: Vec<f32>,
    salida: Vec<f32>,
}

impl Reloj {
    pub fn nuevo() -> Result<Reloj, Error> {
        Reloj::para(FRECUENCIA)
    }

    /// Para una salida que funciona a `frecuencia` muestras por segundo.
    pub fn para(frecuencia: u32) -> Result<Reloj, Error> {
        Reloj::con(frecuencia, 1)
    }

    /// Para tramas de dos lados entrelazados.
    pub fn musica() -> Result<Reloj, Error> {
        Reloj::musica_para(FRECUENCIA)
    }

    /// La música hacia una salida que funciona a `frecuencia`.
    pub fn musica_para(frecuencia: u32) -> Result<Reloj, Error> {
        Reloj::con(frecuencia, 2)
    }

    fn con(frecuencia: u32, canales: usize) -> Result<Reloj, Error> {
        let base = f64::from(frecuencia) / f64::from(FRECUENCIA);
        let remuestreo =
            Async::new_poly(base, 1.02, PolynomialDegree::Cubic, MUESTRAS, canales, FixedAsync::Input)
                .map_err(libreria)?;
        let salida = vec![0.0; remuestreo.output_frames_max() * canales];
        let entrada = vec![0.0; MUESTRAS * canales];
        Ok(Reloj { remuestreo, base, desvio: 0.0, acumulado: 0.0, factor: 1.0, canales, entrada, salida })
    }

    /// Calcula el factor a partir del nivel del colchón **antes** de sacar la
    /// trama. Menor que 1 significa gastar el colchón más deprisa.
    pub fn ajustar(&mut self, nivel: usize, objetivo: usize) -> f64 {
        self.desvio += SUAVIZADO * (nivel as f64 - objetivo as f64 - self.desvio);
        self.acumulado = (self.acumulado + INTEGRAL * self.desvio).clamp(-TOPE, TOPE);
        self.factor = 1.0 - (PROPORCIONAL * self.desvio + self.acumulado).clamp(-TOPE, TOPE);
        self.factor
    }

    /// Ajusta el factor y devuelve la trama con la velocidad corregida: unas
    /// pocas muestras más o menos que las que entraron.
    pub fn corregir(&mut self, nivel: usize, objetivo: usize, pcm: &[i16]) -> Result<&[f32], Error> {
        if pcm.len() != self.entrada.len() {
            return Err(Error::Formato);
        }
        let factor = self.ajustar(nivel, objetivo);
        self.remuestreo
            .set_resample_ratio(self.base * factor, true)
            .map_err(libreria)?;
        for (destino, m) in self.entrada.iter_mut().zip(pcm) {
            *destino = f32::from(*m) / 32_768.0;
        }
        let cabe = self.salida.len() / self.canales;
        let origen = InterleavedSlice::new(&self.entrada, self.canales, MUESTRAS).map_err(libreria)?;
        let mut destino = InterleavedSlice::new_mut(&mut self.salida, self.canales, cabe).map_err(libreria)?;
        let (_, escritas) = self
            .remuestreo
            .process_into_buffer(&origen, &mut destino, None)
            .map_err(libreria)?;
        Ok(&self.salida[..escritas * self.canales])
    }

    pub fn factor(&self) -> f64 {
        self.factor
    }
}
