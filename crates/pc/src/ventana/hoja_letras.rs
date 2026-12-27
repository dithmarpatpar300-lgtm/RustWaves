//! «Letras»: con cuál se lee mejor, lo grande que se ve la ventana y cada parte
//! por su lado. Solo cambia esta PC.

use eframe::egui::{Align2, Color32, Context, CornerRadius, Rect, Stroke, StrokeKind, Vec2, ViewportCommand, pos2, vec2};

use super::ajustes::Ajustes;
use super::hojas::{ANCHO, ARRIBA, MITAD, Mesa};
use super::letras::{self, Estilo, Fuente, Letras, Muestra, Parte, TAMANOS, marca, negrita, normal};
use super::letras_textos::TextosLetras;
use super::piezas::{self, SUAVE, TEXTO, letra, texto, velo};
use super::sitios::{Hoja, Pagina};
use super::{TAMANO, Ventana};
use crate::plataforma;

const GRIS: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
/// Los grosores que se ofrecen, en el orden de sus nombres.
const GROSORES: [u16; 4] = [400, 500, 600, 700];
/// Las dos tarjetas de «Por partes».
const LISTA: f32 = 224.0;
const ALTO: f32 = 236.0;

/// Las fuentes que se ofrecen de entrada para cada parte.
fn conocidas(parte: Parte) -> [Fuente; 2] {
    if parte == Parte::Codigos { [Fuente::Fija, Fuente::Equipo] } else { [Fuente::Equipo, Fuente::Serifa] }
}

impl Mesa<'_> {
    /// Cómo están las letras, para la portada.
    pub(super) fn letras_ahora(&self, letras: Letras) -> String {
        let t = self.t.letras;
        let cual = letras.elegido().map_or(t.personalizado, |e| t.estilos[e as usize].0);
        format!("{cual} · {} %", TAMANOS[letras.tamano])
    }

    /// Con qué fuentes está hecha la personalizada, en `ancho`. La de los códigos,
    /// que casi siempre va aparte, no se cuenta.
    fn hecha_con(&self, letras: Letras, ancho: f32) -> String {
        let t = self.t.letras;
        let partes = &Parte::TODAS[..Parte::Codigos as usize];
        let mut nombres: Vec<_> = partes.iter().map(|p| nombre(t, letras.fuente(*p).puesta())).collect();
        let primera = piezas::acortado(self.ui, nombres[0], &letra(12.5), ancho);
        nombres.sort_unstable();
        nombres.dedup();
        if !partes.iter().any(|p| letras.cambia_la_fuente(*p)) {
            format!("{primera}, {}", t.a_tu_medida)
        } else if nombres.len() > 1 {
            format!("{primera} {} {} {}", t.y_mas.0, nombres.len() - 1, t.y_mas.1)
        } else {
            primera
        }
    }

    /// El nombre de una fila y su nota, con la fila centrada en `y`.
    fn fila(&self, caja: Rect, y: f32, nombre: &str, nota: Option<&str>) {
        let sube = if nota.is_some() { 9.5 } else { 0.0 };
        let en = caja.min + vec2(16.0, y);
        texto(self.ui, en - vec2(0.0, sube), Align2::LEFT_CENTER, nombre, letra(14.0), TEXTO);
        if let Some(nota) = nota {
            texto(self.ui, en + vec2(0.0, 9.5), Align2::LEFT_CENTER, nota, letra(12.0), SUAVE);
        }
    }
}

impl Ventana {
    pub(super) fn elegir_letras(&mut self, letras: Letras) {
        self.guardar(Ajustes { letras, ..self.ajustes });
    }

    /// Pone las letras elegidas y las que necesite la página que se mira.
    pub(super) fn seguir_letras(&mut self, ctx: &Context) {
        let muestra = match self.pila.arriba() {
            Some(Pagina::Ajustes(Hoja::Letras | Hoja::Partes)) => Muestra::Estilos,
            _ => Muestra::Nada,
        };
        if self.pila.arriba() != Some(Pagina::Ajustes(Hoja::OtraFuente)) {
            self.tus_fuentes = None;
        }
        let van = (self.ajustes.letras, muestra);
        if self.letras_puestas != van {
            self.letras_puestas = van;
            letras::poner(ctx, van.0, van.1);
            ctx.request_repaint();
        }
    }

    /// La ventana al tamaño elegido, o al mayor que quepa en su pantalla.
    pub(super) fn agrandar(&mut self, ctx: &Context) {
        let pedido = self.ajustes.letras.tamano;
        if self.agrandada == pedido {
            return;
        }
        let pantalla = pantalla(ctx);
        let escala = f32::from(TAMANOS[pedido.min(mayor(ctx, pantalla))]) / 100.0;
        if ctx.zoom_factor() != escala {
            // Crece desde su centro, sin salirse. Vale desde el cuadro siguiente.
            let mide = Vec2::from(TAMANO) * escala * ctx.native_pixels_per_point().unwrap_or(1.0);
            self.lugar_nuevo = pantalla.map(|(centro, area)| {
                let tope = (area.max - mide).max(area.min);
                (centro - mide / 2.0).clamp(area.min, tope)
            });
            ctx.set_zoom_factor(escala);
            ctx.request_repaint();
            return;
        }
        self.agrandada = pedido;
        let mide = Vec2::from(TAMANO);
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(mide));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(mide));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(mide));
        if let Some(en) = self.lugar_nuevo.take() {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(en / ctx.pixels_per_point()));
        }
    }

    pub(super) fn hoja_letras(&mut self, m: &Mesa) {
        let (t, puestas) = (m.t.letras, self.ajustes.letras);
        m.rotulo_de_pc(168.0, t.cual);
        // La personalizada, solo si se cambió algo por partes.
        let mut opciones: Vec<_> = Estilo::TODOS.into_iter().map(Some).collect();
        opciones.extend(puestas.cambiada().then_some(None));
        let cuantas = opciones.len() as f32;
        let ancho = (ANCHO - 8.0 * (cuantas - 1.0)) / cuantas;
        for (i, estilo) in opciones.into_iter().enumerate() {
            let caja = m.en((ancho + 8.0) * i as f32, ARRIBA, ancho, 164.0);
            let hecha = estilo.is_none().then(|| m.hecha_con(puestas, ancho - 32.0));
            let que = estilo.map_or((t.personalizado, hecha.as_deref().unwrap_or("")), |e| t.estilos[e as usize]);
            if m.opcion(&format!("letra{i}"), caja, que, puestas.elegido() == estilo, 79.5) {
                self.elegir_letras(estilo.map_or(puestas.tuya(), |e| puestas.con_estilo(e)));
            }
            let [titulos, codigos] = letras::de_estilo(m.ui.ctx(), estilo, 32.0, 13.0);
            if let Some(fuente) = titulos {
                texto(m.ui, caja.min + vec2(16.0, 41.0), Align2::LEFT_CENTER, "Aa", fuente, TEXTO);
            }
            if let Some(fuente) = codigos {
                let en = pos2(caja.max.x - 16.0, caja.min.y + 39.0);
                texto(m.ui, en, Align2::RIGHT_CENTER, "192.168", fuente, GRIS);
            }
        }

        let caja = m.tarjeta(0.0, 368.0, MITAD, 64.0);
        texto(m.ui, caja.min + vec2(16.0, 22.5), Align2::LEFT_CENTER, t.tamano.0, negrita(14.0), TEXTO);
        m.nota(caja, 16.0, 43.5, 160.0, t.tamano.1);
        let zona = Rect::from_min_size(pos2(caja.max.x - 216.0, caja.min.y + 17.0), vec2(200.0, 30.0));
        let caben = mayor(m.ui.ctx(), pantalla(m.ui.ctx()));
        let opciones = TAMANOS.map(|n| format!("{n} %"));
        let opciones = opciones.each_ref().map(String::as_str);
        let elegido = puestas.tamano.min(caben);
        if let Some(tamano) = m.selector("tamano", zona, &opciones, elegido, true, 0..caben + 1) {
            self.elegir_letras(puestas.con_tamano(tamano));
        }

        let caja = m.en(MITAD + 8.0, 368.0, MITAD, 64.0);
        if m.entrada("por-partes", caja, t.por_partes.0, t.por_partes.1) {
            self.abrir_pagina(Pagina::Ajustes(Hoja::Partes));
        }
    }

    pub(super) fn hoja_partes(&mut self, m: &Mesa) {
        // Se ajusta siempre la personalizada: su primer cambio la pone.
        let (t, puestas, ui) = (m.t.letras, self.ajustes.letras.tuya(), m.ui);
        let (de, hasta) = m.rotulo_de_pc(168.0, t.a_tu_gusto);
        if puestas.cambiada() {
            let en = pos2((de + hasta) / 2.0, m.cuerpo.min.y + 179.0);
            if piezas::enlace(ui, "de-fabrica", en, Align2::CENTER_CENTER, t.de_fabrica) {
                self.elegir_letras(self.ajustes.letras.de_fabrica());
            }
        }

        let caja = m.tarjeta(0.0, ARRIBA, LISTA, ALTO);
        for (i, parte) in Parte::TODAS.into_iter().enumerate() {
            let fila = Rect::from_min_size(caja.min + vec2(3.0, 3.0 + 46.0 * i as f32), vec2(LISTA - 6.0, 46.0));
            let id = format!("parte{i}");
            let (tocada, encima) = piezas::zona(ui, &id, fila);
            let esta = self.parte == parte;
            if esta || encima {
                ui.painter().rect_filled(fila, CornerRadius::same(6), velo(if esta { 0.12 } else { 0.06 }));
            }
            piezas::aro(ui, &id, fila, 6);
            let en = fila.min + vec2(13.0, 13.0);
            // Su nombre no cambia con lo que se toque aquí.
            texto(ui, en, Align2::LEFT_CENTER, t.partes[i].0, marca(12.0), if esta { TEXTO } else { SUAVE });
            if let Some(fuente) = letras::de_tuya(ui.ctx(), parte, [16.0, 14.0, 14.0, 12.0, 14.0][i]) {
                let muestra = piezas::recortado(ui, t.partes[i].1, fuente, TEXTO, LISTA - 32.0);
                ui.painter().galley(en + vec2(0.0, 19.0 - muestra.size().y / 2.0), muestra, TEXTO);
            }
            if tocada {
                self.parte = parte;
            }
        }

        letras::ir_mirando();
        let parte = self.parte;
        let caja = m.tarjeta(LISTA + 8.0, ARRIBA, ANCHO - LISTA - 8.0, ALTO);
        let zona = |y: f32, ancho: f32| {
            Rect::from_min_size(pos2(caja.max.x - 16.0 - ancho, caja.min.y + y - 15.0), vec2(ancho, 30.0))
        };

        m.fila(caja, 32.5, t.fuente, None);
        let suya = puestas.fuente(parte).puesta();
        let cuales = conocidas(parte);
        let nombre = |fuente| nombre(t, fuente);
        let elegida = cuales.iter().position(|f| *f == suya).unwrap_or(cuales.len());
        // La última abre las demás; si se eligió una de ellas, dice cuál.
        let abre = zona(32.5, 392.0);
        let ultima = if elegida == cuales.len() { nombre(suya) } else { t.otra };
        let ultima = piezas::acortado(ui, ultima, &piezas::fuerte(12.0), abre.width() / 3.0 - 18.0);
        let opciones = [nombre(cuales[0]), nombre(cuales[1]), &ultima];
        match m.selector("fuente", abre, &opciones, elegida, true, 0..opciones.len()) {
            Some(n) if n < cuales.len() => self.elegir_letras(puestas.con_fuente(parte, cuales[n])),
            Some(_) => self.abrir_pagina(Pagina::Ajustes(Hoja::OtraFuente)),
            None => {}
        }
        // La que ya está elegida también se puede cambiar por otra.
        let suyo = Rect::from_min_max(pos2(abre.max.x - abre.width() / 3.0, abre.min.y), abre.max);
        if elegida == cuales.len() && piezas::zona(ui, "otra-vez", suyo).0 {
            self.abrir_pagina(Pagina::Ajustes(Hoja::OtraFuente));
        }

        m.fila(caja, 89.5, t.tamano.0, None);
        let puesto = zona(89.5, 136.0);
        texto(ui, puesto.center(), Align2::CENTER_CENTER, &format!("{} px", puestas.puntos(parte)), normal(14.0), TEXTO);
        for (id, signo, cuanto, x) in [("menos", "−", -1, puesto.min.x), ("mas", "+", 1, puesto.max.x - 32.0)] {
            let boton = Rect::from_min_size(pos2(x, puesto.min.y), vec2(32.0, 30.0));
            let puede = puestas.paso(parte, cuanto);
            let (tocado, encima) = if puede.is_some() { piezas::zona(ui, id, boton) } else { (false, false) };
            let fondo = velo(if encima { 0.12 } else { 0.06 });
            let filo = Stroke::new(1.0, piezas::FILO);
            ui.painter().rect(boton, CornerRadius::same(8), fondo, filo, StrokeKind::Inside);
            piezas::aro(ui, id, boton, 8);
            let color = piezas::con_alfa(TEXTO, if puede.is_some() { 1.0 } else { 0.35 });
            texto(ui, boton.center(), Align2::CENTER_CENTER, signo, marca(16.0), color);
            if let Some(letras) = puede.filter(|_| tocado) {
                self.elegir_letras(letras);
            }
        }

        m.fila(caja, 146.0, t.grosor, None);
        let hay = suya.pesos();
        let opciones: Vec<&str> = hay.iter().map(|p| t.grosores[cual_grosor(*p)]).collect();
        let elegido = hay.iter().position(|p| *p == puestas.peso(parte)).unwrap_or(0);
        let ancho = if hay.len() > 2 { 392.0 } else { 216.0 };
        if let Some(n) = m.selector("grosor", zona(146.0, ancho), &opciones, elegido, true, 0..hay.len()) {
            self.elegir_letras(puestas.con_peso(parte, hay[n]));
        }

        m.fila(caja, 203.0, t.cursiva.0, Some(t.cursiva.1));
        let cursiva = puestas.cursiva(parte);
        if m.interruptor("cursiva", caja, 203.0, cursiva) {
            self.elegir_letras(puestas.con_cursiva(parte, !cursiva));
        }
    }
}

/// Cómo se dice una fuente.
fn nombre(t: &TextosLetras, fuente: Fuente) -> &'static str {
    let conocidas = plataforma::NOMBRES_DE_LETRA.unwrap_or(t.fuentes);
    match fuente {
        Fuente::Equipo => conocidas[0],
        Fuente::Serifa => conocidas[1],
        Fuente::Fija => conocidas[2],
        Fuente::Otra(nombre) => nombre,
    }
}

/// Cuál de los cuatro nombres le toca a un grosor.
fn cual_grosor(peso: u16) -> usize {
    GROSORES.iter().position(|g| *g >= peso).unwrap_or(GROSORES.len() - 1)
}

/// El centro de la ventana y el área útil de su pantalla, en puntos de verdad.
fn pantalla(ctx: &Context) -> Option<(eframe::egui::Pos2, Rect)> {
    let (ventana, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
    let escala = ctx.pixels_per_point();
    let centro = ventana?.center() * escala;
    #[cfg(windows)]
    {
        let _ = monitor;
        let [izq, arriba, der, abajo] = crate::bandeja::lugar((centro.x as i32, centro.y as i32)).area;
        Some((centro, Rect::from_min_max(pos2(izq as f32, arriba as f32), pos2(der as f32, abajo as f32))))
    }
    // Aquí solo se sabe lo que mide la pantalla, y no dónde empieza.
    #[cfg(not(windows))]
    Some((centro, Rect::from_center_size(centro, monitor? * escala)))
}

/// El mayor de `TAMANOS` que cabe en la pantalla.
fn mayor(ctx: &Context, pantalla: Option<(eframe::egui::Pos2, Rect)>) -> usize {
    let Some((_, area)) = pantalla else { return TAMANOS.len() - 1 };
    let mide = Vec2::from(TAMANO) * ctx.native_pixels_per_point().unwrap_or(1.0);
    cual_cabe(mide, area.size())
}

fn cual_cabe(mide: Vec2, area: Vec2) -> usize {
    let cabe = |n: &u16| {
        let suyo = mide * f32::from(*n) / 100.0;
        suyo.x <= area.x && suyo.y <= area.y
    };
    TAMANOS.iter().rposition(cabe).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_agranda_hasta_donde_cabe() {
        let mide = Vec2::from(TAMANO);
        assert_eq!(cual_cabe(mide, vec2(1920.0, 1032.0)), 3);
        // Una portátil a 150 %: 1920 × 1080 son 1280 × 720.
        assert_eq!(cual_cabe(mide * 1.5, vec2(1920.0, 1032.0)), 2);
        assert_eq!(cual_cabe(mide, vec2(600.0, 400.0)), 0);
    }
}
