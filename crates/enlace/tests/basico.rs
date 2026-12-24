use enlace::identidad::{Huella, Identidad};
use enlace::red::es_local;

#[test]
fn cada_identidad_tiene_huella_distinta() {
    assert!(Identidad::nueva().unwrap().huella() != Identidad::nueva().unwrap().huella());
}

#[test]
fn la_huella_va_y_vuelve_como_texto() {
    let h = Identidad::nueva().unwrap().huella();
    assert_eq!(h.to_string().len(), 64);
    assert!(h.to_string().parse::<Huella>().unwrap() == h);
    assert!("abc".parse::<Huella>().is_err());
    assert!("é".repeat(32).parse::<Huella>().is_err());
}

#[test]
fn solo_se_aceptan_direcciones_locales() {
    for ip in ["127.0.0.1", "192.168.1.5", "10.0.0.2", "172.16.0.1", "169.254.1.1", "::1", "fe80::1", "fd00::1", "::ffff:192.168.1.5"] {
        assert!(es_local(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["8.8.8.8", "172.32.0.1", "2001:4860:4860::8888", "0.0.0.0", "::ffff:8.8.8.8"] {
        assert!(!es_local(ip.parse().unwrap()), "{ip}");
    }
}
