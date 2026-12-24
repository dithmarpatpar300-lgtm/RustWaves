//! La identidad de esta PC, guardada cifrada con la protección de datos de
//! Windows: solo la abre el mismo usuario en la misma máquina.

use std::error::Error;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::ptr;

use enlace::identidad::Identidad;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

const ARCHIVO: &str = "identidad.bin";

/// Cifra o descifra `datos` con la clave del usuario de Windows.
fn proteger(datos: &[u8], cifrar: bool) -> windows::core::Result<Vec<u8>> {
    let entrada = CRYPT_INTEGER_BLOB {
        cbData: datos.len() as u32,
        pbData: datos.as_ptr().cast_mut(),
    };
    let mut salida = CRYPT_INTEGER_BLOB { cbData: 0, pbData: ptr::null_mut() };
    // SAFETY: `entrada` apunta a `datos`, que vive durante la llamada y Windows
    // no la escribe; `salida` la reserva Windows y se libera aquí mismo.
    unsafe {
        if cifrar {
            CryptProtectData(&entrada, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)?;
        } else {
            CryptUnprotectData(&entrada, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)?;
        }
        let copia = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(salida.pbData.cast())));
        Ok(copia)
    }
}

/// Lee la identidad de `carpeta` o la crea la primera vez. Si el archivo no se
/// puede abrir, es un error: reemplazarlo en silencio obligaría a emparejar
/// todo de nuevo sin decir por qué.
pub fn cargar_o_crear(carpeta: &Path) -> Result<Identidad, Box<dyn Error>> {
    std::fs::create_dir_all(carpeta)?;
    let ruta = carpeta.join(ARCHIVO);
    match std::fs::read(&ruta) {
        Ok(cifrado) => {
            let claro = proteger(&cifrado, false).map_err(|_| {
                format!("no se pudo abrir {}: está dañado o es de otro usuario de Windows", ruta.display())
            })?;
            Ok(Identidad::de_bytes(&claro)?)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let identidad = Identidad::nueva()?;
            let temporal = carpeta.join(format!("{ARCHIVO}.{}", std::process::id()));
            let mut archivo = File::create(&temporal)?;
            archivo.write_all(&proteger(&identidad.a_bytes(), true)?)?;
            // A disco antes de darle el nombre: un apagón no debe dejarlo a medias.
            archivo.sync_all()?;
            drop(archivo);
            // El enlace falla si ya existe: otro programa llegó antes y manda la suya.
            let puesto = std::fs::hard_link(&temporal, &ruta);
            std::fs::remove_file(&temporal)?;
            match puesto {
                Ok(()) => Ok(identidad),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => cargar_o_crear(carpeta),
                Err(e) => Err(e.into()),
            }
        }
        Err(e) => Err(e.into()),
    }
}
