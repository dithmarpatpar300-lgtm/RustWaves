use std::time::Duration;

use audio::colchon::{Colchon, Paso};
use audio::reloj::Reloj;
use audio::trama::Trama;

const TICK: Duration = Duration::from_millis(10);

fn trama(seq: u32) -> Trama {
    Trama { seq, carga: seq.to_be_bytes().to_vec() }
}

fn suena(seq: u32) -> Paso {
    Paso::Sonar(seq.to_be_bytes().to_vec())
}

/// El de la música que llega a la PC, con `n` tramas llegando a su hora.
fn largo_con(n: u32) -> Colchon {
    let mut c = Colchon::largo();
    for s in 0..n {
        c.meter(trama(s), TICK * s);
        c.sacar();
    }
    c
}

#[test]
fn el_largo_espera_250_ms() {
    assert_eq!(largo_con(100).objetivo(), 25);
}

#[test]
fn el_largo_aprende_un_atraso() {
    let mut c = largo_con(100);
    c.meter(trama(100), TICK * 100 + Duration::from_millis(400));
    assert_eq!(c.objetivo(), 41);
}

#[test]
fn el_largo_no_aprende_un_corte() {
    let mut c = largo_con(100);
    c.meter(trama(100), TICK * 100 + Duration::from_millis(800));
    assert_eq!(c.objetivo(), 25);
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

/// Sonó hasta la 19 y lleva 6 s sin que llegue nada.
fn vacio_tras_un_hueco() -> Colchon {
    let mut c = Colchon::nuevo();
    for s in 0..20 {
        c.meter(trama(s), TICK * s);
    }
    for _ in 0..620 {
        c.sacar();
    }
    assert_eq!((c.nivel(), c.sacar()), (0, Paso::Esperar));
    c
}

#[test]
fn tras_un_hueco_largo_suena_desde_la_primera_que_llega() {
    let mut c = vacio_tras_un_hueco();
    let suenan: Vec<Paso> = (620..640)
        .map(|s| {
            c.meter(trama(s), TICK * s);
            c.sacar()
        })
        .filter(|p| *p != Paso::Esperar)
        .collect();
    assert_eq!(suenan.first(), Some(&suena(620)));
}

#[test]
fn tras_un_hueco_un_salto_hacia_atras_sigue_esperando() {
    let mut c = vacio_tras_un_hueco();
    let vieja = 0u32.wrapping_sub(1_000);
    for s in 0..49 {
        c.meter(trama(vieja + s), TICK * 620);
        assert_eq!(c.nivel(), 0);
    }
    c.meter(trama(vieja + 49), TICK * 620);
    assert_eq!(c.nivel(), 1);
}

#[test]
fn un_salto_mientras_suena_sigue_esperando() {
    let mut c = Colchon::nuevo();
    for s in 0..2 {
        c.meter(trama(s), TICK * s);
    }
    // Sin tramas guardadas, pero disimulando: todavía suena.
    assert_eq!([c.sacar(), c.sacar(), c.sacar()], [suena(0), suena(1), Paso::Vacio]);
    for s in 0..49 {
        c.meter(trama(620 + s), TICK * 3);
        assert_eq!(c.nivel(), 0);
    }
    c.meter(trama(2), TICK * 3);
    assert_eq!(c.sacar(), suena(2));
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

/// Lo que oye la persona en un tramo: cuántos ratos de 10 ms sin sonido y
/// cuántas tramas se saltaron.
#[derive(Debug, Default, PartialEq)]
struct Cortes {
    mudas: u32,
    saltadas: u32,
}

/// El celular entero, sin sonido: una red que cada `cada_ms` se atasca
/// `atasco_ms` y suelta todo junto, y una salida que pide al paso que marca el
/// ajuste de reloj. Cuenta los cortes desde `desde_ms`.
struct Celular {
    c: Colchon,
    reloj: Reloj,
    ahora_ms: u64,
    enviada: u32,
    tocada: Option<u32>,
    sale: f64,
}

impl Celular {
    fn nuevo() -> Celular {
        let mut c = Colchon::nuevo();
        c.fijar_suelo(4);
        c.adaptar();
        Celular { c, reloj: Reloj::musica().unwrap(), ahora_ms: 0, enviada: 0, tocada: None, sale: 0.0 }
    }

    fn correr(&mut self, hasta_ms: u64, atasco_ms: u64, cada_ms: u64, desde_ms: u64) -> Cortes {
        let mut cortes = Cortes::default();
        while self.ahora_ms < hasta_ms {
            let ahora = self.ahora_ms;
            let atascada = ahora >= cada_ms && ahora % cada_ms < atasco_ms;
            while !atascada && u64::from(self.enviada) * 10 <= ahora {
                self.c.meter(trama(self.enviada), Duration::from_millis(ahora));
                self.enviada += 1;
            }
            while self.sale < 1.0 {
                let nivel = self.c.nivel();
                let paso = self.c.sacar();
                if paso == Paso::Esperar {
                    if self.tocada.is_some() && ahora >= desde_ms {
                        cortes.mudas += 1;
                    }
                    self.sale += 1.0;
                    continue;
                }
                match paso {
                    Paso::Sonar(carga) => {
                        let seq = u32::from_be_bytes(carga.try_into().unwrap());
                        if let Some(antes) = self.tocada.filter(|_| ahora >= desde_ms) {
                            cortes.saltadas += seq - antes - 1;
                        }
                        self.tocada = Some(seq);
                    }
                    _ if ahora >= desde_ms => cortes.mudas += 1,
                    _ => {}
                }
                self.sale += self.reloj.ajustar(nivel, self.c.objetivo());
            }
            self.sale -= 1.0;            self.ahora_ms += 10;
        }
        cortes
    }
}

#[test]
fn tras_los_primeros_atascos_de_la_red_ya_no_hay_cortes() {
    for (atasco, cada) in [(150, 20_000), (120, 90_000)] {
        let cortes = Celular::nuevo().correr(8 * cada, atasco, cada, 2 * cada + atasco);
        assert_eq!(cortes, Cortes::default(), "atasco de {atasco} ms cada {cada}");
    }
}

#[test]
fn con_buena_red_el_margen_adaptable_no_agrega_retraso() {
    let mut celular = Celular::nuevo();
    let cortes = celular.correr(120_000, 0, 1_000_000, 0);
    assert_eq!(cortes, Cortes::default());
    assert_eq!(celular.c.objetivo(), 4);
}

#[test]
fn cuando_la_red_se_calma_el_retraso_vuelve_al_de_antes() {
    let mut celular = Celular::nuevo();
    celular.correr(100_000, 150, 20_000, 0);
    assert!(celular.c.objetivo() > 4, "{}", celular.c.objetivo());
    let cortes = celular.correr(1_000_000, 0, 10_000_000, 110_000);
    assert_eq!(cortes, Cortes::default());
    assert_eq!(celular.c.objetivo(), 4);
    assert!(celular.c.nivel() <= 6, "{}", celular.c.nivel());
}

#[test]
fn con_margen_adaptable_un_corte_largo_tampoco_deja_retraso() {
    let mut celular = Celular::nuevo();
    celular.correr(3_000, 0, 1_000_000, 0);
    celular.correr(9_000, 3_000, 4_000, 0);
    assert!(celular.c.nivel() <= celular.c.objetivo() + 20, "{}", celular.c.nivel());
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
