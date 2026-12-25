//! `cargo run -p banco -- [--perdida 5] [--deriva 200] [--segundos 60] [--mudo] [--carga]`,
//! `cargo run -p banco -- --corte 2000` o `cargo run -p banco -- --oido`.
//!
//! La última línea (con `--oido`, las dos últimas) es para que la lea un
//! guion: `medida;valor;min;max`. El retraso y el corte van en milisegundos; lo
//! de `--oido`, en porcentaje.

use std::time::Duration;

use banco::{Informe, Opciones, correr, corte, oido};

const USO: &str = "uso: banco [--perdida %] [--deriva ppm] [--segundos s] [--mudo] [--carga] | --corte ms | --oido";

enum Que {
    Retraso(Opciones),
    Corte(Duration),
    Oido,
}

fn leer(args: Vec<String>) -> Option<Que> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--oido"] => return Some(Que::Oido),
        ["--corte", ms] => return Some(Que::Corte(Duration::from_millis(ms.parse().ok()?))),
        _ => {}
    }
    let mut args = args.into_iter();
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
    Some(Que::Retraso(o))
}

fn mostrar(i: &Informe) {
    println!(
        "colchón {}/{}  factor {:.4}  sonadas {}  perdidas {}  vacíos {}  retraso {:.0} ms (p95 {:.0})  salida {:.0} ms, bloque {}",
        i.nivel, i.objetivo, i.factor, i.sonadas, i.perdidas, i.vacios, i.retraso.media, i.retraso.p95, i.salida_ms, i.bloque
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(que) = leer(std::env::args().skip(1).collect()) else {
        return Err(USO.into());
    };
    match que {
        Que::Retraso(opciones) => {
            let resumen = pc::prioridad::entorno()?.block_on(correr(opciones, mostrar))?;
            println!("--- resumen ---");
            mostrar(&resumen);
            let r = resumen.retraso;
            println!("retraso;{:.1};{:.0};{:.0}", r.media, r.menor, r.mayor);
        }
        Que::Corte(corte) => {
            let tardaron = pc::prioridad::entorno()?.block_on(corte::correr(corte))?;
            let [menor, medio, mayor] = tardaron.map(|t| match t {
                Some(t) => t.as_millis().to_string(),
                None => format!("no volvió en {} s", corte::ESPERA.as_secs()),
            });
            println!("corte;{medio};{menor};{mayor}");
        }
        Que::Oido => {
            for (medida, racha) in [("sueltas", 1), ("rafagas", 3)] {
                let perdidas = oido::perdidas(racha);
                let [valor, menor, mayor] = oido::correr(&perdidas, &perdidas)?;
                println!("{medida};{valor:.1};{menor:.1};{mayor:.1}");
            }
        }
    }
    Ok(())
}
