//! La ventana tocada de verdad, sin abrirla: cada botón manda lo que dice.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread::sleep;
use std::time::Duration;

use eframe::egui::{
    Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, ViewportEvent, ViewportId, pos2, vec2,
};
use enlace::estado::Clase;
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
    let caja = |que: &str| {
        escrito.iter().find(|(t, _)| t == que).unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}")).1
    };
    let (titulo, nombre, respaldo) = (caja("Micrófono"), caja(largo), caja("· de respaldo"));
    assert!(titulo.max.x <= nombre.min.x && nombre.max.x <= respaldo.min.x, "{titulo:?} {nombre:?} {respaldo:?}");
    assert!(respaldo.max.x <= TAMANO[0] - 8.0, "{respaldo:?}");
    // Sin dato no hay línea.
    let (mut mesa, _) = Mesa::nueva();
    assert!(mesa.escrito().iter().all(|(t, _)| t != "Micrófono"));
}

#[test]
fn la_ayuda_se_abre_y_entendido_la_cierra_sin_mandar_nada() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(638.0, 24.0);
    assert!(mesa.ventana.ayuda);
    mesa.tocar(423.0, 391.0);
    assert!(!mesa.ventana.ayuda);
    assert!(mesa.mandado().is_empty());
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
    mesa.tocar(460.0, 24.0);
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
    mesa.tocar(460.0, 24.0);
    mesa.tocar(686.0, 421.0);
    sleep(Duration::from_millis(550));
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_some() && mesa.mandado().is_empty());
    mesa.cerrar();
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Olvidar(h), ..] if *h == huella));
}
