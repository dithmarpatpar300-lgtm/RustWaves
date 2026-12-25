//! El archivo firmado que anuncia una versión: solo se cree lo que firmó una de
//! las dos claves, byte a byte, y lo que cabe en sus topes.

use novedad::{Fallo, Oferta, Version, coincide, leer, ofrece};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

const CUERPO: &str = "rustwaves-version 1
version 0.4.2
fecha 2027-01-20
android 6
nota es La conexión aguanta más.
nota en The link holds up better.
archivo setup-rustwaves.exe 3 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
archivo rustwaves.apk 10 0000000000000000000000000000000000000000000000000000000000000000
una línea que aún no existe
";

struct Clave(Ed25519KeyPair);

impl Clave {
    fn nueva() -> Clave {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Clave(Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap())
    }

    fn publica(&self) -> [u8; 32] {
        self.0.public_key().as_ref().try_into().unwrap()
    }

    fn firmar(&self, numero: u8, cuerpo: &str) -> Vec<u8> {
        let firma = self.0.sign(format!("RustWaves version.txt\n{cuerpo}").as_bytes());
        let hex: String = firma.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        format!("rustwaves-firma 1 {numero} {hex}\n{cuerpo}").into_bytes()
    }
}

fn claves() -> (Clave, Clave, [[u8; 32]; 2]) {
    let (una, otra) = (Clave::nueva(), Clave::nueva());
    let publicas = [una.publica(), otra.publica()];
    (una, otra, publicas)
}

#[test]
fn se_lee_lo_que_firma_cualquiera_de_las_dos() {
    let (una, otra, publicas) = claves();
    for texto in [una.firmar(1, CUERPO), otra.firmar(2, CUERPO)] {
        let n = leer(&texto, &publicas).unwrap();
        assert_eq!(n.version, "0.4.2".parse::<Version>().unwrap());
        assert_eq!((n.fecha.as_str(), n.android), ("2027-01-20", 6));
        assert_eq!(n.notas_es, ["La conexión aguanta más."]);
        assert_eq!(n.notas_en, ["The link holds up better."]);
        let nombres: Vec<_> = n.archivos.iter().map(|a| (a.nombre.as_str(), a.tamano)).collect();
        assert_eq!(nombres, [("setup-rustwaves.exe", 3), ("rustwaves.apk", 10)]);
        assert!(coincide(&n.archivos[0], b"abc"));
        assert!(!coincide(&n.archivos[0], b"abd"));
        assert!(!coincide(&n.archivos[0], b"abcd"));
    }
}

#[test]
fn sin_la_firma_justa_no_se_cree_nada() {
    let (una, _, publicas) = claves();
    let bueno = una.firmar(1, CUERPO);
    let cambiado = String::from_utf8(bueno.clone()).unwrap().replace("version 0.4.2", "version 0.4.3");
    assert_eq!(leer(cambiado.as_bytes(), &publicas), Err(Fallo::Firma));
    // Firmó una clave, pero dice ser la otra; o firmó una ajena.
    assert_eq!(leer(&una.firmar(2, CUERPO), &publicas), Err(Fallo::Firma));
    assert_eq!(leer(&Clave::nueva().firmar(1, CUERPO), &publicas), Err(Fallo::Firma));
    assert_eq!(leer(&una.firmar(3, CUERPO), &publicas), Err(Fallo::Firma));
    // Cortado a medias.
    assert_eq!(leer(&bueno[..bueno.len() - 9], &publicas), Err(Fallo::Firma));
    for malo in [&b""[..], b"rustwaves-firma 1 1 00\n", b"otra cosa\n"] {
        assert_eq!(leer(malo, &publicas), Err(Fallo::Formato), "{malo:?}");
    }
}

#[test]
fn lo_bien_firmado_pero_mal_hecho_tambien_se_rechaza() {
    let (una, _, publicas) = claves();
    let con = |quitar: &str, poner: &str| leer(&una.firmar(1, &CUERPO.replace(quitar, poner)), &publicas);
    let huella = "0".repeat(64);
    let sobra = |linea: String| leer(&una.firmar(1, &format!("{CUERPO}{linea}\n")), &publicas);
    // Con fin de línea de Windows.
    assert_eq!(leer(&una.firmar(1, &CUERPO.replace('\n', "\r\n")), &publicas), Err(Fallo::Formato));
    assert_eq!(con("rustwaves-version 1", "rustwaves-version 2"), Err(Fallo::FormatoNuevo));
    for (quitar, poner) in [
        ("rustwaves-version 1", "rustwaves-version x"),
        ("version 0.4.2\n", ""),
        ("version 0.4.2", "version 0.4"),
        ("fecha 2027-01-20\n", ""),
        ("fecha 2027-01-20", "fecha 20-01-2027"),
        ("android 6", "android seis"),
    ] {
        assert_eq!(con(quitar, poner), Err(Fallo::Formato), "{poner:?}");
    }
    for linea in [
        // Dos con el mismo nombre no dejan saber cuál es, tampoco en mayúsculas.
        format!("archivo setup-rustwaves.exe 1 {huella}"),
        format!("archivo Setup-RustWaves.EXE 1 {huella}"),
        "version 0.4.3".into(),
        "nota es con\u{7}campana".into(),
    ] {
        assert_eq!(sobra(linea.clone()), Err(Fallo::Formato), "{linea:?}");
    }
    let enorme = format!("{CUERPO}{}\n", "x".repeat(8_192));
    assert_eq!(leer(&una.firmar(1, &enorme), &publicas), Err(Fallo::Grande));
}

/// Lo que este programa no entiende de un archivo posterior se deja pasar: si
/// no, una copia instalada dejaría de enterarse de que hay versiones nuevas.
#[test]
fn lo_que_no_se_entiende_se_salta_sin_tirar_el_resto() {
    let (una, _, publicas) = claves();
    let huella = "0".repeat(64);
    let leido = |linea: String| leer(&una.firmar(1, &format!("{CUERPO}{linea}\n")), &publicas).unwrap();
    let nombres = |linea: String| leido(linea).archivos.into_iter().map(|a| a.nombre).collect::<Vec<_>>();
    let de_siempre = ["setup-rustwaves.exe", "rustwaves.apk"];
    // Nombres que Windows o una orden tratarían distinto, y medidas imposibles.
    for nombre in ["..\\x.exe", "../x.exe", "a/b", ".oculto", "-o", "x.exe.", "CON", "nul.exe", "Com1.zip", "lpt9"] {
        assert_eq!(nombres(format!("archivo {nombre} 1 {huella}")), de_siempre, "{nombre:?}");
    }
    for linea in [
        format!("archivo nuevo.zip 0 {huella}"),
        format!("archivo nuevo.zip 67108865 {huella}"),
        format!("archivo nuevo.zip 1 {}", "0".repeat(63)),
        "archivo suelto".into(),
    ] {
        assert_eq!(nombres(linea.clone()), de_siempre, "{linea:?}");
    }
    // Un dato de más al final de la línea no estorba.
    assert_eq!(nombres(format!("archivo nuevo.zip 1 {huella} linux")).last().unwrap(), "nuevo.zip");
    // Las notas de más o demasiado largas se quedan fuera.
    assert_eq!(leido(format!("nota es {}", "a".repeat(121))).notas_es.len(), 1);
    assert_eq!(leido(["nota es otra"; 9].join("\n")).notas_es.len(), 5);
    // Y las que engañarían al enseñarlas (texto invertido u oculto), solo ellas.
    assert_eq!(leido("nota es al\u{202e}reves\nnota es oculto\u{200b}".into()).notas_es.len(), 1);
    assert_eq!(nombres("otra\u{200c}linea de luego".into()), de_siempre);
    let sin: String = CUERPO.lines().filter(|l| !l.starts_with("archivo ")).map(|l| format!("{l}\n")).collect();
    assert!(leer(&una.firmar(1, &sin), &publicas).unwrap().archivos.is_empty());
}

/// Firmado con OpenSSL (lo que usa el guion) y una clave que se tiró: lo que
/// firma el guion lo acepta el programa.
#[test]
fn lo_que_firma_openssl_se_acepta() {
    let publica = hex32(OPENSSL_PUBLICA);
    let texto = format!("rustwaves-firma 1 1 {OPENSSL_FIRMA}\n{OPENSSL_CUERPO}");
    let n = leer(texto.as_bytes(), &[publica, publica]).unwrap();
    assert_eq!(n.version.to_string(), "9.8.7");
}

fn hex32(texto: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&texto[2 * i..2 * i + 2], 16).unwrap())
}

const OPENSSL_CUERPO: &str = "rustwaves-version 1
version 9.8.7
fecha 2026-12-24
android 1
archivo prueba.zip 3 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
";
const OPENSSL_PUBLICA: &str = "5e3f46bfa2869c0db78a194f287fc0648f53e64ceb9d2dbb060f550f551396c9";
const OPENSSL_FIRMA: &str = "7638e1da078dda58e3fded4230f99e0066b213c71127845f11f5bef7031aec72\
                             56ab0e0c192e82a694226cf24a5aa9ba68806d3712afed78b95a12798894ee06";

#[test]
fn solo_se_ofrece_una_mas_nueva_que_todo_lo_visto() {
    let v = |t: &str| t.parse::<Version>().unwrap();
    assert_eq!(ofrece(v("0.4.2"), v("0.4.1"), v("0.4.1")), Oferta::Actualizar);
    assert_eq!(ofrece(v("0.4.1"), v("0.4.1"), v("0.4.1")), Oferta::AlDia);
    assert_eq!(ofrece(v("0.4.0"), v("0.4.1"), v("0.4.1")), Oferta::Vieja);
    // Ya se vio una 0.5.0: que ahora digan 0.4.2 es volver atrás.
    assert_eq!(ofrece(v("0.4.2"), v("0.4.1"), v("0.5.0")), Oferta::Vieja);
}
