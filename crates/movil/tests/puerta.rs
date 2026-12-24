//! Lo que Kotlin llama, probado sin Kotlin.

use rustwaves::puerta;

#[test]
fn un_identificador_inventado_o_cerrado_no_tumba_nada() {
    assert_eq!(puerta::estado(99), puerta::SIN_CLIENTE);
    assert!(!puerta::enviar(99, &[0; 480]));
    puerta::cerrar(99);

    let pc = format!("{} 127.0.0.1:9", enlace::identidad::Identidad::nueva().unwrap().huella());
    let id = puerta::reconectar(&puerta::identidad_nueva().unwrap(), &pc).unwrap();
    assert_eq!(puerta::estado(id), 0);
    puerta::cerrar(id);
    assert_eq!(puerta::estado(id), puerta::SIN_CLIENTE);
    assert!(!puerta::enviar(id, &[0; 480]));
}

#[test]
fn lo_mal_formado_se_rechaza() {
    let identidad = puerta::identidad_nueva().unwrap();
    assert!(puerta::reconectar(b"basura", "nada").is_err());
    assert!(puerta::reconectar(&identidad, "nada").is_err());
    assert!(puerta::emparejar(&identidad, "https://ejemplo.invalid").is_err());

    let pc = format!("{} 127.0.0.1:9", enlace::identidad::Identidad::nueva().unwrap().huella());
    let id = puerta::reconectar(&identidad, &pc).unwrap();
    assert!(!puerta::enviar(id, &[0; 100]), "una trama son 480 muestras");
    puerta::cerrar(id);
}
