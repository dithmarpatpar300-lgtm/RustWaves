//! Controlar la PC desde el celular. Lo que se le pide y lo que ella cuenta lo
//! lleva [`enlace::manejo`]; sin conexión no se pide ni se enseña nada.

use enlace::control::{Mira, Orden};
use enlace::manejo::EnControl;

use crate::cliente::{Cliente, Estado};

impl Cliente {
    fn conectado(&self) -> bool {
        self.estado() == Estado::Conectado
    }

    /// Qué está mirando la persona: la PC solo cuenta eso. Se recuerda aunque
    /// no haya conexión. `programa` es el que acaba de elegir (`None`, el que ya
    /// estaba; 0, el que diga la PC): sin señal no se elige.
    pub fn mirar(&self, que: Mira, baile: bool, programa: Option<u16>) {
        self.mando.mirar(que, baile, programa, self.conectado());
    }

    /// Una orden a la música, de una en una. Sin señal, sin permiso o con otra
    /// en camino no hace nada; un salto sí reemplaza al salto anterior.
    pub fn mandar(&self, programa: u16, orden: Orden) {
        if self.conectado() {
            self.mando.mandar(programa, orden);
        }
    }

    /// Mueve una barra (`programa` 0, toda la PC). Solo vale el último valor.
    pub fn mover(&self, programa: u16, valor: u8) {
        if self.conectado() {
            self.mando.mover(programa, valor);
        }
    }

    /// Lo que hay que enseñar; `None` sin conexión.
    pub fn control(&self) -> Option<EnControl> {
        self.conectado().then(|| self.mando.ver())
    }

    /// La carátula de número `numero`, si es la que ha llegado.
    pub fn control_caratula(&self, numero: u16) -> Option<Vec<u8>> {
        self.conectado().then(|| self.mando.caratula(numero))?
    }

    /// Las bandas de lo que suena en la PC, mientras sigan llegando.
    pub fn control_baile(&self) -> Option<[u8; 6]> {
        self.conectado().then(|| self.mando.baile())?
    }
}
