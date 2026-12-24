//! `empaquetar PROGRAMA PAQUETE`: hace el paquete que `setup-rustwaves.exe`
//! lleva dentro. Lo usa `scripts\empaquetar.ps1`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [programa, salida] = args.as_slice() else {
        eprintln!("uso: empaquetar PROGRAMA PAQUETE");
        return ExitCode::from(2);
    };
    let hecho = std::fs::read(programa).map_err(|e| e.to_string()).and_then(|bytes| {
        let paquete = paquete::empaquetar(&bytes).ok_or("no se pudo comprimir")?;
        std::fs::write(salida, &paquete).map_err(|e| e.to_string())?;
        Ok((bytes.len(), paquete.len()))
    });
    match hecho {
        Ok((antes, despues)) => {
            println!("{antes} bytes en {despues}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
