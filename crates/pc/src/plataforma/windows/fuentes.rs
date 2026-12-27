//! Las letras de Windows: las que el programa usa de fábrica, con su archivo ya
//! sabido, y todas las instaladas, que se le preguntan a DirectWrite.

use std::path::{Path, PathBuf};

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC, DWRITE_FONT_SIMULATIONS_NONE,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWriteCreateFactory, IDWriteFactory, IDWriteFactory6,
    IDWriteFont3, IDWriteFontCollection2, IDWriteFontFamily2, IDWriteLocalFontFileLoader,
};
use windows::core::{BOOL, HSTRING, Interface, Result, w};

/// La letra de Windows (la de Windows 11 y, si no está, la de siempre), una con
/// remates y una de ancho fijo.
pub const EQUIPO: [&str; 2] = ["Segoe UI Variable", "Segoe UI"];
pub const SERIFA: [&str; 1] = ["Georgia"];
pub const FIJA: [&str; 2] = ["Cascadia Mono", "Consolas"];
/// Cómo se dicen esas tres en «Por partes».
pub const NOMBRES_DE_LETRA: Option<[&str; 3]> = Some(["Segoe UI", "Georgia", "Cascadia"]);

/// Los grosores que se ofrecen.
const GROSORES: [u16; 4] = [400, 500, 600, 700];

/// El archivo de cada grosor de las de fábrica, para no preguntar al arrancar.
/// Las que los llevan todos en uno, lo repiten.
fn de_fabrica(nombre: &str) -> &'static [(u16, &'static str)] {
    match nombre {
        "Segoe UI Variable" => &[(400, "SegUIVar.ttf"), (500, "SegUIVar.ttf"), (600, "SegUIVar.ttf"), (700, "SegUIVar.ttf")],
        "Segoe UI" => &[(400, "segoeui.ttf"), (600, "seguisb.ttf"), (700, "segoeuib.ttf")],
        "Cascadia Mono" => {
            &[(400, "CascadiaMono.ttf"), (500, "CascadiaMono.ttf"), (600, "CascadiaMono.ttf"), (700, "CascadiaMono.ttf")]
        }
        "Consolas" => &[(400, "consola.ttf"), (700, "consolab.ttf")],
        "Georgia" => &[(400, "georgia.ttf"), (700, "georgiab.ttf")],
        _ => &[],
    }
}

fn sabido(nombre: &str, peso: u16) -> Option<PathBuf> {
    let (_, archivo) = de_fabrica(nombre).iter().find(|(p, _)| *p == peso)?;
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    Some(Path::new(&windows).join("Fonts").join(archivo)).filter(|ruta| ruta.is_file())
}

/// Los grosores que hay de esa fuente; ninguno si no está.
pub fn pesos_de_fuente(nombre: &str) -> Vec<u16> {
    pesos_sabidos(nombre).or_else(|| instalada(nombre).map(|f| pesos(&rectas(&f)))).unwrap_or_default()
}

/// Los de una de fábrica: DirectWrite calla los intermedios de las que los llevan
/// todos en uno.
fn pesos_sabidos(nombre: &str) -> Option<Vec<u16>> {
    let suyos: Vec<u16> = de_fabrica(nombre).iter().map(|(p, _)| *p).filter(|p| sabido(nombre, *p).is_some()).collect();
    (!suyos.is_empty()).then_some(suyos)
}

/// Dónde está esa fuente con ese grosor, y cuál es dentro del archivo.
pub fn archivo_de_fuente(nombre: &str, peso: u16) -> Option<(PathBuf, u32)> {
    if let Some(ruta) = sabido(nombre, peso) {
        return Some((ruta, 0));
    }
    let letras = rectas(&instalada(nombre)?);
    let (_, letra) = letras.iter().min_by_key(|(suyo, _)| suyo.abs_diff(peso))?;
    archivo(letra).ok()
}

/// Todas las instaladas que se pueden leer, por orden, con sus grosores. Las que
/// son de dibujos o no tienen nuestras letras no están.
pub fn familias() -> Vec<(String, Vec<u16>)> {
    let Ok(todas) = instaladas(true) else { return Vec::new() };
    // SAFETY: solo se pregunta por las que la lista dice tener.
    let cuantas = unsafe { todas.GetFontFamilyCount() };
    (0..cuantas)
        .filter_map(|i| {
            // SAFETY: `i` es menor que las que hay.
            let familia = unsafe { todas.GetFontFamily(i) }.ok()?;
            let letras = rectas(&familia);
            let (_, normal) = letras.iter().min_by_key(|(peso, _)| peso.abs_diff(400))?;
            if !se_lee(normal) {
                return None;
            }
            let nombre = nombre(&familia).ok()?;
            let suyos = pesos_sabidos(&nombre).unwrap_or_else(|| pesos(&letras));
            Some((nombre, suyos))
        })
        .collect()
}

/// Las de Windows y las que la persona instaló solo para ella. Con `al_dia`
/// se mira antes si hay alguna nueva.
fn instaladas(al_dia: bool) -> Result<IDWriteFontCollection2> {
    // SAFETY: cada objeto se suelta solo y lo que se escribe es de aquí.
    unsafe {
        let fabrica: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        if al_dia {
            fabrica.cast::<IDWriteFactory>()?.GetSystemFontCollection(&mut None, true)?;
        }
        fabrica.GetSystemFontCollection(false, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)
    }
}

fn instalada(nombre: &str) -> Option<IDWriteFontFamily2> {
    let todas = instaladas(false).ok()?;
    let (mut cual, mut esta) = (0, BOOL(0));
    // SAFETY: Windows escribe en esas dos, y `cual` solo se usa si está.
    unsafe {
        todas.FindFamilyName(&HSTRING::from(nombre), &mut cual, &mut esta).ok()?;
        if esta.as_bool() { todas.GetFontFamily(cual).ok() } else { None }
    }
}

/// Cada grosor que la fuente trae de verdad, sin inclinar y del ancho más normal.
fn rectas(familia: &IDWriteFontFamily2) -> Vec<(u16, IDWriteFont3)> {
    // SAFETY: solo se pregunta por las que la familia dice tener.
    unsafe {
        let hay = (0..familia.GetFontCount()).filter_map(|i| familia.GetFont(i).ok());
        let todas: Vec<IDWriteFont3> = hay.filter(|f| f.GetSimulations() == DWRITE_FONT_SIMULATIONS_NONE).collect();
        let lejos = |f: &IDWriteFont3| {
            (f.GetStyle() != DWRITE_FONT_STYLE_NORMAL, f.GetStretch().0.abs_diff(DWRITE_FONT_STRETCH_NORMAL.0))
        };
        let mejor = todas.iter().map(lejos).min();
        todas.into_iter().filter(|f| Some(lejos(f)) == mejor).map(|f| (f.GetWeight().0 as u16, f)).collect()
    }
}

/// De los que se ofrecen, los que tiene. Si no es ninguno, vale el que haya.
fn pesos(letras: &[(u16, IDWriteFont3)]) -> Vec<u16> {
    let suyos: Vec<u16> = GROSORES.into_iter().filter(|g| letras.iter().any(|(p, _)| p == g)).collect();
    if suyos.is_empty() && !letras.is_empty() { vec![GROSORES[0]] } else { suyos }
}

fn se_lee(letra: &IDWriteFont3) -> bool {
    // SAFETY: solo pregunta.
    unsafe { !letra.IsSymbolFont().as_bool() && "añA0?".chars().all(|c| letra.HasCharacter(c.into()).as_bool()) }
}

fn nombre(familia: &IDWriteFontFamily2) -> Result<String> {
    // SAFETY: el texto cabe en `letras`, que lleva sitio para el cero del final.
    unsafe {
        let nombres = familia.GetFamilyNames()?;
        let (mut cual, mut esta) = (0, BOOL(0));
        nombres.FindLocaleName(w!("en-us"), &mut cual, &mut esta)?;
        let cual = if esta.as_bool() { cual } else { 0 };
        let mut letras = vec![0; nombres.GetStringLength(cual)? as usize + 1];
        nombres.GetString(cual, &mut letras)?;
        letras.pop();
        Ok(String::from_utf16_lossy(&letras))
    }
}

fn archivo(letra: &IDWriteFont3) -> Result<(PathBuf, u32)> {
    // SAFETY: la clave es del archivo y vive lo que él; la ruta cabe en `letras`.
    unsafe {
        let cara = letra.CreateFontFace()?;
        let (mut cuantos, mut suyo) = (1, None);
        cara.GetFiles(&mut cuantos, Some(&mut suyo))?;
        let suyo = suyo.ok_or_else(windows::core::Error::empty)?;
        let (mut clave, mut mide) = (std::ptr::null_mut(), 0);
        suyo.GetReferenceKey(&mut clave, &mut mide)?;
        let lector: IDWriteLocalFontFileLoader = suyo.GetLoader()?.cast()?;
        let mut letras = vec![0; lector.GetFilePathLengthFromKey(clave, mide)? as usize + 1];
        lector.GetFilePathFromKey(clave, mide, &mut letras)?;
        letras.pop();
        Ok((String::from_utf16_lossy(&letras).into(), cara.GetIndex()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn estan_todas_las_que_se_pueden_leer_con_sus_grosores() {
        let hay = familias();
        let de = |nombre: &str| hay.iter().find(|(n, _)| n == nombre).map(|(_, pesos)| pesos.as_slice());
        assert_eq!(de("Verdana"), Some(&[400, 700][..]));
        assert_eq!(de("Impact"), Some(&[400][..]));
        // De dibujos: no se leería nada.
        assert_eq!((de("Wingdings"), de("Segoe MDL2 Assets")), (None, None));
        for (nombre, pesos) in &hay {
            assert!(!pesos.is_empty(), "{nombre} no tiene grosor");
            let (ruta, _) = archivo_de_fuente(nombre, pesos[0]).unwrap_or_else(|| panic!("{nombre} no tiene archivo"));
            assert!(ruta.is_file(), "{nombre}: {}", ruta.display());
            // Mirarlas todas no le quita ni le pone grosores a ninguna.
            assert_eq!(*pesos, pesos_de_fuente(nombre), "{nombre}");
        }
    }

    #[test]
    fn la_que_no_esta_no_tiene_nada() {
        assert!(pesos_de_fuente("No existe").is_empty());
        assert_eq!(archivo_de_fuente("No existe", 400), None);
    }

    #[test]
    fn cada_grosor_es_su_archivo() {
        let de = |peso| archivo_de_fuente("Verdana", peso).unwrap().0.file_name().unwrap().to_ascii_lowercase();
        assert_eq!((de(400), de(700)), ("verdana.ttf".into(), "verdanab.ttf".into()));
    }

    /// Cuánto tarda, y qué hay en este equipo.
    #[test]
    #[ignore = "solo mide"]
    fn cuanto_tarda_la_lista() {
        for vuelta in 0..2 {
            let desde = std::time::Instant::now();
            let hay = familias();
            println!("vuelta {vuelta}: {} en {:?}", hay.len(), desde.elapsed());
        }
        let desde = std::time::Instant::now();
        println!("una: {:?} en {:?}", archivo_de_fuente("Verdana", 400), desde.elapsed());
        for (nombre, pesos) in familias() {
            let mide = archivo_de_fuente(&nombre, 400).and_then(|(r, _)| r.metadata().ok()).map_or(0, |m| m.len());
            print!("{nombre} {pesos:?} {} KB; ", mide / 1024);
        }
    }
}
