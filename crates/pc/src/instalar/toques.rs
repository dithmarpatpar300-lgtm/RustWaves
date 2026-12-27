//! Las ventanas de instalar y quitar tocadas de verdad, sin abrirlas.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::epaint::ClippedShape;
use eframe::egui::{
    Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, ViewportCommand, ViewportEvent,
    ViewportId, vec2,
};

use super::*;

struct Anota {
    estado: Rc<RefCell<Estado>>,
    ordenes: Rc<RefCell<Vec<Orden>>>,
    cable: bool,
}

impl Obra for Anota {
    fn hay_cable(&self) -> bool {
        self.cable
    }
    fn estado(&self) -> Estado {
        self.estado.borrow().clone()
    }
    fn ordenar(&self, orden: Orden) {
        self.ordenes.borrow_mut().push(orden);
    }
}

struct Mesa {
    ctx: Context,
    ventana: Ventana,
    estado: Rc<RefCell<Estado>>,
    ordenes: Rc<RefCell<Vec<Orden>>>,
    reloj: f64,
    /// Lo que la ventana le pidió a Windows en el último cuadro.
    pedido: Vec<ViewportCommand>,
    /// Lo que dibujó en el último cuadro.
    formas: Vec<ClippedShape>,
}

impl Mesa {
    fn nueva(estado: Estado, cable: bool) -> Mesa {
        let estado = Rc::new(RefCell::new(estado));
        let ordenes = Rc::new(RefCell::new(Vec::new()));
        let obra = Anota { estado: estado.clone(), ordenes: ordenes.clone(), cable };
        let ctx = Context::default();
        letras::poner(&ctx, Letras::default(), Muestra::Nada);
        let ventana = Ventana::con(Box::new(obra), Idioma::Es, false);
        let mut mesa = Mesa { ctx, ventana, estado, ordenes, reloj: 0.0, pedido: Vec::new(), formas: Vec::new() };
        mesa.cuadro(Vec::new(), false);
        mesa
    }

    fn cuadro(&mut self, events: Vec<Event>, cerrar: bool) {
        self.reloj += 0.05;
        let mut entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(TAMANO[0], TAMANO[1]))),
            time: Some(self.reloj),
            events,
            ..RawInput::default()
        };
        if cerrar {
            entrada.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
        }
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        self.pedido = salida.viewport_output.remove(&ViewportId::ROOT).map(|v| v.commands).unwrap_or_default();
        self.formas = salida.shapes;
    }

    /// Toca el centro de la zona que tiene ese nombre.
    fn tocar(&mut self, id: &str) {
        let pos = self.ctx.read_response(Id::unique(id)).unwrap_or_else(|| panic!("no hay «{id}»")).rect.center();
        let boton = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(pos)], false);
        self.cuadro(vec![boton(true)], false);
        self.cuadro(vec![boton(false)], false);
        // Uno más: lo que abrió el toque se dibuja en el siguiente.
        self.cuadro(Vec::new(), false);
    }

    fn mandado(&self) -> Vec<Orden> {
        self.ordenes.borrow_mut().drain(..).collect()
    }
}

#[test]
fn instalar_pide_el_cable_si_la_casilla_sigue_marcada() {
    let mut mesa = Mesa::nueva(Estado::Elegir, false);
    mesa.tocar("instalar");
    assert_eq!(mesa.mandado(), [Orden::Instalar { cable: true }]);
    mesa.tocar("casilla");
    mesa.tocar("instalar");
    assert_eq!(mesa.mandado(), [Orden::Instalar { cable: false }]);
}

#[test]
fn con_el_cable_puesto_la_casilla_no_se_toca_ni_se_pide() {
    let mut mesa = Mesa::nueva(Estado::Elegir, true);
    assert!(mesa.ctx.read_response(Id::unique("casilla")).is_none());
    mesa.tocar("instalar");
    assert_eq!(mesa.mandado(), [Orden::Instalar { cable: false }]);
}

#[test]
fn el_idioma_se_cambia_antes_de_empezar_y_la_licencia_se_lee_y_se_deja() {
    let mut mesa = Mesa::nueva(Estado::Elegir, false);
    mesa.tocar("idioma1");
    assert_eq!(mesa.ventana.idioma, Idioma::En);
    mesa.tocar("licencia");
    assert!(mesa.ventana.licencia);
    mesa.tocar("volver");
    assert!(!mesa.ventana.licencia);
    assert!(mesa.mandado().is_empty());
}

#[test]
fn la_licencia_no_pasa_por_debajo_de_su_boton() {
    let mut mesa = Mesa::nueva(Estado::Elegir, false);
    mesa.tocar("licencia");
    let boton = mesa.ctx.read_response(Id::unique("volver")).expect("volver").rect;
    let abajo = mesa
        .formas
        .iter()
        .find_map(|f| match &f.shape {
            Shape::Text(t) if t.galley.text().starts_with("MIT License") => {
                Some(f.clip_rect.intersect(f.shape.visual_bounding_rect()).max.y)
            }
            _ => None,
        })
        .expect("la licencia dibujada");
    assert!(abajo <= boton.min.y, "la licencia llega a {abajo} y el botón empieza en {}", boton.min.y);
}

#[test]
fn si_falta_el_cable_se_puede_reintentar_o_ir_a_su_pagina() {
    let hecho = Hecho { cable: Cable::Falta(Motivo::Descarga), cortafuegos: true };
    let mut mesa = Mesa::nueva(Estado::Hecho(hecho), false);
    mesa.tocar("reintentar");
    mesa.tocar("web");
    assert_eq!(mesa.mandado(), [Orden::Reintentar, Orden::Web]);
}

#[test]
fn con_el_cable_recien_puesto_se_ofrece_reiniciar_y_sin_el_abrir() {
    let mut mesa = Mesa::nueva(Estado::Hecho(Hecho { cable: Cable::Instalado, cortafuegos: true }), false);
    assert!(mesa.ctx.read_response(Id::unique("abrir")).is_none());
    mesa.tocar("reiniciar");
    assert_eq!(mesa.mandado(), [Orden::Reiniciar]);

    let mut mesa = Mesa::nueva(Estado::Hecho(Hecho { cable: Cable::YaEstaba, cortafuegos: true }), true);
    mesa.tocar("abrir");
    assert_eq!(mesa.mandado(), [Orden::Abrir]);
}

#[test]
fn al_quitar_los_celulares_solo_se_borran_si_se_marca() {
    let mut mesa = Mesa::nueva(Estado::Quitar, false);
    mesa.tocar("quitar");
    assert_eq!(mesa.mandado(), [Orden::Desinstalar { datos: false }]);
    mesa.tocar("casilla");
    mesa.tocar("quitar");
    assert_eq!(mesa.mandado(), [Orden::Desinstalar { datos: true }]);
}

#[test]
fn cerrar_cancela_una_descarga_y_no_corta_un_paso_a_medias() {
    let bajando = Estado::Instalando { paso: Paso::Descarga, bytes: 10, con_cable: true };
    let mut mesa = Mesa::nueva(bajando, false);
    mesa.cuadro(Vec::new(), true);
    assert_eq!(mesa.mandado(), [Orden::Cancelar]);
    assert!(mesa.pedido.contains(&ViewportCommand::CancelClose));

    *mesa.estado.borrow_mut() = Estado::Instalando { paso: Paso::Cable, bytes: 0, con_cable: true };
    mesa.cuadro(Vec::new(), true);
    assert!(mesa.mandado().is_empty());
    assert!(mesa.pedido.contains(&ViewportCommand::CancelClose));

    *mesa.estado.borrow_mut() = Estado::Hecho(Hecho { cable: Cable::YaEstaba, cortafuegos: true });
    mesa.cuadro(Vec::new(), true);
    assert!(!mesa.pedido.contains(&ViewportCommand::CancelClose));
}
