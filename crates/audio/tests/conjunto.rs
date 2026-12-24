//! Colchón y reloj juntos, en tiempo simulado: sin red ni altavoz reales.

use std::time::Duration;

use audio::MUESTRAS;
use audio::colchon::{Colchon, Paso};
use audio::reloj::Reloj;
use audio::trama::Trama;

#[derive(Default)]
struct Cuenta {
    perdidas: u32,
    vacios: u32,
}

/// Manda una trama cada 10 ms durante un minuto y la salida pide bloques de
/// `bloque` muestras. `retraso_ms` dice cuánto se demora en llegar la enviada
/// en el milisegundo dado. Cuenta solo desde el segundo 30.
fn correr(bloque: usize, retraso_ms: impl Fn(u64) -> u64) -> Cuenta {
    let mut colchon = Colchon::nuevo();
    colchon.fijar_bloque(bloque.div_ceil(MUESTRAS));
    let mut reloj = Reloj::nuevo().unwrap();
    let mut cola = 0usize;
    let mut cuenta = Cuenta::default();
    let (mut enviadas, mut llegadas) = (0u64, 0u64);
    let mut en_viaje: Vec<(u64, u32)> = Vec::new();
    let mut proximo_bloque = 0u64; // en muestras
    for ms in 0..60_000u64 {
        if ms % 10 == 0 {
            // El enlace entrega en orden: nada adelanta a lo anterior.
            llegadas = llegadas.max(ms + retraso_ms(ms));
            en_viaje.push((llegadas, enviadas as u32));
            enviadas += 1;
        }
        while en_viaje.first().is_some_and(|(cuando, _)| *cuando <= ms) {
            let (_, seq) = en_viaje.remove(0);
            colchon.meter(Trama { seq, carga: vec![1] }, Duration::from_millis(ms));
        }
        while proximo_bloque <= ms * 48 {
            proximo_bloque += bloque as u64;
            while cola < bloque {
                let (nivel, objetivo) = (colchon.nivel(), colchon.objetivo());
                let paso = colchon.sacar();
                if ms >= 30_000 {
                    cuenta.perdidas += u32::from(paso == Paso::Perdida);
                    cuenta.vacios += u32::from(matches!(paso, Paso::Vacio | Paso::Esperar));
                }
                if paso == Paso::Esperar {
                    cola = bloque;
                    break;
                }
                cola += reloj.corregir(nivel, objetivo, &[0; MUESTRAS]).unwrap().len();
            }
            cola -= bloque;
        }
    }
    cuenta
}

#[test]
fn bloques_grandes_de_salida_no_pierden_nada() {
    for bloque in [480, 1024, 1920, 2400, 4800] {
        let c = correr(bloque, |_| 1);
        assert_eq!((c.perdidas, c.vacios), (0, 0), "bloque de {bloque}");
    }
}

#[test]
fn las_pausas_repetidas_de_la_red_no_tiran_tramas() {
    // La red se detiene 40 ms dos veces por segundo.
    let c = correr(480, |ms| if ms % 500 < 40 { 41 - ms % 500 } else { 1 });
    assert_eq!(c.perdidas, 0);
    assert!(c.vacios < 30, "{} vacíos en 30 s", c.vacios);
}
