//! `cargo run -p banco -- [--perdida 5] [--deriva 200] [--segundos 60] [--mudo] [--carga]`

use banco::{Informe, Opciones, correr};

const USO: &str = "uso: banco [--perdida %] [--deriva ppm] [--segundos s] [--mudo] [--carga]";

fn leer(mut args: impl Iterator<Item = String>) -> Option<Opciones> {
    let mut o = Opciones { perdida: 0, deriva: 0, segundos: 60, mudo: false, carga: false };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--mudo" => o.mudo = true,
            "--carga" => o.carga = true,
            "--perdida" => o.perdida = args.next()?.parse().ok().filter(|p| *p <= 100)?,
            "--deriva" => o.deriva = args.next()?.parse().ok().filter(|d: &i32| d.abs() <= 5_000)?,
            "--segundos" => o.segundos = args.next()?.parse().ok()?,
            _ => return None,
        }
    }
    Some(o)
}

fn mostrar(i: &Informe) {
    println!(
        "colchón {}/{}  factor {:.4}  sonadas {}  perdidas {}  vacíos {}  retraso {:.0} ms (p95 {:.0})  salida {:.0} ms, bloque {}",
        i.nivel, i.objetivo, i.factor, i.sonadas, i.perdidas, i.vacios, i.media_ms, i.p95_ms, i.salida_ms, i.bloque
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(opciones) = leer(std::env::args().skip(1)) else {
        return Err(USO.into());
    };
    let resumen = pc::prioridad::entorno()?.block_on(correr(opciones, mostrar))?;
    println!("--- resumen ---");
    mostrar(&resumen);
    Ok(())
}
