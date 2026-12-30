//! La ventana con datos de mentira, para revisar el dibujo sin celular ni red:
//! `cargo run -p pc --example muestra -- [ESTADO] [voz|senal|parlante] [es|en] [cruda|limpia|lejos|lejoscruda]`
//!
//! Las ventanas del instalador (solo en Windows), con `i-elegir`, `i-bajando`,
//! `i-cable`, `i-listo`, `i-falta` e `i-quitar`: no instalan ni quitan nada.
//!
//! Siempre empieza hablando y a los 2 s pasa al estado pedido, así se ve
//! también el apagado de la onda. `emparejar` y `emparejarsinred` son la
//! primera vez. Cuando alguien lee el código: `numero`, `numerodos` (con dos cifras
//! puestas), y `numeromal2` y `numeromal1` (a los 3 s, uno equivocado, con dos intentos
//! por delante o uno); y si no entró, `noentro`, `noentrotres`, `noentrotiempo` y
//! `noentrovieja`, sin ningún celular en la lista. `ayuda`, `ayudapar` y `ayudados`, «Cómo configurarlo» (con
//! `cable` se abre sola), y `conecta`, `conectabien` y `conectado`, «¿No
//! conecta?» (con un problema; con todo bien, que a los 10 s dice qué mirar; y
//! ya conectado). `porcable`, `porcablecodigo`, `porcablepublica` y
//! `porcablelisto`, «Conectar por cable». Los estados `celulares`,
//! `preguntar`, `noguardo` y `ninguno` abren la lista de celulares; `portada`,
//! `comosuena`, `ruido`, `fino`, `efectos`, `conexion`, `ventana`, `atajo`, `letras`, `partes` y `otrafuente`,
//! los ajustes (`letrasserifa`, `letrasgrande`, `letrastuya`, `letrasguardada`, `partescambiada` y `partesguardada`, con otra letra;
//! `atajopuestas`, con las dos combinaciones, y `atajotuyas`, si las de enviar son las del silencio)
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
//! `piellegarepetido`, `piellegaotro`, `piellegaalgunos`, `piellegacopiado`,
//! `piellegasincopiar`, `piellegaprograma`, `piellegaquitado`, `piellegasinmarca`,
//! `piellegasindejar`, `piellegalleno` y `piellegaquiso`. Lo que ni sale:
//! `nosaleconexion`, `nosaleviejo`, `nosaleocupado`, `noescarpeta`, `noesacceso`,
//! `noesenlace`, `noestipo`, `noesleido`, `noesgrande`, `noespeso`, `noescien`,
//! `noesclave`, `noesnada` y `noesocupado`. Con un envío a medias,
//! cerrar (`piecerrar`) o actualizar (`esperaenvio`). Con `tuya` detrás, con una
//! letra más ancha.
//!
//! Sin conexión: lo cogido encima (`enviasueltasin`), la caja (`enviacajasin`) y lo que
//! espera al celular (`pieespera`, `pieesperaotro` con otro conectado, `pievencio`,
//! `pieyaespera` y, al cerrar, `piecerrarespera`).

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
use enlace::sesion::{Corte, INTENTOS, NoEntro, Quiere};
use enlace::voz::{CAPTURA, Captura, LEJOS, LIMPIAR, Voz};
use pc::conecta::{Categoria, Cortafuegos, PRIVADO, Red, Regla, Sistema, UDP};
use pc::envio::{Captura as Imagen, EnEspera, EnMarcha, Fuera, Lista, PorQue};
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
            // Lo de «Enviar» y lo del número se enseña fijo.
            Orden::Envio(_) | Orden::Numero(..) | Orden::NoEsMio(_) | Orden::Salir => {}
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
    if ["piealgunos", "piellegaalgunos"].contains(&estado) {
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
    v.envio.copiado = match estado {
        "piellegacopiado" => Some(true),
        "piellegasincopiar" => Some(false),
        _ => None,
    };
}

/// Lo que se suelta o se elige sin conexión, y lo que espera a su celular.
fn sin_conexion(estado: &str, v: &mut Vista) {
    let Some(par) = v.huella else { return };
    (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
    v.envio.no_se_puede = Some(NoSale::SinConexion);
    if estado.starts_with("envia") {
        return;
    }
    v.envio.espera = Some(EnEspera { par, vencido: estado == "pievencio", conectado: false });
    match estado {
        "pieesperaotro" => {
            v.conexion = Conexion::Conectado;
            v.huella = v.conocidos.iter().copied().find(|h| *h != par);
        }
        "pieyaespera" => v.envio.no_salio = Some(NoSale::Ocupado),
        _ => {}
    }
}

/// Dónde toca la mano: el botón del pie, «Ver la lista» o el «Ver» de la clave.
fn toca_en(estado: &str) -> Option<egui::Pos2> {
    match estado {
        "enviacaja" | "enviacaja130" | "enviacajatuya" | "enviacajasin" => Some(egui::pos2(548.0, 470.0)),
        "enviamuchoslista" => Some(egui::pos2(90.0, 288.0)),
        "enviaclaveabierta" => Some(egui::pos2(385.0, 248.0)),
        "atajotuyas" => Some(egui::pos2(726.0, 354.0)),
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
        if self.estado == "numerodos" {
            if self.tocado == 0 {
                entrada.events.push(Event::Text("48".into()));
                self.tocado = 1;
            }
        } else if self.estado.starts_with("enviasuelta") {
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
    match suyo {
        "enviasueltasin" | "enviacajasin" | "pieespera" | "pieesperaotro" | "pievencio" | "pieyaespera"
        | "piecerrarespera" => return sin_conexion(suyo, v),
        _ => {}
    }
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
        "numero" | "numerodos" => {
            let vence = Instant::now() + Duration::from_secs(51);
            v.pregunta = Some(Quiere { n: 1, nombre: "Galaxy S26 Ultra".into(), vence, quedan: INTENTOS });
        }
        "numeromal2" | "numeromal1" => {
            if let Some(quien) = &mut v.pregunta {
                quien.quedan = if estado == "numeromal2" { 2 } else { 1 };
            }
        }
        "noentro" | "noentrotres" | "noentrotiempo" | "noentrovieja" => {
            (v.conocidos, v.huella, v.conexion) = (Vec::new(), None, Conexion::Esperando);
            v.invitacion = Some(invitacion());
            v.no_entro = Some(match estado {
                "noentrotres" => NoEntro::Tres,
                "noentrotiempo" => NoEntro::Tiempo,
                "noentrovieja" => NoEntro::Anterior,
                _ => NoEntro::NoEsMio,
            });
        }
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
    let mut args = std::env::args().skip(1).peekable();
    #[cfg(windows)]
    let medida = args.next_if(|a| a == "medir").map(|_| medir::pedido(&mut args));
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
    let ajustes = match estado.as_str() {
        "atajopuestas" => "atajo=1\nteclas=3+77\nenvia=1\nteclas_enviar=3+67\n",
        "atajotuyas" => "atajo=1\nteclas=3+77\nenvia=0\nteclas_enviar=3+77\n",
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
    #[cfg(windows)]
    let carpeta = medida.as_ref().map_or(carpeta, |m| m.carpeta.join("datos"));
    let _ = std::fs::create_dir_all(&carpeta);
    let _ = std::fs::write(carpeta.join("ajustes.txt"), format!("idioma={idioma}\n{ajustes}"));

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
    thread::spawn(move || {
        #[cfg(windows)]
        medir::soy_la_voz();
        sonar(&suya)
    });

    let hoja = match estado.as_str() {
        "portada" | "portadanueva" => Some(Hoja::Portada),
        "comosuena" => Some(Hoja::Voz),
        "ruido" => Some(Hoja::Ruido),
        "fino" => Some(Hoja::Fino),
        "efectos" => Some(Hoja::Efectos),
        "conexion" => Some(Hoja::Conexion),
        "ventana" => Some(Hoja::Ventana),
        "atajo" | "atajopuestas" | "atajotuyas" => Some(Hoja::Atajo),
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
    // La que mide no le quita el teclado a nadie.
    #[cfg(windows)]
    if medida.is_some() {
        medir::subir_lo_pedido();
        opciones.viewport = opciones.viewport.with_active(false).with_title(medir::TITULO);
    }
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
                    "numeromal2" | "numeromal1" => Some("numero"),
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
            let ventana = match (hoja, lista) {
                (Some(hoja), _) => ventana.en_ajustes(hoja),
                (None, Some(preguntando)) => ventana.en_celulares(preguntando),
                (None, None) => ventana,
            };
            let con_mano = estado_inicial.starts_with("enviasuelta") || estado_inicial == "numerodos";
            if con_mano || toca_en(&estado_inicial).is_some() {
                return Ok(Box::new(ConMano { ventana, estado: estado_inicial, desde: Instant::now(), tocado: 0 }));
            }
            #[cfg(windows)]
            if let Some(pedido) = medida {
                return Ok(Box::new(medir::Medida::nueva(ventana, pedido, cc.egui_ctx.clone())));
            }
            Ok(Box::new(ventana))
        }),
    )
}

/// El modo de medir, apagado si no se pide:
/// `muestra medir QUE:VECES CARPETA [ESTADO] [voz|senal|parlante] [es|en]`, y
/// `muestra medir carga HILOS SEGUNDOS`. Lo usa `laboratorio/medir/ventana.ps1`.
///
/// Los gestos llegan como mensajes de Windows puestos en la cola de SU ventana: el
/// ratón, el teclado y el portapapeles de la persona no se tocan. Las horas son las
/// del contador del equipo, el mismo que lee el guion.
#[cfg(windows)]
mod medir {
    use std::collections::VecDeque;
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Condvar, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use eframe::egui::{self, Event};
    use pc::atajo::{Cartel, Cual, Teclas};
    use pc::cerrojo;
    use pc::ventana::{Estado, Evento, ParaIsla, Reloj, Ventana};
    use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetCurrentThreadId, GetProcessTimes, SetThreadPriority,
        THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_TIME_CRITICAL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, EnumThreadWindows, GWLP_WNDPROC, GetWindowTextW, MA_NOACTIVATE, PostMessageW,
        SetWindowLongPtrW, WM_APP, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
        WM_MOUSEFIRST, WM_MOUSELAST, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SHOWWINDOW, WNDPROC,
    };
    use windows::core::BOOL;

    /// Con otro título, nada la confunde con el programa abierto.
    pub const TITULO: &str = "RustWaves, copia que mide";
    const WM_MOUSELEAVE: u32 = 0x02A3;
    /// Se lo manda la ventana al enseñarse: cuando le llega, el primer cuadro ya salió.
    const YA_SALIO: u32 = WM_APP + 0x57;
    /// La carga no dura más, se pida lo que se pida.
    const TOPE_CARGA: u64 = 60;
    /// Ni la copia que mide, aunque se corte el guion.
    const TOPE: Duration = Duration::from_secs(90);
    /// Lo más que se espera a que un gesto acabe en un cuadro.
    const PACIENCIA: Duration = Duration::from_secs(3);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(cuenta: *mut i64) -> i32;
        fn QueryPerformanceFrequency(por_segundo: *mut i64) -> i32;
    }

    fn reloj() -> i64 {
        let mut n = 0;
        // SAFETY: solo escribe en `n`.
        unsafe { QueryPerformanceCounter(&mut n) };
        n
    }

    fn por_segundo() -> i64 {
        let mut n = 0;
        // SAFETY: solo escribe en `n`.
        unsafe { QueryPerformanceFrequency(&mut n) };
        n
    }

    #[derive(Clone, Copy, Default)]
    struct Cuadro {
        /// Cuándo le pidió Windows el cuadro, y cuándo acabó de presentarlo.
        entra: i64,
        sale: i64,
        /// Cuándo recogió lo que había llegado, y cuándo acabó de armar la página.
        recoge: i64,
        armado: i64,
        /// Lo que dice `eframe` que trabajó, sin esperar a la pantalla.
        cpu: Option<f32>,
        /// Fuera de lo corriente, sin que Windows lo pida: no se sabe cuándo se presentó.
        directo: bool,
    }

    struct Gesto {
        que: &'static str,
        enviado: i64,
        recibido: i64,
        cuadro: Option<usize>,
    }

    struct Marcas {
        ventana: isize,
        original: isize,
        cuadros: Vec<Cuadro>,
        abierto: Option<usize>,
        gestos: Vec<Gesto>,
        /// Lo puesto en la cola que aún no llega: mensaje, sus dos datos y su gesto.
        esperados: VecDeque<(u32, usize, isize, usize)>,
        /// Del ratón de la persona, si pasa por encima: no se atiende.
        ajenos: u32,
        /// Lo que `egui` recibió: movimientos, ruedas, botones y letras.
        llegaron: [u32; 4],
        principal: i64,
        creada: i64,
        mostrada: i64,
        primero: i64,
        hilo: u32,
    }

    static MARCAS: Mutex<Marcas> = Mutex::new(Marcas {
        ventana: 0,
        original: 0,
        cuadros: Vec::new(),
        abierto: None,
        gestos: Vec::new(),
        esperados: VecDeque::new(),
        ajenos: 0,
        llegaron: [0; 4],
        principal: 0,
        creada: 0,
        mostrada: 0,
        primero: 0,
        hilo: 0,
    });
    static CAMBIO: Condvar = Condvar::new();
    static VOZ: AtomicU32 = AtomicU32::new(0);

    /// El hilo que inventa la voz: lo que gasta es de la copia, no de la ventana.
    pub fn soy_la_voz() {
        // SAFETY: no toma nada.
        VOZ.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
    }

    pub struct Pedido {
        que: String,
        veces: usize,
        pub carpeta: PathBuf,
    }

    /// Lo que va detrás de `medir`. Con `carga` calcula y termina.
    pub fn pedido(args: &mut impl Iterator<Item = String>) -> Pedido {
        cerrojo(&MARCAS).principal = reloj();
        let que = args.next().unwrap_or_default();
        let otro = args.next().unwrap_or_default();
        if que == "carga" {
            calcular(otro.parse().unwrap_or(1), args.next().and_then(|s| s.parse().ok()).unwrap_or(1));
            std::process::exit(0);
        }
        let (que, veces) = que.split_once(':').unwrap_or((&que, "1"));
        let carpeta = PathBuf::from(otro);
        if !carpeta.is_dir() {
            std::process::exit(4);
        }
        Pedido { que: que.into(), veces: veces.parse().unwrap_or(1), carpeta }
    }

    /// Hilos que solo calculan, con la prioridad de cualquiera, y con su tope.
    fn calcular(hilos: usize, segundos: u64) {
        let fin = Instant::now() + Duration::from_secs(segundos.min(TOPE_CARGA));
        let todos: Vec<_> = (0..hilos.min(64))
            .map(|n| {
                thread::spawn(move || {
                    let mut x = n as f64 + 1.5;
                    while Instant::now() < fin {
                        for _ in 0..100_000 {
                            x = std::hint::black_box((x * 1.000_1).sqrt() + 1.0);
                        }
                    }
                })
            })
            .collect();
        for hilo in todos {
            let _ = hilo.join();
        }
    }

    /// Lo que se compara va en el nombre del ejecutable: así `ventana.ps1 -Antes
    /// -Ahora` los alterna sin saber de ellos. Sin nada, va como el programa.
    /// `sinfreno`, sin lo menos que dura un cuadro, y `freno8`, con 8 ms;
    /// `sinclase`, sin subir la prioridad de todo el proceso; `sube1` y `sube2`,
    /// además, la del hilo de la ventana.
    fn lleva(que: &str) -> bool {
        std::env::current_exe().is_ok_and(|e| e.file_stem().is_some_and(|n| n.to_string_lossy().contains(que)))
    }

    /// Se llama en el hilo de la ventana, antes de crearla.
    pub fn subir_lo_pedido() {
        if !lleva("sinclase") {
            assert!(pc::prioridad::subir_el_programa(), "se puede subir");
        }
        let cuanto = if lleva("sube2") {
            THREAD_PRIORITY_HIGHEST
        } else if lleva("sube1") {
            THREAD_PRIORITY_ABOVE_NORMAL
        } else {
            return;
        };
        // SAFETY: el identificador es el de quien llama y no se cierra.
        unsafe { SetThreadPriority(GetCurrentThread(), cuanto) }.expect("se puede subir");
    }

    /// La ventana de siempre, con las horas anotadas.
    pub struct Medida {
        ventana: Ventana,
    }

    impl Medida {
        pub fn nueva(ventana: Ventana, pedido: Pedido, ctx: egui::Context) -> Medida {
            atender();
            thread::spawn(|| {
                thread::sleep(TOPE);
                std::process::exit(3);
            });
            thread::spawn(move || medir(&pedido, &ctx));
            // Con icono, como el programa: la X solo la esconde.
            let ventana = ventana.con_reloj(Box::new(Icono), false);
            // El freno es el de la ventana misma: aquí solo se cambia.
            let ventana = if lleva("sinfreno") {
                ventana.con_paso(Duration::ZERO)
            } else if lleva("freno8") {
                ventana.con_paso(Duration::from_millis(8))
            } else {
                ventana
            };
            Medida { ventana }
        }
    }

    impl eframe::App for Medida {
        fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
            self.ventana.clear_color(visuals)
        }

        fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
            {
                // Lo que se lee aquí es del cuadro de antes.
                let mut m = cerrojo(&MARCAS);
                let antes = m.abierto.unwrap_or(m.cuadros.len()).checked_sub(1);
                if let Some(antes) = antes.and_then(|n| m.cuadros.get_mut(n)).filter(|c| c.armado != 0) {
                    antes.cpu = frame.info().cpu_usage;
                }
            }
            self.ventana.logic(ctx, frame);
        }

        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            self.ventana.ui(ui, frame);
            let mut m = cerrojo(&MARCAS);
            if let Some(n) = m.abierto {
                let ahora = reloj();
                m.cuadros[n].armado = ahora;
                if m.cuadros[n].directo {
                    (m.cuadros[n].sale, m.abierto) = (ahora, None);
                }
            }
        }

        /// Las teclas de copiar no se atienden: la copia no lee el portapapeles.
        fn raw_input_hook(&mut self, _: &egui::Context, entrada: &mut egui::RawInput) {
            let mut m = cerrojo(&MARCAS);
            for evento in &entrada.events {
                match evento {
                    Event::PointerMoved(_) => m.llegaron[0] += 1,
                    Event::MouseWheel { .. } => m.llegaron[1] += 1,
                    Event::PointerButton { .. } => m.llegaron[2] += 1,
                    Event::Text(_) => m.llegaron[3] += 1,
                    _ => {}
                }
            }
            let ahora = reloj();
            match m.abierto {
                Some(n) if m.cuadros[n].recoge == 0 => m.cuadros[n].recoge = ahora,
                _ => {
                    m.cuadros.push(Cuadro { entra: ahora, recoge: ahora, directo: true, ..Cuadro::default() });
                    m.abierto = Some(m.cuadros.len() - 1);
                }
            }
        }
    }

    /// El icono junto al reloj, sin ponerlo: ni avisa, ni toma teclas, ni suena.
    struct Icono;

    impl Reloj for Icono {
        fn puesto(&self) -> bool {
            true
        }
        fn evento(&self) -> Option<Evento> {
            None
        }
        fn contar(&mut self, _: Estado, _: &str) {}
        fn avisar(&self, _: &str, _: &str) {}
        fn avisar_ya(&self, _: &str, _: &str) {}
        fn retirar_aviso(&self) {}
        fn despedirse(&self) {}
        fn atajo(&self, _: Cual, _: Option<Teclas>) -> bool {
            true
        }
        fn apretadas(&self, _: &[u16]) -> bool {
            false
        }
        fn al_frente(&self) {}
        fn hay_copiado(&self) -> bool {
            false
        }
        fn pulsada(&self) -> Option<Teclas> {
            None
        }
        fn escribe(&self, _: Teclas) -> Option<char> {
            None
        }
        fn cartel(&self, _: Cartel, _: &str) {}
        fn tono(&self, _: Cartel) {}
        fn isla(&self) -> bool {
            false
        }
        fn isla_a_la_vista(&self) -> bool {
            false
        }
        fn contar_a_la_isla(&self, _: &ParaIsla) {}
    }

    unsafe extern "system" fn hallar(ventana: HWND, hallada: LPARAM) -> BOOL {
        let mut titulo = [0u16; 64];
        // SAFETY: escribe como mucho lo que cabe en `titulo`; `hallada` es de `atender`.
        unsafe {
            let largo = GetWindowTextW(ventana, &mut titulo).max(0) as usize;
            let es = titulo[..largo].iter().copied().eq(TITULO.encode_utf16());
            if es {
                *(hallada.0 as *mut isize) = ventana.0 as isize;
            }
            (!es).into()
        }
    }

    /// Se pone delante de la ventana de este hilo, para anotar lo que le llega.
    fn atender() {
        let mut ventana = 0isize;
        // SAFETY: las llamadas son síncronas, y la ventana es de este hilo.
        unsafe {
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(hallar), LPARAM((&raw mut ventana) as isize));
            if ventana == 0 {
                std::process::exit(5);
            }
            let mut m = cerrojo(&MARCAS);
            (m.ventana, m.creada, m.hilo) = (ventana, reloj(), GetCurrentThreadId());
            m.original = SetWindowLongPtrW(HWND(ventana as *mut _), GWLP_WNDPROC, llega as *const () as isize);
        }
    }

    unsafe extern "system" fn llega(ventana: HWND, que: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let original = {
            let mut m = cerrojo(&MARCAS);
            match que {
                // Windows avisa enseguida de que el ratón de verdad no está encima.
                WM_MOUSELEAVE => return LRESULT(0),
                // Si la persona la toca, que no le quite el teclado a lo suyo.
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_MOUSEFIRST..=WM_MOUSELAST | WM_KEYDOWN | WM_KEYUP => {
                    if m.esperados.front().is_none_or(|e| (e.0, e.1, e.2) != (que, w.0, l.0)) {
                        m.ajenos += 1;
                        return LRESULT(0);
                    }
                    let (.., n) = m.esperados.pop_front().expect("hay uno");
                    m.gestos[n].recibido = reloj();
                }
                WM_SHOWWINDOW if w.0 != 0 && m.mostrada == 0 => {
                    m.mostrada = reloj();
                    // SAFETY: solo se pone en la cola.
                    let _ = unsafe { PostMessageW(Some(ventana), YA_SALIO, WPARAM(0), LPARAM(0)) };
                }
                YA_SALIO => {
                    m.primero = reloj();
                    CAMBIO.notify_all();
                    return LRESULT(0);
                }
                WM_PAINT => {
                    m.cuadros.push(Cuadro { entra: reloj(), ..Cuadro::default() });
                    m.abierto = Some(m.cuadros.len() - 1);
                }
                _ => {}
            }
            m.original
        };
        // SAFETY: es la que tenía la ventana; Windows la guarda como un número.
        let hace = unsafe { std::mem::transmute::<isize, WNDPROC>(original) };
        // SAFETY: se le pasa lo mismo que llegó.
        let dicho = unsafe { CallWindowProcW(hace, ventana, que, w, l) };
        if que == WM_PAINT {
            let mut m = cerrojo(&MARCAS);
            let sale = reloj();
            if let Some(n) = m.abierto.take() {
                if m.cuadros[n].recoge == 0 {
                    // Lo dejó para después.
                    m.cuadros.truncate(n);
                } else {
                    m.cuadros[n].sale = sale;
                    let recoge = m.cuadros[n].recoge;
                    for g in m.gestos.iter_mut().rev().take(64) {
                        if g.cuadro.is_none() && g.recibido != 0 && g.recibido <= recoge {
                            g.cuadro = Some(n);
                        }
                    }
                    CAMBIO.notify_all();
                }
            }
        }
        dicho
    }

    /// Quien toca: pone los mensajes en la cola y espera a su cuadro.
    struct Mano {
        ventana: isize,
        /// Puntos de la pantalla por unidad.
        puntos: f32,
        n: usize,
    }

    impl Mano {
        /// Pone varios seguidos y dice si el último acabó en un cuadro.
        fn mandar(&mut self, que: &'static str, mensajes: &[(u32, usize, isize)]) -> bool {
            let mut suyo = 0;
            for &(msg, w, l) in mensajes {
                {
                    let mut m = cerrojo(&MARCAS);
                    suyo = m.gestos.len();
                    m.esperados.push_back((msg, w, l, suyo));
                    m.gestos.push(Gesto { que, enviado: reloj(), recibido: 0, cuadro: None });
                }
                // SAFETY: la ventana es de este programa; solo se pone en la cola.
                let _ = unsafe { PostMessageW(Some(HWND(self.ventana as *mut _)), msg, WPARAM(w), LPARAM(l)) };
            }
            let (m, tarde) = CAMBIO
                .wait_timeout_while(cerrojo(&MARCAS), PACIENCIA, |m| m.gestos[suyo].cuadro.is_none())
                .unwrap_or_else(|e| e.into_inner());
            drop(m);
            !tarde.timed_out()
        }

        fn en(&self, x: f32, y: f32) -> isize {
            let (x, y) = ((x * self.puntos).round() as isize, (y * self.puntos).round() as isize);
            y << 16 | x
        }

        fn mover(&mut self, que: &'static str, x: f32, y: f32) {
            self.mandar(que, &[(WM_MOUSEMOVE, 0, self.en(x, y))]);
        }

        /// Lo que cuenta es soltar: ahí es cuando la ventana hace caso.
        fn tocar(&mut self, que: &'static str, x: f32, y: f32) {
            self.mover("", x, y);
            self.mandar("", &[(WM_LBUTTONDOWN, 1, self.en(x, y))]);
            self.mandar(que, &[(WM_LBUTTONUP, 0, self.en(x, y))]);
        }

        fn giro(&mut self, abajo: bool) -> (u32, usize, isize) {
            self.n += 1;
            let muesca: i16 = if abajo { -120 } else { 120 };
            // El segundo dato es dónde está el ratón, y `winit` no lo mira: aquí los distingue.
            (WM_MOUSEWHEEL, usize::from(muesca as u16) << 16, 0x5257_0000 + self.n as isize)
        }

        fn tecla(&mut self, que: &'static str, cual: usize, codigo: isize) {
            self.mandar(que, &[(WM_KEYDOWN, cual, 1 | codigo << 16)]);
            self.mandar("", &[(WM_KEYUP, cual, 1 | codigo << 16 | 0xC000_0000)]);
        }

        /// Entre gesto y gesto, un poco distinto cada vez: si no, irían al paso de la pantalla.
        fn pausa(&mut self, ms: u64) {
            self.n += 1;
            thread::sleep(Duration::from_millis(ms + self.n as u64 * 37 % 50));
        }
    }

    fn medir(pedido: &Pedido, ctx: &egui::Context) {
        // SAFETY: es la de este hilo. Que con la PC llena no se mida su propia espera.
        let alta = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) }.is_ok();
        let (m, tarde) = CAMBIO
            .wait_timeout_while(cerrojo(&MARCAS), Duration::from_secs(30), |m| m.primero == 0)
            .unwrap_or_else(|e| e.into_inner());
        let ventana = m.ventana;
        drop(m);
        if tarde.timed_out() {
            std::process::exit(6);
        }
        let mut mano = Mano { ventana, puntos: ctx.pixels_per_point(), n: 0 };
        let veces = pedido.veces;
        // Lo pedido se pone a los 2 s, y hay que dejar que acabe lo que se anima. Para
        // contar lo que gasta, también que se apague la onda.
        thread::sleep(Duration::from_millis(match pedido.que.as_str() {
            "arranque" => 0,
            "consumo" | "escondida" => 6000,
            _ => 3500,
        }));
        // Las cuatro pestañas de arriba, y el buscador y la lista de «Tus fuentes».
        let pestana = |k: usize| (384.0 + (k as f32 - 1.5) * 94.0, 24.0);
        let (campo, lista) = ((636.0, 240.0), (380.0, 370.0));
        match pedido.que.as_str() {
            // Recién abierta: cuándo hace caso.
            "arranque" => mano.mover("util", 380.0, 200.0),
            "rueda" => {
                mano.mover("", lista.0, lista.1);
                for n in 0..veces {
                    let giro = mano.giro(n / 10 % 2 == 0);
                    mano.mandar("rueda", &[giro]);
                    mano.pausa(110);
                }
            }
            "golpe" => {
                mano.mover("", lista.0, lista.1);
                for n in 0..veces {
                    let giros: Vec<_> = (0..40).map(|_| mano.giro(n % 2 == 0)).collect();
                    mano.mandar("golpe", &giros);
                    mano.pausa(900);
                }
            }
            "mouse" => {
                for n in 0..veces {
                    let y = if n % 2 == 0 { 24 } else { 70 + n * 23 % 400 };
                    mano.mover("mouse", (110 + n * 37 % 540) as f32, y as f32);
                    mano.pausa(110);
                }
            }
            "pestanas" => {
                let a = ["a_parlante", "a_senal", "a_celulares", "a_voz"];
                for n in 0..veces * 4 {
                    let (x, y) = pestana((n + 1) % 4);
                    mano.tocar(a[n % 4], x, y);
                    mano.pausa(220);
                }
            }
            "ajustes" => {
                for n in 0..veces * 2 {
                    mano.tocar(["abrir_ajustes", "cerrar_ajustes"][n % 2], 668.0, 24.0);
                    mano.pausa(550);
                }
            }
            "teclas" => {
                mano.tocar("", campo.0, campo.1);
                mano.pausa(300);
                // «ari», y se borra.
                let teclas = [(0x41, 0x1E), (0x52, 0x13), (0x49, 0x17), (0x08, 0x0E), (0x08, 0x0E), (0x08, 0x0E)];
                for n in 0..veces {
                    let (cual, codigo) = teclas[n % teclas.len()];
                    mano.tecla(if cual == 0x08 { "borrar" } else { "letra" }, cual, codigo);
                    mano.pausa(110);
                }
            }
            "consumo" | "escondida" => {
                if pedido.que == "escondida" {
                    // SAFETY: la ventana es de este programa; solo se pone en la cola.
                    let _ = unsafe {
                        PostMessageW(Some(HWND(ventana as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0))
                    };
                    thread::sleep(Duration::from_millis(1500));
                }
                let m = cerrojo(&MARCAS);
                let dice = format!("{} {}", m.hilo, VOZ.load(Ordering::Relaxed));
                drop(m);
                // Se avisa con el nombre ya puesto, para que no se lea a medias.
                let (borrador, aviso) = (pedido.carpeta.join("empieza.tmp"), pedido.carpeta.join("empieza.txt"));
                let _ = std::fs::write(&borrador, dice);
                let _ = std::fs::rename(borrador, aviso);
                // Quien cuenta es el guion, desde fuera: aquí no se hace nada.
                thread::sleep(Duration::from_secs(veces as u64) + Duration::from_millis(1500));
            }
            _ => std::process::exit(7),
        }
        // Lo que tarda el último cuadro se sabe en el siguiente.
        ctx.request_repaint();
        thread::sleep(Duration::from_millis(150));
        let bien = guardar(&pedido.carpeta, &mano, alta, ctx.egui_wants_keyboard_input());
        std::process::exit(if bien.is_ok() { 0 } else { 8 });
    }

    fn guardar(carpeta: &Path, mano: &Mano, alta: bool, teclado: bool) -> std::io::Result<()> {
        let hz = por_segundo();
        let ms = |desde: i64, hasta: i64| (hasta - desde) as f64 * 1000.0 / hz as f64;
        let m = cerrojo(&MARCAS);

        let mut cuadros = String::from("cuadro,entra,sale,recoge_ms,armar_ms,cuadro_ms,trabajo_ms,directo\n");
        for (n, c) in m.cuadros.iter().enumerate().filter(|(_, c)| c.armado != 0 && c.sale != 0) {
            let trabajo = c.cpu.map(|s| format!("{:.3}", s * 1000.0)).unwrap_or_default();
            let (recoge, armar, todo) = (ms(c.entra, c.recoge), ms(c.recoge, c.armado), ms(c.entra, c.sale));
            let directo = u8::from(c.directo);
            let _ = writeln!(cuadros, "{n},{},{},{recoge:.3},{armar:.3},{todo:.3},{trabajo},{directo}", c.entra, c.sale);
        }
        std::fs::write(carpeta.join("cuadros.csv"), cuadros)?;

        let mut gestos = String::from(
            "gesto,n,total_ms,hasta_recibir_ms,hasta_el_cuadro_ms,cuadro_ms,armar_ms,trabajo_ms,cuadros_despues,despues_ms,peor_despues_ms,enviado\n",
        );
        let mut desde = 0;
        for (n, g) in m.gestos.iter().enumerate() {
            // De un golpe cuenta el primero enviado y el último atendido.
            let empieza_golpe = n == 0 || m.gestos[n - 1].que != "golpe" || m.gestos[n - 1].enviado + hz / 2 < g.enviado;
            if g.que != "golpe" || empieza_golpe {
                desde = n;
            }
            let sigue_golpe = g.que == "golpe"
                && m.gestos.get(n + 1).is_some_and(|s| s.que == "golpe" && s.enviado < g.enviado + hz / 2);
            if g.que.is_empty() || sigue_golpe {
                continue;
            }
            // Con él sabe el guion si la carga seguía puesta.
            let enviado = m.gestos[desde].enviado;
            let Some((cual, c)) = g.cuadro.map(|c| (c, m.cuadros[c])) else {
                let _ = writeln!(gestos, "{},{n},,,,,,,,,,{enviado}", g.que);
                continue;
            };
            let hasta = m.gestos.get(n + 1).map_or(i64::MAX, |s| s.enviado);
            let despues: Vec<f64> = m.cuadros[cual + 1..]
                .iter()
                .take_while(|s| s.entra < hasta)
                .filter(|s| s.armado != 0 && s.sale != 0)
                .map(|s| ms(s.entra, s.sale))
                .collect();
            let fin = hasta.min(m.cuadros.last().map_or(0, |s| s.sale)).max(c.sale);
            let peor = despues.iter().copied().reduce(f64::max).map(|p| format!("{p:.3}")).unwrap_or_default();
            let trabajo = c.cpu.map(|s| format!("{:.3}", s * 1000.0)).unwrap_or_default();
            let _ = writeln!(
                gestos,
                "{},{n},{:.3},{:.3},{:.3},{:.3},{:.3},{trabajo},{},{:.3},{peor},{enviado}",
                g.que,
                ms(enviado, c.sale),
                ms(enviado, g.recibido),
                ms(g.recibido, c.entra),
                ms(c.entra, c.sale),
                ms(c.recoge, c.armado),
                despues.len(),
                ms(c.sale, fin),
            );
        }
        std::fs::write(carpeta.join("gestos.csv"), gestos)?;

        // Cuándo nació el proceso, llevado al contador del equipo.
        let en = |f: FILETIME| i64::from(f.dwHighDateTime) << 32 | i64::from(f.dwLowDateTime);
        let mut nacio = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut nacio;
        // SAFETY: solo escribe en `nacio`.
        let hace = unsafe {
            GetProcessTimes(GetCurrentProcess(), a, b, c, d)?;
            en(GetSystemTimePreciseAsFileTime()) - en(nacio[0])
        };
        let nacio = reloj() - (hace as f64 * hz as f64 / 1e7) as i64;
        let util = m.gestos.iter().find(|g| g.que == "util").and_then(|g| g.cuadro).map_or(0, |c| m.cuadros[c].sale);
        let perdidos = m.gestos.iter().filter(|g| g.cuadro.is_none()).count();
        let sin_dibujar = m.cuadros.iter().filter(|c| c.armado == 0).count();
        let [movidos, ruedas, botones, letras] = m.llegaron;
        let dice = format!(
            "version={}\nhz={hz}\nnacio={nacio}\nprincipal={}\ncreada={}\nmostrada={}\nprimero={}\nutil={util}\n\
             puntos={}\nprioridad_alta={alta}\nteclado={teclado}\nmandados={}\nperdidos={perdidos}\najenos={}\n\
             sin_dibujar={sin_dibujar}\nmovidos={movidos}\nruedas={ruedas}\nbotones={botones}\nletras={letras}\n",
            novedad::Version::ESTA,
            m.principal,
            m.creada,
            m.mostrada,
            m.primero,
            mano.puntos,
            m.gestos.len(),
            m.ajenos,
        );
        std::fs::write(carpeta.join("resumen.txt"), dice)
    }
}
