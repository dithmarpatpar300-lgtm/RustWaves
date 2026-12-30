//! El número al emparejar: quién leyó el código, las cuatro casillas y qué hacer si
//! no fue la persona.
//!
//! Lo escrito vive solo aquí y en la orden que lo lleva: ni en la `Vista`, ni en el
//! disco, ni en ningún registro. Por eso nada de este archivo lleva `Debug`.

use std::time::{Duration, Instant};

use eframe::egui::{Align, Align2, Color32, Context, CornerRadius, Event, FontId, Key, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::sesion::{INTENTOS, NoEntro, PLAZO_NUMERO, Quiere};

use super::Ventana;
use super::guia::tiempo;
use super::pregunta::ESPERA;
use super::piezas::{self, Icono, MEDIA, SUAVE, TEXTO, Tono, VOZ, ancho_de, fuerte, letra, negrita, texto};
use super::sitios::{Pagina, Pila};
use super::textos::Textos;
use crate::motor::{Orden, Vista, cifras};
use crate::plataforma::animaciones;

/// Lo que tarda en pasar del código a las casillas, en segundos.
const PASA: f32 = 0.2;
const CASILLA: [f32; 2] = [64.0, 80.0];
const ENTRE: f32 = 12.0;
const CUANTAS: usize = 4;

/// Lo que la página recuerda de la pregunta que se ve.
#[derive(Default)]
pub(super) struct Numero {
    /// Cuál es, y cuándo vence: al cambiar de red se cuentan otra vez desde uno.
    cual: Option<(u32, Instant)>,
    /// Las cifras puestas. Con las cuatro ya se mandó, y no se admiten más.
    puestas: Vec<u8>,
    quedan: u8,
    /// El último no era, y aún no se empezó otro.
    mal: bool,
    /// Cuándo llegó.
    desde: f64,
    /// Lo que se teclee va a las casillas.
    pub(super) escribe: bool,
    /// Las páginas de «Conectar por cable», si se venía de ahí.
    del_cable: Option<Pila>,
    /// Ya se vino a decir que ese celular tiene una app anterior.
    dicho: bool,
}

impl Ventana {
    /// Cuando alguien lee el código se va a su página, una sola vez: desde ahí se puede
    /// ir a «Ajustes» y volver.
    pub(super) fn seguir_pregunta(&mut self, ctx: &Context, v: &Vista) {
        let Some(q) = &v.pregunta else {
            // Acertó: se vuelve a «Conectar por cable», que ya enseña «Conectado».
            if let Some(cable) = self.numero.del_cable.take().filter(|_| v.recien) {
                self.pila = cable;
            }
            // Con una app anterior no hay pregunta, pero alguien leyó el código igual.
            let dicho = v.no_entro == Some(NoEntro::Anterior);
            if dicho && !self.numero.dicho {
                self.a_emparejar();
            }
            self.numero = Numero { dicho, ..Numero::default() };
            return;
        };
        let cual = Some((q.n, q.vence));
        if self.numero.cual != cual {
            let del_cable = (self.pila.arriba() == Some(Pagina::Cable)).then(|| std::mem::take(&mut self.pila));
            self.a_emparejar();
            // Ningún botón se queda con el teclado: Intro y Espacio no contestan.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            let desde = ctx.input(|i| i.time);
            self.numero = Numero { cual, quedan: q.quedan, desde, del_cable, ..Numero::default() };
        } else if self.numero.quedan != q.quedan {
            (self.numero.quedan, self.numero.mal) = (q.quedan, true);
            self.numero.puestas.clear();
        }
    }

    /// La página salió sola hace nada: un Escape o un toque de ese momento iba para la de
    /// antes, y no dice que no. Las cifras sí se toman.
    fn recien_llegado(&self, ctx: &Context) -> bool {
        ctx.input(|i| i.time) - self.numero.desde < ESPERA
    }

    /// Lo que se teclea con las casillas a la vista.
    pub(super) fn teclear_numero(&mut self, ctx: &Context, q: &Quiere) {
        let quieto = self.recien_llegado(ctx);
        for evento in ctx.input(|i| i.events.clone()) {
            // La que se dejó apretada al salir de otra página no cuenta.
            if let Event::Key { key: Key::Escape, pressed: true, repeat: false, .. } = evento
                && !quieto
            {
                return self.fuente.ordenar(Orden::NoEsMio(q.n));
            }
            let puestas = &mut self.numero.puestas;
            if puestas.len() == CUANTAS {
                continue;
            }
            match evento {
                Event::Text(que) => {
                    let hay = puestas.len();
                    puestas.extend(que.bytes().filter(u8::is_ascii_digit).take(CUANTAS - hay));
                    self.numero.mal &= puestas.len() == hay;
                }
                Event::Paste(que) => {
                    if let Some(cifras) = cifras(&que) {
                        (*puestas, self.numero.mal) = (cifras.to_vec(), false);
                    }
                }
                Event::Key { key: Key::Backspace, pressed: true, .. } => {
                    puestas.pop();
                    self.numero.mal = false;
                }
                _ => {}
            }
            if let Ok(cifras) = <[u8; CUANTAS]>::try_from(self.numero.puestas.as_slice()) {
                self.fuente.ordenar(Orden::Numero(q.n, cifras));
            }
        }
    }

    /// La página, sobre las dos tarjetas de «Empareja tu celular».
    pub(super) fn pedir_numero(&mut self, ui: &mut Ui, izq: Rect, der: Rect, t: &Textos, q: &Quiere) {
        let lleva = (ui.input(|i| i.time) - self.numero.desde) as f32;
        if lleva < PASA && animaciones() {
            ui.multiply_opacity(lleva / PASA);
            ui.ctx().request_repaint();
        }
        let n = &t.guia.numero;
        let queda = q.vence.saturating_duration_since(Instant::now());
        if !queda.is_zero() {
            // El reloj avanza de segundo en segundo, y nada más se mueve.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        quien(ui, izq, t, q, queda);

        let (x, ancho) = (der.min.x + 26.0, der.width() - 52.0);
        let en = |y: f32| pos2(x, der.min.y + y);
        texto(ui, en(32.0), Align2::LEFT_CENTER, n.escribe.0, negrita(20.0), TEXTO);
        texto(ui, en(54.0), Align2::LEFT_CENTER, n.escribe.1, letra(13.0), SUAVE);
        // El cursor va con el reloj: así no pide cuadros de más. Al llegar quedan 59, y ya
        // se ve.
        let late = !queda.as_secs().is_multiple_of(2) || !animaciones();
        self.casillas(ui, Rect::from_min_size(en(80.0), CASILLA.into()), late);
        if self.numero.mal {
            let malo = n.malos[usize::from(q.quedan + 1 < INTENTOS)];
            texto(ui, en(180.0), Align2::LEFT_CENTER, malo, letra(13.0), MEDIA);
        }

        piezas::raya(ui, x..=x + ancho, der.min.y + 208.0);
        let alto = piezas::lineas(ui, en(226.0), ancho, n.sin_ver.0, (negrita(14.0), 20.0), TEXTO, Align::Min);
        piezas::lineas(ui, en(228.0 + alto), ancho, n.sin_ver.1, (letra(13.0), 19.0), SUAVE, Align::Min);
        // Con otra letra puede no caber en lo de la maqueta.
        let largo = (ancho_de(ui, n.no_es_mio, letra(14.0)) + 24.0).max(148.0);
        let zona = Rect::from_min_size(en(391.0), vec2(largo, 34.0));
        if piezas::boton(ui, "no-es-mio", zona, n.no_es_mio, Tono::Normal) && !self.recien_llegado(ui.ctx()) {
            self.fuente.ordenar(Orden::NoEsMio(q.n));
        }
    }

    fn casillas(&self, ui: &Ui, primera: Rect, late: bool) {
        let suya = &self.numero;
        // Más grande que cualquier otra letra de la ventana: se lee de lejos.
        let fuente = FontId::new(34.0, fuerte(14.0).family);
        for i in 0..CUANTAS {
            let caja = primera.translate(vec2((CASILLA[0] + ENTRE) * i as f32, 0.0));
            let aqui = i == suya.puestas.len();
            let borde = match (suya.mal, aqui) {
                (true, _) => Stroke::new(1.0, MEDIA),
                (_, true) => Stroke::new(2.0, Color32::from_gray(0xf2)),
                _ => Stroke::new(1.0, Color32::from_gray(0x4a)),
            };
            ui.painter().rect(caja, CornerRadius::same(10), Color32::from_gray(0x1a), borde, StrokeKind::Inside);
            if let Some(&cifra) = suya.puestas.get(i) {
                let que = char::from(cifra).to_string();
                texto(ui, caja.center(), Align2::CENTER_CENTER, &que, fuente.clone(), TEXTO);
            } else if aqui && late {
                let cursor = Rect::from_center_size(caja.center(), vec2(2.0, 32.0));
                ui.painter().rect_filled(cursor, CornerRadius::ZERO, TEXTO);
            }
        }
    }
}

/// A la izquierda, en el sitio del código: quién dice ser y lo que queda.
fn quien(ui: &Ui, izq: Rect, t: &Textos, q: &Quiere, queda: Duration) {
    let n = &t.guia.numero;
    let en = |y: f32| pos2(izq.center().x, izq.min.y + y);
    let marco = Rect::from_center_size(en(128.0), vec2(80.0, 80.0));
    ui.painter().rect_filled(marco, CornerRadius::same(20), Color32::from_rgb(0x4a, 0x22, 0x14));
    piezas::icono(ui, Icono::Celular, marco.center(), 34.0, VOZ);
    let nombre = if q.nombre.trim().is_empty() { "Android" } else { &q.nombre };
    let galera = piezas::recortado(ui, nombre, negrita(17.0), TEXTO, izq.width() - 48.0);
    ui.painter().galley(en(200.0) - galera.size() / 2.0, galera, TEXTO);
    texto(ui, en(225.0), Align2::CENTER_CENTER, n.quiere, letra(13.0), SUAVE);
    let s = queda.as_secs();
    let linea = format!("{}{}:{:02}{}", n.quedan.0, s / 60, s % 60, n.quedan.1);
    tiempo(ui, en(294.0), queda.as_secs_f32() / PLAZO_NUMERO.as_secs_f32(), &linea);
}
