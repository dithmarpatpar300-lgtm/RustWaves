use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use audio::MUESTRAS;
use audio::codec::Codificador;
use audio::trama::Trama;
use pc::consola::Consola;
use pc::{Mezcla, Reproductor, cerrojo};

/// Una consola congelada: no termina de escribir hasta que la suelten.
struct Congelada(Receiver<()>);

impl Write for Congelada {
    fn write(&mut self, datos: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        Ok(datos.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn una_consola_congelada_no_detiene_a_quien_avisa() {
    let (_suelta, espera) = channel();
    let consola = Consola::nueva(Congelada(espera));
    let antes = Instant::now();
    for n in 0..1_000 {
        consola.decir(format!("aviso {n}"));
    }
    assert!(antes.elapsed() < Duration::from_secs(1));
}

#[test]
fn lo_que_entra_al_colchon_sale_con_sonido() {
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    let mut codificador = Codificador::nuevo().unwrap();
    for seq in 0..5u32 {
        let pcm: [i16; MUESTRAS] = std::array::from_fn(|n| {
            let t = (seq as usize * MUESTRAS + n) as f32 / 48_000.0;
            ((t * 440.0 * std::f32::consts::TAU).sin() * 8_000.0) as i16
        });
        let carga = codificador.codificar(&pcm).unwrap();
        cerrojo(&mezcla.colchon).meter(Trama { seq, carga }, Duration::from_millis(u64::from(seq) * 10));
    }
    let mut reproductor = Reproductor::nuevo(mezcla, 48_000, None).unwrap();
    let mut bloque = vec![0.0; MUESTRAS];
    let mut pico = 0.0f32;
    for _ in 0..4 {
        reproductor.llenar(&mut bloque);
        pico = bloque.iter().fold(pico, |p, m| p.max(m.abs()));
    }
    assert!(pico > 0.1, "{pico}");
}
