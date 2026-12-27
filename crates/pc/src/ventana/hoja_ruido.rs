//! «Ruido y pitidos» y, dentro, «Ajuste fino».

use eframe::egui::{Align2, CornerRadius, Rect, Stroke, pos2, vec2};
use enlace::estado::Clase;
use enlace::voz::{
    ACOPLE, AGUDOS, Acople, Agudos, CAPTURA, Captura, GRAVES, Graves, LIMPIAR, RUIDO, RUIDO_MINIMO, Voz as AjustesVoz,
};

use super::Ventana;
use super::guia_textos::Paso;
use super::hojas::{ANCHO, ARRIBA, Cambio, MITAD, Mesa};
use super::piezas::{self, ENLACE, Icono, SUAVE, TEXTO, letra, texto, velo};
use super::sitios::{Hoja, Pagina};

/// Qué agudos quita cada opción: cuanto más bajo el corte, más quita.
const AGUDOS_DE: [Agudos; 4] = [Agudos::TODOS[0], Agudos::TODOS[3], Agudos::TODOS[2], Agudos::TODOS[1]];

impl Ventana {
    pub(super) fn hoja_ruido(&mut self, m: &Mesa) -> Cambio {
        let (h, voz) = (m.t.hojas, m.voz);
        let cruda = voz.cruda();
        let mut cambio = None;
        let hueco = m.rotulo_de_voz(h.limpiar);
        self.entrada_fino(m, hueco);

        let caja = m.tarjeta(0.0, ARRIBA, ANCHO, 48.0);
        let dicho = m.nombre(caja, 24.5, h.mientras.0);
        let nota = if voz.lejos { h.por_lejos } else { h.mientras.1 };
        texto(m.ui, pos2(dicho.max.x + 12.0, caja.min.y + 25.0), Align2::LEFT_CENTER, nota, letra(12.0), SUAVE);
        if voz.lejos {
            m.puesto(caja, h.puesto);
        } else if m.interruptor("limpiar", caja, 24.0, voz.limpiar) {
            cambio = Some((AjustesVoz { limpiar: !voz.limpiar, ..voz }, LIMPIAR));
        }

        let arriba = ARRIBA + 56.0;
        let caja = m.tarjeta(0.0, arriba, MITAD, 104.0);
        let (piso, nota) = if cruda { (RUIDO_MINIMO, h.proteccion) } else { (0, h.ruido.1) };
        // Bajo el mínimo no hay nada que pedir.
        let tocado = m.nivel("ruido", caja, h.ruido.0, voz.ruido, nota).map(|r| r.max(piso));
        if let Some(ruido) = tocado.filter(|r| *r != voz.ruido) {
            cambio = Some((AjustesVoz { ruido, ..voz }, RUIDO));
        }

        let caja = m.tarjeta(MITAD + 8.0, arriba, MITAD, 104.0);
        m.nombre(caja, 26.0, h.captura);
        let zona = m.en(MITAD + 24.0, arriba + 39.0, MITAD - 32.0, 30.0);
        // Por Bluetooth el celular no da el sonido sin tratar.
        let bluetooth = m.en_linea && matches!(m.v.usado, Some((Clase::Bluetooth, ..)));
        let elegida = voz.captura as usize;
        let cuales = if bluetooth { 0..2 } else { 0..3 };
        if let Some(n) = m.selector("captura", zona, &h.capturas.map(|c| c.0), elegida, true, cuales) {
            cambio = Some((AjustesVoz { captura: Captura::TODAS[n], ..voz }, CAPTURA));
        }
        let nota = if bluetooth && elegida == 2 { h.sin_tratar_no } else { h.capturas[elegida].1 };
        m.nota(caja, 16.0, 83.5, MITAD - 32.0, nota);

        let caja = m.tarjeta(0.0, 364.0, ANCHO, 68.0);
        // En inglés la explicación ocupa dos renglones.
        let sube = if piezas::ancho_de(m.ui, h.pitidos.1, letra(12.0)) > 470.0 { 8.0 } else { 0.0 };
        m.nombre(caja, 27.0 - sube, h.pitidos.0);
        m.nota(caja, 16.0, 44.0 - sube, 470.0, h.pitidos.1);
        let zona = m.en(504.0, 373.0, 232.0, 30.0);
        let acople = voz.acople as usize;
        if let Some(n) = m.selector("acople", zona, &h.pitidos_como.map(|c| c.0), acople, cruda, 0..2) {
            cambio = Some((AjustesVoz { acople: Acople::TODOS[n], ..voz }, ACOPLE));
        }
        m.nota(caja, 504.0, 51.5, 236.0, if cruda { h.pitidos_como[acople].1 } else { h.pitidos_celular });
        cambio
    }

    /// «Ajuste fino ›», en el hueco del rótulo.
    fn entrada_fino(&mut self, m: &Mesa, (de, hasta): (f32, f32)) {
        let galera = m.ui.painter().layout_no_wrap(m.t.hojas.nombre(Hoja::Fino).into(), letra(13.0), ENLACE);
        let medio = pos2((de + hasta) / 2.0, m.cuerpo.min.y + 179.0);
        let dicho = Rect::from_center_size(medio, galera.size() + vec2(18.0, 0.0));
        let caja = dicho.expand2(vec2(8.0, 4.0));
        let (tocado, encima) = piezas::zona(m.ui, "fino", caja);
        let vuelve = self.transito.vuelve(m.ui.ctx(), Hoja::Fino);
        m.ui.painter().rect_filled(caja, CornerRadius::same(6), velo(0.09 * vuelve));
        let renglon = Rect::from_min_size(dicho.min, galera.size());
        m.ui.painter().galley(renglon.min, galera, ENLACE);
        if encima {
            m.ui.painter().hline(renglon.x_range(), renglon.max.y - 1.0, Stroke::new(1.0, ENLACE));
        }
        piezas::icono(m.ui, Icono::Seguir, pos2(dicho.max.x - 7.0, medio.y), 14.0, ENLACE);
        piezas::aro(m.ui, "fino", caja, 6);
        self.transito.anotar_ficha(Hoja::Fino, caja);
        if tocado {
            self.abrir_pagina(Pagina::Ajustes(Hoja::Fino));
        }
    }
}

impl Mesa<'_> {
    pub(super) fn fino(&self) -> Cambio {
        let (h, voz) = (self.t.hojas, self.voz);
        let mut cambio = None;
        self.rotulo_de_voz(h.fino);
        let graves = voz.graves.hz().map_or_else(String::new, |hz| format!("{hz:.0} Hz"));
        if let Some(n) = self.corte("graves", ARRIBA, h.graves, voz.graves as usize, &graves) {
            cambio = Some((AjustesVoz { graves: Graves::TODOS[n], ..voz }, GRAVES));
        }
        let agudos = voz.agudos.hz().map_or_else(String::new, |hz| format!("{:.0} kHz", hz / 1000.0));
        let elegida = AGUDOS_DE.iter().position(|a| *a == voz.agudos).unwrap_or(0);
        if let Some(n) = self.corte("agudos", ARRIBA + 81.33, h.agudos, elegida, &agudos) {
            cambio = Some((AjustesVoz { agudos: AGUDOS_DE[n], ..voz }, AGUDOS));
        }
        let caja = self.tarjeta(0.0, ARRIBA + 162.67, ANCHO, 73.33);
        self.nombre(caja, 27.5, h.limitador.0);
        self.nota(caja, 16.0, 47.0, 360.0, h.limitador.1);
        self.puesto(caja, h.siempre);
        cambio
    }

    /// En lugar del interruptor, lo que está puesto y ahí no se apaga.
    fn puesto(&self, caja: Rect, que: &str) {
        let der = pos2(caja.max.x - 16.0, caja.center().y);
        let escrito = texto(self.ui, der, Align2::RIGHT_CENTER, que, letra(12.0), TEXTO);
        piezas::icono(self.ui, Icono::Bien, pos2(escrito.min.x - 13.0, der.y), 14.0, TEXTO);
    }

    /// No, poco, medio o mucho, con lo que eso vale al lado.
    fn corte(&self, id: &str, y: f32, (nombre, nota): Paso, elegida: usize, valor: &str) -> Option<usize> {
        let h = self.t.hojas;
        let cruda = self.voz.cruda();
        let caja = self.tarjeta(0.0, y, ANCHO, 73.33);
        self.nombre(caja, 27.5, nombre);
        let no = h.no_se_apaga.replace("{}", h.capturas[self.voz.captura as usize].0);
        self.nota(caja, 16.0, 46.5, 320.0, if cruda { &no } else { nota });
        let en = pos2(caja.min.x + 400.0, caja.center().y);
        texto(self.ui, en, Align2::RIGHT_CENTER, valor, letra(12.0), SUAVE);
        let zona = self.en(416.0, y + 21.67, 320.0, 30.0);
        // Con captura cruda «No» queda apagado.
        self.selector(id, zona, &h.cuanto, elegida, true, usize::from(cruda)..4)
    }
}
