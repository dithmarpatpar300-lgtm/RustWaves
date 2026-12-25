//! «Cómo configurarlo»: a la izquierda, por dónde pasa el sonido y qué falta;
//! a la derecha, los pasos según lo que se quiera hacer.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::estado::Mic;

use super::guia::{Estado, abrir_web, acerca, numero};
use super::piezas::{self, BUENA, Icono, MEDIA, SUAVE, TEXTO, Tono, VOZ, con_alfa, letra, negrita, texto};
use super::textos::Textos;
use super::Ventana;
use crate::motor::{Conexion, Orden, Vista};
use crate::{CABLE_SALIDA, captura, plataforma};

const CABLE_WEB: &str = "https://vb-audio.com/Cable/";
const SONIDO: Color32 = super::parlante::SONIDO;

/// Lo que se quiere hacer con RustWaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tema {
    Microfono,
    Parlante,
    Dos,
}

impl Tema {
    /// Sin elegir, el de lo que está encendido.
    fn de(v: &Vista) -> Tema {
        match (v.parlante, v.mic == Mic::Encendido) {
            (true, true) => Tema::Dos,
            (true, false) => Tema::Parlante,
            _ => Tema::Microfono,
        }
    }
}

/// Lo que se sabe de cada eslabón.
struct Ahora {
    conectado: bool,
    cable: bool,
    /// La voz del celular está llegando al cable.
    habla: bool,
    nombre: String,
}

/// Un eslabón de la cadena, o la línea entre dos.
enum Pieza<'a> {
    Nodo(Icono, &'a str, String, Estado),
    Tramo(Linea, bool),
}

#[derive(Clone, Copy)]
enum Linea {
    Nada,
    Voz,
    Sonido,
    Doble,
}

/// Lo que va a la derecha de un paso.
enum Extra {
    Nada,
    SitioCable,
    /// Lo que hay que elegir en la otra aplicación, dibujado como su selector.
    Selector(&'static str),
    Copiar,
    Nivel,
}

struct Paso<'a> {
    titulo: &'a str,
    detalle: String,
    estado: Estado,
    extra: Extra,
}

fn nuevo_paso<'a>(que: (&'a str, &str), estado: Estado, extra: Extra) -> Paso<'a> {
    Paso { titulo: que.0, detalle: que.1.to_string(), estado, extra }
}

const fn si(esta: bool, si_no: Estado) -> Estado {
    if esta { Estado::Hecho } else { si_no }
}

fn cadena<'a>(tema: Tema, a: &Ahora, t: &'a Textos) -> Vec<Pieza<'a>> {
    use Pieza::{Nodo, Tramo};
    let g = t.guia;
    let celular = |estado| {
        let detalle = if a.conectado { a.nombre.clone() } else { t.sin_conectar.to_string() };
        Nodo(Icono::Celular, g.tu_celular, detalle, estado)
    };
    let conectado = si(a.conectado, Estado::Pendiente);
    let cable = si(a.cable, Estado::Falta);
    match tema {
        Tema::Microfono => vec![
            celular(conectado),
            Tramo(if a.cable { Linea::Voz } else { Linea::Nada }, true),
            Nodo(Icono::Pantalla, g.tu_pc, g.abierta.to_string(), Estado::Hecho),
            Tramo(if a.cable { Linea::Voz } else { Linea::Nada }, false),
            Nodo(Icono::Enchufe, g.nodo_cable, if a.cable { g.instalado } else { g.falta }.to_string(), cable),
            Tramo(if a.habla { Linea::Voz } else { Linea::Nada }, false),
            Nodo(Icono::Mensaje, g.tu_app, g.apps.to_string(), Estado::Pendiente),
        ],
        Tema::Parlante => vec![
            Nodo(Icono::Pantalla, g.tu_pc, g.suena_aqui.to_string(), Estado::Hecho),
            Tramo(Linea::Sonido, true),
            celular(conectado),
            Tramo(Linea::Sonido, false),
            Nodo(Icono::Audifonos, g.oidos.0, g.oidos.1.to_string(), Estado::Pendiente),
        ],
        Tema::Dos => vec![
            Nodo(Icono::Mensaje, g.tu_app, g.apps.to_string(), Estado::Pendiente),
            Tramo(Linea::Doble, false),
            Nodo(Icono::Pantalla, g.tu_pc, if a.cable { g.con_cable } else { g.sin_cable }.to_string(), cable),
            Tramo(Linea::Doble, true),
            celular(conectado),
            Tramo(Linea::Sonido, false),
            Nodo(Icono::Audifonos, g.cascos.0, g.cascos.1.to_string(), Estado::Pendiente),
        ],
    }
}

fn pasos<'a>(tema: Tema, a: &Ahora, v: &Vista, t: &'a Textos) -> [Paso<'a>; 4] {
    let g = t.guia;
    let cable = || match a.cable {
        true => nuevo_paso(g.cable_puesto, Estado::Hecho, Extra::Nada),
        // Solo VB-CABLE tiene un sitio de donde bajarlo.
        false => nuevo_paso(g.cable_falta, Estado::Falta, if cfg!(windows) { Extra::SitioCable } else { Extra::Nada }),
    };
    let celular = || {
        let detalle =
            if a.conectado { format!("{} {}.", g.conectado_a, a.nombre) } else { g.abre_celular.to_string() };
        Paso { titulo: g.tu_celular, detalle, estado: si(a.conectado, Estado::Pendiente), extra: Extra::Nada }
    };
    match tema {
        Tema::Parlante => [
            nuevo_paso(g.nada_que_instalar, Estado::Hecho, Extra::Nada),
            celular(),
            nuevo_paso(g.elige_todo, si(v.parlante && v.oido, Estado::Pendiente), Extra::Nada),
            nuevo_paso(g.volumen, Estado::Pendiente, Extra::Nada),
        ],
        Tema::Dos => [
            cable(),
            celular(),
            nuevo_paso(g.en_tu_app, Estado::Pendiente, Extra::Selector(g.entrada)),
            nuevo_paso(g.audifonos, Estado::Pendiente, Extra::Nada),
        ],
        Tema::Microfono => {
            let elegir = if a.habla && plataforma::COPIA { Extra::Copiar } else { Extra::Selector(g.microfono_de_app) };
            let probar = if a.habla { g.llegando } else { g.habla_al_celular };
            [
                cable(),
                celular(),
                nuevo_paso((g.elige_cable, g.en_ajustes_de_voz), Estado::Pendiente, elegir),
                nuevo_paso((g.prueba, probar), si(a.habla, Estado::Pendiente), Extra::Nivel),
            ]
        }
    }
}

fn dibujar_cadena(ui: &Ui, caja: Rect, piezas_de_cadena: &[Pieza], por_wifi: &str) {
    const NODO: f32 = 58.0;
    const TRAMO: f32 = 34.0;
    let alto: f32 = piezas_de_cadena.iter().map(|p| if matches!(p, Pieza::Nodo(..)) { NODO } else { TRAMO }).sum();
    let x = caja.center().x;
    let mut y = (caja.center().y - alto / 2.0).round();
    for pieza in piezas_de_cadena {
        match pieza {
            Pieza::Nodo(icono, nombre, detalle, estado) => {
                let nodo = Rect::from_min_size(pos2(x - 88.0, y), vec2(176.0, NODO));
                let (borde, color) = match estado {
                    Estado::Hecho => (con_alfa(BUENA, 0.45), BUENA),
                    Estado::Falta => (con_alfa(MEDIA, 0.55), MEDIA),
                    Estado::Pendiente => (Color32::from_rgb(0x26, 0x26, 0x26), Color32::from_rgb(0x8a, 0x8a, 0x8a)),
                };
                let fondo = Color32::from_rgb(0x0e, 0x0e, 0x0e);
                ui.painter().rect(nodo, CornerRadius::same(14), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
                piezas::icono(ui, *icono, pos2(nodo.min.x + 23.0, nodo.center().y), 22.0, color);
                let izq = nodo.min.x + 44.0;
                texto(ui, pos2(izq, nodo.center().y - 9.0), Align2::LEFT_CENTER, nombre, negrita(13.0), TEXTO);
                // Un nombre largo de celular no puede salirse del eslabón.
                let galera = ui.painter().layout(detalle.clone(), letra(11.5), SUAVE, f32::INFINITY);
                let recorte = Rect::from_min_max(pos2(izq, nodo.min.y), pos2(nodo.max.x - 8.0, nodo.max.y));
                let en = pos2(izq, nodo.center().y + 9.0 - galera.size().y / 2.0);
                ui.painter().with_clip_rect(recorte).galley(en, galera, SUAVE);
                y += NODO;
            }
            Pieza::Tramo(linea, con_rotulo) => {
                let trazar = |dx: f32, color: Color32| {
                    ui.painter().vline(x + dx, y..=y + TRAMO, Stroke::new(2.0, color));
                };
                match linea {
                    Linea::Nada => trazar(0.0, Color32::from_rgb(0x2a, 0x2a, 0x2a)),
                    Linea::Voz => trazar(0.0, VOZ),
                    Linea::Sonido => trazar(0.0, SONIDO),
                    Linea::Doble => {
                        trazar(-5.0, SONIDO);
                        trazar(5.0, VOZ);
                    }
                }
                if *con_rotulo {
                    let en = pos2(x + 20.0, y + TRAMO / 2.0);
                    texto(ui, en, Align2::LEFT_CENTER, por_wifi, letra(11.0), SUAVE);
                }
                y += TRAMO;
            }
        }
    }
}

impl Ventana {
    /// Cómo está configurado y qué falta. Se abre con «?», al emparejar y si
    /// falta el cable.
    pub(super) fn configurar(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let izq = Rect::from_min_size(cuerpo.min, vec2(232.0, cuerpo.height()));
        let der = Rect::from_min_max(pos2(izq.max.x + 8.0, cuerpo.min.y), cuerpo.max);
        let borde = Stroke::new(1.0, piezas::FILO);
        ui.painter().rect(izq, CornerRadius::same(8), Color32::BLACK, borde, StrokeKind::Inside);
        piezas::tarjeta(ui, der);

        let conectado = v.conexion == Conexion::Conectado;
        let ahora = Ahora {
            conectado,
            cable: v.cable,
            habla: conectado && v.cable && v.mic == Mic::Encendido,
            nombre: super::lado::nombre(v, t).to_string(),
        };
        let tema = self.tema.unwrap_or_else(|| Tema::de(v));
        if self.acerca {
            let nueva = self.version_nueva().is_some();
            if acerca(ui, izq, t, self.busqueda.is_some().then_some(nueva)) {
                (self.ayuda, self.acerca, self.tema) = (false, false, None);
                self.ir_a_actualizaciones();
            }
        } else {
            dibujar_cadena(ui, izq, &cadena(tema, &ahora, t), t.guia.por_wifi);
        }

        let (x, ancho) = (der.min.x + 20.0, der.width() - 40.0);
        let medio = der.min.y + 30.0;
        texto(ui, pos2(x, medio), Align2::LEFT_CENTER, t.guia.titulo, negrita(18.0), TEXTO);
        self.elegir_tema(ui, pos2(x + ancho, medio), tema, t);

        let mut y = der.min.y + 56.0;
        for (i, paso) in pasos(tema, &ahora, v, t).into_iter().enumerate() {
            if i > 0 {
                piezas::raya(ui, x..=x + ancho, y);
            }
            self.paso_de_guia(ui, Rect::from_min_size(pos2(x, y), vec2(ancho, 76.0)), i + 1, paso, t);
            y += 76.0;
        }

        let pie = der.max.y - 28.0;
        if piezas::enlace(ui, "acerca", pos2(x, pie), Align2::LEFT_CENTER, t.guia.acerca) {
            self.acerca = !self.acerca;
        }
        let zona = Rect::from_min_size(pos2(x + ancho - 118.0, pie - 17.0), vec2(118.0, 34.0));
        if piezas::boton(ui, "entendido", zona, t.entendido, Tono::Claro) {
            (self.ayuda, self.acerca, self.tema) = (false, false, None);
            if v.recien {
                self.fuente.ordenar(Orden::Entendido);
            }
        }
    }

    fn elegir_tema(&mut self, ui: &Ui, derecha: eframe::egui::Pos2, tema: Tema, t: &Textos) {
        // Donde no se sabe capturar el sonido, solo hay micrófono.
        if captura::CAPTURAR.is_none() {
            return;
        }
        let temas = [(Tema::Microfono, t.microfono), (Tema::Parlante, t.parlante), (Tema::Dos, t.guia.los_dos)];
        let opciones: Vec<piezas::Opcion> =
            temas.iter().map(|&(_, texto)| piezas::Opcion { texto, icono: None }).collect();
        let zona = Rect::from_min_size(derecha - vec2(246.0, 15.0), vec2(246.0, 30.0));
        let elegido = temas.iter().position(|x| x.0 == tema);
        if let Some(n) = piezas::selector(ui, "tema", zona, &opciones, elegido, true) {
            self.tema = Some(temas[n].0);
        }
    }

    fn paso_de_guia(&mut self, ui: &mut Ui, fila: Rect, n: usize, paso: Paso, t: &Textos) {
        numero(ui, pos2(fila.min.x + 13.0, fila.center().y), n, paso.estado);
        let hueco = match paso.extra {
            Extra::Nada => 0.0,
            Extra::Selector(_) => 156.0,
            Extra::SitioCable => 140.0,
            Extra::Copiar => 124.0,
            Extra::Nivel => 96.0,
        };
        let izq = fila.min.x + 38.0;
        let ancho = fila.max.x - izq - if hueco > 0.0 { hueco + 12.0 } else { 0.0 };
        let color = if paso.estado == Estado::Falta { MEDIA } else { SUAVE };
        let titulo = ui.painter().layout(paso.titulo.to_string(), negrita(13.5), TEXTO, ancho);
        let detalle = ui.painter().layout(paso.detalle, letra(12.0), color, ancho);
        let arriba = fila.center().y - (titulo.size().y + 2.0 + detalle.size().y) / 2.0;
        let bajo = arriba + titulo.size().y + 2.0;
        ui.painter().galley(pos2(izq, arriba), titulo, TEXTO);
        ui.painter().galley(pos2(izq, bajo), detalle, color);

        let caja = Rect::from_min_size(pos2(fila.max.x - hueco, fila.center().y - 16.0), vec2(hueco, 32.0));
        match paso.extra {
            Extra::Nada => {}
            Extra::SitioCable => {
                if piezas::boton(ui, "cable-web", caja, t.guia.sitio_cable, Tono::Normal) {
                    abrir_web(CABLE_WEB);
                }
            }
            Extra::Selector(rotulo) => {
                let caja = caja.expand2(vec2(0.0, 4.0));
                let borde = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
                let fondo = Color32::from_rgb(0x14, 0x14, 0x14);
                ui.painter().rect(caja, CornerRadius::same(8), fondo, borde, StrokeKind::Inside);
                let x = caja.min.x + 10.0;
                texto(ui, pos2(x, caja.min.y + 12.0), Align2::LEFT_CENTER, rotulo, letra(11.0), SUAVE);
                texto(ui, pos2(x, caja.min.y + 28.0), Align2::LEFT_CENTER, CABLE_SALIDA, negrita(12.0), TEXTO);
                let punta = pos2(caja.max.x - 14.0, caja.min.y + 28.0);
                let flecha = [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].map(|d| punta + d);
                ui.painter().add(Shape::line(flecha.to_vec(), Stroke::new(1.5, TEXTO)));
            }
            Extra::Copiar => {
                let copiado = self.copiado.is_some_and(|c| c.elapsed() < Duration::from_millis(1500));
                let que = if copiado { t.guia.nombre_copiado } else { t.guia.nombre_copiar };
                // «Copiado» solo si de verdad llegó al portapapeles.
                if piezas::boton(ui, "copiar-nombre", caja, que, Tono::Normal) && plataforma::copiar(CABLE_SALIDA) {
                    self.copiado = Some(Instant::now());
                    ui.ctx().request_repaint_after(Duration::from_millis(1600));
                }
            }
            Extra::Nivel => {
                let via = Rect::from_center_size(caja.center(), vec2(96.0, 6.0));
                ui.painter().rect_filled(via, CornerRadius::same(3), Color32::from_rgb(0x14, 0x14, 0x14));
                let parte = if paso.estado == Estado::Hecho { self.voz.fuerza.clamp(0.0, 1.0) } else { 0.0 };
                let llena = Rect::from_min_size(via.min, vec2(96.0 * parte, 6.0));
                ui.painter().rect_filled(llena, CornerRadius::same(3), VOZ);
            }
        }
    }
}
