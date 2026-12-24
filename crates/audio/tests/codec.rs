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

/// Silencio y, desde la trama 5, algo parecido a una voz: perder justo la
/// primera es lo que el disimulo no puede adivinar.
fn arranque(bloque: usize) -> [i16; MUESTRAS] {
    std::array::from_fn(|i| {
        let t = (bloque * MUESTRAS + i) as f32 / 48_000.0;
        let armonico = |n: f32| (t * 150.0 * n * std::f32::consts::TAU).sin();
        if bloque < 5 { 0 } else { ([1.0, 2.0, 3.0, 4.0, 5.0f32].map(armonico).into_iter().sum::<f32>() * 3_000.0) as i16 }
    })
}

#[test]
fn la_copia_de_reserva_recupera_la_trama_perdida() {
    // Las tres calidades que manda el celular. La baja no lleva copia: para
    // meterla, Opus tendría que recortar los agudos; queda como sin ella.
    for bits in [24_000, 32_000, 64_000] {
        let mut c = Codificador::nuevo().unwrap();
        c.calidad(bits).unwrap();
        let cargas: Vec<_> = (0..7).map(|b| c.codificar(&arranque(b)).unwrap()).collect();
        let [mut entero, mut disimulado, mut recuperado] = [0, 1, 2].map(|_| Decodificador::nuevo().unwrap());
        for carga in &cargas[..5] {
            for d in [&mut entero, &mut disimulado, &mut recuperado] {
                d.decodificar(Some(carga)).unwrap();
            }
        }
        let bien = entero.decodificar(Some(&cargas[5])).unwrap();
        let error = |oido: [i16; MUESTRAS]| {
            energia(&std::array::from_fn::<i16, MUESTRAS, _>(|i| oido[i].saturating_sub(bien[i])))
        };
        let sin = error(disimulado.decodificar(None).unwrap());
        let con = error(recuperado.recuperar(&cargas[6]).unwrap());
        let tope = if bits == 24_000 { sin } else { sin / 2.0 };
        assert!(con <= tope, "{bits} bit/s: error {con:.0} con la copia, {sin:.0} sin ella");
        // Los agudos no se tocan: voz híbrida de banda completa, trama de 10 ms.
        assert_eq!(cargas[6][0] >> 3, 14, "{bits} bit/s");
    }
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
