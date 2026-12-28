//! La música que suena en el celular, manejada desde la ventana: la ficha de
//! «Parlante» y la tira de «Micrófono». Van en la columna de la derecha, en un
//! hueco que está libre: al aparecer o irse no mueven nada. También el bloque del
//! menú del reloj, que lleva los mismos botones.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    Align2, Color32, Context, CornerRadius, FontId, Id, Pos2, Rect, Shape, Stroke, Ui, UiBuilder, pos2, vec2,
};

use super::aparatos::que_quepa;
use super::llegada::mientras_se_pone;
use super::ondas::{self, suavizar};
use super::parlante::SONIDO;
use super::piezas::{self, Icono, SUAVE, TEXTO, cifra, con_alfa, letra, negrita, raya, velo};
use super::senal::{Estela, Reaccion};
use super::textos::Textos;
use super::voz::haz;
use super::{CUADRO, Ventana};
use crate::manejada::{Cancion, Lugar, Mandos, Manejada, Toque};
use crate::motor::{Conexion, Orden, Vista};
use crate::{Mezcla, plataforma};

/// Lo que tarda en aparecer o irse, y un título en dar paso a otro, en segundos.
const ASOMA: f32 = 0.2;
/// El alto de la ficha si solo dice algo, y lo que bajan sus botones con el tiempo
/// o las ondas.
const DICE: f32 = 72.0;
const MEDIO: f32 = 30.0;
const TIRA: f32 = 48.0;
/// El alto del bloque del menú, sin el tiempo de la canción y con él.
pub(super) const BLOQUE: f32 = 56.0;
pub(super) const BLOQUE_ALTO: f32 = 80.0;

const DIBUJO: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
/// El fondo del bloque del menú: liso, como él.
const FONDO: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
const TAPA: Color32 = Color32::from_rgb(0x2f, 0x2f, 0x2f);
const BOTON: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);
const LLENO: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
const DISCO: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
const SOBRE_LLENO: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
/// Las ondas quietas.
const HILO: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4a);
/// Lo que queda de un botón que ahora no vale.
const APAGADO: f32 = 0.32;

pub struct TextosMusica {
    pub tira: &'static str,
    pub suena: &'static str,
    /// Debajo del nombre de la app, si es lo único que se sabe.
    pub en_tu_celular: &'static str,
    pub en_pausa: &'static str,
    /// Título y qué hacer.
    pub nada: [&'static str; 2],
    pub callo: [&'static str; 2],
    pub de_antes: [&'static str; 2],
    pub sin_permiso: [&'static str; 3],
}

pub const ES: TextosMusica = TextosMusica {
    tira: "Música del celular",
    suena: "Suena música en tu celular",
    en_tu_celular: "Suena en tu celular",
    en_pausa: "Música en pausa",
    nada: ["Nada suena en tu celular", "Pon una canción y aparecerá aquí."],
    callo: ["Tu celular no respondió", "Abre ahí la app de música."],
    de_antes: ["Maneja la música del celular", "Antes, actualiza la app del celular."],
    sin_permiso: ["Maneja la música del celular", "Abre RustWaves en el celular:", "Ajustes › Desde la PC."],
};

pub const EN: TextosMusica = TextosMusica {
    tira: "Phone music",
    suena: "Your phone is playing music",
    en_tu_celular: "Playing on your phone",
    en_pausa: "Music paused",
    nada: ["Nothing playing on your phone", "Play a song and it shows up here."],
    callo: ["Your phone didn’t respond", "Open the music app on it."],
    de_antes: ["Control the phone’s music", "First, update the app on the phone."],
    sin_permiso: ["Control the phone’s music", "Open RustWaves on the phone:", "Settings › From the PC."],
};

/// Una línea: la nuestra se encoge si no cabe; la que llega del celular acaba en
/// puntos suspensivos.
#[derive(Clone, PartialEq)]
pub(super) enum Linea {
    Nuestra(&'static str),
    Suya(String),
}

impl Linea {
    pub fn texto(&self) -> &str {
        match self {
            Linea::Nuestra(que) => que,
            Linea::Suya(que) => que,
        }
    }

    fn escribir(&self, ui: &Ui, en: Pos2, fuente: FontId, color: Color32, ancho: f32) {
        let galera = match self {
            Linea::Nuestra(que) => que_quepa(ui, &[(*que).into(), (*que).into()], fuente, color, ancho),
            Linea::Suya(que) => piezas::recortado(ui, que, fuente, color, ancho),
        };
        ui.painter().galley(Align2::LEFT_CENTER.anchor_size(en, galera.size()).min, galera, color);
    }
}

/// Lo que se lee junto a la carátula: una línea, o dos.
type Letrero = (Linea, Option<Linea>);

fn suya(que: &str) -> Option<Linea> {
    (!que.is_empty()).then(|| Linea::Suya(que.into()))
}

/// Lo que dice la ficha.
fn letrero(t: &TextosMusica, m: Mandos, c: Option<&Cancion>) -> Letrero {
    if m.callo {
        return (Linea::Nuestra(t.callo[0]), Some(Linea::Nuestra(t.callo[1])));
    }
    let (titulo, app) = c.map_or((None, None), |c| (suya(&c.titulo), suya(&c.programa)));
    match (titulo, app, c) {
        (Some(titulo), app, Some(c)) if app.is_some() && !c.artista.is_empty() => {
            (titulo, Some(Linea::Suya(format!("{} · {}", c.artista, c.programa))))
        }
        (Some(titulo), app, c) => (titulo, app.or_else(|| suya(&c?.artista))),
        _ if !m.suena => (Linea::Nuestra(t.en_pausa), None),
        (None, Some(app), _) => (app, Some(Linea::Nuestra(t.en_tu_celular))),
        _ => (Linea::Nuestra(t.suena), None),
    }
}

/// Donde hay menos sitio: el título y el artista, la app o, sin saber nada, `otro`.
pub(super) fn corto(otro: &'static str, c: Option<&Cancion>) -> Letrero {
    match c {
        Some(c) if !c.titulo.is_empty() => (Linea::Suya(c.titulo.clone()), suya(&c.artista)),
        Some(c) if !c.programa.is_empty() => (Linea::Suya(c.programa.clone()), None),
        _ => (Linea::Nuestra(otro), None),
    }
}

/// Dónde va un letrero: a qué altura, con una línea o con las dos.
struct Sitio {
    x: f32,
    sola: f32,
    dos: [f32; 2],
    ancho: f32,
    letras: [FontId; 2],
}

impl Sitio {
    /// `antes`: el que se va, y cuánto se ve ya el nuevo, de 0 a 1.
    fn escribir(&self, ui: &Ui, ahora: &Letrero, antes: Option<(Letrero, f32)>) {
        let lineas = |(uno, dos): &Letrero| {
            let y = if dos.is_some() { self.dos[0] } else { self.sola };
            [Some((y, uno.clone())), dos.clone().map(|dos| (self.dos[1], dos))]
        };
        let (nuevas, (viejas, u)) = (lineas(ahora), antes.map_or(([None, None], 1.0), |(a, u)| (lineas(&a), u)));
        let estilo = self.letras.iter().zip([TEXTO, SUAVE]);
        for ((nueva, vieja), (fuente, color)) in nuevas.into_iter().zip(viejas).zip(estilo) {
            let poner = |que: &Option<(f32, Linea)>, alfa: f32| {
                if let Some((y, linea)) = que {
                    linea.escribir(ui, pos2(self.x, *y), fuente.clone(), color.gamma_multiply(alfa), self.ancho);
                }
            };
            // La que no cambia no parpadea.
            if u >= 1.0 || nueva == vieja {
                poner(&nueva, 1.0);
            } else {
                poner(&vieja, 1.0 - u);
                poner(&nueva, u);
            }
        }
    }
}

/// El paso de una canción a otra.
#[derive(Default)]
pub(super) struct Cruce {
    puesta: Option<Arc<Cancion>>,
    /// La que se va, y desde cuándo.
    antes: Option<(Arc<Cancion>, f64)>,
}

impl Cruce {
    /// La que se va, si aún se ve, y cuánto se ve ya la nueva. Sin `anima`,
    /// cambian de golpe.
    fn seguir(&mut self, ui: &Ui, ahora: Option<&Arc<Cancion>>, anima: bool) -> Option<(Arc<Cancion>, f32)> {
        let t = ui.input(|i| i.time);
        let puesta = std::mem::replace(&mut self.puesta, ahora.cloned());
        if let (Some(puesta), Some(ahora)) = (puesta, ahora)
            && !puesta.misma(ahora)
        {
            self.antes = Some((puesta, t));
        }
        let u = |desde: f64| (t - desde) as f32 / ASOMA;
        self.antes.take_if(|(_, desde)| !anima || ahora.is_none() || u(*desde) >= 1.0);
        let (antes, desde) = self.antes.as_ref()?;
        ui.ctx().request_repaint();
        Some((antes.clone(), u(*desde)))
    }
}

/// Cada cuánto viaja la onda, en segundos.
const VIAJE: f64 = 0.030;
/// Con menos fuerza no se nota que baile.
const MINIMO: f32 = 0.02;

/// Cómo bailan el tiempo de la canción y las ondas con lo que suena de verdad.
#[derive(Default)]
pub(super) struct Baile {
    estela: Estela,
    bandas: [f32; 3],
    /// De 0, quieto, a 1.
    fuerza: f32,
    fase: f32,
    visto: f64,
    empujada: f64,
}

impl Baile {
    /// Un cuadro a los `t` segundos, con las bandas de ahora y sus ritmos.
    fn avanzar(&mut self, t: f64, medida: Option<([f32; 3], [f32; 3])>) {
        // Tras un rato sin verse no se sigue desde lo de antes.
        if t - self.visto > 0.5 {
            *self = Baile::default();
        }
        let dt = (t - std::mem::replace(&mut self.visto, t)).clamp(0.0, 0.1) as f32;
        let (altos, ritmos) = medida.unwrap_or_default();
        self.bandas = suavizar(self.bandas, altos, dt);
        self.fuerza = (self.bandas.into_iter().fold(0.0, f32::max) * 3.0).min(1.0);
        self.fase = (self.fase + 0.14 * dt / 0.033) % TAU;
        if t - self.empujada >= VIAJE {
            self.empujada = t;
            self.estela.empujar(altos, ritmos, Reaccion::Normal);
        }
    }

    fn quieto(&self) -> bool {
        self.fuerza < MINIMO
    }
}

/// Las ondas, a lo ancho de `caja`; quietas, un hilo.
fn dibujar_ondas(ui: &Ui, caja: Rect, baile: &Baile) {
    let (a, b) = (caja.left_center(), caja.right_center());
    let fuerza = if baile.quieto() { 0.0 } else { baile.fuerza };
    if fuerza < 1.0 {
        ui.painter().line_segment([a, b], Stroke::new(1.5, HILO.gamma_multiply(1.0 - fuerza)));
    }
    if fuerza > 0.0 {
        let color = con_alfa(SONIDO, fuerza);
        haz(ui, a, b, caja.height() / 2.0, &baile.estela, |_| 1.0, move |_| color);
    }
}

/// Por dónde va una canción: lo ya sonado baila y lo que falta es una raya tenue.
/// No se toca, así que no lleva bola.
fn dibujar_tiempo(ui: &Ui, a: Pos2, ancho: f32, parte: f32, baile: &Baile) {
    let (largo, fin) = (ancho * parte, a.x + ancho);
    let recta = |de: f32, hasta: f32, color: Color32| {
        let caja = Rect::from_min_max(pos2(de, a.y), pos2(hasta, a.y)).expand(2.0);
        ui.painter().rect_filled(caja, CornerRadius::same(2), color);
    };
    recta((a.x + largo + 4.0).min(fin), fin, velo(0.2));
    if baile.quieto() {
        recta(a.x, a.x + largo, TEXTO);
        return;
    }
    let bandas = baile.bandas.map(|b| b * baile.fuerza);
    // Al callar vuelve a su grueso a la vez que se aquieta.
    let eco = (2.1, 1.0, con_alfa(BOTON, 0.4 * baile.fuerza));
    for (desfase, grosor, color) in [eco, (0.0, 4.0 - 1.5 * baile.fuerza, TEXTO)] {
        let puntos = ondas::tiempo(a, largo, bandas, baile.fase - desfase);
        for punta in [puntos[0], puntos[puntos.len() - 1]] {
            ui.painter().circle_filled(punta, grosor / 2.0, color);
        }
        ui.painter().add(Shape::line(puntos, Stroke::new(grosor, color)));
    }
}

/// «3:41» o, desde la hora, «1:24:14».
fn reloj(ms: u32) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Qué parte de la canción va; sin saber cuánto dura, `None`.
fn parte(c: Option<&Cancion>) -> Option<f32> {
    c.filter(|c| c.dura > 0).map(|c| c.va() as f32 / c.dura as f32)
}

/// Si hay ondas que mover.
fn suenan(m: Mandos, anima: bool) -> bool {
    m.suena && m.ondas && anima
}

/// Un cuadro del baile, y cuándo toca el siguiente: con las ondas moviéndose,
/// enseguida; si no, cuando cambie el tiempo de la canción.
fn bailar(ui: &Ui, baile: &mut Baile, mezcla: &Mezcla, m: Mandos, c: Option<&Cancion>, anima: bool) {
    let suena = suenan(m, anima);
    baile.avanzar(ui.input(|i| i.time), if suena { mezcla.onda_del_celular() } else { None });
    if !anima {
        *baile = Baile::default();
    }
    if suena || !baile.quieto() {
        ui.ctx().request_repaint_after(CUADRO);
    } else if let Some(c) = c.filter(|c| m.suena && c.dura > c.va()) {
        ui.ctx().request_repaint_after(Duration::from_millis(u64::from(1000 - c.va() % 1000)));
    }
}

/// Lo que enseña la ficha o la tira.
#[derive(Clone, Default)]
struct Visto {
    como: Manejada,
    cancion: Option<Arc<Cancion>>,
}

/// La ficha o la tira, mientras aparece, está o se va.
#[derive(Default)]
pub(super) struct Asomo {
    /// Lo último que enseñó: se sigue viendo mientras se va.
    visto: Visto,
    cruce: Cruce,
    /// El último cuadro en que se miró su sitio.
    cuadro: u64,
}

/// Una canción que se va, y cuánto se ve ya la nueva.
type SeVa = Option<(Arc<Cancion>, f32)>;

impl Asomo {
    /// Lo que se pinta en este cuadro, la canción que se va, y cuánto se ve todo,
    /// de 0 a 1. Con el sitio ocupado, nada: el aviso manda. Al llegar a la
    /// pestaña ya está puesta.
    fn seguir(&mut self, ui: &Ui, id: &str, ahora: Visto, libre: bool) -> Option<(Visto, SeVa, f32)> {
        let cuadro = ui.ctx().cumulative_frame_nr();
        let seguido = std::mem::replace(&mut self.cuadro, cuadro) + 1 >= cuadro;
        let hay = libre && ahora.como != Manejada::Nada;
        let anima = libre && seguido && plataforma::animaciones();
        let cuanto = ui.ctx().animate_bool_with_time(Id::unique(id), hay, if anima { ASOMA } else { 0.0 });
        if hay {
            self.visto = ahora;
        }
        if cuanto <= 0.0 {
            // Lo que ya no se ve no se guarda.
            (self.visto, self.cruce) = Default::default();
            return None;
        }
        let se_va = self.cruce.seguir(ui, self.visto.cancion.as_ref(), anima);
        Some((self.visto.clone(), se_va, cuanto))
    }
}

/// De qué va lleno un botón redondo.
#[derive(Clone, Copy)]
enum Fondo {
    Lleno,
    Disco,
    Nada,
}

/// Un botón redondo de lado `lado`, con su dibujo del tamaño que se diga. Uno
/// que no vale se ve apagado y no se deja tocar.
fn redondo(ui: &Ui, id: &str, en: Pos2, lado: f32, (que, tam): (Icono, f32), fondo: Fondo, vale: bool) -> bool {
    let zona = Rect::from_center_size(en, vec2(lado, lado));
    let (tocado, encima) = if vale { piezas::zona(ui, id, zona) } else { (false, false) };
    let queda = if vale { 1.0 } else { APAGADO };
    let (color, dibujo) = match fondo {
        Fondo::Lleno => (if encima { TEXTO } else { LLENO }, SOBRE_LLENO),
        Fondo::Disco => (DISCO, BOTON),
        Fondo::Nada => (Color32::TRANSPARENT, BOTON),
    };
    ui.painter().circle_filled(en, lado / 2.0, color.gamma_multiply(queda));
    if encima && !matches!(fondo, Fondo::Lleno) {
        ui.painter().circle_filled(en, lado / 2.0, velo(0.08));
    }
    piezas::icono(ui, que, en, tam, dibujo.gamma_multiply(queda));
    // Por fuera: sobre el blanco no se vería.
    let aro = zona.expand(4.0);
    piezas::aro(ui, id, aro, (aro.width() / 2.0) as u8);
    tocado
}

/// El cuadro con la nota, en el lugar de una carátula.
fn tapa(ui: &Ui, rect: Rect, redondez: u8) {
    ui.painter().rect_filled(rect, CornerRadius::same(redondez), TAPA);
    piezas::icono(ui, Icono::Nota, rect.center(), rect.width() * 0.45, DIBUJO);
}

/// Pausa o sigue, según lo que esté pasando.
fn pausa(ui: &Ui, id: &str, en: Pos2, (lado, tam): (f32, f32), m: Mandos) -> Option<Toque> {
    let (que, toque) = if m.suena { (Icono::Pausa, Toque::Pausar) } else { (Icono::Tocar, Toque::Seguir) };
    redondo(ui, id, en, lado, (que, tam), Fondo::Lleno, m.pausa).then_some(toque)
}

/// Si lleva algo entre lo que dice y los botones: el tiempo o las ondas.
fn con_medio(m: Mandos, c: Option<&Cancion>) -> bool {
    m.ondas || parte(c).is_some()
}

fn alto_de_ficha(que: &Visto) -> f32 {
    let Manejada::Hay(m) = que.como else { return DICE };
    match (con_medio(m, que.cancion.as_deref()), m.volumen.is_some()) {
        (true, true) => 196.0,
        (true, false) => 160.0,
        (false, true) => 168.0,
        (false, false) => 128.0,
    }
}

/// La ficha entera, desde lo alto de `caja`. Devuelve lo que se tocó.
fn ficha(ui: &Ui, caja: Rect, t: &Textos, que: &Visto, se_va: SeVa, baile: &Baile) -> Option<Toque> {
    let en = |x: f32, y: f32| caja.min + vec2(x, y);
    piezas::tarjeta(ui, caja);
    tapa(ui, Rect::from_min_size(en(12.0, 12.0), vec2(48.0, 48.0)), 8);
    let m = match que.como {
        Manejada::Hay(m) => m,
        otra => {
            // Hasta 8 antes del borde.
            let poner = |que: &'static str, y: f32, fuente, color| {
                Linea::Nuestra(que).escribir(ui, en(72.0, y), fuente, color, caja.width() - 80.0);
            };
            let ([que, nota], tam) = match otra {
                Manejada::NadaSuena => (t.musica.nada, 12.5),
                Manejada::Apagada => {
                    let [que, uno, dos] = t.musica.sin_permiso;
                    poner(que, 20.0, negrita(14.0), TEXTO);
                    poner(uno, 39.0, letra(12.0), SUAVE);
                    poner(dos, 55.0, letra(12.0), SUAVE);
                    return None;
                }
                _ => (t.musica.de_antes, 12.0),
            };
            poner(que, 27.0, negrita(14.0), TEXTO);
            poner(nota, 46.0, letra(tam), SUAVE);
            return None;
        }
    };
    let c = que.cancion.as_deref();
    let sitio = Sitio {
        x: en(72.0, 0.0).x,
        sola: en(0.0, 36.0).y,
        dos: [en(0.0, 27.0).y, en(0.0, 46.0).y],
        ancho: 196.0,
        letras: [negrita(14.0), letra(12.5)],
    };
    let antes = se_va.map(|(antes, u)| (letrero(t.musica, m, Some(&antes)), u));
    sitio.escribir(ui, &letrero(t.musica, m, c), antes);

    let baja = if con_medio(m, c) { MEDIO } else { 0.0 };
    if let (Some(parte), Some(c)) = (parte(c), c) {
        dibujar_tiempo(ui, en(14.0, 76.0), 252.0, parte, baile);
        piezas::texto(ui, en(14.0, 96.0), Align2::LEFT_CENTER, &reloj(c.va()), cifra(12.0), SUAVE);
        piezas::texto(ui, en(266.0, 96.0), Align2::RIGHT_CENTER, &reloj(c.dura), cifra(12.0), SUAVE);
    } else if m.ondas {
        dibujar_ondas(ui, Rect::from_min_size(en(14.0, 66.0), vec2(252.0, 32.0)), baile);
    }
    let y = 94.0 + baja;
    let lado = |id, x, que, vale| redondo(ui, id, en(x, y), 40.0, (que, 18.0), Fondo::Disco, vale);
    let mut toque = lado("musica-anterior", 88.0, Icono::Previa, m.anterior).then_some(Toque::Anterior);
    toque = toque.or(pausa(ui, "musica-pausa", en(140.0, y), (44.0, 20.0), m));
    toque = toque.or(lado("musica-siguiente", 192.0, Icono::Siguiente, m.siguiente).then_some(Toque::Siguiente));
    let Some(volumen) = m.volumen else { return toque };

    let y = if baja > 0.0 { 174.0 } else { 146.0 };
    raya(ui, caja.min.x + 12.0..=caja.max.x - 12.0, caja.min.y + y - 22.0);
    let altavoz = if volumen > 50 { Icono::Altavoz } else { Icono::AltavozBajo };
    piezas::icono(ui, altavoz, en(21.0, y), 18.0, SUAVE);
    let barra = Rect::from_center_size(en(128.0, y), vec2(172.0, 24.0));
    let nuevo = piezas::deslizante_a_pasos(ui, "musica-volumen", barra, volumen, true, m.pasos);
    let dice = format!("{}{}", nuevo.unwrap_or(volumen), t.por_ciento);
    piezas::texto(ui, en(caja.width() - 12.0, y), Align2::RIGHT_CENTER, &dice, cifra(12.0), SUAVE);
    toque.or(nuevo.map(Toque::Volumen))
}

/// La tira: pausa y siguiente, nada más.
fn tira(ui: &Ui, caja: Rect, t: &TextosMusica, m: Mandos, c: Option<&Cancion>, se_va: SeVa) -> Option<Toque> {
    let en = |x: f32| pos2(caja.min.x + x, caja.center().y);
    piezas::tarjeta(ui, caja);
    tapa(ui, Rect::from_center_size(en(24.0), vec2(32.0, 32.0)), 6);
    let sitio = Sitio {
        x: en(50.0).x,
        sola: caja.center().y,
        dos: [caja.min.y + 16.0, caja.min.y + 33.0],
        ancho: 142.0,
        letras: [negrita(13.0), letra(11.5)],
    };
    sitio.escribir(ui, &corto(t.tira, c), se_va.map(|(antes, u)| (corto(t.tira, Some(&antes)), u)));
    let toque = pausa(ui, "tira-pausa", en(220.0), (32.0, 15.0), m);
    let sigue = redondo(ui, "tira-siguiente", en(256.0), 32.0, (Icono::Siguiente, 15.0), Fondo::Nada, m.siguiente);
    toque.or(sigue.then_some(Toque::Siguiente))
}

/// Lo que el bloque del menú recuerda de un cuadro a otro. Se dibuja en su propia
/// ventana: por eso lleva de dónde sacar las ondas.
pub(super) struct EnMenu {
    pub mezcla: Arc<Mezcla>,
    pub anima: bool,
    pub cruce: Cruce,
    pub baile: Baile,
}

/// El alto del bloque del menú: con el tiempo de la canción, más.
pub(super) fn alto_de_bloque(c: Option<&Cancion>) -> f32 {
    if parte(c).is_some() { BLOQUE_ALTO } else { BLOQUE }
}

/// El bloque del menú del reloj: qué suena, por dónde va, y anterior, pausa y
/// siguiente.
pub(super) fn bloque(
    ui: &Ui,
    caja: Rect,
    dice: &'static str,
    m: Mandos,
    cancion: Option<&Arc<Cancion>>,
    suyo: &mut EnMenu,
) -> Option<Toque> {
    let en = |x: f32, y: f32| caja.min + vec2(x, y);
    let c = cancion.map(|c| &**c);
    ui.painter().rect_filled(caja, CornerRadius::same(8), FONDO);
    tapa(ui, Rect::from_min_size(en(8.0, 8.0), vec2(40.0, 40.0)), 8);
    let sitio = Sitio {
        x: en(60.0, 0.0).x,
        sola: en(0.0, 28.0).y,
        dos: [en(0.0, 19.0).y, en(0.0, 37.0).y],
        ancho: 94.0,
        letras: [negrita(13.0), letra(12.0)],
    };
    let antes = suyo.cruce.seguir(ui, cancion, suyo.anima);
    sitio.escribir(ui, &corto(dice, c), antes.map(|(antes, u)| (corto(dice, Some(&antes)), u)));
    if let Some(parte) = parte(c) {
        bailar(ui, &mut suyo.baile, &suyo.mezcla, m, c, suyo.anima);
        dibujar_tiempo(ui, en(12.0, 66.0), 248.0, parte, &suyo.baile);
    }
    let lado = |id, x, que, vale| redondo(ui, id, en(x, 28.0), 32.0, (que, 15.0), Fondo::Nada, vale);
    let mut toque = lado("menu-anterior", 174.0, Icono::Previa, m.anterior).then_some(Toque::Anterior);
    toque = toque.or(pausa(ui, "menu-pausa", en(211.0, 28.0), (36.0, 17.0), m));
    toque.or(lado("menu-siguiente", 248.0, Icono::Siguiente, m.siguiente).then_some(Toque::Siguiente))
}

/// Un lienzo para pintarla a medio ver.
fn lienzo(ui: &mut Ui, caja: Rect, cuanto: f32) -> Ui {
    let mut suyo = ui.new_child(UiBuilder::new().max_rect(caja));
    suyo.multiply_opacity(cuanto);
    suyo
}

/// Cómo está la de quien está conectado.
fn la_suya(v: &Vista) -> Visto {
    if v.conexion != Conexion::Conectado {
        return Visto::default();
    }
    Visto { como: v.manejada, cancion: v.cancion.clone() }
}

/// Lo que se puede hacer con ella, si suena o está en pausa.
pub(super) fn mandos(v: &Vista) -> Option<Mandos> {
    match v.manejada {
        Manejada::Hay(m) if v.conexion == Conexion::Conectado => Some(m),
        _ => None,
    }
}

/// Y qué es, si se sabe.
pub(super) fn cancion(v: &Vista) -> Option<&Arc<Cancion>> {
    v.cancion.as_ref().filter(|_| mandos(v).is_some())
}

/// Lo mismo que `mandos` para donde no se enseña el volumen: así, moverlo no es
/// una novedad.
pub(super) fn sin_volumen(v: &Vista) -> Option<Mandos> {
    mandos(v).map(|m| Mandos { volumen: None, pasos: 0, callo: false, ..m })
}

/// Y para donde tampoco van las ondas.
pub(super) fn solo_botones(v: &Vista) -> Option<Mandos> {
    sin_volumen(v).map(|m| Mandos { ondas: false, ..m })
}

impl Ventana {
    /// La ficha de «Parlante», desde `arriba`. `libre`: ningún aviso ocupa su
    /// sitio.
    pub(super) fn ficha_de_musica(&mut self, ui: &mut Ui, rect: Rect, arriba: f32, t: &Textos, v: &Vista, libre: bool) {
        self.mira_musica |= libre;
        let ahora = la_suya(v);
        let hay = ahora.como != Manejada::Nada;
        let asomo = self.asomos.0.seguir(ui, "ficha-musica", ahora, libre);
        let Some((mut que, se_va, cuanto)) = asomo else { return };
        if let Manejada::Hay(m) = &mut que.como {
            if let Some(n) = &mut m.volumen {
                *n = mientras_se_pone(ui, &mut self.pedido_en_ficha, *n);
            }
            if con_medio(*m, que.cancion.as_deref()) {
                let (mezcla, anima) = (self.fuente.mezcla(), plataforma::animaciones());
                // Con su sonido en la PC ya las mide ella.
                self.baila_musica |= hay && suenan(*m, anima) && !mezcla.llega_musica();
                bailar(ui, &mut self.baile, mezcla, *m, que.cancion.as_deref(), anima);
            }
        }
        let caja = Rect::from_min_size(pos2(rect.min.x, arriba), vec2(rect.width(), alto_de_ficha(&que)));
        let toque = ficha(&lienzo(ui, caja, cuanto), caja, t, &que, se_va, &self.baile);
        // Al acabar de tocar la barra se olvida lo mandado con ese toque.
        if ui.input(|i| !i.pointer.any_down() && !i.pointer.any_released()) {
            self.mandado_en_ficha = None;
        }
        // Mientras se va ya no hay a quién mandarle nada.
        let Some(toque) = toque.filter(|_| hay) else { return };
        if let Toque::Volumen(n) = toque {
            // Con el ratón quieto no se repite, aunque el celular no haga caso.
            if self.mandado_en_ficha.replace(n) == Some(n) {
                return;
            }
            self.pedido_en_ficha = Some((n, Instant::now()));
        }
        self.fuente.ordenar(Orden::Tocar(toque));
    }

    /// La tira de «Micrófono», justo encima del botón del pie, y solo con algo
    /// que manejar. `ocupado`: hasta dónde llega lo de arriba.
    pub(super) fn tira_de_musica(&mut self, ui: &mut Ui, rect: Rect, ocupado: f32, t: &Textos, v: &Vista) {
        let caja = Rect::from_min_size(pos2(rect.min.x, rect.max.y - 44.0 - TIRA), vec2(rect.width(), TIRA));
        let libre = ocupado <= caja.min.y;
        self.mira_musica |= libre;
        let hay = mandos(v).is_some();
        let ahora = if hay { la_suya(v) } else { Visto::default() };
        let asomo = self.asomos.1.seguir(ui, "tira-musica", ahora, libre);
        let Some((Visto { como: Manejada::Hay(m), cancion }, se_va, cuanto)) = asomo else { return };
        let toque = tira(&lienzo(ui, caja, cuanto), caja, t.musica, m, cancion.as_deref(), se_va);
        if let Some(toque) = toque.filter(|_| hay) {
            self.fuente.ordenar(Orden::Tocar(toque));
        }
    }

    /// Al acabar un cuadro, dice si el sitio de la ficha o de la tira está a la
    /// vista, haya algo que pintar o no: si no se mira, el celular no cuenta qué
    /// suena. Y si además se están viendo las ondas, para que las mida.
    pub(super) fn decir_si_se_mira(&mut self, ctx: &Context) {
        let mira = std::mem::take(&mut self.mira_musica) && !self.tapada(ctx);
        let baila = std::mem::take(&mut self.baila_musica);
        self.fuente.mezcla().mirar_manejada(Lugar::Ventana, mira);
        self.fuente.mezcla().mirar_ondas(Lugar::Ventana, mira && baila);
    }

    /// Escondida o minimizada no se dibuja nada: se dice aparte, y no se queda
    /// con lo que enseñaba.
    pub(super) fn dejar_de_mirar_tapada(&mut self, ctx: &Context) {
        if self.tapada(ctx) {
            self.fuente.mezcla().mirar_manejada(Lugar::Ventana, false);
            self.asomos = Default::default();
        }
    }

    /// Si el menú del reloj está enseñando ondas que tiene que medir el celular.
    pub(super) fn menu_con_ondas(&self, v: &Vista) -> bool {
        let suena = mandos(v).is_some_and(|m| suenan(m, plataforma::animaciones()));
        suena && parte(cancion(v).map(|c| &**c)).is_some() && !self.fuente.mezcla().llega_musica()
    }

    fn tapada(&self, ctx: &Context) -> bool {
        self.escondida || ctx.input(|i| i.viewport().minimized == Some(true))
    }
}
