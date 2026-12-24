//! `rustwaves [--salida NOMBRE] [--ip DIRECCIÓN]`: la ventana. Con
//! `--instalar` o `--desinstalar`, la de instalar o quitar.

// Sin consola detrás de la ventana.
#![windows_subsystem = "windows"]

use pc::instalar::{abrir_desinstalador, abrir_instalador};
use pc::ventana::{abrir, avisar_fallo, opciones};

fn main() {
    let es = paquete::en_espanol();
    let mut args = std::env::args().skip(1).peekable();
    let resultado = match args.peek().map(String::as_str) {
        Some("--instalar") => abrir_instalador(),
        Some("--desinstalar") => abrir_desinstalador(),
        _ => opciones(args)
            .ok_or_else(|| {
                let (uso, nombre, ip) =
                    if es { ("uso", "NOMBRE", "DIRECCIÓN") } else { ("usage", "NAME", "ADDRESS") };
                format!("{uso}: rustwaves [--salida {nombre}] [--ip {ip}]")
            })
            .and_then(abrir),
    };
    if let Err(e) = resultado {
        let que = if es { "No se pudo abrir RustWaves" } else { "RustWaves could not start" };
        avisar_fallo(&format!("{que}: {e}"));
        std::process::exit(1);
    }
}
