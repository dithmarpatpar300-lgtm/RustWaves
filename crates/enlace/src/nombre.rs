//! El nombre de un archivo que viene de otro equipo, limpio antes de enseñarlo o escribirlo.
//!
//! El nombre limpio es el que se enseña, el que dice el tipo ([`crate::tipo`])
//! y el que se escribe: siempre el mismo.

/// Bytes de un nombre, como mucho. Con lo que añaden Android y « (99)» quedan
/// menos de los 255 que admiten casi todos los discos.
pub const MAX_NOMBRE_ARCHIVO: usize = 200;
/// Con menos no caben un final y su número: quien tenga menos sitio no guarda.
const TOPE_MINIMO: usize = 40;

/// Lo que no se ve, o da la vuelta al texto: sirve para disfrazar un nombre.
/// Los controles también, con el tabulador y el salto de línea.
pub fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
}

/// `texto` sin lo invisible, sin espacios delante y con uno solo donde había
/// varios: así nada queda empujado fuera de la vista.
pub(crate) fn a_la_vista(texto: &str) -> String {
    let mut sale = String::new();
    for c in texto.chars().filter(|c| !invisible(*c)) {
        if !c.is_whitespace() {
            sale.push(c);
        } else if !sale.is_empty() && !sale.ends_with(' ') {
            sale.push(' ');
        }
    }
    sale
}

/// El nombre que se enseña y se escribe: sin carpetas, sin disfraces y admitido
/// en los tres sistemas. Nunca queda vacío. `tope` va en bytes.
pub fn limpio(nombre: &str, tope: usize) -> String {
    let ultimo = nombre.rsplit(['/', '\\']).next().unwrap_or_default();
    // Los dos puntos, en Windows, escriben en un flujo que no se ve.
    let visible = a_la_vista(ultimo).replace(['<', '>', ':', '"', '|', '?', '*'], "_");
    let sale = visible.trim_end_matches([' ', '.']);
    if sale.is_empty() {
        return "Archivo".to_string();
    }
    // Un punto delante lo esconde en Linux y Android.
    let delante = if sale.starts_with('.') || es_aparato(sale) { "_" } else { "" };
    armar(&format!("{delante}{sale}"), "", tope)
}

/// Los nombres que Windows toma por un aparato, lleven el final que lleven.
fn es_aparato(nombre: &str) -> bool {
    let base = nombre.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let puerto = base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT"));
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || puerto.is_some_and(|n| matches!(n, "¹" | "²" | "³") || matches!(n.as_bytes(), [b'0'..=b'9']))
}

/// Lo que va tras el último punto, sin él: de 1 a 20 letras corrientes. Con
/// otras, un «.ехе» en cirílico pasaría por lo que no es.
pub fn final_de(nombre: &str) -> Option<&str> {
    let (base, tras) = nombre.rsplit_once('.')?;
    let corriente = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    (!base.is_empty() && (1..=20).contains(&tras.len()) && tras.bytes().all(corriente)).then_some(tras)
}

/// «Playa (2).jpg»: el que se prueba cuando el nombre, ya limpio, está cogido.
pub fn con_numero(nombre: &str, n: u32, tope: usize) -> String {
    armar(nombre, &format!(" ({n})"), tope)
}

/// Pone `numero` antes del final. Si no cabe, se corta lo de delante por letras
/// enteras: perder el final cambiaría el tipo.
fn armar(nombre: &str, numero: &str, tope: usize) -> String {
    let punto = final_de(nombre).map_or(nombre.len(), |f| nombre.len() - f.len() - 1);
    let (base, tras) = nombre.split_at(punto);
    let sitio = tope.max(TOPE_MINIMO).saturating_sub(numero.len() + tras.len());
    if numero.is_empty() && base.len() <= sitio {
        return nombre.to_string();
    }
    let base = base[..base.floor_char_boundary(sitio)].trim_end_matches([' ', '.']);
    format!("{base}{numero}{tras}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn queda(entra: &str) -> String {
        limpio(entra, MAX_NOMBRE_ARCHIVO)
    }

    /// Los casos 1 a 27 del estudio de seguridad, §10; su tipo se mira en
    /// `tipo.rs`.
    const CASOS: &[(&str, &str)] = &[
        ("Playa.jpg", "Playa.jpg"),
        ("foto.jpg.exe", "foto.jpg.exe"),
        ("fotogpj\u{202E}.exe", "fotogpj.exe"),
        ("foto.e\u{200B}xe", "foto.exe"),
        (r"..\..\Startup\x.exe", "x.exe"),
        ("../../.bashrc", "_.bashrc"),
        ("C:malo.bat", "C_malo.bat"),
        ("nota.txt:malo.exe", "nota.txt_malo.exe"),
        ("malo.exe::$DATA", "malo.exe__$DATA"),
        ("malo.exe. . ", "malo.exe"),
        ("NUL.txt", "_NUL.txt"),
        ("com¹.pdf", "_com¹.pdf"),
        ("AUX .txt", "_AUX .txt"),
        ("Consejos.pdf", "Consejos.pdf"),
        (".nomedia", "_.nomedia"),
        ("desktop.ini.", "desktop.ini"),
        ("Informe.LNK", "Informe.LNK"),
        ("tema.theme", "tema.theme"),
        ("foto.ехе", "foto.ехе"),
        ("pago\u{2024}exe", "pago\u{2024}exe"),
        ("LEEME", "LEEME"),
        ("", "Archivo"),
        ("..", "Archivo"),
        ("///", "Archivo"),
        ("\u{200B}", "Archivo"),
        ("a\0b.txt", "ab.txt"),
        ("juego.apk", "juego.apk"),
        ("Cuentas.xlsm", "Cuentas.xlsm"),
        ("Trabajo.tar.gz", "Trabajo.tar.gz"),
        // Fuera de la tabla.
        ("a<b>c|d?e*f\"g.txt", "a_b_c_d_e_f_g.txt"),
        ("CONIN$", "_CONIN$"),
        ("lpt0.a.b", "_lpt0.a.b"),
        ("a\u{3000}\u{A0}b.txt", "a b.txt"),
        ("  \u{FEFF} .. a.txt", "_.. a.txt"),
    ];

    #[test]
    fn cada_nombre_queda_como_dice_la_tabla() {
        for (entra, sale) in CASOS {
            assert_eq!(queda(entra), *sale, "{entra:?}");
        }
        let largo = format!("foto.jpg{}.exe", " ".repeat(100));
        assert_eq!(queda(&largo), "foto.jpg .exe", "caso 3: el final no se puede empujar fuera de la vista");
    }

    #[test]
    fn un_nombre_largo_pierde_letras_enteras_y_nunca_el_final() {
        let largo = queda(&format!("{}.pdf", "ñ".repeat(300)));
        assert_eq!(largo, format!("{}.pdf", "ñ".repeat(98)));
        assert_eq!(largo.len(), MAX_NOMBRE_ARCHIVO);
        let corto = |nombre: String| limpio(&nombre, 40);
        assert_eq!(corto(format!("{} b.pdf", "a".repeat(35))), format!("{}.pdf", "a".repeat(35)), "sin espacio colgando");
        assert_eq!(corto(format!("{}. bcd efg", "a".repeat(38))), "a".repeat(38), "sin final, igual");
    }

    #[test]
    fn el_final_es_lo_que_va_tras_el_ultimo_punto() {
        for (nombre, sale) in [
            ("Playa.jpg", Some("jpg")),
            ("Trabajo.tar.GZ", Some("GZ")),
            ("a.settingcontent-ms", Some("settingcontent-ms")),
            ("a.12345678901234567890", Some("12345678901234567890")),
            ("a.123456789012345678901", None),
            (".exe", None),
            ("LEEME", None),
            ("a.", None),
            ("a.e xe", None),
            ("foto.ехе", None),
            ("Informe.LN\u{212A}", None),
        ] {
            assert_eq!(final_de(nombre), sale, "{nombre:?}");
        }
    }

    /// El caso 28.
    #[test]
    fn un_repetido_lleva_su_numero_antes_del_final() {
        let con = |nombre: &str, n| con_numero(nombre, n, MAX_NOMBRE_ARCHIVO);
        assert_eq!(con("Playa.jpg", 2), "Playa (2).jpg");
        assert_eq!(con("Trabajo.tar.gz", 3), "Trabajo.tar (3).gz");
        assert_eq!(con("LEEME", 99), "LEEME (99)");
        assert_eq!(con("foto.jpg .exe", 2), "foto.jpg (2).exe");
        let lleno = con(&format!("{}.pdf", "ñ".repeat(98)), 99);
        assert_eq!(lleno, format!("{} (99).pdf", "ñ".repeat(95)));
    }

    /// Trozos traicioneros en todos los órdenes, con varios topes.
    #[test]
    fn nada_se_escapa_en_ninguna_combinacion() {
        let largo = "ñ".repeat(120);
        let trozos = [
            "", ".", " ", "CON", "aux", "/", r"\", ":", "\u{202E}", "\n", "ñ", "😀", ".exe", ".LNK", "$DATA", "\u{2003}", "-", &largo,
        ];
        for a in trozos {
            for b in trozos {
                for c in trozos {
                    for tope in [0, 40, 41, MAX_NOMBRE_ARCHIVO] {
                        comprobar(&[a, b, c].concat(), tope);
                    }
                }
            }
        }
    }

    fn comprobar(entra: &str, tope: usize) {
        let sale = limpio(entra, tope);
        assert_eq!(limpio(&sale, tope), sale, "dos veces da lo mismo: {entra:?}");
        assert!(!sale.is_empty() && sale.len() <= tope.max(TOPE_MINIMO), "{entra:?}");
        assert!(!sale.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*']) && !sale.contains(invisible), "{entra:?}");
        assert!(!sale.contains(char::is_control), "{entra:?}");
        assert!(!sale.starts_with([' ', '.']) && !sale.ends_with([' ', '.']), "{entra:?}");
        let otro = con_numero(&sale, 99, tope);
        assert_eq!(final_de(&otro), final_de(&sale), "el número no cambia el tipo: {entra:?}");
        assert!(otro.len() <= tope.max(TOPE_MINIMO) && limpio(&otro, tope) == otro, "{entra:?}");
    }

    #[test]
    fn lo_que_no_se_ve_tiene_una_sola_lista() {
        for c in "\0\t\n\u{7F}\u{85}\u{AD}\u{34F}\u{61C}\u{3164}\u{FE0F}\u{FEFF}\u{202E}\u{2066}\u{E0041}\u{1D173}".chars() {
            assert!(invisible(c), "{c:?}");
        }
        assert!(!" añ😀中.-_\u{301}".chars().any(invisible));
    }
}
