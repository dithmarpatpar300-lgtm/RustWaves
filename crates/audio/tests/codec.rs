use audio::codec::{Codificador, Decodificador};
use audio::{MAX_CARGA, MUESTRAS};

fn tono(bloque: usize) -> [i16; MUESTRAS] {
    std::array::from_fn(|i| {
        let t = (bloque * MUESTRAS + i) as f32 / 48_000.0;
        ((t * 440.0 * std::f32::consts::TAU).sin() * 12_000.0) as i16
    })
}

fn energia(pcm: &[i16]) -> f64 {
    pcm.iter().map(|m| f64::from(*m).powi(2)).sum::<f64>() / pcm.len() as f64
}

#[test]
fn un_tono_va_y_vuelve() {
    let mut c = Codificador::nuevo().unwrap();
    let mut d = Decodificador::nuevo().unwrap();
    let (mut entra, mut sale) = (0.0, 0.0);
    for b in 0..100 {
        let pcm = tono(b);
        let carga = c.codificar(&pcm).unwrap();
        assert!((1..=MAX_CARGA).contains(&carga.len()), "{}", carga.len());
        let oido = d.decodificar(Some(&carga)).unwrap();
        if b >= 10 {
            entra += energia(&pcm);
            sale += energia(&oido);
        }
    }
    let decibelios = 10.0 * (sale / entra).log10();
    assert!(decibelios.abs() < 3.0, "{decibelios} dB");
}

#[test]
fn una_perdida_no_deja_silencio() {
    let mut c = Codificador::nuevo().unwrap();
    let mut d = Decodificador::nuevo().unwrap();
    for b in 0..30 {
        d.decodificar(Some(&c.codificar(&tono(b)).unwrap())).unwrap();
    }
    let disimulo = d.decodificar(None).unwrap();
    assert!(energia(&disimulo) > energia(&tono(30)) / 10.0);
}

#[test]
fn la_basura_no_rompe_el_decodificador() {
    let mut c = Codificador::nuevo().unwrap();
    let mut d = Decodificador::nuevo().unwrap();
    // Una trama que dice durar más de 10 ms y bytes sin sentido.
    for basura in [&[0xffu8; 400][..], &[0x03, 0xff, 0xff], &[]] {
        let _ = d.decodificar(Some(basura));
    }
    assert!(d.decodificar(Some(&[0x03, 0xff, 0xff])).is_err());
    d.decodificar(Some(&c.codificar(&tono(0)).unwrap())).unwrap();
}
