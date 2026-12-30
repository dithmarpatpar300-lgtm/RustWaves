//! Por dónde se anda: las páginas de la ayuda y de los ajustes, una encima de
//! otra. Siempre se vuelve a la de debajo.

use eframe::egui::{Align, Align2, CornerRadius, Rect, Ui, pos2, vec2};

use super::hojas_textos::TextosHojas;
use super::piezas::{self, Icono, TEXTO, letra, negrita, texto, velo};
use super::textos::Textos;
use super::{Sitio, Ventana};
use crate::motor::Orden;

/// Cada página de «Ajustes».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hoja {
    Portada,
    Voz,
    Ruido,
    Fino,
    Efectos,
    Conexion,
    Ventana,
    /// Solo en Windows.
    Atajo,
    Letras,
    Partes,
    OtraFuente,
}

/// Lo que se abre encima de la ventana de siempre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pagina {
    /// «Cómo configurarlo».
    Guia,
    /// «Si no conecta».
    Conecta,
    /// «Conectar por cable».
    Cable,
    Acerca,
    Ajustes(Hoja),
}

/// Las dos partes que se abren desde la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Parte {
    Ayuda,
    Ajustes,
}

impl Parte {
    const fn entrada(self) -> Pagina {
        match self {
            Parte::Ayuda => Pagina::Guia,
            Parte::Ajustes => Pagina::Ajustes(Hoja::Portada),
        }
    }
}

/// Las páginas abiertas, de la primera a la que se ve.
#[derive(Debug, Default)]
pub(super) struct Pila(Vec<Pagina>);

impl Pila {
    pub(super) fn con(paginas: &[Pagina]) -> Pila {
        Pila(paginas.to_vec())
    }

    pub(super) fn arriba(&self) -> Option<Pagina> {
        self.0.last().copied()
    }

    pub(super) fn hondo(&self) -> usize {
        self.0.len()
    }

    /// En qué parte se está, y dónde empieza.
    fn entrada(&self) -> Option<(usize, Parte)> {
        self.0.iter().enumerate().rev().find_map(|(i, p)| {
            [Parte::Ayuda, Parte::Ajustes].into_iter().find(|parte| parte.entrada() == *p).map(|parte| (i, parte))
        })
    }

    pub(super) fn parte(&self) -> Option<Parte> {
        self.entrada().map(|(_, parte)| parte)
    }

    fn tiene(&self, parte: Parte) -> bool {
        self.0.contains(&parte.entrada())
    }

    fn abrir(&mut self, pagina: Pagina) {
        self.0.push(pagina);
    }

    /// Sube un nivel. Es lo único que hacen «Volver» y Escape.
    fn subir(&mut self) {
        self.0.pop();
    }

    /// La tuerca o «?»: abre su parte; dentro de ella, la cierra. Si su parte
    /// estaba debajo de la otra, baja hasta ella.
    fn tocar(&mut self, parte: Parte) {
        match self.entrada() {
            Some((i, esta)) if esta == parte || self.0[..i].contains(&parte.entrada()) => self.0.truncate(i),
            _ => self.0.push(parte.entrada()),
        }
    }
}

impl Ventana {
    /// Cambia de página. Al dejar la ayuda la primera vez, se da por leída.
    fn andar(&mut self, como: impl FnOnce(&mut Pila)) {
        let (guiaba, en_casa) = (self.pila.tiene(Parte::Ayuda), self.pila.arriba().is_none());
        como(&mut self.pila);
        if self.pila.arriba() != Some(Pagina::Acerca) {
            self.preguntando_actualizar = false;
        }
        // Fuera de «Ajustes» ya no se ve lo que se podría deshacer.
        if !self.pila.tiene(Parte::Ajustes) {
            self.deshacer = None;
        }
        let deja_la_guia = guiaba && !self.pila.tiene(Parte::Ayuda) && self.estrenando;
        // Los avisos ya leídos se quitan al dejar la lista.
        let deja_la_lista = en_casa && self.sitio == Sitio::Celulares && !self.emparejando;
        if deja_la_guia || deja_la_lista {
            self.fuente.ordenar(Orden::Entendido);
        }
    }

    pub(super) fn abrir_pagina(&mut self, pagina: Pagina) {
        self.andar(|pila| pila.abrir(pagina));
        if pagina == Pagina::Acerca {
            self.buscar_cual_es();
        }
    }

    pub(super) fn subir(&mut self) {
        self.andar(Pila::subir);
    }

    pub(super) fn tocar_parte(&mut self, parte: Parte) {
        self.andar(|pila| pila.tocar(parte));
        if parte == Parte::Ayuda {
            self.guia = Default::default();
        }
    }

    /// A «Empareja tu celular», se esté donde se esté. No va por `andar`: dejar la ayuda
    /// o la lista manda `Entendido`, y eso anularía lo que se va a enseñar.
    pub(super) fn a_emparejar(&mut self) {
        (self.pila, self.eligiendo, self.deshacer) = (Pila::default(), None, None);
        (self.no_conecta, self.cable.invito, self.preguntando_actualizar) = (false, false, false);
    }

    /// Recién emparejado se empieza por la ayuda.
    pub(super) fn estrenar(&mut self, recien: bool) {
        // Emparejado desde «Conectar por cable», ahí mismo se ve conectado.
        if recien && !self.estrenando && self.pila.arriba() != Some(Pagina::Cable) {
            (self.pila, self.guia) = (Pila::con(&[Pagina::Guia]), Default::default());
        }
        self.estrenando = recien;
    }

    /// Lo que se lee arriba: la página, y de cuál cuelga.
    fn titulo_de_pagina(&self, t: &Textos, pagina: Pagina) -> String {
        let h: &TextosHojas = t.hojas;
        match pagina {
            Pagina::Guia => t.guia.titulo.into(),
            Pagina::Conecta => h.si_no_conecta.into(),
            Pagina::Cable => t.cable.arriba.into(),
            Pagina::Acerca => t.guia.acerca.into(),
            Pagina::Ajustes(Hoja::Portada) => h.ajustes.into(),
            Pagina::Ajustes(hoja) => format!("{} › {}", h.ajustes, h.nombre(hoja)),
        }
    }

    /// «‹ Volver» y el nombre de la página, en el sitio de las pestañas.
    pub(super) fn volver_y_titulo(&mut self, ui: &Ui, barra: Rect, t: &Textos, pagina: Pagina) {
        let medio = barra.center().y;
        let galera = ui.painter().layout_no_wrap(t.volver.into(), letra(13.0), TEXTO);
        let izq = barra.min.x + 196.0;
        let zona = Rect::from_min_size(pos2(izq, medio - 16.0), vec2(galera.size().x + 40.0, 32.0));
        let (tocado, encima) = piezas::zona(ui, "volver-pagina", zona);
        if encima {
            ui.painter().rect_filled(zona, CornerRadius::same(16), velo(0.08));
        }
        piezas::icono(ui, Icono::Volver, pos2(izq + 15.0, medio), 18.0, TEXTO);
        ui.painter().galley(pos2(izq + 28.0, medio - galera.size().y / 2.0), galera, TEXTO);
        piezas::aro(ui, "volver-pagina", zona, 16);

        let (corre, aparece) = self.transito.titulo(ui.ctx());
        let en = pos2(zona.max.x + 8.0 + corre, medio);
        let titulo = self.titulo_de_pagina(t, pagina);
        texto(ui, en, Align2([Align::Min, Align::Center]), &titulo, negrita(14.0), piezas::con_alfa(TEXTO, aparece));
        if tocado {
            self.subir();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tuerca_y_la_ayuda_cierran_lo_suyo_y_abren_lo_otro() {
        let mut p = Pila::default();
        p.tocar(Parte::Ajustes);
        p.abrir(Pagina::Ajustes(Hoja::Ruido));
        // La ayuda, encima de esa página; y se vuelve a ella.
        p.tocar(Parte::Ayuda);
        assert_eq!(p.arriba(), Some(Pagina::Guia));
        p.tocar(Parte::Ajustes);
        assert_eq!(p.arriba(), Some(Pagina::Ajustes(Hoja::Ruido)));
        // Desde cualquier página, la tuerca lo cierra todo.
        p.tocar(Parte::Ajustes);
        assert_eq!(p.arriba(), None);
    }

    #[test]
    fn de_acerca_de_se_vuelve_a_donde_se_entro() {
        for parte in [Parte::Ayuda, Parte::Ajustes] {
            let mut p = Pila::default();
            p.tocar(parte);
            p.abrir(Pagina::Acerca);
            assert_eq!(p.parte(), Some(parte));
            p.subir();
            assert_eq!(p.arriba(), Some(parte.entrada()));
        }
    }
}
