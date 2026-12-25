use std::time::Duration;

use audio::MUESTRAS;
use audio::codec::Decodificador;
use banco::{Emisor, Informe, Opciones, correr, corte, oido};

fn mudo(segundos: u64, carga: bool) -> Informe {
    let opciones = Opciones { perdida: 5, deriva: 200, segundos, mudo: true, carga };
    let r = pc::prioridad::entorno().unwrap().block_on(correr(opciones, |_| {})).unwrap();
    println!("{r:?}");
    r
}

#[test]
fn el_sonido_cruza_el_enlace_aunque_se_pierdan_paquetes() {
    let r = mudo(8, false);
    // Cifras holgadas: aquí no se miden tiempos.
    assert!(r.sonadas > 100, "{r:?}");
    assert!(r.perdidas > 5, "{r:?}");
}

/// Mide tiempos y ocupa todos los núcleos un minuto.
#[test]
#[ignore = "a pedido: cargo test -p banco -- --ignored"]
fn un_minuto_con_la_pc_ocupada_sin_cortes() {
    let r = mudo(60, true);
    assert_eq!(r.vacios, 0, "{r:?}");
    assert!(r.retraso.p95 < 80.0, "{r:?}");
}

#[test]
fn la_que_sigue_a_una_perdida_lleva_su_copia() {
    // Qué se pierde no depende de lo que suena: se busca una entre sanas.
    let callado = [0; MUESTRAS];
    let mut emisor = Emisor::nuevo(20).unwrap();
    let llegan: Vec<bool> = (0..200).map(|seq| emisor.siguiente(seq, &callado).unwrap().is_some()).collect();
    let falta = (10..199).find(|&n| llegan[n - 1] && !llegan[n] && llegan[n + 1]).unwrap();

    // La voz empieza justo en la que se pierde.
    let mut emisor = Emisor::nuevo(20).unwrap();
    let mut oye = Decodificador::nuevo().unwrap();
    let mut recuperada = None;
    for n in 0..=falta + 1 {
        let pcm: [i16; MUESTRAS] = std::array::from_fn(|m| {
            let t = (n * MUESTRAS + m) as f32 / 48_000.0;
            let armonicos = [1.0, 2.0, 3.0, 4.0, 5.0f32].map(|h| (t * 150.0 * h * std::f32::consts::TAU).sin());
            if n < falta { 0 } else { (armonicos.iter().sum::<f32>() * 3_000.0) as i16 }
        });
        let trama = emisor.siguiente(n as u32, &pcm).unwrap();
        if n < falta {
            oye.decodificar(trama.as_ref().map(|t| &t.carga[..])).unwrap();
        } else if let Some(trama) = trama {
            recuperada = Some(oye.recuperar(&trama.carga).unwrap());
        }
    }
    let pico = recuperada.unwrap().iter().fold(0, |p, m| p.max(m.unsigned_abs()));
    assert!(pico > 2_000, "{pico}");
}

#[test]
fn el_oido_no_ve_huecos_donde_no_se_pierde_nada() {
    for racha in [1, 3] {
        let perdidas = oido::perdidas(racha);
        assert_eq!(perdidas.len(), 150);
        assert_eq!(oido::correr(&perdidas, &[]).unwrap(), [0.0; 3], "de {racha} en {racha}");
    }
    // Y ve alguno cuando se pierden de tres en tres: solo la última tiene copia
    // de reserva.
    let rafagas = oido::perdidas(3);
    assert!(oido::correr(&rafagas, &rafagas).unwrap()[0] > 0.0);
}

#[test]
fn tras_el_corte_se_sabe_cuanto_tardo_o_que_no_volvio() {
    let cortar = |ms| corte::correr(Duration::from_millis(ms));
    // Con 11 segundos sin noticias la sesión se da por perdida: no vuelve.
    let entorno = pc::prioridad::entorno().unwrap();
    let (corto, eterno) = entorno.block_on(async { tokio::join!(cortar(300), cortar(11_000)) });
    let (corto, eterno) = (corto.unwrap(), eterno.unwrap());
    assert!(corto.iter().all(|t| t.is_some_and(|t| t < corte::ESPERA)), "{corto:?}");
    assert_eq!(eterno, [None; 3]);
}
