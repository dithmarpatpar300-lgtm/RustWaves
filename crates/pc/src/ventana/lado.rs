//! La columna derecha: el celular, la señal, el micrófono para tus apps y los
//! ajustes.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Ui, pos2, vec2};
use enlace::estado::Clase;

use super::ajustes::Ajustes;
use super::piezas::{
    self, BAJA, BUENA, Icono, MEDIA, NADA, Opcion, SUAVE, TEXTO, Tono, VOZ, cifra, letra, negrita, raya, texto,
};
use super::textos::{Idioma, Textos};
use super::{Momento, Pestana, Sitio, Ventana};
use crate::motor::{Conexion, Orden, Vista};
use crate::{CABLE_SALIDA, plataforma};

/// El comienzo de la huella basta para reconocer un celular.
pub(super) fn huella_corta(v: &Vista) -> Option<String> {
    let huella = v.huella.or_else(|| v.conocidos.first().copied())?;
    Some(huella.to_string().chars().take(9).collect())
}

pub(super) fn nombre<'a>(v: &'a Vista, t: &Textos) -> &'a str {
    match v.huella.or_else(|| v.conocidos.first().copied()) {
        None => t.sin_celular,
        Some(h) => v.nombre_de(&h),
    }
}

impl Ventana {
    /// El celular y cómo llega su señal, en una tarjeta de `alto` en lo alto de
    /// `rect`. Devuelve la tarjeta.
    pub(super) fn tarjeta_celular(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        alto: f32,
        t: &Textos,
        v: &Vista,
        momento: Momento,
    ) -> Rect {
        let x = rect.min.x + 12.0..=rect.max.x - 12.0;
        let (izq, der) = (*x.start(), *x.end());
        let caja = Rect::from_min_size(rect.min, vec2(rect.width(), alto));
        piezas::tarjeta(ui, caja);
        let y = caja.min.y + 26.0;
        let avatar = Rect::from_center_size(pos2(izq + 17.0, y), vec2(34.0, 34.0));
        ui.painter().rect_filled(avatar, CornerRadius::same(8), Color32::from_rgba_unmultiplied(247, 76, 0, 41));
        piezas::icono(ui, Icono::Celular, avatar.center(), 18.0, VOZ);
        let nombre = nombre(v, t);
        let en = pos2(avatar.max.x + 10.0, y - 9.0);
        // Su batería, solo con la conexión buena. El nombre se corta antes.
        match v.bateria.filter(|_| v.conexion == Conexion::Conectado) {
            Some(bateria) => {
                let hueco = piezas::ancho_de_bateria(ui, cifra(12.5));
                let escrito = piezas::recortado(ui, nombre, negrita(14.5), TEXTO, der - hueco - 8.0 - en.x);
                ui.painter().galley(pos2(en.x, en.y - escrito.size().y / 2.0), escrito, TEXTO);
                let color = Color32::from_rgb(0xcf, 0xcf, 0xcf);
                piezas::bateria(ui.painter(), pos2(der, en.y), Align2::RIGHT_CENTER, bateria, cifra(12.5), color);
            }
            None => {
                let pintor = ui.painter().with_clip_rect(caja.shrink(10.0));
                piezas::texto_con(&pintor, en, Align2::LEFT_CENTER, nombre, negrita(14.5), TEXTO);
            }
        }
        if let Some(huella) = huella_corta(v) {
            let linea = format!("{} {huella}", t.emparejado);
            texto(ui, pos2(avatar.max.x + 10.0, y + 9.0), Align2::LEFT_CENTER, &linea, letra(12.0), SUAVE);
        }
        raya(ui, x.clone(), caja.min.y + 52.0);
        let y = caja.min.y + 74.0;
        let (color, (que, nota)) = match (momento, v.conexion) {
            (Momento::Perdida, _) => (BAJA, t.perdida),
            (Momento::Saliendo | Momento::SinRed | Momento::SinEscucha, _) => (NADA, (t.sin_conexion, "")),
            // Sin salida de sonido, hablar de cortes confundiría.
            (Momento::SinSalida, _) => (NADA, (t.con_celular, "")),
            (_, Conexion::Conectado) => match self.fuente.mezcla().senal() {
                2 => (MEDIA, t.media),
                1 => (BAJA, t.baja),
                _ => (BUENA, t.buena),
            },
            _ => (NADA, (t.sin_conexion, "")),
        };
        piezas::punto(ui, pos2(izq + 5.0, y), color);
        let escrito = texto(ui, pos2(izq + 18.0, y), Align2::LEFT_CENTER, que, letra(12.5), TEXTO);
        texto(ui, pos2(escrito.max.x + 8.0, y), Align2::LEFT_CENTER, nota, letra(12.5), SUAVE);
        if piezas::enlace(ui, "celulares", pos2(der, y), Align2::RIGHT_CENTER, t.celulares) {
            self.ir(Sitio::Celulares);
        }
        caja
    }

    pub(super) fn lado(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let x = rect.min.x + 12.0..=rect.max.x - 12.0;
        let (izq, der) = (*x.start(), *x.end());

        // El celular, cómo llega su señal y con qué micrófono escucha.
        let usado = v.usado.as_ref().filter(|_| v.conexion == Conexion::Conectado);
        let alto = if usado.is_some() { 126.0 } else { 96.0 };
        let caja = self.tarjeta_celular(ui, rect, alto, t, v, momento);

        // El micrófono se elige en el celular: aquí solo se lee.
        if let Some((clase, respaldo, bluetooth)) = usado {
            raya(ui, x.clone(), caja.min.y + 96.0);
            let y = caja.min.y + 110.0;
            let titulo = texto(ui, pos2(izq, y), Align2::LEFT_CENTER, t.microfono, letra(12.5), SUAVE);
            let mut fin = der;
            if *respaldo {
                let nota = format!("· {}", t.de_respaldo);
                fin = texto(ui, pos2(fin, y), Align2::RIGHT_CENTER, &nota, letra(12.5), MEDIA).min.x - 4.0;
            }
            let cual = match clase {
                Clase::Celular => t.celular,
                Clase::Cable => t.con_cable,
                Clase::Bluetooth if bluetooth.is_empty() => t.audifonos_bt,
                Clase::Bluetooth => bluetooth,
            };
            // Un nombre largo se corta con puntos.
            let escrito = piezas::recortado(ui, cual, letra(12.5), TEXTO, fin - titulo.max.x - 10.0);
            let lugar = pos2(fin - escrito.size().x, y - escrito.size().y / 2.0);
            ui.painter().galley(lugar, escrito, TEXTO);
        }

        // Lo que hay que elegir en las aplicaciones.
        let caja = Rect::from_min_size(pos2(rect.min.x, caja.max.y + 8.0), vec2(rect.width(), 58.0));
        piezas::tarjeta(ui, caja);
        texto(ui, pos2(izq, caja.min.y + 19.0), Align2::LEFT_CENTER, t.en_apps, letra(12.5), SUAVE);
        let y = caja.min.y + 39.0;
        if v.cable {
            texto(ui, pos2(izq, y), Align2::LEFT_CENTER, CABLE_SALIDA, negrita(17.0), TEXTO);
            let copiado = self.copiado.is_some_and(|c| c.elapsed() < Duration::from_millis(1500));
            let que = if copiado { t.copiado } else { t.copiar };
            // «Copiado» solo si de verdad llegó al portapapeles.
            if plataforma::COPIA
                && piezas::enlace(ui, "copiar", pos2(der, y), Align2::RIGHT_CENTER, que)
                && plataforma::copiar(CABLE_SALIDA)
            {
                self.copiado = Some(Instant::now());
                // Para que la palabra vuelva sola.
                ui.ctx().request_repaint_after(Duration::from_millis(1600));
            }
        } else {
            texto(ui, pos2(izq, y), Align2::LEFT_CENTER, t.sin_cable, negrita(17.0), MEDIA);
        }

        // Con el aviso del cable no caben los ajustes: quedan en la tuerca.
        let caja = if v.por_cable {
            self.aviso_cable(ui, rect, caja.max.y + 8.0, t)
        } else {
            self.ajustes_a_mano(ui, rect, caja.max.y + 8.0, t)
        };
        // «Señal» lleva la misma columna, pero sin la tira.
        if self.pestana == Pestana::Voz {
            self.tira_de_musica(ui, rect, caja.max.y, t, v);
        }

        let zona = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 36.0), rect.max);
        if piezas::boton(ui, "otro", zona, t.otro, Tono::Normal) {
            self.fuente.ordenar(Orden::Invitar);
        }
    }

    /// Que Windows suena por el cable, y cómo arreglarlo. En `arriba`, a lo
    /// ancho de `rect`. Devuelve la tarjeta.
    pub(super) fn aviso_cable(&mut self, ui: &mut Ui, rect: Rect, arriba: f32, t: &Textos) -> Rect {
        let (titulo, explica, boton) = t.por_cable;
        let ancho = rect.width() - 24.0;
        let galera = piezas::galera_en(ui, explica, letra(12.0), MEDIA, ancho);
        let caja = Rect::from_min_size(pos2(rect.min.x, arriba), vec2(rect.width(), galera.size().y + 76.0));
        piezas::tarjeta(ui, caja);
        let izq = caja.min.x + 12.0;
        texto(ui, pos2(izq, caja.min.y + 17.0), Align2::LEFT_CENTER, titulo, negrita(12.5), MEDIA);
        ui.painter().galley(pos2(izq, caja.min.y + 30.0), galera, MEDIA);
        let zona = Rect::from_min_size(pos2(izq, caja.max.y - 40.0), vec2(ancho, 30.0));
        if piezas::boton(ui, "sonido", zona, boton, Tono::Normal) {
            super::guia::abrir_web("ms-settings:sound");
        }
        caja
    }

    /// Iniciar con Windows, la luz y el idioma. Devuelve la tarjeta.
    fn ajustes_a_mano(&mut self, ui: &mut Ui, rect: Rect, arriba: f32, t: &Textos) -> Rect {
        let x = rect.min.x + 12.0..=rect.max.x - 12.0;
        let (izq, der) = (*x.start(), *x.end());
        let caja = Rect::from_min_size(pos2(rect.min.x, arriba), vec2(rect.width(), 132.0));
        piezas::tarjeta(ui, caja);
        let fila = |i: usize| Rect::from_min_size(pos2(izq, caja.min.y + 44.0 * i as f32), vec2(der - izq, 44.0));
        for (i, nombre) in [t.inicio, t.luz, t.idioma].into_iter().enumerate() {
            let f = fila(i);
            if i > 0 {
                raya(ui, x.clone(), f.min.y);
            }
            texto(ui, f.left_center(), Align2::LEFT_CENTER, nombre, letra(13.5), TEXTO);
        }
        if piezas::interruptor(ui, "inicio", fila(0), self.inicio) {
            plataforma::iniciar_con_la_sesion(!self.inicio);
            // Se vuelve a leer: se enseña lo que quedó, no lo que se pidió.
            self.inicio = plataforma::inicia_con_la_sesion();
        }
        if piezas::interruptor(ui, "luz", fila(1), self.ajustes.luz) {
            self.guardar(Ajustes { luz: !self.ajustes.luz, ..self.ajustes });
        }
        let zona = Rect::from_min_size(pos2(der - 96.0, fila(2).center().y - 13.0), vec2(96.0, 26.0));
        let opciones = ["ES", "EN"].map(|texto| Opcion { texto, icono: None });
        let elegida = usize::from(self.ajustes.idioma == Idioma::En);
        if let Some(n) = piezas::selector(ui, "idioma", zona, &opciones, Some(elegida), true) {
            let idioma = if n == 0 { Idioma::Es } else { Idioma::En };
            self.guardar(Ajustes { idioma, ..self.ajustes });
        }
        caja
    }
}
