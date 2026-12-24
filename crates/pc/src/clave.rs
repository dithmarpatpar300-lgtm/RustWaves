//! La identidad de esta PC, guardada como la protege cada sistema: en Windows,
//! cifrada para el mismo usuario en la misma máquina; en Linux, con permisos.

use std::error::Error;
use std::io::{ErrorKind, Write};
use std::path::Path;

use enlace::identidad::Identidad;

use crate::plataforma::{colocar, crear, crear_carpeta, leer_clave, proteger};

const ARCHIVO: &str = "identidad.bin";

/// Lee la identidad de `carpeta` o la crea la primera vez. Si el archivo no se
/// puede abrir, es un error: reemplazarlo en silencio obligaría a emparejar
/// todo de nuevo sin decir por qué.
pub fn cargar_o_crear(carpeta: &Path) -> Result<Identidad, Box<dyn Error>> {
    crear_carpeta(carpeta)?;
    let ruta = carpeta.join(ARCHIVO);
    match leer_clave(&ruta) {
        Ok(cifrado) => {
            let claro = proteger(&cifrado, false).map_err(|_| {
                let de = if cfg!(windows) { " de Windows" } else { "" };
                format!("no se pudo abrir {}: está dañado o es de otro usuario{de}", ruta.display())
            })?;
            Ok(Identidad::de_bytes(&claro)?)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let identidad = Identidad::nueva()?;
            let temporal = carpeta.join(format!("{ARCHIVO}.{}", std::process::id()));
            let mut archivo = crear(&temporal)?;
            archivo.write_all(&proteger(&identidad.a_bytes(), true)?)?;
            // A disco antes de darle el nombre: un apagón no debe dejarlo a medias.
            archivo.sync_all()?;
            drop(archivo);
            // Falla si ya existe: otro programa llegó antes y manda la suya.
            let puesto = colocar(&temporal, &ruta);
            if puesto.is_err() {
                std::fs::remove_file(&temporal)?;
            }
            match puesto {
                Ok(()) => Ok(identidad),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => cargar_o_crear(carpeta),
                Err(e) => Err(e.into()),
            }
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn colocar_no_pisa_la_clave_que_ya_esta() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-colocar-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let (temporal, ruta) = (carpeta.join("nueva"), carpeta.join(ARCHIVO));
        std::fs::write(&temporal, "primera").unwrap();
        colocar(&temporal, &ruta).unwrap();
        assert!(!temporal.exists());
        std::fs::write(&temporal, "segunda").unwrap();
        let fallo = colocar(&temporal, &ruta).map_err(|e| e.kind());
        let quedo = std::fs::read_to_string(&ruta).unwrap();
        std::fs::remove_dir_all(&carpeta).unwrap();
        assert_eq!((fallo, quedo.as_str()), (Err(ErrorKind::AlreadyExists), "primera"));
    }
}
