//! La pestaña «Parlante»: el sonido de la PC hacia el celular. El otro sentido
//! está en `llegada`.

use eframe::egui::{
    Align2, Color32, ColorImage, CornerRadius, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use enlace::estado::{App, Equipo, Mic};

use super::ondas::{Orilla, VAIVEN, orilla, suavizar};
use super::senal::Desde;
use super::piezas::{self, Icono, Opcion, SUAVE, TEXTO, Tono, VOZ, letra, negrita, raya, recortado, texto};
use super::textos::Textos;
use super::voz::{haz_sonido, luz_sonido};
use super::{LIMPIEZA, Momento, Ventana, llegada};
use crate::motor::{Conexion, Llegada, Orden, Vista};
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

/// El título y la explicación de la escena, bajo el selector de sentido.
pub(super) fn titular(ui: &Ui, rect: Rect, titulo: &str, pista: &str) {
    let x = rect.center().x;
    texto(ui, pos2(x, rect.min.y + 69.0), Align2::CENTER_CENTER, titulo, negrita(19.0), TEXTO);
    // Muchos nombres no caben: acaban en puntos suspensivos.
    let galera = recortado(ui, pista, letra(12.5), SUAVE, rect.width() - 32.0);
    ui.painter().galley(pos2(x, rect.min.y + 95.0) - galera.size() / 2.0, galera, SUAVE);
}

/// Un aviso en la columna de la derecha.
fn aviso(ui: &Ui, rect: Rect, arriba: f32, que: &str) {
    let galera = ui.painter().layout(que.into(), letra(12.0), piezas::MEDIA, rect.width() - 24.0);
    let caja = Rect::from_min_size(pos2(rect.min.x, arriba), vec2(rect.width(), galera.size().y + 16.0));
    piezas::tarjeta(ui, caja);
    ui.painter().galley(caja.min + vec2(12.0, 8.0), galera, piezas::MEDIA);
}

/// Un selector de dos opciones. Con `clara`, la segunda es «en el celular»:
/// elegida va en claro, para que se note que en la PC no se oye. Devuelve la
/// opción nueva: si es la segunda.
fn donde(ui: &Ui, id: &str, rect: Rect, nombres: [&str; 2], solo: bool, clara: bool) -> Option<bool> {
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
        let en_claro = clara && es_solo;
        if elegida {
            let fondo = if en_claro { SONIDO } else { Color32::from_rgb(0x3b, 0x3b, 0x3b) };
            pintor.rect_filled(celda, CornerRadius::same(radio - 2), fondo);
        }
        let color = match (elegida, en_claro) {
            (true, true) => Color32::BLACK,
            _ if elegida || encima => TEXTO,
            _ => SUAVE,
        };
        let tam = if clara { 12.0 } else { 12.5 };
        let fuente = if elegida { negrita(tam) } else { letra(tam) };
        texto(ui, celda.center(), Align2::CENTER_CENTER, nombre, fuente, color);
    }
    tocada
}

/// Alto de la fila de una app y el hueco hasta la siguiente. Si no caben, la
/// fila es más baja: así asoma la cuarta.
const FILA_APP: f32 = 56.0;
const FILA_BAJA: f32 = 50.0;
const CABEN: usize = 3;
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
                let alto = if apps.len() > CABEN { FILA_BAJA } else { FILA_APP };
                for (app, nivel) in apps {
                    let tam = vec2(zona.width(), alto + HUECO_APP);
                    let (celda, _) = ui.allocate_exact_size(tam, Sense::hover());
                    let fila = Rect::from_min_size(celda.min + vec2(AIRE, 0.0), vec2(celda.width() - 2.0 * AIRE, alto));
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
        let nombre = recortado(ui, &app.nombre, negrita(13.0), TEXTO, hueco.width());
        pintor.galley(pos2(x, y - 9.0 - nombre.size().y / 2.0), nombre, TEXTO);
        let estado = t.app_estado[usize::from(nivel < 0.001)];
        texto(ui, pos2(x, y + 9.0), Align2::LEFT_CENTER, estado, letra(12.0), SUAVE);

        if let Some(al_celular) = donde(ui, &format!("app{}-", app.id), botones, ["PC", t.celular], app.elegida, true) {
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
    /// El sentido que se mira, con el selector encima si hay dos. Mirar el otro
    /// no enciende ni apaga nada.
    pub(super) fn escena_parlante(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        if self.mira_al_celular() {
            self.escena_del_celular(ui, rect, t, v, momento);
        } else {
            self.escena_de_la_pc(ui, rect, t, v, momento);
        }
    }

    /// Va justo tras el fondo de la escena: el tabulador sigue ese orden.
    pub(super) fn elegir_sentido(&mut self, ui: &Ui, rect: Rect, t: &Textos) {
        if self.captura {
            let zona = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 28.0), vec2(278.0, 32.0));
            if let Some(otro) = donde(ui, "sentido", zona, t.sentidos, self.del_celular, false) {
                self.del_celular = otro;
            }
        }
    }

    /// El fondo de la escena, con su luz mientras quede sonido.
    pub(super) fn fondo_de_escena(&self, ui: &Ui, rect: Rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::BLACK);
        if self.ajustes.luz {
            luz_sonido(ui, rect.shrink(1.0), self.sonido.apagado.presente());
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, piezas::FILO), StrokeKind::Inside);
    }

    fn escena_de_la_pc(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let conectado = v.conexion == Conexion::Conectado;
        let encendido = conectado && v.parlante;
        let por_app = self.fuente.mezcla().por_app();
        let lista = encendido && por_app && !v.sin_captura;
        let apps = if lista { self.fuente.mezcla().lista_de_apps() } else { Vec::new() };
        let elegidas: Vec<&str> = apps.iter().filter(|(a, _)| a.elegida).map(|(a, _)| a.nombre.as_str()).collect();
        // En «Por app» sin ninguna elegida al celular no le llega nada.
        let suena = suena(v) && (!por_app || !elegidas.is_empty());
        self.seguir_ondas(ui, suena, self.quien_corto(v, momento, false), false, &apps);
        self.fondo_de_escena(ui, rect);
        self.elegir_sentido(ui, rect, t);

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
        titular(ui, rect, titulo, pista);

        let x = rect.center().x;
        let selector = Rect::from_center_size(pos2(x, rect.max.y - 62.0), vec2(312.0, 40.0));
        if lista {
            let pie = selector.min.y - 20.0;
            let izquierda = pos2(rect.min.x + 12.0 - AIRE, rect.min.y + 115.0 - AIRE);
            let zona = Rect::from_min_max(izquierda, pos2(rect.max.x - 12.0 + AIRE, pie - 14.0));
            self.filas_de_apps(ui, zona, t, &apps);
            if !apps.is_empty() {
                texto(ui, pos2(x, pie), Align2::CENTER_CENTER, t.pie_apps, letra(12.0), SUAVE);
            }
        } else {
            self.haz(ui, rect, suena, solo);
            if encendido {
                let zona = Rect::from_center_size(pos2(x, rect.max.y - 108.0), vec2(272.0, 32.0));
                if let Some(otra) = donde(ui, "donde", zona, t.donde, solo, true) {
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

    /// Desde qué punta se limpia el haz si el sonido se corta ahora: la de quien
    /// lo cortó. El haz empieza donde suena.
    pub(super) fn quien_corto(&self, v: &Vista, momento: Momento, del_celular: bool) -> Desde {
        let aqui = if del_celular {
            v.sin_salida_musica || self.fuente.mezcla().recibe().1 != self.sonido.parar
        } else {
            // Encendido aquí y sin oírse allá, también lo dejó el celular.
            v.oido || !v.parlante && !self.fuente.mezcla().lo_dejo_el_celular()
        };
        let quien = match (v.conexion == Conexion::Conectado, aqui) {
            (false, _) => momento.desde(),
            (true, true) => Desde::Pc,
            (true, false) => Desde::Celular,
        };
        if del_celular { quien } else { quien.al_reves() }
    }

    /// Acerca las ondas a lo que suena ahora. Con la lista a la vista, pide que
    /// se sigan leyendo los medidores.
    pub(super) fn seguir_ondas(&mut self, ui: &Ui, suena: bool, corta: Desde, del_celular: bool, apps: &[(App, f32)]) {
        let dt = ui.input(|i| i.unstable_dt).min(0.1);
        let mezcla = self.fuente.mezcla();
        let ahora = (ui.ctx().cumulative_frame_nr(), ui.input(|i| i.time));
        if suena && !self.sonido.sigue(ahora.0, del_celular) {
            self.sonido.parar = mezcla.recibe().1;
        }
        if self.sonido.avanzar(ahora, suena, del_celular, corta, LIMPIEZA) {
            let (niveles, ritmos) = mezcla.onda_pc();
            self.sonido.estela.empujar(niveles, ritmos, self.ajustes.reaccion);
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
        let callado = Color32::from_rgb(0x55, 0x55, 0x55);
        let en_pc = if suena && !solo { SONIDO } else { callado };
        piezas::icono(ui, Icono::Pantalla, pos2(rect.min.x + 40.0, medio), 30.0, en_pc);
        piezas::icono(ui, Icono::Celular, pos2(rect.max.x - 40.0, medio), 30.0, if suena { SONIDO } else { callado });
        self.tender_haz(ui, pos2(rect.min.x + 70.0, medio), pos2(rect.max.x - 70.0, medio));
    }

    /// El haz de `a` (donde suena) a `b`; sin sonido, una raya quieta.
    pub(super) fn tender_haz(&self, ui: &Ui, a: Pos2, b: Pos2) {
        haz_sonido(ui, a, b, 70.0, &self.sonido);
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
        let del_celular = llegada::llega(v);
        let color = if suena(v) || del_celular { SONIDO } else { SUAVE };
        let mezcla = self.fuente.mezcla();
        let estado = match conectado && v.parlante {
            _ if del_celular => t.del_celular.to_string(),
            false => t.apagado.to_string(),
            true if mezcla.por_app() => resumen(&mezcla.lista_de_apps(), t),
            true if mezcla.solo_celular() => t.donde[1].to_string(),
            true => t.todo_el_sonido.to_string(),
        };
        // Un nombre largo se corta antes de llegar a «Parlante».
        let galera = recortado(ui, &estado, letra(13.0), color, der - izq - 100.0);
        let y = caja.min.y + 60.0;
        ui.painter().galley(pos2(der - galera.size().x, y - galera.size().y / 2.0), galera, color);
        fila(ui, y, Icono::Altavoz, t.parlante, color, "", color);

        let caja = if v.por_cable { self.aviso_cable(ui, rect, caja.max.y + 8.0, t) } else { caja };
        if del_celular && matches!(v.llegada, Llegada::Negada(_)) {
            aviso(ui, rect, caja.max.y + 8.0, t.aviso_negada);
        } else if habla && suena(v) {
            aviso(ui, rect, caja.max.y + 8.0, t.aviso_dos);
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
        let nueva = Equipo { version: Default::default(), capacidades: 0, android: 0 };
        let es = Idioma::Es.textos();
        assert_eq!(pista_para_oirla(es, Some(None)), "Si no aparece en tu celular, actualiza la app.");
        assert_eq!(pista_para_oirla(es, None), es.pista_par_abre);
        assert_eq!(pista_para_oirla(es, Some(Some(nueva))), es.pista_par_abre);
    }
}
