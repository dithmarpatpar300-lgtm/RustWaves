//! «Enviar al celular» tocado sin abrir la ventana.

use std::path::{Path, PathBuf};

use eframe::egui::{DroppedFile, HoveredFile, OutputCommand};
use enlace::archivos::{Archivo as Suyo, Oferta, Respuesta as Contesto, Resultado};
use enlace::envios::{self, Fase, Final, NoSale};

use super::super::enviar::copiar_a_todos;
use super::*;
use crate::envio::{Captura as Imagen, EnMarcha, Fuera, Lista, Pide as PideEnvio, PorQue};
use crate::plataforma::Copiado;

mod espera;

#[derive(Debug)]
struct Soltado(PathBuf);

impl DroppedFile for Soltado {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("la ventana no lee nada".into())
    }
}

pub(super) fn archivos(cuales: &[(&str, u64)]) -> Oferta {
    Oferta::Archivos(cuales.iter().map(|(n, t)| Suyo { nombre: (*n).into(), tamano: *t }).collect())
}

pub(super) fn texto(que: &str, privado: bool) -> Oferta {
    Oferta::Texto { texto: que.into(), privado }
}

pub(super) const FOTOS:[(&str, u64); 3] = [("Playa.jpg", 4_200_000), ("Recibo.jpg", 3_100_000), ("Pizarra.jpg", 5_100_000)];

pub(super) fn lista(oferta: Oferta) -> Lista {
    Lista { oferta: Some(Arc::new(oferta)), ..Lista::default() }
}

pub(super) fn fuera(nombre: &str, por: PorQue) -> Fuera {
    Fuera { nombre: nombre.into(), por }
}

/// Un envío de tres fotos.
pub(super) fn envio(par: Huella, sale: bool, fase: Fase) -> EnMarcha {
    let envio = envios::Vista {
        n: 7,
        par,
        sale,
        oferta: Arc::new(archivos(&FOTOS)),
        prohibidos: 0,
        aceptados: 0b111,
        fase,
        resultados: vec![None; 3],
        van: 42,
        total: 100,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    EnMarcha { envio, para_contestar: None, nombres: Default::default(), antes: (0, 0), por_repetir: 0 }
}

/// La ventana con ese envío, en el idioma que se diga.
fn con_envio(idioma: Idioma, sale: bool, fase: Fase, cambiar: impl FnOnce(&mut EnMarcha)) -> Mesa {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.ventana.ajustes.idioma = idioma;
    let mut suyo = envio(huella, sale, fase);
    cambiar(&mut suyo);
    mesa.vista.borrow_mut().envio.envio = Some(suyo);
    mesa.cuadro(Vec::new());
    mesa
}

fn con_lista(suya: Lista) -> Mesa {
    let (mut mesa, _) = Mesa::nueva();
    mesa.vista.borrow_mut().envio.lista = Some(suya);
    mesa.asentar();
    mesa
}

/// Lo que se le pidió a «Enviar», en palabras.
pub(super) fn pedido(mesa: &Mesa) -> Vec<String> {
    let dice = |orden: Orden| match orden {
        Orden::Envio(PideEnvio::Archivos(rutas)) => format!("archivos {}", rutas.len()),
        Orden::Envio(PideEnvio::Elegir(_)) => "elegir".into(),
        Orden::Envio(PideEnvio::LoCopiado) => "copiado".into(),
        Orden::Envio(PideEnvio::Ofrecer) => "ofrecer".into(),
        Orden::Envio(PideEnvio::Descartar) => "descartar".into(),
        Orden::Envio(PideEnvio::Repetir) => "repetir".into(),
        Orden::Envio(PideEnvio::Cancelar(n)) => format!("cancelar {n}"),
        Orden::Envio(PideEnvio::Visto(n)) => format!("visto {n}"),
        Orden::Envio(PideEnvio::VerDescargas) => "descargas".into(),
        Orden::Envio(PideEnvio::Copiar(n)) => format!("copiar {n}"),
        Orden::Envio(PideEnvio::OtraEspera) => "otra espera".into(),
        Orden::Envio(PideEnvio::OlvidarEspera) => "olvidar espera".into(),
        Orden::Invitar => "invitar".into(),
        _ => "otra".into(),
    };
    mesa.mandado().into_iter().map(dice).collect()
}

pub(super) fn soltar(mesa: &mut Mesa, rutas: &[&str]) {
    let mut entrada = mesa.entrada(Vec::new());
    entrada.dropped_files = rutas.iter().map(|r| Arc::new(Soltado(r.into())) as _).collect();
    mesa.dibujar(entrada);
}

/// Ctrl + V como llega de Windows, con `leer` de portapapeles.
pub(super) fn pegar(mesa: &mut Mesa, leer: fn() -> Copiado) {
    let tecla = Event::Key {
        key: Key::V,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers { ctrl: true, command: true, ..Modifiers::NONE },
    };
    let mut eventos = vec![tecla];
    mesa.ventana.teclas_de_copiar(&mesa.ctx, &mut eventos, leer);
    mesa.cuadro(eventos);
}

/// Lo que se lee en el pie, de izquierda a derecha.
pub(super) fn pie(mesa: &mut Mesa) -> Vec<String> {
    let mut suyo = mesa.escrito();
    suyo.retain(|(que, caja)| !que.is_empty() && caja.min.x > 472.0 && caja.center().y > 452.0);
    suyo.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
    suyo.into_iter().map(|(que, _)| que).collect()
}

#[test]
fn el_pie_se_parte_en_dos_en_cada_pestana() {
    let (mut mesa, _) = Mesa::nueva();
    for (idioma, dos) in
        [(Idioma::Es, ["Enviar al celular", "Emparejar otro"]), (Idioma::En, ["Send to phone", "Pair another"])]
    {
        mesa.ventana.ajustes.idioma = idioma;
        for sitio in ["voz", "parlante", "celulares"] {
            mesa.ventana.pestana = if sitio == "parlante" { Pestana::Parlante } else { Pestana::Voz };
            mesa.ventana.sitio = if sitio == "celulares" { Sitio::Celulares } else { Sitio::Voz };
            mesa.asentar();
            assert_eq!(pie(&mut mesa), dos, "{sitio}");
            sin_montarse(&mut mesa, sitio);
        }
    }
    mesa.tocar_texto("Pair another");
    assert_eq!(pedido(&mesa), ["invitar"]);
}

#[test]
#[cfg(windows)]
fn la_caja_de_enviar_ofrece_archivos_y_lo_copiado() {
    for (boton, orden) in [("Archivos y fotos", "elegir"), ("Lo copiado", "copiado")] {
        let (mut mesa, _) = Mesa::nueva();
        mesa.tocar_texto("Enviar al celular");
        assert!(mesa.se_lee("Enviar a Uno") && mesa.se_lee("También puedes arrastrar aquí o pulsar Ctrl + V."));
        mesa.tocar_texto(boton);
        assert_eq!(pedido(&mesa), [orden]);
        assert!(!mesa.se_lee("Enviar a Uno"), "se cierra sola");
    }
    // Escape y tocar fuera la cierran sin mandar nada.
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar_texto("Enviar al celular");
    mesa.tecla(Key::Escape);
    assert!(!mesa.se_lee("Enviar a Uno"));
    mesa.tocar_texto("Enviar al celular");
    mesa.tocar(30.0, 80.0);
    assert!(!mesa.se_lee("Enviar a Uno") && pedido(&mesa).is_empty());
}

/// Sin selector ni portapapeles, la caja solo dice cómo.
#[test]
#[cfg(not(windows))]
fn en_linux_la_caja_de_enviar_dice_que_se_arrastre() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar_texto("Enviar al celular");
    assert!(mesa.se_lee("Enviar a Uno") && mesa.se_lee("Arrastra a esta ventana lo que quieras enviar."));
    assert!(!mesa.se_lee("Archivos y fotos") && !mesa.se_lee("Lo copiado"));
    // Con ella abierta también se suelta.
    soltar(&mut mesa, &["/tmp/Playa.jpg"]);
    assert_eq!(pedido(&mesa), ["archivos 1"]);
    assert!(!mesa.se_lee("Enviar a Uno"));
}

#[test]
fn sin_poder_enviar_se_dice_por_que_y_no_se_pide_nada() {
    for (por, dice) in [
        (NoSale::SinConexion, "Tu celular no está conectado"),
        (NoSale::NoSabe, "Actualiza RustWaves en tu celular"),
        (NoSale::Ocupado, "Espera a que termine este envío"),
    ] {
        let (mut mesa, _) = Mesa::con(|v| {
            v.envio.no_se_puede = Some(por);
            // Con uno emparejado, lo que se suelte lo espera.
            if por == NoSale::SinConexion {
                (v.huella, v.conocidos, v.conexion) = (None, Vec::new(), Conexion::Esperando);
            }
            // Una app de antes. Mientras no se sepa, lo que se suelte se queda.
            v.equipo = Some(None);
        });
        mesa.tocar_texto("Enviar al celular");
        assert_eq!(pie(&mut mesa), [dice]);
        soltar(&mut mesa, &["C:/Playa.jpg"]);
        pegar(&mut mesa, || panic!("fuera de un campo no se lee"));
        assert!(pedido(&mesa).is_empty(), "{dice}");
        // Se va solo, y vuelven los botones.
        for _ in 0..110 {
            mesa.cuadro(Vec::new());
        }
        assert_eq!(pie(&mut mesa), ["Enviar al celular", "Emparejar otro"]);
    }
}

#[test]
fn se_suelta_en_cualquier_parte_y_en_cualquier_pagina() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
    let mut encima = || {
        let mut entrada = mesa.entrada(Vec::new());
        entrada.hovered_files = vec![HoveredFile { path: Some("C:/no-esta/Vacaciones.mp4".into()), ..Default::default() }];
        entrada
    };
    // El primer cuadro de algo que va encima solo lo mide.
    let (primero, segundo) = (encima(), encima());
    mesa.dibujar(primero);
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(segundo, |ui| ventana.dibujar(ui));
    salida.textures_delta.clear();
    let escrito: Vec<&str> = salida
        .shapes
        .iter()
        .filter_map(|c| if let Shape::Text(t) = &c.shape { Some(t.galley.text()) } else { None })
        .collect();
    // Sin saber lo que pesa no se dice.
    assert!(escrito.ends_with(&["Suelta para enviar a Uno", "Vacaciones.mp4"]), "{escrito:?}");
    soltar(&mut mesa, &["C:/a.jpg", "C:/b.jpg"]);
    assert_eq!(pedido(&mesa), ["archivos 2"]);
    assert_eq!(mesa.arriba(), None, "se ve cómo va");
    assert!(!mesa.se_lee("Suelta para enviar a Uno"));
}

#[test]
fn con_algo_encima_no_se_suelta_ni_se_pega() {
    let intenta = |mesa: &mut Mesa, donde: &str| {
        soltar(mesa, &["C:/Playa.jpg"]);
        pegar(mesa, || Copiado::Nada);
        assert!(pedido(mesa).is_empty(), "{donde}");
    };
    intenta(&mut con_lista(lista(archivos(&FOTOS))), "confirmando");
    let (mut mesa, huella) = Mesa::nueva();
    let mut pregunta = envio(huella, false, Fase::Preguntando);
    pregunta.para_contestar = Some(Duration::from_secs(40));
    mesa.vista.borrow_mut().envio.envio = Some(pregunta);
    intenta(&mut mesa, "preguntando");
    let mut mesa = mesa_del_celular(|v| {
        v.salidas_musica = vec![aparato("Altavoces"), aparato("Monitor")];
    });
    mesa.tocar(200.0, 428.0);
    assert!(mesa.ventana.eligiendo_salida);
    mesa.mandado();
    intenta(&mut mesa, "eligiendo la salida");
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.saliendo = Some(Instant::now());
    intenta(&mut mesa, "cerrándose");
}

#[test]
fn ctrl_v_envia_fuera_de_un_campo_y_pega_dentro() {
    let (mut mesa, _) = Mesa::nueva();
    pegar(&mut mesa, || panic!("de eso se ocupa el motor"));
    assert_eq!(pedido(&mesa), ["copiado"]);
    // En el nombre de un celular, pega.
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    mesa.tocar_texto("Cambiar nombre");
    assert!(mesa.ctx.text_edit_focused(), "el campo toma el teclado");
    pegar(&mut mesa, || Copiado::Texto { texto: "Sala\r\n2".into(), privado: false });
    assert!(pedido(&mesa).is_empty());
    assert!(matches!(&mesa.ventana.tarjeta, Tarjeta::Nombre(n) if n.contains("Sala") && !n.contains('\r')));
}

#[test]
fn copiar_y_cortar_siguen_llegando_a_los_campos() {
    let (mut mesa, _) = Mesa::nueva();
    let con = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    let mut eventos = vec![con(Key::C, ctrl), con(Key::X, ctrl), con(Key::Delete, Modifiers::SHIFT), con(Key::V, Modifiers::NONE)];
    mesa.ventana.teclas_de_copiar(&mesa.ctx, &mut eventos, || panic!("nada se pega"));
    assert!(matches!(eventos[..], [Event::Copy, Event::Cut, Event::Cut, Event::Key { key: Key::V, .. }]), "{eventos:?}");
    thread_local!(static COPIADO: RefCell<String> = const { RefCell::new(String::new()) });
    let _ = mesa.ctx.run_ui(RawInput::default(), |ui| {
        ui.ctx().send_cmd(OutputCommand::CopyText("Sala".into()));
        copiar_a_todos(ui.ctx(), |que| {
            COPIADO.with_borrow_mut(|c| c.push_str(que));
            true
        });
    });
    assert_eq!(COPIADO.take(), "Sala");
}

#[test]
fn se_confirma_y_cada_boton_manda_lo_suyo() {
    for (boton, orden) in [("Enviar", "ofrecer"), ("Cancelar", "descartar")] {
        let mut mesa = con_lista(lista(archivos(&FOTOS)));
        assert!(mesa.se_lee("Enviar 3 fotos a Uno") && mesa.se_lee("Playa.jpg") && mesa.se_lee("12,4 MB en total."));
        mesa.tocar_texto(boton);
        assert_eq!(pedido(&mesa), [orden]);
    }
    let mut mesa = con_lista(lista(archivos(&FOTOS)));
    mesa.tecla(Key::Escape);
    assert_eq!(pedido(&mesa), ["descartar"]);
    // Un toque fuera no tira lo que se juntó.
    mesa.tocar(30.0, 80.0);
    assert!(pedido(&mesa).is_empty());
}

#[test]
fn con_muchos_se_resume_y_se_puede_ver_la_lista() {
    let nombres: Vec<String> = (1..=6).map(|n| format!("Foto {n}.jpg")).collect();
    let muchos: Vec<(&str, u64)> = nombres.iter().map(|n| (n.as_str(), 1_000_000)).chain([("Acta.pdf", 200_000)]).collect();
    let mut mesa = con_lista(lista(archivos(&muchos)));
    assert!(mesa.se_lee("6 fotos") && !mesa.se_lee("Foto 1.jpg"));
    mesa.tocar_texto("Ver la lista");
    assert!(mesa.se_lee("Foto 1.jpg"));
    mesa.tocar_texto("Ver el resumen");
    assert!(!mesa.se_lee("Foto 1.jpg") && pedido(&mesa).is_empty());
}

#[test]
fn una_clave_sale_tapada_hasta_que_se_pide_verla() {
    let mut mesa = con_lista(lista(texto("muestra-sin-valor", true)));
    assert!(mesa.se_lee("Parece una clave") && mesa.se_lee("En tu celular también llegará tapada."));
    assert!(!mesa.se_lee("muestra-sin-valor"));
    mesa.tocar_texto("Ver");
    assert!(mesa.se_lee("muestra-sin-valor"));
    mesa.tocar_texto("Enviar igual");
    assert_eq!(pedido(&mesa), ["ofrecer"]);
    // Otra que venga después vuelve a salir tapada.
    mesa.vista.borrow_mut().envio.lista = Some(lista(texto("otra-sin-valor", true)));
    mesa.asentar();
    assert!(!mesa.se_lee("otra-sin-valor"));
}

/// Al salir, cada caja toma el teclado; con una clave, Intro no la manda.
#[test]
fn las_cajas_se_manejan_con_el_teclado() {
    for (oferta, orden) in [(archivos(&FOTOS), "ofrecer"), (texto("muestra-sin-valor", true), "descartar")] {
        let mut mesa = con_lista(lista(oferta));
        mesa.tecla(Key::Enter);
        assert_eq!(pedido(&mesa), [orden]);
    }
    // Lo de debajo no se alcanza: ni el modo de la voz ni sus vecinos.
    let mut mesa = con_lista(lista(archivos(&FOTOS)));
    for _ in 0..40 {
        mesa.tecla(Key::Tab);
        let suyo = mesa.ctx.memory(|m| m.focused()).and_then(|id| mesa.ctx.read_response(id)).map(|r| r.rect);
        let en_la_caja = |r: Rect| r.min.x >= 48.0 && r.max.x <= 432.0 && r.min.y >= 120.0 && r.max.y <= 412.0;
        let dentro = suyo.is_none_or(|r| r.min.x >= 472.0 || r.max.y <= 56.0 || en_la_caja(r));
        assert!(dentro, "el teclado llega a lo tapado: {suyo:?}");
    }
}

fn un_enlace() -> Lista {
    lista(Oferta::Enlace("https://www.youtube.com/watch?v=a1".into()))
}

/// El segundo clic de un doble clic en «Lo copiado» cae donde sale «Enviar».
#[test]
#[cfg(windows)]
fn un_doble_clic_en_lo_copiado_no_lo_envia() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar_texto("Enviar al celular");
    let fila = mesa.ctx.read_response(Id::unique("caja-escoge1")).expect("«Lo copiado»").rect;
    let (x, y) = (fila.max.x - 60.0, fila.center().y);
    mesa.pulsar(x, y);
    assert_eq!(pedido(&mesa), ["copiado"]);
    mesa.vista.borrow_mut().envio.lista = Some(un_enlace());
    mesa.cuadro(Vec::new());
    mesa.pulsar(x, y);
    assert!(pedido(&mesa).is_empty());
    // Leída, ahí mismo está el botón.
    mesa.asentar();
    mesa.pulsar(x, y);
    assert_eq!(pedido(&mesa), ["ofrecer"]);
}

/// Con Intro sin soltar en «Lo copiado», su repetición no pulsa «Enviar».
#[test]
#[cfg(windows)]
fn intro_mantenido_no_envia_lo_copiado() {
    let (mut mesa, _) = Mesa::nueva();
    let intro = |pressed| {
        vec![Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]
    };
    mesa.tocar_texto("Enviar al celular");
    mesa.tabular_hasta("caja-escoge1");
    mesa.cuadro(intro(true));
    assert_eq!(pedido(&mesa), ["copiado"]);
    mesa.vista.borrow_mut().envio.lista = Some(un_enlace());
    for _ in 0..40 {
        mesa.cuadro(intro(true));
    }
    assert!(pedido(&mesa).is_empty());
    mesa.cuadro(intro(false));
    mesa.tecla(Key::Enter);
    assert_eq!(pedido(&mesa), ["ofrecer"]);
}

/// La pregunta que la tapaba se va justo antes del toque.
#[test]
fn al_volver_tras_una_pregunta_la_lista_espera() {
    let mut mesa = con_lista(un_enlace());
    let enviar = caja_de(&mut mesa, "Enviar").center();
    let huella = mesa.vista.borrow().huella.expect("hay celular");
    let mut pregunta = envio(huella, false, Fase::Preguntando);
    pregunta.para_contestar = Some(Duration::from_secs(1));
    mesa.vista.borrow_mut().envio.envio = Some(pregunta);
    mesa.asentar();
    mesa.vista.borrow_mut().envio.envio = None;
    mesa.cuadro(Vec::new());
    mesa.pulsar(enviar.x, enviar.y);
    mesa.tecla(Key::Escape);
    assert!(pedido(&mesa).is_empty());
    mesa.asentar();
    // Y otra en su lugar, también.
    mesa.vista.borrow_mut().envio.lista = Some(un_enlace());
    mesa.cuadro(Vec::new());
    mesa.pulsar(enviar.x, enviar.y);
    assert!(pedido(&mesa).is_empty());
    mesa.asentar();
    mesa.pulsar(enviar.x, enviar.y);
    assert_eq!(pedido(&mesa), ["ofrecer"]);
}

/// La lista es del celular para el que se abrió: con otro en su lugar lo sigue
/// nombrando a él, y al no salir se dice por qué.
#[test]
fn con_otro_celular_se_dice_que_tomo_el_lugar() {
    let otro = Identidad::nueva().expect("identidad").huella();
    for (idioma, titulo, dice) in [
        (Idioma::Es, "Enviar 3 fotos a Pixel 8", "Otro celular tomó el lugar"),
        (Idioma::En, "Send 3 photos to Pixel 8", "Another phone took its place"),
    ] {
        let mut mesa = con_lista(Lista { para: Some(otro), ..lista(archivos(&FOTOS)) });
        mesa.ventana.ajustes.idioma = idioma;
        let ficha = Ficha { nombre: "Pixel 8".into(), ..Ficha::default() };
        mesa.vista.borrow_mut().fichas.insert(otro, ficha);
        assert!(mesa.se_lee(titulo));
        mesa.vista.borrow_mut().envio.no_salio = Some(NoSale::SinConexion);
        assert_eq!(pie(&mut mesa), [dice]);
    }
}

#[test]
fn la_pagina_de_un_url_no_se_llama_lo_copiado() {
    for (idioma, dice) in [
        (Idioma::Es, ["Esto es un enlace", "El archivo no pasa, pero la página sí.", "Enviarla"]),
        (Idioma::En, ["This is a link", "The file can't be sent, but the page can.", "Send it"]),
    ] {
        let mut mesa = con_lista(Lista { de_url: true, ..un_enlace() });
        mesa.ventana.ajustes.idioma = idioma;
        for que in dice.into_iter().chain(["youtube.com"]) {
            assert!(mesa.se_lee(que), "{que}");
        }
        mesa.tocar_texto(dice[2]);
        assert_eq!(pedido(&mesa), ["ofrecer"]);
    }
}

#[test]
fn una_app_se_llama_app_al_enviarla() {
    for (nombre, es, en) in [
        ("juego.apk", "Enviar una app a Uno", "Send an app to Uno"),
        ("instalador.exe", "Enviar un programa a Uno", "Send a program to Uno"),
        ("instalar.sh", "Enviar un programa a Uno", "Send a program to Uno"),
    ] {
        let mut mesa = con_lista(lista(archivos(&[(nombre, 1)])));
        assert!(mesa.se_lee(es), "{nombre}");
        mesa.ventana.ajustes.idioma = Idioma::En;
        assert!(mesa.se_lee(en), "{nombre}");
    }
}

#[test]
fn lo_copiado_se_ve_antes_de_salir() {
    let mut mesa = con_lista(lista(texto("Comprar pilas AA", false)));
    assert!(mesa.se_lee("Enviar lo copiado") && mesa.se_lee("Comprar pilas AA"));
    let mut mesa = con_lista(lista(Oferta::Enlace("https://www.youtube.com/watch?v=a1".into())));
    assert!(mesa.se_lee("youtube.com"));
    // Una captura que no se entiende no deja un hueco esperando para siempre.
    let mala = Some(Imagen(Arc::new(vec![1, 2, 3])));
    let mut mesa = con_lista(Lista { captura: mala, ..lista(archivos(&[("Captura.png", 2_000_000)])) });
    assert!(mesa.se_lee("Enviar lo copiado") && mesa.se_lee("Captura · 2 MB"));
}

#[test]
fn lo_que_se_queda_fuera_dice_su_porque() {
    let suya = |varios| Lista { fuera: Arc::new(varios), ..Lista::default() };
    let mut con_algo = lista(archivos(&FOTOS));
    con_algo.fuera = Arc::new(vec![
        fuera("Viajes", PorQue::Carpeta),
        fuera("Juego.lnk", PorQue::AccesoDirecto),
        fuera("Nota.lnk", PorQue::AccesoDirecto),
    ]);
    let mut mesa = con_lista(con_algo);
    assert!(mesa.se_lee("Viajes · Las carpetas no: envía un .zip"));
    assert!(mesa.se_lee("2 archivos · Los accesos directos no se envían"));
    // Sin nada que mandar, en el pie y sin caja.
    for (cual, dice) in [
        (fuera("Viajes", PorQue::Carpeta), "Las carpetas no: envía un .zip"),
        (fuera("Playa.jpg", PorQue::NoSeLeyo), "No se pudo leer Playa.jpg"),
        (fuera("", PorQue::NadaCopiado), "No hay nada copiado"),
    ] {
        let mut mesa = con_lista(suya(vec![cual]));
        assert_eq!(pie(&mut mesa), [dice]);
        assert!(!mesa.se_lee("Cancelar"));
        for _ in 0..110 {
            mesa.cuadro(Vec::new());
        }
        assert!(pedido(&mesa).contains(&"descartar".into()), "se quita solo: {dice}");
    }
}

#[test]
fn el_pie_dice_por_donde_va_y_deja_cancelar() {
    let casos: [(bool, Fase, bool, &[&str]); 5] = [
        (true, Fase::Esperando, false, &["Acepta en tu celular"]),
        (true, Fase::Pasando(0), false, &["Enviando", "42 %"]),
        (true, Fase::Pasando(0), true, &["Más lento, por el sonido", "42 %"]),
        (false, Fase::Pasando(2), false, &["Recibiendo 3 de 3", "42 %"]),
        (false, Fase::Guardando(1), false, &["Recibiendo 2 de 3", "42 %"]),
    ];
    for (sale, fase, lento, dice) in casos {
        let mut mesa = con_envio(Idioma::Es, sale, fase, |e| e.envio.lento = lento);
        assert_eq!(pie(&mut mesa), dice);
        sin_montarse(&mut mesa, dice[0]);
        assert!(mesa.proximo_cuadro() > Duration::from_millis(30), "{}: no a cada cuadro", dice[0]);
        assert!(pedido(&mesa).is_empty());
        mesa.tocar(748.0 - 6.0, 470.0);
        let _ = pie(&mut mesa);
    }
    // Los que la persona no aceptó no se cuentan.
    let mut mesa = con_envio(Idioma::Es, false, Fase::Pasando(2), |e| e.envio.aceptados = 0b101);
    assert_eq!(pie(&mut mesa), ["Recibiendo 2 de 2", "42 %"]);
}

#[test]
fn la_x_del_pie_cancela_ese_envio() {
    for fase in [Fase::Esperando, Fase::Pasando(0)] {
        let mut mesa = con_envio(Idioma::Es, true, fase, |_| {});
        let suya = mesa.ctx.read_response(Id::unique("pie-cancelar")).expect("tiene su ×").rect.center();
        mesa.tocar(suya.x, suya.y);
        assert_eq!(pedido(&mesa), ["cancelar 7"]);
        // Y con el teclado, que se ve dónde está.
        mesa.tabular_hasta("pie-cancelar");
        assert!(mesa.aro().is_some());
        mesa.tecla(Key::Enter);
        assert_eq!(pedido(&mesa), ["cancelar 7"]);
    }
}

#[test]
#[cfg(windows)]
fn el_antivirus_se_nombra_solo_mientras_mira() {
    let de = |nombre: &'static str, sale, fase| {
        let mut mesa = con_envio(Idioma::Es, sale, fase, |e| {
            e.envio.oferta = Arc::new(archivos(&[(nombre, 100)]));
            (e.envio.aceptados, e.envio.resultados) = (1, vec![None]);
        });
        pie(&mut mesa).join(" ")
    };
    const DICE: &str = "Tu antivirus lo está revisando…";
    assert_eq!(de("ajustes.exe", false, Fase::Guardando(0)), DICE);
    assert_eq!(de("fotos.zip", false, Fase::Guardando(0)), DICE);
    assert_eq!(de("ajustes.exe", false, Fase::Pasando(0)), "Recibiendo 42 %");
    assert_eq!(de("Playa.jpg", false, Fase::Guardando(0)), "Recibiendo 42 %");
    assert_eq!(de("ajustes.exe", true, Fase::Guardando(0)), "Enviando 42 %");
}

/// Cada final, en los dos idiomas: si sale de la PC, cómo quedó, cuántos quedan
/// por repetir, lo que se lee y lo que pide su enlace.
#[test]
fn cada_final_dice_lo_que_paso() {
    use Final::{Cancelado, Contesto as Dijo, Corte as Cortado, Fallo, Listo, SinAvance};
    use Resultado as R;
    let g = Some(R::Guardado);
    // En Linux no hay con qué copiar.
    let segun = |windows, linux| if cfg!(windows) { windows } else { linux };
    let guardado = segun("Guardado|Copiar|Mostrar", "Guardado en Descargas|Mostrar");
    let saved = segun("Saved|Copy|Show", "Saved to Downloads|Show");
    let dos = segun("Llegaron 2 de 3|Copiar|Mostrar", "Llegaron 2 de 3|Mostrar");
    let two = segun("2 of 3 arrived|Copy|Show", "2 of 3 arrived|Show");
    let una = segun("Llegó 1 de 3|Copiar|Mostrar", "Llegó 1 de 3|Mostrar");
    let one = segun("1 of 3 arrived|Copy|Show", "1 of 3 arrived|Show");
    type Caso = (bool, Final, [Option<R>; 3], usize, &'static str, &'static str, Option<&'static str>);
    let casos: Vec<Caso> = vec![
        (true, Listo, [g; 3], 0, "Llegó a tu celular", "It reached your phone", None),
        (false, Listo, [g; 3], 0, guardado, saved, Some("descargas")),
        (true, Listo, [g, g, Some(R::Fallo)], 1, "Llegaron 2 de 3|Enviar el resto", "2 of 3 arrived|Send the rest", Some("repetir")),
        (false, Listo, [g, Some(R::NoSeLeyo), None], 0, una, one, Some("descargas")),
        (false, Listo, [Some(R::Antivirus); 3], 0, "Tu antivirus lo quitó", "Your antivirus removed it", None),
        (false, Listo, [Some(R::SinProteger); 3], 0, "No se pudo proteger. Se borró", "Couldn't protect it. Deleted", None),
        (false, Listo, [Some(R::NoLoDejo); 3], 0, "Windows no dejó guardarlo", "Windows didn't let it be saved", None),
        (false, Listo, [Some(R::SinEspacio); 3], 0, "No hay espacio en la PC", "Your PC is out of space", None),
        (true, Listo, [Some(R::NoSeLeyo); 3], 3, "No se pudo leer Playa.jpg|Otra vez", "Couldn't read Playa.jpg|Try again", Some("repetir")),
        (true, Listo, [g, g, Some(R::NoAceptado)], 0, "Llegaron 2 de 3", "2 of 3 arrived", None),
        (false, Listo, [g, g, Some(R::NoAceptado)], 0, dos, two, Some("descargas")),
        (false, Cortado(None), [g, g, None], 0, dos, two, Some("descargas")),
        (true, Dijo(Contesto::Rechazado), [None; 3], 0, "Tu celular no lo aceptó", "Your phone didn't accept it", None),
        (true, Dijo(Contesto::NadieContesto), [None; 3], 3, "Nadie contestó en tu celular|Otra vez", "Nobody answered on your phone|Try again", Some("repetir")),
        (true, Dijo(Contesto::SinEspacio(9)), [None; 3], 0, "No hay espacio en tu celular", "Your phone is out of space", None),
        (true, Dijo(Contesto::Ocupado), [None; 3], 3, "Tu celular está con otro envío|Otra vez", "Your phone is busy with another transfer|Try again", Some("repetir")),
        (true, Dijo(Contesto::NoRecibo), [None; 3], 0, "Tu celular no recibe de esta PC", "Your phone doesn't receive from this PC", None),
        (true, Dijo(Contesto::EnPausa(60)), [None; 3], 0, "Tu celular no acepta envíos por ahora", "Your phone isn't accepting transfers for now", None),
        (true, Dijo(Contesto::NoALaVista), [None; 3], 3, "RustWaves no está a la vista en tu celular|Otra vez", "RustWaves isn't on screen on your phone|Try again", Some("repetir")),
        (false, Dijo(Contesto::NadieContesto), [None; 3], 0, "Uno quiso enviarte 3 fotos", "Uno wanted to send you 3 photos", None),
        (true, Cancelado { por_mi: false }, [None; 3], 0, "Lo cancelaron en tu celular", "It was cancelled on your phone", None),
        (true, Cortado(None), [None; 3], 3, "Se cortó la conexión|Otra vez", "The connection was lost|Try again", Some("repetir")),
        (true, SinAvance, [None; 3], 3, "Se cortó la conexión|Otra vez", "The connection was lost|Try again", Some("repetir")),
        (true, Fallo, [g, None, None], 2, "Llegó 1 de 3|Enviar el resto", "1 of 3 arrived|Send the rest", Some("repetir")),
        (true, Cortado(Some(Corte::Reemplazado)), [None; 3], 0, "Otro celular tomó el lugar", "Another phone took its place", None),
    ];
    for (sale, fin, resultados, por_repetir, es, en, pide) in casos {
        for (idioma, dice) in [(Idioma::Es, es), (Idioma::En, en)] {
            let mut mesa = con_envio(idioma, sale, Fase::Fin(fin), |e| {
                (e.envio.resultados, e.por_repetir) = (resultados.into(), por_repetir);
            });
            assert_eq!(pie(&mut mesa).join("|"), dice);
            sin_montarse(&mut mesa, dice);
            assert!(pedido(&mesa).is_empty(), "{dice}");
            for (i, accion) in dice.split('|').skip(1).enumerate() {
                let pide = if ["Copiar", "Copy"].contains(&accion) { Some("copiar 7") } else { pide };
                // Por su sitio: «Copiar» también se lee junto al nombre del cable, y ese copia de verdad.
                let suya = mesa.ctx.read_response(Id::unique(format!("pie-enlace{i}"))).expect("la acción").rect.center();
                mesa.tocar(suya.x, suya.y);
                assert_eq!(pedido(&mesa).first().map(String::as_str), pide, "{dice}: {accion}");
            }
        }
    }
    // Un enlace o un texto no llevan archivos que contar.
    for oferta in [Oferta::Enlace("https://ejemplo.pe/".into()), texto("hola", false)] {
        let mut mesa = con_envio(Idioma::Es, true, Fase::Fin(Listo), |e| {
            (e.envio.oferta, e.envio.resultados) = (Arc::new(oferta), Vec::new());
        });
        assert_eq!(pie(&mut mesa), ["Llegó a tu celular"]);
    }
}

/// Los más largos y los que llevan más cosas al lado, con la letra más grande y con
/// una ancha: nada se sale del pie ni se pisa.
#[test]
fn con_cualquier_letra_el_pie_cabe() {
    use letras::{Fuente, Letras, Parte};
    let todas = |como: fn(Letras, Parte) -> Letras| Parte::TODAS.into_iter().fold(Letras::default(), como);
    let grande = todas(|l, p| l.paso(p, 2).expect("se puede subir dos"));
    let mut casos = vec![("de fábrica", Letras::default()), ("todo +2", grande)];
    if let Some(ancha) = letras::instaladas().into_iter().find(|n| ["Verdana", "DejaVu Sans"].contains(n)) {
        let l = Parte::TODAS.into_iter().fold(Letras::default(), |l, p| l.con_fuente(p, Fuente::Otra(ancha)).con_peso(p, 700));
        casos.push((ancha, l));
    }
    let en_pausa = Fase::Fin(Final::Contesto(Contesto::EnPausa(60)));
    let no_a_la_vista = Fase::Fin(Final::Contesto(Contesto::NoALaVista));
    let listo = Some(Fase::Fin(Final::Listo));
    let igual: fn(&mut EnMarcha) = |_| {};
    let sin_otro: fn(&mut EnMarcha) = |e| e.nombres.clear();
    let ancho: fn(&mut EnMarcha) = |e| _ = e.nombres.insert(0, "W".repeat(20) + ".pdf");
    let algunos: fn(&mut EnMarcha) = |e| {
        e.envio.oferta = Arc::new(archivos(&[("Playa.jpg", 9); 100]));
        e.envio.resultados = vec![Some(Resultado::NoAceptado); 100];
        e.envio.resultados[..62].fill(Some(Resultado::Guardado));
    };
    let mut fallos = Vec::new();
    for (idioma, (letra, letras)) in [Idioma::Es, Idioma::En].into_iter().flat_map(|i| casos.iter().map(move |c| (i, c))) {
        for (sale, fase, cambiar, copiado, espera) in [
            (true, None, igual, None),
            (true, Some(Fase::Pasando(0)), igual, None),
            (false, Some(Fase::Pasando(2)), igual, None),
            (true, Some(en_pausa), igual, None),
            (true, Some(no_a_la_vista), igual, None),
            (false, listo, igual, None),
            (false, listo, ancho, None),
            (false, listo, sin_otro, None),
            (false, listo, algunos, None),
            (false, listo, igual, Some(true)),
            (false, listo, igual, Some(false)),
        ]
        .into_iter()
        .map(|(sale, fase, cambiar, copiado)| (sale, fase, cambiar, copiado, None))
        .chain(espera::CASOS.map(|que| (true, listo, igual, None, Some(que))))
        {
            let mut mesa = con_envio(idioma, sale, fase.unwrap_or(Fase::Preguntando), |e| {
                (e.envio.lento, e.por_repetir) = (true, if sale { 3 } else { 0 });
                e.envio.oferta = Arc::new(archivos(&[("Presupuesto de la obra de la casa.pdf", 9)]));
                (e.envio.aceptados, e.envio.resultados) = (1, vec![Some(Resultado::Guardado)]);
                e.nombres.insert(0, "Presupuesto de la obra de la casa (2).pdf".into());
                cambiar(e);
            });
            if fase.is_none() {
                mesa.vista.borrow_mut().envio.envio = None;
            }
            if let Some(poner) = espera {
                mesa.vista.borrow_mut().envio.envio = None;
                poner(&mut mesa.vista.borrow_mut());
            }
            mesa.vista.borrow_mut().envio.copiado = copiado;
            mesa.ventana.ajustes = Ajustes { letras: *letras, ..Ajustes::de_fabrica(idioma) };
            mesa.asentar();
            let donde = format!("{letra} {idioma:?} {}", if espera.is_some() { "espera".into() } else { format!("{fase:?}") });
            let escrito = mesa.escrito();
            let suyo: Vec<_> =
                escrito.iter().filter(|(que, c)| !que.is_empty() && c.min.x > 472.0 && c.center().y > 452.0).collect();
            assert!(!suyo.is_empty(), "{donde}");
            let mitad = Rect::from_min_max(pos2(480.0, 452.0), pos2(632.0, 488.0));
            for (que, caja) in &suyo {
                let entero = Rect::from_min_max(pos2(480.0, 452.0), pos2(760.0, 488.0));
                let zona = match fase {
                    Some(_) => entero,
                    None if caja.min.x < mitad.max.x => mitad,
                    None => entero.with_min_x(640.0),
                };
                if !zona.contains_rect(*caja) {
                    fallos.push(format!("{donde}: se sale «{que}» {caja:?}"));
                }
            }
            for (n, (que, caja)) in suyo.iter().enumerate() {
                for (otro, _) in suyo[n + 1..].iter().filter(|(_, c)| caja.shrink(1.0).intersects(*c)) {
                    fallos.push(format!("{donde}: «{que}» sobre «{otro}»"));
                }
            }
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

#[test]
fn guardado_dice_con_que_nombre_quedo_y_si_es_un_programa() {
    let de = |nombre: &'static str, otro: Option<&'static str>| {
        let mut mesa = con_envio(Idioma::Es, false, Fase::Fin(Final::Listo), |e| {
            e.envio.oferta = Arc::new(archivos(&[(nombre, 100)]));
            e.envio.resultados = vec![Some(Resultado::Guardado)];
            e.nombres.extend(otro.map(|o| (0, o.to_string())));
        });
        pie(&mut mesa).join("|")
    };
    let copiar = if cfg!(windows) { "|Copiar" } else { "" };
    // El nombre, siempre en su renglón.
    assert_eq!(de("Playa.jpg", Some("Playa (1).jpg")), format!("Guardado como\nPlaya (1).jpg{copiar}|Mostrar"));
    assert_eq!(de("fotos.zip", Some("fotos (1).zip")), "Guardado como\nfotos (1).zip|Mostrar");
    assert_eq!(de("fotos.zip", None), "Guardado en Descargas|Mostrar");
    #[cfg(windows)]
    assert_eq!(de("ajustes.exe", None), "Programa guardado|Mostrar");
}

/// Uno que llegó entero a esta PC.
fn guardado(idioma: Idioma, nombre: &str, otro: Option<&str>) -> Mesa {
    con_envio(idioma, false, Fase::Fin(Final::Listo), |e| {
        e.envio.oferta = Arc::new(archivos(&[(nombre, 100)]));
        e.envio.resultados = vec![Some(Resultado::Guardado)];
        e.nombres.extend(otro.map(|o| (0, o.to_string())));
    })
}

/// Pasa ese tiempo sin tocar nada, con la ventana delante o no.
fn pasan(mesa: &mut Mesa, segundos: f64, delante: bool) {
    let hasta = mesa.reloj + segundos;
    while mesa.reloj < hasta {
        let entrada = RawInput { focused: delante, ..mesa.entrada(Vec::new()) };
        mesa.dibujar(entrada);
    }
}

#[test]
fn un_nombre_largo_en_el_pie_ensena_su_final() {
    let suyo = "Presupuesto de la obra de la casa (2).pdf";
    let mut mesa = guardado(Idioma::Es, "Presupuesto de la obra de la casa.pdf", Some(suyo));
    let dice = pie(&mut mesa).remove(0);
    let nombre = dice.strip_prefix("Guardado como\n").expect("en dos renglones");
    assert!(nombre.starts_with("Pres") && nombre.contains('…') && nombre.ends_with(" (2).pdf"), "{nombre}");
}

#[test]
#[cfg(windows)]
fn mostrar_junto_a_copiar_no_cierra_el_renglon() {
    let mut mesa = guardado(Idioma::Es, "Playa.jpg", None);
    mesa.tocar_texto("Mostrar");
    assert_eq!(pedido(&mesa), ["descargas"]);
    assert_eq!(pie(&mut mesa), ["Guardado", "Copiar", "Mostrar"]);
    // Sola, lo cierra.
    let mut mesa = guardado(Idioma::Es, "ajustes.exe", None);
    mesa.tocar_texto("Mostrar");
    assert_eq!(pedido(&mesa)[..2], ["descargas", "visto 7"]);
}

#[test]
fn copiado_dura_lo_suyo_y_se_da_por_visto() {
    for (idioma, dice) in
        [(Idioma::Es, "Copiado. Pégalo con Ctrl + V"), (Idioma::En, "Copied. Paste it with Ctrl + V")]
    {
        let mut mesa = guardado(idioma, "Playa.jpg", None);
        pasan(&mut mesa, 15.0, true);
        mesa.vista.borrow_mut().envio.copiado = Some(true);
        assert_eq!(pie(&mut mesa), [dice]);
        // Sin la ventana delante, espera.
        pasan(&mut mesa, 10.0, false);
        pasan(&mut mesa, 5.0, true);
        assert_eq!(pie(&mut mesa), [dice], "no hereda lo que ya había pasado");
        assert!(pedido(&mesa).is_empty());
        pasan(&mut mesa, 1.2, true);
        assert_eq!(pedido(&mesa).first().map(String::as_str), Some("visto 7"));
    }
}

#[test]
fn si_no_se_pudo_copiar_otra_vez_lo_repite() {
    for (idioma, dice) in [(Idioma::Es, ["No se pudo copiar", "Otra vez"]), (Idioma::En, ["Couldn't copy it", "Try again"])] {
        let mut mesa = guardado(idioma, "Playa.jpg", None);
        mesa.vista.borrow_mut().envio.copiado = Some(false);
        assert_eq!(pie(&mut mesa), dice);
        sin_montarse(&mut mesa, dice[0]);
        pasan(&mut mesa, 15.0, true);
        mesa.tocar_texto(dice[1]);
        assert_eq!(pedido(&mesa), ["copiar 7"]);
        // Sigue sin poderse: los 20 segundos empiezan de nuevo.
        pasan(&mut mesa, 15.0, true);
        assert!(pedido(&mesa).is_empty());
        pasan(&mut mesa, 5.0, true);
        assert_eq!(pedido(&mesa).first().map(String::as_str), Some("visto 7"));
    }
}

#[test]
#[cfg(windows)]
fn a_copiar_se_llega_antes_que_a_mostrar_con_el_teclado() {
    let mut mesa = guardado(Idioma::Es, "Playa.jpg", None);
    mesa.tabular_hasta("pie-enlace0");
    assert!(!mesa.pasados.contains(&Id::unique("pie-enlace1")), "«Mostrar» va después");
    assert!(mesa.aro().is_some());
    mesa.tecla(Key::Enter);
    assert_eq!(pedido(&mesa), ["copiar 7"]);
    mesa.tecla(Key::Tab);
    assert!(mesa.enfocado("pie-enlace1") && mesa.aro().is_some());
}

/// De «Guardado» a «Copiado» en 0,2 segundos, solo si Windows anima.
#[test]
fn copiado_aparece_poco_a_poco() {
    let mut mesa = guardado(Idioma::Es, "Playa.jpg", None);
    mesa.asentar();
    let mut color = |copiado| {
        mesa.vista.borrow_mut().envio.copiado = copiado;
        let entrada = mesa.entrada(Vec::new());
        let ventana = &mut mesa.ventana;
        let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        salida.shapes.iter().find_map(|c| match &c.shape {
            Shape::Text(t) if ["Guardado", "Guardado en Descargas", "Copiado. Pégalo con Ctrl + V"].contains(&t.galley.text()) => {
                Some(t.fallback_color)
            }
            _ => None,
        })
    };
    assert_eq!(color(None), Some(piezas::TEXTO));
    let entrando = color(Some(true));
    assert_eq!(entrando != Some(piezas::TEXTO), crate::plataforma::animaciones(), "{entrando:?}");
    for _ in 0..5 {
        color(Some(true));
    }
    assert_eq!(color(Some(true)), Some(piezas::TEXTO));
}

#[test]
fn lo_que_acabo_se_va_solo_y_se_da_por_visto() {
    let espera = |mesa: &mut Mesa, cuadros: usize, delante: bool| {
        for _ in 0..cuadros {
            let entrada = RawInput { focused: delante, ..mesa.entrada(Vec::new()) };
            mesa.dibujar(entrada);
        }
    };
    let mut mesa = con_envio(Idioma::Es, true, Fase::Fin(Final::Listo), |e| {
        e.envio.resultados = vec![Some(Resultado::Guardado); 3];
    });
    // Sin la ventana delante, espera: nadie lo ha leído.
    espera(&mut mesa, 200, false);
    assert!(pedido(&mesa).is_empty());
    espera(&mut mesa, 60, true);
    assert!(pedido(&mesa).is_empty(), "aún se está leyendo");
    espera(&mut mesa, 65, true);
    assert_eq!(pedido(&mesa).first().map(String::as_str), Some("visto 7"));
    // Lo que canceló la persona no se le cuenta: se olvida ya.
    let mesa = con_envio(Idioma::Es, true, Fase::Fin(Final::Cancelado { por_mi: true }), |_| {});
    assert_eq!(pedido(&mesa).first().map(String::as_str), Some("visto 7"));
}

#[test]
fn repetir_con_otro_celular_dice_que_no_esta() {
    let mut mesa = con_envio(Idioma::Es, true, Fase::Fin(Final::SinAvance), |e| e.por_repetir = 3);
    mesa.vista.borrow_mut().envio.no_salio = Some(NoSale::SinConexion);
    mesa.cuadro(Vec::new());
    assert_eq!(pie(&mut mesa), ["Tu celular no está conectado"]);
    for _ in 0..110 {
        mesa.cuadro(Vec::new());
    }
    assert_eq!(pedido(&mesa).first().map(String::as_str), Some("descartar"));
}

#[test]
fn en_reposo_no_se_redibuja() {
    let (mut mesa, _) = Mesa::con(|v| v.mic = Mic::Apagado);
    let quieta = mesa.proximo_cuadro();
    assert!(quieta >= Duration::from_secs(1), "{quieta:?}");
    mesa.ventana.abrir_enviar();
    let abierta = mesa.proximo_cuadro();
    assert!(abierta >= quieta.min(Duration::from_secs(3600)), "{abierta:?}");
}

#[test]
fn actualizar_a_mitad_de_un_envio_se_pregunta() {
    for (idioma, hay, corta, ahora, despues) in [
        (Idioma::Es, "Hay un envío a medias", "Si cierras RustWaves, se corta.", "Actualizar ahora", "Después"),
        (Idioma::En, "A transfer is in progress", "If you quit RustWaves, it stops.", "Update now", "Later"),
    ] {
        // Con el micrófono también: el sonido vuelve solo, el envío no.
        for mic in [Mic::Apagado, Mic::Encendido] {
            let (mut mesa, buscada) = Mesa::buscando(con_instalador, |v| v.mic = mic);
            mesa.ventana.ajustes.idioma = idioma;
            let huella = mesa.vista.borrow().huella.expect("hay celular");
            mesa.vista.borrow_mut().envio.envio = Some(envio(huella, true, Fase::Pasando(0)));
            // Empezó mientras bajaba.
            buscada.vista.borrow_mut().cambio = Cambio::Espera;
            mesa.en_acerca();
            assert!(mesa.se_lee(hay) && mesa.se_lee(corta), "{idioma:?} {mic:?}");
            mesa.tocar_texto(despues);
            assert_eq!(Mesa::pedido(&buscada), ["cancelar"]);
            mesa.tocar_texto(ahora);
            assert_eq!(Mesa::pedido(&buscada), ["actualizar y cortar"]);
            // Al acabar el envío ya no hay nada de eso que cortar.
            mesa.vista.borrow_mut().envio.envio = None;
            assert!(!mesa.se_lee(hay));
        }
    }
}

#[test]
fn solo_si_cierra_la_persona_se_pregunta_por_el_envio() {
    // La X sin icono.
    let mut mesa = con_envio(Idioma::Es, true, Fase::Pasando(0), |_| {});
    mesa.cerrar();
    assert!(mesa.pidio(&ViewportCommand::CancelClose) && mesa.ventana.saliendo.is_none());
    mesa.asentar();
    assert!(mesa.se_lee("Hay un envío a medias"));
    mesa.tocar_texto("Seguir");
    assert!(!mesa.se_lee("Hay un envío a medias") && mesa.ventana.saliendo.is_none());
    mesa.cerrar();
    mesa.asentar();
    mesa.tocar_texto("Cerrar igual");
    assert!(mesa.ventana.saliendo.is_some() || mesa.pidio(&ViewportCommand::Close));

    // El instalador, la actualización y Windows cierran sin preguntar.
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    let huella = mesa.vista.borrow().huella.expect("hay celular");
    mesa.vista.borrow_mut().envio.envio = Some(envio(huella, true, Fase::Pasando(0)));
    reloj.pedidos.borrow_mut().push(Evento::Cerrar);
    mesa.cuadro(Vec::new());
    assert!(!mesa.se_lee("Hay un envío a medias"));
    assert!(mesa.ventana.saliendo.is_some() || mesa.pidio(&ViewportCommand::Close));

    // Con icono, la X solo la esconde.
    let (mut mesa, _) = Mesa::con_reloj(|_| {});
    mesa.vista.borrow_mut().envio.envio = Some(envio(huella, true, Fase::Pasando(0)));
    mesa.cerrar();
    assert!(mesa.ventana.escondida && !mesa.se_lee("Hay un envío a medias"));
}
