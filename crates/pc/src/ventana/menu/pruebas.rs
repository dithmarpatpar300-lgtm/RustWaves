use eframe::egui::{Context, Modifiers, PointerButton, Pos2, RawInput, Shape};
use enlace::control::Medio;
use enlace::estado::Mic;

use super::*;
use crate::Mezcla;
use crate::manejada::Manejada;
use crate::motor::Llegada;
use crate::ventana::Idioma;
use crate::ventana::letras::{self, Letras, Muestra};

const SONANDO: Mandos = Mandos {
    suena: true,
    pausa: true,
    anterior: true,
    siguiente: true,
    volumen: Some(60),
    pasos: 0,
    ondas: false,
    callo: false,
};
/// Los tres botones de la música, donde los pone la maqueta.
const ANTERIOR: Pos2 = pos2(182.0, 108.0);
const PAUSA: Pos2 = pos2(219.0, 108.0);
const SIGUIENTE: Pos2 = pos2(256.0, 108.0);

fn conectado() -> Vista {
    Vista { conexion: Conexion::Conectado, mic: Mic::Encendido, cable: true, ..Vista::default() }
}

/// Con la música del celular así, y el micrófono apagado.
fn con_musica(mandos: Mandos) -> Vista {
    Vista { mic: Mic::Apagado, manejada: Manejada::Hay(mandos), ..conectado() }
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

#[test]
fn la_linea_dice_que_suena_el_celular_y_en_pausa_vuelve_a_la_senal() {
    let suena = con_musica(SONANDO);
    let pausa = con_musica(Mandos { suena: false, ..SONANDO });
    assert_eq!(cuenta(&suena, Modo::Vivo, 3, Idioma::Es), (Estado::Bien, "Suena la música del celular"));
    assert_eq!(cuenta(&suena, Modo::Vivo, 3, Idioma::En), (Estado::Bien, "Playing the phone's music"));
    assert_eq!(cuenta(&pausa, Modo::Vivo, 3, Idioma::Es), (Estado::Bien, "Señal buena"));
    // Lo que hace RustWaves, y lo que falla, van antes.
    let habla = Vista { mic: Mic::Encendido, ..suena.clone() };
    assert_eq!(cuenta(&habla, Modo::Vivo, 3, Idioma::Es).1, "Micrófono encendido");
    let oye = Vista { parlante: true, oido: true, ..suena.clone() };
    assert_eq!(cuenta(&oye, Modo::Vivo, 3, Idioma::Es).1, "El celular oye la PC");
    assert_eq!(cuenta(&suena, Modo::Vivo, 1, Idioma::Es).0, Estado::Ojo);
    // De una conexión perdida no se dice nada.
    let perdida = Vista { conexion: Conexion::Perdida, ..suena };
    assert_eq!(cuenta(&perdida, Modo::Vivo, 3, Idioma::Es).0, Estado::Nadie);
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
            fila("Enviar al celular"),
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
            fila("Send to phone"),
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
    let sin = |filas| Lleva::de(filas, false, None);
    let en = |en, area, escala| sitio(&Lugar { en, area, escala }, sin(6));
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
    // Los altos de la maqueta, y el que tiene con el bloque de la música.
    assert_eq!([3, 5, 6].map(|n| sin(n).alto()), [214.0, 286.0, 322.0]);
    let con_musica = Lleva::de(5, true, None);
    assert_eq!(con_musica.alto(), 342.0);
    assert_eq!([0, 3, 4].map(|i| sitio_de_fila(i, con_musica).center().y), [155.0, 263.0, 316.0]);
    // Con el tiempo de la canción, 32 más; sin saberlo, ni uno.
    let con = |dura| Lleva::de(5, true, Some(&*cancion_de("Marea alta", "Los Faros", dura)));
    assert_eq!((con(200_000).alto(), con(0)), (374.0, con_musica));
}

fn cancion_de(titulo: &str, artista: &str, dura: u32) -> Arc<Cancion> {
    let (programa, titulo, artista) = ("Spotify".into(), titulo.into(), artista.into());
    let medio = Medio { id: 1, suena: true, va: dura / 2, dura, programa, titulo, artista, ..Medio::default() };
    Arc::new(Cancion::nueva(medio))
}

#[test]
fn el_bloque_dice_que_suena_y_los_botones_no_se_mueven() {
    let larga = "Una canción con un nombre que no se acaba nunca";
    for (titulo, artista, dura) in [("Marea alta", "Los Faros", 200_000), (larga, larga, 200_000), ("Marea alta", "", 0)] {
        let v = Vista { cancion: Some(cancion_de(titulo, artista, dura)), ..con_musica(SONANDO) };
        let mut menu = Tocado::con(&v, Modo::Vivo);
        let escrito = menu.cuadro(Vec::new());
        assert!(!escrito.iter().any(|(t, _)| t == "Música"));
        let suyo: Vec<_> = escrito.iter().filter(|(_, c)| c.min.x == 68.0 && (80.0..140.0).contains(&c.center().y)).collect();
        assert_eq!(suyo.len(), if artista.is_empty() { 1 } else { 2 }, "{suyo:?}");
        assert!(suyo.iter().all(|(_, caja)| caja.max.x <= 162.0), "{suyo:?}");
        menu.tocar_en(PAUSA);
        assert_eq!(menu.dentro.tocadas, [Elegido::Musica(Toque::Pausar)]);
    }
    // Sin título, el nombre de la app en el bloque de siempre.
    let v = Vista { cancion: Some(cancion_de("", "", 0)), ..con_musica(SONANDO) };
    let mut menu = Tocado::con(&v, Modo::Vivo);
    assert!(menu.cuadro(Vec::new()).iter().any(|(t, _)| t == "Spotify"));
    assert_eq!(menu.dentro.lleva().alto(), 378.0);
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
            musica: sin_volumen(v),
            cancion: v.cancion.clone(),
            en_menu: EnMenu {
                mezcla: Arc::new(Mezcla::nueva(Duration::ZERO)),
                anima: false,
                cruce: Default::default(),
                baile: Default::default(),
            },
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
        let hoja = Rect::from_min_size(Pos2::ZERO, vec2(ANCHO, self.dentro.lleva().alto()));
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
        self.tocar_en(en);
    }

    fn tocar_en(&mut self, en: Pos2) {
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
    assert_eq!(menu.dentro.tocadas, [Que::Callar, Que::Oir].map(Elegido::Fila));
    assert!(!menu.dentro.cerrado);
    let puestas: Vec<_> = menu.dentro.filas.iter().filter_map(|f| f.llave).collect();
    assert_eq!(puestas, [true, true]);
    menu.tocar("Ajustes");
    assert_eq!(menu.dentro.tocadas, [Que::Callar, Que::Oir, Que::Ajustes].map(Elegido::Fila));
    assert!(menu.dentro.cerrado);
}

#[test]
fn los_botones_de_la_musica_piden_lo_suyo_sin_cerrar_el_menu() {
    let toca = |v: &Vista, sitios: &[Pos2]| {
        let mut menu = Tocado::con(v, Modo::Vivo);
        sitios.iter().for_each(|en| menu.tocar_en(*en));
        assert!(!menu.dentro.cerrado);
        menu.dentro.tocadas
    };
    let todos = [ANTERIOR, PAUSA, SIGUIENTE];
    let pide = |toques: &[Toque]| toques.iter().map(|t| Elegido::Musica(*t)).collect::<Vec<_>>();
    assert_eq!(toca(&con_musica(SONANDO), &todos), pide(&[Toque::Anterior, Toque::Pausar, Toque::Siguiente]));
    let pausa = Mandos { suena: false, siguiente: false, ..SONANDO };
    assert_eq!(toca(&con_musica(pausa), &todos), pide(&[Toque::Anterior, Toque::Seguir]), "el apagado no pide nada");

    // Sin nada que manejar no hay bloque, y las filas siguen donde estaban.
    for manejada in [Manejada::Nada, Manejada::DeAntes, Manejada::Apagada, Manejada::NadaSuena] {
        let mut menu = Tocado::con(&Vista { manejada, ..conectado() }, Modo::Vivo);
        let escrito = menu.cuadro(Vec::new());
        assert!(!escrito.iter().any(|(t, _)| t == "Música"), "{manejada:?}");
        assert_eq!(menu.dentro.lleva().alto(), 322.0);
    }
}

#[test]
fn a_la_musica_se_llega_con_el_tabulador_y_nunca_se_hacen_dos_cosas() {
    let mut menu = Tocado::con(&con_musica(SONANDO), Modo::Vivo);
    menu.tecla(Key::ArrowDown);
    for _ in 0..2 {
        menu.tecla(Key::Tab);
    }
    assert_eq!(menu.dentro.marcada, None, "con el tabulador, las flechas sueltan su fila");
    menu.tecla(Key::Enter);
    assert_eq!(menu.dentro.tocadas, [Elegido::Musica(Toque::Pausar)]);
    menu.dentro.tocadas.clear();
    // Y al revés: la fila de las flechas, y no el botón de antes.
    menu.tecla(Key::ArrowDown);
    menu.tecla(Key::ArrowDown);
    menu.tecla(Key::Enter);
    assert_eq!(menu.dentro.tocadas, [Elegido::Fila(Que::Enviar)]);

    // Con el botón elegido, el ratón pasa sobre una fila: Intro es del botón.
    let mut menu = Tocado::con(&con_musica(SONANDO), Modo::Vivo);
    for _ in 0..2 {
        menu.tecla(Key::Tab);
    }
    let (ultima, lleva) = (menu.dentro.filas.len() - 1, menu.dentro.lleva());
    menu.cuadro(vec![Event::PointerMoved(sitio_de_fila(ultima, lleva).center())]);
    assert_eq!(menu.dentro.marcada, Some(ultima));
    menu.tecla(Key::Enter);
    assert_eq!(menu.dentro.tocadas, [Elegido::Musica(Toque::Pausar)]);
    assert!(!menu.dentro.cerrado, "ni se cierra RustWaves");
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
    menu.tecla(Key::ArrowDown);
    assert_eq!(menu.dentro.marcada, Some(3));
    for _ in 0..3 {
        menu.tecla(Key::ArrowUp);
    }
    assert_eq!(menu.dentro.marcada, Some(5), "da la vuelta");
    menu.tecla(Key::Enter);
    assert_eq!(menu.dentro.tocadas, [Elegido::Fila(Que::Cerrar)]);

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

/// La palabra del bloque cabe antes del primer botón con las letras más anchas,
/// también si alguien pone la suya.
#[test]
fn la_palabra_de_la_musica_no_llega_a_los_botones() {
    let anchas = ["Verdana", "Courier New", "DejaVu Sans", "DejaVu Sans Mono"];
    let mut casos = vec![Letras::default(), Letras::default().con_estilo(letras::Estilo::Serifa)];
    for ancha in letras::instaladas().into_iter().filter(|n| anchas.contains(n)) {
        let otra = |l: Letras, p| {
            let l = l.con_fuente(p, letras::Fuente::Otra(ancha)).con_peso(p, 700).con_cursiva(p, true);
            l.paso(p, 2).unwrap_or(l)
        };
        casos.push(letras::Parte::TODAS.into_iter().fold(Letras::default(), otra));
    }
    assert!(casos.len() > 2, "no hay ninguna ancha con que probar");
    for (suyas, idioma) in casos.into_iter().flat_map(|l| [(l, Idioma::Es), (l, Idioma::En)]) {
        let v = con_musica(SONANDO);
        let mut menu = Tocado::con(&v, Modo::Vivo);
        letras::poner(&menu.ctx, suyas, Muestra::Nada);
        menu.dentro.cabecera = cabecera(&v, Momento::de(&v, Modo::Vivo, false), 3, idioma.textos());
        menu.cuadro(Vec::new());
        let escrito = menu.cuadro(Vec::new());
        let dice = idioma.textos().menu.bloque;
        let (_, caja) = escrito.iter().find(|(t, _)| t == dice).expect("sale entera");
        assert!(caja.min.x == 68.0 && caja.max.x <= ANTERIOR.x - 16.0, "{dice}: {caja:?}");
        assert!((caja.center().y - PAUSA.y).abs() < 1.0, "{dice}: {caja:?}");
    }
}
