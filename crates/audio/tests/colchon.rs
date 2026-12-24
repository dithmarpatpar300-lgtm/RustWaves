use std::time::Duration;

use audio::colchon::{Colchon, Paso};
use audio::trama::Trama;

const TICK: Duration = Duration::from_millis(10);

fn trama(seq: u32) -> Trama {
    Trama { seq, carga: seq.to_be_bytes().to_vec() }
}

fn suena(seq: u32) -> Paso {
    Paso::Sonar(seq.to_be_bytes().to_vec())
}

#[test]
fn ordena_lo_que_llega_revuelto() {
    let mut c = Colchon::nuevo();
    for s in [1, 0, 2] {
        c.meter(trama(s), Duration::ZERO);
    }
    for s in 0..3 {
        assert_eq!(c.sacar(), suena(s));
    }
}

#[test]
fn un_hueco_es_una_perdida() {
    let mut c = Colchon::nuevo();
    for s in [0, 2, 3] {
        c.meter(trama(s), TICK * s);
    }
    assert_eq!(c.sacar(), suena(0));
    assert_eq!(c.sacar(), Paso::Perdida);
    assert_eq!(c.sacar(), suena(2));
}

#[test]
fn repetidos_y_tardios_se_ignoran() {
    let mut c = Colchon::nuevo();
    for s in [0, 1, 1, 2] {
        c.meter(trama(s), TICK * s);
    }
    assert_eq!(c.nivel(), 3);
    assert_eq!(c.sacar(), suena(0));
    c.meter(trama(0), TICK * 3);
    assert_eq!(c.nivel(), 2);
    assert_eq!(c.sacar(), suena(1));
}

#[test]
fn la_secuencia_da_la_vuelta() {
    let mut c = Colchon::nuevo();
    let seqs = [u32::MAX - 1, u32::MAX, 0, 1];
    for (i, s) in seqs.iter().enumerate() {
        c.meter(trama(*s), TICK * i as u32);
    }
    for s in seqs {
        assert_eq!(c.sacar(), suena(s));
    }
}

#[test]
fn tras_un_corte_no_queda_retraso() {
    let mut c = Colchon::nuevo();
    for s in 0..20 {
        c.meter(trama(s), TICK * s);
        c.sacar();
    }
    // Tres segundos sin nada y luego todo de golpe.
    for s in 20..320 {
        c.meter(trama(s), Duration::from_secs(4));
    }
    assert!(c.nivel() <= c.objetivo() + 4, "nivel {} objetivo {}", c.nivel(), c.objetivo());
    assert!(matches!(c.sacar(), Paso::Sonar(_)), "tras saltar lo viejo debe sonar");
}

#[test]
fn un_salto_enorme_de_secuencia_no_deja_mudo() {
    let mut c = Colchon::nuevo();
    for s in 0..4 {
        c.meter(trama(s), TICK * s);
    }
    c.sacar();
    let oido = (1_000_000..1_000_100).any(|s| {
        c.meter(trama(s), TICK * 5);
        matches!(c.sacar(), Paso::Sonar(_))
    });
    assert!(oido);
}

#[test]
fn el_objetivo_crece_con_la_wifi_irregular_y_vuelve_a_bajar() {
    let mut c = Colchon::nuevo();
    let meter = |c: &mut Colchon, s: u32, extra_ms: u64| {
        c.meter(trama(s), TICK * s + Duration::from_millis(extra_ms));
        c.sacar();
    };
    for s in 0..300 {
        meter(&mut c, s, 0);
    }
    assert_eq!(c.objetivo(), 2);
    for s in 300..900 {
        meter(&mut c, s, u64::from(s * 37 % 61));
    }
    assert!(c.objetivo() >= 6, "{}", c.objetivo());
    for s in 900..3900 {
        meter(&mut c, s, 0);
    }
    assert!(c.objetivo() <= 3, "{}", c.objetivo());
}

#[test]
fn el_suelo_guarda_de_mas_aunque_la_red_vaya_bien() {
    let mut c = Colchon::nuevo();
    let meter = |c: &mut Colchon, s: u32| {
        c.meter(trama(s), TICK * s);
        c.sacar();
    };
    c.fijar_suelo(8);
    assert_eq!(c.objetivo(), 8);
    for s in 0..100 {
        meter(&mut c, s);
    }
    assert_eq!(c.objetivo(), 8);
    // Al empezar de nuevo por una cuenta reiniciada, el suelo sigue.
    for s in 1_000_000..1_000_200 {
        meter(&mut c, s);
    }
    assert_eq!(c.objetivo(), 8);
    c.fijar_suelo(2);
    meter(&mut c, 1_000_200);
    assert!(c.objetivo() < 8, "{}", c.objetivo());
}

#[test]
fn se_rechaza_un_paquete_mal_formado() {
    let bueno = trama(7).codificar();
    let t = Trama::leer(&bueno).unwrap();
    assert_eq!((t.seq, t.carga), (7, 7u32.to_be_bytes().to_vec()));
    let largo = Trama { seq: 1, carga: vec![0; 401] }.codificar();
    let malos: [&[u8]; 4] = [&[], &[2, 0, 0, 0, 0, 1], &[1, 0, 0, 0, 0], &largo];
    for m in malos {
        assert!(Trama::leer(m).is_err(), "{m:?}");
    }
}

#[test]
fn quedarse_sin_tramas_un_momento_se_disimula_sin_reiniciar() {
    let mut c = Colchon::nuevo();
    for s in 0..2 {
        c.meter(trama(s), TICK * s);
    }
    assert_eq!(c.sacar(), suena(0));
    assert_eq!(c.sacar(), suena(1));
    // La 2 todavía no llega: se disimula sin darla por perdida.
    assert_eq!(c.sacar(), Paso::Vacio);
    c.meter(trama(2), TICK * 3);
    assert_eq!(c.sacar(), suena(2));
    // Un silencio largo sí es un corte.
    let pasos: Vec<Paso> = (0..8).map(|_| c.sacar()).collect();
    assert_eq!(pasos.iter().filter(|p| **p == Paso::Vacio).count(), 5);
    assert_eq!(pasos.last(), Some(&Paso::Esperar));
}

#[test]
fn si_el_emisor_vuelve_a_contar_desde_cero_se_recupera_pronto() {
    let mut c = Colchon::nuevo();
    for s in 0..30_000 {
        c.meter(trama(s), TICK * s);
        c.sacar();
    }
    let oido = (0..200).position(|s| {
        c.meter(trama(s), TICK * (30_000 + s));
        matches!(c.sacar(), Paso::Sonar(_))
    });
    assert!(oido.is_some_and(|n| n <= 60), "{oido:?}");
}

#[test]
fn un_solo_numero_disparatado_no_descoloca_nada() {
    let mut c = Colchon::nuevo();
    for s in 0..4 {
        c.meter(trama(s), TICK * s);
    }
    c.meter(trama(2_000_000_000), TICK * 4);
    for s in 0..4 {
        assert_eq!(c.sacar(), suena(s));
    }
    // Una pausa de la red y vuelve la secuencia normal.
    c.sacar();
    c.meter(trama(4), TICK * 8);
    assert_eq!(c.sacar(), suena(4));
}
