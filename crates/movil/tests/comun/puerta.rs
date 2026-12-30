//! Para las pruebas: se empareja por la puerta que usa Kotlin, mirando el número igual
//! que lo mira la pantalla.

use std::thread::{sleep, spawn};
use std::time::Duration;

use enlace::sesion::Servidor;
use rustwaves::puerta;

use crate::emparejar::escribir;

/// Lo que devuelve la puerta: el número del cliente y la PC para guardar.
pub fn emparejar(servidor: &Servidor, qr: String) -> (i64, String) {
    let intento = puerta::intento();
    let entra =
        spawn(move || puerta::emparejar(intento, &puerta::identidad_nueva().unwrap(), &qr, "", "Prueba").unwrap());
    while puerta::numero(intento) < 0 {
        assert!(!entra.is_finished(), "entró o falló sin enseñar un número");
        sleep(Duration::from_millis(5));
    }
    let numero = format!("{:04}", puerta::numero(intento) & 0xffff);
    escribir(servidor, numero.as_bytes().try_into().unwrap());
    entra.join().unwrap()
}
