//! Qué enseñan los controles de música del sistema, y qué hacer con sus botones y
//! con las teclas de música del teclado, que llegan por ahí. Ponerlos es cosa de
//! `crate::controles`: solo existen en Windows.

use super::Ventana;
use super::lado::nombre;
use super::musica::{cancion, corto, solo_botones};
use crate::manejada::{Lugar, Mandos, Toque};
use crate::motor::Orden;

/// Lo que enseñan.
#[derive(Clone, PartialEq, Eq)]
pub struct Puestos {
    /// El de la canción; si no se sabe, la app, o que es la del celular.
    pub titulo: String,
    /// Si no se sabe, el nombre del celular.
    pub artista: String,
    pub mandos: Mandos,
}

/// Sin sus textos: no pueden acabar en un registro.
impl std::fmt::Debug for Puestos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Puestos").field("mandos", &self.mandos).finish_non_exhaustive()
    }
}

/// Los controles del sistema: los de Windows, o unos de mentira en las pruebas.
pub trait Controles {
    /// Los pone o los cambia; con `None`, los quita.
    fn poner(&self, que: Option<Puestos>);
    /// Lo siguiente que se pidió con ellos, si hay algo.
    fn toque(&self) -> Option<Toque>;
}

pub(super) struct Asidos {
    suyos: Box<dyn Controles>,
    puestos: Option<Puestos>,
}

impl Ventana {
    pub fn con_controles(mut self, suyos: Box<dyn Controles>) -> Ventana {
        self.controles = Some(Asidos { suyos, puestos: None });
        self
    }

    /// Corre en cada pase, se vea o no la ventana.
    pub(super) fn seguir_controles(&mut self) {
        let Some(asidos) = &mut self.controles else { return };
        while let Some(toque) = asidos.suyos.toque() {
            self.fuente.ordenar(Orden::Tocar(toque));
        }
        let (v, t) = (self.fuente.vista(), self.ajustes.idioma.textos());
        let cerrando = self.saliendo.is_some();
        let hay = solo_botones(&v).filter(|_| !cerrando);
        // Se mira siempre, haya o no algo que manejar: escondida desde que Windows
        // inició, o tras un corte, nadie más preguntaría si hay que ponerlos.
        self.fuente.mezcla().mirar_manejada(Lugar::Controles, !cerrando);
        // Sin ningún botón que valga solo le quitarían las teclas a otro programa.
        let sirve = |m: &Mandos| m.pausa || m.anterior || m.siguiente;
        let que = hay.filter(sirve).map(|mandos| {
            let (titulo, artista) = corto(t.musica.tira, cancion(&v).map(|c| &**c));
            let artista = artista.as_ref().map_or_else(|| nombre(&v, t), |a| a.texto());
            Puestos { titulo: titulo.texto().into(), artista: artista.into(), mandos }
        });
        if que != asidos.puestos {
            asidos.suyos.poner(que.clone());
            asidos.puestos = que;
        }
    }
}
