//! El archivo `version.txt` de cada versión publicada. La primera línea es la
//! firma de todo lo demás; sin una firma buena no se mira nada.
//!
//! ```text
//! rustwaves-firma 1 <1 o 2: qué clave> <firma Ed25519 en hexadecimal>
//! rustwaves-version 1
//! version 0.4.2
//! fecha 2027-01-20
//! android 6
//! nota es …
//! nota en …
//! archivo setup-rustwaves.exe <bytes> <SHA-256 en hexadecimal>
//! ```
//!
//! La dirección de cada archivo no va aquí: la pone el programa.

use std::str::from_utf8;

use ring::digest::{SHA256, digest};
use ring::signature::{ED25519, UnparsedPublicKey};

use crate::{MAX_TEXTO, Version};

/// Lo que se firma delante del cuerpo, para que una firma de otra cosa no valga.
const CONTEXTO: &[u8] = b"RustWaves version.txt\n";
/// Lo más que ocupan las notas y lo que anuncia.
const MAX_NOTAS: usize = 5;
const MAX_NOTA: usize = 120;
const MAX_DESCARGA: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archivo {
    pub nombre: String,
    pub tamano: u64,
    pub huella: [u8; 32],
}

/// La versión publicada, ya comprobada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Novedad {
    pub version: Version,
    /// `aaaa-mm-dd`.
    pub fecha: String,
    /// El número de compilación de la app de Android.
    pub android: u32,
    pub notas_es: Vec<String>,
    pub notas_en: Vec<String>,
    pub archivos: Vec<Archivo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    /// No la firmó ninguna de las dos claves, o la cambiaron.
    Firma,
    Formato,
    /// Bien firmado, pero con un formato posterior a este programa.
    FormatoNuevo,
    Grande,
}

/// Qué hacer con lo anunciado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oferta {
    Actualizar,
    AlDia,
    /// Más vieja que la instalada o que una ya vista: no se vuelve atrás.
    Vieja,
}

pub fn ofrece(nueva: Version, instalada: Version, mas_alta_vista: Version) -> Oferta {
    if nueva < instalada.max(mas_alta_vista) {
        Oferta::Vieja
    } else if nueva == instalada {
        Oferta::AlDia
    } else {
        Oferta::Actualizar
    }
}

/// Si lo descargado es justo lo anunciado.
pub fn coincide(archivo: &Archivo, datos: &[u8]) -> bool {
    datos.len() as u64 == archivo.tamano && digest(&SHA256, datos).as_ref() == archivo.huella
}

/// Comprueba la firma con la clave que el archivo dice y lee el resto.
pub fn leer(texto: &[u8], claves: &[[u8; 32]; 2]) -> Result<Novedad, Fallo> {
    if texto.len() as u64 > MAX_TEXTO {
        return Err(Fallo::Grande);
    }
    let fin = texto.iter().position(|b| *b == b'\n').ok_or(Fallo::Formato)?;
    let (primera, cuerpo) = (from_utf8(&texto[..fin]).map_err(|_| Fallo::Formato)?, &texto[fin + 1..]);
    let ["rustwaves-firma", "1", clave, firma] = primera.split(' ').collect::<Vec<_>>()[..] else {
        return Err(Fallo::Formato);
    };
    let clave = match clave {
        "1" => &claves[0],
        "2" => &claves[1],
        _ => return Err(Fallo::Firma),
    };
    let firma = hex::<64>(firma).ok_or(Fallo::Formato)?;
    UnparsedPublicKey::new(&ED25519, clave)
        .verify(&[CONTEXTO, cuerpo].concat(), &firma)
        .map_err(|_| Fallo::Firma)?;
    cuerpo_de(from_utf8(cuerpo).map_err(|_| Fallo::Formato)?)
}

/// Lo de después de la firma. Lo que no se entienda (una línea, un archivo, una
/// nota de más) se salta: lo ya instalado tiene que poder leer lo que venga.
fn cuerpo_de(cuerpo: &str) -> Result<Novedad, Fallo> {
    // Ni fines de línea de Windows ni otros caracteres de control.
    if cuerpo.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Fallo::Formato);
    }
    let mut lineas = cuerpo.lines();
    let formato = lineas.next().and_then(|l| l.strip_prefix("rustwaves-version ")).and_then(numero);
    match formato {
        Some(1) => {}
        Some(2..) => return Err(Fallo::FormatoNuevo),
        _ => return Err(Fallo::Formato),
    }
    let (mut version, mut fecha, mut android) = (None, None, None);
    let (mut notas_es, mut notas_en, mut archivos) = (Vec::new(), Vec::new(), Vec::<Archivo>::new());
    for linea in lineas {
        let Some((clave, valor)) = linea.split_once(' ') else { continue };
        match clave {
            "version" => unico(&mut version, valor.parse().ok())?,
            "fecha" => unico(&mut fecha, es_fecha(valor).then(|| valor.to_string()))?,
            "android" => unico(&mut android, numero(valor).and_then(|n| u32::try_from(n).ok()))?,
            "nota" => match valor.split_once(' ') {
                Some(("es", nota)) => anotar(&mut notas_es, nota),
                Some(("en", nota)) => anotar(&mut notas_en, nota),
                // Un idioma que aún no existe.
                _ => {}
            },
            "archivo" => {
                let Some(archivo) = leer_archivo(valor) else { continue };
                if archivos.iter().any(|a| a.nombre.eq_ignore_ascii_case(&archivo.nombre)) {
                    return Err(Fallo::Formato);
                }
                archivos.push(archivo);
            }
            _ => {}
        }
    }
    match (version, fecha, android) {
        (Some(version), Some(fecha), Some(android)) => {
            Ok(Novedad { version, fecha, android, notas_es, notas_en, archivos })
        }
        _ => Err(Fallo::Formato),
    }
}

/// Guarda el valor de una línea que solo puede salir una vez.
fn unico<T>(sitio: &mut Option<T>, valor: Option<T>) -> Result<(), Fallo> {
    if sitio.is_some() || valor.is_none() {
        return Err(Fallo::Formato);
    }
    *sitio = valor;
    Ok(())
}

fn anotar(notas: &mut Vec<String>, nota: &str) {
    if notas.len() < MAX_NOTAS && nota.len() <= MAX_NOTA && !nota.chars().any(invisible) {
        notas.push(nota.to_string());
    }
}

/// Marcas que no se ven o que dan la vuelta al texto.
fn invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// `nombre bytes huella`; lo que venga detrás es de un formato posterior.
fn leer_archivo(valor: &str) -> Option<Archivo> {
    let mut partes = valor.split(' ');
    let (nombre, tamano, huella) = (partes.next()?, partes.next()?, partes.next()?);
    let tamano = numero(tamano).filter(|t| (1..=MAX_DESCARGA).contains(t))?;
    let huella = hex::<32>(huella)?;
    nombre_seguro(nombre).then(|| Archivo { nombre: nombre.to_string(), tamano, huella })
}

/// Un nombre que no sale de su carpeta, que no parece una opción de una orden
/// y que Windows no cambia ni toma por un aparato.
fn nombre_seguro(nombre: &str) -> bool {
    let base = nombre.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let aparato = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(base.as_bytes(), [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']);
    !aparato
        && !nombre.is_empty()
        && !nombre.starts_with(['.', '-'])
        && !nombre.ends_with('.')
        && nombre.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Solo cifras, sin signo.
fn numero(texto: &str) -> Option<u64> {
    texto.bytes().all(|b| b.is_ascii_digit()).then(|| texto.parse().ok())?
}

fn es_fecha(texto: &str) -> bool {
    texto.len() == 10
        && texto.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn hex<const N: usize>(texto: &str) -> Option<[u8; N]> {
    let cifras = texto.as_bytes();
    if cifras.len() != 2 * N || !cifras.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, par) in bytes.iter_mut().zip(cifras.as_chunks::<2>().0) {
        *byte = u8::from_str_radix(from_utf8(par).ok()?, 16).ok()?;
    }
    Some(bytes)
}
