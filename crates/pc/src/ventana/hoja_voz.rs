//! «Cómo suena tu voz»: para qué se usa, el volumen e igualar la voz.

use eframe::egui::{Align2, pos2};
use enlace::voz::{LEJOS, NIVELAR, PERFIL, Perfil, VOLUMEN, Voz as AjustesVoz};

use super::Ventana;
use super::hojas::{Cambio, MITAD, Mesa};
use super::piezas::{TEXTO, ancho_de, enlace, letra, texto};
use crate::motor::Orden;

impl Ventana {
    pub(super) fn hoja_voz(&mut self, m: &Mesa) -> Cambio {
        let (h, voz) = (m.t.hojas, m.voz);
        let mut cambio = None;
        let hueco = m.rotulo_de_voz(h.para_que);
        self.con_deshacer(m, hueco);
        if let Some(n) = m.tres("perfil", h.perfiles, voz.perfil as usize) {
            cambio = Some((AjustesVoz { perfil: Perfil::TODOS[n], ..voz }, PERFIL));
        }
        let caja = m.tarjeta(0.0, 318.0, MITAD, 114.0);
        if let Some(volumen) = m.nivel("volumen", caja, h.volumen.0, voz.volumen, h.volumen.1) {
            cambio = Some((AjustesVoz { volumen, ..voz }, VOLUMEN));
        }
        let caja = m.tarjeta(MITAD + 8.0, 318.0, MITAD, 114.0);
        m.nombre(caja, 26.0, h.igualar);
        let zona = m.en(MITAD + 24.0, 318.0 + 39.0, MITAD - 32.0, 30.0);
        let elegido = usize::from(voz.nivelar) + usize::from(voz.lejos);
        if let Some(n) = m.selector("nivelar", zona, &h.niveles.map(|n| n.0), elegido, true, 0..3) {
            cambio = Some((AjustesVoz { nivelar: n > 0, lejos: n == 2, ..voz }, NIVELAR | LEJOS));
        }
        let menos = h.sube_menos.replace("{}", h.capturas[voz.captura as usize].0);
        m.nota(caja, 16.0, 83.5, MITAD - 32.0, if voz.lejos && voz.cruda() { &menos } else { h.niveles[elegido].1 });
        cambio
    }

    /// Un modo cambia varios ajustes de golpe: se dice, y se puede volver atrás.
    fn con_deshacer(&mut self, m: &Mesa, (de, hasta): (f32, f32)) {
        let Some(d) = self.deshacer else { return };
        let h = m.t.hojas;
        let dicho = h.cambio.replace("{}", h.perfiles[d.por() as usize].0);
        let ancho = ancho_de(m.ui, &dicho, letra(12.5));
        let todo = ancho + 8.0 + ancho_de(m.ui, h.deshacer, letra(13.0));
        let en = pos2((de + hasta - todo) / 2.0, m.cuerpo.min.y + 179.0);
        texto(m.ui, en, Align2::LEFT_CENTER, &dicho, letra(12.5), TEXTO);
        if enlace(m.ui, "deshacer", pos2(en.x + ancho + 8.0, en.y), Align2::LEFT_CENTER, h.deshacer) {
            self.deshacer = None;
            if let Some(huella) = m.elegido {
                let (pedida, campos) = d.pedir();
                self.fuente.ordenar(Orden::Ajustar(huella, pedida, campos));
            }
        }
    }
}
