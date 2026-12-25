//! Comprueba un `version.txt` contra los archivos que anuncia, con el mismo
//! código y las mismas claves que el programa. Lo usa firmar-version.ps1.
//!
//! `comprobar <version.txt> <carpeta> [clave1 clave2]` (claves en hexadecimal,
//! solo para ensayar con claves desechables).

use std::path::Path;
use std::process::ExitCode;

use novedad::{CLAVES, coincide, leer};

fn clave(hex: &str) -> Result<[u8; 32], String> {
    let mal = || format!("clave de ensayo mal escrita: {hex}");
    if hex.len() != 64 || !hex.is_ascii() {
        return Err(mal());
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| mal())?;
    }
    Ok(bytes)
}

fn comprobar(argumentos: &[String]) -> Result<String, String> {
    let (archivo, carpeta, claves) = match argumentos {
        [a, c] => (a, c, CLAVES.ok_or("aún no hay claves: scripts\\claves-version.ps1")?),
        [a, c, una, otra] => (a, c, [clave(una)?, clave(otra)?]),
        _ => return Err("uso: comprobar <version.txt> <carpeta> [clave1 clave2]".into()),
    };
    let texto = std::fs::read(archivo).map_err(|e| format!("{archivo}: {e}"))?;
    let novedad = leer(&texto, &claves).map_err(|e| format!("{archivo} no vale: {e:?}"))?;
    // El programa se salta lo que no entiende; al publicar no puede sobrar nada.
    let lineas = |inicio: &str| texto.split(|b| *b == b'\n').filter(|l| l.starts_with(inicio.as_bytes())).count();
    let leidas = [novedad.archivos.len(), novedad.notas_es.len(), novedad.notas_en.len()];
    if leidas != ["archivo ", "nota es ", "nota en "].map(lineas) || novedad.archivos.is_empty() {
        return Err("hay archivos o notas que el programa no entendería".into());
    }
    for anunciado in &novedad.archivos {
        let ruta = Path::new(carpeta).join(&anunciado.nombre);
        let datos = std::fs::read(&ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        if !coincide(anunciado, &datos) {
            return Err(format!("{} no es el anunciado", anunciado.nombre));
        }
    }
    Ok(format!("Vale: versión {}, {} archivos.", novedad.version, novedad.archivos.len()))
}

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match comprobar(&argumentos) {
        Ok(dicho) => {
            println!("{dicho}");
            ExitCode::SUCCESS
        }
        Err(motivo) => {
            eprintln!("{motivo}");
            ExitCode::FAILURE
        }
    }
}
