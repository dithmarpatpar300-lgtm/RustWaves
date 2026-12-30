//! La caja tocada sin abrir la ventana: nada se acepta sin querer.

use std::cell::RefCell;
use std::sync::Arc;

use eframe::egui::{Context, Event, PointerButton, RawInput, Shape, pos2, vec2};
use enlace::envios;
use enlace::identidad::Huella;

use super::*;
use crate::envio;
use crate::fichas::{Ficha, Fichas};
use crate::ventana::letras::{self, Letras, Muestra};

const PAR: Huella = Huella([7; 32]);

thread_local! {
    /// Lo copiado y lo abierto, sin tocar nada de la PC.
    static HECHO: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn copiar(que: &str, privado: bool) -> bool {
    HECHO.with_borrow_mut(|h| h.push(format!("copia {privado} {que}")));
    true
}

fn hecho() -> Vec<String> {
    HECHO.take()
}

fn vista(n: u32, oferta: Oferta) -> Vista {
    let archivos = los_de(&oferta).len();
    let envio = envios::Vista {
        n,
        par: PAR,
        sale: false,
        fase: if archivos > 0 { Fase::Preguntando } else { Fase::ALaVista },
        oferta: Arc::new(oferta),
        prohibidos: 0,
        aceptados: 0,
        resultados: vec![None; archivos],
        van: 0,
        total: 0,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    let para_contestar = (archivos > 0).then_some(Duration::from_millis(47_300));
    let e = EnMarcha { envio, para_contestar, nombres: Default::default(), antes: (0, 0), por_repetir: 0 };
    let ficha = Ficha { nombre: "Pixel 8".into(), ya_recibio: true, ..Ficha::default() };
    let envio = envio::Vista { envio: Some(e), ..envio::Vista::default() };
    Vista { fichas: Fichas::from([(PAR, ficha)]), envio, ..Vista::default() }
}

fn los_de(oferta: &Oferta) -> &[Archivo] {
    match oferta {
        Oferta::Archivos(archivos) => archivos,
        _ => &[],
    }
}

fn archivos(cuales: &[(&str, u64)]) -> Oferta {
    Oferta::Archivos(cuales.iter().map(|(n, t)| Archivo { nombre: (*n).into(), tamano: *t }).collect())
}

fn fotos() -> Oferta {
    archivos(&[("Playa.jpg", 4_200_000), ("Recibo.jpg", 3_100_000), ("Pizarra.jpg", 5_100_000)])
}

/// Dieciocho fotos, dos documentos y un programa, que es el último.
fn mezcla() -> Oferta {
    let nombres: Vec<String> = (0..18).map(|i| format!("Foto {i}.jpg")).collect();
    let mut todo: Vec<_> = nombres.iter().map(|n| (n.as_str(), 5_000_000)).collect();
    todo.extend([("a.pdf", 2_000_000), ("b.pdf", 2_000_000), ("ajustes.exe", 1_000_000)]);
    archivos(&todo)
}

fn texto_de(que: &str, privado: bool) -> Oferta {
    Oferta::Texto { texto: que.into(), privado }
}

struct Mesa {
    ctx: Context,
    pregunta: Pregunta,
    v: Vista,
    idioma: Idioma,
    reloj: f64,
    ordenes: Vec<String>,
    /// Para cuándo pidió el próximo cuadro.
    proximo: Duration,
}

/// Lo que sale, en palabras: las órdenes no se comparan.
fn en_palabras(orden: Orden) -> String {
    match orden {
        Orden::Envio(Pide::Contestar(n, Some(b))) => format!("acepta {n} {b:b}"),
        Orden::Envio(Pide::Contestar(n, None)) => format!("rechaza {n}"),
        Orden::Envio(Pide::Visto(n)) => format!("visto {n}"),
        Orden::Envio(Pide::GuardarTexto(n)) => format!("guarda {n}"),
        Orden::Recibe(h, si) => format!("recibe {} {si}", h == PAR),
        _ => "otra".into(),
    }
}

impl Mesa {
    /// Recién salida.
    fn recien(v: Vista, idioma: Idioma) -> Mesa {
        let ctx = Context::default();
        letras::poner(&ctx, Letras::default(), Muestra::Nada);
        let pregunta = Pregunta {
            copiar,
            abrir: |que| HECHO.with_borrow_mut(|h| h.push(format!("abre {que}"))),
            ..Pregunta::default()
        };
        let mut mesa = Mesa { ctx, pregunta, v, idioma, reloj: 10.0, ordenes: Vec::new(), proximo: Duration::ZERO };
        mesa.cuadro(Vec::new());
        mesa
    }

    /// Cuando ya hace caso.
    fn con(v: Vista) -> Mesa {
        let mut mesa = Mesa::recien(v, Idioma::Es);
        mesa.pasan(1.1);
        mesa
    }

    /// Llega otra cosa en su lugar.
    fn llega(&mut self, v: Vista) {
        self.v = v;
        self.cuadro(Vec::new());
    }

    fn pasan(&mut self, segundos: f64) {
        self.reloj += segundos;
        self.cuadro(Vec::new());
    }

    fn cuadro(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
        self.reloj += 0.01;
        let hoja = Rect::from_min_size(pos2(0.0, 0.0), vec2(768.0, 496.0));
        let entrada = RawInput { screen_rect: Some(hoja), time: Some(self.reloj), events, ..RawInput::default() };
        let (pregunta, v, idioma, ordenes) = (&mut self.pregunta, &self.v, self.idioma, &mut self.ordenes);
        let sitio = Rect::from_min_size(pos2(8.0, 56.0), vec2(464.0, 432.0));
        let mut salida = self.ctx.run_ui(entrada, |ui| {
            crate::ventana::piezas::seguir_teclado(ui.ctx());
            ordenes.extend(pregunta.dibujar(ui, sitio, v, idioma).map(en_palabras));
        });
        salida.textures_delta.clear();
        self.proximo = salida.viewport_output[&eframe::egui::ViewportId::ROOT].repaint_delay;
        let escrito = |c: &eframe::egui::epaint::ClippedShape| match &c.shape {
            Shape::Text(t) => {
                let caja = t.visual_bounding_rect();
                c.clip_rect.intersects(caja).then(|| (t.galley.text().to_string(), caja.intersect(c.clip_rect)))
            }
            _ => None,
        };
        salida.shapes.iter().filter_map(escrito).filter(|(t, _)| !t.is_empty()).collect()
    }

    fn se_lee(&mut self, que: &str) -> bool {
        self.cuadro(Vec::new()).iter().any(|(t, _)| t == que)
    }

    fn donde(&mut self, que: &str) -> Rect {
        let escrito = self.cuadro(Vec::new());
        escrito.iter().find(|(t, _)| t == que).unwrap_or_else(|| panic!("sin «{que}»: {escrito:?}")).1
    }

    fn tocar_en(&mut self, pos: eframe::egui::Pos2) -> Vec<String> {
        self.cuadro(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            self.cuadro(vec![Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }]);
        }
        self.cuadro(Vec::new());
        std::mem::take(&mut self.ordenes)
    }

    fn tocar(&mut self, que: &str) -> Vec<String> {
        let en = self.donde(que).center();
        self.tocar_en(en)
    }

    fn tecla(&mut self, key: Key) -> Vec<String> {
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.cuadro(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        std::mem::take(&mut self.ordenes)
    }
}

const NADA: [&str; 0] = [];

#[test]
fn medio_segundo_sin_hacer_caso_y_otra_vez_si_cambia_la_oferta() {
    let mut mesa = Mesa::recien(vista(7, fotos()), Idioma::Es);
    assert_eq!(mesa.tocar("Aceptar"), NADA);
    assert_eq!(mesa.tecla(Key::Escape), NADA);
    mesa.pasan(0.5);
    assert_eq!(mesa.tocar("Aceptar"), ["acepta 7 111"]);
    assert_eq!(mesa.tocar("Rechazar"), ["rechaza 7"]);
    assert_eq!(mesa.tecla(Key::Escape), ["rechaza 7"]);
    // Otra en su lugar, bajo el mismo dedo.
    mesa.llega(vista(8, archivos(&[("a.pdf", 1)])));
    assert_eq!(mesa.tocar("Aceptar"), NADA);
    mesa.pasan(0.5);
    assert_eq!(mesa.tocar("Aceptar"), ["acepta 8 1"]);
}

#[test]
fn en_reposo_no_se_redibuja_mas_que_para_la_cuenta_atras() {
    let mut mesa = Mesa::con(vista(2, texto_de("hola", false)));
    mesa.pasan(1.0);
    mesa.cuadro(Vec::new());
    assert_eq!(mesa.proximo, Duration::MAX);
    let mut mesa = Mesa::con(vista(2, fotos()));
    mesa.pasan(1.0);
    assert!(mesa.se_lee("48 s"));
    assert_eq!(mesa.proximo, Duration::from_millis(305), "hasta que cambie el segundo");
}

#[test]
fn al_dejar_de_verse_vuelve_a_esperar() {
    let mut mesa = Mesa::con(vista(7, fotos()));
    let suya = std::mem::take(&mut mesa.v);
    for _ in 0..3 {
        mesa.cuadro(Vec::new());
    }
    mesa.llega(suya);
    assert_eq!(mesa.tocar("Aceptar"), NADA);
}

#[test]
fn un_toque_que_empezo_antes_de_tiempo_no_cuenta() {
    let mut mesa = Mesa::recien(vista(7, fotos()), Idioma::Es);
    let pos = mesa.donde("Aceptar").center();
    let button = PointerButton::Primary;
    let boton = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
    mesa.cuadro(vec![Event::PointerMoved(pos), boton(true)]);
    mesa.pasan(0.6);
    mesa.cuadro(vec![boton(false)]);
    assert_eq!(mesa.ordenes, NADA);
}

#[test]
fn un_programa_espera_un_segundo_y_enter_no_lo_acepta() {
    let mut mesa = Mesa::recien(vista(9, archivos(&[("instalador.exe", 48_000_000)])), Idioma::Es);
    for que in ["Pixel 8 quiere enviarte un programa", "instalador.exe", "48 MB"] {
        assert!(mesa.se_lee(que), "{que}");
    }
    mesa.pasan(0.7);
    assert_eq!(mesa.tocar("Guardar igual"), NADA);
    mesa.pasan(0.4);
    // El principal es «Rechazar», a la derecha.
    assert!(mesa.donde("Guardar igual").max.x < mesa.donde("Rechazar").min.x);
    let mut elegidos = Vec::new();
    for _ in 0..6 {
        mesa.tecla(Key::Tab);
        elegidos.extend(mesa.tecla(Key::Enter));
    }
    assert!(!elegidos.is_empty() && elegidos.iter().all(|o| o == "rechaza 9"), "{elegidos:?}");
    assert_eq!(mesa.tocar("Guardar igual"), ["acepta 9 1"]);
    assert_eq!(mesa.tecla(Key::Escape), ["rechaza 9"]);
}

#[test]
fn el_programa_entre_otras_cosas_va_aparte_y_apagado() {
    let mut mesa = Mesa::con(vista(3, mezcla()));
    for que in ["Pixel 8 quiere enviarte 21 archivos", "18 fotos", "2 documentos", "Puede dañar tu PC. Guardarlo también"] {
        assert!(mesa.se_lee(que), "{que}");
    }
    let sin_el = format!("acepta 3 {}", "1".repeat(20));
    assert_eq!(mesa.tocar("Aceptar"), [sin_el.as_str()]);
    let fila = mesa.donde(if cfg!(windows) { "1 programa de Windows: ajustes.exe" } else { "1 programa: ajustes.exe" });
    let llave = pos2(8.0 + 232.0 + 168.0 - 30.0, fila.max.y);
    assert_eq!(mesa.tocar_en(llave), NADA);
    // Donde estaba «Aceptar» ahora está «Rechazar», y nada hace caso un segundo.
    assert!(mesa.donde("Guardar todo igual").max.x < mesa.donde("Rechazar").min.x);
    assert_eq!(mesa.tocar("Guardar todo igual"), NADA);
    mesa.pasan(1.0);
    assert_eq!(mesa.tocar("Guardar todo igual"), [format!("acepta 3 {}", "1".repeat(21))]);
    // Al apagarlo, los botones vuelven a su sitio, y también se espera.
    mesa.tocar_en(llave);
    assert_eq!(mesa.tocar("Aceptar"), NADA);
    mesa.pasan(0.5);
    assert_eq!(mesa.tocar("Aceptar"), [sin_el]);
}

#[test]
fn la_lista_se_abre_y_se_cierra() {
    let mut mesa = Mesa::con(vista(3, mezcla()));
    assert!(!mesa.se_lee("Foto 0.jpg"));
    mesa.tocar("Ver la lista");
    assert!(mesa.se_lee("Foto 0.jpg") && !mesa.se_lee("18 fotos"));
    mesa.tocar("Ver el resumen");
    assert!(mesa.se_lee("18 fotos"));
    // Con tres no hay nada que resumir.
    let mut mesa = Mesa::con(vista(4, fotos()));
    assert!(mesa.se_lee("Playa.jpg") && !mesa.se_lee("Ver la lista"));
}

#[test]
fn no_recibir_de_este_celular_tambien_rechaza_lo_de_ahora() {
    let mut mesa = Mesa::con(vista(5, fotos()));
    assert!(!mesa.se_lee("No recibir de este celular"), "solo la primera vez");
    mesa.v.fichas.get_mut(&PAR).unwrap().ya_recibio = false;
    assert_eq!(mesa.tocar("No recibir de este celular"), ["recibe true false", "rechaza 5"]);
}

#[test]
fn lo_que_esta_pc_no_deja_no_se_acepta() {
    let mut v = vista(6, archivos(&[("a.jpg", 1), ("b.docm", 1)]));
    v.envio.envio.as_mut().unwrap().envio.prohibidos = 0b10;
    let mut mesa = Mesa::con(v);
    assert!(mesa.se_lee("Tu PC no permite este tipo: b.docm"));
    assert_eq!(mesa.tocar("Aceptar"), ["acepta 6 1"]);
    // Con uno fuera ya no es «todo».
    let mut v = vista(7, archivos(&[("a.jpg", 1), ("b.docm", 1), ("c.exe", 1)]));
    v.envio.envio.as_mut().unwrap().envio.prohibidos = 0b10;
    let mut otra = Mesa::con(v);
    otra.pregunta.tambien = true;
    assert_eq!(otra.tocar("Guardar igual"), ["acepta 7 101"]);
    mesa.v.envio.envio.as_mut().unwrap().envio.prohibidos = 0b11;
    assert!(mesa.se_lee("Tu PC no permite este tipo.") && !mesa.se_lee("Aceptar"));
    assert_eq!(mesa.tocar("Rechazar"), ["rechaza 6"]);
}

#[test]
fn lo_que_dice_de_cada_tipo() {
    let nota = |cosas: &[(&str, u64)], primera| {
        let oferta = archivos(cosas);
        let d = dice(los_de(&oferta), &oferta, &Reparto::nuevo(los_de(&oferta), 0), ("Pixel 8", primera), Idioma::Es);
        (d.tipo, d.aparte, d.nota[1].clone())
    };
    let solo = |que: &str| nota(&[(que, 1_000_000)], false);
    assert_eq!(solo("a.zip"), (None, None, "Puede traer programas dentro. Se guarda en Descargas.".into()));
    assert_eq!(solo("a.docm").2, "Puede traer macros. Se guarda en Descargas.");
    assert_eq!(solo("a.apk").2, "Se guarda en Descargas.", "aquí no se ejecuta");
    let raro = "RustWaves no sabe qué es. Guárdalo solo si lo enviaste tú.";
    assert_eq!(solo("plano.xyz"), (Some("Tipo desconocido"), None, raro.into()));
    let dos = [("a.jpg", 7_400_000), ("b.jpg", 5_000_000)];
    assert_eq!(nota(&dos, false).2, "12,4 MB en total. Se guardan en Descargas.");
    assert_eq!(nota(&dos, true).2, "Es la primera vez que Pixel 8 te envía algo. 12,4 MB en total, a Descargas.");
    let (tipo, aparte, resto) = nota(&[("a.jpg", 1), ("b.xyz", 1), ("c.xyz", 1)], false);
    assert_eq!((tipo, resto.as_str()), (None, ""));
    let (que, abajo) = aparte.unwrap();
    assert_eq!((que.as_str(), abajo.as_str()), (
        "2 archivos poco comunes",
        "RustWaves no sabe qué son. Guardarlos también",
    ));
}

#[test]
fn un_programa_disfrazado_ensena_su_final() {
    let trozos = |nombre: &str| fila_de(&Archivo { nombre: nombre.into(), tamano: 1 }, Idioma::Es).trozos;
    assert_eq!(trozos("foto.jpg.exe"), [("foto.jpg".to_string(), false), (".exe".to_string(), true)]);
    for sin in ["instalador.exe", "rustwaves-0.7.0.exe", "foto.jpg"] {
        assert_eq!(trozos(sin), [(sin.to_string(), false)]);
    }
}

#[test]
fn un_enlace_solo_se_abre_al_tocar_abrir() {
    let mut mesa = Mesa::recien(vista(2, Oferta::Enlace("https://YouTube.com/watch?v=a1".into())), Idioma::Es);
    if cfg!(windows) {
        assert_eq!(mesa.tocar("Copiar"), NADA);
    }
    mesa.pasan(0.5);
    assert!(mesa.se_lee("youtube.com/watch?v=a1") && hecho().is_empty());
    assert_eq!(mesa.tocar("Abrir"), ["visto 2"]);
    assert_eq!(hecho(), ["abre https://youtube.com/watch?v=a1"]);
    assert_eq!(mesa.tecla(Key::Escape), ["visto 2"]);
    // Sin cifrar, lo dice.
    mesa.llega(vista(3, Oferta::Enlace("http://ejemplo.pe/".into())));
    assert!(mesa.se_lee("http://ejemplo.pe"));
}

#[test]
fn una_direccion_rara_no_se_puede_abrir() {
    let mut mesa = Mesa::con(vista(2, Oferta::Enlace("https://gооgle.com/cuenta".into())));
    assert!(mesa.se_lee("gооgle.com/cuenta") && !mesa.se_lee("Abrir"));
    assert!(mesa.se_lee("Esta dirección usa letras poco comunes. Puede imitar a otra página."));
}

#[cfg(windows)]
#[test]
fn copiar_conserva_la_marca_y_una_clave_no_se_ve_hasta_pedirlo() {
    let mut mesa = Mesa::con(vista(2, texto_de("https://banco.pe/clave", true)));
    assert!(mesa.se_lee(TAPADA) && !mesa.se_lee("https://banco.pe/clave") && !mesa.se_lee("Abrir"));
    assert_eq!(mesa.tocar("Copiar"), ["visto 2"]);
    assert_eq!(hecho(), ["copia true https://banco.pe/clave"]);
    assert_eq!(mesa.tocar("Ver"), NADA);
    assert!(mesa.se_lee("https://banco.pe/clave") && !mesa.se_lee(TAPADA) && !mesa.se_lee("Ver"));
    // La siguiente vuelve a llegar tapada.
    mesa.llega(vista(3, texto_de("otra", true)));
    assert!(mesa.se_lee(TAPADA) && !mesa.se_lee("otra"));
    let mut mesa = Mesa::con(vista(4, texto_de("Reunión a las 10", false)));
    assert_eq!(mesa.tocar("Copiar"), ["visto 4"]);
    assert_eq!(hecho(), ["copia false Reunión a las 10"]);
    // Si no se pudo, sigue ahí y lo dice.
    mesa.pregunta.copiar = |_, _| false;
    assert_eq!(mesa.tocar("Copiar"), NADA);
    assert!(mesa.se_lee("No se pudo copiar. Prueba otra vez."));
}

#[cfg(not(windows))]
#[test]
fn en_linux_un_texto_se_guarda_y_una_clave_solo_se_ve() {
    let mut mesa = Mesa::con(vista(2, texto_de("hola", false)));
    assert_eq!(mesa.tocar("Guardar"), ["guarda 2"]);
    let mut mesa = Mesa::con(vista(3, texto_de("clave", true)));
    for no in ["Copiar", "Guardar"] {
        assert!(!mesa.se_lee(no), "{no}");
    }
    assert!(hecho().is_empty());
}

#[test]
fn cerrar_a_medias_se_confirma() {
    let mut mesa = Mesa::con(vista(1, fotos()));
    let sitio = Rect::from_min_size(pos2(8.0, 56.0), vec2(464.0, 432.0));
    let mut dicho = Vec::new();
    let mut cuadro = |mesa: &mut Mesa, pasa: f64, events: Vec<Event>| {
        mesa.reloj += pasa;
        let hoja = Rect::from_min_size(pos2(0.0, 0.0), vec2(768.0, 496.0));
        let entrada = RawInput { screen_rect: Some(hoja), time: Some(mesa.reloj), events, ..RawInput::default() };
        let mut salida = mesa.ctx.run_ui(entrada, |ui| dicho.extend(mesa.pregunta.cerrando(ui, sitio, false, Idioma::Es)));
        salida.textures_delta.clear();
        std::mem::take(&mut dicho)
    };
    let escape = || {
        vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
    };
    assert!(cuadro(&mut mesa, 0.01, escape()).is_empty(), "recién salida no hace caso");
    assert!(cuadro(&mut mesa, 0.6, Vec::new()).is_empty());
    assert_eq!(cuadro(&mut mesa, 0.01, escape()), [false], "Escape sigue");
}

/// Entre otras cosas, un nombre larguísimo no se lleva la caja: se ve cómo acaba, y
/// entero en la lista.
#[test]
fn el_nombre_largo_de_un_programa_deja_ver_su_final() {
    let largo = format!("{}ajustes.exe", "Instalador de la impresora ".repeat(7));
    let mut mesa = Mesa::con(vista(1, archivos(&[("Playa.jpg", 1), (&largo, 1)])));
    let escrito = mesa.cuadro(Vec::new());
    let aparte = |t: &str| t.starts_with("1 programa") && t.contains('…') && t.ends_with("ajustes.exe");
    assert!(escrito.iter().any(|(t, _)| aparte(t)), "{escrito:?}");
    assert!(!mesa.se_lee(&largo));
    mesa.tocar("Ver la lista");
    assert!(mesa.se_lee(&largo));
    // Uno corto se dice entero, y no hay más que ver.
    let mut mesa = Mesa::con(vista(1, archivos(&[("Playa.jpg", 1), ("ajustes.exe", 1)])));
    assert!(!mesa.se_lee("Ver la lista") && !mesa.cuadro(Vec::new()).iter().any(|(t, _)| t.contains('…')));
}

/// En los dos idiomas y con las letras más grandes: nada se pisa ni se sale.
#[test]
fn todo_lo_escrito_cabe() {
    let largo = format!("{}.pdf", "Informe anual de la junta directiva ".repeat(5));
    let raro = format!("https://{}.com/{}", "а".repeat(40), "x".repeat(150));
    // Del tope, 200 letras.
    let programa = format!("{}ajustes.exe", "Instalador de la impresora ".repeat(7));
    let (pegado, acta) = (format!("{}.exe", "M".repeat(196)), format!("{}.docm", "Actas ".repeat(32)));
    let cosas = [
        fotos(),
        mezcla(),
        archivos(&[(&largo, 2_400_000)]),
        archivos(&[(&largo, 1), ("ajustes.exe", 1), ("plano.xyz", 1)]),
        archivos(&[("Playa.jpg", 1), (&programa, 1), ("Acta.docm", 1)]),
        archivos(&[("Playa.jpg", 1), (&pegado, 1), (&acta, 1)]),
        archivos(&[("foto.jpg.exe", 2_000_000)]),
        archivos(&[("a.exe", 1), ("b.exe", 1), ("c.xyz", 1), ("d.xyz", 1)]),
        archivos(&[("Trabajo.zip", 14_000_000)]),
        Oferta::Enlace("https://youtube.com/watch?v=a1B2c3D4e5F".into()),
        Oferta::Enlace(raro),
        texto_de(&"Comprar cables. ".repeat(60), false),
        texto_de("clave", true),
    ];
    let grandes = letras::Parte::TODAS.into_iter().fold(Letras::default(), |l, p| l.paso(p, 2).unwrap_or(l));
    for (i, oferta) in cosas.into_iter().enumerate() {
        for (idioma, letra) in [(Idioma::Es, Letras::default()), (Idioma::En, Letras::default()), (Idioma::Es, grandes)] {
            for (abierta, tambien) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut v = vista(1, oferta.clone());
                v.fichas.get_mut(&PAR).unwrap().ya_recibio = false;
                // Los documentos con macros, como si no los dejara esta PC.
                let prohibido = |(i, a): (usize, &Archivo)| if a.nombre.ends_with(".docm") { 1 << i } else { 0 };
                let prohibidos = los_de(&oferta).iter().enumerate().map(prohibido).sum();
                v.envio.envio.as_mut().unwrap().envio.prohibidos = prohibidos;
                let mut mesa = Mesa::recien(v, idioma);
                letras::poner(&mesa.ctx, letra, Muestra::Nada);
                let varios = los_de(&oferta).len() > 1;
                (mesa.pregunta.lista, mesa.pregunta.tambien) = (abierta && varios, tambien && varios);
                mesa.pasan(1.0);
                let escrito = mesa.cuadro(Vec::new());
                let sitio = Rect::from_min_size(pos2(8.0, 56.0), vec2(464.0, 432.0));
                for (n, (texto, caja)) in escrito.iter().enumerate() {
                    let donde = format!("{i} {idioma:?} abierta {abierta} {tambien}: «{texto}» {caja:?}");
                    assert!(sitio.contains_rect(*caja), "se sale · {donde}");
                    for (otro, suya) in &escrito[n + 1..] {
                        assert!(!caja.shrink(1.0).intersects(*suya), "sobre «{otro}» {suya:?} · {donde}");
                    }
                }
            }
        }
    }
}
