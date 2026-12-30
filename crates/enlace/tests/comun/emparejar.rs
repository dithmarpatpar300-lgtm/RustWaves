//! Para las pruebas: se empareja como lo haría una persona, escribiendo en la PC el
//! número que enseña el celular. Lo incluyen con `#[path]` las de todos los programas.

use std::future::pending;

use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::sesion::{NoEntre, Pide, Servidor, Sesion, emparejar};

/// Escribe en la PC lo que sale en el celular.
pub fn escribir(servidor: &Servidor, cifras: [u8; 4]) {
    // Copiado antes de contestar: contestar cambia lo que se está mirando.
    let pide = servidor.pide().borrow().clone();
    let Pide::Pregunta(quien) = pide else { panic!("el celular tiene un número y la PC no pregunta: {pide:?}") };
    servidor.contestar(quien.n, cifras);
}

// No todas las que lo incluyen emparejan así.
#[allow(dead_code)]
pub async fn con(servidor: &Servidor, yo: &Identidad, i: &Invitacion) -> Result<Sesion, NoEntre> {
    emparejar(yo, i, "Prueba", |cifras| escribir(servidor, cifras), pending()).await
}
