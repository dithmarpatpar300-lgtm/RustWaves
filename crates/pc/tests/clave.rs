use std::path::PathBuf;

struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let ruta = std::env::temp_dir().join(format!("rustwaves-clave-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        Carpeta(ruta)
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn la_segunda_vez_es_el_mismo_equipo() {
    let c = Carpeta::nueva("misma");
    let primera = pc::clave::cargar_o_crear(&c.0).unwrap().huella();
    assert_eq!(pc::clave::cargar_o_crear(&c.0).unwrap().huella(), primera);
}

/// Solo en Windows: en Linux la protege el permiso del archivo.
#[cfg(windows)]
#[test]
fn en_el_disco_no_queda_la_clave_en_claro() {
    let c = Carpeta::nueva("cifrada");
    let identidad = pc::clave::cargar_o_crear(&c.0).unwrap();
    let guardado = std::fs::read(c.0.join("identidad.bin")).unwrap();
    let claro = identidad.a_bytes();
    assert!(!guardado.windows(32).any(|trozo| claro.windows(32).any(|otro| otro == trozo)));
}

#[cfg(target_os = "linux")]
#[test]
fn la_clave_solo_la_puede_leer_su_usuario() {
    use std::os::unix::fs::PermissionsExt;

    let c = Carpeta::nueva("permisos");
    pc::clave::cargar_o_crear(&c.0).unwrap();
    let permisos = std::fs::metadata(c.0.join("identidad.bin")).unwrap().permissions();
    assert_eq!(permisos.mode() & 0o777, 0o600);
}

#[test]
fn un_archivo_danado_da_error_y_no_se_pisa() {
    let c = Carpeta::nueva("danada");
    pc::clave::cargar_o_crear(&c.0).unwrap();
    let ruta = c.0.join("identidad.bin");
    std::fs::write(&ruta, b"basura").unwrap();
    assert!(pc::clave::cargar_o_crear(&c.0).is_err());
    assert_eq!(std::fs::read(&ruta).unwrap(), b"basura");
}
