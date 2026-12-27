//! Las fuentes del sistema, que las sabe `fontconfig`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

/// Las que el sistema tenga puestas: la de siempre, una con remates y una de
/// ancho fijo.
pub const EQUIPO: [&str; 1] = ["sans-serif"];
pub const SERIFA: [&str; 1] = ["serif"];
pub const FIJA: [&str; 1] = ["monospace"];
/// Cada sistema tiene las suyas: se dicen por lo que son.
pub const NOMBRES_DE_LETRA: Option<[&str; 3]> = None;

/// Las que tienen a, ñ, A, 0 y ?.
const NUESTRAS: &str = ":charset=61 f1 41 30 3f";
const FORMATO: &str = "%{family[0]}\t%{weight}\t%{slant}\t%{width}\t%{symbol}\t%{index}\t%{file}\n";

/// Un grosor de una fuente instalada.
#[derive(Debug, Clone, PartialEq)]
struct Letra {
    familia: String,
    peso: u16,
    /// Lo inclinada y lo lejos que está del ancho normal: cuanto menos, mejor.
    lejos: (u32, u32),
    archivo: PathBuf,
    indice: u32,
}

/// Los grosores que hay de esa fuente; ninguno si no está.
pub fn pesos_de_fuente(nombre: &str) -> Vec<u16> {
    if de_todas(nombre) {
        return if la_que_toca(nombre, 400).is_some() { vec![400, 700] } else { Vec::new() };
    }
    pesos(&rectas(&instaladas(false), nombre))
}

/// Dónde está esa fuente con ese grosor, y cuál es dentro del archivo.
pub fn archivo_de_fuente(nombre: &str, peso: u16) -> Option<(PathBuf, u32)> {
    if de_todas(nombre) {
        return la_que_toca(nombre, peso);
    }
    let todas = instaladas(false);
    let letra = rectas(&todas, nombre).into_iter().min_by_key(|l| l.peso.abs_diff(peso))?;
    Some((letra.archivo.clone(), letra.indice))
}

/// Todas las instaladas que se pueden leer, con sus grosores.
pub fn familias() -> Vec<(String, Vec<u16>)> {
    let todas = instaladas(true);
    let mut nombres: Vec<&str> = todas.iter().map(|l| l.familia.as_str()).collect();
    nombres.sort_unstable();
    nombres.dedup();
    nombres.into_iter().map(|n| (n.to_string(), pesos(&rectas(&todas, n)))).collect()
}

/// Los nombres que valen para «la que haya».
fn de_todas(nombre: &str) -> bool {
    [EQUIPO[0], SERIFA[0], FIJA[0]].contains(&nombre)
}

/// La que el sistema usa para ese nombre.
fn la_que_toca(nombre: &str, peso: u16) -> Option<(PathBuf, u32)> {
    let grosor = if peso < 600 { "regular" } else { "bold" };
    let pide = [&format!("{nombre}:{grosor}"), "-f", FORMATO];
    let dicho = Command::new("fc-match").args(pide).output().ok()?;
    let letra = una(&String::from_utf8_lossy(&dicho.stdout))?;
    Some((letra.archivo, letra.indice))
}

/// Preguntar cuesta un programa: se recuerda. Con `al_dia`, se pregunta otra vez.
fn instaladas(al_dia: bool) -> Arc<Vec<Letra>> {
    static SABIDAS: Mutex<Option<Arc<Vec<Letra>>>> = Mutex::new(None);
    let mut sabidas = SABIDAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hay) = sabidas.as_ref().filter(|_| !al_dia) {
        return hay.clone();
    }
    let dicho = Command::new("fc-list").args([NUESTRAS, "-f", FORMATO]).output();
    let dicho = dicho.map(|d| String::from_utf8_lossy(&d.stdout).into_owned()).unwrap_or_default();
    let hay = Arc::new(dicho.lines().filter_map(una).collect::<Vec<_>>());
    *sabidas = Some(hay.clone());
    hay
}

/// Una línea de [`FORMATO`]. `None` si es de dibujos o no se sabe leer.
fn una(linea: &str) -> Option<Letra> {
    let [familia, peso, inclinada, ancho, dibujos, indice, archivo] =
        linea.trim_end_matches('\n').splitn(7, '\t').collect::<Vec<_>>()[..]
    else {
        return None;
    };
    let sirve = [".ttf", ".otf", ".ttc", ".otc"].iter().any(|fin| archivo.to_lowercase().ends_with(fin));
    if dibujos == "True" || !sirve {
        return None;
    }
    // Una con todos los grosores sale también entera, con «[80 200]»: basta cada uno.
    let peso = grosor(peso.parse().ok()?);
    let lejos = (inclinada.parse().unwrap_or(0), ancho.parse::<f32>().map_or(0, |a| (a - 100.0).abs() as u32));
    // Los bits altos dicen cuál grosor es: aquí se pide aparte.
    let indice = indice.parse::<u32>().ok()? & 0xFFFF;
    Some(Letra { familia: familia.into(), peso, lejos, archivo: archivo.into(), indice })
}

/// `fontconfig` cuenta el grosor a su manera.
fn grosor(suyo: f32) -> u16 {
    match suyo as u32 {
        ..=74 => 300,
        75..=90 => 400,
        91..=140 => 500,
        141..=190 => 600,
        191..=202 => 700,
        _ => 800,
    }
}

/// Cada grosor de esa fuente, sin inclinar y del ancho más normal.
fn rectas<'a>(todas: &'a [Letra], nombre: &str) -> Vec<&'a Letra> {
    let suyas: Vec<&Letra> = todas.iter().filter(|l| l.familia == nombre).collect();
    let mejor = suyas.iter().map(|l| l.lejos).min();
    suyas.into_iter().filter(|l| Some(l.lejos) == mejor).collect()
}

/// De los que se ofrecen, los que tiene. Si no es ninguno, vale el que haya.
fn pesos(letras: &[&Letra]) -> Vec<u16> {
    let suyos: Vec<u16> = [400, 500, 600, 700].into_iter().filter(|g| letras.iter().any(|l| l.peso == *g)).collect();
    if suyos.is_empty() && !letras.is_empty() { vec![400] } else { suyos }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DICHO: &str = "Noto Sans\t80\t0\t100\tFalse\t65536\t/f/NotoSans.ttf\n\
        Noto Sans\t200\t0\t100\tFalse\t131072\t/f/NotoSans.ttf\n\
        Noto Sans\t180\t0\t75\tFalse\t0\t/f/NotoSans-Condensed.ttf\n\
        Noto Sans\t180\t100\t100\tFalse\t0\t/f/NotoSans-Italic.ttf\n\
        Noto Sans\t[0 210]\t0\t[62.5 100]\tFalse\t0\t/f/NotoSans.ttf\n\
        Dibujos\t80\t0\t100\tTrue\t0\t/f/Dibujos.ttf\n\
        Viejas\t80\t0\t100\tFalse\t0\t/f/viejas.pcf.gz\n";

    #[test]
    fn de_cada_fuente_salen_sus_grosores_rectos_y_de_ancho_normal() {
        let todas: Vec<Letra> = DICHO.lines().filter_map(una).collect();
        assert!(todas.iter().all(|l| l.familia == "Noto Sans"), "{todas:?}");
        let rectas = rectas(&todas, "Noto Sans");
        assert_eq!(pesos(&rectas), [400, 700]);
        assert!(rectas.iter().all(|l| l.indice == 0));
        assert_eq!(pesos(&super::rectas(&todas, "Otra")), [0u16; 0]);
    }

    #[test]
    fn lo_que_no_se_entiende_no_vale() {
        assert_eq!(una(""), None);
        assert_eq!(una("Noto Sans\t80\t0"), None);
    }

    #[test]
    fn las_del_sistema_estan_donde_dicen() {
        assert!(archivo_de_fuente(EQUIPO[0], 400).is_some_and(|(ruta, _)| ruta.is_file()));
        assert!(pesos_de_fuente("No existe esta fuente").is_empty());
        for (nombre, suyos) in familias() {
            assert_eq!(pesos_de_fuente(&nombre), suyos, "{nombre}");
            for peso in suyos {
                assert!(archivo_de_fuente(&nombre, peso).is_some_and(|(ruta, _)| ruta.is_file()), "{nombre} {peso}");
            }
        }
    }
}
