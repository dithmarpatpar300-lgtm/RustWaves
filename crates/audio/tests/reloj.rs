use audio::MUESTRAS;
use audio::reloj::Reloj;

#[test]
fn en_el_objetivo_no_cambia() {
    let mut r = Reloj::nuevo().unwrap();
    for _ in 0..1000 {
        r.ajustar(3, 3);
    }
    assert!((r.factor() - 1.0).abs() < 0.0001, "{}", r.factor());
}

/// Un emisor que va `ppm` partes por millón más rápido o lento que el altavoz.
/// Devuelve el nivel mínimo y máximo vistos tras el primer minuto y los vacíos.
fn una_hora(ppm: f64) -> (usize, usize, u32) {
    let mut r = Reloj::nuevo().unwrap();
    let objetivo = 3usize;
    let (mut llegadas, mut nivel) = (0.0f64, objetivo);
    let mut pendiente = 0.0f64; // muestras listas para el altavoz
    let (mut minimo, mut maximo, mut vacios) = (usize::MAX, 0, 0);
    for tick in 0..360_000u32 {
        llegadas += 1.0 + ppm * 1e-6;
        while llegadas >= 1.0 {
            llegadas -= 1.0;
            nivel += 1;
        }
        while pendiente < MUESTRAS as f64 {
            if nivel == 0 {
                vacios += u32::from(tick > 6000);
                break;
            }
            let factor = r.ajustar(nivel, objetivo);
            nivel -= 1;
            pendiente += MUESTRAS as f64 * factor;
        }
        pendiente = (pendiente - MUESTRAS as f64).max(0.0);
        if tick > 6000 {
            minimo = minimo.min(nivel);
            maximo = maximo.max(nivel);
        }
    }
    (minimo, maximo, vacios)
}

#[test]
fn una_hora_con_relojes_desfasados_no_desborda() {
    for ppm in [200.0, -200.0, 1000.0] {
        let (minimo, maximo, vacios) = una_hora(ppm);
        assert!(minimo >= 1 && maximo <= 6 && vacios == 0, "{ppm} ppm: {minimo}..{maximo}, {vacios} vacíos");
    }
}

#[test]
fn no_cambia_el_tono() {
    let mut r = Reloj::nuevo().unwrap();
    let mut salida: Vec<i16> = Vec::new();
    for bloque in 0..400 {
        let pcm: Vec<i16> = (0..MUESTRAS)
            .map(|i| {
                let t = (bloque * MUESTRAS + i) as f32 / 48_000.0;
                ((t * 1000.0 * std::f32::consts::TAU).sin() * 16_000.0) as i16
            })
            .collect();
        // El colchón lleno obliga a la corrección máxima.
        salida.extend(r.corregir(12, 3, &pcm).unwrap().iter().map(|m| (m * 32_768.0) as i16));
    }
    assert!(r.factor() < 0.9951);
    let estable = &salida[salida.len() - 96_000..];
    let cruces = estable.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
    let hz = cruces as f64 / 2.0;
    assert!((994.0..=1006.0).contains(&hz), "{hz} Hz");
    // Sin saltos entre bloques: un seno de 1 kHz no sube más de 2100 por muestra.
    let salto = estable.windows(2).map(|w| (i32::from(w[1]) - i32::from(w[0])).abs()).max().unwrap();
    assert!(salto < 2300, "salto {salto}");
}

#[test]
fn una_salida_a_44100_recibe_las_muestras_justas() {
    let mut r = Reloj::para(44_100).unwrap();
    let total: usize = (0..200).map(|_| r.corregir(3, 3, &[0; MUESTRAS]).unwrap().len()).sum();
    assert!(total.abs_diff(88_200) < 100, "{total}");
}
