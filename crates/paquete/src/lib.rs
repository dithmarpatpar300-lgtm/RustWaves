//! Lo que comparten el programa y su instalador: el idioma de Windows, las
//! huellas y el paquete comprimido que viaja dentro de `setup-rustwaves.exe`.

use std::path::PathBuf;

use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::Storage::Compression::{
    COMPRESS_ALGORITHM_LZMS, COMPRESSOR_HANDLE, CloseCompressor, CloseDecompressor, Compress, CreateCompressor,
    CreateDecompressor, DECOMPRESSOR_HANDLE, Decompress,
};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_ProgramFiles, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
use windows::core::GUID;

/// Marca y versión del formato.
const MARCA: &[u8; 4] = b"RWP1";
/// Marca, tamaño original y huella del original.
const CABECERA: usize = 4 + 8 + 32;
/// Un programa nunca pesa más: así un tamaño falso no agota la memoria.
const MAXIMO: u64 = 128 * 1024 * 1024;

/// Si Windows está en español, en cualquiera de sus variantes.
pub fn en_espanol() -> bool {
    // SAFETY: no recibe ni devuelve punteros.
    es_espanol(unsafe { GetUserDefaultUILanguage() })
}

/// Los diez bits bajos de un identificador de idioma dicen la lengua; 0x0A es español.
fn es_espanol(idioma: u16) -> bool {
    idioma & 0x3ff == 0x0a
}

/// Archivos de programa, preguntado a Windows y no a las variables de entorno,
/// que las puede cambiar cualquiera.
pub fn archivos_de_programa() -> Option<PathBuf> {
    carpeta_conocida(&FOLDERID_ProgramFiles)
}

/// Una de las carpetas fijas de Windows.
pub fn carpeta_conocida(cual: &GUID) -> Option<PathBuf> {
    carpeta_conocida_de(cual, None)
}

/// La misma, pero la del usuario de esa credencial.
pub fn carpeta_conocida_de(cual: &GUID, de: Option<HANDLE>) -> Option<PathBuf> {
    // SAFETY: se pide una carpeta conocida; la credencial, si hay, vale durante la llamada.
    let ruta = unsafe { SHGetKnownFolderPath(cual, KNOWN_FOLDER_FLAG(0), de) }.ok()?;
    // SAFETY: Windows entrega una cadena terminada en cero, que libera quien la pide.
    let texto = unsafe { ruta.to_string() };
    // SAFETY: la memoria salió de `SHGetKnownFolderPath`.
    unsafe { CoTaskMemFree(Some(ruta.0.cast_const().cast())) };
    Some(PathBuf::from(texto.ok()?))
}

/// La huella SHA-256.
pub fn huella(datos: &[u8]) -> [u8; 32] {
    let mut salida = [0; 32];
    // SAFETY: algoritmo fijo de Windows y dos porciones válidas.
    let estado = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, datos, &mut salida) };
    assert!(estado.is_ok(), "Windows no calculó la huella");
    salida
}

/// El paquete con `programa` dentro.
pub fn empaquetar(programa: &[u8]) -> Option<Vec<u8>> {
    let mut compresor = COMPRESSOR_HANDLE::default();
    // SAFETY: algoritmo fijo y un sitio donde dejar el manejador.
    unsafe { CreateCompressor(COMPRESS_ALGORITHM_LZMS, None, &mut compresor) }.ok()?;
    let mut salida = vec![0; CABECERA + programa.len() + 64 * 1024];
    salida[..4].copy_from_slice(MARCA);
    salida[4..12].copy_from_slice(&(programa.len() as u64).to_le_bytes());
    salida[12..CABECERA].copy_from_slice(&huella(programa));
    let destino = &mut salida[CABECERA..];
    let mut usado = 0;
    // SAFETY: los punteros y tamaños son los de `programa` y `destino`.
    let hecho = unsafe {
        let origen = Some(programa.as_ptr().cast());
        Compress(compresor, origen, programa.len(), Some(destino.as_mut_ptr().cast()), destino.len(), &mut usado)
    };
    // SAFETY: el manejador salió de `CreateCompressor` y no se vuelve a usar.
    let _ = unsafe { CloseCompressor(compresor) };
    hecho.ok()?;
    salida.truncate(CABECERA + usado);
    Some(salida)
}

/// El programa que va dentro; `None` si el paquete está dañado.
pub fn abrir(paquete: &[u8]) -> Option<Vec<u8>> {
    let (cabecera, comprimido) = paquete.split_at_checked(CABECERA)?;
    if !cabecera.starts_with(MARCA) {
        return None;
    }
    let largo = u64::from_le_bytes(cabecera[4..12].try_into().ok()?);
    if largo > MAXIMO {
        return None;
    }
    let mut descompresor = DECOMPRESSOR_HANDLE::default();
    // SAFETY: algoritmo fijo y un sitio donde dejar el manejador.
    unsafe { CreateDecompressor(COMPRESS_ALGORITHM_LZMS, None, &mut descompresor) }.ok()?;
    let mut programa = vec![0; largo as usize];
    let mut usado = 0;
    // SAFETY: los punteros y tamaños son los de `comprimido` y `programa`.
    let hecho = unsafe {
        let origen = Some(comprimido.as_ptr().cast());
        let destino = Some(programa.as_mut_ptr().cast());
        Decompress(descompresor, origen, comprimido.len(), destino, programa.len(), Some(&mut usado))
    };
    // SAFETY: el manejador salió de `CreateDecompressor` y no se vuelve a usar.
    let _ = unsafe { CloseDecompressor(descompresor) };
    hecho.ok()?;
    (usado == programa.len() && huella(&programa) == cabecera[12..]).then_some(programa)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_espanol_de_cualquier_pais_cuenta_y_lo_demas_no() {
        for es in [0x0c0a, 0x040a, 0x280a, 0x580a] {
            assert!(es_espanol(es), "{es:#x}");
        }
        for otro in [0x0409, 0x0416, 0x040c, 0x0410] {
            assert!(!es_espanol(otro), "{otro:#x}");
        }
    }

    #[test]
    fn la_huella_es_sha_256() {
        let hex: String = huella(b"abc").iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn lo_empaquetado_vuelve_igual_y_mas_chico() {
        let programa: Vec<u8> = (0..200_000u32).map(|n| (n / 700) as u8).collect();
        let paquete = empaquetar(&programa).expect("empaqueta");
        assert!(paquete.len() < programa.len() / 2);
        assert_eq!(abrir(&paquete).as_deref(), Some(programa.as_slice()));
    }

    #[test]
    fn un_paquete_tocado_o_cortado_no_se_abre() {
        let paquete = empaquetar(b"un programa de mentira, un programa de mentira").expect("empaqueta");
        for en in [0, 5, 20, paquete.len() - 1] {
            let mut tocado = paquete.clone();
            tocado[en] ^= 0x40;
            assert_eq!(abrir(&tocado), None, "byte {en}");
        }
        assert_eq!(abrir(&paquete[..paquete.len() - 3]), None);
        assert_eq!(abrir(&paquete[..10]), None);
        assert_eq!(abrir(b""), None);
    }
}
