//! Lo que se le cuenta a la isla de Radixdot y lo que ella puede pedir. Es lo
//! mismo que ya cuenta y pide el menú del icono. Por dónde viaja va aparte, en
//! `bandeja::isla`: solo existe en Windows.

use enlace::estado::{Mic, Modo};

use super::lado::nombre;
use super::llegada::llega;
use super::textos::{Idioma, Textos};
use super::{Momento, Ventana};
use crate::motor::{Conexion, Orden, Vista};

/// El micrófono, como lo enseña la isla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicDicho {
    Apagado,
    Vivo,
    Silencio,
}

/// Todo lo que sabe la isla. Va siempre entero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParaIsla {
    /// Vacío, sin celular conectado.
    pub celular: String,
    /// De 1 a 3; 0, no se sabe.
    pub senal: u8,
    pub mic: MicDicho,
    pub pc_en_celular: bool,
    pub musica: bool,
    /// De qué app es; vacío, de todo.
    pub musica_de: String,
    pub idioma: Idioma,
}

impl ParaIsla {
    /// Sin celular, y lo último que se dice al cerrar.
    pub fn nadie(idioma: Idioma) -> ParaIsla {
        ParaIsla {
            celular: String::new(),
            senal: 0,
            mic: MicDicho::Apagado,
            pc_en_celular: false,
            musica: false,
            musica_de: String::new(),
            idioma,
        }
    }

    fn de(v: &Vista, modo: Modo, senal: u8, idioma: Idioma, t: &Textos) -> ParaIsla {
        if v.conexion != Conexion::Conectado {
            return ParaIsla::nadie(idioma);
        }
        let mic = match (v.mic, modo) {
            (Mic::Encendido, Modo::Silenciado) => MicDicho::Silencio,
            (Mic::Encendido, _) => MicDicho::Vivo,
            // En una llamada la voz no llega aquí.
            _ => MicDicho::Apagado,
        };
        let musica = llega(v);
        ParaIsla {
            celular: nombre(v, t).into(),
            senal: senal.min(3),
            mic,
            pc_en_celular: v.parlante,
            musica,
            musica_de: if musica { v.fuente_musica.clone() } else { String::new() },
            idioma,
        }
    }
}

/// Lo que pide la isla. Encender el micrófono no está, y no puede estar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pide {
    Callar,
    /// Quitar el silencio.
    Hablar,
    Oir,
    DejarDeOir,
    PararMusica,
}

impl Ventana {
    /// Le cuenta cómo está todo, si hay isla. Sin ella no se mira nada.
    pub(super) fn contar_a_la_isla(&self) {
        let Some(reloj) = self.reloj.as_ref().filter(|r| r.isla()) else { return };
        let idioma = self.ajustes.idioma;
        reloj.contar_a_la_isla(&if self.saliendo.is_some() {
            ParaIsla::nadie(idioma)
        } else {
            let mezcla = self.fuente.mezcla();
            ParaIsla::de(&self.fuente.vista(), mezcla.modo(), mezcla.senal(), idioma, idioma.textos())
        });
    }

    /// Hace lo que pidió, mirando cómo está todo ahora y no lo último que se le
    /// contó. Nunca enciende el micrófono.
    pub(super) fn pide_la_isla(&self, que: Pide) {
        let (v, modo) = (self.fuente.vista(), self.fuente.mezcla().modo());
        let momento = Momento::de(&v, modo, self.saliendo.is_some());
        let conectado = v.conexion == Conexion::Conectado && self.saliendo.is_none();
        let orden = match que {
            // Siempre: sin el cable la voz suena en los parlantes, y si la salida
            // se cayó, no puede volver hablando.
            Pide::Callar if conectado => Orden::Modo(Modo::Silenciado),
            // Solo quita un silencio, y no con la salida caída.
            Pide::Hablar
                if v.mic == Mic::Encendido
                    && modo == Modo::Silenciado
                    && (momento.manda() || momento == Momento::SinCable) =>
            {
                Orden::Modo(Modo::Vivo)
            }
            Pide::Oir if conectado && self.captura => Orden::Parlante(true),
            Pide::DejarDeOir if conectado => Orden::Parlante(false),
            Pide::PararMusica if conectado && llega(&v) => Orden::PararMusica,
            _ => return,
        };
        self.fuente.ordenar(orden);
    }
}
