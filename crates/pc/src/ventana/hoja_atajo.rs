//! «Atajo de teclado»: la página y lo que hace el atajo al pulsarlo. Solo en
//! Windows.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};

use super::ajustes::Ajustes;
use super::hojas::{ANCHO, ARRIBA, MITAD, Mesa};
use super::piezas::{self, MEDIA, SUAVE, TEXTO, ancho_de, codigo, letra, negrita, texto, velo};
use super::sitios::{Hoja, Pagina};
use super::{CUADRO, Momento, Ventana};
use crate::atajo::{self, Cartel, Rechazo, Teclas};
use crate::motor::{Conexion, Orden};

/// Se están cambiando las teclas. Mientras, el atajo queda suelto para que no
/// salte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Eligiendo {
    /// `libre`: ya no queda abajo la tecla con la que se tocó «Cambiar».
    Esperando { libre: bool },
    /// Las pulsadas no valen; las de antes siguen guardadas.
    No(Teclas, Rechazo),
    /// Ya son las nuevas: se toman al soltarlas.
    Soltando,
}

impl Ventana {
    /// Lo que se atiende en cada pase: las teclas que se eligen y qué tiene
    /// que estar pidiendo Windows.
    pub(super) fn seguir_atajo(&mut self, ctx: &egui::Context) {
        let Some(reloj) = &self.reloj else { return };
        if self.eligiendo.is_some() {
            let en_la_pagina = self.pila.arriba() == Some(Pagina::Ajustes(Hoja::Atajo));
            let sin_foco = ctx.input(|i| i.viewport().focused == Some(false));
            if !en_la_pagina || self.escondida || sin_foco {
                self.eligiendo = None;
            }
        }
        // Al teclado solo se le pregunta mientras se eligen.
        let pulsada = self.eligiendo.and_then(|_| reloj.pulsada());
        match self.eligiendo {
            Some(Eligiendo::Esperando { libre: false }) if pulsada.is_none() => {
                self.eligiendo = Some(Eligiendo::Esperando { libre: true });
            }
            Some(Eligiendo::Esperando { libre: true }) => {
                if let Some(teclas) = pulsada {
                    match teclas.revisar(reloj.escribe(teclas)) {
                        Ok(()) => {
                            self.eligiendo = Some(Eligiendo::Soltando);
                            self.atajo_ocupado = false;
                            self.guardar(Ajustes { teclas, ..self.ajustes });
                        }
                        Err(por) => self.eligiendo = Some(Eligiendo::No(teclas, por)),
                    }
                }
            }
            Some(Eligiendo::Soltando) if pulsada.is_none() => self.eligiendo = None,
            _ => {}
        }
        if matches!(self.eligiendo, Some(Eligiendo::Esperando { .. } | Eligiendo::Soltando)) {
            ctx.request_repaint_after(CUADRO);
        }
        self.pedir_teclas();
    }

    /// Pide o suelta las teclas, si lo que toca cambió.
    fn pedir_teclas(&mut self) {
        let puesto = self.ajustes.atajo && !self.atajo_ocupado && self.eligiendo.is_none() && self.saliendo.is_none();
        let toca = puesto.then_some(self.ajustes.teclas);
        let Some(reloj) = self.reloj.as_ref().filter(|_| toca != self.atajo_puesto) else { return };
        if reloj.atajo(toca) {
            self.atajo_puesto = toca;
        } else {
            (self.atajo_puesto, self.atajo_ocupado) = (None, true);
        }
    }

    /// Se pulsó: alterna entre voz y silencio, como el menú, y lo cuenta.
    pub(super) fn atajo_pulsado(&mut self) {
        if self.saliendo.is_some() {
            return;
        }
        let (v, modo) = (self.fuente.vista(), self.fuente.mezcla().modo());
        let manda = Momento::de(&v, modo, false).manda();
        let conectado = v.conexion == Conexion::Conectado;
        let Some((pedido, cartel)) = atajo::al_pulsar(conectado, v.mic, modo, manda) else { return };
        if let Some(modo) = pedido {
            self.fuente.ordenar(Orden::Modo(modo));
        }
        let Some(reloj) = &self.reloj else { return };
        // El único sitio donde se decide si sale el cartelito. Con la isla a la
        // vista no: ya lo enseña ella. Salvo que haya que encenderlo en el
        // celular: ahí no cambia nada que ella pueda enseñar.
        if self.ajustes.cartel && (cartel == Cartel::Encender || !reloj.isla_a_la_vista()) {
            let textos = self.ajustes.idioma.textos().hojas.cartel;
            let cual = match cartel {
                Cartel::Silencio => 0,
                Cartel::Oyen => 1,
                Cartel::Encender => 2,
            };
            reloj.cartel(cartel, textos[cual]);
        }
        if self.ajustes.tono {
            reloj.tono(cartel);
        }
    }

    pub(super) fn hoja_atajo(&mut self, m: &Mesa) {
        let (h, a) = (m.t.hojas, self.ajustes);
        let en = m.cuerpo.min + vec2(4.0, 179.0);
        texto(m.ui, en, Align2::LEFT_CENTER, h.callarte, negrita(13.0), TEXTO);

        let caja = m.tarjeta(0.0, ARRIBA, ANCHO, 112.0);
        let medio = caja.center().y;
        let puesto = a.atajo && !self.atajo_ocupado && !matches!(self.eligiendo, Some(Eligiendo::No(..)));
        let (dice, color, teclas) = match self.eligiendo {
            Some(Eligiendo::Esperando { .. }) => (h.elige_teclas.to_string(), SUAVE, None),
            Some(Eligiendo::No(t, Rechazo::Sola)) => (h.sola.to_string(), MEDIA, Some(t)),
            Some(Eligiendo::No(t, Rechazo::Escribe(c))) => (h.escribe.replace("{}", &c.to_string()), MEDIA, Some(t)),
            _ if a.atajo && self.atajo_ocupado => (h.choca.to_string(), MEDIA, Some(a.teclas)),
            _ => (h.silenciar.1.to_string(), SUAVE, Some(a.teclas)),
        };
        texto(m.ui, pos2(caja.min.x + 16.0, medio - 9.0), Align2::LEFT_CENTER, h.silenciar.0, letra(13.5), TEXTO);
        texto(m.ui, pos2(caja.min.x + 16.0, medio + 10.0), Align2::LEFT_CENTER, &dice, letra(12.0), color);
        if m.interruptor("atajo", caja, 56.0, puesto) {
            self.encender_atajo(!puesto);
        }

        let espera = matches!(self.eligiendo, Some(Eligiendo::Esperando { .. }));
        let dicho = if espera { h.cancelar } else { h.cambiar };
        let ancho = ancho_de(m.ui, dicho, letra(13.0)) + 32.0;
        // Antes del interruptor, con 16 entre cada cosa.
        let der = caja.max.x - 16.0 - 36.0 - 16.0;
        let boton = Rect::from_min_size(pos2(der - ancho, medio - 16.0), vec2(ancho, 32.0));
        if piezas::boton_chico(m.ui, "cambiar", boton, dicho, false, None, 8) {
            self.eligiendo = (!espera).then_some(Eligiendo::Esperando { libre: false });
        }
        let der = boton.min.x - 16.0;
        match teclas {
            Some(t) => dibujar_teclas(m, t, pos2(der, medio)),
            None => {
                texto(m.ui, pos2(der, medio), Align2::RIGHT_CENTER, h.esperando, letra(12.5), SUAVE);
            }
        }

        let y = ARRIBA + 120.0;
        let caja = m.tarjeta(0.0, y, MITAD, 116.0);
        m.nombre(caja, 48.0, h.en_pantalla.0);
        m.nota(caja, 16.0, 68.0, 290.0, h.en_pantalla.1);
        if m.interruptor("en-pantalla", caja, 58.0, a.cartel) {
            self.guardar(Ajustes { cartel: !a.cartel, ..a });
        }
        let caja = m.tarjeta(MITAD + 8.0, y, MITAD, 116.0);
        m.nombre(caja, 48.0, h.con_tono.0);
        m.nota(caja, 16.0, 68.0, 290.0, h.con_tono.1);
        if m.interruptor("con-tono", caja, 58.0, a.tono) {
            self.guardar(Ajustes { tono: !a.tono, ..a });
        }
    }

    /// El interruptor. Con unas teclas que escriben no se enciende.
    fn encender_atajo(&mut self, si: bool) {
        (self.eligiendo, self.atajo_ocupado) = (None, false);
        let teclas = self.ajustes.teclas;
        let escribe = self.reloj.as_ref().and_then(|r| r.escribe(teclas));
        match teclas.revisar(escribe) {
            Err(por) if si => self.eligiendo = Some(Eligiendo::No(teclas, por)),
            _ => self.guardar(Ajustes { atajo: si, ..self.ajustes }),
        }
        self.pedir_teclas();
    }
}

/// Las teclas dibujadas, con «+» entre ellas, acabando en `fin`.
fn dibujar_teclas(m: &Mesa, teclas: Teclas, fin: egui::Pos2) {
    let fuente = codigo(12.0);
    let mut x = fin.x;
    for (i, nombre) in teclas.nombres().iter().rev().enumerate() {
        if i > 0 {
            texto(m.ui, pos2(x - 6.0, fin.y), Align2::RIGHT_CENTER, "+", letra(12.5), SUAVE);
            x -= 6.0 + ancho_de(m.ui, "+", letra(12.5)) + 6.0;
        }
        let ancho = (ancho_de(m.ui, nombre, fuente.clone()) + 16.0).max(32.0);
        let caja = Rect::from_min_max(pos2(x - ancho, fin.y - 14.0), pos2(x, fin.y + 14.0));
        let redonda = CornerRadius::same(6);
        let sombra = Color32::from_rgb(0x1a, 0x1a, 0x1a);
        m.ui.painter().rect_filled(caja.translate(vec2(0.0, 2.0)), redonda, sombra);
        let filo = Stroke::new(1.0, velo(0.1));
        m.ui.painter().rect(caja, redonda, Color32::from_rgb(0x3a, 0x3a, 0x3a), filo, StrokeKind::Inside);
        texto(m.ui, caja.center(), Align2::CENTER_CENTER, nombre, fuente.clone(), TEXTO);
        x -= ancho;
    }
}
