//! Lo de buscar versiones que no depende de Kotlin: entra lo recordado y lo
//! bajado, y sale lo que se recuerda ahora y lo que pintar. Kotlin solo baja
//! bytes y dibuja.

use std::path::Path;

use novedad::{Aviso, Memoria, Version, claves, coincide, decidir, direccion_de, leer, recordar};

/// Separa la memoria nueva del aviso. No sale en ninguno de los dos.
pub const CORTE: char = '\u{c}';
/// El archivo de la app entre los publicados.
const APK: &str = "rustwaves.apk";

/// Si hay que buscar sin que nadie lo pida.
pub fn toca(memoria: &str, ahora: u64) -> bool {
    claves().is_some() && Memoria::de_texto(memoria).toca(ahora)
}

/// Lo que se ve sin buscar: «sola ultima nueva», con «-» si no hay nueva.
pub fn resumen(memoria: &str) -> String {
    let m = Memoria::de_texto(memoria);
    let nueva = m.nueva(Version::ESTA).map_or_else(|| "-".into(), |v| v.to_string());
    format!("{} {} {nueva}", u8::from(m.buscar_sola), m.ultima)
}

/// Tras un intento: `texto` es lo bajado, o `None` si no llegó; `a_mano`, si
/// la persona lo pidió. Devuelve la memoria nueva, [`CORTE`] y el aviso, vacío
/// si no hay nada que cambiar.
pub fn buscado(memoria: &str, texto: Option<&[u8]>, ahora: u64, a_mano: bool) -> String {
    match claves() {
        Some(claves) => buscado_con(memoria, texto, ahora, a_mano, &claves, Version::ESTA),
        None => format!("{memoria}{CORTE}sin_red"),
    }
}

fn buscado_con(
    memoria: &str,
    texto: Option<&[u8]>,
    ahora: u64,
    a_mano: bool,
    claves: &[[u8; 32]; 2],
    instalada: Version,
) -> String {
    let mut m = Memoria::de_texto(memoria);
    m.intento = ahora;
    let aviso = match texto {
        Some(texto) => match decidir(&mut m, leer(texto, claves), instalada) {
            // Sin que nadie buscara, una respuesta mala no quita lo que había.
            Aviso::NoValida if !a_mano => String::new(),
            aviso => {
                m.ultima = ahora;
                escrito(&aviso)
            }
        },
        None => "sin_red".into(),
    };
    format!("{}{CORTE}{aviso}", m.a_texto())
}

/// Al abrir: el aviso del archivo guardado de antes, vuelto a comprobar. Sin
/// él no se anuncia nada. Devuelve la memoria, [`CORTE`] y el aviso.
pub fn recordado(memoria: &str, texto: &[u8]) -> String {
    match claves() {
        Some(claves) => recordado_con(memoria, texto, &claves, Version::ESTA),
        None => format!("{memoria}{CORTE}"),
    }
}

fn recordado_con(memoria: &str, texto: &[u8], claves: &[[u8; 32]; 2], instalada: Version) -> String {
    let mut m = Memoria::de_texto(memoria);
    let aviso = recordar(&mut m, texto, claves, instalada).map_or_else(String::new, |a| escrito(&a));
    format!("{}{CORTE}{aviso}", m.a_texto())
}

/// Una palabra; con «hay», además: versión, si está omitida, lo que ocupa la
/// app y las notas, una por línea con su idioma delante.
fn escrito(aviso: &Aviso) -> String {
    match aviso {
        Aviso::AlDia => "al_dia".into(),
        Aviso::VerPagina => "pagina".into(),
        Aviso::NoValida => "no_valida".into(),
        Aviso::Hay { novedad, omitida } => {
            let ocupa = novedad.archivos.iter().find(|a| a.nombre == APK).map_or(0, |a| a.tamano);
            let mut texto = format!("hay\n{}\n{}\n{ocupa}", novedad.version, u8::from(*omitida));
            let es = novedad.notas_es.iter().map(|n| ("es", n));
            for (idioma, nota) in es.chain(novedad.notas_en.iter().map(|n| ("en", n))) {
                texto.push_str(&format!("\n{idioma} {nota}"));
            }
            texto
        }
    }
}

/// De dónde se baja la app de `version`; vacío si no es una versión.
pub fn direccion_apk(version: &str) -> String {
    version.parse::<Version>().map_or_else(|_| String::new(), |v| direccion_de(v, APK))
}

/// Si el archivo de `ruta` es exactamente la app que anuncia `texto`, firmado,
/// y es más nueva que esta: lo único que se deja instalar.
pub fn comprobar_apk(ruta: &Path, texto: &[u8]) -> bool {
    claves().is_some_and(|claves| comprobar_apk_con(ruta, texto, &claves, Version::ESTA))
}

fn comprobar_apk_con(ruta: &Path, texto: &[u8], claves: &[[u8; 32]; 2], instalada: Version) -> bool {
    let Ok(novedad) = leer(texto, claves) else { return false };
    let Some(anunciada) = novedad.archivos.iter().find(|a| a.nombre == APK) else { return false };
    // El tamaño antes que nada: no se lee a memoria lo que no puede ser.
    novedad.version > instalada
        && std::fs::metadata(ruta).is_ok_and(|m| m.len() == anunciada.tamano)
        && std::fs::read(ruta).is_ok_and(|datos| coincide(anunciada, &datos))
}

pub fn omitir(memoria: &str) -> String {
    let mut m = Memoria::de_texto(memoria);
    m.omitir();
    m.a_texto()
}

pub fn automatica(memoria: &str, sola: bool) -> String {
    Memoria { buscar_sola: sola, ..Memoria::de_texto(memoria) }.a_texto()
}

#[cfg(test)]
mod pruebas {
    use ring::digest::{SHA256, digest};
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    use super::*;

    const AHORA: u64 = 1_800_000_000;
    const INSTALADA: Version = Version { mayor: 0, menor: 4, parche: 1 };

    /// Un `version.txt` firmado con una clave de usar y tirar, y las claves que
    /// lo creen.
    fn anunciado(version: &str) -> (Vec<u8>, [[u8; 32]; 2]) {
        anunciado_con(version, 7_900_000, &"ab".repeat(32))
    }

    fn anunciado_con(version: &str, ocupa: usize, huella: &str) -> (Vec<u8>, [[u8; 32]; 2]) {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let par = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let cuerpo = format!(
            "rustwaves-version 1\nversion {version}\nfecha 2027-01-20\nandroid 6\nnota es Menos cortes.\n\
             nota en Fewer drop-outs.\narchivo rustwaves.apk {ocupa} {huella}\n"
        );
        let firma = par.sign(format!("RustWaves version.txt\n{cuerpo}").as_bytes());
        let hex: String = firma.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        let clave = par.public_key().as_ref().try_into().unwrap();
        (format!("rustwaves-firma 1 1 {hex}\n{cuerpo}").into_bytes(), [clave, [1; 32]])
    }

    fn partes(salida: &str) -> (Memoria, &str) {
        let (memoria, aviso) = salida.split_once(CORTE).unwrap();
        (Memoria::de_texto(memoria), aviso)
    }

    #[test]
    fn lo_bajado_y_firmado_se_ofrece_y_se_recuerda() {
        let (texto, claves) = anunciado("0.5.0");
        let salida = buscado_con("", Some(&texto), AHORA, false, &claves, INSTALADA);
        let (memoria, aviso) = partes(&salida);
        assert_eq!((memoria.intento, memoria.ultima), (AHORA, AHORA));
        assert_eq!(aviso, "hay\n0.5.0\n0\n7900000\nes Menos cortes.\nen Fewer drop-outs.");
        let guardada = memoria.a_texto();
        let visto = |memoria: &str, claves: &[[u8; 32]; 2], instalada| {
            partes(&recordado_con(memoria, &texto, claves, instalada)).1.to_string()
        };
        assert_eq!(visto(&guardada, &claves, INSTALADA), aviso);
        // Omitida sigue ofreciéndose en la vista, marcada.
        assert!(visto(&omitir(&guardada), &claves, INSTALADA).starts_with("hay\n0.5.0\n1\n"));
        // Con otras claves no se cree, y ya instalada no ofrece nada.
        assert_eq!(visto(&guardada, &[[1; 32], [2; 32]], INSTALADA), "");
        assert_eq!(visto(&guardada, &claves, "0.5.0".parse().unwrap()), "");
    }

    #[test]
    fn solo_se_instala_exactamente_la_app_anunciada_y_mas_nueva() {
        let apk = b"la app nueva";
        let huella: String = digest(&SHA256, apk).as_ref().iter().map(|b| format!("{b:02x}")).collect();
        let (texto, claves) = anunciado_con("0.5.0", apk.len(), &huella);
        let ruta = std::env::temp_dir().join(format!("rustwaves-apk-{}", std::process::id()));
        let comprobar = |contenido: &[u8], claves: &[[u8; 32]; 2], instalada| {
            std::fs::write(&ruta, contenido).unwrap();
            comprobar_apk_con(&ruta, &texto, claves, instalada)
        };
        assert!(comprobar(apk, &claves, INSTALADA));
        assert!(!comprobar(b"la app nuevo", &claves, INSTALADA));
        assert!(!comprobar(&apk[..5], &claves, INSTALADA));
        assert!(!comprobar(b"la app nueva y algo mas", &claves, INSTALADA));
        assert!(!comprobar(apk, &[[1; 32], [2; 32]], INSTALADA));
        assert!(!comprobar(apk, &claves, "0.5.0".parse().unwrap()));
        std::fs::remove_file(&ruta).unwrap();
        assert!(!comprobar_apk_con(&ruta, &texto, &claves, INSTALADA));
    }

    #[test]
    fn la_direccion_de_la_app_sale_de_la_version() {
        assert!(direccion_apk("0.5.0").ends_with("/rustwaves.apk"));
        assert!(direccion_apk("0.5.0").starts_with("https://"));
        assert_eq!(direccion_apk("../0.5.0"), "");
    }

    #[test]
    fn sin_red_cuenta_el_intento_pero_no_la_busqueda() {
        let salida = buscado_con("ultima 5\n", None, AHORA, true, &[[1; 32], [2; 32]], INSTALADA);
        let (memoria, aviso) = partes(&salida);
        assert_eq!((memoria.intento, memoria.ultima, aviso), (AHORA, 5, "sin_red"));
    }

    #[test]
    fn lo_que_no_es_nuestro_no_se_cree() {
        let pagina = b"<html>Acepta las condiciones de la red</html>";
        let salida = buscado_con("", Some(pagina), AHORA, true, &[[1; 32], [2; 32]], INSTALADA);
        assert_eq!(partes(&salida).1, "no_valida");
    }

    #[test]
    fn lo_recordado_sin_su_archivo_firmado_se_olvida() {
        let (texto, claves) = anunciado("0.5.0");
        let salida = recordado_con("vista 200.0.0\n", &texto, &claves, INSTALADA);
        let (memoria, aviso) = partes(&salida);
        assert_eq!((memoria.nueva(INSTALADA), aviso), (None, ""));
        let salida = recordado_con("vista 0.5.0\n", b"", &claves, INSTALADA);
        assert_eq!(partes(&salida).0.nueva(INSTALADA), None);
    }

    #[test]
    fn una_respuesta_mala_sin_haber_buscado_no_dice_nada() {
        let salida = buscado_con("ultima 5\n", Some(b"<html>"), AHORA, false, &[[1; 32]; 2], INSTALADA);
        let (memoria, aviso) = partes(&salida);
        assert_eq!((memoria.intento, memoria.ultima, aviso), (AHORA, 5, ""));
    }

    #[test]
    fn el_resumen_y_el_interruptor() {
        let apagada = automatica("ultima 9\nvista 99.0.0\n", false);
        assert_eq!(resumen(&apagada), "0 9 99.0.0");
        assert_eq!(resumen(&omitir(&apagada)), "0 9 -");
        assert_eq!(resumen(""), "1 0 -");
        assert!(toca("", AHORA));
        assert!(!toca(&apagada, AHORA));
    }
}
