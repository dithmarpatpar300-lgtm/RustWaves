use std::f32::consts::TAU;

use audio::codec::{CodificadorMusica, DecodificadorMusica};
use audio::reloj::Reloj;
use audio::trama::Trama;
use audio::{MAX_CARGA, MUESTRAS, MUESTRAS_MUSICA};

/// Un tono de 440 Hz solo a la izquierda, entrelazado.
fn izquierda(bloque: usize) -> [i16; MUESTRAS_MUSICA] {
    std::array::from_fn(|i| {
        let t = (bloque * MUESTRAS + i / 2) as f32 / 48_000.0;
        if i % 2 == 0 { ((t * 440.0 * TAU).sin() * 12_000.0) as i16 } else { 0 }
    })
}

fn energia(pcm: &[i16], lado: usize) -> f64 {
    pcm.iter().skip(lado).step_by(2).map(|m| f64::from(*m).powi(2)).sum()
}

fn comprimir(c: &mut CodificadorMusica, pcm: &[i16; MUESTRAS_MUSICA]) -> Vec<u8> {
    let mut salida = [0u8; MAX_CARGA];
    let n = c.codificar_en(pcm, &mut salida).unwrap();
    assert!(n > 0);
    salida[..n].to_vec()
}

#[test]
fn el_estereo_va_y_vuelve_sin_mezclar_los_lados() {
    let mut c = CodificadorMusica::nuevo().unwrap();
    let mut d = DecodificadorMusica::nuevo().unwrap();
    let (mut entra, mut sale, mut otro) = (0.0, 0.0, 0.0);
    for b in 0..100 {
        let pcm = izquierda(b);
        let oido = d.decodificar(Some(&comprimir(&mut c, &pcm))).unwrap();
        if b >= 10 {
            entra += energia(&pcm, 0);
            sale += energia(&oido, 0);
            otro += energia(&oido, 1);
        }
    }
    assert!((10.0 * (sale / entra).log10()).abs() < 3.0, "{}", sale / entra);
    assert!(10.0 * (otro / sale).log10() < -30.0, "{}", otro / sale);
}

#[test]
fn una_perdida_se_disimula_y_la_basura_se_rechaza() {
    let mut c = CodificadorMusica::nuevo().unwrap();
    let mut d = DecodificadorMusica::nuevo().unwrap();
    for b in 0..30 {
        d.decodificar(Some(&comprimir(&mut c, &izquierda(b)))).unwrap();
    }
    assert!(energia(&d.decodificar(None).unwrap(), 0) > 0.0);
    assert!(d.decodificar(Some(&[])).is_err());
    assert!(d.decodificar(Some(&[0x03, 0xff, 0xff])).is_err());
}

#[test]
fn el_reloj_corrige_la_musica_sin_mezclar_los_lados() {
    let mut r = Reloj::musica().unwrap();
    let mut por_lado = 0;
    for b in 0..200 {
        // El colchón está de más: hay que gastarlo un poco antes.
        let sale = r.corregir(10, 4, &izquierda(b)).unwrap();
        assert_eq!(sale.len() % 2, 0);
        por_lado += sale.len() / 2;
        assert!(sale.iter().skip(1).step_by(2).all(|m| *m == 0.0));
    }
    assert!((200 * 480 * 99 / 100..200 * 480).contains(&por_lado), "{por_lado}");
}

#[test]
fn a_mas_calidad_cada_trama_pesa_mas_y_cabe() {
    let peso = |mut c: CodificadorMusica| {
        let mut semilla = 1u32;
        let mut total = 0;
        for _ in 0..100 {
            // Ruido: lo que más cuesta comprimir.
            let pcm: [i16; MUESTRAS_MUSICA] = std::array::from_fn(|_| {
                semilla = semilla.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (semilla >> 16) as i16 / 3
            });
            let n = comprimir(&mut c, &pcm).len();
            assert!(n <= MAX_CARGA);
            total += n;
        }
        total
    };
    let normal = peso(CodificadorMusica::nuevo().unwrap());
    let alta = peso(CodificadorMusica::nuevo_a(192_000).unwrap());
    assert!(alta > normal * 5 / 4, "{alta} frente a {normal}");
}

#[test]
fn el_reloj_de_la_musica_sirve_a_otra_frecuencia() {
    let mut r = Reloj::musica_para(44_100).unwrap();
    for b in 0..20 {
        let sale = r.corregir(25, 25, &izquierda(b)).unwrap();
        assert_eq!(sale.len() % 2, 0);
        assert!((436..=446).contains(&(sale.len() / 2)), "{}", sale.len() / 2);
    }
}

#[test]
fn la_musica_y_la_voz_no_se_confunden() {
    let musica = [&Trama::cabecera_musica(7)[..], &[9]].concat();
    assert!(Trama::leer(&musica).is_err());
    let t = Trama::leer_musica(&musica).unwrap();
    assert_eq!((t.seq, t.carga), (7, vec![9]));
    assert!(Trama::leer_musica(&Trama { seq: 7, carga: vec![9] }.codificar()).is_err());
}
