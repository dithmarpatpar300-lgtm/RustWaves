//! «Ajustes»: cómo suena la voz del celular elegido, con su onda delante, y lo
//! que es solo de esta ventana.

use eframe::egui::{Align2, Color32, Rangef, Rect, Shape, Stroke, StrokeKind, CornerRadius, Ui, pos2, vec2};
use enlace::estado::{Mic, Modo};
use enlace::identidad::Huella;
use enlace::voz::{
    ACOPLE, AGUDOS, Acople, Agudos, CALIDAD, CAPTURA, Calidad, Campos, Captura, EFECTO, Efecto, GRAVES, Graves,
    NIVELAR, PERFIL, Perfil, RESPUESTA, RUIDO, RUIDO_MINIMO, Respuesta, VOLUMEN, Voz as AjustesVoz,
};

use super::ajustes::Ajustes;
use super::celulares::bloque;
use super::piezas::{self, Icono, Opcion, SUAVE, TEXTO, VOZ, letra, negrita, parrafo, raya, texto, velo};
use super::senal::Reaccion;
use super::textos::{Idioma, Textos};
use super::voz::{linea, luz_enlace, trazar};
use super::{Momento, Ventana};
use crate::motor::{Conexion, Orden, Vista};
use crate::plataforma;

/// El bloque de la derecha, fila a fila.
struct Filas<'a> {
    ui: &'a Ui,
    rect: Rect,
    y: f32,
}

impl Filas<'_> {
    /// Reserva la siguiente fila, con su raya si no es la primera.
    fn fila(&mut self, alto: f32) -> Rect {
        let fila = Rect::from_min_size(pos2(self.rect.min.x + 12.0, self.y), vec2(self.rect.width() - 24.0, alto));
        if self.y > self.rect.min.y {
            raya(self.ui, fila.min.x..=fila.max.x, self.y);
        }
        self.y += alto;
        fila
    }

    fn interruptor(&mut self, id: &str, nombre: &str, puesto: bool) -> bool {
        let f = self.fila(44.0);
        texto(self.ui, f.left_center(), Align2::LEFT_CENTER, nombre, letra(13.5), TEXTO);
        piezas::interruptor(self.ui, id, f, puesto)
    }

    fn grupo(&mut self, id: &str, nombre: &str, opciones: &[&str], elegida: usize, nota: &str) -> Option<usize> {
        self.grupo_de(id, (nombre, ""), opciones, Some(elegida), 0, nota)
    }

    /// Un grupo con algo a la derecha del nombre, y opciones que pueden estar
    /// apagadas: las anteriores a `desde`. Sin `elegida`, todo él.
    fn grupo_de(
        &mut self,
        id: &str,
        (nombre, lado): (&str, &str),
        opciones: &[&str],
        elegida: Option<usize>,
        desde: usize,
        nota: &str,
    ) -> Option<usize> {
        let alto = if nota.is_empty() { 72.0 } else { 108.0 };
        let f = self.fila(alto);
        let color = if elegida.is_some() { TEXTO } else { piezas::con_alfa(TEXTO, 0.4) };
        texto(self.ui, pos2(f.min.x, f.min.y + 19.0), Align2::LEFT_CENTER, nombre, letra(13.5), color);
        texto(self.ui, pos2(f.max.x, f.min.y + 19.0), Align2::RIGHT_CENTER, lado, letra(12.0), SUAVE);
        let zona = Rect::from_min_size(pos2(f.min.x, f.min.y + 32.0), vec2(f.width(), 30.0));
        let opciones: Vec<Opcion> = opciones.iter().map(|texto| Opcion { texto, icono: None }).collect();
        let tocada = piezas::selector_desde(self.ui, id, zona, &opciones, elegida, elegida.is_some(), desde);
        if !nota.is_empty() {
            parrafo(self.ui, pos2(f.min.x, f.min.y + 68.0), f.width(), nota, letra(12.0), SUAVE);
        }
        tocada
    }

    fn barra(&mut self, id: &str, nombre: &str, valor: u8, detalle: &str) -> Option<u8> {
        let f = self.fila(60.0);
        texto(self.ui, pos2(f.min.x, f.min.y + 18.0), Align2::LEFT_CENTER, nombre, letra(13.5), TEXTO);
        let cifra = if id == "ruido" && valor == 0 { "0".to_string() } else { format!("{valor}%{detalle}") };
        texto(self.ui, pos2(f.max.x, f.min.y + 18.0), Align2::RIGHT_CENTER, &cifra, letra(12.0), SUAVE);
        let zona = Rect::from_min_size(pos2(f.min.x, f.min.y + 32.0), vec2(f.width(), 18.0));
        piezas::deslizante(self.ui, id, zona, valor, true)
    }

    /// Al pie: si lo de arriba se comparte o es solo de este equipo.
    fn alcance(&self, icono: Icono, que: &str) {
        let y = self.rect.max.y - 36.0;
        raya(self.ui, self.rect.min.x + 12.0..=self.rect.max.x - 12.0, y);
        let galera = self.ui.painter().layout_no_wrap(que.to_string(), letra(12.0), SUAVE);
        let izq = self.rect.center().x - (galera.size().x + 22.0) / 2.0;
        piezas::icono(self.ui, icono, pos2(izq + 7.0, y + 18.0), 14.0, SUAVE);
        self.ui.painter().galley(pos2(izq + 22.0, y + 18.0 - galera.size().y / 2.0), galera, SUAVE);
    }
}

impl Ventana {
    pub(super) fn panel(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento) {
        let lado = Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max);
        let escena = Rect::from_min_max(cuerpo.min, pos2(lado.min.x - 8.0, cuerpo.max.y));
        let elegido = self.elegido(v);
        // Del conectado manda la mezcla, que es lo que está sonando.
        let ajustes = elegido.map_or_else(AjustesVoz::default, |h| {
            if v.huella == Some(h) && v.conexion == Conexion::Conectado {
                self.fuente.mezcla().voz()
            } else {
                v.fichas.get(&h).map(|f| f.voz).unwrap_or_default()
            }
        });
        // Se enseña lo que de verdad se le hace a la voz.
        let ajustes = ajustes.protegida();
        let cambio = self.prueba_de_voz(ui, escena, t, v, momento, elegido, ajustes);
        let cambio = self.mandos(ui, lado, t, v, elegido, ajustes).or(cambio);
        if let (Some(huella), Some((pedida, campos))) = (elegido, cambio) {
            self.fuente.ordenar(Orden::Ajustar(huella, pedida, campos));
        }
    }

    /// El escenario: la onda del celular elegido, los perfiles y «Escucharme».
    #[allow(clippy::too_many_arguments)]
    fn prueba_de_voz(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &Textos,
        v: &Vista,
        momento: Momento,
        elegido: Option<Huella>,
        ajustes: AjustesVoz,
    ) -> Option<(AjustesVoz, Campos)> {
        let en_linea = elegido.is_some() && v.huella == elegido && v.conexion == Conexion::Conectado;
        let x = rect.center().x;
        bloque(ui, rect);
        if self.ajustes.luz && en_linea {
            luz_enlace(ui, rect.shrink(1.0), &self.voz, rect.min.y + rect.height() * 0.48);
        }
        texto(ui, pos2(x, rect.min.y + 36.0), Align2::CENTER_CENTER, t.suena_asi, negrita(24.0), TEXTO);
        let dicho = match elegido {
            None => t.sin_cel.to_string(),
            Some(h) => {
                let que = if !en_linea {
                    t.no_esta
                } else if v.mic == Mic::Encendido {
                    t.habla
                } else {
                    t.probar
                };
                format!("{}{}{} {que}", t.de_quien.0, v.nombre_de(&h), t.de_quien.1)
            }
        };
        ui.painter().with_clip_rect(rect.shrink2(vec2(12.0, 0.0))).text(
            pos2(x, rect.min.y + 66.0),
            Align2::CENTER_CENTER,
            dicho,
            letra(12.5),
            SUAVE,
        );

        // La onda, con las rayas de lo que se toma por ruido.
        let previa = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 76.0), pos2(rect.max.x, rect.max.y - 106.0));
        let medio = previa.min.y + (previa.height() - 24.0) / 2.0;
        let alto = (previa.height() - 24.0) / 2.0 - 10.0;
        let (a, b) = (pos2(previa.min.x + 24.0, medio), pos2(previa.max.x - 24.0, medio));
        let trazo = Stroke::new(1.0, velo(0.1));
        if en_linea {
            linea(ui, a, b, Rangef::new(a.x, b.x), trazo, None, &self.voz, momento.desde());
            if self.voz.apagado.p < 1.0 {
                trazar(ui, a, b, alto, &self.voz, momento.desde(), 1.0);
            }
        } else {
            ui.painter().line_segment([a, b], trazo);
        }
        let limite = f32::from(ajustes.ruido) / 100.0 * 0.45 * alto;
        if limite > 1.0 {
            let trazo = Stroke::new(1.0, velo(0.3));
            for signo in [-1.0, 1.0] {
                let y = medio + signo * limite;
                ui.painter().extend(Shape::dashed_line(&[pos2(a.x, y), pos2(b.x, y)], trazo, 3.0, 6.0));
            }
            let galera = ui.painter().layout_no_wrap(t.limite.to_string(), letra(11.0), SUAVE);
            let izq = x - (galera.size().x + 26.0) / 2.0;
            let y = previa.max.y - 9.0;
            ui.painter().extend(Shape::dashed_line(&[pos2(izq, y), pos2(izq + 18.0, y)], trazo, 3.0, 6.0));
            ui.painter().galley(pos2(izq + 26.0, y - galera.size().y / 2.0), galera, SUAVE);
        }

        let modos = Rect::from_center_size(pos2(x, rect.max.y - 75.0), vec2(336.0, 38.0));
        let opciones = t.perfiles.map(|texto| Opcion { texto, icono: None });
        let elegida = elegido.map(|_| ajustes.perfil as usize);
        let tocada = piezas::selector(ui, "perfil", modos, &opciones, elegida, elegido.is_some());

        let activo = en_linea && momento.manda();
        let oyendo = activo && momento == Momento::Prueba;
        let galera = ui.painter().layout_no_wrap(t.escucharme.to_string(), letra(13.0), TEXTO);
        let pastilla = Rect::from_center_size(pos2(x, rect.max.y - 32.0), vec2(galera.size().x + 62.0, 32.0));
        let (tocado, encima) = if activo { piezas::zona(ui, "escucharme", pastilla) } else { (false, false) };
        let apagado = if activo { 1.0 } else { 0.4 };
        let (fondo, color) = if oyendo {
            (Color32::from_rgb(0xf2, 0xf2, 0xf2), Color32::BLACK)
        } else {
            let claro = piezas::con_alfa(Color32::from_rgb(0xcf, 0xcf, 0xcf), apagado);
            (velo(if encima { 0.1 } else { 0.05 * apagado }), claro)
        };
        let borde = Stroke::new(1.0, velo(0.1 * apagado));
        ui.painter().rect(pastilla, CornerRadius::same(16), fondo, borde, StrokeKind::Inside);
        piezas::icono(ui, Icono::Altavoz, pos2(pastilla.min.x + 26.0, pastilla.center().y), 16.0, color);
        texto(ui, pos2(pastilla.min.x + 44.0, pastilla.center().y), Align2::LEFT_CENTER, t.escucharme, letra(13.0), color);
        if tocado {
            self.fuente.ordenar(Orden::Modo(if oyendo { Modo::Vivo } else { Modo::Prueba }));
        }

        tocada.map(|n| (AjustesVoz { perfil: Perfil::TODOS[n], ..ajustes }, PERFIL))
    }

    /// Las cinco pestañas de la derecha. Devuelve el cambio de voz pedido.
    fn mandos(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &Textos,
        v: &Vista,
        elegido: Option<Huella>,
        ajustes: AjustesVoz,
    ) -> Option<(AjustesVoz, Campos)> {
        let pestanas = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
        let opciones = t.pestanas.map(|texto| Opcion { texto, icono: None });
        if let Some(n) = piezas::selector(ui, "pestanas", pestanas, &opciones, Some(self.pest), true) {
            self.pest = n;
        }
        let caja = Rect::from_min_max(pos2(rect.min.x, pestanas.max.y + 8.0), rect.max);
        bloque(ui, caja);
        let mut filas = Filas { ui, rect: caja, y: caja.min.y };
        let mut cambio = None;
        // Sin celular no hay de quién guardar ajustes de voz.
        if elegido.is_none() && self.pest < 4 {
            parrafo(ui, caja.min + vec2(12.0, 16.0), caja.width() - 24.0, t.sin_cel, letra(13.0), SUAVE);
            return None;
        }
        match self.pest {
            0 => {
                if let Some(volumen) = filas.barra("volumen", t.volumen, ajustes.volumen, "") {
                    cambio = Some((AjustesVoz { volumen, ..ajustes }, VOLUMEN));
                }
                if let Some(n) = filas.grupo("captura", t.captura, &t.capturas, ajustes.captura as usize, "") {
                    cambio = Some((AjustesVoz { captura: Captura::TODAS[n], ..ajustes }, CAPTURA));
                }
                if filas.interruptor("nivelar", t.nivelar, ajustes.nivelar) {
                    cambio = Some((AjustesVoz { nivelar: !ajustes.nivelar, ..ajustes }, NIVELAR));
                }
                if ajustes.cruda() {
                    let en = pos2(caja.min.x + 12.0, filas.y + 12.0);
                    parrafo(ui, en, caja.width() - 24.0, t.proteccion, letra(12.0), SUAVE);
                }
            }
            1 => {
                let cruda = ajustes.cruda();
                // Con captura cruda «No» queda apagado.
                let desde = usize::from(cruda);
                let graves = [t.no, "80", "100", "150"];
                if let Some(n) = filas.grupo_de("graves", (t.graves, "Hz"), &graves, Some(ajustes.graves as usize), desde, "") {
                    cambio = Some((AjustesVoz { graves: Graves::TODOS[n], ..ajustes }, GRAVES));
                }
                let agudos = [t.no, "8", "12", "16"];
                let elegida = Some(ajustes.agudos as usize);
                if let Some(n) = filas.grupo_de("agudos", (t.agudos, "kHz"), &agudos, elegida, desde, "") {
                    cambio = Some((AjustesVoz { agudos: Agudos::TODOS[n], ..ajustes }, AGUDOS));
                }
                let minimo = if cruda { format!(" · {} {RUIDO_MINIMO}%", t.minimo) } else { String::new() };
                let piso = if cruda { RUIDO_MINIMO } else { 0 };
                let tocado = filas.barra("ruido", t.ruido, ajustes.ruido, &minimo);
                // Bajo el mínimo no hay nada que pedir.
                if let Some(ruido) = tocado.map(|r| r.max(piso)).filter(|r| *r != ajustes.ruido) {
                    cambio = Some((AjustesVoz { ruido, ..ajustes }, RUIDO));
                }
                let nombre = (t.acople, if cruda { t.apaga_pitido } else { t.lo_hace_celular });
                let elegida = cruda.then_some(ajustes.acople as usize);
                if let Some(n) = filas.grupo_de("acople", nombre, &t.acoples, elegida, 0, "") {
                    cambio = Some((AjustesVoz { acople: Acople::TODOS[n], ..ajustes }, ACOPLE));
                }
                let f = filas.fila(44.0);
                texto(ui, f.left_center(), Align2::LEFT_CENTER, t.limitador, letra(13.5), TEXTO);
                texto(ui, f.right_center(), Align2::RIGHT_CENTER, t.siempre, letra(12.0), SUAVE);
            }
            2 => {
                for (efecto, nombre) in Efecto::TODOS.into_iter().zip(t.efectos) {
                    let f = filas.fila(44.0);
                    let (tocado, _) = piezas::zona(ui, nombre, f);
                    texto(ui, f.left_center(), Align2::LEFT_CENTER, nombre, letra(13.5), TEXTO);
                    let aro = pos2(f.max.x - 8.0, f.center().y);
                    if ajustes.efecto == efecto {
                        ui.painter().circle_stroke(aro, 5.5, Stroke::new(5.0, Color32::from_rgb(0xf2, 0xf2, 0xf2)));
                    } else {
                        ui.painter().circle_stroke(aro, 7.25, Stroke::new(1.5, Color32::from_rgb(0x66, 0x66, 0x66)));
                        if tocado {
                            cambio = Some((AjustesVoz { efecto, ..ajustes }, EFECTO));
                        }
                    }
                }
            }
            3 => {
                if let Some(n) = filas.grupo("calidad", t.calidad, &t.calidades, ajustes.calidad as usize, "") {
                    cambio = Some((AjustesVoz { calidad: Calidad::TODAS[n], ..ajustes }, CALIDAD));
                }
                let n = ajustes.respuesta as usize;
                if let Some(n) = filas.grupo("respuesta", t.respuesta, &t.respuestas, n, t.notas[n]) {
                    cambio = Some((AjustesVoz { respuesta: Respuesta::TODAS[n], ..ajustes }, RESPUESTA));
                }
                let en = pos2(caja.min.x + 12.0, caja.max.y - 76.0);
                parrafo(ui, en, caja.width() - 24.0, t.solo_celular, letra(12.0), SUAVE);
            }
            _ => self.aspecto(&mut filas, t),
        }
        if self.pest == 4 {
            filas.alcance(Icono::Pantalla, t.solo_pc);
        } else {
            let conectado = elegido.is_some() && v.huella == elegido && v.conexion == Conexion::Conectado;
            match elegido.filter(|_| !conectado) {
                Some(h) => filas.alcance(Icono::Compartido, &format!("{}{}{}", t.llega.0, v.nombre_de(&h), t.llega.1)),
                None => filas.alcance(Icono::Compartido, t.tambien),
            }
        }
        cambio
    }

    /// Lo que solo cambia esta ventana.
    fn aspecto(&mut self, filas: &mut Filas, t: &Textos) {
        let a = self.ajustes;
        if filas.interruptor("luz", t.luz, a.luz) {
            self.guardar(Ajustes { luz: !a.luz, ..a });
        }
        if filas.interruptor("bordes", t.bordes, a.bordes) {
            self.guardar(Ajustes { bordes: !a.bordes, ..a });
        }
        let ritmos = [Reaccion::Suave, Reaccion::Normal, Reaccion::Viva];
        let elegida = ritmos.iter().position(|&r| r == a.reaccion).unwrap_or(1);
        if let Some(n) = filas.grupo("ritmo", t.reaccion, &[t.suave, t.normal, t.viva], elegida, "") {
            self.guardar(Ajustes { reaccion: ritmos[n], ..a });
        }
        let f = filas.fila(44.0);
        texto(filas.ui, f.left_center(), Align2::LEFT_CENTER, t.idioma, letra(13.5), TEXTO);
        let zona = Rect::from_min_size(pos2(f.max.x - 96.0, f.center().y - 15.0), vec2(96.0, 30.0));
        let opciones = ["ES", "EN"].map(|texto| Opcion { texto, icono: None });
        let elegida = usize::from(a.idioma == Idioma::En);
        if let Some(n) = piezas::selector(filas.ui, "lengua", zona, &opciones, Some(elegida), true) {
            let idioma = if n == 0 { Idioma::Es } else { Idioma::En };
            self.guardar(Ajustes { idioma, ..a });
        }
        if filas.interruptor("arranque", t.inicio, self.inicio) {
            plataforma::iniciar_con_la_sesion(!self.inicio);
            // Se vuelve a leer: se enseña lo que quedó, no lo que se pidió.
            self.inicio = plataforma::inicia_con_la_sesion();
        }
        if self.busqueda.is_some() {
            self.fila_de_actualizaciones(filas, t);
        }
    }

    /// La entrada a «Actualizaciones», con un punto si hay una versión nueva.
    fn fila_de_actualizaciones(&mut self, filas: &mut Filas, t: &Textos) {
        let nueva = self.version_nueva();
        let f = filas.fila(52.0);
        let (tocado, _) = piezas::zona(filas.ui, "actualizaciones", f);
        let x = if nueva.is_some() {
            filas.ui.painter().circle_filled(pos2(f.min.x + 4.0, f.center().y), 3.5, VOZ);
            f.min.x + 16.0
        } else {
            f.min.x
        };
        let y = f.center().y - if nueva.is_some() { 8.0 } else { 0.0 };
        texto(filas.ui, pos2(x, y), Align2::LEFT_CENTER, t.novedad.titulo, letra(13.5), TEXTO);
        if let Some(version) = nueva {
            let dicho = format!("{} {version}", t.novedad.hay);
            texto(filas.ui, pos2(x, y + 17.0), Align2::LEFT_CENTER, &dicho, letra(11.5), SUAVE);
        }
        texto(filas.ui, f.right_center(), Align2::RIGHT_CENTER, "›", letra(18.0), SUAVE);
        if tocado {
            self.ir_a_actualizaciones();
        }
    }
}
