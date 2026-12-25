//! Cambiar el programa de una vez: en la carpeta siempre queda uno entero,
//! aunque se corte la luz o se saque la memoria a medias.

use std::fs::File;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use windows::Win32::Storage::FileSystem::{
    FILE_SHARE_READ, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows::Win32::UI::Shell::FOLDERID_System;
use windows::core::HSTRING;

/// Los nombres que deja un cambio junto al programa.
pub const NUEVO: &str = "rustwaves.nuevo.exe";
pub const ANTERIOR: &str = "rustwaves.anterior.exe";

/// Pone `nuevo`, que ya está entero y en disco en la misma carpeta, en el
/// sitio de `programa`, y guarda en `anterior` el que había.
pub fn cambiar(nuevo: &Path, programa: &Path, anterior: &Path) -> io::Result<()> {
    if !nuevo.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    guardar(programa, anterior)?;
    mover(nuevo, programa)
}

/// Deja en `anterior` una copia de `programa`, si lo hay. Copia, no renombra:
/// el programa no deja de estar en su sitio. Si no puede, no deja media copia.
pub fn guardar(programa: &Path, anterior: &Path) -> io::Result<()> {
    if !programa.exists() {
        return Ok(());
    }
    // Ya guardado: no hace falta sitio para otra copia.
    if let (Ok(puesto), Ok(guardado)) = (std::fs::read(programa), std::fs::read(anterior))
        && puesto == guardado
    {
        return Ok(());
    }
    let parte = a_medias(anterior);
    let copiar = || -> io::Result<()> {
        std::fs::copy(programa, &parte)?;
        File::options().write(true).open(&parte)?.sync_all()?;
        mover(&parte, anterior)
    };
    copiar().inspect_err(|_| {
        let _ = std::fs::remove_file(&parte);
    })
}

/// Un antivirus puede retener un momento un programa que acaba de cerrarse.
pub fn insistir<T>(mut paso: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut hecho = paso();
    for _ in 0..24 {
        if hecho.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        hecho = paso();
    }
    hecho
}

/// Deja otra vez el que había.
pub fn volver(programa: &Path, anterior: &Path) -> io::Result<()> {
    mover(anterior, programa)
}

/// Borra lo que dejó un cambio, solo por sus nombres: en una memoria, lo demás
/// es de la persona.
pub fn limpiar_restos(carpeta: &Path) {
    for resto in [carpeta.join(NUEVO), carpeta.join(ANTERIOR), a_medias(&carpeta.join(ANTERIOR))] {
        let _ = std::fs::remove_file(resto);
    }
}

/// Borra el programa que no llegó a abrir: al volver atrás, quien releva es ese
/// mismo archivo y no puede borrarse. Se insiste, que aún puede estar saliendo.
pub fn borrar_el_que_no_abrio(carpeta: &Path) {
    let nuevo = carpeta.join(NUEVO);
    if nuevo.exists() {
        let _ = insistir(|| std::fs::remove_file(&nuevo));
    }
}

/// El `tar` de Windows, por su ruta y sin consola: abre los `.zip`.
fn tar() -> Option<Command> {
    let sistema = paquete::carpeta_conocida(&FOLDERID_System)?;
    let mut orden = Command::new(sistema.join("tar.exe"));
    // CREATE_NO_WINDOW.
    orden.creation_flags(0x0800_0000);
    orden.stdin(Stdio::null()).stderr(Stdio::null());
    Some(orden)
}

/// Saca del `.zip` de la portable, ya comprobado, solo el programa, y lo deja
/// entero junto al de siempre como [`NUEVO`]. Si no puede, no deja nada.
pub fn preparar(zip: &Path, carpeta: &Path) -> io::Result<()> {
    let nuevo = carpeta.join(NUEVO);
    // Nadie más lo escribe a la vez: dos ventanas no preparan dos programas.
    let salida = File::options().write(true).create(true).truncate(true).share_mode(FILE_SHARE_READ.0).open(&nuevo)?;
    let sacar = |mut salida: &File| -> io::Result<()> {
        let mut tar = tar().ok_or(io::ErrorKind::NotFound)?;
        // Desde su carpeta y por su nombre: `tar` no abre rutas con letras de
        // fuera del alfabeto de Windows.
        tar.current_dir(zip.parent().ok_or(io::ErrorKind::NotFound)?);
        // `-O` lo manda por la salida: nada del `.zip` elige dónde caer. Y al
        // escribirlo aquí se sabe si es que no hay sitio.
        tar.arg("-xOf").arg(zip.file_name().ok_or(io::ErrorKind::NotFound)?).arg("rustwaves.exe");
        let mut hijo = tar.stdout(Stdio::piped()).spawn()?;
        let copiado = hijo.stdout.take().map_or(Ok(0), |mut llega| io::copy(&mut llega, &mut salida));
        let fin = hijo.wait();
        if copiado? == 0 || !fin?.success() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        salida.sync_all()
    };
    let hecho = sacar(&salida);
    if hecho.is_err() {
        drop(salida);
        let _ = std::fs::remove_file(&nuevo);
    }
    hecho
}

/// Pone [`NUEVO`] en el sitio de `nombre` y lo abre con `abrir`, que recibe si
/// es la nueva y dice si abrió. Si no, devuelve el de antes. En todos los
/// casos queda uno abierto.
pub fn relevar_en(carpeta: &Path, nombre: &str, abrir: &mut dyn FnMut(bool) -> bool) -> io::Result<bool> {
    let (programa, nuevo, anterior) = (carpeta.join(nombre), carpeta.join(NUEVO), carpeta.join(ANTERIOR));
    if let Err(e) = insistir(|| cambiar(&nuevo, &programa, &anterior)) {
        abrir(false);
        return Err(e);
    }
    if abrir(true) {
        limpiar_restos(carpeta);
        return Ok(true);
    }
    // Quien releva es el que está ahora en su sitio, en marcha, y Windows no
    // deja pisarlo: se aparta primero.
    let devuelto = insistir(|| mover(&programa, &nuevo)).and_then(|()| insistir(|| volver(&programa, &anterior)));
    if !programa.exists() {
        let _ = mover(&nuevo, &programa);
    } else if devuelto.is_ok() {
        // La que no abrió. Si aún corre, Windows no deja borrarla.
        let _ = std::fs::remove_file(&nuevo);
    }
    abrir(false);
    devuelto.map(|()| false)
}

fn a_medias(ruta: &Path) -> PathBuf {
    let mut nombre = ruta.as_os_str().to_owned();
    nombre.push(".parte");
    nombre.into()
}

/// Pisa `a` con `de` en un solo paso, ya en disco al volver.
fn mover(de: &Path, a: &Path) -> io::Result<()> {
    let (de, a) = (HSTRING::from(de.as_os_str()), HSTRING::from(a.as_os_str()));
    // SAFETY: las cadenas viven durante la llamada.
    unsafe { MoveFileExW(&de, &a, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }
        // Los 16 bits bajos son el error de Windows, que dice de qué clase es.
        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use super::*;

    /// Una carpeta propia con un programa «viejo» puesto y el «nuevo» al lado.
    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Carpeta {
            let ruta = std::env::temp_dir().join(format!("rustwaves-relevo-{nombre}-{}", std::process::id()));
            std::fs::create_dir_all(&ruta).unwrap();
            std::fs::write(ruta.join("rustwaves.exe"), "viejo").unwrap();
            std::fs::write(ruta.join(NUEVO), "nuevo").unwrap();
            Carpeta(ruta)
        }

        fn leer(&self, nombre: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(nombre)).ok()
        }

        fn cambiar(&self) -> io::Result<()> {
            cambiar(&self.0.join(NUEVO), &self.0.join("rustwaves.exe"), &self.0.join(ANTERIOR))
        }

        fn volver(&self) -> io::Result<()> {
            volver(&self.0.join("rustwaves.exe"), &self.0.join(ANTERIOR))
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn cambia_el_programa_guarda_el_anterior_y_se_puede_volver() {
        let c = Carpeta::nueva("cambia");
        c.cambiar().unwrap();
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("nuevo"));
        assert_eq!(c.leer(ANTERIOR).as_deref(), Some("viejo"));
        assert_eq!(c.leer(NUEVO), None);
        c.volver().unwrap();
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
        assert_eq!(c.leer(ANTERIOR), None);
    }

    #[test]
    fn al_abrir_se_borra_el_que_no_abrio_aunque_aun_este_saliendo() {
        let c = Carpeta::nueva("resto");
        // Como quien relevó, que tarda un momento en salir: aún no se deja.
        let retenido = File::options().read(true).share_mode(FILE_SHARE_READ.0).open(c.0.join(NUEVO)).unwrap();
        let sale = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            drop(retenido);
        });
        borrar_el_que_no_abrio(&c.0);
        sale.join().unwrap();
        assert_eq!(c.leer(NUEVO), None);
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
    }

    #[test]
    fn sin_nada_antes_solo_se_pone() {
        let c = Carpeta::nueva("primero");
        std::fs::remove_file(c.0.join("rustwaves.exe")).unwrap();
        c.cambiar().unwrap();
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("nuevo"));
        assert_eq!(c.leer(ANTERIOR), None);
    }

    #[test]
    fn lo_que_falla_no_toca_el_programa() {
        let c = Carpeta::nueva("falla");
        // No llegó el nuevo: ni se toca el anterior de otra vez.
        std::fs::remove_file(c.0.join(NUEVO)).unwrap();
        std::fs::write(c.0.join(ANTERIOR), "de antes").unwrap();
        assert!(c.cambiar().is_err());
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
        assert_eq!(c.leer(ANTERIOR).as_deref(), Some("de antes"));
        // No se puede guardar el que hay: no se cambia.
        let c = Carpeta::nueva("sin-guardar");
        std::fs::create_dir(c.0.join(ANTERIOR)).unwrap();
        assert!(c.cambiar().is_err());
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
        // No hay a qué volver.
        let c = Carpeta::nueva("sin-anterior");
        assert!(c.volver().is_err());
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
    }

    #[test]
    fn si_no_se_puede_guardar_no_queda_media_copia_y_guardado_no_se_copia_otra_vez() {
        let c = Carpeta::nueva("guarda");
        let (programa, anterior) = (c.0.join("rustwaves.exe"), c.0.join(ANTERIOR));
        std::fs::create_dir(&anterior).unwrap();
        assert!(guardar(&programa, &anterior).is_err());
        assert_eq!(c.leer(&format!("{ANTERIOR}.parte")), None);
        std::fs::remove_dir(&anterior).unwrap();
        guardar(&programa, &anterior).unwrap();
        // Ya guardado, no hace falta sitio para otra copia: aquí no lo habría.
        std::fs::create_dir(c.0.join(format!("{ANTERIOR}.parte"))).unwrap();
        c.cambiar().unwrap();
        assert_eq!(c.leer(ANTERIOR).as_deref(), Some("viejo"));
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("nuevo"));
    }

    #[test]
    fn un_corte_a_medias_se_repite_sin_problema() {
        let c = Carpeta::nueva("corte");
        // Se cortó mientras guardaba: quedó media copia.
        std::fs::write(c.0.join(format!("{ANTERIOR}.parte")), "vie").unwrap();
        c.cambiar().unwrap();
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("nuevo"));
        assert_eq!(c.leer(ANTERIOR).as_deref(), Some("viejo"));
    }

    #[test]
    fn en_una_portable_se_cambia_y_lo_de_la_persona_no_se_toca() {
        let c = Carpeta::nueva("portable");
        std::fs::create_dir(c.0.join("datos")).unwrap();
        std::fs::write(c.0.join("datos").join("celulares.txt"), "mio").unwrap();
        std::fs::write(c.0.join("portable.txt"), "RustWaves portable").unwrap();
        let mut abierto = Vec::new();
        assert!(relevar_en(&c.0, "rustwaves.exe", &mut |nueva| {
            abierto.push((c.leer("rustwaves.exe").unwrap(), nueva));
            true
        })
        .unwrap());
        assert_eq!(abierto, [("nuevo".to_string(), true)]);
        assert_eq!((c.leer(NUEVO), c.leer(ANTERIOR)), (None, None));
        assert_eq!(c.leer("datos/celulares.txt").as_deref(), Some("mio"));
        assert_eq!(c.leer("portable.txt").as_deref(), Some("RustWaves portable"));
    }

    #[test]
    fn si_la_nueva_no_abre_vuelve_la_de_antes_y_se_abre() {
        let c = Carpeta::nueva("no-abre");
        let mut abierto = Vec::new();
        assert!(!relevar_en(&c.0, "rustwaves.exe", &mut |nueva| {
            abierto.push((c.leer("rustwaves.exe").unwrap(), nueva));
            false
        })
        .unwrap());
        assert_eq!(abierto, [("nuevo".to_string(), true), ("viejo".to_string(), false)]);
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
        // Sin nada nuevo que poner, se abre la de siempre.
        abierto.clear();
        assert!(relevar_en(&c.0, "rustwaves.exe", &mut |nueva| {
            abierto.push((c.leer("rustwaves.exe").unwrap(), nueva));
            true
        })
        .is_err());
        assert_eq!(abierto, [("viejo".to_string(), false)]);
    }

    /// El que releva está en marcha desde el archivo que pasa a ser el de
    /// siempre, y Windows no deja pisar un programa abierto.
    #[test]
    fn con_el_que_releva_en_marcha_tambien_vuelve_la_de_antes() {
        let c = Carpeta::nueva("en-marcha");
        let ping = paquete::carpeta_conocida(&FOLDERID_System).unwrap().join("ping.exe");
        std::fs::copy(ping, c.0.join(NUEVO)).unwrap();
        let mut relevo = Command::new(c.0.join(NUEVO))
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut abierto = Vec::new();
        let hecho = relevar_en(&c.0, "rustwaves.exe", &mut |nueva| {
            abierto.push(nueva);
            false
        });
        let _ = relevo.kill();
        let _ = relevo.wait();
        assert!(!hecho.unwrap());
        assert_eq!(abierto, [true, false]);
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
    }

    #[test]
    fn un_zip_en_una_carpeta_con_otro_alfabeto_tambien_se_abre() {
        let c = Carpeta::nueva("alfabeto");
        std::fs::remove_file(c.0.join(NUEVO)).unwrap();
        let dentro = c.0.join("dentro");
        std::fs::create_dir(&dentro).unwrap();
        std::fs::write(dentro.join("rustwaves.exe"), "del zip").unwrap();
        let zip = c.0.join("portable.zip");
        let mut tar = tar().unwrap();
        tar.arg("-a").arg("-cf").arg(&zip).arg("-C").arg(&dentro).arg("rustwaves.exe");
        assert!(tar.status().unwrap().success());
        let otra = c.0.join("Загрузки ダウンロード");
        std::fs::create_dir(&otra).unwrap();
        std::fs::rename(&zip, otra.join("portable.zip")).unwrap();
        preparar(&otra.join("portable.zip"), &c.0).unwrap();
        assert_eq!(c.leer(NUEVO).as_deref(), Some("del zip"));
    }

    #[test]
    fn del_zip_sale_solo_el_programa_junto_al_de_siempre() {
        let c = Carpeta::nueva("zip");
        std::fs::remove_file(c.0.join(NUEVO)).unwrap();
        let dentro = c.0.join("dentro");
        std::fs::create_dir(&dentro).unwrap();
        std::fs::write(dentro.join("rustwaves.exe"), "del zip").unwrap();
        std::fs::write(dentro.join("portable.txt"), "otro").unwrap();
        let zip = c.0.join("portable.zip");
        let mut tar = tar().unwrap();
        tar.arg("-a").arg("-cf").arg(&zip).arg("-C").arg(&dentro).args(["rustwaves.exe", "portable.txt"]);
        assert!(tar.status().unwrap().success());

        preparar(&zip, &c.0).unwrap();
        assert_eq!(c.leer(NUEVO).as_deref(), Some("del zip"));
        assert_eq!(c.leer("rustwaves.exe").as_deref(), Some("viejo"));
        assert_eq!(c.leer("portable.txt"), None);
        // Otra ventana lo está escribiendo: no se le pisa.
        let otra = File::options().write(true).share_mode(FILE_SHARE_READ.0).open(c.0.join(NUEVO)).unwrap();
        assert!(preparar(&zip, &c.0).is_err());
        drop(otra);
        assert_eq!(c.leer(NUEVO).as_deref(), Some("del zip"));
        // Un zip sin el programa, o una carpeta que no deja escribirlo: nada.
        std::fs::remove_file(c.0.join(NUEVO)).unwrap();
        std::fs::write(&zip, "no es un zip").unwrap();
        assert!(preparar(&zip, &c.0).is_err());
        assert_eq!(c.leer(NUEVO), None);
        std::fs::create_dir(c.0.join(NUEVO)).unwrap();
        assert!(preparar(&zip, &c.0).is_err());
    }

    #[test]
    fn limpiar_quita_solo_lo_suyo() {
        let c = Carpeta::nueva("limpiar");
        for nombre in [ANTERIOR, &format!("{ANTERIOR}.parte"), "fotos.parte", "portable.txt"] {
            std::fs::write(c.0.join(nombre), "x").unwrap();
        }
        limpiar_restos(&c.0);
        let mut quedan: Vec<String> =
            std::fs::read_dir(&c.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        quedan.sort();
        assert_eq!(quedan, ["fotos.parte", "portable.txt", "rustwaves.exe"]);
    }
}
