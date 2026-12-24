//! Deja en `OUT_DIR` el paquete que irá dentro de `setup-rustwaves.exe` y le
//! pone al `.exe` su icono y su petición de administrador.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-env-changed=RUSTWAVES_PAQUETE");
    let salida = std::env::var("OUT_DIR").expect("lo pone cargo");
    let destino = Path::new(&salida).join("paquete.bin");
    // Sin paquete se compila igual; ese `.exe` dirá que está dañado.
    match std::env::var("RUSTWAVES_PAQUETE") {
        Ok(origen) => {
            println!("cargo:rerun-if-changed={origen}");
            std::fs::copy(origen, &destino).expect("copiar el paquete");
        }
        Err(_) => std::fs::write(&destino, []).expect("paquete vacío"),
    }

    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        let carpeta = std::env::var("CARGO_MANIFEST_DIR").expect("lo pone cargo");
        println!("cargo:rerun-if-changed={carpeta}\\..\\pc\\icono.res");
        for argumento in [
            &format!("{carpeta}\\..\\pc\\icono.res"),
            "/MANIFEST:EMBED",
            "/MANIFESTUAC:level='requireAdministrator' uiAccess='false'",
            // Sus DLL salen solo de Windows: se abre desde Descargas, donde
            // cualquiera puede dejar una falsa al lado.
            "/DEPENDENTLOADFLAG:0x800",
        ] {
            println!("cargo:rustc-link-arg-bin=setup-rustwaves={argumento}");
        }
    }
}
