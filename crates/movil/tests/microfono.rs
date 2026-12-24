//! Qué micrófono toca según lo elegido, lo que hay y lo que se cayó.

use enlace::estado::Clase::{Bluetooth, Cable, Celular};
use rustwaves::microfono::{
    Eleccion, Mirada, Preferencia as P, Vigilia, elegir, en_numeros, vigilar, vigilar_en_numeros,
};

const NO: bool = false;
const SI: bool = true;

#[test]
fn la_tabla_de_casos() {
    // Preferencia, hay cable, hay Bluetooth, lo caído → usar, respaldo,
    // volver, aviso del Bluetooth y lo que queda caído.
    let casos = [
        (P::Auto, NO, NO, None, Celular, NO, NO, NO, None),
        (P::Auto, SI, SI, None, Cable, NO, NO, SI, None),
        (P::Auto, NO, SI, None, Celular, NO, NO, SI, None),
        (P::Celular, SI, SI, None, Celular, NO, NO, SI, None),
        (P::Bluetooth, SI, SI, None, Bluetooth, NO, NO, NO, None),
        (P::Bluetooth, NO, NO, None, Celular, NO, NO, NO, None),
        // Lo elegido que no está cae en Automático.
        (P::Bluetooth, SI, NO, None, Cable, NO, NO, NO, None),
        (P::Cable, NO, SI, None, Celular, NO, NO, SI, None),
        // Con algo caído, el celular, haya lo que haya.
        (P::Bluetooth, NO, NO, Some(Bluetooth), Celular, SI, NO, NO, Some(Bluetooth)),
        (P::Bluetooth, NO, SI, Some(Bluetooth), Celular, SI, SI, NO, Some(Bluetooth)),
        (P::Bluetooth, SI, NO, Some(Bluetooth), Celular, SI, NO, NO, Some(Bluetooth)),
        (P::Auto, NO, NO, Some(Cable), Celular, SI, NO, NO, Some(Cable)),
        // El cable que vuelve borra su caída.
        (P::Auto, SI, NO, Some(Cable), Cable, NO, NO, NO, None),
    ];
    for (p, cable, bt, caido, usar, respaldo, volver, aviso_bt, queda) in casos {
        assert_eq!(
            elegir(p, cable, bt, caido, false),
            Eleccion { usar, caido: queda, respaldo, volver, aviso_bt },
            "{p:?} cable={cable} bt={bt} caido={caido:?}"
        );
    }
}

/// El Bluetooth elegido que no estaba al empezar a hablar no toma la voz solo
/// al aparecer: se ofrece.
#[test]
fn el_bluetooth_que_llega_hablando_se_ofrece() {
    let casos = [
        // Hay cable, hay Bluetooth → usar, volver.
        (NO, NO, Celular, NO),
        (NO, SI, Celular, SI),
        (SI, SI, Cable, SI),
    ];
    for (cable, bt, usar, volver) in casos {
        assert_eq!(
            elegir(P::Bluetooth, cable, bt, None, true),
            Eleccion { usar, caido: None, respaldo: false, volver, aviso_bt: false },
            "cable={cable} bt={bt}"
        );
    }
    // Sin haberlo elegido no hay nada que ofrecer.
    assert!(!elegir(P::Auto, false, true, None, true).volver);
}

/// Lo que cruza a Kotlin: bits 0-1 usar, 2 respaldo, 3 volver, 4 aviso, 5-6 caído.
#[test]
fn los_numeros_de_kotlin() {
    assert_eq!(en_numeros(0, true, true, 0, false), 1 | 1 << 4);
    assert_eq!(en_numeros(3, true, true, 0, false), 2);
    assert_eq!(en_numeros(3, false, true, 2, false), 1 << 2 | 1 << 3 | 2 << 5);
    assert_eq!(en_numeros(0, false, false, 1, false), 1 << 2 | 1 << 5);
    assert_eq!(en_numeros(3, false, true, 0, true), 1 << 3);
    // Un número que no existe es Automático.
    assert_eq!(en_numeros(9, true, false, 9, false), 1);
}

fn mirada(pedido: enlace::estado::Clase, entra: Option<bool>) -> Mirada {
    Mirada { pedido, presente: true, entra, silenciado: false, llamada: false, desde_ms: 10_000 }
}

/// Aplica las miradas una tras otra; dice en cuál se dio por caído.
fn cae_en(miradas: &[Mirada]) -> Option<usize> {
    let mut vigilia = Vigilia::default();
    for (i, m) in miradas.iter().enumerate() {
        let (despues, cayo) = vigilar(vigilia, *m);
        if cayo {
            return Some(i);
        }
        vigilia = despues;
    }
    None
}

#[test]
fn un_cambio_de_ruta_de_un_instante_no_es_caida() {
    let bien = mirada(Bluetooth, Some(true));
    let otro = mirada(Bluetooth, Some(false));
    // Silenciar y volver muy seguido: el enlace se cierra y se vuelve a abrir.
    assert_eq!(cae_en(&[bien, otro, otro, bien, otro, otro, otro, bien]), None);
    // Un segundo entero por otro lado, sí.
    assert_eq!(cae_en(&[bien, otro, otro, otro, otro]), Some(4));
    // Una ruta que no se sabe ni suma ni borra.
    let nada = mirada(Bluetooth, None);
    assert_eq!(cae_en(&[bien, nada, nada, nada, nada, nada]), None);
    assert_eq!(cae_en(&[bien, otro, otro, nada, otro, otro]), Some(5));
}

#[test]
fn si_desaparece_se_cae_al_momento() {
    let mut fuera = mirada(Bluetooth, Some(true));
    fuera.presente = false;
    assert_eq!(cae_en(&[fuera]), Some(0));
    // Aunque otra app tenga el micrófono: al soltarlo hay que saberlo.
    fuera.silenciado = true;
    assert_eq!(cae_en(&[fuera]), Some(0));
    // Con una llamada, nada se cae.
    fuera.llamada = true;
    assert_eq!(cae_en(&[fuera]), None);
}

#[test]
fn con_otra_app_o_una_llamada_la_ruta_no_cuenta() {
    let bien = mirada(Bluetooth, Some(true));
    let mut callado = mirada(Bluetooth, Some(false));
    callado.silenciado = true;
    assert_eq!(cae_en(&[bien, callado, callado, callado, callado, callado]), None);
    let mut llamada = mirada(Bluetooth, Some(false));
    llamada.llamada = true;
    assert_eq!(cae_en(&[bien, llamada, llamada, llamada, llamada, llamada]), None);
}

#[test]
fn el_bluetooth_que_no_llega_en_tres_segundos() {
    let mut otro = mirada(Bluetooth, Some(false));
    otro.desde_ms = 2_000;
    assert_eq!(cae_en(&[otro, otro, otro, otro, otro]), None);
    otro.desde_ms = 3_001;
    assert_eq!(cae_en(&[otro]), Some(0));
}

#[test]
fn el_cable_solo_cae_si_desaparece_y_el_celular_nunca() {
    let otro = mirada(Cable, Some(false));
    assert_eq!(cae_en(&[otro, otro, otro, otro, otro]), None);
    let mut celular = mirada(Celular, Some(false));
    celular.presente = false;
    assert_eq!(cae_en(&[celular]), None);
}

/// Bit 0 llegó, 1-3 miradas malas, 4 cayó; la ruta es una clase, o -1.
#[test]
fn la_vigilia_en_numeros() {
    let v = vigilar_en_numeros(0, 2, true, 2, false, false, 500);
    assert_eq!(v, 1);
    let v = vigilar_en_numeros(v, 2, true, 0, false, false, 750);
    assert_eq!(v, 1 | 1 << 1);
    assert_eq!(vigilar_en_numeros(v, 2, true, -1, false, false, 1_000), v);
    assert_ne!(vigilar_en_numeros(v, 2, false, -1, false, false, 1_000) & 16, 0);
}
