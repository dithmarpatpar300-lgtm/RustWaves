//! Lo que suena en la PC, sin lo de este programa, para mandarlo al celular.

use audio::MUESTRAS_MUSICA;

#[cfg(any(windows, test))]
mod juntas;
#[cfg(windows)]
mod wasapi;

/// Graves, medios y agudos de lo que puso cada app (por su número) en un trozo.
pub type PorBandas = [(u16, [f32; 3])];
/// Recibe cada 10 ms de sonido (48 kHz, los dos lados entrelazados) y, en «Por
/// app», lo que puso cada una.
pub type Entrega = Box<dyn FnMut(&[i16; MUESTRAS_MUSICA], &PorBandas) + Send>;
/// Una captura en marcha: mientras viva, se captura.
pub trait EnMarcha: Send {
    /// Si dejó de capturar sola.
    fn caida(&self) -> bool {
        false
    }

    /// Las apps abiertas (su número) que no se pudieron capturar.
    fn sin_abrir(&self) -> &[u16] {
        &[]
    }
}

pub type Guardia = Box<dyn EnMarcha>;

/// Un árbol de procesos a capturar y por cuánto multiplicar lo capturado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Toma {
    pub pid: u32,
    /// El número de la app en la lista.
    pub app: u16,
    pub ganancia: f32,
}

/// Qué se manda al celular.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Fuente {
    /// Todo lo que suena menos lo de este programa.
    #[default]
    Todo,
    /// Solo estas; sin ninguna, silencio.
    Apps(Vec<Toma>),
}

/// Empieza a capturar, o dice por qué no pudo.
pub type Capturar = fn(&Fuente, Entrega) -> Result<Guardia, String>;

/// Cómo se captura en este sistema; `None` si todavía no se sabe hacer.
#[cfg(windows)]
pub const CAPTURAR: Option<Capturar> = Some(wasapi::capturar);
#[cfg(not(windows))]
pub const CAPTURAR: Option<Capturar> = None;
