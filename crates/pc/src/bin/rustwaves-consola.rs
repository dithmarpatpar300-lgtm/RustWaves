//! `rustwaves-consola [--salida NOMBRE] [--salidas] [--ip DIRECCIÓN]`
//!
//! Lo mismo que la ventana, escrito. Sirve para ver las cifras del sonido y
//! para olvidar celulares.

use std::error::Error;
use std::io::BufRead;
use std::net::IpAddr;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use enlace::estado::Mic;
use enlace::sesion::{INTENTOS, Quiere};
use pc::consola::Consola;
use pc::motor::{Conexion, Motor, Opciones, Orden, Oyente, cifras};
use pc::{CABLE, CABLE_SALIDA, salidas};
use qrcode::QrCode;
use qrcode::render::unicode::Dense1x2;

const USO: &str = "uso: rustwaves-consola [--salida NOMBRE] [--salidas] [--ip DIRECCIÓN]";
const AYUDA: &str = "Escribe: emparejar | numero 4821 | nadie | equipos | olvidar N | salir";

fn leer(mut args: impl Iterator<Item = String>) -> Option<(Opciones, bool)> {
    let mut o = Opciones::default();
    let mut listar = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--salida" => o.salida = Some(args.next()?),
            "--salidas" => listar = true,
            "--ip" => o.ip = Some(args.next()?.parse::<IpAddr>().ok()?),
            _ => return None,
        }
    }
    Some((o, listar))
}

fn dibujo(texto: &str) -> Option<String> {
    // Colores invertidos: la consola es clara sobre oscuro.
    Some(
        QrCode::new(texto)
            .ok()?
            .render::<Dense1x2>()
            .dark_color(Dense1x2::Light)
            .light_color(Dense1x2::Dark)
            .build(),
    )
}

/// Quién quiere entrar, y cómo se contesta.
fn quien_es(q: &Quiere) -> String {
    let nombre = if q.nombre.trim().is_empty() { "Android" } else { &q.nombre };
    let como = "Escribe «numero» y las cuatro cifras de su pantalla, o «nadie» si no es tu celular.";
    if q.quedan == INTENTOS {
        format!("«{nombre}» quiere unirse a esta PC. {como}")
    } else {
        format!("Ese número no es. Intentos que quedan: {}. {como}", q.quedan)
    }
}

/// Lo que se le contesta a la pregunta `n`; `None`, si no se entiende.
fn contestacion(orden: &str, cual: Option<&str>, n: u32) -> Option<Orden> {
    match (orden, cual) {
        ("numero", Some(numero)) => cifras(numero).map(|c| Orden::Numero(n, c)),
        ("nadie", None) => Some(Orden::NoEsMio(n)),
        _ => None,
    }
}

/// Cada segundo: el código si es nuevo, quién lo leyó y las cifras mientras haya
/// celular.
fn informar(motor: &Motor, consola: &Consola) {
    let mut codigo = String::new();
    let mut dicho = None;
    let mut antes = motor.mezcla.estado();
    loop {
        thread::sleep(Duration::from_secs(1));
        let vista = motor.vista();
        if let Some((texto, _)) = &vista.invitacion
            && *texto != codigo
        {
            codigo.clone_from(texto);
            if let Some(qr) = dibujo(texto) {
                consola.decir(format!(
                    "{qr}\nEscanéalo con RustWaves en el celular. Sirve una vez y vence en 2 minutos."
                ));
            }
        }
        // Una vez por pregunta, y otra por cada número que no era.
        if vista.pregunta != dicho {
            if let Some(q) = &vista.pregunta {
                consola.decir(quien_es(q));
            }
            dicho = vista.pregunta;
        }
        // También sin sonar nada: un corte total tiene que verse.
        let e = motor.mezcla.estado();
        if vista.conexion == Conexion::Conectado && vista.mic == Mic::Encendido {
            let sonadas = e.sonadas - antes.sonadas;
            consola.decir(if sonadas == 0 {
                // Sin una sola trama no hay cortes que contar: el celular calla o no llega.
                "sin voz".to_string()
            } else {
                format!(
                    "sonadas {sonadas}  colchón {}/{}  perdidas {}  cortes {}  salida {:.0} ms",
                    e.nivel,
                    e.objetivo,
                    e.perdidas - antes.perdidas,
                    e.vacios - antes.vacios,
                    e.salida_ms
                )
            });
        }
        antes = e;
    }
}

/// Devuelve `false` cuando hay que salir.
fn ejecutar(orden: &str, motor: &Motor, consola: &Consola) -> bool {
    let mut partes = orden.split_whitespace();
    match (partes.next(), partes.next()) {
        (Some("emparejar"), None) => motor.ordenar(Orden::Invitar),
        (Some("equipos"), None) => {
            let conocidos = motor.vista().conocidos;
            if conocidos.is_empty() {
                consola.decir("No hay equipos emparejados.");
            }
            for (n, huella) in conocidos.iter().enumerate() {
                consola.decir(format!("{}  {huella}", n + 1));
            }
        }
        (Some("olvidar"), Some(n)) => {
            let elegido = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
            match elegido.and_then(|i| motor.vista().conocidos.get(i).copied()) {
                Some(huella) => motor.ordenar(Orden::Olvidar(huella)),
                None => consola.decir("No hay un equipo con ese número."),
            }
        }
        (Some(orden @ ("numero" | "nadie")), cual) => match motor.vista().pregunta {
            Some(q) => match contestacion(orden, cual, q.n) {
                Some(orden) => motor.ordenar(orden),
                None => consola.decir(AYUDA),
            },
            None => consola.decir("Nadie quiere unirse ahora."),
        },
        (Some("salir"), None) => return false,
        (None, _) => {}
        _ => consola.decir(AYUDA),
    }
    true
}

fn main() -> Result<(), Box<dyn Error>> {
    let Some((mut opciones, listar)) = leer(std::env::args().skip(1)) else {
        return Err(USO.into());
    };
    if listar {
        salidas()?.iter().for_each(|s| println!("{s}"));
        return Ok(());
    }
    opciones.carpeta = pc::carpeta()?;
    // Aquí no se puede ver ni contestar lo que mande el celular.
    opciones.sin_enviar = true;
    let al_cable = opciones.salida.is_none();
    let consola = Consola::nueva(std::io::stdout());
    let suya = consola.clone();
    let oyente = Oyente { cambio: Box::new(|| {}), decir: Box::new(move |l| suya.decir(l)) };
    let motor = Arc::new(Motor::arrancar(opciones, oyente)?);
    pc::al_apagar(motor.despedida());
    if al_cable && motor.vista().cable {
        let que = if cfg!(windows) { format!("cable virtual ({CABLE})") } else { "micrófono virtual".to_string() };
        consola.decir(format!("La voz va al {que}: en tus aplicaciones elige «{CABLE_SALIDA}»."));
    }
    consola.decir(if cfg!(windows) {
        "Si Windows pregunta por el firewall, permite solo redes privadas."
    } else {
        "Si usas cortafuegos, deja pasar el puerto UDP 47800 solo en tu red local."
    });
    consola.decir(AYUDA);

    let (suyo, suya) = (motor.clone(), consola.clone());
    thread::spawn(move || informar(&suyo, &suya));
    for linea in std::io::stdin().lock().lines().map_while(Result::ok) {
        if !ejecutar(&linea, &motor, &consola) {
            break;
        }
    }
    // Vuelve cuando ya devolvió volúmenes y silencio.
    (motor.despedida())();
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use std::time::Instant;

    use super::*;

    #[test]
    fn se_anuncia_quien_quiere_entrar_y_se_contesta() {
        let q = |nombre: &str, quedan| Quiere { n: 7, nombre: nombre.into(), vence: Instant::now(), quedan };
        assert!(quien_es(&q("Pixel 8", INTENTOS)).starts_with("«Pixel 8» quiere unirse a esta PC."));
        assert!(quien_es(&q(" ", INTENTOS)).starts_with("«Android» quiere"));
        assert!(quien_es(&q("Pixel 8", 1)).starts_with("Ese número no es. Intentos que quedan: 1."));

        let numero = contestacion("numero", Some("0421"), 7);
        assert!(matches!(numero, Some(Orden::Numero(7, c)) if c == *b"0421"));
        assert!(matches!(contestacion("nadie", None, 7), Some(Orden::NoEsMio(7))));
        for (orden, cual) in [("numero", None), ("numero", Some("482")), ("numero", Some("48x1")), ("nadie", Some("1"))] {
            assert!(contestacion(orden, cual, 7).is_none(), "{orden} {cual:?}");
        }
    }
}
