//! Las teclas de enviar lo copiado: traen la ventana con lo que va a salir, la dejan
//! otra vez como estaba y dicen cómo fue. Solo piden mirarlo: enviarlo es de la caja
//! de siempre.

use eframe::egui::{Context, ViewportCommand};
use enlace::archivos::Oferta;
use enlace::envios::Fase;

use super::enviar::{Quien, Renglon, cartel_de, como_acabo, de_envio, de_fuera, de_no_salio, de_no_sale};
use super::{CUADRO, Ventana, piezas};
use crate::atajo::Teclas;
use crate::envio::{EnMarcha, Fuera, Pide, PorQue};
use crate::motor::Vista;

/// Intro, Esc y Espacio, con el número de Windows: con las que se contesta la caja.
const DE_CONTESTAR: [u16; 3] = [0x0D, 0x1B, 0x20];

/// Cómo estaba la ventana, para dejarla igual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Antes {
    ALaVista,
    Minimizada,
    Escondida,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paso {
    /// La caja está por salir, o a la vista. Que no haya nada que enseñar no la acaba:
    /// el motor puede tardar en atender lo que se le pidió.
    Caja,
    /// Contestó: falta que suelte Intro o Esc. `desde`: el último envío que había;
    /// `None`, canceló.
    Yendose { desde: Option<u32> },
    /// Salió: falta decir cómo fue. Es suyo el envío con número mayor que ese.
    Saliendo { desde: u32 },
}

/// Desde que se pulsan las teclas hasta que se dice cómo fue.
#[derive(Debug, Clone, Copy)]
pub(super) struct Llamada {
    antes: Antes,
    paso: Paso,
}

impl Llamada {
    /// La persona abrió la ventana por su cuenta: ya no se esconde sola.
    pub(super) fn se_queda(&mut self) {
        self.antes = Antes::ALaVista;
    }
}

impl Ventana {
    /// Se pulsaron las teclas.
    pub(super) fn enviar_con_teclas(&mut self, ctx: &Context) {
        if self.saliendo.is_some() {
            return;
        }
        // Unas teclas con Intro o Espacio no contestan la caja que ya hubiera.
        self.aquietar();
        let (v, idioma) = (self.fuente.vista(), self.ajustes.idioma);
        // Lo que ya se pregunta va primero.
        if self.pregunta_otra_cosa(&v) || v.envio.preparando {
            return self.traer(ctx);
        }
        let hay = self.reloj.as_ref().is_some_and(|r| r.hay_copiado());
        let no = match v.envio.no_se_puede {
            Some(por) => Some(de_no_sale(Quien::Aviso, por, &v.envio, idioma)),
            None if !hay => de_fuera(&[Fuera { nombre: String::new(), por: PorQue::NadaCopiado }], idioma),
            None => None,
        };
        if let Some(no) = no {
            return self.decir(&no);
        }
        let ahora = if self.escondida {
            Antes::Escondida
        } else if ctx.input(|i| i.viewport().minimized) == Some(true) {
            Antes::Minimizada
        } else {
            Antes::ALaVista
        };
        let no_salia = v.envio.lista.as_ref().is_some_and(|l| l.oferta.is_none());
        let antes = match self.llamada {
            // Dos veces seguidas: la trajo la primera. Con lo que no podía salir, se quedó.
            Some(Llamada { antes, paso: Paso::Caja }) if ahora == Antes::ALaVista && !no_salia => antes,
            _ => ahora,
        };
        // Esa lista quedaría encima de la caja.
        self.eligiendo_salida = false;
        // Ya se dijo cómo acabó: junto a la caja nueva parecería que habla de ella.
        if let Some(e) = v.envio.envio.as_ref().filter(|e| self.dicho == Some(e.envio.n)) {
            self.pide(Pide::Visto(e.envio.n));
        }
        self.mandar(Pide::LoCopiado);
        self.llamada = Some(Llamada { antes, paso: Paso::Caja });
        self.traer(ctx);
    }

    fn traer(&mut self, ctx: &Context) {
        if let Some(reloj) = self.reloj.as_ref().filter(|_| ctx.input(|i| i.viewport().focused) != Some(true)) {
            reloj.al_frente();
        }
        // Las teclas las recibió Windows: la ventana no sabe que se usa el teclado.
        piezas::anotar_teclado(ctx, true);
        self.ensenar(ctx);
    }

    /// Lo que le falta a la llamada, en cada pase. Al teclado solo se le pregunta por
    /// las teclas que faltan soltar.
    pub(super) fn seguir_llamada(&mut self, ctx: &Context) {
        let Some(reloj) = &self.reloj else { return };
        if self.sin_soltar {
            let mut suyas = self.ajustes.teclas_enviar.map(Teclas::numeros).unwrap_or_default();
            suyas.extend(DE_CONTESTAR);
            self.sin_soltar = reloj.apretadas(&suyas);
            if self.sin_soltar {
                ctx.request_repaint_after(CUADRO);
            }
        }
        let Some(l) = self.llamada else { return };
        if self.saliendo.is_some() {
            self.llamada = None;
            return;
        }
        match l.paso {
            Paso::Caja => {}
            // Escondida antes, lo que repite la tecla caería en el documento.
            Paso::Yendose { .. } if reloj.apretadas(&DE_CONTESTAR) => ctx.request_repaint_after(CUADRO),
            Paso::Yendose { desde } => {
                // Una pregunta que llegó mientras tanto se queda a la vista.
                if !self.pregunta.abierta(&self.fuente.vista()) {
                    self.dejar_como_estaba(ctx, l.antes);
                }
                self.llamada = desde.map(|desde| Llamada { paso: Paso::Saliendo { desde }, ..l });
                if self.llamada.is_some() {
                    // El cartelito va en otro pase: sale en el monitor de lo que quede
                    // al frente.
                    ctx.request_repaint();
                }
            }
            Paso::Saliendo { desde } => self.decir_como_fue(desde),
        }
    }

    fn dejar_como_estaba(&mut self, ctx: &Context, antes: Antes) {
        match antes {
            // Sin su icono no habría cómo volver a ella.
            Antes::Escondida if self.con_icono() => self.ocultar(ctx),
            Antes::Minimizada => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            _ => {}
        }
    }

    /// Con lo primero que se sepa del envío que salió tras el número `desde`.
    fn decir_como_fue(&mut self, desde: u32) {
        let (v, idioma) = (self.fuente.vista(), self.ajustes.idioma);
        if let Some(no) = de_no_salio(&v, idioma) {
            self.decir(&no);
            self.llamada = None;
            // Se lleva también la lista: su caja no vuelve.
            return self.pide(Pide::Descartar);
        }
        let Some(e) = v.envio.envio.as_ref().filter(|e| es_suyo(e, desde)) else { return };
        let de = v.nombre_de(&e.envio.par);
        let dicho = match e.envio.fase {
            Fase::Fin(fin) => {
                self.dicho = Some(e.envio.n);
                como_acabo(e, fin, de, idioma, false)
            }
            // Falta que acepte: cómo acabe lo dirá el aviso de Windows.
            Fase::Esperando if matches!(*e.envio.oferta, Oferta::Archivos(_)) => de_envio(e, de, idioma),
            _ => return,
        };
        if let Some(dicho) = dicho {
            self.decir(&dicho);
        }
        self.llamada = None;
    }

    /// Sale siempre: sin él no se sabría qué pasó.
    fn decir(&self, que: &Renglon) {
        if let Some(reloj) = &self.reloj {
            let (cartel, texto) = cartel_de(que);
            reloj.cartel(cartel, texto);
        }
    }

    /// Si la caja que sale es la que pidieron las teclas.
    pub(super) fn con_su_caja(&self) -> bool {
        self.llamada.is_some_and(|l| l.paso == Paso::Caja)
    }

    /// La persona contestó la caja que se veía con `v`; `manda`, que se envíe.
    pub(super) fn contesto(&mut self, manda: bool, v: &Vista) {
        self.pide(if manda { Pide::Ofrecer } else { Pide::Descartar });
        if let Some(l) = self.llamada.as_mut().filter(|l| l.paso == Paso::Caja) {
            // Según lo que se veía: ahora mismo ya puede estar el que sale.
            let ultimo = v.envio.envio.as_ref().map_or(0, |e| e.envio.n);
            l.paso = Paso::Yendose { desde: manda.then_some(ultimo) };
        }
    }

    /// Si cómo acabó ese envío lo dice el cartelito, ya o en el pase que viene:
    /// entonces no lo dice también el aviso de Windows.
    pub(super) fn lo_dice_el_cartel(&self, e: &EnMarcha) -> bool {
        let suyo = match self.llamada.map(|l| l.paso) {
            Some(Paso::Yendose { desde: Some(desde) } | Paso::Saliendo { desde }) => es_suyo(e, desde),
            _ => false,
        };
        suyo || self.dicho == Some(e.envio.n)
    }
}

/// Si es el que salió de aquí después del número `desde`.
fn es_suyo(e: &EnMarcha, desde: u32) -> bool {
    e.envio.sale && e.envio.n > desde
}
