//! «Deshacer» tras elegir «Llamada» o «Grabación»: se recuerda, solo mientras
//! «Ajustes» está abierto, cómo estaba la voz antes.

use enlace::identidad::Huella;
use enlace::voz::{Campos, PERFIL, Perfil, TODOS, Voz};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Deshacer {
    de: Huella,
    antes: Voz,
    /// Cómo la dejó el perfil.
    queda: Voz,
}

impl Deshacer {
    /// Lo que se podrá deshacer al pedir un cambio. Mover cualquier otra cosa,
    /// o un perfil que no cambia nada, no deja nada que deshacer.
    pub(super) fn de(huella: Huella, antes: Voz, pedida: Voz, campos: Campos) -> Option<Deshacer> {
        if campos != PERFIL || pedida.perfil == Perfil::Propio {
            return None;
        }
        let queda = antes.aplicar(pedida, PERFIL);
        // El perfil es una etiqueta: cuenta lo que le hace a la voz.
        let cambia = Voz { perfil: antes.perfil, ..queda }.protegida() != antes.protegida();
        cambia.then_some(Deshacer { de: huella, antes, queda })
    }

    /// Si todavía vale: el mismo celular, conectado, y sin que nadie haya
    /// movido otra cosa (tampoco desde el celular).
    pub(super) fn vale(&self, elegido: Option<Huella>, en_linea: bool, ahora: Voz) -> bool {
        // El motor la guarda ya protegida.
        let igual = |v: Voz| ahora.protegida() == v.protegida();
        elegido == Some(self.de) && en_linea && (igual(self.antes) || igual(self.queda))
    }

    /// El perfil que la cambió.
    pub(super) fn por(&self) -> Perfil {
        self.queda.perfil
    }

    /// Lo que hay que pedir para volver. Un perfil que ya no da lo que había (una
    /// «Llamada» de la 0.6.0, sin limpieza) vuelve con sus valores sueltos.
    pub(super) fn pedir(&self) -> (Voz, Campos) {
        let por_nombre = self.antes.perfil != Perfil::Propio && self.queda.aplicar(self.antes, PERFIL) == self.antes;
        (self.antes, if por_nombre { PERFIL } else { TODOS & !PERFIL })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::identidad::Identidad;
    use enlace::voz::VOLUMEN;

    fn elegir(antes: Voz, perfil: Perfil) -> Option<Deshacer> {
        let huella = Identidad::nueva().unwrap().huella();
        Deshacer::de(huella, antes, Voz { perfil, ..antes }, PERFIL)
    }

    #[test]
    fn se_vuelve_exactamente_a_lo_de_antes() {
        // «Mi ajuste», con un volumen propio.
        let suya = Voz::default().aplicar(Voz { volumen: 70, ..Voz::default() }, VOLUMEN);
        assert_eq!(suya.perfil, Perfil::Propio);
        // Y un perfil con nombre.
        let llamada = suya.aplicar(Voz { perfil: Perfil::Llamada, ..suya }, PERFIL);
        for (antes, perfil) in [(suya, Perfil::Llamada), (llamada, Perfil::Grabacion)] {
            let d = elegir(antes, perfil).expect("cambia algo");
            assert_ne!(d.queda, antes);
            assert_eq!(d.por(), perfil);
            let (pedida, campos) = d.pedir();
            assert_eq!(d.queda.aplicar(pedida, campos), antes);
        }
    }

    #[test]
    fn una_llamada_de_antes_vuelve_sin_limpieza() {
        let llamada = Voz::default().aplicar(Voz { perfil: Perfil::Llamada, ..Voz::default() }, PERFIL);
        let antes = Voz { limpiar: false, ..llamada };
        let d = elegir(antes, Perfil::Grabacion).unwrap();
        let (pedida, campos) = d.pedir();
        assert_eq!(d.queda.aplicar(pedida, campos), Voz { perfil: Perfil::Propio, ..antes });
    }

    #[test]
    fn sin_cambio_no_hay_nada_que_deshacer() {
        let llamada = Voz::default().aplicar(Voz { perfil: Perfil::Llamada, ..Voz::default() }, PERFIL);
        assert_eq!(elegir(llamada, Perfil::Llamada), None);
        assert_eq!(elegir(llamada, Perfil::Propio), None);
        let huella = Identidad::nueva().unwrap().huella();
        assert_eq!(Deshacer::de(huella, llamada, Voz { volumen: 1, ..llamada }, VOLUMEN), None);
    }

    #[test]
    fn se_olvida_si_cambia_el_celular_la_conexion_u_otra_cosa() {
        let suya = Voz::default().aplicar(Voz { volumen: 70, ..Voz::default() }, VOLUMEN);
        let d = elegir(suya, Perfil::Llamada).unwrap();
        let de = Some(d.de);
        assert!(d.vale(de, true, d.queda) && d.vale(de, true, suya));
        assert!(!d.vale(Some(Identidad::nueva().unwrap().huella()), true, d.queda));
        assert!(!d.vale(de, false, d.queda));
        // El volumen, movido desde el celular.
        assert!(!d.vale(de, true, Voz { volumen: 12, ..d.queda }));
    }
}
