//! La ventana tocada de verdad, sin abrirla: cada botón manda lo que dice.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread::sleep;
use std::time::Duration;

use eframe::egui::{
    Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, ViewportEvent, ViewportId, pos2, vec2,
};
use enlace::estado::{App, Clase};
use enlace::identidad::Identidad;
use enlace::voz::{Acople, Agudos, Captura, Efecto, Graves, Perfil, Voz as AjustesVoz};

use super::textos::Idioma;
use super::*;
use crate::fichas::Ficha;

struct Anota {
    vista: Vista,
    mezcla: Mezcla,
    ordenes: Rc<RefCell<Vec<Orden>>>,
}

impl Fuente for Anota {
    fn vista(&self) -> Vista {
        self.vista.clone()
    }

    fn mezcla(&self) -> &Mezcla {
        &self.mezcla
    }

    fn ordenar(&self, orden: Orden) {
        if let Orden::Ajustar(_, pedida, campos) = orden {
            self.mezcla.ajustar(pedida, campos);
        }
        self.ordenes.borrow_mut().push(orden);
    }
}

struct Mesa {
    ctx: Context,
    ventana: Ventana,
    ordenes: Rc<RefCell<Vec<Orden>>>,
    reloj: f64,
}

impl Mesa {
    fn nueva() -> (Mesa, Huella) {
        Mesa::con(|_| {})
    }

    fn con(cambiar: impl FnOnce(&mut Vista)) -> (Mesa, Huella) {
        let huella = Identidad::nueva().expect("identidad").huella();
        let mut vista = Vista {
            conexion: Conexion::Conectado,
            mic: Mic::Encendido,
            huella: Some(huella),
            conocidos: vec![huella],
            fichas: [(huella, Ficha { nombre: "Uno".into(), ..Ficha::default() })].into(),
            cable: true,
            ..Vista::default()
        };
        cambiar(&mut vista);
        let ordenes = Rc::new(RefCell::new(Vec::new()));
        let fuente = Anota { vista, mezcla: Mezcla::nueva(Duration::ZERO), ordenes: ordenes.clone() };
        let ctx = Context::default();
        piezas::letras(&ctx);
        let carpeta = std::env::temp_dir().join(format!("rustwaves-toques-{huella}"));
        let ventana = Ventana::con(Box::new(fuente), carpeta, Pestana::Voz, Ajustes::de_fabrica(Idioma::Es), false, false);
        let mut mesa = Mesa { ctx, ventana, ordenes, reloj: 0.0 };
        mesa.cuadro(Vec::new());
        (mesa, huella)
    }

    fn cuadro(&mut self, events: Vec<Event>) {
        let entrada = self.entrada(events);
        self.dibujar(entrada);
    }

    /// El cuadro en que Windows pide cerrar la ventana.
    fn cerrar(&mut self) {
        let mut entrada = self.entrada(Vec::new());
        entrada.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
        self.dibujar(entrada);
    }

    fn entrada(&mut self, events: Vec<Event>) -> RawInput {
        self.reloj += 0.05;
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(TAMANO[0], TAMANO[1]))),
            time: Some(self.reloj),
            events,
            ..RawInput::default()
        }
    }

    fn dibujar(&mut self, entrada: RawInput) {
        let ventana = &mut self.ventana;
        // Sin pantalla no hay quien suba las letras a la gráfica: se descartan.
        self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui)).textures_delta.clear();
    }

    /// Todo lo escrito en un cuadro, cada texto con su caja.
    fn escrito(&mut self) -> Vec<(String, Rect)> {
        let entrada = self.entrada(Vec::new());
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        salida
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect())),
                _ => None,
            })
            .collect()
    }

    fn tocar(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        let boton = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(pos)]);
        self.cuadro(vec![boton(true)]);
        self.cuadro(vec![boton(false)]);
        self.cuadro(Vec::new());
    }

    /// Si algo escrito en pantalla contiene esto.
    fn se_lee(&mut self, que: &str) -> bool {
        self.escrito().iter().any(|(t, _)| t.contains(que))
    }

    /// Toca el centro del primer texto igual a `que`, bajo la barra.
    fn tocar_texto(&mut self, que: &str) {
        let escrito = self.escrito();
        let (_, caja) = escrito
            .iter()
            .find(|(t, caja)| t == que && caja.min.y > 48.0)
            .unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}"));
        self.tocar(caja.center().x, caja.center().y);
    }

    fn mandado(&self) -> Vec<Orden> {
        self.ordenes.borrow_mut().drain(..).collect()
    }

    /// La única orden de ajuste que salió.
    fn ajuste(&self) -> (AjustesVoz, u16) {
        match self.mandado().as_slice() {
            [Orden::Ajustar(_, voz, campos)] => (*voz, *campos),
            otras => panic!("se esperaba un ajuste y salió {}", otras.len()),
        }
    }
}

#[test]
fn la_linea_del_microfono_dice_cual_y_no_se_sale() {
    let largo = "Audífonos con un nombre larguísimo 3000";
    let (mut mesa, _) = Mesa::con(|v| v.usado = Some((Clase::Bluetooth, true, largo.into())));
    let escrito = mesa.escrito();
    // Bajo la barra: arriba hay una pestaña que también dice «Micrófono».
    let caja = |que: &str| {
        let bajo_la_barra = |(t, caja): &&(String, Rect)| t == que && caja.min.y > 48.0;
        escrito.iter().find(bajo_la_barra).unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}")).1
    };
    let (titulo, nombre, respaldo) = (caja("Micrófono"), caja(largo), caja("· de respaldo"));
    assert!(titulo.max.x <= nombre.min.x && nombre.max.x <= respaldo.min.x, "{titulo:?} {nombre:?} {respaldo:?}");
    assert!(respaldo.max.x <= TAMANO[0] - 8.0, "{respaldo:?}");
    // Sin dato no hay línea (la pestaña de arriba se llama igual).
    let (mut mesa, _) = Mesa::nueva();
    assert!(mesa.escrito().iter().all(|(t, caja)| t != "Micrófono" || caja.max.y < 48.0));
}

#[cfg(windows)]
#[test]
fn la_pestana_parlante_manda_encender_y_apagar() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(338.0, 24.0);
    assert_eq!(mesa.ventana.pestana, Pestana::Parlante);
    // El selector de abajo, a 62 del pie de la escena: «Todo» y «Apagado».
    mesa.tocar(184.0, 426.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(true)]));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    let escrito: Vec<String> = mesa.escrito().into_iter().map(|(t, _)| t).collect();
    for que in ["Tu PC suena en el celular", "Todo el sonido", "En vivo"] {
        assert!(escrito.iter().any(|t| t == que), "falta «{que}»: {escrito:?}");
    }
    mesa.tocar(296.0, 426.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(false)]));
}

#[test]
fn se_elige_si_la_pc_sigue_sonando() {
    // Sin mandar nada no hay qué elegir.
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(!mesa.se_lee("Solo el celular"));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(mesa.se_lee("PC y celular") && mesa.se_lee("Tu PC suena en el celular"));
    mesa.tocar(308.0, 380.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SoloCelular(true)]));

    mesa.ventana.fuente.mezcla().fijar_solo_celular(true);
    for que in ["Suena solo en el celular", "La PC está en silencio. Vuelve a sonar al apagar."] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }
    // En la columna de la derecha, además del selector.
    assert_eq!(mesa.escrito().iter().filter(|(t, _)| t == "Solo el celular").count(), 2);
    mesa.tocar(172.0, 380.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SoloCelular(false)]));
}

#[test]
fn por_app_se_enciende_abajo_y_cada_app_dice_donde_suena() {
    // Apagado: «Por app» enciende y cambia de modo a la vez.
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tocar_texto("Por app");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(true), Orden::Parlante(true)]));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tocar_texto("Por app");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(true)]));

    mesa.ventana.fuente.mezcla().fijar_por_app(true);
    assert!(mesa.se_lee("Nada está sonando en la PC.") && !mesa.se_lee("PC y celular"));

    let largo = "Un programa con un nombre que no cabe de ninguna manera en su fila";
    let app = |id, nombre: &str| (App { id, elegida: false, nombre: nombre.into() }, 0.5);
    mesa.ventana.fuente.mezcla().publicar_apps(vec![app(1, "foobar2000"), app(2, largo)], Vec::new());
    for que in ["Elige qué mandar al celular", "Todo sigue sonando en la PC.", "Ninguna app"] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }
    // El nombre largo no llega a los botones de su fila.
    let escrito = mesa.escrito();
    let caja = |que: &str| escrito.iter().find(|(t, _)| t.starts_with(que)).unwrap().1;
    assert!(caja("Un programa").max.x <= 322.0, "{:?}", caja("Un programa"));

    mesa.tocar_texto("Celular");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::ElegirApp(1, true)]));
    mesa.ventana.fuente.mezcla().elegir_app(1, true);
    // En la fila, en la línea de arriba y en la columna de la derecha.
    assert_eq!(mesa.escrito().iter().filter(|(t, _)| t == "foobar2000").count(), 3);
    assert!(mesa.se_lee("Suena en el celular") && mesa.se_lee("Al apagar, cada app recupera su volumen."));
    mesa.tocar_texto("PC");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::ElegirApp(1, false)]));

    mesa.ventana.fuente.mezcla().elegir_app(2, true);
    assert!(mesa.se_lee("2 apps"));
    mesa.tocar_texto("Todo");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(false)]));
    mesa.tocar_texto("Apagado");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(false)]));
}

#[test]
fn si_windows_suena_por_el_cable_se_avisa_en_las_dos_pestanas() {
    let (mut mesa, _) = Mesa::nueva();
    assert!(!mesa.se_lee("Windows suena por"));
    let (mut mesa, _) = Mesa::con(|v| v.por_cable = true);
    for pestana in [Pestana::Voz, Pestana::Parlante] {
        mesa.ventana.pestana = pestana;
        for que in ["Windows suena por «CABLE Input»", "Abrir sonido de Windows", "Emparejar otro celular"] {
            assert!(mesa.se_lee(que), "falta «{que}»");
        }
    }
}

#[test]
fn la_ayuda_se_abre_y_entendido_la_cierra_sin_mandar_nada() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(638.0, 24.0);
    assert!(mesa.ventana.ayuda);
    mesa.tocar_texto("Entendido");
    assert!(!mesa.ventana.ayuda);
    assert!(mesa.mandado().is_empty());
}

fn sin_emparejar(v: &mut Vista) {
    (v.conexion, v.mic, v.huella, v.conocidos) = (Conexion::Esperando, Mic::Apagado, None, Vec::new());
    v.invitacion = Some(("rustwaves1:prueba".into(), std::time::Instant::now() + crate::motor::VIGENCIA_QR));
}

#[test]
fn al_emparejar_se_dice_si_hay_red_y_que_hacer() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    for que in ["Red lista", "La app en tu celular", "Toca «Leer código QR»", "Configura", "Sirve 1:", "Crear otro código"] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }

    let (mut mesa, _) = Mesa::con(|v| {
        sin_emparejar(v);
        v.sin_red = true;
    });
    assert!(mesa.se_lee("Esta PC no tiene red") && mesa.se_lee("cuando la PC tenga red"));
    // Sin red no se enseña un código que no servirá.
    assert!(!mesa.se_lee("Crear otro código"));
}

#[test]
fn no_conecta_dice_que_revisar_y_se_vuelve() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    mesa.tocar_texto("¿No conecta?");
    let del_firewall = super::textos::aqui("«privada»", "cortafuegos");
    assert!(mesa.se_lee("VPN") && mesa.se_lee(del_firewall) && !mesa.se_lee("La app en tu celular"));
    mesa.tocar_texto("Volver a los pasos");
    assert!(mesa.se_lee("La app en tu celular") && mesa.mandado().is_empty());
}

/// Las pantallas con los textos más largos, en los dos idiomas.
#[test]
fn ningun_texto_se_monta_ni_se_sale() {
    for idioma in [Idioma::Es, Idioma::En] {
        let revisar = |mesa: &mut Mesa, donde: &str| {
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            // Un texto vacío no tiene caja.
            let mut escrito = mesa.escrito();
            escrito.retain(|(texto, _)| !texto.is_empty());
            for (n, (texto, caja)) in escrito.iter().enumerate() {
                let dentro = Rect::from_min_size(Pos2::ZERO, vec2(TAMANO[0], TAMANO[1])).contains_rect(*caja);
                assert!(dentro, "{donde} {idioma:?}: se sale «{texto}» {caja:?}");
                for (otro, suya) in &escrito[n + 1..] {
                    assert!(!caja.shrink(1.0).intersects(*suya), "{donde} {idioma:?}: «{texto}» sobre «{otro}»");
                }
            }
        };
        let (mut mesa, _) = Mesa::con(sin_emparejar);
        revisar(&mut mesa, "emparejar");
        mesa.ventana.no_conecta = true;
        revisar(&mut mesa, "no conecta");
        for tema in [configurar::Tema::Microfono, configurar::Tema::Parlante, configurar::Tema::Dos] {
            let (mut mesa, _) = Mesa::nueva();
            (mesa.ventana.ayuda, mesa.ventana.tema) = (true, Some(tema));
            revisar(&mut mesa, &format!("guía {tema:?}"));
        }
        for pestana in [Pestana::Voz, Pestana::Parlante] {
            let (mut mesa, _) = Mesa::con(|v| v.por_cable = true);
            mesa.ventana.pestana = pestana;
            revisar(&mut mesa, "aviso del cable");
        }
        let (mut mesa, _) = Mesa::con(|v| v.cable = false);
        revisar(&mut mesa, "guía sin cable");
        mesa.ventana.ayuda = false;
        revisar(&mut mesa, "voz sin cable");
    }
}

/// Todo lo que se puede abrir en Linux, en los dos idiomas.
#[cfg(target_os = "linux")]
#[test]
fn en_linux_ningun_texto_es_de_windows() {
    for idioma in [Idioma::Es, Idioma::En] {
        let revisar = |mesa: &mut Mesa, donde: &str| {
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            for (texto, _) in mesa.escrito() {
                for ajeno in ["Windows", "VB-C", "VB-Audio", "CABLE", "«privada»", "“private”"] {
                    assert!(!texto.contains(ajeno), "{donde} {idioma:?}: «{texto}»");
                }
            }
        };
        let (mut mesa, _) = Mesa::con(sin_emparejar);
        revisar(&mut mesa, "emparejar");
        mesa.ventana.no_conecta = true;
        revisar(&mut mesa, "no conecta");
        for cable in [true, false] {
            let (mut mesa, _) = Mesa::con(|v| v.cable = cable);
            mesa.ventana.ayuda = false;
            revisar(&mut mesa, &format!("voz, cable {cable}"));
            mesa.ventana.ayuda = true;
            revisar(&mut mesa, &format!("guía, cable {cable}"));
        }
        for pest in 0..5 {
            let (mut mesa, _) = Mesa::nueva();
            (mesa.ventana.sitio, mesa.ventana.pest) = (Sitio::Ajustes, pest);
            revisar(&mut mesa, &format!("ajustes {pest}"));
        }
    }
}

#[test]
fn sin_cable_la_guia_se_abre_sola_una_vez() {
    let (mut mesa, _) = Mesa::con(|v| v.cable = false);
    assert!(mesa.ventana.ayuda && mesa.se_lee(super::textos::aqui("Instala VB-CABLE", "Falta el micrófono virtual")));
    mesa.tocar_texto("Entendido");
    mesa.cuadro(Vec::new());
    assert!(!mesa.ventana.ayuda);
}

/// En Linux no se ofrece «Parlante»: todavía no se sabe capturar el sonido.
#[cfg(windows)]
#[test]
fn la_guia_cambia_con_lo_que_se_quiere_hacer() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(638.0, 24.0);
    assert!(mesa.se_lee("Cómo configurarlo") && mesa.se_lee("En tu app elige «CABLE Output»"));
    mesa.tocar_texto("Parlante");
    assert!(mesa.se_lee("Nada que instalar") && !mesa.se_lee("VB-CABLE, "));
    mesa.tocar_texto("Los dos");
    assert!(mesa.se_lee("Ponte audífonos en el celular"));
    assert!(mesa.mandado().is_empty(), "la guía no enciende nada");
}

#[test]
fn acerca_de_se_ve_en_la_guia() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(638.0, 24.0);
    mesa.tocar_texto("Acerca de RustWaves");
    assert!(mesa.se_lee("Licencia MIT"));
}

#[test]
fn la_tuerca_devuelve_a_donde_se_estaba() {
    let (mut mesa, _) = Mesa::nueva();
    let tuerca = |mesa: &mut Mesa| mesa.tocar(668.0, 24.0);
    // Desde «Voz».
    tuerca(&mut mesa);
    assert_eq!(mesa.ventana.sitio, Sitio::Ajustes);
    tuerca(&mut mesa);
    assert_eq!(mesa.ventana.sitio, Sitio::Voz);
    // Desde «Celulares», aunque se pase por la ayuda estando en ajustes.
    mesa.ventana.ir(Sitio::Celulares);
    tuerca(&mut mesa);
    mesa.ventana.ayuda = true;
    tuerca(&mut mesa);
    tuerca(&mut mesa);
    assert_eq!(mesa.ventana.sitio, Sitio::Celulares);
}

#[test]
fn los_ajustes_piden_justo_lo_que_se_toca() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(668.0, 24.0);
    assert_eq!(mesa.ventana.sitio, Sitio::Ajustes);
    mesa.mandado();

    mesa.tocar(729.0, 249.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.nivelar && campos == enlace::voz::NIVELAR);

    // «Filtros», con la captura «Limpia».
    mesa.tocar(557.0, 72.0);
    mesa.tocar(706.0, 142.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.graves == Graves::Hz150 && campos == enlace::voz::GRAVES);
    mesa.tocar(643.0, 214.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.agudos == Agudos::K12 && campos == enlace::voz::AGUDOS);
    mesa.tocar(720.0, 280.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.ruido > 80 && campos == enlace::voz::RUIDO);
    // El anti-acople es del celular: aquí no se toca.
    mesa.tocar(674.0, 346.0);
    assert!(mesa.mandado().is_empty());

    // Con la captura cruda «No» queda apagado y el anti-acople se puede elegir.
    mesa.tocar(502.0, 72.0);
    mesa.tocar(695.0, 202.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.captura == Captura::SinTratar && campos == enlace::voz::CAPTURA);
    mesa.tocar(557.0, 72.0);
    mesa.tocar(518.0, 142.0);
    mesa.tocar(518.0, 214.0);
    // Ni la barra de ruido baja del mínimo: tocar ahí pide 20, no menos.
    mesa.tocar(488.0, 280.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.ruido == enlace::voz::RUIDO_MINIMO && campos == enlace::voz::RUIDO);
    mesa.tocar(488.0, 280.0);
    assert!(mesa.mandado().is_empty());
    mesa.tocar(674.0, 346.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.acople == Acople::Firme && campos == enlace::voz::ACOPLE);

    mesa.tocar(130.0, 414.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.perfil == Perfil::Llamada && campos == enlace::voz::PERFIL);

    mesa.tocar(612.0, 72.0);
    mesa.tocar(620.0, 293.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.efecto == Efecto::Eco && campos == enlace::voz::EFECTO);

    mesa.tocar(239.0, 457.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Prueba)]));
}

#[test]
fn renombrar_y_olvidar_desde_la_lista() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    assert_eq!(mesa.ventana.sitio, Sitio::Celulares);

    mesa.tocar(553.0, 421.0);
    mesa.cuadro(vec![Event::Text(" mio".into())]);
    mesa.tocar(686.0, 421.0);
    match mesa.mandado().as_slice() {
        [Orden::Renombrar(h, nombre)] => assert!(*h == huella && nombre == "Uno mio", "{nombre}"),
        otras => panic!("se esperaba un nombre y salió {}", otras.len()),
    }

    // Dos toques seguidos no olvidan: hay que dar tiempo a leer.
    mesa.tocar(686.0, 421.0);
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_none());
    sleep(Duration::from_millis(550));
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_some() && mesa.mandado().is_empty());
    sleep(Duration::from_millis(650));
    mesa.cuadro(Vec::new());
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Olvidar(h)] if *h == huella));
}

#[test]
fn cerrar_la_ventana_no_pierde_un_olvido_confirmado() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    mesa.tocar(686.0, 421.0);
    sleep(Duration::from_millis(550));
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_some() && mesa.mandado().is_empty());
    mesa.cerrar();
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Olvidar(h), ..] if *h == huella));
}
