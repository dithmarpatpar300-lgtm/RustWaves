//! El menú del icono junto al reloj, en su propia ventana, y lo que ese icono
//! cuenta. Todo sale de la misma `Vista` y el mismo `Momento` que la ventana.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Event, Key, Rect, Stroke, StrokeKind, Ui, ViewportBuilder, ViewportCommand,
    ViewportId, pos2, vec2,
};
use enlace::estado::Modo;
use novedad::Version;

use super::bateria::Toca;
use super::isla::{ParaIsla, Pide};
use super::lado::nombre;
use super::musica::{self, EnMenu, alto_de_bloque, cancion, mandos, sin_volumen};
use super::piezas::{self, BUENA, ENLACE, Icono, MEDIA, TEXTO, VOZ, con_alfa, fuerte, letra, negrita, recortado, texto, velo};
use super::sitios::{Pagina, Parte};
use super::textos::Textos;
use super::{Momento, Ventana, llegada};
use crate::atajo::{Cartel, Cual, Teclas};
use crate::manejada::{self, Cancion, Mandos, Toque};
use crate::motor::{Conexion, Orden, Vista};
use crate::{cerrojo, plataforma};

/// Lo que dice el icono con su dibujo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Nadie,
    Bien,
    /// El micrófono está encendido: te oyen.
    Habla,
    /// Algo falla.
    Ojo,
}

/// Dónde sale el menú, en puntos de la pantalla: junto a qué, el área útil de
/// ese monitor (izquierda, arriba, derecha, abajo) y su escala.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lugar {
    pub en: (i32, i32),
    pub area: [i32; 4],
    pub escala: f32,
}

/// Lo que se pide desde fuera de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Evento {
    Abrir,
    Menu(Lugar),
    /// Terminar el programa del todo.
    Cerrar,
    /// Se pulsó el atajo para silenciarse.
    Atajo,
    /// Las teclas de enviar lo copiado.
    LoCopiado,
    /// Lo pidió la isla de Radixdot.
    Isla(Pide),
}

/// El icono junto al reloj: el de Windows, o uno de mentira en las pruebas.
pub trait Reloj {
    /// Si está puesto ahora mismo. Sin él, la X cierra el programa.
    fn puesto(&self) -> bool;
    /// Lo siguiente que se pidió, si hay algo.
    fn evento(&self) -> Option<Evento>;
    /// Lo que enseña y lo que se lee al pasar el ratón por encima.
    fn contar(&mut self, estado: Estado, linea: &str);
    /// Una notificación.
    fn avisar(&self, titulo: &str, que: &str);
    /// Una que solo sirve ahora, como una pregunta que vence: si no puede salir
    /// ya, no sale más tarde. Tocarla abre la ventana, nada más.
    fn avisar_ya(&self, titulo: &str, que: &str);
    /// Quita la que hubiera: ya no viene al caso.
    fn retirar_aviso(&self);
    /// El programa se está cerrando: ya no se le puede pedir que se muestre.
    fn despedirse(&self);
    /// Avisar al pulsar esas teclas para `cual`; sin ellas, se sueltan las
    /// suyas. `false` si las tiene otro programa.
    fn atajo(&self, cual: Cual, teclas: Option<Teclas>) -> bool;
    /// Lo que se está pulsando en la ventana, al elegir las teclas.
    fn pulsada(&self) -> Option<Teclas>;
    /// El carácter que el teclado escribe con ellas.
    fn escribe(&self, teclas: Teclas) -> Option<char>;
    /// Si alguna de esas teclas sigue abajo.
    fn apretadas(&self, teclas: &[u16]) -> bool;
    /// Toma el permiso de ponerse al frente, antes de enseñar la ventana.
    fn al_frente(&self);
    /// Si hay algo copiado, sin leerlo.
    fn hay_copiado(&self) -> bool;
    /// El cartelito de un atajo, y su tono.
    fn cartel(&self, cartel: Cartel, texto: &str);
    fn tono(&self, cartel: Cartel);
    /// Si la isla de Radixdot está conectada.
    fn isla(&self) -> bool;
    /// Si además se ve: se esconde a pantalla completa y ante una maximizada.
    fn isla_a_la_vista(&self) -> bool;
    /// Cómo está todo, para ella. Si no cambió, no se le manda.
    fn contar_a_la_isla(&self, estado: &ParaIsla);
}

pub struct TextosMenu {
    pub encendido: &'static str,
    pub en_silencio: &'static str,
    pub oye: &'static str,
    pub musica: &'static str,
    /// Lo que dice el bloque para manejarla, si no se sabe qué es.
    pub bloque: &'static str,
    pub nadie: &'static str,
    pub actualizar: &'static str,
    pub abrir: &'static str,
    pub enviar: &'static str,
    pub callar: &'static str,
    pub oir: &'static str,
    pub parar: &'static str,
    pub ajustes: &'static str,
    pub cerrar: &'static str,
    /// El aviso de la primera vez que se esconde.
    pub sigue: (&'static str, &'static str),
}

pub const ES: TextosMenu = TextosMenu {
    encendido: "Micrófono encendido",
    en_silencio: "Micrófono en silencio",
    oye: "El celular oye la PC",
    musica: "Suena la música del celular",
    bloque: "Música",
    nadie: "Abre RustWaves en tu celular",
    actualizar: "Actualizar a la",
    abrir: "Abrir RustWaves",
    enviar: "Enviar al celular",
    callar: "Silenciar el micrófono",
    oir: "Oír la PC en el celular",
    parar: "Parar la música del celular",
    ajustes: "Ajustes",
    cerrar: "Cerrar RustWaves",
    sigue: ("RustWaves sigue abierto", "Está junto al reloj. Para cerrarlo, haz clic derecho en su icono."),
};

pub const EN: TextosMenu = TextosMenu {
    encendido: "Microphone on",
    en_silencio: "Microphone muted",
    oye: "The phone is hearing the PC",
    musica: "Playing the phone's music",
    bloque: "Music",
    nadie: "Open RustWaves on your phone",
    actualizar: "Update to",
    abrir: "Open RustWaves",
    enviar: "Send to phone",
    callar: "Mute the microphone",
    oir: "Hear the PC on the phone",
    parar: "Stop the phone's music",
    ajustes: "Settings",
    cerrar: "Quit RustWaves",
    sigue: ("RustWaves is still open", "It is next to the clock. To quit, right-click its icon."),
};

/// La cabecera del menú, y lo que cuenta el icono.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cabecera {
    pub estado: Estado,
    pub linea: &'static str,
    quien: String,
    punto: Color32,
    conectado: bool,
    /// Lo que dice el bloque de la música, si no se sabe qué es.
    bloque: &'static str,
}

const GRIS: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
const OJO: Color32 = Color32::from_rgb(0xff, 0xb3, 0x47);

pub(super) fn cabecera(v: &Vista, momento: Momento, senal: u8, t: &Textos) -> Cabecera {
    let m = t.menu;
    let conectado = v.conexion == Conexion::Conectado;
    let (estado, linea, punto) = match momento {
        Momento::Saliendo => (Estado::Nadie, momento.titulo(t), GRIS),
        Momento::Esperando | Momento::Fuera | Momento::Perdida | Momento::Mudada => (Estado::Nadie, m.nadie, GRIS),
        Momento::SinRed | Momento::SinEscucha | Momento::SinSalida | Momento::SinCable => {
            (Estado::Ojo, momento.titulo(t), OJO)
        }
        _ if senal == 1 => (Estado::Ojo, t.baja.0, OJO),
        Momento::Hablando | Momento::Prueba => (Estado::Habla, m.encendido, BUENA),
        Momento::Mudo => (Estado::Bien, m.en_silencio, GRIS),
        _ if llegada::llega(v) => (Estado::Bien, m.musica, BUENA),
        _ if v.oido => (Estado::Bien, m.oye, BUENA),
        Momento::Llamada => (Estado::Bien, t.t_llamada, GRIS),
        // La que suena allá y se maneja desde aquí; en pausa se vuelve a la señal.
        Momento::Apagado if mandos(v).is_some_and(|m| m.suena) => (Estado::Bien, m.musica, BUENA),
        Momento::Apagado if senal == 2 => (Estado::Bien, t.media.0, MEDIA),
        Momento::Apagado => (Estado::Bien, t.buena.0, BUENA),
    };
    let quien = if conectado { nombre(v, t) } else { t.sin_celular }.to_string();
    Cabecera { estado, linea, quien, punto, conectado, bloque: m.bloque }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Que {
    Actualizar,
    Abrir,
    Enviar,
    Callar,
    Oir,
    Parar,
    Ajustes,
    Cerrar,
}

/// Lo tocado en el menú: una fila o un botón de la música.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Elegido {
    Fila(Que),
    Musica(Toque),
}

#[derive(Debug, Clone, PartialEq)]
struct Fila {
    que: Que,
    texto: String,
    /// Con interruptor, y si está puesto.
    llave: Option<bool>,
    /// Lo que en la ventana no se podría tocar, aquí tampoco.
    activa: bool,
}

/// Solo las filas que sirven ahora. «Cerrar» va siempre la última.
fn filas(v: &Vista, momento: Momento, modo: Modo, captura: bool, nueva: Option<Version>, t: &Textos) -> Vec<Fila> {
    let m = t.menu;
    let fila = |que, texto: &str| Fila { que, texto: texto.into(), llave: None, activa: true };
    let mut filas = Vec::new();
    if let Some(nueva) = nueva {
        filas.push(fila(Que::Actualizar, &format!("{} {nueva}", m.actualizar)));
    }
    filas.push(fila(Que::Abrir, m.abrir));
    if v.conexion == Conexion::Conectado {
        filas.push(fila(Que::Enviar, m.enviar));
        let llave = Some(modo == Modo::Silenciado);
        filas.push(Fila { llave, activa: momento.manda(), ..fila(Que::Callar, m.callar) });
        filas.push(if llegada::llega(v) {
            fila(Que::Parar, m.parar)
        } else {
            Fila { llave: Some(v.parlante), activa: captura, ..fila(Que::Oir, m.oir) }
        });
    }
    filas.push(fila(Que::Ajustes, m.ajustes));
    filas.push(fila(Que::Cerrar, m.cerrar));
    filas
}

/// Lo que se espera a que el motor confirme un interruptor.
const CONFIRMAR: Duration = Duration::from_secs(1);

const ANCHO: f32 = 288.0;
const BORDE: f32 = 8.0;
const CABECERA: f32 = 56.0;
/// Una raya con su aire.
const CORTE: f32 = 17.0;
const FILA: f32 = 36.0;

/// Lo que da su alto al menú: cuántas filas lleva, y el alto del bloque de la
/// música, que va entre la cabecera y ellas (0, sin él).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lleva {
    filas: usize,
    musica: f32,
}

impl Lleva {
    fn de(filas: usize, musica: bool, cancion: Option<&Cancion>) -> Lleva {
        Lleva { filas, musica: if musica { alto_de_bloque(cancion) } else { 0.0 } }
    }

    /// Donde empiezan las filas. El bloque alto deja más aire debajo.
    fn arriba(self) -> f32 {
        let aire = if self.musica > musica::BLOQUE { 8.0 } else { 0.0 };
        BORDE + CABECERA + CORTE + self.musica + aire
    }

    fn alto(self) -> f32 {
        self.arriba() + FILA * self.filas as f32 + CORTE + BORDE
    }
}

/// Dónde cae la fila `i`: la última va tras su raya.
fn sitio_de_fila(i: usize, lleva: Lleva) -> Rect {
    let raya = if i + 1 == lleva.filas { CORTE } else { 0.0 };
    let y = lleva.arriba() + FILA * i as f32 + raya;
    Rect::from_min_size(pos2(BORDE, y), vec2(ANCHO - 2.0 * BORDE, FILA))
}

/// La caja del menú en la pantalla (izquierda, arriba, ancho, alto): hacia
/// arriba y a la izquierda de donde se tocó; al otro lado si no cabe, y siempre
/// entera dentro del área útil.
fn sitio(lugar: &Lugar, lleva: Lleva) -> [i32; 4] {
    let mide = |puntos: f32| (puntos * lugar.escala).round() as i32;
    let (ancho, alto) = (mide(ANCHO), mide(lleva.alto()));
    let [izq, arriba, der, abajo] = lugar.area;
    let poner = |en: i32, largo: i32, desde: i32, hasta: i32| {
        let p = if en - largo >= desde { en - largo } else { en };
        p.min(hasta - largo).max(desde)
    };
    [poner(lugar.en.0, ancho, izq, der), poner(lugar.en.1, alto, arriba, abajo), ancho, alto]
}

/// Lo que comparten la ventana y el menú, que se dibuja por su cuenta.
struct Dentro {
    cabecera: Cabecera,
    /// La música del celular, si hay algo que manejar.
    musica: Option<Mandos>,
    cancion: Option<Arc<Cancion>>,
    en_menu: EnMenu,
    filas: Vec<Fila>,
    animado: bool,
    /// La fila bajo el ratón o elegida con las flechas.
    marcada: Option<usize>,
    /// Lo elegido que la ventana aún no ha atendido.
    tocadas: Vec<Elegido>,
    cerrado: bool,
    /// Tuvo el teclado: al perderlo, se cierra.
    enfocado: bool,
    /// Cuándo se empezó a ver.
    desde: Option<f64>,
}

impl Dentro {
    fn lleva(&self) -> Lleva {
        Lleva::de(self.filas.len(), self.musica.is_some(), self.cancion.as_deref())
    }

    fn elegir(&mut self, i: usize) {
        let fila = &mut self.filas[i];
        if !fila.activa || self.cerrado {
            return;
        }
        self.tocadas.push(Elegido::Fila(fila.que));
        // El interruptor se mueve ya; el motor confirma después.
        match &mut fila.llave {
            Some(puesta) => *puesta = !*puesta,
            None => self.cerrado = true,
        }
    }

    /// Flechas, Intro y Esc.
    fn teclas(&mut self, ui: &Ui) {
        let [baja, sube, intro, fuera, tabula] = ui.input(|i| {
            [Key::ArrowDown, Key::ArrowUp, Key::Enter, Key::Escape, Key::Tab].map(|k| i.key_pressed(k))
        });
        self.cerrado |= fuera;
        // A los botones de la música se llega con el tabulador. O eso o las
        // flechas: con los dos a la vez, Intro haría dos cosas.
        if tabula {
            self.marcada = None;
        } else if baja || sube {
            ui.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
        }
        let n = self.filas.len();
        for (tecla, paso) in [(baja, 1), (sube, n - 1)] {
            if !tecla {
                continue;
            }
            // Sin ninguna, hacia abajo la primera y hacia arriba la última.
            let mut i = self.marcada.unwrap_or(if paso == 1 { n - 1 } else { 0 });
            for _ in 0..n {
                i = (i + paso) % n;
                if self.filas[i].activa {
                    self.marcada = Some(i);
                    break;
                }
            }
        }
        // Con algo elegido por el tabulador, Intro es suyo, aunque el ratón haya
        // marcado una fila después.
        let intro = intro && ui.memory(|m| m.focused().is_none());
        if let Some(i) = self.marcada.filter(|i| intro && *i < n) {
            self.elegir(i);
        }
    }

    /// Un cuadro del menú, desde la esquina de su ventana.
    fn dibujar(&mut self, ui: &mut Ui) {
        piezas::seguir_teclado(ui.ctx());
        self.teclas(ui);
        let ahora = ui.input(|i| i.time);
        let entrada =
            if self.animado { ((ahora - *self.desde.get_or_insert(ahora)) / 0.08).min(1.0) as f32 } else { 1.0 };
        if entrada < 1.0 {
            ui.ctx().request_repaint();
        }
        ui.multiply_opacity(entrada);
        let baja = vec2(0.0, 4.0 * (1.0 - entrada));
        let caja = ui.max_rect().translate(baja);
        // Lisos: con transparencia se leía la ventana de detrás. El borde es el
        // blanco al 12 % sobre el fondo.
        let borde = Stroke::new(1.0, Color32::from_rgb(0x3b, 0x3b, 0x3b));
        let fondo = Color32::from_rgb(0x20, 0x20, 0x20);
        ui.painter().rect(caja, CornerRadius::same(8), fondo, borde, StrokeKind::Inside);

        let c = &self.cabecera;
        let ficha = Rect::from_min_size(pos2(16.0, 16.0) + baja, vec2(40.0, 40.0));
        let (tras, trazo) = if c.conectado {
            (Color32::from_rgb(0x4a, 0x22, 0x14), VOZ)
        } else {
            (Color32::from_rgb(0x2f, 0x2f, 0x2f), Color32::from_rgb(0x9a, 0x9a, 0x9a))
        };
        ui.painter().rect_filled(ficha, CornerRadius::same(8), tras);
        piezas::icono(ui, Icono::Celular, ficha.center(), 20.0, trazo);
        let quien = recortado(ui, &c.quien, negrita(14.0), TEXTO, ANCHO - 68.0 - 16.0);
        ui.painter().galley(pos2(68.0, 28.0 - quien.size().y / 2.0) + baja, quien, TEXTO);
        ui.painter().circle_filled(pos2(72.0, 46.0) + baja, 4.0, c.punto);
        let gris = Color32::from_rgb(0xb4, 0xb4, 0xb4);
        let linea = recortado(ui, c.linea, letra(12.0), gris, ANCHO - 84.0 - 16.0);
        ui.painter().galley(pos2(84.0, 46.0 - linea.size().y / 2.0) + baja, linea, gris);

        let (n, lleva) = (self.filas.len(), self.lleva());
        let rayas = [BORDE + CABECERA, sitio_de_fila(n - 1, lleva).min.y - CORTE];
        for y in rayas {
            piezas::raya(ui, 16.0..=ANCHO - 16.0, y + 8.5 + baja.y);
        }
        if let Some(m) = self.musica {
            let caja = Rect::from_min_size(pos2(BORDE, 80.0) + baja, vec2(ANCHO - 2.0 * BORDE, lleva.musica));
            // No cierra el menú: se puede pasar de canción varias veces.
            let toque =
                musica::bloque(ui, caja, self.cabecera.bloque, m, self.cancion.as_ref(), &mut self.en_menu);
            self.tocadas.extend(toque.filter(|_| !self.cerrado).map(Elegido::Musica));
        }
        // El ratón marca al moverse; quieto, no le quita la fila a las flechas.
        let movido = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerGone)));
        if movido {
            self.marcada = None;
        }
        let mut tocada = None;
        for i in 0..n {
            let rect = sitio_de_fila(i, lleva).translate(baja);
            let (clic, encima) =
                if self.filas[i].activa { piezas::zona(ui, &format!("menu{i}"), rect) } else { (false, false) };
            if clic {
                tocada = Some(i);
            }
            if encima && movido {
                self.marcada = Some(i);
            }
            fila(ui, rect, &self.filas[i], self.marcada == Some(i));
        }
        if let Some(i) = tocada {
            self.elegir(i);
        }
    }
}

fn fila(ui: &Ui, rect: Rect, fila: &Fila, marcada: bool) {
    let alfa = if fila.activa { 1.0 } else { 0.4 };
    if marcada {
        ui.painter().rect_filled(rect, CornerRadius::same(4), velo(0.08));
    }
    let nueva = fila.que == Que::Actualizar;
    let y = rect.center().y;
    let (dibujo, lado) = match fila.que {
        Que::Actualizar => (Icono::Bajar, 16.0),
        Que::Abrir => (Icono::Programa, 16.0),
        Que::Enviar => (Icono::Subir, 16.0),
        Que::Callar => (Icono::Microfono, 16.0),
        Que::Oir => (Icono::Altavoz, 16.0),
        // Su cuadrado es algo menor que el de la maqueta.
        Que::Parar => (Icono::Alto, 19.0),
        Que::Ajustes => (Icono::Perillas, 16.0),
        Que::Cerrar => (Icono::Apagar, 16.0),
    };
    let color = if nueva { ENLACE } else { Color32::from_rgb(0xcf, 0xcf, 0xcf) };
    piezas::icono(ui, dibujo, pos2(rect.min.x + 20.0, y), lado, con_alfa(color, alfa));
    let color = con_alfa(if nueva { ENLACE } else { TEXTO }, alfa);
    let fuente = if fila.que == Que::Abrir { fuerte(14.0) } else { letra(14.0) };
    texto(ui, pos2(rect.min.x + 40.0, y), Align2::LEFT_CENTER, &fila.texto, fuente, color);
    if let Some(puesta) = fila.llave {
        let llave = Rect::from_min_size(pos2(rect.max.x - 48.0, y - 10.0), vec2(36.0, 20.0));
        let redonda = CornerRadius::same(10);
        let bola = if puesta {
            ui.painter().rect_filled(llave, redonda, con_alfa(Color32::from_rgb(0xf2, 0xf2, 0xf2), alfa));
            (26.0, Color32::BLACK)
        } else {
            let aro = Stroke::new(1.5, con_alfa(Color32::from_rgb(0x8a, 0x8a, 0x8a), alfa));
            ui.painter().rect_stroke(llave, redonda, aro, StrokeKind::Inside);
            (10.0, Color32::from_rgb(0xbd, 0xbd, 0xbd))
        };
        ui.painter().circle_filled(pos2(llave.min.x + bola.0, y), 6.0, con_alfa(bola.1, alfa));
    }
}

/// Lo que enseña el menú.
type Foto = (Cabecera, Option<Mandos>, Option<Arc<Cancion>>, Vec<Fila>);

/// El menú abierto.
pub(super) struct Menu {
    id: ViewportId,
    lugar: Lugar,
    /// Lo que llevaba al nacer: su ventana se crea con ese tamaño.
    nacio: Lleva,
    titulo: String,
    dentro: Arc<Mutex<Dentro>>,
    /// Lo último que se le contó, y cuándo se movió un interruptor después.
    contado: Foto,
    movido: Option<Instant>,
    #[cfg(windows)]
    marco: Arc<Mutex<crate::bandeja::Marco>>,
}

impl Menu {
    fn cerrar(&self) {
        cerrojo(&self.dentro).cerrado = true;
        #[cfg(windows)]
        cerrojo(&self.marco).esconder();
    }

    /// Hay que pedirlo en cada cuadro de la ventana; se dibuja aparte.
    fn mostrar(&self, ctx: &egui::Context) {
        let [x, y, ..] = sitio(&self.lugar, self.nacio).map(|p| p as f32 / self.lugar.escala);
        let como = ViewportBuilder::default()
            // Otro que el de la ventana, para que no se vista como ella.
            .with_title(&self.titulo)
            .with_inner_size([ANCHO, self.nacio.alto()])
            .with_position([x, y])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            // Se enseña ya en su sitio y pintado.
            .with_visible(false);
        let dentro = self.dentro.clone();
        #[cfg(windows)]
        let (marco, lugar) = (self.marco.clone(), self.lugar);
        ctx.show_viewport_deferred(self.id, como, move |ui, _| {
            let mut d = cerrojo(&dentro);
            #[cfg(windows)]
            if !d.cerrado && !cerrojo(&marco).seguir(sitio(&lugar, d.lleva())) {
                // Aún no se ve: el primer cuadro sale vacío.
                ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
                ui.ctx().request_repaint();
                return;
            }
            d.dibujar(ui);
            let (enfocado, pide_cerrar) =
                ui.input(|i| (i.viewport().focused == Some(true), i.viewport().close_requested()));
            d.cerrado |= d.enfocado && !enfocado || pide_cerrar;
            d.enfocado |= enfocado;
            if d.cerrado {
                #[cfg(windows)]
                cerrojo(&marco).esconder();
            }
            if d.cerrado || !d.tocadas.is_empty() {
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
        });
    }
}

impl Ventana {
    fn menu_ahora(&self, v: &Vista, t: &Textos) -> Foto {
        let mezcla = self.fuente.mezcla();
        let momento = Momento::de(v, mezcla.modo(), self.saliendo.is_some());
        let filas = filas(v, momento, mezcla.modo(), self.captura, self.version_nueva(), t);
        (cabecera(v, momento, mezcla.senal(), t), sin_volumen(v), cancion(v).cloned(), filas)
    }

    /// Un cuadro completo aunque la ventana no se vea: sin él, la del menú ni
    /// nace ni se va.
    fn pedir_cuadro(ctx: &egui::Context) {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
    }

    pub(super) fn abrir_menu(&mut self, ctx: &egui::Context, lugar: Lugar) {
        self.cerrar_menu(ctx);
        if self.saliendo.is_none() {
            // Crece con la ventana.
            self.poner_menu(Lugar { escala: lugar.escala * ctx.zoom_factor(), ..lugar });
            Ventana::pedir_cuadro(ctx);
        }
    }

    fn poner_menu(&mut self, lugar: Lugar) {
        // Mientras esté abierto, el celular cuenta qué suena.
        self.fuente.mezcla().mirar_manejada(manejada::Lugar::Menu, true);
        let contado = self.menu_ahora(&self.fuente.vista(), self.ajustes.idioma.textos());
        let (cabecera, musica, cancion, filas) = contado.clone();
        let animado = plataforma::animaciones();
        let mezcla = self.fuente.mezcla().clone();
        self.menus += 1;
        let titulo = format!("RustWaves {}", self.menus);
        self.menu = Some(Menu {
            // Cada vez otra ventana: la anterior puede no haberse ido aún.
            id: ViewportId::from_hash_of(&titulo),
            lugar,
            nacio: Lleva::de(filas.len(), musica.is_some(), cancion.as_deref()),
            #[cfg(windows)]
            marco: Arc::new(Mutex::new(crate::bandeja::Marco::nuevo(&titulo))),
            titulo,
            contado,
            movido: None,
            dentro: Arc::new(Mutex::new(Dentro {
                cabecera,
                musica,
                cancion,
                en_menu: EnMenu { mezcla, anima: animado, cruce: Default::default(), baile: Default::default() },
                filas,
                animado,
                marcada: None,
                tocadas: Vec::new(),
                cerrado: false,
                enfocado: false,
                desde: None,
            })),
        });
    }

    /// Con el menú abierto. Es para revisar el dibujo.
    pub fn con_el_menu(mut self, lugar: Lugar) -> Ventana {
        self.poner_menu(lugar);
        self
    }

    /// Como si se tocara esa fila.
    #[cfg(test)]
    pub(super) fn elegir_en_el_menu(&mut self, texto: &str) {
        let mut d = cerrojo(&self.menu.as_ref().expect("sin menú").dentro);
        let i = d.filas.iter().position(|f| f.texto == texto).expect("sin esa fila");
        d.elegir(i);
    }

    pub(super) fn cerrar_menu(&mut self, ctx: &egui::Context) {
        if let Some(menu) = self.menu.take() {
            menu.cerrar();
            self.fuente.mezcla().mirar_manejada(manejada::Lugar::Menu, false);
            Ventana::pedir_cuadro(ctx);
        }
    }

    pub(super) fn mostrar_menu(&self, ctx: &egui::Context) {
        if let Some(menu) = &self.menu {
            menu.mostrar(ctx);
        }
    }

    /// Hace lo elegido en el menú. `true` si se pidió cerrar el programa.
    pub(super) fn atender_menu(&mut self, ctx: &egui::Context) -> bool {
        let Some(menu) = &mut self.menu else { return false };
        let (tocadas, cerrado) = {
            let mut d = cerrojo(&menu.dentro);
            (std::mem::take(&mut d.tocadas), d.cerrado)
        };
        if tocadas.iter().any(|q| matches!(q, Elegido::Fila(Que::Callar | Que::Oir))) {
            menu.movido = Some(Instant::now());
        }
        if cerrado {
            self.cerrar_menu(ctx);
        }
        let mut salir = false;
        for tocado in tocadas {
            let que = match tocado {
                Elegido::Fila(que) => que,
                Elegido::Musica(toque) => {
                    self.fuente.ordenar(Orden::Tocar(toque));
                    continue;
                }
            };
            match que {
                Que::Callar => {
                    let callado = self.fuente.mezcla().modo() == Modo::Silenciado;
                    self.fuente.ordenar(Orden::Modo(if callado { Modo::Vivo } else { Modo::Silenciado }));
                }
                Que::Oir => self.fuente.ordenar(Orden::Parlante(!self.fuente.vista().parlante)),
                Que::Parar => self.fuente.ordenar(Orden::PararMusica),
                Que::Cerrar => salir = true,
                Que::Abrir => self.volver(ctx),
                Que::Enviar => {
                    self.volver(ctx);
                    self.abrir_enviar();
                }
                Que::Actualizar => {
                    self.volver(ctx);
                    if self.pila.arriba() != Some(Pagina::Acerca) {
                        self.abrir_pagina(Pagina::Acerca);
                    }
                }
                Que::Ajustes => {
                    self.volver(ctx);
                    if self.pila.parte() != Some(Parte::Ajustes) {
                        self.tocar_parte(Parte::Ajustes);
                    }
                }
            }
        }
        salir
    }

    /// Pone al día el icono y el menú abierto con lo que cambió.
    pub(super) fn contar(&mut self, ctx: &egui::Context) {
        if self.reloj.is_none() && self.menu.is_none() {
            return;
        }
        let (vista, t) = (self.fuente.vista(), self.ajustes.idioma.textos());
        let foto = self.menu_ahora(&vista, t);
        let baila = self.menu.is_some() && self.menu_con_ondas(&vista);
        self.fuente.mezcla().mirar_ondas(manejada::Lugar::Menu, baila);
        // Un final se dice una vez: o el cartelito, o el aviso.
        let en_cartel = vista.envio.envio.as_ref().is_some_and(|e| self.lo_dice_el_cartel(e));
        if let Some(reloj) = &mut self.reloj {
            reloj.contar(foto.0.estado, foto.0.linea);
            match self.avisado_bateria.toca(&vista, t, Instant::now()) {
                Toca::Nada => {}
                Toca::Avisar(titulo, que) => {
                    reloj.avisar(&titulo, que);
                    // Por si detrás va el otro.
                    ctx.request_repaint();
                }
                Toca::Esperar(falta) => ctx.request_repaint_after(falta),
            }
            let delante = !self.escondida
                && ctx.input(|i| i.viewport().minimized != Some(true) && i.viewport().focused != Some(false));
            self.pregunta.avisar(&**reloj, &vista, self.ajustes.idioma, delante || en_cartel);
        }
        let Some(menu) = &mut self.menu else { return };
        // Un interruptor recién movido espera a que el motor lo confirme; si no
        // lo hace, vuelve a como está de verdad.
        let falta = menu.movido.map(|m| CONFIRMAR.saturating_sub(m.elapsed()));
        if menu.contado == foto && falta != Some(Duration::ZERO) {
            if let Some(falta) = falta {
                ctx.request_repaint_after(falta);
            }
            return;
        }
        let mut d = cerrojo(&menu.dentro);
        (d.cabecera, d.musica, d.cancion, d.filas) = foto.clone();
        // La fila marcada puede ya no estar.
        d.marcada = d.marcada.filter(|i| *i < foto.3.len());
        (menu.contado, menu.movido) = (foto, None);
        ctx.request_repaint_of(menu.id);
    }
}

#[cfg(test)]
mod pruebas;
