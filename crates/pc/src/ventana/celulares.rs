//! «Celulares»: el enlace con el elegido, de lado a lado, y a la derecha la
//! lista, sus datos y sus botones.

use std::time::{Duration, Instant};

use eframe::egui::{
    Align2, Color32, CornerRadius, Frame, Key, Modifiers, Rangef, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextEdit, Ui, UiBuilder, pos2, vec2,
};
use enlace::estado::Escucha;
use enlace::identidad::Huella;

use super::aparatos::{dice_carga, fichas, que_quepa};
use super::piezas::{
    self, BUENA, Icono, MEDIA, NADA, SUAVE, TEXTO, VOZ, cifra, codigo, fuerte, letra, negrita, normal, oscura, parrafo, raya,
    texto, velo,
};
use super::pregunta_textos;
use super::senal::{PUNTOS, Voz};
use super::textos::Textos;
use super::voz::{linea, luz_enlace, recuadro, trazar};
use super::{Momento, Ventana};
use crate::fichas::Fecha;
use crate::motor::{Conexion, Orden, Vista};

const FILA: f32 = 60.0;
/// Si esta PC se puede controlar desde un celular: en Linux todavía no.
const MANDO: bool = cfg!(windows);
/// Los permisos de cada celular en la tarjeta, y el alto de su fila.
const PERMISOS: usize = 1 + MANDO as usize;
const PERMISO: f32 = 52.0;
/// Un doble clic en «Olvidar» no debe confirmar sin haber leído la pregunta.
const PARA_LEER: Duration = Duration::from_millis(500);
/// Lo que tarda en limpiarse la onda de un celular que se olvida.
pub(super) const DESPEDIDA: Duration = Duration::from_millis(600);
const ROJO: Color32 = Color32::from_rgb(0xb3, 0x26, 0x1e);

/// Lo que enseña la tarjeta de abajo a la derecha.
#[derive(Default)]
pub(super) enum Tarjeta {
    #[default]
    Datos,
    /// La pregunta, y desde cuándo se hace.
    Olvidar(Instant),
    /// El nombre que se está escribiendo.
    Nombre(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Estilo {
    Suave,
    Claro,
    Peligro,
}

fn boton(ui: &Ui, id: &str, rect: Rect, que: &str, estilo: Estilo, redondez: u8) -> bool {
    let (tocado, encima) = piezas::zona(ui, id, rect);
    let (fondo, color) = match estilo {
        Estilo::Suave => (velo(if encima { 0.09 } else { 0.045 }), TEXTO),
        Estilo::Claro => (Color32::from_rgb(0xf2, 0xf2, 0xf2), Color32::BLACK),
        Estilo::Peligro => (ROJO, TEXTO),
    };
    let borde = Stroke::new(1.0, if estilo == Estilo::Suave { piezas::FILO } else { velo(0.09) });
    ui.painter().rect(rect, CornerRadius::same(redondez), fondo, borde, StrokeKind::Inside);
    // El de la lista vacía es más alto que los de la ficha: su letra, también.
    let tam = if rect.height() > 32.0 { 14.0 } else { 12.5 };
    let fuente = match estilo {
        Estilo::Suave => normal(tam),
        Estilo::Claro => oscura(tam),
        Estilo::Peligro => fuerte(tam),
    };
    texto(ui, rect.center(), Align2::CENTER_CENTER, que, fuente, color);
    tocado
}

/// Un bloque negro con su borde.
pub(super) fn bloque(ui: &Ui, rect: Rect) {
    let borde = Stroke::new(1.0, piezas::FILO);
    ui.painter().rect(rect, CornerRadius::same(12), Color32::BLACK, borde, StrokeKind::Inside);
}

/// Las bandas de la voz en cinco cuadros desde `desde` (0 es lo más viejo).
fn media(voz: &Voz, desde: usize) -> [f32; 3] {
    std::array::from_fn(|k| (desde..desde + 5).map(|i| voz.estela.punto(i)[k]).sum::<f32>() / 5.0)
}

/// «Hoy 19:07», «Ayer 21:14», «12 dic». Con `con_hora`, también los días de antes.
pub(super) fn cuando(f: Option<Fecha>, hoy: Fecha, t: &Textos, con_hora: bool) -> String {
    let Some(f) = f else { return "—".into() };
    let hora = format!("{:02}:{:02}", f.hora, f.minuto);
    match hoy.dia_corrido() - f.dia_corrido() {
        0 => format!("{} {hora}", t.hoy),
        1 => format!("{} {hora}", t.ayer),
        _ => {
            let mes = t.meses.get(usize::from(f.mes.max(1)) - 1).copied().unwrap_or_default();
            let mut dia = format!("{} {mes}", f.dia);
            if f.anio != hoy.anio {
                dia = format!("{dia} {}", f.anio);
            } else if con_hora {
                dia = format!("{dia} {hora}");
            }
            dia
        }
    }
}

/// Lo que bajan del eje de la escena las fichas de los aparatos.
const FICHAS: f32 = 66.0;

impl Ventana {
    /// El celular del que se habla: el que se tocó en la lista; si no, el
    /// conectado o el último que lo estuvo.
    pub(super) fn elegido(&self, v: &Vista) -> Option<Huella> {
        [self.elegido, v.ultimo()].into_iter().flatten().find(|h| v.conocidos.contains(h))
    }

    pub(super) fn celulares(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let Some(elegido) = self.elegido(v) else {
            self.sin_celulares(ui, cuerpo, t, v);
            return;
        };
        let lado = Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max);
        let escena = Rect::from_min_max(cuerpo.min, pos2(lado.min.x - 8.0, cuerpo.max.y));
        self.enlace_de(ui, escena, t, v, momento, elegido);

        let otro = Rect::from_min_max(pos2(lado.min.x, lado.max.y - 36.0), lado.max);
        let alto = 104.0 + (PERMISO + 2.0) * PERMISOS as f32;
        let ficha = Rect::from_min_max(pos2(lado.min.x, otro.min.y - 8.0 - alto), pos2(lado.max.x, otro.min.y - 8.0));
        let lista = Rect::from_min_max(lado.min, pos2(lado.max.x, ficha.min.y - 8.0));
        self.lista(ui, lista, t, v, elegido);
        self.tarjeta(ui, ficha, t, v, elegido);
        self.pie(ui, otro, v);
    }

    /// El escenario: la conexión, el sonido y, al pie, los aparatos del celular.
    fn enlace_de(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento, elegido: Huella) {
        let en_linea = v.huella == Some(elegido) && v.conexion == Conexion::Conectado;
        let eje = rect.center().y + 38.0;
        bloque(ui, rect);
        if self.ajustes.luz && en_linea {
            luz_enlace(ui, rect.shrink(1.0), &self.voz, eje);
        }

        let x = rect.center().x;
        let nombre = v.nombre_de(&elegido);
        piezas::texto_con(
            &ui.painter().with_clip_rect(rect.shrink2(vec2(20.0, 0.0))),
            pos2(x, rect.min.y + 36.0),
            Align2::CENTER_CENTER,
            nombre,
            negrita(24.0),
            TEXTO,
        );
        let escucha = self.fuente.mezcla().escucha();
        let dicho = match momento {
            _ if !en_linea => t.sin_conectar,
            Momento::Apagado => t.t_apagado,
            Momento::Llamada => t.en_llamada,
            Momento::Hablando | Momento::SinCable => match escucha {
                Escucha::Altavoces => t.suena_pc,
                Escucha::Apps => t.llega_apps,
            },
            otro => otro.titulo(t),
        };
        let galera = piezas::galera(ui, dicho, letra(12.5), SUAVE);
        let izq = x - (galera.size().x + 17.0) / 2.0;
        let y = rect.min.y + 66.0;
        piezas::punto(ui, pos2(izq + 4.5, y), if en_linea { BUENA } else { NADA });
        ui.painter().galley(pos2(izq + 17.0, y - galera.size().y / 2.0), galera, SUAVE);

        // Olvidar limpia la onda desde el lado de la PC antes de quitarlo.
        let limpieza = self
            .olvidando
            .filter(|(h, _)| *h == elegido)
            .map(|(_, desde)| (desde.elapsed().as_secs_f32() / DESPEDIDA.as_secs_f32()).min(1.0));
        let vivo = en_linea && momento.vivo() && limpieza.is_none();
        let (sale, llega) = if vivo { (media(&self.voz, PUNTOS - 5), media(&self.voz, 0)) } else { Default::default() };
        let (a, b) = (pos2(rect.min.x + 84.0, eje), pos2(rect.max.x - 84.0, eje));
        // Al olvidar, la onda se desvanece entera antes de que salgan las rayas.
        let fuerte = limpieza.map_or(1.0, |p| 1.0 - p);
        let con_onda = en_linea && self.voz.apagado.p < 1.0 && fuerte > 0.02;
        if en_linea && limpieza.is_none() {
            let trazo = Stroke::new(1.0, velo(0.14));
            linea(ui, a, b, Rangef::new(a.x, b.x), trazo, None, &self.voz.apagado, momento.desde());
        } else if !con_onda {
            let trazo = Stroke::new(1.0, Color32::from_rgb(0x2e, 0x2e, 0x2e));
            ui.painter().extend(Shape::dashed_line(&[a, b], trazo, 4.0, 6.0));
        }
        let (cel, pc) = (pos2(rect.min.x + 52.0, eje), pos2(rect.max.x - 52.0, eje));
        recuadro(ui, cel, false, sale, &self.voz, self.ajustes.bordes);
        recuadro(ui, pc, true, llega, &self.voz, self.ajustes.bordes);
        if con_onda {
            // Con aparatos al pie, la onda no llega a sus fichas.
            let alto = if v.aparatos.is_empty() { 88.0 } else { FICHAS - 8.0 };
            trazar(ui, a, b, alto, &self.voz, momento.desde(), fuerte);
        }

        let color = |v: [f32; 3]| {
            if v.iter().any(|b| *b > 0.06) { VOZ } else { Color32::from_rgb(0x8a, 0x8a, 0x8a) }
        };
        let (quien, icono) = match escucha {
            Escucha::Altavoces => (t.altavoces, Icono::Altavoz),
            Escucha::Apps => (t.tus_apps, Icono::Mensaje),
        };
        piezas::icono(ui, Icono::Celular, cel, 28.0, color(sale));
        piezas::icono(ui, icono, pc, 28.0, color(llega));
        for (en, que) in [(cel, t.celular), (pc, quien)] {
            texto(ui, pos2(en.x, eje + 50.0), Align2::CENTER_CENTER, que, letra(12.0), SUAVE);
        }
        if en_linea {
            fichas(ui, x, eje + FICHAS, &v.aparatos, t);
        }
    }

    fn lista(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, elegido: Huella) {
        bloque(ui, rect);
        let dentro = rect.shrink(4.0);
        let mut arriba = dentro.min.y;
        let aviso = if v.no_se_olvido {
            Some(t.no_se_olvido)
        } else {
            (!v.sin_olvidar.is_empty()).then_some(t.olvido_sin_guardar)
        };
        if let Some(aviso) = aviso {
            let en = pos2(dentro.min.x + 8.0, arriba + 6.0);
            arriba += parrafo(ui, en, dentro.width() - 16.0, aviso, letra(12.5), MEDIA) + 12.0;
        }
        let pie = dentro.max.y - 17.0;
        texto(ui, pos2(dentro.min.x + 8.0, pie), Align2::LEFT_CENTER, t.solo_estos, letra(12.5), SUAVE);

        let zona = Rect::from_min_max(pos2(dentro.min.x, arriba), pos2(dentro.max.x, pie - 17.0));
        let hoy = Fecha::ahora();
        ui.scope_builder(UiBuilder::new().max_rect(zona), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for huella in &v.conocidos {
                    let (celda, _) = ui.allocate_exact_size(vec2(zona.width(), FILA), Sense::hover());
                    let fila = Rect::from_min_size(celda.min, vec2(celda.width(), 56.0));
                    let (tocado, _) = piezas::zona(ui, &format!("celular-{huella}"), fila);
                    if tocado && *huella != elegido {
                        (self.elegido, self.tarjeta) = (Some(*huella), Tarjeta::Datos);
                    }
                    if *huella == elegido {
                        piezas::vidrio(ui, fila, 8, 1.0);
                    }
                    let conectado = v.huella == Some(*huella) && v.conexion == Conexion::Conectado;
                    let y = fila.center().y;
                    let avatar = Rect::from_center_size(pos2(fila.min.x + 26.0, y), vec2(36.0, 36.0));
                    let fondo = velo(if conectado { 0.14 } else { 0.06 });
                    ui.painter().rect_filled(avatar, CornerRadius::same(8), fondo);
                    let tono = if conectado { TEXTO } else { Color32::from_rgb(0x8a, 0x8a, 0x8a) };
                    piezas::icono(ui, Icono::Celular, avatar.center(), 18.0, tono);
                    let x = avatar.max.x + 12.0;
                    let hueco = fila.shrink2(vec2(8.0, 0.0));
                    let pintor = ui.painter().with_clip_rect(hueco.intersect(ui.clip_rect()));
                    piezas::texto_con(&pintor, pos2(x, y - 9.0), Align2::LEFT_CENTER, v.nombre_de(huella), negrita(14.0), TEXTO);
                    let en = pos2(x, y + 9.0);
                    let bateria = v.bateria.filter(|_| conectado);
                    // Cargando, la pila va primero y detrás lo que falta, cortado si no cabe.
                    if let Some(dato @ (carga, cargando)) = bateria
                        && let Some(dice) = dice_carga(carga, cargando, v.falta, t)
                    {
                        let fin = piezas::bateria(&pintor, en, Align2::LEFT_CENTER, dato, cifra(12.5), SUAVE).max.x;
                        let dice = dice.map(|d| format!(" · {d}"));
                        let galera = que_quepa(ui, &dice, letra(12.5), SUAVE, hueco.max.x - fin);
                        pintor.galley(pos2(fin, en.y - galera.size().y / 2.0), galera, SUAVE);
                        continue;
                    }
                    let linea = if bateria.is_some() {
                        format!("{} · ", t.conectado_y)
                    } else if conectado {
                        t.conectado.to_string()
                    } else {
                        let visto = v.fichas.get(huella).and_then(|f| f.visto);
                        format!("{}: {}", t.ultima_vez, cuando(visto, hoy, t, true).to_lowercase())
                    };
                    let escrito = piezas::texto_con(&pintor, en, Align2::LEFT_CENTER, &linea, letra(12.5), SUAVE);
                    if let Some(bateria) = bateria {
                        let en = pos2(escrito.max.x, en.y);
                        piezas::bateria(&pintor, en, Align2::LEFT_CENTER, bateria, cifra(12.5), SUAVE);
                    }
                }
            });
        });
    }

    fn tarjeta(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, elegido: Huella) {
        bloque(ui, rect);
        let dentro = rect.shrink2(vec2(12.0, 8.0));
        let medio = (dentro.width() - 8.0) / 2.0;
        let no = Rect::from_min_size(pos2(dentro.min.x, dentro.max.y - 32.0), vec2(medio, 32.0));
        let si = no.translate(vec2(medio + 8.0, 0.0));
        let ficha = v.fichas.get(&elegido);
        match std::mem::take(&mut self.tarjeta) {
            Tarjeta::Datos => {
                let hoy = Fecha::ahora();
                let huella: String = elegido.to_string().chars().take(9).collect();
                // La última vez ya está en la lista.
                let datos = [
                    (t.emparejado_el, cuando(ficha.and_then(|f| f.emparejado), hoy, t, false)),
                    (t.huella, huella),
                ];
                for (i, (nombre, valor)) in datos.iter().enumerate() {
                    let y = dentro.min.y + 24.0 * i as f32 + 12.0;
                    if i > 0 {
                        raya(ui, dentro.min.x..=dentro.max.x, y - 12.0);
                    }
                    texto(ui, pos2(dentro.min.x, y), Align2::LEFT_CENTER, nombre, letra(12.0), SUAVE);
                    let fuente = if i == 1 { codigo(13.0) } else { fuerte(12.5) };
                    texto(ui, pos2(dentro.max.x, y), Align2::RIGHT_CENTER, valor, fuente, TEXTO);
                }
                let permiso = |i: usize, clave: &str, (que, nota): (&str, &str), puesto: bool| {
                    let y = dentro.min.y + 24.0 * datos.len() as f32 + (PERMISO + 2.0) * i as f32;
                    let fila = Rect::from_min_size(pos2(dentro.min.x, y), vec2(dentro.width(), PERMISO));
                    raya(ui, fila.min.x..=fila.max.x, fila.min.y);
                    let y = fila.center().y;
                    texto(ui, pos2(fila.min.x, y - 9.0), Align2::LEFT_CENTER, que, letra(14.0), TEXTO);
                    texto(ui, pos2(fila.min.x, y + 9.0), Align2::LEFT_CENTER, nota, letra(12.0), SUAVE);
                    piezas::interruptor(ui, &format!("{clave}-{elegido}"), fila, puesto)
                };
                if MANDO {
                    let puede = ficha.is_some_and(|f| f.controla);
                    if permiso(0, "controla", (t.controla, t.controla_que), puede) {
                        self.fuente.ordenar(Orden::Controla(elegido, !puede));
                    }
                }
                let recibe = !ficha.is_some_and(|f| f.no_recibe);
                if permiso(PERMISOS - 1, "recibe", pregunta_textos::de(self.ajustes.idioma).recibir, recibe) {
                    self.fuente.ordenar(Orden::Recibe(elegido, !recibe));
                }
                if boton(ui, "renombrar", no, t.cambiar_nombre, Estilo::Suave, 8) {
                    self.tarjeta = Tarjeta::Nombre(v.nombre_de(&elegido).to_string());
                }
                if boton(ui, "olvidar", si, t.olvidar, Estilo::Suave, 8) {
                    self.tarjeta = Tarjeta::Olvidar(Instant::now());
                }
            }
            Tarjeta::Olvidar(desde) => {
                self.tarjeta = Tarjeta::Olvidar(desde);
                let pregunta = format!("{}{}{}", t.pregunta.0, v.nombre_de(&elegido), t.pregunta.1);
                parrafo(ui, pos2(dentro.min.x, dentro.min.y + 14.0), dentro.width(), &pregunta, letra(12.5), TEXTO);
                parrafo(ui, pos2(dentro.min.x, dentro.min.y + 50.0), dentro.width(), t.consecuencia, letra(12.0), SUAVE);
                if boton(ui, "no-olvidar", no, t.cancelar, Estilo::Suave, 8) {
                    self.tarjeta = Tarjeta::Datos;
                }
                if boton(ui, "si-olvidar", si, t.olvidar, Estilo::Peligro, 8) && desde.elapsed() >= PARA_LEER {
                    self.tarjeta = Tarjeta::Datos;
                    // Sin onda que limpiar, se olvida ya.
                    if v.huella == Some(elegido) && v.conexion == Conexion::Conectado {
                        self.olvidando = Some((elegido, Instant::now()));
                    } else {
                        self.fuente.ordenar(Orden::Olvidar(elegido));
                    }
                }
            }
            Tarjeta::Nombre(mut nombre) => {
                let campo = Rect::from_min_size(pos2(dentro.min.x, dentro.min.y + 16.0), vec2(dentro.width(), 40.0));
                let borde = Stroke::new(1.0, velo(0.18));
                ui.painter().rect(campo, CornerRadius::same(8), velo(0.06), borde, StrokeKind::Inside);
                let editor = TextEdit::singleline(&mut nombre)
                    .id_salt("nombre")
                    .frame(Frame::NONE)
                    .font(negrita(14.0))
                    .char_limit(24)
                    .align(Align2::CENTER_CENTER);
                let r = ui.put(campo.shrink2(vec2(10.0, 4.0)), editor);
                // Escape es suyo: no contesta también lo que haya encima.
                let (intro, escape) =
                    ui.input_mut(|i| (i.key_pressed(Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)));
                if !r.has_focus() && !intro && !escape {
                    r.request_focus();
                }
                let cancelar = boton(ui, "no-nombre", no, t.cancelar, Estilo::Suave, 8) || escape;
                let guardar = boton(ui, "si-nombre", si, t.guardar, Estilo::Claro, 8) || intro;
                if guardar {
                    self.fuente.ordenar(Orden::Renombrar(elegido, nombre));
                } else if !cancelar {
                    self.tarjeta = Tarjeta::Nombre(nombre);
                }
            }
        }
    }

    fn sin_celulares(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        bloque(ui, cuerpo);
        let c = cuerpo.center();
        let hueco = Rect::from_center_size(c - vec2(0.0, 58.0), vec2(64.0, 112.0));
        let esquinas =
            [hueco.left_top(), hueco.right_top(), hueco.right_bottom(), hueco.left_bottom(), hueco.left_top()];
        let trazo = Stroke::new(1.5, Color32::from_rgb(0x3a, 0x3a, 0x3a));
        ui.painter().extend(Shape::dashed_line(&esquinas, trazo, 5.0, 4.0));
        texto(ui, c + vec2(0.0, 22.0), Align2::CENTER_CENTER, t.ninguno, letra(14.0), TEXTO);
        texto(ui, c + vec2(0.0, 48.0), Align2::CENTER_CENTER, t.solo_estos, letra(12.5), SUAVE);
        if v.no_se_olvido || !v.sin_olvidar.is_empty() {
            let aviso = if v.no_se_olvido { t.no_se_olvido } else { t.olvido_sin_guardar };
            parrafo(ui, pos2(cuerpo.min.x + 24.0, cuerpo.min.y + 16.0), cuerpo.width() - 48.0, aviso, letra(13.0), MEDIA);
        }
        let zona = Rect::from_center_size(c + vec2(0.0, 92.0), vec2(200.0, 36.0));
        if boton(ui, "primero", zona, t.emparejar_uno, Estilo::Claro, 8) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use super::super::textos::Idioma;

    #[test]
    fn las_fechas_se_dicen_como_las_diria_una_persona() {
        let f = |anio, mes, dia| Fecha { anio, mes, dia, hora: 9, minuto: 5 };
        let (t, hoy) = (Idioma::Es.textos(), f(2026, 12, 23));
        let dicho = |x, hora| cuando(x, hoy, t, hora);
        assert_eq!(dicho(Some(hoy), false), "Hoy 09:05");
        assert_eq!(dicho(Some(f(2026, 12, 22)), false), "Ayer 09:05");
        assert_eq!(dicho(Some(f(2026, 12, 3)), false), "3 dic");
        assert_eq!(dicho(Some(f(2026, 12, 3)), true), "3 dic 09:05");
        assert_eq!(dicho(Some(f(2025, 1, 3)), true), "3 ene 2025");
        assert_eq!(dicho(None, true), "—");
    }
}
