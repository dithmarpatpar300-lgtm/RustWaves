//! Lo que el programa recuerda de buscar versiones, y qué avisar con lo leído.

use std::str::FromStr;

use crate::{CLAVES, Fallo, Novedad, Oferta, Version, leer, ofrece};

/// El archivo de una versión publicada, siempre en la misma dirección.
pub const VERSION_TXT: &str =
    "https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/version.txt";

/// De dónde se lee; en una compilación de ensayo, de donde diga el ensayo.
pub fn direccion() -> &'static str {
    option_env!("RUSTWAVES_ENSAYO_URL").unwrap_or(VERSION_TXT)
}

/// Dónde está cada archivo de una versión publicada. El nombre lo pone el
/// programa, nunca lo leído; en un ensayo, al lado de su `version.txt`.
pub fn direccion_de(version: Version, nombre: &str) -> String {
    match option_env!("RUSTWAVES_ENSAYO_URL") {
        Some(ensayo) => format!("{}/{nombre}", ensayo.rsplit_once('/').map_or(ensayo, |(carpeta, _)| carpeta)),
        None => format!("https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/download/v{version}/{nombre}"),
    }
}

/// Las claves de publicar; en una compilación de ensayo, las del ensayo.
/// `None`: no hay nada que creer, y no se busca.
pub fn claves() -> Option<[[u8; 32]; 2]> {
    match option_env!("RUSTWAVES_ENSAYO_CLAVES") {
        Some(dadas) => claves_de(dadas),
        None => CLAVES,
    }
}

/// Dos claves en hexadecimal separadas por una coma.
fn claves_de(texto: &str) -> Option<[[u8; 32]; 2]> {
    let una = |hex: &str| -> Option<[u8; 32]> {
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut clave = [0; 32];
        for (i, byte) in clave.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(clave)
    };
    let (primera, segunda) = texto.split_once(',')?;
    Some([una(primera)?, una(segunda)?])
}

/// Lo más que ocupa ese archivo: no hace falta bajar más.
pub const MAX_TEXTO: u64 = 8 * 1024;

const DIA: u64 = 24 * 60 * 60;

/// Las horas son segundos desde 1970; 0 es «nunca».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memoria {
    pub buscar_sola: bool,
    /// La última búsqueda que llegó: la que se enseña.
    pub ultima: u64,
    /// El último intento, llegara o no: el que cuenta para el día.
    pub intento: u64,
    /// La versión más alta que se ha visto anunciada.
    pub vista: Version,
    pub omitida: Option<Version>,
}

impl Default for Memoria {
    fn default() -> Memoria {
        Memoria { buscar_sola: true, ultima: 0, intento: 0, vista: Version::default(), omitida: None }
    }
}

impl Memoria {
    /// Una línea que no se entiende se deja como de fábrica.
    pub fn de_texto(texto: &str) -> Memoria {
        let mut memoria = Memoria::default();
        for (nombre, valor) in texto.lines().filter_map(|linea| linea.split_once(' ')) {
            match nombre {
                "buscar_sola" => memoria.buscar_sola = valor != "no",
                "ultima" => leer_en(valor, &mut memoria.ultima),
                "intento" => leer_en(valor, &mut memoria.intento),
                "vista" => leer_en(valor, &mut memoria.vista),
                "omitida" => memoria.omitida = valor.parse().ok(),
                _ => {}
            }
        }
        memoria
    }

    pub fn a_texto(&self) -> String {
        let sola = if self.buscar_sola { "si" } else { "no" };
        let omitida = self.omitida.map(|v| format!("omitida {v}\n")).unwrap_or_default();
        format!("buscar_sola {sola}\nultima {}\nintento {}\nvista {}\n{omitida}", self.ultima, self.intento, self.vista)
    }

    /// La versión por la que hay que poner el punto.
    pub fn nueva(&self, instalada: Version) -> Option<Version> {
        (self.vista > instalada && self.omitida != Some(self.vista)).then_some(self.vista)
    }

    /// No avisar más de la que se ha visto.
    pub fn omitir(&mut self) {
        self.omitida = Some(self.vista);
    }

    /// Si hay que buscar sin que nadie lo pida. Un intento en el futuro es un
    /// reloj mal puesto: se busca.
    pub fn toca(&self, ahora: u64) -> bool {
        self.buscar_sola && ahora.checked_sub(self.intento).is_none_or(|pasado| pasado >= DIA)
    }
}

fn leer_en<T: FromStr>(texto: &str, en: &mut T) {
    if let Ok(valor) = texto.parse() {
        *en = valor;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    AlDia,
    Hay { novedad: Novedad, omitida: bool },
    /// Hay algo que esta versión no sabe leer: se abre la página.
    VerPagina,
    /// No se puede creer lo leído.
    NoValida,
}

pub fn decidir(memoria: &mut Memoria, leido: Result<Novedad, Fallo>, instalada: Version) -> Aviso {
    let novedad = match leido {
        Ok(novedad) => novedad,
        Err(Fallo::FormatoNuevo) => return Aviso::VerPagina,
        Err(Fallo::Firma | Fallo::Formato | Fallo::Grande) => return Aviso::NoValida,
    };
    match ofrece(novedad.version, instalada, memoria.vista) {
        Oferta::Vieja if novedad.version < memoria.vista => Aviso::NoValida,
        Oferta::Vieja | Oferta::AlDia => Aviso::AlDia,
        Oferta::Actualizar => {
            memoria.vista = novedad.version;
            let omitida = memoria.omitida == Some(novedad.version);
            Aviso::Hay { novedad, omitida }
        }
    }
}

/// Lo recordado va sin firma, así que no basta para anunciar nada: la versión
/// vista solo vale si el archivo guardado, comprobado otra vez, es de ella.
/// Devuelve su aviso; si no cuadra, la olvida.
pub fn recordar(memoria: &mut Memoria, guardado: &[u8], claves: &[[u8; 32]; 2], instalada: Version) -> Option<Aviso> {
    if memoria.vista <= instalada {
        return None;
    }
    match leer(guardado, claves) {
        Ok(novedad) if novedad.version == memoria.vista => Some(decidir(memoria, Ok(novedad), instalada)),
        _ => {
            memoria.vista = Version::default();
            None
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_nada_de_ensayo_la_direccion_y_las_claves_son_las_de_publicar() {
        assert_eq!(direccion(), VERSION_TXT);
        assert_eq!(claves(), CLAVES);
        assert_eq!(
            direccion_de("0.4.2".parse().unwrap(), "setup-rustwaves.exe"),
            "https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/download/v0.4.2/setup-rustwaves.exe"
        );
        let dos = format!("{},{}", "0a".repeat(32), "ff".repeat(32));
        assert_eq!(claves_de(&dos), Some([[0x0a; 32], [0xff; 32]]));
        for mala in ["", "0a", &"0a".repeat(32), &format!("{},{}", "0a".repeat(32), "zz".repeat(32))] {
            assert_eq!(claves_de(mala), None, "{mala:?}");
        }
    }
}
