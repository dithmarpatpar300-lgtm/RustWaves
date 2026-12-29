//! Leer un enlace sin adivinar: lo que no encaja en la regla se queda en texto.
//!
//! Los navegadores perdonan mucho y cada uno a su modo. Aquí no: solo es un
//! enlace lo que todos leerían igual, y se abre exactamente lo que se enseñó.

use std::fmt;
use std::net::Ipv4Addr;

use crate::nombre::invisible;

/// Lo más que se lee de un `.url`; los de verdad no llegan a 1 KB.
const MAX_URL: usize = 64 * 1024;

/// Lo que dice un texto recibido.
#[derive(Clone, PartialEq, Eq)]
pub enum Dicho {
    Enlace(Direccion),
    /// Un enlace con letras que no son las de siempre: podría hacerse pasar por
    /// otro sitio. Sin «Abrir».
    Raro(Direccion),
    /// Lo demás, tal como se enseña y se copia.
    Texto(String),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Direccion {
    dominio: String,
    entera: String,
}

impl Direccion {
    /// Con su puerto, si lo trae. Se enseña entero: cortarlo engaña.
    pub fn dominio(&self) -> &str {
        &self.dominio
    }

    /// Lo que se abre.
    pub fn entera(&self) -> &str {
        &self.entera
    }
}

// A mano: lo recibido no va a registros ni a errores.
impl fmt::Debug for Dicho {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Dicho::Enlace(_) => "Enlace",
            Dicho::Raro(_) => "Raro",
            Dicho::Texto(_) => "Texto",
        })
    }
}

impl fmt::Debug for Direccion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Direccion")
    }
}

/// Un enlace si todo el texto lo es; si no, el texto sin lo que engaña. No se
/// buscan enlaces dentro de un texto.
pub fn leer_texto(texto: &str) -> Dicho {
    enlace(texto.trim()).unwrap_or_else(|| Dicho::Texto(texto.chars().filter(|c| !engana(*c)).collect()))
}

/// Lo que un texto pierde: controles y marcas de dirección. Lo invisible que une
/// emojis se queda.
fn engana(c: char) -> bool {
    c.is_control() && !matches!(c, '\n' | '\t')
        || matches!(c, '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn enlace(texto: &str) -> Option<Dicho> {
    // Los navegadores leen «\» como «/» y se saltan los tabuladores.
    if texto.contains(|c: char| c.is_whitespace() || invisible(c) || matches!(c, '\\' | '"' | '<' | '>' | '`')) {
        return None;
    }
    let (esquema, resto) = ["https://", "http://"].into_iter().find_map(|e| {
        let (esquema, resto) = texto.split_at_checked(e.len())?;
        esquema.eq_ignore_ascii_case(e).then_some((e, resto))
    })?;
    let (servidor, resto) = resto.split_at(resto.find(['/', '?', '#']).unwrap_or(resto.len()));
    // Lo de antes de una «@» no es el sitio al que va.
    if servidor.is_empty() || servidor.contains(['@', '%', '[']) {
        return None;
    }
    let dominio = servidor.to_ascii_lowercase();
    let nombre = match dominio.split_once(':') {
        Some((nombre, puerto)) => es_puerto(puerto).then_some(nombre)?,
        None => &dominio,
    };
    let raro = !nombre.is_ascii() || nombre.split('.').any(|t| t.starts_with("xn--"));
    if !raro && !es_servidor(nombre) {
        return None;
    }
    let direccion = Direccion { entera: format!("{esquema}{dominio}{resto}"), dominio };
    Some(if raro { Dicho::Raro(direccion) } else { Dicho::Enlace(direccion) })
}

/// De 1 a 65535, sin signo ni ceros delante.
fn es_puerto(texto: &str) -> bool {
    texto.starts_with(|c: char| matches!(c, '1'..='9')) && texto.parse::<u16>().is_ok()
}

/// Un dominio de dos trozos o más, o una IPv4 escrita como siempre.
fn es_servidor(nombre: &str) -> bool {
    let trozo = |t: &str| {
        (1..=63).contains(&t.len())
            && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !t.starts_with('-')
            && !t.ends_with('-')
    };
    // Ningún dominio acaba en un trozo que empiece por una cifra: con «1.2.3.0x7f»
    // los navegadores van a un número.
    let es_numero = nombre.rsplit('.').next().is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()));
    match es_numero {
        true => nombre.parse::<Ipv4Addr>().is_ok(),
        false => nombre.len() <= 253 && nombre.contains('.') && nombre.split('.').all(trozo),
    }
}

/// La dirección que guarda un `.url`, tal cual: quien la use la pasa por
/// [`leer_texto`].
pub fn de_url(contenido: &[u8]) -> Option<String> {
    if contenido.len() > MAX_URL {
        return None;
    }
    // Sin saber la página de códigos, cada byte es su letra latina.
    let texto = match std::str::from_utf8(contenido) {
        Ok(texto) => texto.to_string(),
        Err(_) => contenido.iter().map(|b| char::from(*b)).collect(),
    };
    let lineas = texto.trim_start_matches('\u{FEFF}').lines().map(str::trim);
    lineas
        .skip_while(|l| !l.eq_ignore_ascii_case("[InternetShortcut]"))
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.split_once('=').filter(|(clave, _)| clave.trim_end().eq_ignore_ascii_case("URL")))
        .map(|(_, url)| url.trim_start().to_string())
        .filter(|url| !url.is_empty())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Qué es, su dominio y lo que se abriría; de un texto, lo que se enseña.
    fn leido(texto: &str) -> (&'static str, String, String) {
        match leer_texto(texto) {
            Dicho::Enlace(d) => ("enlace", d.dominio().into(), d.entera().into()),
            Dicho::Raro(d) => ("raro", d.dominio().into(), d.entera().into()),
            Dicho::Texto(t) => ("texto", String::new(), t),
        }
    }

    /// Los casos 29 a 37 y 40 del estudio de seguridad, §10.
    #[test]
    fn un_enlace_se_abre_como_se_enseno() {
        for (entra, que, dominio, entera) in [
            ("https://www.youtube.com/watch?v=a1B2", "enlace", "www.youtube.com", "https://www.youtube.com/watch?v=a1B2"),
            ("HTTPS://Ejemplo.COM/Ruta", "enlace", "ejemplo.com", "https://ejemplo.com/Ruta"),
            ("http://192.168.1.20:8080/", "enlace", "192.168.1.20:8080", "http://192.168.1.20:8080/"),
            ("https://ejemplo.pe?x=1#y", "enlace", "ejemplo.pe", "https://ejemplo.pe?x=1#y"),
            ("https://google.com.cuenta.malo.pe/", "enlace", "google.com.cuenta.malo.pe", "https://google.com.cuenta.malo.pe/"),
            ("https://g\u{43E}ogle.com/cuenta", "raro", "g\u{43E}ogle.com", "https://g\u{43E}ogle.com/cuenta"),
            ("https://xn--ggle-55da.com/", "raro", "xn--ggle-55da.com", "https://xn--ggle-55da.com/"),
            ("https://ñandú.cl/", "raro", "ñandú.cl", "https://ñandú.cl/"),
            ("https://ejemplo.pe/año", "enlace", "ejemplo.pe", "https://ejemplo.pe/año"),
            ("https://malo.pe/#@google.com", "enlace", "malo.pe", "https://malo.pe/#@google.com"),
            // Fuera de la tabla.
            ("  https://a.pe\n", "enlace", "a.pe", "https://a.pe"),
            ("https://a.XN--GGLE-55DA.com", "raro", "a.xn--ggle-55da.com", "https://a.xn--ggle-55da.com"),
            ("https://google\u{3002}com/", "raro", "google\u{3002}com", "https://google\u{3002}com/"),
        ] {
            assert_eq!(leido(entra), (que, dominio.to_string(), entera.to_string()), "{entra:?}");
        }
    }

    /// Los casos 38, 39 y 41 a 47.
    #[test]
    fn lo_que_no_encaja_se_queda_en_texto() {
        let (letras, trozos) = ("a".repeat(64), "abc.".repeat(63));
        let (largo, entero) = (format!("https://{letras}.pe/"), format!("https://{trozos}pe/"));
        for entra in [
            "https://google.com@malo.pe/",
            r"https://malo.pe\@google.com/",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://010.0.0.1/",
            "http://[::1]/",
            "http://nas/",
            "https:///a.pe",
            "https:a.pe",
            "https://a.pe:99999/",
            "https://a..pe/",
            "https://-a.pe/",
            "javascript:alert(1)",
            "file:///C:/x",
            "intent://x",
            "ms-settings:",
            r"\\srv\c",
            "https://a.pe/\" --malo",
            "https://a.pe/\nmas",
            "Mira https://a.pe",
            // Fuera de la tabla.
            "",
            "https://",
            "https://a.pe./",
            "https://a.pe:/",
            "https://a.pe:0/",
            "https://a.pe:080/",
            "https://a.pe:+80/",
            "https://a.pe:1:2/",
            "https://g%6fogle.com/",
            "https://a_b.pe/",
            "http://1.2.3.256/",
            "http://1.2.3/",
            // Los navegadores la leen como 1.2.3.127.
            "http://1.2.3.0x7f/",
            "https://a.pe/`x`",
            "ñhttps://a.pe",
            &largo,
            &entero,
        ] {
            assert_eq!(leido(entra), ("texto", String::new(), entra.to_string()), "{entra:?}");
        }
        assert_eq!(leido("https://a.pe/\u{202E}gpj"), ("texto", String::new(), "https://a.pe/gpj".into()), "caso 46");
        assert_eq!(leido("https://a.pe/\u{200B}").0, "texto");
    }

    #[test]
    fn un_texto_conserva_lo_que_se_ve_y_pierde_lo_que_engana() {
        let familia = "👨\u{200D}👩\u{200D}👧 ❤\u{FE0F}";
        assert_eq!(leido(&format!("  uno\r\n\tdos {familia}\n")).2, format!("  uno\n\tdos {familia}\n"));
        assert_eq!(leido("a\0b\u{1B}[31m\u{61C}\u{200E}\u{200F}\u{202A}\u{202E}\u{2066}\u{2069}\u{9F}c").2, "ab[31mc");
    }

    /// El caso 48: el tope de 1000 es de letras y lo pone quien envía
    /// (`archivos.rs`); aquí no se corta nada.
    #[test]
    fn mil_letras_con_tilde_siguen_siendo_mil() {
        for letras in [1000, 1001] {
            assert_eq!(leido(&"ñ".repeat(letras)).2.chars().count(), letras);
        }
    }

    #[test]
    fn nada_de_lo_recibido_sale_en_debug() {
        for (entra, sale) in [("https://secreto.pe", "Enlace"), ("https://ñecreto.pe", "Raro"), ("secreto", "Texto")] {
            assert_eq!(format!("{:?}", leer_texto(entra)), sale);
        }
        let Dicho::Enlace(d) = leer_texto("https://secreto.pe") else { panic!("era un enlace") };
        assert_eq!(format!("{d:?}"), "Direccion");
    }

    #[test]
    fn de_un_url_sale_su_direccion_sin_validar() {
        let de = |texto: &str| de_url(texto.as_bytes());
        assert_eq!(de("[InternetShortcut]\r\nURL=https://a.pe/?x=1\r\nIconIndex=0\r\n").as_deref(), Some("https://a.pe/?x=1"));
        assert_eq!(de("\u{FEFF}[internetshortcut]\n url = https://a.pe/ñ ").as_deref(), Some("https://a.pe/ñ"));
        let otra = "[DEFAULT]\nBASEURL=https://b.pe\nURL=https://c.pe\n[InternetShortcut]\nIDList=\nURL=file:///C:/x\nURL=https://a.pe";
        assert_eq!(de(otra).as_deref(), Some("file:///C:/x"), "la primera de su sección, valga o no");
        for nada in ["", "URL=https://a.pe", "[InternetShortcut]\nURL=\n", "[InternetShortcut]\n[Otra]\nURL=https://a.pe"] {
            assert_eq!(de(nada), None, "{nada:?}");
        }
        assert_eq!(de_url(b"[InternetShortcut]\nURL=https://a.pe/\xF1").as_deref(), Some("https://a.pe/ñ"), "ANSI");
        let mut lleno = b"[InternetShortcut]\nURL=https://a.pe\n".to_vec();
        lleno.resize(MAX_URL, b' ');
        assert!(de_url(&lleno).is_some());
        lleno.push(b' ');
        assert_eq!(de_url(&lleno), None, "más de 64 KB no es un .url");
    }
}
