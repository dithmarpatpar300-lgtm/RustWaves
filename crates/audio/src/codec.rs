//! Compresión Opus en tramas de 10 ms: la voz, en mono; la música, en estéreo.

use opus::{Application, Bitrate, Channels, Decoder, Encoder};

use crate::{Error, FRECUENCIA, MAX_CARGA, MUESTRAS, MUESTRAS_MUSICA};

const BITS_POR_SEGUNDO: i32 = 32_000;
const BITS_MUSICA: i32 = 128_000;
/// De 0 a 10. En voz mono, 5 suena casi igual que el 9 de fábrica y el
/// procesador del celular trabaja bastante menos.
const ESFUERZO: i32 = 5;

/// Pérdida para la que se prepara la corrección de errores, en porcentaje. A
/// 32 kbit/s, Opus solo mete la copia de reserva desde una pérdida alta; a 24,
/// para meterla tendría que recortar los agudos; a 64 ya la mete con poca.
fn perdida_prevista(bits: i32) -> i32 {
    if bits == BITS_POR_SEGUNDO { 15 } else { 5 }
}

fn libreria(e: opus::Error) -> Error {
    Error::Libreria(e.to_string())
}

pub struct Codificador(Encoder);

impl Codificador {
    pub fn nuevo() -> Result<Codificador, Error> {
        let mut c = Encoder::new(FRECUENCIA, Channels::Mono, Application::Voip).map_err(libreria)?;
        c.set_inband_fec(true).map_err(libreria)?;
        c.set_complexity(ESFUERZO).map_err(libreria)?;
        let mut codificador = Codificador(c);
        codificador.calidad(BITS_POR_SEGUNDO)?;
        Ok(codificador)
    }

    /// Bits por segundo, de 16 000 a 64 000. A más, mejor suena y más ocupa.
    pub fn calidad(&mut self, bits: i32) -> Result<(), Error> {
        let bits = bits.clamp(16_000, 64_000);
        self.0.set_bitrate(Bitrate::Bits(bits)).map_err(libreria)?;
        self.0.set_packet_loss_perc(perdida_prevista(bits)).map_err(libreria)
    }

    pub fn codificar(&mut self, pcm: &[i16; MUESTRAS]) -> Result<Vec<u8>, Error> {
        self.0.encode_vec(pcm, MAX_CARGA).map_err(libreria)
    }

    /// Como `codificar`, escribiendo en `salida`. Devuelve cuántos bytes.
    pub fn codificar_en(&mut self, pcm: &[i16; MUESTRAS], salida: &mut [u8]) -> Result<usize, Error> {
        self.0.encode(pcm, salida).map_err(libreria)
    }
}

/// Para la música: la de la PC va a 128 000 bits por segundo, con los que
/// apenas se distingue del original; la del celular, a más.
pub struct CodificadorMusica(Encoder);

impl CodificadorMusica {
    pub fn nuevo() -> Result<CodificadorMusica, Error> {
        CodificadorMusica::nuevo_a(BITS_MUSICA)
    }

    pub fn nuevo_a(bits: i32) -> Result<CodificadorMusica, Error> {
        let mut c = Encoder::new(FRECUENCIA, Channels::Stereo, Application::Audio).map_err(libreria)?;
        c.set_complexity(ESFUERZO).map_err(libreria)?;
        c.set_bitrate(Bitrate::Bits(bits)).map_err(libreria)?;
        Ok(CodificadorMusica(c))
    }

    /// Devuelve cuántos bytes de `salida` ocupa la trama.
    pub fn codificar_en(&mut self, pcm: &[i16; MUESTRAS_MUSICA], salida: &mut [u8]) -> Result<usize, Error> {
        self.0.encode(pcm, salida).map_err(libreria)
    }
}

pub struct DecodificadorMusica(Decoder);

impl DecodificadorMusica {
    pub fn nuevo() -> Result<DecodificadorMusica, Error> {
        Decoder::new(FRECUENCIA, Channels::Stereo).map(DecodificadorMusica).map_err(libreria)
    }

    /// `None` disimula una trama perdida.
    pub fn decodificar(&mut self, carga: Option<&[u8]>) -> Result<[i16; MUESTRAS_MUSICA], Error> {
        if carga.is_some_and(<[u8]>::is_empty) {
            return Err(Error::Formato);
        }
        let mut pcm = [0i16; MUESTRAS_MUSICA];
        // Opus cuenta muestras por lado.
        let escritas = self.0.decode(carga.unwrap_or(&[]), &mut pcm, false).map_err(libreria)?;
        if escritas != MUESTRAS {
            return Err(Error::Formato);
        }
        Ok(pcm)
    }
}

pub struct Decodificador(Decoder);

impl Decodificador {
    pub fn nuevo() -> Result<Decodificador, Error> {
        Decoder::new(FRECUENCIA, Channels::Mono).map(Decodificador).map_err(libreria)
    }

    /// `None` disimula una trama perdida.
    pub fn decodificar(&mut self, carga: Option<&[u8]>) -> Result<[i16; MUESTRAS], Error> {
        // Para Opus, una entrada vacía también significa "se perdió".
        match carga {
            Some([]) => Err(Error::Formato),
            Some(c) => self.leer(c, false),
            None => self.leer(&[], false),
        }
    }

    /// La trama perdida, sacada de la copia de reserva que trae `siguiente`. Si
    /// no la trae, Opus la disimula. Después hay que decodificar `siguiente`.
    pub fn recuperar(&mut self, siguiente: &[u8]) -> Result<[i16; MUESTRAS], Error> {
        if siguiente.is_empty() {
            return Err(Error::Formato);
        }
        self.leer(siguiente, true)
    }

    fn leer(&mut self, entrada: &[u8], reserva: bool) -> Result<[i16; MUESTRAS], Error> {
        let mut pcm = [0i16; MUESTRAS];
        let escritas = self.0.decode(entrada, &mut pcm, reserva).map_err(libreria)?;
        if escritas != MUESTRAS {
            return Err(Error::Formato);
        }
        Ok(pcm)
    }
}
