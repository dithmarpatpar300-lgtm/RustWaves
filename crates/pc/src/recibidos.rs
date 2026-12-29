//! Lo que envía el celular, hasta quedar en Descargas: nace con otro nombre y ya
//! marcado como venido de fuera, y solo entero recibe el suyo. No se abre nada.
//!
//! Todo es del hilo del envío: el disco y el antivirus pueden tardar.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use enlace::archivos::{Archivo, Resultado};
use enlace::envios::Aceptado;
use enlace::nombre::{MAX_NOMBRE_ARCHIVO, con_numero, limpio};
use enlace::tipo::{Donde, Tipo, tipo};

use crate::plataforma::{self, Entregado, adjunto};

const AQUI: Donde = if cfg!(windows) { Donde::Windows } else { Donde::Linux };

/// Lo que tiene que quedar libre después de guardar: 1 GB.
const QUEDA: u64 = 1 << 30;

/// Con el mismo nombre, hasta «Playa (99).jpg».
const REPETIDOS: u32 = 99;

/// Lo que cabe de una ruta en Windows sin la marca ni la barra; Linux admite
/// mucho más. Con menos de 40 para el nombre no se guarda.
const MAX_RUTA: usize = 236;
const MIN_NOMBRE: usize = 40;

/// Donde se guarda lo que llega, exista ya o no; `None` si no se sabe o si es un
/// enlace a otro sitio.
pub fn carpeta() -> Option<PathBuf> {
    let programa = std::env::current_exe().ok()?;
    carpeta_en(&plataforma::descargas()?, programa.parent()?)
}

/// La portable puede vivir ahí mismo: junto a ella no se guarda nada, que un
/// archivo recibido podría cambiar lo que hace.
fn carpeta_en(descargas: &Path, del_programa: &Path) -> Option<PathBuf> {
    let primera = descargas.join("RustWaves");
    // Windows no distingue mayúsculas y puede devolverlas como se las preguntaron.
    let real = |c: &Path| fs::canonicalize(c).ok().map(|r| r.to_string_lossy().to_lowercase());
    let junto = real(&primera).is_some_and(|c| real(del_programa) == Some(c));
    let carpeta = if junto { primera.join("Recibido") } else { primera.clone() };
    (de_verdad(&primera) && de_verdad(&carpeta)).then_some(carpeta)
}

/// Si es una carpeta y no un enlace a otra parte, o si aún no hay nada.
fn de_verdad(carpeta: &Path) -> bool {
    match fs::symlink_metadata(carpeta) {
        Ok(datos) => datos.is_dir(),
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// Los bytes que faltan para guardar `total` y que quede 1 GB. 0 si caben, o si
/// el sistema no dice cuánto hay: entonces lo dirá al escribir.
pub fn falta(carpeta: &Path, total: u64) -> u64 {
    let libre = carpeta.ancestors().find(|c| c.is_dir()).and_then(plataforma::libre);
    libre.map_or(0, |libre| cuanto_falta(libre, total))
}

fn cuanto_falta(libre: u64, total: u64) -> u64 {
    total.saturating_add(QUEDA).saturating_sub(libre)
}

/// Borra los parciales que dejara un cierre a mitad. Los que otra copia abierta
/// está escribiendo, no.
pub fn barrer(carpeta: &Path) {
    if !de_verdad(carpeta) {
        return;
    }
    for hay in fs::read_dir(carpeta).into_iter().flatten().flatten() {
        let nuestro = hay.file_name().to_str().is_some_and(es_parcial) && hay.file_type().is_ok_and(|t| t.is_file());
        if nuestro && abandonado(&hay.path()) {
            let _ = fs::remove_file(hay.path());
        }
    }
}

fn abandonado(parcial: &Path) -> bool {
    File::open(parcial).is_ok_and(|p| !matches!(p.try_lock(), Err(TryLockError::WouldBlock)))
}

fn nombre_parcial(proceso: u32, n: u32) -> String {
    format!("~rustwaves-{proceso}-{n}.parte")
}

/// Exactamente los de [`nombre_parcial`].
fn es_parcial(nombre: &str) -> bool {
    let numeros = nombre.strip_prefix("~rustwaves-").and_then(|n| n.strip_suffix(".parte")).and_then(|n| n.split_once('-'));
    numeros.is_some_and(|(a, b)| [a, b].iter().all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())))
}

/// Un parcial nuevo, tomado mientras se escribe: así no lo toca nadie más ni lo
/// barre otra copia.
fn crear_parcial(carpeta: &Path) -> io::Result<(File, PathBuf)> {
    static N: AtomicU32 = AtomicU32::new(1);
    loop {
        let ruta = carpeta.join(nombre_parcial(std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        match OpenOptions::new().write(true).create_new(true).open(&ruta) {
            Ok(archivo) => {
                // Hay discos que no saben: se sigue sin eso.
                let _ = archivo.try_lock();
                return Ok((archivo, ruta));
            }
            // De otro proceso con el mismo número, ya cerrado.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Lo que se le dice al celular de un fallo del disco.
fn de_disco(e: &io::Error) -> Resultado {
    match (e.kind(), e.raw_os_error()) {
        (ErrorKind::StorageFull | ErrorKind::QuotaExceeded, _) => Resultado::SinEspacio,
        // ERROR_VIRUS_INFECTED y ERROR_VIRUS_DELETED; en Linux no existen.
        (_, Some(225 | 226)) => Resultado::Antivirus,
        (ErrorKind::PermissionDenied, _) => Resultado::NoLoDejo,
        _ => Resultado::Fallo,
    }
}

/// Un texto recibido, en «Texto.txt» o en el siguiente que esté libre. `carpeta`
/// es la de [`carpeta`].
pub fn guardar_texto(carpeta: &Path, texto: &str) -> Resultado {
    let archivo = Archivo { nombre: "Texto.txt".into(), tamano: texto.len() as u64 };
    match Recibido::empezar(carpeta, &archivo) {
        Ok(mut recibido) => {
            // Si falla, lo dice `guardar`.
            let _ = recibido.write_all(texto.as_bytes());
            recibido.guardar()
        }
        Err(no) => no,
    }
}

/// Un archivo que está llegando. Soltarlo sin [`Recibido::guardar`] borra lo que
/// hubiera.
pub struct Recibido {
    carpeta: PathBuf,
    /// Ya limpio y del largo que cabe: el tipo es el de este nombre.
    nombre: String,
    tope: usize,
    tipo: Tipo,
    tamano: u64,
    van: u64,
    /// Lo primero que falló al escribir.
    roto: Option<Resultado>,
    archivo: Option<File>,
    parcial: PathBuf,
}

impl Recibido {
    /// Solo con lo que la persona aceptó. `carpeta` es la de [`carpeta`].
    pub fn nuevo(carpeta: &Path, aceptado: &Aceptado) -> Result<Recibido, Resultado> {
        Recibido::empezar(carpeta, aceptado.archivo())
    }

    /// Todo lo que puede decir que no lo dice aquí, antes del primer byte.
    fn empezar(carpeta: &Path, archivo: &Archivo) -> Result<Recibido, Resultado> {
        let cabe = if cfg!(windows) { MAX_RUTA.saturating_sub(carpeta.as_os_str().len()) } else { MAX_NOMBRE_ARCHIVO };
        let tope = cabe.min(MAX_NOMBRE_ARCHIVO);
        if tope < MIN_NOMBRE {
            return Err(Resultado::Fallo);
        }
        let mut nombre = limpio(&archivo.nombre, tope);
        // Con el nombre de un parcial, el siguiente barrido lo borraría.
        if es_parcial(&nombre) {
            nombre = limpio(&format!("_{nombre}"), tope);
        }
        let tipo = tipo(&nombre, AQUI);
        if !tipo.pasa() || !adjunto::permitido(&carpeta.join(&nombre)) {
            return Err(Resultado::NoPermitido);
        }
        fs::create_dir_all(carpeta).map_err(|e| de_disco(&e))?;
        if !de_verdad(carpeta) {
            return Err(Resultado::Fallo);
        }
        if falta(carpeta, archivo.tamano) > 0 {
            return Err(Resultado::SinEspacio);
        }
        let (abierto, parcial) = crear_parcial(carpeta).map_err(|e| de_disco(&e))?;
        let recibido = Recibido {
            carpeta: carpeta.to_path_buf(),
            nombre,
            tope,
            tipo,
            tamano: archivo.tamano,
            van: 0,
            roto: None,
            archivo: Some(abierto),
            parcial,
        };
        // Una foto sin marca se queda (una USB en FAT32 no la admite); un programa, no.
        if !marcar(&recibido.parcial) && tipo.fuerte() {
            return Err(Resultado::SinProteger);
        }
        Ok(recibido)
    }

    /// Le da su nombre, si llegó entero, y lo pasa por el antivirus. Una sola vez.
    pub fn guardar(&mut self) -> Resultado {
        let como = self.terminar().err().unwrap_or(Resultado::Guardado);
        self.quitar_parcial();
        como
    }

    /// Primero se cierra. Si ya tiene su nombre, aquí no hay nada que borrar.
    fn quitar_parcial(&mut self) {
        self.archivo = None;
        let _ = fs::remove_file(&self.parcial);
    }

    /// El que tiene en el disco: tras [`Recibido::guardar`], el definitivo.
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Por qué no se pudo escribir, si fue cosa del disco.
    pub fn roto(&self) -> Option<Resultado> {
        self.roto
    }

    fn terminar(&mut self) -> Result<(), Resultado> {
        if let Some(roto) = self.roto {
            return Err(roto);
        }
        let archivo = self.archivo.take().filter(|_| self.van == self.tamano).ok_or(Resultado::Fallo)?;
        archivo.sync_all().map_err(|e| de_disco(&e))?;
        let _ = archivo.unlock();
        drop(archivo);
        let ruta = self.colocar()?;
        self.proteger(&ruta)
    }

    /// Se intenta poner, no se pregunta si existe: nunca pisa nada.
    fn colocar(&mut self) -> Result<PathBuf, Resultado> {
        for n in 1..=REPETIDOS {
            let nombre = if n == 1 { self.nombre.clone() } else { con_numero(&self.nombre, n, self.tope) };
            let ruta = self.carpeta.join(&nombre);
            match plataforma::colocar(&self.parcial, &ruta) {
                Ok(()) => {
                    self.nombre = nombre;
                    return Ok(ruta);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(de_disco(&e)),
            }
        }
        Err(Resultado::Fallo)
    }

    /// Con el nombre puesto, que es el que miran el antivirus y las reglas. Solo lo
    /// que puede hacer daño: cien fotos no esperan cien veces.
    fn proteger(&self, ruta: &Path) -> Result<(), Resultado> {
        let fuerte = self.tipo.fuerte();
        if (fuerte || matches!(self.tipo, Tipo::Comprimido | Tipo::Macros)) && self.tamano > 0 {
            match adjunto::entregar(ruta) {
                Entregado::Bien => {}
                Entregado::Virus => return Err(Resultado::Antivirus),
                Entregado::Politica => return Err(Resultado::NoPermitido),
                Entregado::Falta => return Err(Resultado::NoLoDejo),
            }
        }
        if fuerte && !adjunto::marcado(ruta) && !marcar(ruta) {
            let _ = fs::remove_file(ruta);
            return Err(Resultado::SinProteger);
        }
        Ok(())
    }

    fn escribir(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let sobra = bytes.len() as u64 > self.tamano - self.van;
        let archivo = self.archivo.as_mut().filter(|_| !sobra && self.roto.is_none());
        let escritos = archivo.ok_or(ErrorKind::InvalidData)?.write(bytes)?;
        self.van += escritos as u64;
        Ok(escritos)
    }
}

/// La pone y la vuelve a leer.
fn marcar(ruta: &Path) -> bool {
    adjunto::marcar(ruta).is_ok() && adjunto::marcado(ruta)
}

impl Write for Recibido {
    /// Ni un byte más de los anunciados.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let hecho = self.escribir(bytes);
        if let Err(e) = &hecho
            && e.kind() != ErrorKind::Interrupted
        {
            self.roto.get_or_insert(de_disco(e));
        }
        hecho
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Recibido {
    fn drop(&mut self) {
        self.quitar_parcial();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::carpeta_de_prueba::Carpeta;

    fn archivo(nombre: &str, tamano: usize) -> Archivo {
        Archivo { nombre: nombre.into(), tamano: tamano as u64 }
    }

    fn llega(en: &Path, nombre: &str, bytes: &[u8]) -> Resultado {
        let mut r = Recibido::empezar(en, &archivo(nombre, bytes.len())).unwrap();
        r.write_all(bytes).unwrap();
        r.guardar()
    }

    fn hay(en: &Path) -> Vec<String> {
        let mut nombres: Vec<_> =
            fs::read_dir(en).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        nombres.sort();
        nombres
    }

    #[test]
    fn se_guarda_entero_marcado_y_sin_pisar_nada() {
        let c = Carpeta::nueva("recibidos");
        let en = c.join("RustWaves");
        assert_eq!(llega(&en, "Playa.jpg", b"una"), Resultado::Guardado);
        assert_eq!(llega(&en, r"..\..\Playa.jpg", b"otra"), Resultado::Guardado);
        assert_eq!(llega(&en, "vacio.txt", b""), Resultado::Guardado);
        assert_eq!(hay(&en), ["Playa (2).jpg", "Playa.jpg", "vacio.txt"]);
        assert_eq!(fs::read(en.join("Playa.jpg")).unwrap(), b"una");
        assert_eq!(fs::read(en.join("Playa (2).jpg")).unwrap(), b"otra");
        for nombre in hay(&en) {
            assert!(adjunto::marcado(&en.join(&nombre)), "{nombre}");
        }
    }

    #[test]
    fn la_marca_va_antes_del_primer_byte() {
        let c = Carpeta::nueva("primer-byte");
        let r = Recibido::empezar(&c, &archivo("Playa.jpg", 3)).unwrap();
        let [parcial] = &hay(&c)[..] else { panic!("solo el parcial") };
        assert!(es_parcial(parcial) && adjunto::marcado(&c.join(parcial)));
        assert_eq!(fs::metadata(c.join(parcial)).unwrap().len(), 0);
        drop(r);
        assert!(hay(&c).is_empty(), "soltarlo sin guardar lo borra");
    }

    /// Lo que pasa si el antivirus o el disco se comen la marca.
    #[cfg(windows)]
    #[test]
    fn lo_desconocido_sin_marca_se_vuelve_a_marcar_o_se_borra() {
        let c = Carpeta::nueva("sin-marca");
        let r = Recibido::empezar(&c, &archivo("LEEME", 0)).unwrap();
        let ruta = c.join("LEEME");
        let sin_marca = || {
            fs::write(&ruta, "").unwrap();
            let mut flujo = ruta.clone().into_os_string();
            flujo.push(":Zone.Identifier");
            let _ = fs::remove_file(flujo);
            assert!(!adjunto::marcado(&ruta));
        };
        sin_marca();
        assert_eq!(r.proteger(&ruta), Ok(()));
        assert!(adjunto::marcado(&ruta));

        sin_marca();
        let mut permisos = fs::metadata(&ruta).unwrap().permissions();
        permisos.set_readonly(true);
        fs::set_permissions(&ruta, permisos).unwrap();
        assert_eq!(r.proteger(&ruta), Err(Resultado::SinProteger));
        assert!(!ruta.exists());
    }

    #[test]
    fn ni_un_byte_de_mas_ni_de_menos() {
        let c = Carpeta::nueva("bytes");
        let mut corto = Recibido::empezar(&c, &archivo("a.jpg", 3)).unwrap();
        corto.write_all(b"ab").unwrap();
        assert_eq!(corto.guardar(), Resultado::Fallo);

        let mut largo = Recibido::empezar(&c, &archivo("a.jpg", 3)).unwrap();
        largo.write_all(b"abc").unwrap();
        assert!(largo.write_all(b"d").is_err());
        assert_eq!(largo.guardar(), Resultado::Fallo, "aunque los tres primeros estén");

        let mut roto = Recibido::empezar(&c, &archivo("a.jpg", 3)).unwrap();
        assert!(roto.write_all(b"abcd").is_err());
        assert!(roto.write_all(b"abc").is_err(), "tras un fallo no se sigue");
        drop(roto);
        assert!(hay(&c).is_empty());
    }

    #[test]
    fn lo_que_no_pasa_no_llega_a_crear_nada() {
        let c = Carpeta::nueva("no-pasa");
        let en = c.join("RustWaves");
        for nombre in ["a.lnk", "desktop.ini", "a.theme", "a.url", "a.LNK. "] {
            assert_eq!(Recibido::empezar(&en, &archivo(nombre, 1)).err(), Some(Resultado::NoPermitido), "{nombre}");
        }
        assert!(!en.exists());
        // Un tamaño que no cabe en ningún disco.
        let enorme = Archivo { nombre: "a.jpg".into(), tamano: u64::MAX };
        assert_eq!(Recibido::empezar(&en, &enorme).err(), Some(Resultado::SinEspacio));
        assert!(hay(&en).is_empty());
    }

    #[test]
    fn un_nombre_largo_se_corta_sin_perder_su_final_y_se_repite() {
        let c = Carpeta::nueva("largo");
        let largo = format!("{}.jpg", "ñ".repeat(150));
        assert_eq!(llega(&c, &largo, b"a"), Resultado::Guardado);
        assert_eq!(llega(&c, &largo, b"b"), Resultado::Guardado);
        let nombres = hay(&c);
        assert!(nombres.len() == 2 && nombres.iter().all(|n| n.ends_with(".jpg") && n.len() <= 200), "{nombres:?}");
    }

    /// Se dio por guardado: el barrido no puede llevárselo.
    #[test]
    fn lo_que_llega_con_nombre_de_parcial_se_queda() {
        let c = Carpeta::nueva("como-parcial");
        assert_eq!(llega(&c, "~rustwaves-1-2.parte", b"a"), Resultado::Guardado);
        barrer(&c);
        assert_eq!(hay(&c), ["_~rustwaves-1-2.parte"]);
    }

    #[test]
    fn se_barren_solo_los_parciales_abandonados() {
        let c = Carpeta::nueva("barrido");
        let otros = ["~rustwaves-1.parte", "~rustwaves-1-a.parte", "~rustwaves--.parte", "~rustwaves-1-2.parte.jpg", "a.parte"];
        for nombre in otros.iter().chain(&["~rustwaves-1-2.parte", "~rustwaves-99-1.parte"]) {
            fs::write(c.join(nombre), "x").unwrap();
        }
        fs::create_dir(c.join("~rustwaves-5-5.parte")).unwrap();
        let en_marcha = Recibido::empezar(&c, &archivo("a.jpg", 3)).unwrap();
        let suyo = en_marcha.parcial.file_name().unwrap().to_str().unwrap().to_string();
        barrer(&c);
        let mut quedan: Vec<String> = otros.iter().map(|n| n.to_string()).collect();
        quedan.extend(["~rustwaves-5-5.parte".into(), suyo]);
        quedan.sort();
        assert_eq!(hay(&c), quedan);
        drop(en_marcha);
        barrer(&c.join("no existe"));
    }

    #[test]
    fn junto_al_programa_se_guarda_aparte() {
        let c = Carpeta::nueva("portable");
        let rustwaves = c.join("RustWaves");
        assert_eq!(carpeta_en(&c, &c.join("otra")), Some(rustwaves.clone()), "aún no existe");
        fs::create_dir(&rustwaves).unwrap();
        assert_eq!(carpeta_en(&c, &c), Some(rustwaves.clone()));
        assert_eq!(carpeta_en(&c, &rustwaves), Some(rustwaves.join("Recibido")));
        if cfg!(windows) {
            assert_eq!(carpeta_en(&c, &c.join("RUSTWAVES")), Some(rustwaves.join("Recibido")));
        }
        fs::write(rustwaves.join("Recibido"), "un archivo").unwrap();
        assert_eq!(carpeta_en(&c, &rustwaves), None);
    }

    /// Un enlace de carpeta; en Windows, una unión, que no pide permisos.
    fn enlazar(a: &Path, desde: &Path) {
        #[cfg(windows)]
        {
            let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            let hecho = std::process::Command::new(cmd).args(["/c", "mklink", "/J"]).arg(desde).arg(a).output().unwrap();
            assert!(hecho.status.success());
        }
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(a, desde).unwrap();
    }

    #[test]
    fn un_enlace_a_otro_sitio_no_se_usa() {
        let c = Carpeta::nueva("enlace");
        let [fuera, descargas] = ["fuera", "descargas"].map(|n| c.join(n));
        fs::create_dir(&fuera).unwrap();
        fs::create_dir(&descargas).unwrap();
        let en = descargas.join("RustWaves");
        enlazar(&fuera, &en);
        assert_eq!(carpeta_en(&descargas, &c), None);
        assert_eq!(Recibido::empezar(&en, &archivo("a.jpg", 1)).err(), Some(Resultado::Fallo));
        fs::write(fuera.join("~rustwaves-1-1.parte"), "x").unwrap();
        barrer(&en);
        assert_eq!(hay(&fuera), ["~rustwaves-1-1.parte"]);
        // Descargas, en cambio, puede estar donde la persona quiera.
        let movida = c.join("movida");
        enlazar(&fuera, &movida);
        assert_eq!(carpeta_en(&movida, &c), Some(movida.join("RustWaves")));
    }

    #[test]
    fn siempre_queda_un_giga_libre() {
        assert_eq!(cuanto_falta(QUEDA + 10, 10), 0);
        assert_eq!(cuanto_falta(QUEDA + 10, 11), 1);
        assert_eq!(cuanto_falta(0, 5), QUEDA + 5);
        assert_eq!(cuanto_falta(5, u64::MAX), u64::MAX - 5);
        let c = Carpeta::nueva("sitio");
        assert!(falta(&c.join("aún").join("no existe"), u64::MAX) > 0, "se mira donde sí hay carpeta");
    }

    #[test]
    fn cada_fallo_del_disco_dice_lo_suyo() {
        let de = |clase: ErrorKind| de_disco(&clase.into());
        assert_eq!(de(ErrorKind::StorageFull), Resultado::SinEspacio);
        assert_eq!(de(ErrorKind::QuotaExceeded), Resultado::SinEspacio);
        assert_eq!(de(ErrorKind::PermissionDenied), Resultado::NoLoDejo);
        assert_eq!(de(ErrorKind::Other), Resultado::Fallo);
        assert_eq!(de_disco(&io::Error::from_raw_os_error(225)), Resultado::Antivirus);
    }
}
