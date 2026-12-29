//! Lo que Windows hace con un archivo que viene de fuera: si sus reglas lo dejan,
//! la marca de internet y el paso por el antivirus.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{E_FAIL, ERROR_VIRUS_DELETED, ERROR_VIRUS_INFECTED};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{AttachmentServices, IAttachmentExecute};
use windows::core::{GUID, HRESULT, HSTRING, Result, w};

use super::abrir::Com;
use crate::plataforma::Entregado;

/// Por el que Windows reconoce a RustWaves en esto; no cambia nunca.
const RUSTWAVES: GUID = GUID::from_u128(0x6f0c1d52_8a3e_4b7f_9d14_52a7c3e8b061);

/// Lo que dice Windows si lo quitaron sus reglas (`INET_E_SECURITY_PROBLEM`).
const PROHIBIDO: HRESULT = HRESULT(0x800C_000E_u32 as i32);

/// La marca de un archivo que viene de internet, sin decir de quién.
const MARCA: &[u8] = b"[ZoneTransfer]\r\nZoneId=3\r\n";

/// La pieza de Windows, ya con nuestro nombre y el origen: sin él supondría el
/// más estricto.
fn pieza() -> Result<IAttachmentExecute> {
    // SAFETY: clase de Windows, en un hilo con COM; las cadenas y el número son fijos.
    unsafe {
        let pieza: IAttachmentExecute = CoCreateInstance(&AttachmentServices, None, CLSCTX_INPROC_SERVER)?;
        pieza.SetClientGuid(&RUSTWAVES)?;
        pieza.SetSource(w!("about:internet"))?;
        Ok(pieza)
    }
}

/// Si las reglas de esta PC dejan recibir un archivo con ese nombre. Si no se
/// pudo preguntar, no.
pub fn permitido(ruta: &Path) -> bool {
    let Some(nombre) = ruta.file_name() else { return false };
    let _com = Com::nuevo();
    let preguntar = || -> Result<()> {
        let pieza = pieza()?;
        // SAFETY: la cadena vive durante la llamada.
        unsafe {
            pieza.SetFileName(&HSTRING::from(nombre))?;
            pieza.CheckPolicy()
        }
    };
    preguntar().is_ok()
}

/// El flujo oculto del archivo donde va la marca.
fn flujo(ruta: &Path) -> PathBuf {
    let mut flujo = OsString::from(ruta);
    flujo.push(":Zone.Identifier");
    flujo.into()
}

/// Lo marca como venido de internet. En una memoria FAT32 no se puede.
pub fn marcar(ruta: &Path) -> std::io::Result<()> {
    // Si ya no está, crear su flujo dejaría en su lugar uno vacío.
    let _sigue = File::open(ruta)?;
    File::create(flujo(ruta))?.write_all(MARCA)
}

/// Si lleva la marca de internet, o la de los sitios restringidos.
pub fn marcado(ruta: &Path) -> bool {
    let mut texto = Vec::new();
    let leido = File::open(flujo(ruta)).and_then(|f| f.take(4096).read_to_end(&mut texto));
    leido.is_ok() && es_de_fuera(&String::from_utf8_lossy(&texto))
}

fn es_de_fuera(marca: &str) -> bool {
    marca.lines().filter_map(|l| l.trim().strip_prefix("ZoneId=")).any(|zona| matches!(zona.trim(), "3" | "4"))
}

/// Pasa el archivo, ya con su nombre final, por el antivirus y las reglas de
/// Windows, que pueden quitarlo. Puede tardar. No se llama con uno vacío: Windows
/// lo borraría.
pub fn entregar(ruta: &Path) -> Entregado {
    let dicho = save(ruta);
    // Lo que cuenta es si sigue ahí: `Save` puede fallar y dejarlo en su sitio.
    let falta = std::fs::symlink_metadata(ruta).err().map(|e| e.raw_os_error().unwrap_or_default());
    como_quedo(dicho, falta)
}

/// El error de Windows, si lo hubo.
fn save(ruta: &Path) -> Option<HRESULT> {
    let _com = Com::nuevo();
    let guardar = || -> Result<()> {
        let pieza = pieza()?;
        // SAFETY: la cadena vive durante la llamada.
        unsafe {
            pieza.SetLocalPath(&HSTRING::from(ruta.as_os_str()))?;
            pieza.Save()
        }
    };
    guardar().err().map(|e| e.code())
}

/// `dicho` es el error de `Save`; `falta`, el de Windows al buscar el archivo.
fn como_quedo(dicho: Option<HRESULT>, falta: Option<i32>) -> Entregado {
    let Some(falta) = falta else { return Entregado::Bien };
    let virus = [ERROR_VIRUS_INFECTED, ERROR_VIRUS_DELETED];
    if virus.iter().any(|v| v.0 as i32 == falta || dicho == Some(v.to_hresult())) || dicho == Some(E_FAIL) {
        Entregado::Virus
    } else if dicho == Some(PROHIBIDO) {
        Entregado::Politica
    } else {
        Entregado::Falta
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::carpeta_de_prueba::Carpeta;

    #[test]
    fn la_marca_se_pone_se_lee_y_no_toca_el_archivo() {
        let c = Carpeta::nueva("marca");
        let ruta = c.join("foto.jpg");
        assert!(marcar(&ruta).is_err() && !ruta.exists(), "no lo crea");
        std::fs::write(&ruta, "abc").unwrap();
        assert!(!marcado(&ruta), "nace sin marca");
        marcar(&ruta).unwrap();
        assert!(marcado(&ruta));
        assert_eq!(std::fs::read(&ruta).unwrap(), b"abc");
    }

    #[test]
    fn solo_cuentan_internet_y_los_sitios_restringidos() {
        assert!(es_de_fuera("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n"));
        assert!(es_de_fuera("[ZoneTransfer]\nZoneId=4"));
        for no in ["", "[ZoneTransfer]\r\nZoneId=0", "ZoneId=1", "ZoneId=2", "ZoneId=33", "HostUrl=ZoneId=3"] {
            assert!(!es_de_fuera(no), "{no}");
        }
    }

    #[test]
    fn el_antivirus_solo_se_nombra_si_windows_lo_dice() {
        let no_esta = Some(2);
        assert_eq!(como_quedo(Some(E_FAIL), None), Entregado::Bien, "sigue ahí");
        assert_eq!(como_quedo(Some(E_FAIL), no_esta), Entregado::Virus);
        assert_eq!(como_quedo(Some(ERROR_VIRUS_INFECTED.to_hresult()), no_esta), Entregado::Virus);
        assert_eq!(como_quedo(None, Some(225)), Entregado::Virus);
        assert_eq!(como_quedo(Some(PROHIBIDO), no_esta), Entregado::Politica);
        assert_eq!(como_quedo(None, no_esta), Entregado::Falta);
    }

    #[test]
    fn windows_deja_recibir_una_foto() {
        assert!(permitido(Path::new(r"C:\inventada\foto.jpg")));
        assert!(!permitido(Path::new(r"C:\")), "sin nombre");
    }

    /// Bytes sin sentido con nombre de programa, que nunca se abre.
    #[test]
    #[ignore = "solo mide: pasa un archivo inventado por el antivirus"]
    fn cuanto_tarda_save_y_que_hace_con_la_marca() {
        let c = Carpeta::nueva("save");
        for (nombre, tamano) in [("inventado.exe", 1 << 20), ("inventado.zip", 1 << 20), ("grande.exe", 200 << 20)] {
            let ruta = c.join(nombre);
            std::fs::write(&ruta, vec![b'z'; tamano]).unwrap();
            marcar(&ruta).unwrap();
            let marca = || std::fs::read_to_string(flujo(&ruta));
            let (antes, reloj) = (marca(), std::time::Instant::now());
            let deja = permitido(&ruta);
            let (pregunta, reloj) = (reloj.elapsed(), std::time::Instant::now());
            let dicho = save(&ruta);
            println!("{nombre}, {tamano} bytes: permitido {deja} en {pregunta:?}; Save {dicho:?} en {:?}", reloj.elapsed());
            println!("  sigue {}; marca antes {antes:?}; después {:?}", ruta.exists(), marca());
        }
    }
}
