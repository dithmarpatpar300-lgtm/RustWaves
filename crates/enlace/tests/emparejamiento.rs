use std::time::{Duration, Instant};

use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::{Codigo, Invitacion, Pendiente};
use enlace::protocolo::{MAX_SALUDO, Saludo, codificar, leer};

fn carpeta(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("rustwaves-prueba-{}-{nombre}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn el_codigo_sirve_una_sola_vez() {
    let t = Instant::now();
    let (mut p, c) = Pendiente::nueva(t).unwrap();
    assert!(p.canjear(&c, t));
    assert!(!p.canjear(&c, t));
}

#[test]
fn el_codigo_vence_a_los_dos_minutos() {
    let t = Instant::now();
    let (mut p, c) = Pendiente::nueva(t).unwrap();
    assert!(p.canjear(&c, t + Duration::from_secs(119)));
    let (mut p, c) = Pendiente::nueva(t).unwrap();
    assert!(!p.canjear(&c, t + Duration::from_secs(121)));
}

#[test]
fn un_codigo_equivocado_no_gasta_la_invitacion() {
    let t = Instant::now();
    let (mut p, c) = Pendiente::nueva(t).unwrap();
    assert!(!p.canjear(&Codigo([0; 16]), t));
    assert!(p.canjear(&c, t));
}

#[test]
fn la_invitacion_va_y_vuelve() {
    let i = Invitacion {
        direccion: "192.168.1.5:47800".parse().unwrap(),
        huella: Identidad::nueva().unwrap().huella(),
        codigo: Codigo([7; 16]),
    };
    let v = Invitacion::from_texto(&i.to_texto()).unwrap();
    assert!(v.direccion == i.direccion && v.huella == i.huella && v.codigo.0 == i.codigo.0);
}

#[test]
fn se_rechaza_una_invitacion_hacia_internet_o_mal_formada() {
    let h = Identidad::nueva().unwrap().huella();
    let c = "07".repeat(16);
    assert!(Invitacion::from_texto(&format!("rustwaves1|8.8.8.8:47800|{h}|{c}")).is_err());
    assert!(Invitacion::from_texto(&format!("rustwaves1|192.168.1.5:47800|{h}|{c}|extra")).is_err());
    assert!(Invitacion::from_texto(&format!("otra1|192.168.1.5:47800|{h}|{c}")).is_err());
    assert!(Invitacion::from_texto("").is_err());
}

#[test]
fn la_confianza_persiste() {
    let ruta = carpeta("persiste").join("confianza.txt");
    let h = Identidad::nueva().unwrap().huella();
    Confianza::cargar(&ruta).unwrap().recordar(h).unwrap();
    let mut c = Confianza::cargar(&ruta).unwrap();
    assert!(c.contiene(&h));
    c.olvidar(&h).unwrap();
    drop(c);
    assert!(!Confianza::cargar(&ruta).unwrap().contiene(&h));
    std::fs::remove_dir_all(ruta.parent().unwrap()).unwrap();
}

#[test]
fn sin_archivo_no_hay_nadie_y_uno_danado_da_error() {
    let ruta = carpeta("danado").join("confianza.txt");
    let h = Identidad::nueva().unwrap().huella();
    assert!(!Confianza::cargar(&ruta).unwrap().contiene(&h));
    std::fs::write(&ruta, "basura\n").unwrap();
    assert!(Confianza::cargar(&ruta).is_err());
    assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "basura\n");
    std::fs::remove_dir_all(ruta.parent().unwrap()).unwrap();
}

#[test]
fn ida_y_vuelta_de_los_dos_saludos() {
    let codigo = Codigo([9; 16]);
    let largo = "a".repeat(40);
    let nuevos = ["", "Galaxy S26 Ultra", &largo].map(|n| Saludo::Emparejar { codigo, nombre: Some(n.into()) });
    for s in [Saludo::Conocido, Saludo::Emparejar { codigo, nombre: None }].into_iter().chain(nuevos) {
        let bytes = codificar(&s);
        assert!(bytes.len() <= MAX_SALUDO);
        assert_eq!(codificar(&leer(&bytes).unwrap()), bytes);
    }
}

#[test]
fn se_rechaza_un_saludo_mal_formado() {
    let largo = [1u8; 19];
    let con_nombre = |nombre: &[u8]| [&[2, 1][..], &[9; 16], nombre].concat();
    let (pasado, roto) = (con_nombre(&[b'a'; 41]), con_nombre(&[0xff]));
    let malos: [&[u8]; 9] =
        [&[], &[2, 0], &[1, 9], &[1, 1, 0], &[1, 0, 0], &[2, 1, 9], &largo, &pasado, &roto];
    for m in malos {
        assert!(leer(m).is_err(), "{m:?}");
    }
}

/// Lo de antes de la 0.9.0 no cambia: una PC de entonces no entendería otra cosa.
#[test]
fn la_forma_de_antes_sigue_igual() {
    let codigo = Codigo([9; 16]);
    assert_eq!(codificar(&Saludo::Conocido), [1, 0]);
    let viejo = codificar(&Saludo::Emparejar { codigo, nombre: None });
    assert_eq!(viejo, [&[1, 1][..], &[9; 16]].concat());
}

#[test]
fn el_nombre_llega_limpio() {
    for (dicho, queda) in [("  Galaxy    S26\n", "Galaxy S26"), ("\u{202E}1284 ebircsE", "1284 ebircsE"), ("\u{200B}", "")] {
        let bytes = codificar(&Saludo::Emparejar { codigo: Codigo([9; 16]), nombre: Some(dicho.into()) });
        let Ok(Saludo::Emparejar { nombre: Some(leido), .. }) = leer(&bytes) else { panic!("{dicho:?}") };
        assert_eq!(leido, queda);
    }
}
