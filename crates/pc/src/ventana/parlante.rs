//! La pestaña «Parlante»: el sonido de la PC hacia el celular.

use std::time::{Duration, Instant};

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Color32, ColorImage, CornerRadius, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureOptions, Ui,
    UiBuilder, pos2, vec2,
};
use enlace::estado::{App, Equipo, Mic};

use super::ondas::{Orilla, VAIVEN, orilla, suavizar};
use super::senal::Estela;
use super::piezas::{self, Icono, Opcion, SUAVE, TEXTO, Tono, VOZ, letra, negrita, raya, texto};
use super::textos::Textos;
use super::CUADRO;
use super::voz::{haz, luz_sonido};
use super::{Momento, Ventana};
use crate::motor::{Conexion, Orden, Vista};
use crate::plataforma;

/// El color de lo que suena en la PC; el naranja es la voz.
pub(super) const SONIDO: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);

/// Si el celular está oyendo la PC ahora mismo.
pub(super) fn suena(v: &Vista) -> bool {
    v.conexion == Conexion::Conectado && v.oido
}

/// Qué decir cuando se le manda la PC y el celular aún no la oye. A una app de
/// antes no le vale abrirla: no sabe.
fn pista_para_oirla(t: &Textos, equipo: Option<Option<Equipo>>) -> &'static str {
    if equipo == Some(None) { t.pista_par_vieja } else { t.pista_par_abre }
}

/// El selector de dónde suena, de dos opciones. La segunda es «en el celular»:
/// elegida va en claro, para que se note que en la PC no se oye. Devuelve la
/// opción nueva: si es la segunda.
fn donde(ui: &Ui, id: &str, rect: Rect, nombres: [&str; 2], solo: bool) -> Option<bool> {
    let pintor = ui.painter();
    let radio = (rect.height() / 2.0) as u8;
    pintor.rect_filled(rect, CornerRadius::same(radio), Color32::from_rgb(0x1b, 0x1b, 0x1b));
    let dentro = rect.shrink(2.0);
    let ancho = dentro.width() / 2.0;
    let mut tocada = None;
    for (i, nombre) in nombres.into_iter().enumerate() {
        let celda = Rect::from_min_size(dentro.min + vec2(ancho * i as f32, 0.0), vec2(ancho, dentro.height()));
        let es_solo = i == 1;
        let elegida = es_solo == solo;
        let (toco, encima) = piezas::zona(ui, &format!("{id}{i}"), celda);
        if toco && !elegida {
            tocada = Some(es_solo);
        }
        if elegida {
            let fondo = if es_solo { SONIDO } else { Color32::from_rgb(0x3b, 0x3b, 0x3b) };
            pintor.rect_filled(celda, CornerRadius::same(radio - 2), fondo);
        }
        let color = match (elegida, es_solo) {
            (true, true) => Color32::BLACK,
            _ if elegida || encima => TEXTO,
            _ => SUAVE,
        };
        let fuente = if elegida { negrita(12.0) } else { letra(12.0) };
        texto(ui, celda.center(), Align2::CENTER_CENTER, nombre, fuente, color);
    }
    tocada
}

/// Alto de la fila de una app y el hueco hasta la siguiente.
const FILA_APP: f32 = 56.0;
const HUECO_APP: f32 = 10.0;
/// Alrededor de las filas, sitio para que baile su orilla.
const AIRE: f32 = VAIVEN + 1.0;

/// Lo fuerte que suena un pico, con la misma escala que las ondas: 0 con −48 dB
/// o menos y 1 con −8 dB o más.
fn escala(pico: f32) -> f32 {
    ((20.0 * pico.max(1e-6).log10() + 48.0) / 40.0).clamp(0.0, 1.0)
}

impl Ventana {
    /// Las apps que suenan, cada una con dónde se quiere. Si no caben, se
    /// desplazan.
    fn filas_de_apps(&self, ui: &mut Ui, zona: Rect, t: &Textos, apps: &[(App, f32)]) {
        if apps.is_empty() {
            for (i, linea) in t.nada_suena.lines().enumerate() {
                let en = pos2(zona.center().x, zona.min.y + 98.0 + 18.0 * i as f32);
                texto(ui, en, Align2::CENTER_CENTER, linea, letra(13.0), SUAVE);
            }
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(zona), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(AIRE);
                for (app, nivel) in apps {
                    let tam = vec2(zona.width(), FILA_APP + HUECO_APP);
                    let (celda, _) = ui.allocate_exact_size(tam, Sense::hover());
                    let fila = Rect::from_min_size(celda.min + vec2(AIRE, 0.0), vec2(celda.width() - 2.0 * AIRE, FILA_APP));
                    self.fila_de_app(ui, fila, t, app, *nivel);
                }
            });
        });
    }

    fn fila_de_app(&self, ui: &Ui, fila: Rect, t: &Textos, app: &App, nivel: f32) {
        let pintor = ui.painter();
        let y = fila.center().y;
        // El recuadro no se mueve; su orilla sigue a lo que suena. Lo capturado
        // se ve por bandas; de lo que se queda en la PC solo se sabe la fuerza.
        pintor.rect_filled(fila, CornerRadius::same(12), Color32::from_rgb(0x0b, 0x0b, 0x0b));
        let suave = self.ondas_apps.get(&app.id).copied().unwrap_or_default();
        let como = if self.fuente.mezcla().onda_app(app.id).is_some() {
            Orilla::Baila(suave, ui.input(|i| i.time) as f32)
        } else {
            Orilla::Lisa(suave[0])
        };
        let trazo = if app.elegida { Stroke::new(1.6, SONIDO) } else { Stroke::new(1.0, Color32::from_rgb(0x5a, 0x5a, 0x5a)) };
        pintor.add(Shape::closed_line(orilla(fila, 12.0, como), trazo));

        let cuadro = Rect::from_center_size(pos2(fila.min.x + 28.0, y), vec2(36.0, 36.0));
        pintor.rect_filled(cuadro, CornerRadius::same(10), Color32::from_rgb(0x1d, 0x1d, 0x1d));
        if let Some(Some(icono)) = self.iconos.get(&app.id) {
            let dentro = Rect::from_center_size(cuadro.center(), vec2(24.0, 24.0));
            let entera = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            pintor.image(icono.id(), dentro, entera, Color32::WHITE);
        } else {
            let inicial: String = app.nombre.chars().take(1).collect();
            texto(ui, cuadro.center(), Align2::CENTER_CENTER, &inicial, negrita(14.0), TEXTO);
        }

        let botones = Rect::from_center_size(pos2(fila.max.x - 74.0, y), vec2(128.0, 32.0));
        let x = cuadro.max.x + 10.0;
        let hueco = Rect::from_x_y_ranges(x..=botones.min.x - 10.0, fila.y_range());
        // Lo que no cabe del nombre acaba en puntos suspensivos.
        let mut trabajo = LayoutJob::simple_singleline(app.nombre.clone(), negrita(13.0), TEXTO);
        trabajo.wrap = TextWrapping::truncate_at_width(hueco.width());
        let nombre = pintor.layout_job(trabajo);
        pintor.galley(pos2(x, y - 9.0 - nombre.size().y / 2.0), nombre, TEXTO);
        let estado = t.app_estado[usize::from(nivel < 0.001)];
        texto(ui, pos2(x, y + 9.0), Align2::LEFT_CENTER, estado, letra(12.0), SUAVE);

        if let Some(al_celular) = donde(ui, &format!("app{}-", app.id), botones, ["PC", t.celular], app.elegida) {
            self.fuente.ordenar(Orden::ElegirApp(app.id, al_celular));
        }
    }
}

/// Lo que dice la columna de la derecha en «Por app».
fn resumen(apps: &[(App, f32)], t: &Textos) -> String {
    let mut elegidas = apps.iter().filter(|(a, _)| a.elegida);
    match (elegidas.next(), elegidas.count()) {
        (None, _) => t.ninguna_app.to_string(),
        (Some((app, _)), 0) => app.nombre.clone(),
        (Some(_), mas) => format!("{} {}", mas + 1, t.apps),
    }
}

impl Ventana {
    pub(super) fn escena_parlante(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let conectado = v.conexion == Conexion::Conectado;
        let encendido = conectado && v.parlante;
        let por_app = self.fuente.mezcla().por_app();
        let lista = encendido && por_app && !v.sin_captura;
        let apps = if lista { self.fuente.mezcla().lista_de_apps() } else { Vec::new() };
        let elegidas: Vec<&str> = apps.iter().filter(|(a, _)| a.elegida).map(|(a, _)| a.nombre.as_str()).collect();
        // En «Por app» sin ninguna elegida al celular no le llega nada.
        let suena = suena(v) && (!por_app || !elegidas.is_empty());
        self.seguir_ondas(ui, suena, &apps);

        ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::BLACK);
        if self.ajustes.luz && suena {
            luz_sonido(ui, rect.shrink(1.0));
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, piezas::FILO), StrokeKind::Inside);

        let solo = self.fuente.mezcla().solo_celular();
        let nombres = elegidas.join(", ");
        let (titulo, pista) = match (conectado, v.parlante) {
            (false, _) => (t.t_par_no, momento.titulo(t)),
            _ if v.sin_captura => (t.t_par_no, t.pista_sin_captura),
            _ if lista && suena => (t.t_en_celular, nombres.as_str()),
            _ if lista => (t.t_elige, t.pista_elige),
            _ if suena && solo => (t.t_solo_celular, t.pista_solo_celular),
            _ if suena => (t.t_par_suena, t.pista_par_suena),
            (true, true) => (t.t_par_no, pista_para_oirla(t, v.equipo)),
            (true, false) => (t.t_par_no, t.pista_par_no),
        };
        let x = rect.center().x;
        texto(ui, pos2(x, rect.min.y + 34.0), Align2::CENTER_CENTER, titulo, negrita(20.0), TEXTO);
        // Muchos nombres no caben: acaban en puntos suspensivos.
        let mut trabajo = LayoutJob::simple_singleline(pista.to_string(), letra(12.5), SUAVE);
        trabajo.wrap = TextWrapping::truncate_at_width(rect.width() - 32.0);
        let galera = ui.painter().layout_job(trabajo);
        ui.painter().galley(pos2(x - galera.size().x / 2.0, rect.min.y + 62.0 - galera.size().y / 2.0), galera, SUAVE);

        let selector = Rect::from_center_size(pos2(x, rect.max.y - 62.0), vec2(312.0, 40.0));
        if lista {
            let pie = selector.min.y - 20.0;
            let izquierda = pos2(rect.min.x + 12.0 - AIRE, rect.min.y + 82.0 - AIRE);
            let zona = Rect::from_min_max(izquierda, pos2(rect.max.x - 12.0 + AIRE, pie - 14.0));
            self.filas_de_apps(ui, zona, t, &apps);
            if !apps.is_empty() {
                texto(ui, pos2(x, pie), Align2::CENTER_CENTER, t.pie_apps, letra(12.0), SUAVE);
            }
        } else {
            self.haz(ui, rect, suena, solo);
            if encendido {
                let zona = Rect::from_center_size(pos2(x, rect.max.y - 108.0), vec2(272.0, 32.0));
                if let Some(otra) = donde(ui, "donde", zona, t.donde, solo) {
                    self.fuente.ordenar(Orden::SoloCelular(otra));
                }
            }
        }

        let opciones = [
            Opcion { texto: t.todo, icono: Some(Icono::Pantalla) },
            Opcion { texto: t.por_app, icono: Some(Icono::Altavoz) },
            Opcion { texto: t.apagado, icono: None },
        ];
        let elegida = if encendido { usize::from(por_app) } else { 2 };
        if let Some(n) = piezas::selector(ui, "parlante", selector, &opciones, Some(elegida), conectado) {
            if n < 2 && por_app != (n == 1) {
                self.fuente.ordenar(Orden::PorApp(n == 1));
            }
            if (n < 2) != v.parlante {
                self.fuente.ordenar(Orden::Parlante(n < 2));
            }
        }
    }

    /// Acerca las ondas a lo que suena ahora. Con la lista a la vista, pide que
    /// se sigan leyendo los medidores.
    fn seguir_ondas(&mut self, ui: &Ui, suena: bool, apps: &[(App, f32)]) {
        let dt = ui.input(|i| i.unstable_dt).min(0.1);
        let mezcla = self.fuente.mezcla();
        // El haz viaja a 30 cuadros por segundo, como el de la voz.
        if !suena {
            self.estela_pc = Estela::default();
        } else if self.empujada.elapsed() >= CUADRO - Duration::from_millis(3) {
            self.empujada = Instant::now();
            let (niveles, ritmos) = mezcla.onda_pc();
            self.estela_pc.empujar(niveles, ritmos, self.ajustes.reaccion);
        }
        if apps.is_empty() {
            self.ondas_apps.clear();
            return;
        }
        mezcla.mirar();
        for (app, _) in apps {
            if !self.iconos.contains_key(&app.id) && let Some(ruta) = mezcla.ruta_de(app.id) {
                let icono = plataforma::icono_de(&ruta).map(|(lado, puntos)| {
                    let imagen = ColorImage::from_rgba_unmultiplied([lado, lado], &puntos);
                    ui.ctx().load_texture(format!("icono{}", app.id), imagen, TextureOptions::LINEAR)
                });
                self.iconos.insert(app.id, icono);
            }
        }
        let antes = std::mem::take(&mut self.ondas_apps);
        for (app, pico) in apps {
            let ahora = mezcla.onda_app(app.id).unwrap_or([escala(*pico), 0.0, 0.0]);
            let suya = antes.get(&app.id).copied().unwrap_or_default();
            self.ondas_apps.insert(app.id, suavizar(suya, ahora, dt));
        }
    }

    /// Un haz de hilos de la PC al celular que se abre con lo que suena.
    fn haz(&self, ui: &Ui, rect: Rect, suena: bool, solo: bool) {
        let medio = rect.min.y + 200.0;
        let (izq, der) = (rect.min.x + 70.0, rect.max.x - 70.0);
        let apagado = Color32::from_rgb(0x33, 0x33, 0x33);
        let callado = Color32::from_rgb(0x55, 0x55, 0x55);
        let en_pc = if suena && !solo { SONIDO } else { callado };
        piezas::icono(ui, Icono::Pantalla, pos2(rect.min.x + 40.0, medio), 30.0, en_pc);
        piezas::icono(ui, Icono::Celular, pos2(rect.max.x - 40.0, medio), 30.0, if suena { SONIDO } else { callado });
        if !suena {
            let raya = [pos2(izq, medio), pos2(der, medio)];
            ui.painter().line_segment(raya, Stroke::new(1.5, apagado));
            return;
        }
        let (a, b) = (pos2(izq, medio), pos2(der, medio));
        haz(ui, a, b, 70.0, &self.estela_pc, |_| 1.0, |_| SONIDO);
    }

    /// La columna derecha: el celular y en qué está cada sentido del sonido.
    pub(super) fn lado_parlante(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let x = rect.min.x + 12.0..=rect.max.x - 12.0;
        let (izq, der) = (*x.start(), *x.end());
        let caja = self.tarjeta_celular(ui, rect, 96.0, t, v, momento);

        let caja = Rect::from_min_size(pos2(rect.min.x, caja.max.y + 8.0), vec2(rect.width(), 80.0));
        piezas::tarjeta(ui, caja);
        let conectado = v.conexion == Conexion::Conectado;
        let habla = conectado && v.mic == Mic::Encendido;
        let fila = |ui: &Ui, y: f32, que: Icono, nombre: &str, color: Color32, estado: &str, fuerte: Color32| {
            piezas::icono(ui, que, pos2(izq + 8.0, y), 16.0, color);
            texto(ui, pos2(izq + 26.0, y), Align2::LEFT_CENTER, nombre, letra(13.0), TEXTO);
            texto(ui, pos2(der, y), Align2::RIGHT_CENTER, estado, letra(13.0), fuerte);
        };
        let (color, estado) = if habla { (VOZ, t.vivo) } else { (SUAVE, t.en_silencio) };
        fila(ui, caja.min.y + 20.0, Icono::Microfono, t.microfono, color, estado, if habla { VOZ } else { SUAVE });
        raya(ui, x.clone(), caja.min.y + 40.0);
        let color = if suena(v) { SONIDO } else { SUAVE };
        let mezcla = self.fuente.mezcla();
        let estado = match conectado && v.parlante {
            false => t.apagado.to_string(),
            true if mezcla.por_app() => resumen(&mezcla.lista_de_apps(), t),
            true if mezcla.solo_celular() => t.donde[1].to_string(),
            true => t.todo_el_sonido.to_string(),
        };
        // Un nombre largo se corta antes de llegar a «Parlante».
        let mut trabajo = LayoutJob::simple_singleline(estado, letra(13.0), color);
        trabajo.wrap = TextWrapping::truncate_at_width(der - izq - 100.0);
        let galera = ui.painter().layout_job(trabajo);
        let y = caja.min.y + 60.0;
        ui.painter().galley(pos2(der - galera.size().x, y - galera.size().y / 2.0), galera, color);
        fila(ui, y, Icono::Altavoz, t.parlante, color, "", color);

        let caja = if v.por_cable { self.aviso_cable(ui, rect, caja.max.y + 8.0, t) } else { caja };
        if habla && suena(v) {
            let galera = ui.painter().layout(t.aviso_dos.into(), letra(12.0), piezas::MEDIA, x.end() - x.start());
            let aviso = Rect::from_min_size(pos2(rect.min.x, caja.max.y + 8.0), vec2(rect.width(), galera.size().y + 16.0));
            piezas::tarjeta(ui, aviso);
            ui.painter().galley(pos2(izq, aviso.min.y + 8.0), galera, piezas::MEDIA);
        }

        let zona = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 36.0), rect.max);
        if piezas::boton(ui, "otro", zona, t.otro, Tono::Normal) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::ventana::textos::Idioma;

    #[test]
    fn solo_a_una_app_antigua_se_le_pide_actualizar() {
        let nueva = Equipo { version: Default::default(), capacidades: 0 };
        let es = Idioma::Es.textos();
        assert_eq!(pista_para_oirla(es, Some(None)), "Si no aparece en tu celular, actualiza la app.");
        assert_eq!(pista_para_oirla(es, None), es.pista_par_abre);
        assert_eq!(pista_para_oirla(es, Some(Some(nueva))), es.pista_par_abre);
    }
}
