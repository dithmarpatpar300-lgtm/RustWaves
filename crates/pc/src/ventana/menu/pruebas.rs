use eframe::egui::{Context, Modifiers, PointerButton, Pos2, RawInput, Shape};
use enlace::estado::Mic;

use super::*;
use crate::motor::Llegada;
use crate::ventana::Idioma;
use crate::ventana::letras::{self, Letras, Muestra};

fn conectado() -> Vista {
    Vista { conexion: Conexion::Conectado, mic: Mic::Encendido, cable: true, ..Vista::default() }
}

fn cuenta(v: &Vista, modo: Modo, senal: u8, idioma: Idioma) -> (Estado, &'static str) {
    let c = cabecera(v, Momento::de(v, modo, false), senal, idioma.textos());
    (c.estado, c.linea)
}

#[test]
fn el_icono_cuenta_lo_mismo_que_la_ventana() {
    let es = |v: &Vista, modo, senal| cuenta(v, modo, senal, Idioma::Es);
    let v = conectado();
    assert_eq!(es(&v, Modo::Vivo, 3), (Estado::Habla, "Micrófono encendido"));
    assert_eq!(cuenta(&v, Modo::Vivo, 3, Idioma::En), (Estado::Habla, "Microphone on"));
    assert_eq!(es(&v, Modo::Silenciado, 3), (Estado::Bien, "Micrófono en silencio"));
    // Lo que falla manda sobre lo demás.
    assert_eq!(es(&v, Modo::Vivo, 1), (Estado::Ojo, Idioma::Es.textos().baja.0));
    let sin_cable = Vista { cable: false, ..conectado() };
    assert_eq!(es(&sin_cable, Modo::Vivo, 3), (Estado::Ojo, Idioma::Es.textos().t_cable));

    let apagado = Vista { mic: Mic::Apagado, ..conectado() };
    assert_eq!(es(&apagado, Modo::Vivo, 3), (Estado::Bien, "Señal buena"));
    assert_eq!(es(&apagado, Modo::Vivo, 2).1, Idioma::Es.textos().media.0);
    let oye = Vista { parlante: true, oido: true, ..apagado.clone() };
    assert_eq!(es(&oye, Modo::Vivo, 3), (Estado::Bien, "El celular oye la PC"));
    let musica = Vista { llegada: Llegada::Suena, ..apagado };
    assert_eq!(es(&musica, Modo::Vivo, 3), (Estado::Bien, "Suena la música del celular"));

    for conexion in [Conexion::Esperando, Conexion::Fuera, Conexion::Perdida, Conexion::Mudada] {
        let v = Vista { conexion, ..Vista::default() };
        assert_eq!(es(&v, Modo::Vivo, 3), (Estado::Nadie, "Abre RustWaves en tu celular"));
        assert_eq!(cabecera(&v, Momento::de(&v, Modo::Vivo, false), 3, Idioma::Es.textos()).quien, "Sin celular");
    }
    let sin_red = Vista { conexion: Conexion::Esperando, sin_red: true, ..Vista::default() };
    assert_eq!(es(&sin_red, Modo::Vivo, 3).0, Estado::Ojo);
}

/// Los textos de las filas, con su interruptor.
fn escritas(v: &Vista, modo: Modo, nueva: Option<Version>, idioma: Idioma) -> Vec<(String, Option<bool>)> {
    let filas = filas(v, Momento::de(v, modo, false), modo, true, nueva, idioma.textos());
    filas.into_iter().map(|f| (f.texto, f.llave)).collect()
}

#[test]
fn solo_salen_las_filas_que_sirven_ahora() {
    let fila = |t: &str| (t.to_string(), None);
    let llave = |t: &str, si| (t.to_string(), Some(si));
    let nadie = Vista::default();
    assert_eq!(
        escritas(&nadie, Modo::Vivo, None, Idioma::Es),
        [fila("Abrir RustWaves"), fila("Ajustes"), fila("Cerrar RustWaves")]
    );
    let oye = Vista { parlante: true, ..conectado() };
    assert_eq!(
        escritas(&oye, Modo::Silenciado, None, Idioma::Es),
        [
            fila("Abrir RustWaves"),
            llave("Silenciar el micrófono", true),
            llave("Oír la PC en el celular", true),
            fila("Ajustes"),
            fila("Cerrar RustWaves"),
        ]
    );
    let musica = Vista { llegada: Llegada::Suena, ..conectado() };
    let nueva = Version { mayor: 9, menor: 1, ..Version::ESTA };
    assert_eq!(
        escritas(&musica, Modo::Vivo, Some(nueva), Idioma::En),
        [
            fila(&format!("Update to {nueva}")),
            fila("Open RustWaves"),
            llave("Mute the microphone", false),
            fila("Stop the phone's music"),
            fila("Settings"),
            fila("Quit RustWaves"),
        ]
    );
}

#[test]
fn lo_que_la_ventana_no_deja_tocar_aqui_tampoco() {
    let activas = |v: &Vista, captura| -> Vec<bool> {
        let filas = filas(v, Momento::de(v, Modo::Vivo, false), Modo::Vivo, captura, None, Idioma::Es.textos());
        filas.iter().filter(|f| f.llave.is_some()).map(|f| f.activa).collect()
    };
    assert_eq!(activas(&conectado(), true), [true, true]);
    // En una llamada, el micrófono es del teléfono.
    assert_eq!(activas(&Vista { mic: Mic::Llamada, ..conectado() }, true), [false, true]);
    assert_eq!(activas(&conectado(), false), [true, false]);
}

#[test]
fn el_menu_sale_junto_al_icono_y_entero_en_su_monitor() {
    let area = [0, 0, 1920, 1032];
    let en = |en, area, escala| sitio(&Lugar { en, area, escala }, 6);
    // Abajo a la derecha, donde vive el reloj: hacia arriba y a la izquierda.
    assert_eq!(en((1700, 1032), area, 1.0), [1412, 710, 288, 322]);
    // Con la barra a la izquierda o arriba, hacia donde haya sitio.
    assert_eq!(en((20, 1000), area, 1.0), [20, 678, 288, 322]);
    assert_eq!(en((1900, 10), area, 1.0), [1612, 10, 288, 322]);
    assert_eq!(en((5, 5), area, 1.0), [5, 5, 288, 322]);
    // El icono está en la barra, fuera del área útil.
    assert_eq!(en((1910, 1060), area, 1.0), [1622, 710, 288, 322]);
    // En otro monitor, a la izquierda del primero y al 150 %.
    assert_eq!(en((-20, 1400), [-2560, 0, 0, 1392], 1.5), [-452, 909, 432, 483]);
    // Los altos de la maqueta.
    assert_eq!([alto(3), alto(5), alto(6)], [214.0, 286.0, 322.0]);
}

/// El menú tocado sin abrir su ventana.
struct Tocado {
    ctx: Context,
    dentro: Dentro,
    reloj: f64,
}

impl Tocado {
    fn con(v: &Vista, modo: Modo) -> Tocado {
        let (t, momento) = (Idioma::Es.textos(), Momento::de(v, modo, false));
        let ctx = Context::default();
        letras::poner(&ctx, Letras::default(), Muestra::Nada);
        let dentro = Dentro {
            cabecera: cabecera(v, momento, 3, t),
            filas: filas(v, momento, modo, true, None, t),
            animado: false,
            marcada: None,
            tocadas: Vec::new(),
            cerrado: false,
            enfocado: false,
            desde: None,
        };
        let mut tocado = Tocado { ctx, dentro, reloj: 0.0 };
        tocado.cuadro(Vec::new());
        tocado
    }

    fn cuadro(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
        self.reloj += 0.05;
        let hoja = Rect::from_min_size(Pos2::ZERO, vec2(ANCHO, alto(self.dentro.filas.len())));
        let entrada = RawInput { screen_rect: Some(hoja), time: Some(self.reloj), events, ..RawInput::default() };
        let mut salida = self.ctx.run_ui(entrada, |ui| self.dentro.dibujar(ui));
        salida.textures_delta.clear();
        let escrito = |s: &Shape| match s {
            Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            _ => None,
        };
        salida.shapes.iter().filter_map(|s| escrito(&s.shape)).collect()
    }

    fn tecla(&mut self, key: Key) {
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.cuadro(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
    }

    fn tocar(&mut self, texto: &str) {
        let en = self.cuadro(Vec::new()).iter().find(|(t, _)| t == texto).expect("no está escrito").1.center();
        self.cuadro(vec![Event::PointerMoved(en)]);
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            self.cuadro(vec![Event::PointerButton { pos: en, button, pressed, modifiers: Modifiers::NONE }]);
        }
    }
}

#[test]
fn los_interruptores_no_lo_cierran_y_lo_demas_si() {
    let mut menu = Tocado::con(&conectado(), Modo::Vivo);
    menu.tocar("Silenciar el micrófono");
    menu.tocar("Oír la PC en el celular");
    assert_eq!(menu.dentro.tocadas, [Que::Callar, Que::Oir]);
    assert!(!menu.dentro.cerrado);
    let puestas: Vec<_> = menu.dentro.filas.iter().filter_map(|f| f.llave).collect();
    assert_eq!(puestas, [true, true]);
    menu.tocar("Ajustes");
    assert_eq!(menu.dentro.tocadas, [Que::Callar, Que::Oir, Que::Ajustes]);
    assert!(menu.dentro.cerrado);
}

#[test]
fn se_anda_con_las_flechas_y_se_salta_lo_apagado() {
    let mut menu = Tocado::con(&Vista { mic: Mic::Llamada, ..conectado() }, Modo::Vivo);
    menu.tecla(Key::Enter);
    assert!(menu.dentro.tocadas.is_empty(), "sin elegir nada");
    menu.tecla(Key::ArrowDown);
    assert_eq!(menu.dentro.marcada, Some(0));
    // «Silenciar» está apagada: se pasa a «Oír la PC».
    menu.tecla(Key::ArrowDown);
    assert_eq!(menu.dentro.marcada, Some(2));
    menu.tecla(Key::ArrowUp);
    menu.tecla(Key::ArrowUp);
    assert_eq!(menu.dentro.marcada, Some(4), "da la vuelta");
    menu.tecla(Key::Enter);
    assert_eq!(menu.dentro.tocadas, [Que::Cerrar]);

    let mut menu = Tocado::con(&conectado(), Modo::Vivo);
    menu.tecla(Key::Escape);
    assert!(menu.dentro.cerrado && menu.dentro.tocadas.is_empty());
}

#[test]
fn todo_lo_escrito_cabe() {
    for idioma in [Idioma::Es, Idioma::En] {
        let v = conectado();
        let mut menu = Tocado::con(&v, Modo::Vivo);
        let (t, momento) = (idioma.textos(), Momento::de(&v, Modo::Vivo, false));
        menu.dentro.filas = filas(&v, momento, Modo::Vivo, true, Some(Version::ESTA), t);
        for (texto, caja) in menu.cuadro(Vec::new()) {
            // A la derecha va el interruptor, si lo lleva.
            assert!(caja.min.x >= 16.0 && caja.max.x <= ANCHO - 60.0, "{texto}: {caja:?}");
        }
    }
}
