//! «Atajo de teclado»: la página, con sus dos combinaciones, y lo que hace la
//! del silencio al pulsarla. Solo en Windows.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};

use super::ajustes::Ajustes;
use super::hojas::{ANCHO, ARRIBA, MITAD, Mesa};
use super::piezas::{self, MEDIA, SUAVE, TEXTO, ancho_de, codigo, letra, negrita, texto, velo};
use super::sitios::{Hoja, Pagina};
use super::{CUADRO, Momento, Ventana};
use crate::atajo::{self, Cartel, Cual, Rechazo, Teclas};
use crate::motor::{Conexion, Orden};

/// Se están cambiando las teclas. Mientras, los dos atajos quedan sueltos para
/// que no salten.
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
            Some((cual, Eligiendo::Esperando { libre: false })) if pulsada.is_none() => {
                self.eligiendo = Some((cual, Eligiendo::Esperando { libre: true }));
            }
            Some((cual, Eligiendo::Esperando { libre: true })) => {
                if let Some(teclas) = pulsada {
                    match self.revisar_teclas(cual, teclas) {
                        Ok(()) => {
                            self.eligiendo = Some((cual, Eligiendo::Soltando));
                            self.atajo_ocupado[cual.lugar()] = false;
                            // Las de enviar se encienden solas al elegirlas.
                            let si = cual == Cual::Enviar || self.ajustes.atajo;
                            self.guardar(self.ajustes.con(cual, si, teclas));
                        }
                        Err(por) => self.eligiendo = Some((cual, Eligiendo::No(teclas, por))),
                    }
                }
            }
            Some((_, Eligiendo::Soltando)) if pulsada.is_none() => self.eligiendo = None,
            _ => {}
        }
        if matches!(self.eligiendo, Some((_, Eligiendo::Esperando { .. } | Eligiendo::Soltando))) {
            ctx.request_repaint_after(CUADRO);
        }
        self.pedir_teclas();
    }

    /// Pide o suelta las teclas de cada uno, si lo que toca cambió.
    fn pedir_teclas(&mut self) {
        let suelto = self.eligiendo.is_some() || self.saliendo.is_some();
        for cual in Cual::TODAS {
            let (n, (encendido, teclas)) = (cual.lugar(), self.ajustes.de(cual));
            let toca = teclas.filter(|_| encendido && !self.atajo_ocupado[n] && !suelto);
            let Some(reloj) = self.reloj.as_ref().filter(|_| toca != self.atajo_puesto[n]) else { continue };
            if reloj.atajo(cual, toca) {
                self.atajo_puesto[n] = toca;
            } else {
                (self.atajo_puesto[n], self.atajo_ocupado[n]) = (None, true);
            }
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
                Cartel::Envio { .. } => return,
            };
            reloj.cartel(cartel, textos[cual]);
        }
        if self.ajustes.tono {
            reloj.tono(cartel);
        }
    }

    pub(super) fn hoja_atajo(&mut self, m: &Mesa) {
        let h = m.t.hojas;
        let en = m.cuerpo.min + vec2(4.0, 179.0);
        texto(m.ui, en, Align2::LEFT_CENTER, h.sin_buscar, negrita(13.0), TEXTO);

        let caja = m.tarjeta(0.0, ARRIBA, ANCHO, 136.0);
        self.fila_atajo(m, caja, 34.0, Cual::Silencio);
        piezas::raya(m.ui, caja.min.x + 16.0..=caja.max.x - 16.0, caja.min.y + 68.0);
        self.fila_atajo(m, caja, 102.0, Cual::Enviar);

        let (a, y) = (self.ajustes, ARRIBA + 144.0);
        let caja = m.tarjeta(0.0, y, MITAD, 92.0);
        m.nombre(caja, 37.0, h.en_pantalla.0);
        m.nota(caja, 16.0, 56.0, 290.0, h.en_pantalla.1);
        if m.interruptor("en-pantalla", caja, 46.0, a.cartel) {
            self.guardar(Ajustes { cartel: !a.cartel, ..a });
        }
        let caja = m.tarjeta(MITAD + 8.0, y, MITAD, 92.0);
        m.nombre(caja, 37.0, h.con_tono.0);
        m.nota(caja, 16.0, 56.0, 290.0, h.con_tono.1);
        if m.interruptor("con-tono", caja, 46.0, a.tono) {
            self.guardar(Ajustes { tono: !a.tono, ..a });
        }
    }

    /// La fila de una combinación. `medio`: su centro, desde lo alto de `caja`.
    fn fila_atajo(&mut self, m: &Mesa, caja: Rect, medio: f32, cual: Cual) {
        let h = m.t.hojas;
        let ((nombre, nota), llave, cambiar) = match cual {
            Cual::Silencio => (h.silenciar, "atajo", "cambiar"),
            Cual::Enviar => (h.enviar, "atajo-enviar", "cambiar-enviar"),
        };
        let (encendido, guardadas) = self.ajustes.de(cual);
        let ocupado = encendido && self.atajo_ocupado[cual.lugar()];
        let eligiendo = self.eligiendo.filter(|e| e.0 == cual).map(|e| e.1);
        let puesto = encendido && !ocupado && !matches!(eligiendo, Some(Eligiendo::No(..)));
        let (dice, color, teclas) = match eligiendo {
            Some(Eligiendo::Esperando { .. }) => (h.elige_teclas.to_string(), SUAVE, None),
            Some(Eligiendo::No(t, por)) => {
                let dice = match por {
                    Rechazo::Sola => h.sola.to_string(),
                    Rechazo::Escribe(c) => h.escribe.replace("{}", &c.to_string()),
                    Rechazo::DeTodos => h.choca.to_string(),
                    Rechazo::Repetida if cual == Cual::Enviar => h.ya_silencian.to_string(),
                    Rechazo::Repetida => h.ya_envian.to_string(),
                };
                (dice, MEDIA, Some(t))
            }
            _ if ocupado => (h.choca.to_string(), MEDIA, guardadas),
            _ => (nota.to_string(), SUAVE, guardadas),
        };
        let y = caja.min.y + medio;
        texto(m.ui, pos2(caja.min.x + 16.0, y - 9.0), Align2::LEFT_CENTER, nombre, letra(13.5), TEXTO);
        if m.interruptor(llave, caja, medio, puesto) {
            self.encender_atajo(cual, !puesto);
        }

        let espera = matches!(eligiendo, Some(Eligiendo::Esperando { .. }));
        let (dicho, sin) = match teclas {
            _ if espera => (h.cancelar, h.esperando),
            None => (h.elegir, h.sin_teclas),
            Some(_) => (h.cambiar, ""),
        };
        let ancho = ancho_de(m.ui, dicho, letra(13.0)) + 32.0;
        // Antes del interruptor, con 16 entre cada cosa.
        let der = caja.max.x - 16.0 - 36.0 - 16.0;
        let boton = Rect::from_min_size(pos2(der - ancho, y - 16.0), vec2(ancho, 32.0));
        if piezas::boton_chico(m.ui, cambiar, boton, dicho, false, None, 8) {
            self.eligiendo = (!espera).then_some((cual, Eligiendo::Esperando { libre: false }));
        }
        let der = boton.min.x - 16.0;
        let izq = match teclas {
            Some(t) => dibujar_teclas(m, t, pos2(der, y)),
            None => texto(m.ui, pos2(der, y), Align2::RIGHT_CENTER, sin, letra(12.5), SUAVE).min.x,
        };
        // Con una letra grande, el aviso se corta antes de llegar a las teclas.
        let x = caja.min.x + 16.0;
        let escrito = piezas::recortado(m.ui, &dice, letra(12.0), color, izq - 8.0 - x);
        m.ui.painter().galley(pos2(x, y + 10.0 - escrito.size().y / 2.0), escrito, color);
    }

    /// Si esas teclas valen para `cual`. Las de copiar, cortar y pegar se miran
    /// aquí y no en `Teclas`: unas guardadas de antes no se pierden al abrir.
    fn revisar_teclas(&self, cual: Cual, teclas: Teclas) -> Result<(), Rechazo> {
        teclas.revisar(self.reloj.as_ref().and_then(|r| r.escribe(teclas)))?;
        let solo_ctrl = teclas.ctrl && !(teclas.alt || teclas.shift || teclas.win);
        if solo_ctrl && b"CVX".map(u16::from).contains(&teclas.tecla) {
            return Err(Rechazo::DeTodos);
        }
        if self.ajustes.de(cual.otra()) == (true, Some(teclas)) {
            return Err(Rechazo::Repetida);
        }
        Ok(())
    }

    /// El interruptor. Con unas teclas que no valen no se enciende, y sin
    /// ninguna se empieza por elegirlas.
    fn encender_atajo(&mut self, cual: Cual, si: bool) {
        self.eligiendo = None;
        self.atajo_ocupado[cual.lugar()] = false;
        let Some(teclas) = self.ajustes.de(cual).1 else {
            self.eligiendo = Some((cual, Eligiendo::Esperando { libre: false }));
            return;
        };
        match self.revisar_teclas(cual, teclas) {
            Err(por) if si => self.eligiendo = Some((cual, Eligiendo::No(teclas, por))),
            _ => self.guardar(self.ajustes.con(cual, si, teclas)),
        }
        self.pedir_teclas();
    }
}

/// Las teclas dibujadas, con «+» entre ellas, acabando en `fin`. Devuelve dónde
/// empiezan.
fn dibujar_teclas(m: &Mesa, teclas: Teclas, fin: egui::Pos2) -> f32 {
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
    x
}
