//! «Celular → PC», el otro sentido de la pestaña «Parlante»: lo que suena en el
//! celular, sonando en esta PC.

use std::time::{Duration, Instant};

use eframe::egui::{
    Align2, Area, Color32, CornerRadius, Id, Key, Order, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    pos2, vec2,
};
use enlace::estado::CAP_MUSICA_A_PC;

use super::parlante::titular;
use super::piezas::{self, Icono, SUAVE, TEXTO, fuerte, letra, recortado, texto, velo};
use super::textos::Textos;
use super::{Momento, Ventana};
use crate::motor::{Conexion, Llegada, Orden, Vista};

/// La píldora de la salida y su lista: el ancho, el alto de cada fila y cuántas
/// se ven enteras.
const SALIDA: &str = "salida-celular";
const LISTA: f32 = 300.0;
const FILA: f32 = 36.0;
const A_LA_VISTA: usize = 5;
/// Tras volver a conectar, lo que se espera a que el celular siga enviando.
pub(super) const VUELTA: Duration = Duration::from_secs(5);
/// Lo que la barra enseña el volumen pedido sin que el motor lo haya puesto.
pub(super) const PEDIDO: Duration = Duration::from_secs(1);

/// El volumen que enseña una barra. Mientras el motor lo pone, manda lo pedido:
/// no salta ni se repite. Con un plazo: el celular pudo cambiarlo justo después y
/// eso no se vería.
pub(super) fn mientras_se_pone(ui: &Ui, pedido: &mut Option<(u8, Instant)>, puesto: u8) -> u8 {
    *pedido = pedido.filter(|(n, t)| *n != puesto && t.elapsed() < PEDIDO);
    if let Some((_, cuando)) = pedido {
        ui.ctx().request_repaint_after(PEDIDO.saturating_sub(cuando.elapsed()));
    }
    pedido.map_or(puesto, |(n, _)| n)
}

/// Si la música del celular está llegando ahora mismo.
pub(super) fn llega(v: &Vista) -> bool {
    v.conexion == Conexion::Conectado && v.llega()
}

/// Si además hay dónde tocarla.
pub(super) fn suena(v: &Vista) -> bool {
    llega(v) && !v.sin_salida_musica
}

/// El título y la explicación según lo que llegue.
fn dicho(t: &Textos, v: &Vista, momento: Momento) -> (&'static str, String) {
    if v.conexion != Conexion::Conectado {
        return (t.t_envia, momento.titulo(t).into());
    }
    if v.llega() && v.sin_salida_musica {
        return (t.t_sin_donde, t.pista_sin_salida.into());
    }
    match &v.llegada {
        Llegada::Suena if v.fuente_musica.is_empty() => (t.t_llega, t.todo_del_celular.into()),
        Llegada::Suena => (t.t_llega, format!("{}.", v.fuente_musica)),
        Llegada::Negada(app) if app.is_empty() => (t.t_llega, t.una_no_deja.into()),
        Llegada::Negada(app) => (t.t_llega, format!("{app}{}", t.app_no_deja)),
        Llegada::Cortado => (t.t_cortado, t.pista_cortado.into()),
        Llegada::Espera => {
            // Hasta que diga qué versión es, no se la da por vieja.
            let sabe = v.equipo.is_none_or(|e| e.is_some_and(|e| e.capacidades & CAP_MUSICA_A_PC != 0));
            (t.t_envia, if sabe { t.pista_envia } else { t.pista_par_vieja }.into())
        }
    }
}

/// El fondo de un botón redondo de la escena. Devuelve si lo tocaron.
fn pildora(ui: &Ui, id: &str, rect: Rect) -> bool {
    let (tocada, encima) = piezas::zona(ui, id, rect);
    let fondo = if encima { Color32::from_rgb(0x3b, 0x3b, 0x3b) } else { Color32::from_rgb(0x22, 0x22, 0x22) };
    ui.painter().rect_filled(rect, CornerRadius::same(20), fondo);
    piezas::aro(ui, id, rect, 20);
    tocada
}

impl Ventana {
    /// Qué sentido se mira. Donde no se captura el sonido de la PC, solo hay uno.
    pub(super) fn mira_al_celular(&self) -> bool {
        self.del_celular || !self.captura
    }

    /// Lo que empieza a sonar se pone a la vista, una sola vez: quien vuelva al
    /// otro sentido se queda en él.
    pub(super) fn seguir_sentido(&mut self, v: &Vista) {
        let (llegaba, mandaba) = self.encendidos;
        if v.parlante && !mandaba {
            self.del_celular = false;
        }
        // Un tropiezo de la red no es apagarlo. Al perder la señal se suelta la
        // captura, pero el parlante sigue pedido.
        let manda = v.parlante || mandaba && self.fuente.mezcla().parlante();
        // El celular que vuelve a conectar sigue enviando solo, y enseguida.
        let seguia = llegaba.is_some()
            && llegaba == v.huella
            && self.reconectado.is_none_or(|cuando| cuando.elapsed() < VUELTA);
        if v.llega() && !seguia {
            self.del_celular = true;
        }
        let vuelve = seguia && v.conexion == Conexion::Conectado && v.llegada == Llegada::Espera;
        let perdido = seguia && matches!(v.conexion, Conexion::Perdida | Conexion::Mudada | Conexion::Esperando);
        self.reconectado = vuelve.then(|| self.reconectado.unwrap_or_else(Instant::now));
        self.encendidos = (v.huella.filter(|_| v.llega() || vuelve || perdido), manda);
    }

    pub(super) fn escena_del_celular(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let suena = suena(v);
        self.seguir_ondas(ui, suena, self.quien_corto(v, momento, true), true, &[]);
        self.fondo_de_escena(ui, rect);
        self.elegir_sentido(ui, rect, t);
        let (titulo, pista) = dicho(t, v, momento);
        titular(ui, rect, titulo, &pista);

        let medio = rect.min.y + 203.0;
        piezas::icono(ui, Icono::Celular, pos2(rect.min.x + 24.0, medio), 24.0, SUAVE);
        piezas::icono(ui, Icono::Pantalla, pos2(rect.max.x - 24.0, medio), 24.0, SUAVE);
        self.tender_haz(ui, pos2(rect.min.x + 45.0, medio), pos2(rect.max.x - 45.0, medio));

        if llega(v) {
            self.volumen_del_celular(ui, rect, t, v);
            self.salida_y_parar(ui, rect, t, v);
        } else {
            (self.eligiendo_salida, self.volumen_pedido) = (false, None);
        }
    }

    fn volumen_del_celular(&mut self, ui: &Ui, rect: Rect, t: &Textos, v: &Vista) {
        let valor = mientras_se_pone(ui, &mut self.volumen_pedido, v.volumen_musica);
        let y = rect.max.y - 112.0;
        let izq = rect.center().x - 135.0;
        piezas::icono(ui, Icono::Altavoz, pos2(izq + 12.0, y), 24.0, SUAVE);
        let barra = Rect::from_center_size(pos2(izq + 127.0, y), vec2(190.0, 32.0));
        let nuevo = piezas::deslizante(ui, "volumen-celular", barra, valor, true);
        let cifra = format!("{}{}", nuevo.unwrap_or(valor), t.por_ciento);
        texto(ui, pos2(izq + 230.0, y), Align2::LEFT_CENTER, &cifra, piezas::cifra(12.5), SUAVE);
        if let Some(nuevo) = nuevo {
            self.volumen_pedido = Some((nuevo, Instant::now()));
            self.fuente.ordenar(Orden::VolumenMusica(nuevo));
        }
    }

    /// Al pie: por dónde suena y «Parar».
    fn salida_y_parar(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista) {
        let parar = piezas::galera(ui, t.parar, letra(13.0), TEXTO);
        let ancho_parar = parar.size().x + 56.0;
        // Lo que no cabe del nombre acaba en puntos suspensivos.
        let hueco = rect.width() - 32.0 - 8.0 - ancho_parar - 80.0;
        let puesta = v.salidas_musica.iter().find(|a| Some(&a.id) == v.salida_musica.as_ref());
        let nombre = recortado(ui, puesta.map_or(t.sin_salida, |a| &a.nombre), letra(13.0), TEXTO, hueco);
        let ancho = nombre.size().x + 80.0;
        let y = rect.max.y - 60.0;
        let izq = rect.center().x - (ancho + 8.0 + ancho_parar) / 2.0;

        let zona = Rect::from_min_size(pos2(izq, y - 20.0), vec2(ancho, 40.0));
        if pildora(ui, SALIDA, zona) {
            self.eligiendo_salida = !self.eligiendo_salida && !v.salidas_musica.is_empty();
            self.lista_nueva = self.eligiendo_salida;
        }
        piezas::icono(ui, Icono::Pantalla, pos2(zona.min.x + 24.0, y), 16.0, TEXTO);
        ui.painter().galley(pos2(zona.min.x + 40.0, y - nombre.size().y / 2.0), nombre, TEXTO);
        piezas::icono(ui, Icono::Abajo, pos2(zona.max.x - 24.0, y), 16.0, TEXTO);

        let otra = Rect::from_min_size(pos2(zona.max.x + 8.0, y - 20.0), vec2(ancho_parar, 40.0));
        if pildora(ui, "parar-celular", otra) {
            self.fuente.ordenar(Orden::PararMusica);
        }
        piezas::icono(ui, Icono::Alto, pos2(otra.min.x + 24.0, y), 16.0, TEXTO);
        ui.painter().galley(pos2(otra.min.x + 40.0, y - parar.size().y / 2.0), parar, TEXTO);

        if self.eligiendo_salida {
            self.lista_de_salidas(ui, rect, zona, v);
        }
    }

    /// Las salidas, encima de su píldora. Elegir, tocar fuera o Escape la cierran.
    fn lista_de_salidas(&mut self, ui: &Ui, rect: Rect, pildora: Rect, v: &Vista) {
        // Si hay más, asoma media fila.
        let filas = (v.salidas_musica.len() as f32).min(A_LA_VISTA as f32 + 0.5);
        let tam = vec2(LISTA, FILA * filas + 8.0);
        // Centrada en la escena tapa el volumen entero, y no media cifra.
        let caja = Rect::from_min_size(pos2(rect.center().x - LISTA / 2.0, pildora.min.y - 6.0 - tam.y), tam);
        let puesta = v.salidas_musica.iter().position(|a| Some(&a.id) == v.salida_musica.as_ref());
        let mut elegida = None;
        let area = Area::new(Id::unique("salidas-celular")).order(Order::Foreground).fixed_pos(caja.min);
        area.sense(Sense::click_and_drag()).fade_in(false).show(ui.ctx(), |ui| {
            ui.allocate_exact_size(tam, Sense::hover());
            let borde = Stroke::new(1.0, Color32::from_rgb(0x3b, 0x3b, 0x3b));
            let fondo = Color32::from_rgb(0x1b, 0x1b, 0x1b);
            ui.painter().rect(caja, CornerRadius::same(12), fondo, borde, StrokeKind::Inside);
            ui.scope_builder(UiBuilder::new().max_rect(caja.shrink(4.0)), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let mut lista = ScrollArea::vertical().auto_shrink(false);
                if self.lista_nueva {
                    // Se abre con la puesta en el medio, hasta donde dé.
                    let sobra = v.salidas_musica.len() as f32 - filas;
                    let salto = (puesta.unwrap_or(0) as f32 + 0.5 - filas / 2.0).clamp(0.0, sobra);
                    lista = lista.vertical_scroll_offset(FILA * salto);
                }
                lista.show(ui, |ui| {
                    for (n, aparato) in v.salidas_musica.iter().enumerate() {
                        let (fila, _) = ui.allocate_exact_size(vec2(LISTA - 8.0, FILA), Sense::hover());
                        let id = format!("salida-{n}");
                        let (tocada, encima) = piezas::zona(ui, &id, fila);
                        if encima {
                            ui.painter().rect_filled(fila, CornerRadius::same(8), velo(0.08));
                        }
                        let esta = puesta == Some(n);
                        let foco = Id::unique(id.as_str());
                        // La primera vez, egui solo la mide: aún no se ve.
                        if self.lista_nueva && ui.is_visible() && n == puesta.unwrap_or(0) {
                            self.lista_nueva = false;
                            // El teclado entra aquí: si no, seguiría por «Parar».
                            ui.memory_mut(|m| m.request_focus(foco));
                        } else if ui.memory(|m| m.has_focus(foco) && !m.had_focus_last_frame(foco)) {
                            ui.scroll_to_rect(fila, None);
                        }
                        piezas::aro(ui, &id, fila, 8);
                        if esta {
                            piezas::icono(ui, Icono::Bien, pos2(fila.min.x + 18.0, fila.center().y), 16.0, TEXTO);
                        }
                        let fuente = if esta { fuerte(13.0) } else { letra(13.0) };
                        let galera = recortado(ui, &aparato.nombre, fuente, TEXTO, fila.width() - 52.0);
                        let en = pos2(fila.min.x + 36.0, fila.center().y - galera.size().y / 2.0);
                        ui.painter().galley(en, galera, TEXTO);
                        if tocada {
                            elegida = Some(aparato.id.clone());
                        }
                    }
                });
            });
        });
        let (escape, fuera) = ui.input(|i| {
            let en = i.pointer.interact_pos().filter(|_| i.pointer.any_pressed());
            (i.key_pressed(Key::Escape), en.is_some_and(|p| !caja.contains(p) && !pildora.contains(p)))
        });
        if escape || elegida.is_some() {
            ui.memory_mut(|m| m.request_focus(Id::unique(SALIDA)));
        }
        if escape || fuera || elegida.is_some() {
            self.eligiendo_salida = false;
        }
        if let Some(id) = elegida {
            self.fuente.ordenar(Orden::SalidaMusica(id));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use enlace::estado::{CAP_MUSICA_A_PC, Equipo, Modo};

    use super::*;
    use crate::motor::Llegada;
    use crate::ventana::textos::Idioma;

    /// Con un celular conectado que sabe enviar.
    fn vista(llegada: Llegada) -> Vista {
        let equipo = Some(Some(Equipo { version: Default::default(), capacidades: CAP_MUSICA_A_PC, android: 0 }));
        Vista { conexion: Conexion::Conectado, cable: true, equipo, llegada, ..Vista::default() }
    }

    fn se_dice(v: &Vista, idioma: Idioma) -> (&'static str, String) {
        dicho(idioma.textos(), v, Momento::de(v, Modo::Vivo, false))
    }

    #[test]
    fn cada_estado_dice_lo_de_la_maqueta() {
        let casos = [
            (
                Llegada::Espera,
                ("Envía el sonido desde tu celular", "En el celular: «Enviar» y el botón de la izquierda."),
                ("Send the sound from your phone", "On the phone: “Send” and the button on the left."),
            ),
            (
                Llegada::Suena,
                ("Tu celular suena en la PC", "Todo el sonido del celular."),
                ("Your phone plays on the PC", "All the phone's sound."),
            ),
            (
                Llegada::Negada(String::new()),
                ("Tu celular suena en la PC", "Una app no suena o no deja copiar su sonido."),
                ("Your phone plays on the PC", "An app isn't playing or won't let its sound be copied."),
            ),
            (
                Llegada::Negada("Netflix".into()),
                ("Tu celular suena en la PC", "Netflix no suena o no deja copiar su sonido."),
                ("Your phone plays on the PC", "Netflix isn't playing or won't let its sound be copied."),
            ),
            (
                Llegada::Cortado,
                ("El celular dejó de enviar", "Vuelve a tocar «Enviar» en el celular."),
                ("The phone stopped sending", "Tap “Send” on the phone again."),
            ),
        ];
        for (llegada, es, en) in casos {
            let v = vista(llegada.clone());
            for (idioma, (titulo, pista)) in [(Idioma::Es, es), (Idioma::En, en)] {
                assert_eq!(se_dice(&v, idioma), (titulo, pista.to_string()), "{llegada:?}");
            }
        }
    }

    #[test]
    fn se_dice_que_apps_llegan() {
        let v = Vista { fuente_musica: "Spotify, Pocket Casts".into(), ..vista(Llegada::Suena) };
        assert_eq!(se_dice(&v, Idioma::Es).1, "Spotify, Pocket Casts.");
    }

    #[test]
    fn a_una_app_que_no_sabe_enviar_se_le_pide_actualizar() {
        let sin_capacidad = Some(Some(Equipo { version: Default::default(), capacidades: 3, android: 0 }));
        for idioma in [Idioma::Es, Idioma::En] {
            let t = idioma.textos();
            for equipo in [Some(None), sin_capacidad] {
                let v = Vista { equipo, ..vista(Llegada::Espera) };
                assert_eq!(se_dice(&v, idioma), (t.t_envia, t.pista_par_vieja.to_string()));
            }
            // Mientras no lo diga, no se le acusa de vieja.
            let v = Vista { equipo: None, ..vista(Llegada::Espera) };
            assert_eq!(se_dice(&v, idioma).1, t.pista_envia);
        }
    }

    #[test]
    fn sin_conexion_no_se_dice_que_llega() {
        for (conexion, pista) in [
            (Conexion::Esperando, "Esperando tu celular"),
            (Conexion::Fuera, "El celular se desconectó"),
            (Conexion::Perdida, "Se perdió la señal"),
            (Conexion::Mudada, "Esta PC cambió de dirección"),
        ] {
            let v = Vista { conexion, ..vista(Llegada::Suena) };
            assert!(!llega(&v));
            assert_eq!(se_dice(&v, Idioma::Es), ("Envía el sonido desde tu celular", pista.to_string()));
        }
        assert!(llega(&vista(Llegada::Suena)) && llega(&vista(Llegada::Negada(String::new()))));
        assert!(!llega(&vista(Llegada::Cortado)) && !llega(&vista(Llegada::Espera)));
    }

    #[test]
    fn sin_donde_tocarla_no_se_dice_que_suena() {
        for idioma in [Idioma::Es, Idioma::En] {
            let t = idioma.textos();
            for llegada in [Llegada::Suena, Llegada::Negada("Netflix".into())] {
                let v = Vista { sin_salida_musica: true, ..vista(llegada) };
                // Es la música la que no suena, no la voz.
                let titulo = if idioma == Idioma::Es { "No hay por dónde sonar" } else { "No sound output" };
                assert_eq!(se_dice(&v, idioma), (titulo, t.pista_sin_salida.to_string()));
            }
        }
    }
}
