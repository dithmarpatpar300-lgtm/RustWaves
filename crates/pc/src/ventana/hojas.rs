//! «Ajustes»: la onda arriba y, debajo, la portada o una de sus páginas. Aquí
//! va la portada y lo que las páginas tienen en común.

use eframe::egui::{Align, Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::identidad::Huella;
use enlace::voz::{Campos, Efecto, Voz as AjustesVoz};
use novedad::Version;

use super::deshacer::Deshacer;
use super::guia_textos::Paso;
use super::piezas::{self, Icono, SUAVE, TEXTO, VOZ, letra, negrita, texto, velo};
use super::sitios::{Hoja, Pagina};
use super::textos::Textos;
use super::{Momento, Ventana};
use crate::motor::{Conexion, Orden, Vista};

/// Dónde empieza lo de debajo del rótulo, y lo que miden las tarjetas.
pub(super) const ARRIBA: f32 = 196.0;
pub(super) const MITAD: f32 = 372.0;
pub(super) const ANCHO: f32 = 752.0;
const NOMBRE: Color32 = Color32::from_rgb(0xcf, 0xcf, 0xcf);
const NOTA_ELEGIDA: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);

/// Lo que cambia en la voz y qué campos son.
pub(super) type Cambio = Option<(AjustesVoz, Campos)>;

/// Con lo que se dibuja cada página.
pub(super) struct Mesa<'a> {
    pub(super) ui: &'a Ui,
    pub(super) cuerpo: Rect,
    pub(super) t: &'a Textos,
    pub(super) v: &'a Vista,
    pub(super) voz: AjustesVoz,
    pub(super) elegido: Option<Huella>,
    pub(super) en_linea: bool,
}

impl Mesa<'_> {
    pub(super) fn en(&self, x: f32, y: f32, ancho: f32, alto: f32) -> Rect {
        Rect::from_min_size(self.cuerpo.min + vec2(x, y), vec2(ancho, alto))
    }

    /// Una tarjeta y su rectángulo.
    pub(super) fn tarjeta(&self, x: f32, y: f32, ancho: f32, alto: f32) -> Rect {
        let rect = self.en(x, y, ancho, alto);
        piezas::tarjeta(self.ui, rect);
        rect
    }

    /// El nombre de un ajuste, con su centro a `y` de lo alto de `caja`.
    pub(super) fn nombre(&self, caja: Rect, y: f32, que: &str) -> Rect {
        texto(self.ui, caja.min + vec2(16.0, y), Align2::LEFT_CENTER, que, letra(13.5), TEXTO)
    }

    /// Lo que explica, con el centro de su primera línea a `y`.
    pub(super) fn nota(&self, caja: Rect, x: f32, y: f32, ancho: f32, que: &str) {
        let en = caja.min + vec2(x, y - 8.0);
        piezas::lineas(self.ui, en, ancho, que, (letra(12.0), 16.0), SUAVE, Align::Min);
    }

    /// Algo que se enciende o se apaga. `medio`: el centro de su interruptor.
    pub(super) fn interruptor(&self, id: &str, caja: Rect, medio: f32, puesto: bool) -> bool {
        let fila = Rect::from_min_size(caja.min + vec2(16.0, medio - 14.0), vec2(caja.width() - 32.0, 28.0));
        piezas::interruptor(self.ui, id, fila, puesto)
    }

    /// Un ajuste de 0 a 100, con su valor a la derecha y su explicación.
    pub(super) fn nivel(&self, id: &str, caja: Rect, nombre: &str, valor: u8, nota: &str) -> Option<u8> {
        self.nombre(caja, 25.5, nombre);
        let en = pos2(caja.max.x - 16.0, caja.min.y + 26.0);
        texto(self.ui, en, Align2::RIGHT_CENTER, &format!("{valor}%"), letra(12.0), SUAVE);
        self.nota(caja, 16.0, 71.0, caja.width() - 32.0, nota);
        let via = Rect::from_min_size(caja.min + vec2(16.0, 38.0), vec2(caja.width() - 32.0, 18.0));
        piezas::deslizante(self.ui, id, via, valor, true)
    }

    /// Un selector con las opciones de `textos`; se pueden tocar las `cuales`.
    pub(super) fn selector(
        &self,
        id: &str,
        zona: Rect,
        textos: &[&str],
        elegida: usize,
        activo: bool,
        cuales: std::ops::Range<usize>,
    ) -> Option<usize> {
        let opciones: Vec<_> = textos.iter().map(|texto| piezas::Opcion { texto, icono: None }).collect();
        piezas::selector_de(self.ui, id, zona, &opciones, activo.then_some(elegida), activo, cuales)
    }

    /// De qué trata la página y a quién le cambia. Devuelve el hueco que queda
    /// entre las dos cosas.
    pub(super) fn rotulo(&self, y: f32, que: &str, icono: Icono, alcance: &str) -> (f32, f32) {
        let en = self.cuerpo.min + vec2(0.0, y + 11.0);
        let dicho = texto(self.ui, en + vec2(4.0, 0.0), Align2::LEFT_CENTER, que, negrita(13.0), TEXTO);
        let der = pos2(self.cuerpo.max.x - 4.0, en.y - 0.5);
        let escrito = texto(self.ui, der, Align2::RIGHT_CENTER, alcance, letra(12.0), SUAVE);
        piezas::icono(self.ui, icono, pos2(escrito.min.x - 13.0, der.y), 14.0, SUAVE);
        (dicho.max.x, escrito.min.x - 20.0)
    }

    /// El rótulo de lo que se guarda en el celular.
    pub(super) fn rotulo_de_voz(&self, que: &str) -> (f32, f32) {
        let t = self.t;
        let alcance = match self.elegido.filter(|_| !self.en_linea) {
            Some(h) => {
                // El nombre lo pone cada quien: uno largo se corta.
                let nombre: String = self.v.nombre_de(&h).chars().take(24).collect();
                format!("{}{nombre}{}", t.llega.0, t.llega.1)
            }
            None => t.tambien.to_string(),
        };
        self.rotulo(168.0, que, Icono::Compartido, &alcance)
    }

    pub(super) fn rotulo_de_pc(&self, y: f32, que: &str) {
        self.rotulo(y, que, Icono::Pantalla, self.t.solo_pc);
    }

    /// Una opción con su explicación. Devuelve si se tocó.
    pub(super) fn opcion(&self, id: &str, caja: Rect, (nombre, nota): Paso, elegida: bool, dibujo: bool) -> bool {
        let ui = self.ui;
        let (tocado, encima) = piezas::zona(ui, id, caja);
        let (fondo, borde) = if elegida {
            (velo(0.1), Color32::from_rgb(0x8a, 0x8a, 0x8a))
        } else {
            (velo(if encima { 0.09 } else { 0.045 }), piezas::FILO)
        };
        ui.painter().rect(caja, CornerRadius::same(8), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
        piezas::aro(ui, id, caja, 8);
        let y = caja.min.y + if dibujo { 151.0 } else { 26.5 };
        texto(ui, pos2(caja.min.x + 16.0, y), Align2::LEFT_CENTER, nombre, negrita(14.0), TEXTO);
        let aro = pos2(caja.max.x - 24.0, y);
        if elegida {
            ui.painter().circle_stroke(aro, 3.0, Stroke::new(5.0, Color32::from_rgb(0xf2, 0xf2, 0xf2)));
        } else {
            ui.painter().circle_stroke(aro, 6.5, Stroke::new(1.5, Color32::from_rgb(0x66, 0x66, 0x66)));
        }
        let color = if elegida { NOTA_ELEGIDA } else { SUAVE };
        let en = pos2(caja.min.x + 16.0, y + 18.0);
        piezas::lineas(ui, en, caja.width() - 32.0, nota, (letra(12.5), 17.0), color, Align::Min);
        tocado && !elegida
    }

    /// Tres opciones a lo ancho.
    pub(super) fn tres(&self, id: &str, lista: [Paso; 3], elegida: usize) -> Option<usize> {
        let ancho = (ANCHO - 16.0) / 3.0;
        let mut tocada = None;
        for (i, que) in lista.into_iter().enumerate() {
            let caja = self.en((ancho + 8.0) * i as f32, ARRIBA, ancho, 114.0);
            if self.opcion(&format!("{id}{i}"), caja, que, i == elegida, false) {
                tocada = Some(i);
            }
        }
        tocada
    }
}

/// Si el elegido es el que está conectado.
pub(super) fn en_linea(v: &Vista, elegido: Option<Huella>) -> bool {
    elegido.is_some() && v.huella == elegido && v.conexion == Conexion::Conectado
}

impl Ventana {
    /// La voz del celular elegido: del conectado manda la mezcla, que es lo que
    /// está sonando.
    fn voz_de(&self, v: &Vista, elegido: Option<Huella>, en_linea: bool) -> AjustesVoz {
        match elegido {
            Some(_) if en_linea => self.fuente.mezcla().voz(),
            Some(h) => v.fichas.get(&h).map(|f| f.voz).unwrap_or_default(),
            None => AjustesVoz::default(),
        }
    }

    /// Una página de «Ajustes». `ui` lleva lo que se ve de ella; la onda se
    /// dibuja aparte, entera.
    pub(super) fn hoja(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento, hoja: Hoja) {
        let elegido = self.elegido(v);
        let en_linea = en_linea(v, elegido);
        let guardada = self.voz_de(v, elegido, en_linea);
        // Se enseña lo que de verdad se le hace a la voz.
        let voz = guardada.protegida();
        self.deshacer = self.deshacer.filter(|d| d.vale(elegido, en_linea, guardada));

        let limite = if hoja == Hoja::Ruido { voz.ruido } else { 0 };
        let viaja = self.transito.onda(ui.ctx()).unwrap_or(1.0);
        self.banda_suya(ui, cuerpo, t, v, momento, limite, viaja);

        let sitio = Rect::from_min_max(cuerpo.min + vec2(0.0, 168.0), cuerpo.max);
        self.transito.ficha(ui, sitio);
        let mut ui = ui.new_child(eframe::egui::UiBuilder::new().max_rect(cuerpo));
        ui.multiply_opacity(self.transito.pagina(ui.ctx()));
        let mesa = Mesa { ui: &ui, cuerpo, t, v, voz, elegido, en_linea };
        // Sin celular no hay de quién guardar ajustes de voz.
        let de_voz = !matches!(hoja, Hoja::Portada | Hoja::Ventana | Hoja::Atajo);
        if de_voz && elegido.is_none() {
            let caja = mesa.tarjeta(0.0, 168.0, ANCHO, 264.0);
            texto(&ui, caja.center(), Align2::CENTER_CENTER, t.sin_cel, letra(13.0), SUAVE);
            return;
        }
        let cambio = match hoja {
            Hoja::Portada => {
                self.portada(&mesa);
                None
            }
            Hoja::Voz => self.hoja_voz(&mesa),
            Hoja::Ruido => self.hoja_ruido(&mesa),
            Hoja::Fino => mesa.fino(),
            Hoja::Efectos => mesa.efectos(),
            Hoja::Conexion => mesa.conexion(),
            Hoja::Ventana => {
                self.hoja_ventana(&mesa);
                None
            }
            Hoja::Atajo => {
                self.hoja_atajo(&mesa);
                None
            }
        };
        if let (Some(huella), Some((pedida, campos))) = (elegido, cambio) {
            // Mover otra cosa olvida lo que se podía deshacer.
            self.deshacer = Deshacer::de(huella, guardada, pedida, campos).filter(|_| en_linea);
            self.fuente.ordenar(Orden::Ajustar(huella, pedida, campos));
        }
    }

    /// La portada: a dónde se puede ir y cómo está cada cosa.
    fn portada(&mut self, m: &Mesa) {
        let (t, h, voz) = (m.t, m.t.hojas, &m.voz);
        m.rotulo_de_voz(h.tu_voz);
        let ruido = match voz.ruido {
            _ if voz.limpiar => h.mientras_a.into(),
            0 => h.sin_quitar.into(),
            n => format!("{} {n}%", h.limite),
        };
        let efecto = if voz.efecto == Efecto::Ninguno { h.sin_efecto } else { h.efectos[voz.efecto as usize].0 };
        let calidad = h.calidad_a.replace("{}", &h.calidades[voz.calidad as usize].0.to_lowercase());
        let estados = [
            (Hoja::Voz, Icono::Microfono, format!("{} · {} {}%", h.perfiles[voz.perfil as usize].0, h.volumen_a, voz.volumen)),
            (Hoja::Ruido, Icono::Ruido, ruido),
            (Hoja::Efectos, Icono::Efecto, efecto.into()),
            (Hoja::Conexion, Icono::Conexion, format!("{} · {calidad}", h.respuestas[voz.respuesta as usize].0)),
        ];
        let mut abrir = None;
        for (i, (hoja, icono, como)) in estados.into_iter().enumerate() {
            let caja = m.en(190.0 * i as f32, ARRIBA, 182.0, 116.0);
            // Sin celular no hay nada que contar.
            let como = if m.elegido.is_some() { como.as_str() } else { "—" };
            let vuelve = self.transito.vuelve(m.ui.ctx(), hoja);
            if ficha(m.ui, caja, icono, h.nombre(hoja), (como, false), vuelve) {
                abrir = Some(Pagina::Ajustes(hoja));
            }
            self.transito.anotar_ficha(hoja, caja);
        }

        m.rotulo_de_pc(328.0, "RustWaves");
        // En Windows son tres: en medio va el atajo, y las demás se estrechan.
        let atajo = cfg!(windows);
        let ancho = if atajo { (ANCHO - 16.0) / 3.0 } else { MITAD };
        let caja = m.en(0.0, 356.0, ancho, 76.0);
        let como = if atajo {
            h.lengua.to_string()
        } else {
            format!("{} · {}", h.lengua, h.se_abre[usize::from(!self.inicio)])
        };
        let vuelve = self.transito.vuelve(m.ui.ctx(), Hoja::Ventana);
        if ficha(m.ui, caja, Icono::Idioma, h.nombre(Hoja::Ventana), (&como, false), vuelve) {
            abrir = Some(Pagina::Ajustes(Hoja::Ventana));
        }
        self.transito.anotar_ficha(Hoja::Ventana, caja);
        if atajo {
            let caja = m.en(ancho + 8.0, 356.0, ancho, 76.0);
            let como = if self.ajustes.atajo && !self.atajo_ocupado {
                self.ajustes.teclas.nombres().join(" + ")
            } else {
                h.apagado.into()
            };
            let vuelve = self.transito.vuelve(m.ui.ctx(), Hoja::Atajo);
            if ficha(m.ui, caja, Icono::Teclado, h.nombre(Hoja::Atajo), (&como, false), vuelve) {
                abrir = Some(Pagina::Ajustes(Hoja::Atajo));
            }
            self.transito.anotar_ficha(Hoja::Atajo, caja);
        }
        let caja = m.en(ANCHO - ancho, 356.0, ancho, 76.0);
        let nueva = self.version_nueva();
        let como = match nueva {
            Some(version) => format!("{} {version}", t.novedad.hay),
            None => format!("{} {}", t.version, Version::ESTA),
        };
        if ficha(m.ui, caja, Icono::Info, t.guia.acerca, (&como, nueva.is_some()), 0.0) {
            abrir = Some(Pagina::Acerca);
        }
        if let Some(pagina) = abrir {
            self.abrir_pagina(pagina);
        }
    }
}

/// Una entrada de la portada: alta, con el dibujo encima, o ancha, con él al
/// lado. Con `nuevo` lleva el punto naranja. Devuelve si se tocó.
fn ficha(ui: &Ui, caja: Rect, icono: Icono, nombre: &str, (como, nuevo): (&str, bool), vuelve: f32) -> bool {
    let (tocado, encima) = piezas::zona(ui, nombre, caja);
    let ancha = caja.width() > 200.0;
    let fondo = velo((if encima { 0.09f32 } else { 0.045 }).max(0.045 + 0.09 * vuelve));
    let borde = Stroke::new(1.0, piezas::FILO);
    ui.painter().rect(caja, CornerRadius::same(8), fondo, borde, StrokeKind::Inside);
    piezas::aro(ui, nombre, caja, 8);
    let en = |x: f32, y: f32| caja.min + vec2(x, y);
    let (dibujo, x, y, sigue) = if ancha { (38.0, 56.0, 28.0, 38.0) } else { (28.0, 16.0, 71.5, 25.5) };
    piezas::icono(ui, icono, en(28.0, dibujo), 24.0, NOMBRE);
    piezas::icono(ui, Icono::Seguir, pos2(caja.max.x - 23.0, caja.min.y + sigue), 16.0, Color32::from_rgb(0x8a, 0x8a, 0x8a));
    texto(ui, en(x, y), Align2::LEFT_CENTER, nombre, negrita(14.0), TEXTO);
    let (x, color) = if nuevo {
        ui.painter().circle_filled(en(x + 3.5, y + 22.0), 3.5, VOZ);
        (x + 14.0, TEXTO)
    } else {
        (x, SUAVE)
    };
    texto(ui, en(x, y + 22.0), Align2::LEFT_CENTER, como, letra(12.0), color);
    tocado
}
