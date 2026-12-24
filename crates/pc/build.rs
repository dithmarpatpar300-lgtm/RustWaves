//! Mete el icono en el .exe. El archivo lo hace `scripts\icono.ps1`.

fn main() {
    println!("cargo:rerun-if-changed=icono.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        let carpeta = std::env::var("CARGO_MANIFEST_DIR").expect("lo pone cargo");
        println!("cargo:rustc-link-arg-bins={carpeta}\\icono.res");
    }
}
