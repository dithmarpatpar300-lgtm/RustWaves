//! `rustwaves [--salida NOMBRE] [--ip DIRECCIÓN]`: la ventana. En Windows,
//! con `--instalar` o `--desinstalar`, la de instalar o quitar.

// Sin consola detrás de la ventana.
#![windows_subsystem = "windows"]

use pc::ventana::{Idioma, abrir, avisar_fallo, opciones};

fn main() {
    let es = Idioma::del_sistema() == Idioma::Es;
    let mut args = std::env::args().skip(1).peekable();
    let resultado = match args.peek().map(String::as_str) {
        #[cfg(windows)]
        Some("--instalar") => pc::instalar::abrir_instalador(),
        #[cfg(windows)]
        Some("--desinstalar") => pc::instalar::abrir_desinstalador(),
        // Sin avisos propios: la app, al volver a abrirse, dice cómo fue.
        #[cfg(windows)]
        Some("--actualizar") => {
            pc::instalar::abrir_actualizacion().unwrap_or_else(|_| std::process::exit(1));
            Ok(())
        }
        #[cfg(windows)]
        Some("--relevar") => {
            pc::instalar::abrir_relevo().unwrap_or_else(|_| std::process::exit(1));
            Ok(())
        }
        // Con permiso de administrador: solo la regla del cortafuegos para este
        // programa, sin ventana. No admite nada más.
        #[cfg(windows)]
        Some("--permitir") => {
            if args.count() > 1 || pc::instalar::permitir().is_err() {
                std::process::exit(1);
            }
            Ok(())
        }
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
