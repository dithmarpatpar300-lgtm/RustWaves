//! `--oido`: cuántas de las tramas que se pierden dejan un hueco que se nota.
//! Sin red ni reloj: la misma versión da siempre la misma cifra.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use audio::codec::Codificador;
use audio::trama::Trama;
use audio::{FRECUENCIA, MUESTRAS};
use enlace::voz::{Graves, Voz};
use pc::{Mezcla, Reproductor, TRAMA, Testigo, cerrojo};

use crate::Azar;

// Fijados antes de ver ningún resultado. Cambiarlos cambia la vara: lo medido
// antes deja de poder compararse.
const SEMILLA: u32 = 0x5257_4156;
/// Lo que puede apartarse una trama, en decibelios, sin contar como hueco.
const UMBRAL_DB: f64 = 6.0;
/// Energía por debajo de la cual es silencio: -50 dB de la escala completa.
const SILENCIO: f64 = 1e-5;
/// 30 segundos.
const TRAMAS: u32 = 3_000;
/// Una de cada tantas se pierde: el 5 %.
const UNA_DE: u32 = 20;

/// Voz de mentira: sílabas con tono, fuerza y timbre distintos, y pausas.
pub fn voz() -> Vec<[i16; MUESTRAS]> {
    let mut azar = Azar(SEMILLA);
    let mut entre = |de: f64, a: f64| de + (a - de) * f64::from(azar.siguiente() % 1_000) / 1_000.0;
    let ritmo = f64::from(FRECUENCIA);
    let mut pcm = Vec::new();
    let mut fase = 0.0f64;
    while pcm.len() < TRAMAS as usize * MUESTRAS {
        let (dura, pausa) = (ritmo * entre(0.12, 0.3), ritmo * entre(0.03, 0.15));
        let (tono, sube) = (entre(100.0, 240.0), entre(-0.2, 0.2));
        let (fuerza, timbre) = (entre(2_000.0, 9_000.0), entre(400.0, 2_500.0));
        for n in 0..dura as usize {
            let va = n as f64 / dura;
            let hz = tono * (1.0 + sube * va);
            fase += hz / ritmo;
            let armonicos = (1..).map(f64::from).take_while(|h| h * hz < 4_000.0);
            let suma: f64 = armonicos
                .map(|h| (std::f64::consts::TAU * h * fase).sin() / (1.0 + ((h * hz - timbre) / 400.0).powi(2)))
                .sum();
            pcm.push((fuerza * (std::f64::consts::PI * va).sin() * suma) as i16);
        }
        pcm.resize(pcm.len() + pausa as usize, 0);
    }
    pcm.as_chunks().0[..TRAMAS as usize].to_vec()
}

/// Cuáles se pierden, de `racha` en `racha`: siempre el 5 %, en sitios al azar y
/// con al menos diez tramas sanas entre una racha y la siguiente.
pub fn perdidas(racha: u32) -> Vec<u32> {
    let mut azar = Azar(SEMILLA);
    let grupo = racha * UNA_DE;
    (0..TRAMAS / grupo)
        .flat_map(|g| {
            let primera = g * grupo + 5 + azar.siguiente() % (grupo - racha - 9);
            primera..primera + racha
        })
        .collect()
}

/// Lo que suena y en qué muestra empieza cada trama que llegó.
struct Tocado {
    salida: Vec<f32>,
    inicios: BTreeMap<u32, f64>,
}

impl Tocado {
    fn tocar(cargas: &[Vec<u8>], tiradas: &[u32]) -> Result<Tocado, audio::Error> {
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        // Sin filtros: aquí se mira lo que se pierde, no lo que se limpia.
        let ajustes = Voz { ruido: 0, graves: Graves::No, ..Voz::default() };
        mezcla.fijar_voz(ajustes);
        let sonadas = Arc::new(Mutex::new(Vec::new()));
        let testigo: Testigo = {
            let sonadas = sonadas.clone();
            Box::new(move |seq, en_cola_ms| cerrojo(&sonadas).push((seq, en_cola_ms)))
        };
        let mut reproductor = Reproductor::nuevo(mezcla.clone(), FRECUENCIA, Some(testigo))?;
        let (mut salida, mut inicios) = (Vec::new(), BTreeMap::new());
        for (seq, carga) in (0u32..).zip(cargas) {
            if !tiradas.contains(&seq) {
                cerrojo(&mezcla.colchon).meter(Trama { seq, carga: carga.clone() }, TRAMA * seq);
            }
            // Suena cuando hay por delante lo que la PC guarda de fábrica.
            if seq as usize + 1 >= ajustes.respuesta.tramas() {
                let mut bloque = [0.0; MUESTRAS];
                reproductor.llenar(&mut bloque);
                for (seq, en_cola_ms) in cerrojo(&sonadas).drain(..) {
                    inicios.insert(seq, salida.len() as f64 + en_cola_ms * f64::from(FRECUENCIA) / 1000.0);
                }
                salida.extend(bloque);
            }
        }
        Ok(Tocado { salida, inicios })
    }

    /// Energía de los 10 ms que le tocan a esa trama. Si se perdió, su sitio
    /// sale de la siguiente que sonó: el ajuste de reloj corre un poco todo.
    fn energia(&self, seq: u32) -> Option<f64> {
        let (siguiente, inicio) = self.inicios.range(seq..).next()?;
        let desde = inicio - f64::from(siguiente - seq) * MUESTRAS as f64;
        let trozo = self.salida.get(desde.round() as usize..)?.get(..MUESTRAS)?;
        Some(trozo.iter().map(|m| f64::from(m * m)).sum::<f64>() / MUESTRAS as f64)
    }
}

/// De las tramas `miradas`, el porcentaje que queda a más de 6 dB de lo que
/// suena sin pérdidas cuando faltan las `tiradas`. Devuelve el de todas y el
/// menor y el mayor de los tres tercios.
pub fn correr(miradas: &[u32], tiradas: &[u32]) -> Result<[f64; 3], audio::Error> {
    // Se codifica todo y después se tira: la siguiente a una perdida lleva su
    // copia de reserva, como en la red.
    let mut codificador = Codificador::nuevo()?;
    let cargas = voz().iter().map(|pcm| codificador.codificar(pcm)).collect::<Result<Vec<_>, _>>()?;
    let (bien, con_perdidas) = (Tocado::tocar(&cargas, &[])?, Tocado::tocar(&cargas, tiradas)?);
    let hueco = |seq: &&u32| match (bien.energia(**seq), con_perdidas.energia(**seq)) {
        (Some(a), Some(b)) => 10.0 * ((a + SILENCIO) / (b + SILENCIO)).log10().abs() > UMBRAL_DB,
        _ => true,
    };
    let porcentaje = |unas: &[u32]| 100.0 * unas.iter().filter(hueco).count() as f64 / unas.len() as f64;
    let tercios = miradas.chunks(miradas.len().div_ceil(3)).map(porcentaje);
    let (menor, mayor) = tercios.fold((f64::INFINITY, 0.0f64), |(a, b), t| (a.min(t), b.max(t)));
    Ok([porcentaje(miradas), menor, mayor])
}
