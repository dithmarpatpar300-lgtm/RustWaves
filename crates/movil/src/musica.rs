//! La música de la PC en el celular: la ordena, la descomprime y la entrega
//! de a 10 ms, al paso de quien la toca.

use std::time::Instant;

use audio::MUESTRAS_MUSICA;
use audio::codec::DecodificadorMusica;
use audio::colchon::{Colchon, Paso};
use audio::reloj::Reloj;
use audio::trama::Trama;

/// Tramas que se guardan como mínimo: 40 ms aguantan el wifi de casa.
const SUELO: usize = 4;

pub(crate) struct Musica {
    colchon: Colchon,
    decodificador: DecodificadorMusica,
    reloj: Reloj,
    inicio: Instant,
}

fn colchon() -> Colchon {
    let mut colchon = Colchon::nuevo();
    colchon.fijar_suelo(SUELO);
    colchon.adaptar();
    colchon
}

impl Musica {
    pub(crate) fn nueva() -> Result<Musica, audio::Error> {
        Ok(Musica {
            colchon: colchon(),
            decodificador: DecodificadorMusica::nuevo()?,
            reloj: Reloj::musica()?,
            inicio: Instant::now(),
        })
    }

    pub(crate) fn meter(&mut self, t: Trama) {
        self.colchon.meter(t, self.inicio.elapsed());
    }

    /// Olvida lo que esperaba: al volver a encender no debe sonar lo viejo.
    pub(crate) fn vaciar(&mut self) {
        self.colchon = colchon();
    }

    /// Escribe unos 10 ms entrelazados en `salida` y devuelve cuántas
    /// muestras. 0: todavía no hay qué tocar.
    pub(crate) fn sacar(&mut self, salida: &mut [i16]) -> usize {
        let nivel = self.colchon.nivel();
        let carga = match self.colchon.sacar() {
            Paso::Sonar(carga) => Some(carga),
            Paso::Perdida | Paso::Vacio => None,
            Paso::Esperar => return 0,
        };
        let decodificada: Result<[i16; MUESTRAS_MUSICA], _> =
            self.decodificador.decodificar(carga.as_deref()).or_else(|_| self.decodificador.decodificar(None));
        let Ok(pcm) = decodificada else { return 0 };
        let Ok(corregido) = self.reloj.corregir(nivel, self.colchon.objetivo(), &pcm) else { return 0 };
        // Nunca media pareja: cambiaría los lados.
        let n = corregido.len().min(salida.len() & !1);
        for (destino, m) in salida[..n].iter_mut().zip(corregido) {
            *destino = (m * 32_768.0) as i16;
        }
        n
    }
}
