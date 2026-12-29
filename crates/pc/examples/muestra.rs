//! La ventana con datos de mentira, para revisar el dibujo sin celular ni red:
//! `cargo run -p pc --example muestra -- [ESTADO] [voz|senal|parlante] [es|en] [cruda|limpia|lejos|lejoscruda]`
//!
//! Las ventanas del instalador (solo en Windows), con `i-elegir`, `i-bajando`,
//! `i-cable`, `i-listo`, `i-falta` e `i-quitar`: no instalan ni quitan nada.
//!
//! Siempre empieza hablando y a los 2 s pasa al estado pedido, así se ve
//! también el apagado de la onda. `emparejar` y `emparejarsinred` son la
//! primera vez; `ayuda`, `ayudapar` y `ayudados`, «Cómo configurarlo» (con
//! `cable` se abre sola), y `conecta`, `conectabien` y `conectado`, «¿No
//! conecta?» (con un problema; con todo bien, que a los 10 s dice qué mirar; y
//! ya conectado). `porcable`, `porcablecodigo`, `porcablepublica` y
//! `porcablelisto`, «Conectar por cable». Los estados `celulares`,
//! `preguntar`, `noguardo` y `ninguno` abren la lista de celulares; `portada`,
//! `comosuena`, `ruido`, `fino`, `efectos`, `conexion`, `ventana`, `atajo`, `letras`, `partes` y `otrafuente`,
//! los ajustes (`letrasserifa`, `letrasgrande`, `letrastuya`, `letrasguardada`, `partescambiada` y `partesguardada`, con otra letra)
//! (`portadanueva`, con una versión nueva). La batería del celular: `bateria`,
//! `cargando`, `bateriabaja` y `bateriaynombre` (con un nombre largo), y en la
//! lista `celularesbateria`, `celularescargando`, `celularesbaja` y
//! `celularesynombre`; con sus aparatos, `aparatouno`, `aparatosdos`,
//! `aparatoscuatro` y `aparatosotros`. Con un celular que busca solo a la PC: `mudada`, si ella
//! cambió de dirección, y `perdidabusca`, si se perdió la señal
//! (`mudada150` y `perdidabusca150`, a 150 %). Con
//! `cruda`, el celular captura «Sin tratar»; con `limpia` y `lejos`, lo que dicen. `cablemic`, `bluetooth` y
//! `respaldo` cambian el micrófono que dice usar. `acerca`, `nueva`, `aldia`,
//! `buscando`, `sincomprobar`, `bajando`, `instalando`, `hecho` y `volvio`
//! abren «Acerca de RustWaves».
//!
//! Con `parlante`, lo que llega del celular: `llegaespera`, `llega`,
//! `llegaapps`, `llegavieja`, `negada`, `negadauna`, `cortado`,
//! `llegasinsalida` y `llegamuchas`, con siete salidas. Lo que no cabe en «Por
//! app», con `porappmas`; cuatro, todas elegidas, con `porappcuatro`. Con `dejadeoir` y `dejadellegar` suena 3 s y se
//! corta, para ver cómo se limpia la onda.
//!
//! La música del celular manejada desde aquí, en `parlante` (la ficha) y en `voz`
//! (la tira): `musica`, `musicapausa`, `musicasinvolumen` (su sonido llega a la
//! PC), `musicasinsaltar` (con botones apagados), `musicanada`, `musicaapagada`,
//! `musicavieja`, `musicaaviso` (un aviso ocupa su sitio) y `musicatuya`, con
//! otra letra. Según lo que se sepa de ella: `musicaapp` (solo la app),
//! `musicaondas` y `musicaondaspausa` (sin duración), `musicasinondas`,
//! `musicasinsaber` y `musicapausasinsaber`, `musicalarga` (no cabe), `musicacien`
//! (el volumen lleno) y `musicacallo` (no hizo caso).
//!
//! El menú de junto al reloj (solo en Windows), abierto en medio de la pantalla
//! y sin poner el icono: `menu`, `menumudo`, `menuoye`, `menumusica`,
//! `menunueva` y `menunadie`; con la música del celular manejada desde aquí,
//! `menusuena`, `menupausa`, `menusinsaltar`, `menuapp`, `menusinsaber` y
//! `menularga`. Los controles de música de Windows no se ponen nunca.
//!
//! Lo que llega del celular: `quierefotos`, `quiereprimera` (nunca le envió
//! nada), `quieremuchas`, `quieremezcla` (con un programa aparte),
//! `quieremezclalarga` (con un nombre larguísimo, la primera vez),
//! `quieredetodo` (varios aparte), `quierelargo`, `quiereprograma`,
//! `quieredisfraz`, `quieredesconocido`, `quierecomprimido`, `quieremacros`,
//! `quierenoesta` (uno no se permite) y `quiereninguno`; y `dejaenlace`,
//! `dejararo`, `dejatexto` y `dejaclave`. Con `130` detrás, con letra grande.
//!
//! Lo que sale de esta PC: la caja `enviacaja`, algo cogido encima (`enviasuelta`),
//! lo que se confirma (`enviafotos`, `enviamuchos`, `enviaprograma`, `enviafuera`,
//! `enviaenlace`, `enviaurl`, `enviatexto`, `enviaclave` y `enviacaptura`; tocados,
//! `enviamuchoslista` y `enviaclaveabierta`) y lo que dice el pie. Al enviar:
//! `pieacepta`, `pieenviando`, `pielento`, `piellego`, `piealgunos`, `piemitad`,
//! `pienadie`, `pierechazo`, `pienoalavista`, `pieocupado`, `pienorecibe`,
//! `pieenpausa`, `piesinespacio`, `piesinleer`, `piecorte`, `piecancelaron` y
//! `pieotro`. Al recibir: `piellegando`, `piellegaantivirus`, `piellegabien`,
//! `piellegarepetido`, `piellegaotro`, `piellegaprograma`, `piellegaquitado`,
//! `piellegasinmarca`, `piellegasindejar`, `piellegalleno` y `piellegaquiso`. Lo
//! que ni sale: `nosaleconexion`, `nosaleviejo`, `nosaleocupado`, `noescarpeta`,
//! `noesacceso`, `noesenlace`, `noestipo`, `noesleido`, `noesgrande`, `noespeso`,
//! `noescien`, `noesclave`, `noesnada` y `noesocupado`. Con un envío a medias,
//! cerrar (`piecerrar`) o actualizar (`esperaenvio`). Con `tuya` detrás, con una
//! letra más ancha.

use std::f32::consts::TAU;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::bandas::Bandas;
use eframe::egui::{self, Event, HoveredFile, Modifiers, PointerButton, ViewportCommand, ViewportId};
use eframe::icon_data::IconDataExt;
use novedad::{Archivo, Aviso, Novedad, Version};
use pc::actualizar::{Busqueda, Cambio, Copia, Vista as Busquedas, ahora};
use enlace::aparatos::{Aparato as Unido, Bateria, Estuche, Falta};
use enlace::archivos::{self, Oferta, Respuesta, Resultado};
use enlace::control::Medio;
use enlace::envios::{self, Fase, Final, NoSale};
use enlace::estado::{App, CAP_MUSICA_A_PC, Clase, Equipo, Mic, Modo};
use enlace::identidad::Identidad;
use enlace::sesion::Corte;
use enlace::voz::{CAPTURA, Captura, LEJOS, LIMPIAR, Voz};
use pc::conecta::{Categoria, Cortafuegos, PRIVADO, Red, Regla, Sistema, UDP};
use pc::envio::{Captura as Imagen, EnMarcha, Fuera, Lista, PorQue};
use pc::fichas::{self, Fecha, Ficha};
use pc::manejada::{Cancion, Mandos, Manejada, Toque};
use pc::motor::{Conexion, FalloCodigo, Llegada, Orden, VIGENCIA_QR, Vista};
use pc::ventana::{Fuente, Hoja, Pestana, Ventana, como_abrir};
use pc::{Aparato, Mezcla, cerrojo};
#[cfg(windows)]
use pc::{instalar, ventana::Idioma};

/// Una PC de mentira para «¿No conecta?»: con la regla o sin ella, y la red
/// privada o pública.
struct Sana {
    regla: bool,
    publica: bool,
}

impl Sistema for Sana {
    fn programa(&self) -> String {
        "rustwaves".into()
    }

    fn red(&self, _: Option<IpAddr>) -> Option<Red> {
        let categoria = if self.publica { Categoria::Publica } else { Categoria::Privada };
        Some(Red { nombre: "Casa".into(), categoria })
    }

    fn cortafuegos(&self) -> Option<Cortafuegos> {
        let programa = self.programa();
        let regla = Regla { programa, activa: true, entrada: true, permite: true, protocolo: UDP, perfiles: PRIVADO };
        let reglas = if self.regla { vec![regla] } else { Vec::new() };
        Some(Cortafuegos { encendido: PRIVADO, cierra_todo: 0, reglas })
    }

    fn permitir(&self) -> bool {
        false
    }

    fn cerrar(&self, _: u32) {}
}

/// Lo que se sabría de versiones nuevas en cada estado.
struct Buscada(Busquedas);

impl Busqueda for Buscada {
    fn vista(&self) -> Busquedas {
        self.0.clone()
    }

    fn copia(&self) -> Copia {
        Copia::Instalada
    }

    fn buscar(&self) {}
    fn cancelar(&self) {}
    fn automatica(&self, _: bool) {}
    fn omitir(&self) {}
    fn actualizar(&self, _: bool) {}
    fn entendido(&self) {}
}

fn buscada(estado: &str) -> Busquedas {
    let mut v = Busquedas::default();
    v.memoria.ultima = ahora().saturating_sub(40 * 60);
    match estado {
        "aldia" => v.aviso = Some(Aviso::AlDia),
        "buscando" => v.buscando = true,
        "sincomprobar" => v.aviso = Some(Aviso::NoValida),
        "nueva" | "portadanueva" | "menunueva" | "bajando" | "instalando" | "hecho" | "volvio" | "esperaenvio" => {
            let version = Version { menor: Version::ESTA.menor + 1, parche: 0, ..Version::ESTA };
            v.memoria.vista = version;
            let novedad = Novedad {
                version,
                fecha: "2027-01-20".into(),
                android: 6,
                notas_es: vec!["Los microcortes se recuperan antes.".into(), "Arreglado: el volumen de una app cerrada.".into()],
                notas_en: vec!["Short drop-outs recover sooner.".into(), "Fixed: the volume of a closed app.".into()],
                archivos: vec![Archivo {
                    nombre: "setup-rustwaves.exe".into(),
                    tamano: 4_300_000,
                    huella: [0; 32],
                }],
            };
            v.cambio = match estado {
                "bajando" => Cambio::Bajando { van: 2_600_000, total: 4_300_000 },
                "instalando" => Cambio::Instalando,
                "hecho" => Cambio::Hecho(Some(novedad.clone())),
                "volvio" => Cambio::Volvio,
                "esperaenvio" => Cambio::Espera,
                _ => Cambio::Ninguno,
            };
            v.aviso = Some(Aviso::Hay { novedad, omitida: false });
        }
        _ => {}
    }
    v
}

struct Mentira {
    vista: Arc<Mutex<Vista>>,
    mezcla: Arc<Mezcla>,
}

impl Fuente for Mentira {
    fn vista(&self) -> Vista {
        cerrojo(&self.vista).clone()
    }

    fn mezcla(&self) -> &Arc<Mezcla> {
        &self.mezcla
    }

    fn ordenar(&self, orden: Orden) {
        match orden {
            Orden::Modo(modo) => self.mezcla.fijar_modo(modo),
            Orden::Parlante(si) => {
                self.mezcla.fijar_parlante(si);
                cerrojo(&self.vista).parlante = si;
            }
            Orden::SoloCelular(solo) => self.mezcla.fijar_solo_celular(solo),
            Orden::PorApp(si) => self.mezcla.fijar_por_app(si),
            Orden::ElegirApp(id, si) => self.mezcla.elegir_app(id, si),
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
            Orden::Controla(huella, si) => {
                cerrojo(&self.vista).fichas.entry(huella).or_default().controla = si;
            }
            Orden::Recibe(huella, si) => {
                cerrojo(&self.vista).fichas.entry(huella).or_default().no_recibe = !si;
            }
            Orden::Renombrar(huella, nombre) => {
                cerrojo(&self.vista).fichas.entry(huella).or_default().apodo = fichas::apodo(&nombre);
            }
            Orden::VolumenMusica(volumen) => {
                self.mezcla.fijar_volumen_musica(volumen);
                cerrojo(&self.vista).volumen_musica = volumen;
            }
            Orden::PararMusica => {
                self.mezcla.parar_musica();
                cerrojo(&self.vista).llegada = Llegada::Cortado;
            }
            Orden::Tocar(toque) => {
                if let Manejada::Hay(mandos) = &mut cerrojo(&self.vista).manejada {
                    match toque {
                        Toque::Pausar => mandos.suena = false,
                        Toque::Seguir => mandos.suena = true,
                        Toque::Volumen(volumen) => mandos.volumen = Some(volumen),
                        Toque::Anterior | Toque::Siguiente => {}
                    }
                }
            }
            Orden::SalidaMusica(salida) => {
                let mut v = cerrojo(&self.vista);
                (v.salida_musica, v.sin_salida_musica) = (Some(salida), false);
            }
            // Lo de «Enviar» se enseña fijo.
            Orden::Envio(_) | Orden::Salir => {}
        }
    }
}

/// Por dónde puede sonar lo del celular; una no cabe en su fila.
const SALIDAS: [&str; 4] = [
    "Altavoces (Realtek(R) Audio)",
    "Audífonos",
    "Monitor de la sala (NVIDIA High Definition Audio)",
    "Altavoces del salón (Realtek Digital Output)",
];
/// Las mismas, como las nombra un Windows en inglés.
const SALIDAS_EN: [&str; 4] = [
    "Speakers (Realtek(R) Audio)",
    "Headphones",
    "Living room TV (NVIDIA High Definition Audio)",
    "Living room speakers (Realtek Digital Output)",
];

fn aparato(nombre: &str) -> Aparato {
    Aparato { id: nombre.into(), nombre: nombre.into() }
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

/// Un aparato unido al celular.
fn unido(aparato: Unido, nombre: &str, carga: u8) -> Bateria {
    Bateria { aparato, nombre: nombre.into(), ..Bateria::propia(carga, false) }
}

/// Lo que llega del celular y espera a la persona.
fn llega_un_envio(estado: &str, v: &mut Vista) {
    let muchas: Vec<String> = (1..=18).map(|n| format!("IMG_20271226_1504{n:02}.jpg")).collect();
    let fotos = || muchas.iter().map(|n| (n.as_str(), 6_100_000));
    let documentos = [("Presupuesto.pdf", 2_400_000), ("Acta.docx", 300_000)];
    let largo = "Informe anual de la junta directiva con todos los anexos del periodo 2026 y 2027 corregido.pdf";
    let programa = format!("{}ajustes.exe", "Instalador de la impresora ".repeat(7));
    let archivos: Vec<(&str, u64)> = match estado {
        "quierefotos" | "quiereprimera" => {
            vec![("Playa.jpg", 4_200_000), ("Recibo.jpg", 3_100_000), ("Pizarra.jpg", 5_100_000)]
        }
        "quieremuchas" => fotos().chain(documentos).collect(),
        "quieremezcla" => fotos().chain(documentos).chain([("ajustes.exe", 2_100_000)]).collect(),
        "quieredetodo" => vec![("Playa.jpg", 4_200_000), ("a.exe", 1_000_000), ("b.exe", 1_000_000), ("c.dwgx", 9_000)],
        "quierelargo" => vec![(largo, 2_400_000)],
        "quieremezclalarga" => {
            vec![("Playa.jpg", 4_200_000), (programa.as_str(), 2_100_000), ("Planilla.xlsm", 420_000)]
        }
        "quiereprograma" => vec![("instalador.exe", 48_000_000)],
        "quieredisfraz" => vec![("foto-de-la-playa.jpg.exe", 2_100_000)],
        "quieredesconocido" => vec![("plano.dwgx", 3_300_000)],
        "quierecomprimido" => vec![("Trabajo final.zip", 14_000_000)],
        "quieremacros" => vec![("Planilla.xlsm", 420_000)],
        "quierenoesta" => vec![("Playa.jpg", 4_200_000), ("Planilla.xlsm", 420_000)],
        "quiereninguno" => vec![("Planilla.xlsm", 420_000)],
        _ => Vec::new(),
    };
    let texto = |texto: &str, privado| Oferta::Texto { texto: texto.into(), privado };
    let oferta = match estado {
        "dejaenlace" => Oferta::Enlace("https://www.youtube.com/watch?v=a1B2c3D4e5F".into()),
        // La segunda y la tercera letra son cirílicas.
        "dejararo" => Oferta::Enlace("https://g\u{43e}\u{43e}gle.com/cuenta/entrar".into()),
        "dejatexto" => texto("Comprar cables HDMI, dos regletas y pilas AA para el mando de la sala.", false),
        "dejaclave" => texto("muestra-sin-valor", true),
        _ => Oferta::Archivos(
            archivos.iter().map(|(n, t)| archivos::Archivo { nombre: (*n).into(), tamano: *t }).collect(),
        ),
    };
    let Some(par) = v.huella else { return };
    v.fichas.entry(par).or_default().ya_recibio =
        !["quiereprimera", "quieremezclalarga"].contains(&estado);
    let envio = envios::Vista {
        n: 1,
        par,
        sale: false,
        oferta: Arc::new(oferta),
        prohibidos: match estado {
            "quierenoesta" => 0b10,
            "quieremezclalarga" => 0b100,
            "quiereninguno" => 0b1,
            _ => 0,
        },
        aceptados: 0,
        fase: if archivos.is_empty() { Fase::ALaVista } else { Fase::Preguntando },
        resultados: vec![None; archivos.len()],
        van: 0,
        total: 0,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    let para_contestar = (!archivos.is_empty()).then_some(Duration::from_secs(47));
    v.envio.envio = Some(EnMarcha { envio, para_contestar, nombres: Default::default(), antes: (0, 0), por_repetir: 0 });
}

/// Una captura de mentira: unas ventanas sobre un fondo.
fn captura() -> Imagen {
    let (width, height) = (1920u32, 1080u32);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let punto = match (x, y) {
                (200..=1100, 150..=190) => [0x2c, 0x5a, 0x8c, 0xff],
                (200..=1100, 191..=800) => [0xf2, 0xf2, 0xf2, 0xff],
                (900..=1700, 400..=430) => [0x8c, 0x3a, 0x2c, 0xff],
                (900..=1700, 431..=980) => [0x24, 0x24, 0x24, 0xff],
                _ => [0x10, (0x30 + y / 12) as u8, (0x50 + x / 16) as u8, 0xff],
            };
            rgba.extend(punto);
        }
    }
    let png = egui::IconData { rgba, width, height }.to_png_bytes().expect("se escribe en PNG");
    Imagen(Arc::new(png))
}

/// Lo que la persona da para enviar y hay que confirmar, o no puede salir.
fn por_confirmar(estado: &str) -> Lista {
    let archivos = |cuales: &[(&str, u64)]| {
        Oferta::Archivos(cuales.iter().map(|(n, t)| archivos::Archivo { nombre: (*n).into(), tamano: *t }).collect())
    };
    let fotos = [("Playa.jpg", 4_200_000), ("Recibo.jpg", 3_100_000), ("Pizarra.jpg", 5_100_000)];
    let muchas: Vec<String> = (1..=18).map(|n| format!("IMG_20271226_1504{n:02}.jpg")).collect();
    let varios: Vec<(&str, u64)> = muchas
        .iter()
        .map(|n| (n.as_str(), 6_100_000))
        .chain([("Presupuesto.pdf", 2_400_000), ("Acta.docx", 300_000), ("Paseo.mp4", 86_000_000)])
        .collect();
    let texto = |texto: &str, privado| Oferta::Texto { texto: texto.into(), privado };
    let oferta = match estado {
        "enviafotos" => archivos(&fotos),
        "enviamuchos" => archivos(&varios),
        "enviaprograma" => archivos(&[("ajustes.apk", 2_100_000)]),
        "enviafuera" => archivos(&fotos[..2]),
        "enviaenlace" | "enviaurl" => Oferta::Enlace("https://www.youtube.com/watch?v=a1B2c3D4e5F".into()),
        "enviatexto" => texto("Comprar cables HDMI, dos regletas y pilas AA para el mando de la sala.", false),
        "enviaclave" => texto("muestra-sin-valor", true),
        _ => archivos(&[("Captura.png", 1_800_000)]),
    };
    let fuera = |nombre: &str, por| Fuera { nombre: nombre.into(), por };
    let nada = |nombre, por| vec![fuera(nombre, por)];
    let fuera = match estado {
        "enviafuera" => vec![
            fuera("Viajes", PorQue::Carpeta),
            fuera("Juego.lnk", PorQue::AccesoDirecto),
            fuera("Página.url", PorQue::EsEnlace),
            fuera("Consola.lnk", PorQue::AccesoDirecto),
        ],
        "noescarpeta" => nada("Viajes", PorQue::Carpeta),
        "noesacceso" => nada("Juego.lnk", PorQue::AccesoDirecto),
        "noesenlace" => nada("Página.url", PorQue::EsEnlace),
        "noestipo" => nada("Mar.theme", PorQue::EsteTipo),
        "noesleido" => nada("Playa.jpg", PorQue::NoSeLeyo),
        "noesgrande" => nada("Vacaciones.mp4", PorQue::MuyGrande),
        "noespeso" => nada("", PorQue::PesanMucho),
        "noescien" => nada("", PorQue::Demasiados),
        "noesclave" => nada("", PorQue::ClaveLarga),
        "noesnada" => nada("", PorQue::NadaCopiado),
        "noesocupado" => nada("", PorQue::PortapapelesOcupado),
        _ => Vec::new(),
    };
    Lista {
        oferta: (!estado.starts_with("noes")).then(|| Arc::new(oferta)),
        fuera: Arc::new(fuera),
        captura: (estado == "enviacaptura").then(captura),
        de_url: estado == "enviaurl",
        para: None,
    }
}

/// Lo que dice el pie mientras va, y cómo acaba.
fn en_el_pie(estado: &str, v: &mut Vista) {
    let Some(par) = v.huella else { return };
    // Con `llega` delante, es del celular a la PC.
    let sale = !estado.starts_with("piellega");
    let nombres = match estado {
        "piellegaantivirus" | "piellegaprograma" | "piellegaquitado" | "piellegasinmarca" => vec!["ajustes.exe"],
        "piellegaotro" => vec!["Presupuesto de la obra.pdf"],
        "piellegarepetido" => vec!["Playa.jpg"],
        "piemitad" => vec!["Playa.jpg"; 100],
        _ => vec!["Playa.jpg", "Recibo.jpg", "Pizarra.jpg"],
    };
    let todos = nombres.len();
    let fin = |con| Fase::Fin(Final::Contesto(con));
    let fase = match estado {
        "pieacepta" => Fase::Esperando,
        "pieenviando" | "pielento" | "piecerrar" => Fase::Pasando(0),
        "piellegando" => Fase::Pasando(2),
        "piellegaantivirus" => Fase::Guardando(0),
        "pienadie" | "piellegaquiso" => fin(Respuesta::NadieContesto),
        "pierechazo" => fin(Respuesta::Rechazado),
        "pienoalavista" => fin(Respuesta::NoALaVista),
        "pieocupado" => fin(Respuesta::Ocupado),
        "pienorecibe" => fin(Respuesta::NoRecibo),
        "pieenpausa" => fin(Respuesta::EnPausa(600)),
        "piesinespacio" => fin(Respuesta::SinEspacio(2_100_000_000)),
        "piecorte" | "piemitad" => Fase::Fin(Final::SinAvance),
        "piecancelaron" => Fase::Fin(Final::Cancelado { por_mi: false }),
        "pieotro" => Fase::Fin(Final::Corte(Some(Corte::Reemplazado))),
        _ => Fase::Fin(Final::Listo),
    };
    let mut resultados = vec![None; todos];
    match estado {
        "piemitad" => resultados[..62].fill(Some(Resultado::Guardado)),
        "piellegaquitado" => resultados.fill(Some(Resultado::Antivirus)),
        "piellegasinmarca" => resultados.fill(Some(Resultado::SinProteger)),
        "piellegasindejar" => resultados.fill(Some(Resultado::NoLoDejo)),
        "piellegalleno" => resultados.fill(Some(Resultado::SinEspacio)),
        "piesinleer" => resultados.fill(Some(Resultado::NoSeLeyo)),
        _ if fase == Fase::Fin(Final::Listo) => resultados.fill(Some(Resultado::Guardado)),
        _ => {}
    }
    if estado == "piealgunos" {
        resultados[2] = Some(Resultado::Fallo);
    }
    let por_repetir = match estado {
        "pienadie" | "pienoalavista" | "pieocupado" | "piecorte" | "piesinleer" => 3,
        "piealgunos" => 1,
        "piemitad" => 38,
        _ => 0,
    };
    let envio = envios::Vista {
        n: 1,
        par,
        sale,
        oferta: Arc::new(Oferta::Archivos(
            nombres.iter().map(|n| archivos::Archivo { nombre: (*n).into(), tamano: 4_000_000 }).collect(),
        )),
        prohibidos: 0,
        aceptados: (1 << todos) - 1,
        fase,
        resultados,
        van: if estado == "piellegando" { 64 } else { 42 },
        total: 100,
        por_segundo: 0,
        lento: estado == "pielento",
        queda: None,
    };
    let otro = match estado {
        "piellegaotro" => Some("Presupuesto de la obra (2).pdf"),
        "piellegarepetido" => Some("Playa (2).jpg"),
        _ => None,
    };
    let nombres = otro.map(|n| (0, n.to_string())).into_iter().collect();
    v.envio.envio = Some(EnMarcha { envio, para_contestar: None, nombres, antes: (0, 0), por_repetir });
}

/// Dónde toca la mano: el botón del pie, «Ver la lista» o el «Ver» de la clave.
fn toca_en(estado: &str) -> Option<egui::Pos2> {
    match estado {
        "enviacaja" | "enviacaja130" | "enviacajatuya" => Some(egui::pos2(548.0, 470.0)),
        "enviamuchoslista" => Some(egui::pos2(90.0, 288.0)),
        "enviaclaveabierta" => Some(egui::pos2(385.0, 248.0)),
        _ => None,
    }
}

/// La ventana con lo que haría la mano: tocar algo o tenerlo cogido encima.
struct ConMano {
    ventana: Ventana,
    estado: String,
    desde: Instant,
    tocado: u8,
}

impl eframe::App for ConMano {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.ventana.clear_color(visuals)
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.ventana.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.ventana.ui(ui, frame);
    }

    /// Las teclas de copiar no se atienden: la muestra no lee el portapapeles.
    fn raw_input_hook(&mut self, _: &egui::Context, entrada: &mut egui::RawInput) {
        // Lo pedido sale a los 2 s.
        if self.desde.elapsed() < Duration::from_millis(2500) {
            return;
        }
        if self.estado.starts_with("enviasuelta") {
            let path = Some(std::env::temp_dir().join("rustwaves-muestra").join("Vacaciones.mp4"));
            entrada.hovered_files = vec![HoveredFile { path, ..Default::default() }];
        } else if let Some(pos) = toca_en(&self.estado).filter(|_| self.tocado < 3) {
            // Ahí, y después lejos.
            let boton = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            entrada.events = match self.tocado {
                0 => vec![Event::PointerMoved(pos), boton(true)],
                1 => vec![boton(false)],
                _ => vec![Event::PointerGone],
            };
            self.tocado += 1;
        }
    }
}

fn pasar_a(estado: &str, v: &mut Vista, mezcla: &Mezcla) {
    let suyo = estado.trim_end_matches("130").trim_end_matches("tuya");
    v.envio.no_salio = match suyo {
        "nosaleconexion" => Some(NoSale::SinConexion),
        "nosaleviejo" => Some(NoSale::NoSabe),
        "nosaleocupado" => Some(NoSale::Ocupado),
        _ => None,
    };
    if suyo.starts_with("noes") || suyo.starts_with("envia") && !["enviacaja", "enviasuelta"].contains(&suyo) {
        v.envio.lista = Some(por_confirmar(suyo.trim_end_matches("lista").trim_end_matches("abierta")));
        return;
    }
    if suyo == "esperaenvio" {
        return en_el_pie("pieenviando", v);
    }
    if suyo.starts_with("pie") {
        return en_el_pie(suyo, v);
    }
    if estado.starts_with("quiere") || estado.starts_with("deja") && !estado.starts_with("dejade") {
        return llega_un_envio(estado.trim_end_matches("130"), v);
    }
    match estado {
        "dejadeoir" => (v.parlante, v.oido) = (false, false),
        "dejadellegar" => v.llegada = Llegada::Cortado,
        "bateria" | "celularesbateria" => v.bateria = Some((62, false)),
        "cargando" | "celularescargando" => v.bateria = Some((62, true)),
        "bateriabaja" | "celularesbaja" => v.bateria = Some((15, false)),
        "bateriaynombre" | "celularesynombre" => {
            v.bateria = Some((100, false));
            if let Some(ficha) = v.huella.and_then(|h| v.fichas.get_mut(&h)) {
                ficha.nombre = "Celular de Ana María con un nombre larguísimo".into();
            }
        }
        "aparatouno" => {
            v.bateria = Some((84, true));
            v.aparatos = vec![Bateria { cargando: true, ..unido(Unido::Reloj, "Galaxy Fit3", 78) }];
        }
        "aparatosdos" => {
            (v.bateria, v.falta) = (Some((84, true)), Some(Falta { minutos: 140, estimado: false }));
            let estuche = Some(Estuche { carga: 100, cargando: true });
            let falta = Some(Falta { minutos: 15, estimado: true });
            v.aparatos = vec![
                Bateria { estuche, ..unido(Unido::Audifonos, "Galaxy Buds Core", 100) },
                Bateria { cargando: true, falta, ..unido(Unido::Reloj, "Galaxy Fit3", 86) },
            ];
        }
        "aparatoscuatro" => {
            v.bateria = Some((62, false));
            let estuche = Some(Estuche { carga: 40, cargando: false });
            v.aparatos = vec![
                Bateria { estuche, ..unido(Unido::Audifonos, "Audífonos de Ana María con un nombre larguísimo", 9) },
                Bateria { hace: 180, ..unido(Unido::Reloj, "Galaxy Fit3", 71) },
                unido(Unido::Mouse, "Mouse M650", 45),
                Bateria { carga: None, ..unido(Unido::Mando, "Mando de la sala", 0) },
            ];
        }
        // Los dibujos que faltan.
        "aparatosotros" => {
            v.aparatos = vec![
                unido(Unido::Teclado, "Teclado", 55),
                unido(Unido::Lapiz, "Lápiz", 100),
                unido(Unido::Otro, "Otro", 30),
            ];
        }
        "mudo" | "menumudo" => mezcla.fijar_modo(Modo::Silenciado),
        "prueba" => mezcla.fijar_modo(Modo::Prueba),
        "apagado" => v.mic = Mic::Apagado,
        "cablemic" => v.usado = Some((Clase::Cable, false, String::new())),
        "bluetooth" => v.usado = Some((Clase::Bluetooth, false, "Audífonos de sala de Ana María".into())),
        "respaldo" => v.usado = Some((Clase::Celular, true, String::new())),
        "llamada" => v.mic = Mic::Llamada,
        "cable" => v.cable = false,
        "fuera" => (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado),
        "perdida" => (v.conexion, v.mic) = (Conexion::Perdida, Mic::Apagado),
        "mudada" | "perdidabusca" | "mudada150" | "perdidabusca150" => {
            // Con un celular que busca solo a la PC.
            let version = Version { mayor: 0, menor: 6, parche: 4 };
            v.equipo = Some(Some(Equipo { version, capacidades: 0, android: 0 }));
            v.conexion = if estado.starts_with("mudada") { Conexion::Mudada } else { Conexion::Perdida };
            (v.mic, v.con_nombre) = (Mic::Apagado, true);
        }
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
        "conecta" => (v.conexion, v.cable) = (Conexion::Esperando, false),
        "conectabien" => v.conexion = Conexion::Esperando,
        // «Conectar por cable»: sin cable, con él y sin celular, y conectado.
        "porcable" => (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado),
        "porcablecodigo" => {
            (v.conexion, v.mic, v.direccion) = (Conexion::Esperando, Mic::Apagado, "10.0.0.2:47800".parse().ok());
            v.invitacion = Some(invitacion());
        }
        "porcablepublica" => {
            (v.conexion, v.mic, v.direccion) = (Conexion::Esperando, Mic::Apagado, "10.0.0.2:47800".parse().ok());
        }
        "porcablelisto" => v.direccion = "10.0.0.2:47800".parse().ok(),
        "ninguno" | "menunadie" => (v.conocidos, v.huella, v.conexion) = (Vec::new(), None, Conexion::Esperando),
        // El parlante: sonando, o pedido sin que el celular lo confirme.
        "suena" => (v.parlante, v.oido) = (true, true),
        "menuoye" => (v.parlante, v.oido, v.mic) = (true, true, Mic::Apagado),
        "abre" => (v.parlante, v.mic) = (true, Mic::Apagado),
        // «Por app»: con una elegida, sin elegir y sin nada sonando.
        "porapp" | "porappsin" | "porappnada" | "porappmas" | "porappcuatro" => {
            (v.parlante, v.oido) = (true, true);
            let app = |id, nombre: &str, nivel| (App { id, elegida: false, nombre: nombre.into() }, nivel);
            let mut apps = vec![app(1, "foobar2000", 0.4), app(2, "Google Chrome", 0.15), app(3, "Discord", 0.0)];
            if estado == "porappmas" {
                apps.extend([app(4, "Spotify", 0.3), app(5, "VLC", 0.0), app(6, "Steam", 0.2)]);
            }
            if estado == "porappcuatro" {
                apps.push(app(4, "Spotify", 0.3));
            }
            let programas = [r"C:\Windows\explorer.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe"];
            mezcla.publicar_rutas((1..).zip(programas.map(String::from)).collect());
            mezcla.publicar_apps(if estado == "porappnada" { Vec::new() } else { apps }, Vec::new());
            let elegidas: &[u16] = match estado {
                "porapp" | "porappmas" => &[2],
                "porappcuatro" => &[1, 2, 3, 4],
                _ => &[],
            };
            mezcla.elegir(true, elegidas);
        }
        // Lo que llega del celular.
        "llegaespera" | "llega" | "llegaapps" | "llegavieja" | "negada" | "negadauna" | "cortado" | "llegasinsalida"
        | "llegamuchas" | "menumusica" => {
            v.mic = Mic::Apagado;
            v.llegada = match estado {
                "llegaespera" | "llegavieja" => Llegada::Espera,
                "negada" => Llegada::Negada(String::new()),
                "negadauna" => Llegada::Negada("Netflix".into()),
                "cortado" => Llegada::Cortado,
                _ => Llegada::Suena,
            };
            let al_dia = Equipo { version: Version::ESTA, capacidades: CAP_MUSICA_A_PC, android: 0 };
            v.equipo = Some((estado != "llegavieja").then_some(al_dia));
            if estado == "llegaapps" {
                v.fuente_musica = "Spotify, YouTube Music".into();
            }
            v.volumen_musica = 80;
            if estado == "llegasinsalida" {
                (v.sin_salida_musica, v.salida_musica) = (true, None);
            }
            if estado == "llegamuchas" {
                v.salidas_musica = (1..=7).map(|n| aparato(&format!("Salida {n}"))).collect();
                v.salida_musica = Some("Salida 7".into());
            }
        }
        // La música que suena en el celular, manejada desde aquí.
        "musica" | "musicapausa" | "musicasinvolumen" | "musicasinsaltar" | "musicaaviso" | "musicatuya"
        | "musicaapp" | "musicalarga" | "musicacien" | "musicasinondas" | "musicaondas" | "musicaondaspausa"
        | "musicasinsaber" | "musicapausasinsaber" | "musicacallo" | "menusuena" | "menupausa" | "menusinsaltar"
        | "menuapp" | "menusinsaber" | "menularga" => {
            (v.mic, v.por_cable) = (Mic::Apagado, estado == "musicaaviso");
            if estado == "musicasinvolumen" {
                (v.llegada, v.volumen_musica) = (Llegada::Suena, 80);
            }
            let salta = !estado.ends_with("sinsaltar");
            let suena = !estado.contains("pausa") && estado != "musicacallo";
            let volumen = if estado == "musicacien" { 100 } else { 60 };
            v.manejada = Manejada::Hay(Mandos {
                suena,
                pausa: true,
                anterior: salta,
                siguiente: salta,
                volumen: (estado != "musicasinvolumen").then_some(volumen),
                pasos: 15,
                ondas: !matches!(estado, "musicasinondas" | "musicasinsaber" | "musicapausasinsaber" | "musicacallo"),
                callo: estado == "musicacallo",
            });
            let (titulo, artista, programa, dura) = match estado {
                "musicaapp" | "menuapp" => ("", "", "YouTube", 0),
                "musicaondas" | "musicaondaspausa" => ("Marea alta", "Los Faros", "Spotify", 0),
                "musicalarga" | "menularga" => (
                    "La noche en que apagamos todas las luces del puerto",
                    "Orquesta Imaginaria del Malecón",
                    "YouTube Music",
                    5_054_000,
                ),
                _ => ("Marea alta", "Los Faros", "Spotify", 221_000),
            };
            let sabida = !estado.ends_with("sinsaber") && estado != "musicacallo";
            v.cancion = sabida.then(|| {
                let (programa, titulo, artista) = (programa.into(), titulo.into(), artista.into());
                let (va, id) = (dura / 5 * 2, 1);
                Arc::new(Cancion::nueva(Medio { id, suena, va, dura, programa, titulo, artista, ..Medio::default() }))
            });
        }
        "musicanada" => (v.mic, v.manejada) = (Mic::Apagado, Manejada::NadaSuena),
        "musicaapagada" => (v.mic, v.manejada) = (Mic::Apagado, Manejada::Apagada),
        "musicavieja" => (v.mic, v.manejada) = (Mic::Apagado, Manejada::DeAntes),
        // La primera vez, y «Cómo configurarlo» en sus otras dos caras.
        "emparejarsinred" => (v.invitacion, v.sin_red) = (Some(invitacion()), true),
        "ayudapar" => (v.parlante, v.oido, v.mic) = (true, true, Mic::Apagado),
        "ayudados" => (v.parlante, v.oido) = (true, true),
        _ => {}
    }
}

/// Algo parecido a una voz: un tono con armónicos que sube y baja.
fn sonar(mezcla: &Mezcla) {
    let mut n = 0u64;
    let mut bandas = Bandas::default();
    loop {
        let trozo: [f32; 480] = std::array::from_fn(|i| {
            let s = (n + i as u64) as f32 / 48_000.0;
            let fuerza = 0.25 + 0.2 * (s * 2.3 * TAU).sin();
            fuerza * ((140.0 * TAU * s).sin() + 0.5 * (420.0 * TAU * s).sin() + 0.2 * (2600.0 * TAU * s).sin())
        });
        n += 480;
        // Las ondas del parlante, medidas de este mismo sonido, y las de las apps.
        let medida = bandas.medir(trozo);
        mezcla.anotar_ondas(medida, bandas.ritmos(), &[1, 2, 3, 4].map(|app| (app, medida)));
        cerrojo(&mezcla.muestras).anotar(&trozo, audio::FRECUENCIA);
        thread::sleep(Duration::from_millis(10));
    }
}

/// Una pantalla del instalador quieta, para mirarla.
#[cfg(windows)]
struct Foto(instalar::Estado);

#[cfg(windows)]
impl instalar::Obra for Foto {
    fn hay_cable(&self) -> bool {
        false
    }
    fn estado(&self) -> instalar::Estado {
        self.0.clone()
    }
    fn ordenar(&self, _: instalar::Orden) {}
}

#[cfg(windows)]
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
    let pestana = match args.next().as_deref() {
        Some("senal") => Pestana::Senal,
        Some("parlante") => Pestana::Parlante,
        _ => Pestana::Voz,
    };
    let idioma = args.next().unwrap_or_else(|| "es".into());
    #[cfg(windows)]
    if let Some(cual) = estado.strip_prefix("i-") {
        return instalador(cual, &idioma);
    }

    const TUYA: &str = "parte=titulos,Verdana,0,700,\nparte=subtitulos,Verdana,0,,\nparte=texto,Verdana,0,,\n\
        parte=notas,Verdana,0,,cursiva\nparte=codigos,Courier New,0,,\n";
    let letras = match estado.as_str() {
        "partescambiada" => "estilo=serifa\nparte=titulos,,1,,cursiva\nparte=notas,Arial,1,700,cursiva\n",
        "letrasgrande" => "tamano=130\n",
        "letrastuya" | "musicatuya" => TUYA,
        "letrasguardada" | "partesguardada" => &format!("{TUYA}en-su-lugar=equipo\n"),
        "letrasserifa" => "estilo=serifa\n",
        "mudada150" | "perdidabusca150" => "tamano=150\n",
        _ if estado.ends_with("130") => "tamano=130\n",
        _ if estado.ends_with("tuya") => TUYA,
        _ => "",
    };
    // Ajustes aparte, para no tocar los de la persona.
    let carpeta = std::env::temp_dir().join("rustwaves-muestra");
    let _ = std::fs::create_dir_all(&carpeta);
    let _ = std::fs::write(carpeta.join("ajustes.txt"), format!("idioma={idioma}\n{letras}"));

    let salidas = if idioma == "en" { SALIDAS_EN } else { SALIDAS };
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
        salidas_musica: salidas.map(aparato).into(),
        salida_musica: Some(salidas[0].into()),
        ..Vista::default()
    }));
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    if let Some(como) = args.next() {
        let captura = if como.contains("cruda") { Captura::SinTratar } else { Captura::Limpia };
        let (limpiar, lejos) = (como == "limpia", como.contains("lejos"));
        mezcla.ajustar(Voz { captura, limpiar, lejos, ..Voz::default() }, CAPTURA | LIMPIAR | LEJOS);
    }
    mezcla.fijar_senal(3);
    mezcla.fijar_cable(true);
    // Sin celular que mida las ondas de su música, valen las de aquí.
    mezcla.fijar_llega_musica(true);
    let suya = mezcla.clone();
    thread::spawn(move || sonar(&suya));

    let hoja = match estado.as_str() {
        "portada" | "portadanueva" => Some(Hoja::Portada),
        "comosuena" => Some(Hoja::Voz),
        "ruido" => Some(Hoja::Ruido),
        "fino" => Some(Hoja::Fino),
        "efectos" => Some(Hoja::Efectos),
        "conexion" => Some(Hoja::Conexion),
        "ventana" => Some(Hoja::Ventana),
        "atajo" => Some(Hoja::Atajo),
        "letras" | "letrasgrande" | "letrasserifa" | "letrastuya" | "letrasguardada" => Some(Hoja::Letras),
        "partes" | "partescambiada" | "partesguardada" => Some(Hoja::Partes),
        "otrafuente" => Some(Hoja::OtraFuente),
        _ => None,
    };
    let novedad = buscada(&estado);
    let en_acerca =
        ["acerca", "nueva", "aldia", "buscando", "sincomprobar", "bajando", "instalando", "hecho", "volvio", "esperaenvio"]
            .contains(&estado.as_str());
    // Si se pide la lista, y por cuál se pregunta.
    let lista = match estado.as_str() {
        "celulares" | "noguardo" | "noolvido" | "ninguno" | "celularesbateria" | "celularescargando" | "celularesbaja"
        | "celularesynombre" | "aparatouno" | "aparatosdos" | "aparatoscuatro" | "aparatosotros" => Some(None),
        "preguntar" => Some(Some(otro)),
        _ => None,
    };

    let estado_inicial = estado.clone();
    let mut opciones = como_abrir();
    opciones.viewport = opciones.viewport.with_always_on_top();
    if estado.ends_with("150") {
        let mide = opciones.viewport.inner_size.expect("tiene medida") * 1.5;
        opciones.viewport = opciones.viewport.with_inner_size(mide).with_min_inner_size(mide).with_max_inner_size(mide);
    }
    let fuente = Box::new(Mentira { vista: vista.clone(), mezcla: mezcla.clone() });
    eframe::run_native(
        "RustWaves",
        opciones,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            thread::spawn(move || {
                // El menú se cierra en cuanto algo le quita el teclado: va sin espera.
                if !estado.starts_with("menu") {
                    thread::sleep(Duration::from_secs(2));
                }
                let antes = match estado.as_str() {
                    "dejadeoir" => Some("suena"),
                    "dejadellegar" => Some("llega"),
                    _ => None,
                };
                if let Some(antes) = antes {
                    pasar_a(antes, &mut cerrojo(&vista), &mezcla);
                    ctx.request_repaint_of(ViewportId::ROOT);
                    thread::sleep(Duration::from_secs(3));
                }
                pasar_a(&estado, &mut cerrojo(&vista), &mezcla);
                ctx.request_repaint_of(ViewportId::ROOT);
                if estado.starts_with("piecerrar") {
                    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                }
            });
            let mut ventana = Ventana::nueva(cc, fuente, carpeta, pestana).con_busqueda(Box::new(Buscada(novedad)));
            if en_acerca {
                ventana = ventana.en_acerca();
            }
            if ["conecta", "conectabien", "conectado"].contains(&estado_inicial.as_str()) {
                let sistema = Sana { regla: estado_inicial != "conecta", publica: false };
                ventana = ventana.en_conecta().con_sistema(Arc::new(sistema));
            }
            if estado_inicial.starts_with("porcable") {
                let es_usb: fn(IpAddr) -> bool =
                    if estado_inicial == "porcable" { |_| false } else { |_| true };
                let sistema = Sana { regla: true, publica: estado_inicial == "porcablepublica" };
                ventana = ventana.en_cable(es_usb).con_sistema(Arc::new(sistema));
            }
            // Si llega algo, cambia sola; en estos hay que ponerla.
            if ["llegaespera", "llegavieja", "cortado"].contains(&estado_inicial.as_str()) {
                ventana = ventana.mirando_al_celular();
            }
            if estado_inicial.starts_with("ayuda") {
                ventana = ventana.en_ayuda();
            }
            #[cfg(windows)]
            if estado_inicial.starts_with("menu") {
                ventana = ventana.con_el_menu(pc::bandeja::lugar((1000, 800)));
            }
            if toca_en(&estado_inicial).is_some() || estado_inicial.starts_with("enviasuelta") {
                return Ok(Box::new(ConMano { ventana, estado: estado_inicial, desde: Instant::now(), tocado: 0 }));
            }
            Ok(Box::new(match (hoja, lista) {
                (Some(hoja), _) => ventana.en_ajustes(hoja),
                (None, Some(preguntando)) => ventana.en_celulares(preguntando),
                (None, None) => ventana,
            }))
        }),
    )
}
