//! La ventana con datos de mentira, para revisar el dibujo sin celular ni red:
//! `cargo run -p pc --example muestra -- [ESTADO] [voz|senal] [es|en] [cruda]`
//!
//! Las ventanas del instalador, con `i-elegir`, `i-bajando`, `i-cable`,
//! `i-listo`, `i-falta` e `i-quitar`: no instalan ni quitan nada.
//!
//! Siempre empieza hablando y a los 2 s pasa al estado pedido, así se ve
//! también el apagado de la onda. Los estados `celulares`, `preguntar`,
//! `noguardo` y `ninguno` abren la lista de celulares; `sonido`, `filtros`,
//! `efectos`, `enlace` y `aspecto`, los ajustes; `ayuda`, la de «?». Con
//! `cruda`, el celular captura «Sin tratar». `cablemic`, `bluetooth` y
//! `respaldo` cambian el micrófono que dice usar.

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use enlace::estado::{Clase, Mic, Modo};
use enlace::identidad::Identidad;
use enlace::voz::{CAPTURA, Captura, Voz};
use pc::fichas::{self, Fecha, Ficha};
use pc::motor::{Conexion, FalloCodigo, Orden, VIGENCIA_QR, Vista};
use pc::ventana::{Fuente, Idioma, Pestana, Ventana, como_abrir};
use pc::{Mezcla, cerrojo, instalar};

struct Mentira {
    vista: Arc<Mutex<Vista>>,
    mezcla: Arc<Mezcla>,
}

impl Fuente for Mentira {
    fn vista(&self) -> Vista {
        cerrojo(&self.vista).clone()
    }

    fn mezcla(&self) -> &Mezcla {
        &self.mezcla
    }

    fn ordenar(&self, orden: Orden) {
        match orden {
            Orden::Modo(modo) => self.mezcla.fijar_modo(modo),
            Orden::Entendido => {
                let mut v = cerrojo(&self.vista);
                (v.invitacion, v.recien) = (None, false);
            }
            Orden::Invitar => cerrojo(&self.vista).invitacion = Some(invitacion()),
            Orden::Olvidar(huella) => cerrojo(&self.vista).conocidos.retain(|h| *h != huella),
            Orden::Ajustar(huella, pedida, campos) => {
                let mut v = cerrojo(&self.vista);
                let de_la_mezcla = v.huella == Some(huella);
                let ficha = v.fichas.entry(huella).or_default();
                ficha.voz =
                    if de_la_mezcla { self.mezcla.ajustar(pedida, campos) } else { ficha.voz.aplicar(pedida, campos) };
            }
            Orden::Renombrar(huella, nombre) => {
                cerrojo(&self.vista).fichas.entry(huella).or_default().apodo = fichas::apodo(&nombre);
            }
            Orden::Salir => {}
        }
    }
}

/// Emparejado hace días y visto hace `hace` días.
fn ficha(nombre: &str, hace: u8) -> Ficha {
    let hoy = Fecha::ahora();
    Ficha {
        nombre: nombre.into(),
        emparejado: Some(Fecha { dia: 1, ..hoy }),
        visto: Some(Fecha { dia: hoy.dia.saturating_sub(hace).max(1), ..hoy }),
        ..Ficha::default()
    }
}

fn invitacion() -> (String, Instant) {
    let texto = "rustwaves1:192.168.0.10:47800:muestra-sin-valor-0123456789abcdef0123456789abcdef";
    (texto.to_string(), Instant::now() + VIGENCIA_QR)
}

fn pasar_a(estado: &str, v: &mut Vista, mezcla: &Mezcla) {
    match estado {
        "mudo" => mezcla.fijar_modo(Modo::Silenciado),
        "prueba" => mezcla.fijar_modo(Modo::Prueba),
        "apagado" => v.mic = Mic::Apagado,
        "cablemic" => v.usado = Some((Clase::Cable, false, String::new())),
        "bluetooth" => v.usado = Some((Clase::Bluetooth, false, "Audífonos de sala de Ana María".into())),
        "respaldo" => v.usado = Some((Clase::Celular, true, String::new())),
        "llamada" => v.mic = Mic::Llamada,
        "cable" => v.cable = false,
        "fuera" => (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado),
        "perdida" => (v.conexion, v.mic) = (Conexion::Perdida, Mic::Apagado),
        "esperando" => v.conexion = Conexion::Esperando,
        "emparejar" => v.invitacion = Some(invitacion()),
        "listo" => v.recien = true,
        "sinsalida" => v.sin_salida = true,
        "sinred" => v.sin_red = true,
        "redes" => (v.conexion, v.varias_redes) = (Conexion::Esperando, true),
        "singuardar" => {
            (v.codigo_fallido, v.varias_redes) = (Some(FalloCodigo::Guardar), true);
        }
        "noguardo" => v.sin_olvidar = v.conocidos.clone(),
        "noolvido" => v.no_se_olvido = true,
        "sinescucha" => (v.sin_escucha, v.conexion) = (true, Conexion::Esperando),
        "ninguno" => (v.conocidos, v.huella, v.conexion) = (Vec::new(), None, Conexion::Esperando),
        _ => {}
    }
}

/// Algo parecido a una voz: un tono con armónicos que sube y baja.
fn sonar(mezcla: &Mezcla) {
    let mut n = 0u64;
    loop {
        let trozo: [f32; 480] = std::array::from_fn(|i| {
            let s = (n + i as u64) as f32 / 48_000.0;
            let fuerza = 0.25 + 0.2 * (s * 2.3 * TAU).sin();
            fuerza * ((140.0 * TAU * s).sin() + 0.5 * (420.0 * TAU * s).sin() + 0.2 * (2600.0 * TAU * s).sin())
        });
        n += 480;
        cerrojo(&mezcla.muestras).anotar(&trozo, audio::FRECUENCIA);
        thread::sleep(Duration::from_millis(10));
    }
}

/// Una pantalla del instalador quieta, para mirarla.
struct Foto(instalar::Estado);

impl instalar::Obra for Foto {
    fn hay_cable(&self) -> bool {
        false
    }
    fn estado(&self) -> instalar::Estado {
        self.0.clone()
    }
    fn ordenar(&self, _: instalar::Orden) {}
}

fn instalador(cual: &str, idioma: &str) -> Result<(), eframe::Error> {
    use instalar::{Cable, Estado, Hecho, Motivo, Paso};
    let hecho = |cable| Estado::Hecho(Hecho { cable, cortafuegos: true });
    let estado = match cual {
        "bajando" => Estado::Instalando { paso: Paso::Descarga, bytes: 900_000, con_cable: true },
        "cable" => Estado::Instalando { paso: Paso::Cable, bytes: 0, con_cable: true },
        "listo" => hecho(Cable::Instalado),
        "falta" => hecho(Cable::Falta(Motivo::Descarga)),
        "quitar" => Estado::Quitar,
        _ => Estado::Elegir,
    };
    let idioma = if idioma == "en" { Idioma::En } else { Idioma::Es };
    let mut opciones = instalar::como_abrir();
    opciones.viewport = opciones.viewport.with_always_on_top();
    eframe::run_native(
        "RustWaves",
        opciones,
        Box::new(move |cc| Ok(Box::new(instalar::Ventana::nueva(cc, Box::new(Foto(estado)), idioma)))),
    )
}

fn main() -> Result<(), eframe::Error> {
    let mut args = std::env::args().skip(1);
    let estado = args.next().unwrap_or_else(|| "hablando".into());
    let pestana = if args.next().as_deref() == Some("senal") { Pestana::Senal } else { Pestana::Voz };
    let idioma = args.next().unwrap_or_else(|| "es".into());
    if let Some(cual) = estado.strip_prefix("i-") {
        return instalador(cual, &idioma);
    }

    // Ajustes aparte, para no tocar los de la persona.
    let carpeta = std::env::temp_dir().join("rustwaves-muestra");
    let _ = std::fs::create_dir_all(&carpeta);
    let _ = std::fs::write(carpeta.join("ajustes.txt"), format!("idioma={idioma}\n"));

    let huella = Identidad::nueva().expect("identidad").huella();
    let otro = Identidad::nueva().expect("identidad").huella();
    let vista = Arc::new(Mutex::new(Vista {
        conexion: Conexion::Conectado,
        mic: Mic::Encendido,
        usado: Some((Clase::Celular, false, String::new())),
        fichas: [(huella, ficha("Pixel 8", 0)), (otro, ficha("Galaxy A55", 1))].into(),
        huella: Some(huella),
        conocidos: vec![huella, otro],
        cable: true,
        ..Vista::default()
    }));
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    if args.next().as_deref() == Some("cruda") {
        let cruda = Voz { captura: Captura::SinTratar, ..Voz::default() };
        mezcla.ajustar(cruda, CAPTURA);
    }
    mezcla.fijar_senal(3);
    mezcla.fijar_cable(true);
    let suya = mezcla.clone();
    thread::spawn(move || sonar(&suya));

    // «sonido», «efectos», «enlace» y «aspecto» abren su pestaña de «Ajustes».
    let pest = ["sonido", "filtros", "efectos", "enlace", "aspecto"].iter().position(|p| *p == estado);
    // Si se pide la lista, y por cuál se pregunta.
    let lista = match estado.as_str() {
        "celulares" | "noguardo" | "noolvido" | "ninguno" => Some(None),
        "preguntar" => Some(Some(otro)),
        _ => None,
    };

    let estado_inicial = estado.clone();
    let mut opciones = como_abrir();
    opciones.viewport = opciones.viewport.with_always_on_top();
    let fuente = Box::new(Mentira { vista: vista.clone(), mezcla: mezcla.clone() });
    eframe::run_native(
        "RustWaves",
        opciones,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(2));
                pasar_a(&estado, &mut cerrojo(&vista), &mezcla);
                ctx.request_repaint();
            });
            let mut ventana = Ventana::nueva(cc, fuente, carpeta, pestana);
            if estado_inicial == "ayuda" {
                ventana = ventana.en_ayuda();
            }
            Ok(Box::new(match (pest, lista) {
                (Some(pest), _) => ventana.en_ajustes(pest),
                (None, Some(preguntando)) => ventana.en_celulares(preguntando),
                (None, None) => ventana,
            }))
        }),
    )
}
