//! Lo que esta PC le cuenta de sí al celular emparejado: cómo se llama, qué
//! direcciones tiene y desde cuándo está encendida y despierta. Con eso él la
//! busca si cambia de dirección, y puede decir por qué se fue.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use enlace::aparatos::{DeEstaPc, Suspension};
use enlace::estado::Mensaje;

use crate::plataforma::{bateria, nombre_en_la_red, relojes};
use crate::{Mezcla, cerrojo};

/// Un hueco más corto es la precisión de los relojes, no una suspensión.
const SUENO: Duration = Duration::from_secs(5);

/// Lo que se sabe del sueño de esta PC desde que se abrió el programa.
#[derive(Default)]
pub(crate) struct Propia {
    /// Cuánto lleva encendida y cuánto despierta, la última vez que se miró. La
    /// primera es solo el punto de partida: con el inicio rápido de Windows,
    /// apagar la PC también es hibernar, y eso no es que estuviera dormida.
    relojes: Option<(Duration, Duration)>,
    /// Cuánto durmió la última vez y con qué reloj despertó.
    sueno: Option<(Duration, Duration)>,
    /// Donde escucha, la primera; detrás, las demás que tiene.
    direcciones: Vec<Ipv4Addr>,
    /// Otra forma de leer la batería: para las pruebas.
    bateria: Option<LeerBateria>,
}

/// Cómo se lee la batería de esta PC: la carga y si se está cargando.
pub(crate) type LeerBateria = fn() -> Option<(u8, bool)>;

impl Propia {
    fn mirar(&mut self, ahora @ (encendida, despierta): (Duration, Duration)) {
        if let Some((antes, despierta_antes)) = self.relojes.replace(ahora) {
            let paso = encendida.saturating_sub(antes);
            let duro = paso.saturating_sub(despierta.saturating_sub(despierta_antes));
            if duro >= SUENO {
                self.sueno = Some((duro, encendida));
            }
        }
    }

    fn contar(&self, nombre: String) -> DeEstaPc {
        let encendida = self.relojes.unwrap_or_default().0;
        let suspension = self.sueno.map(|(duro, desperto)| Suspension {
            duro: segundos(duro),
            hace: segundos(encendida.saturating_sub(desperto)),
        });
        DeEstaPc { encendida: segundos(encendida), suspension, nombre, direcciones: self.direcciones.clone() }
    }
}

fn segundos(cuanto: Duration) -> u32 {
    u32::try_from(cuanto.as_secs()).unwrap_or(u32::MAX)
}

/// Si con lo que se le dice al celular puede preguntar por esta PC: se mira
/// como le llega, porque un nombre que no sirve sale vacío.
pub(crate) fn se_puede_buscar(dice: DeEstaPc) -> bool {
    let llega = Mensaje::leer(&Mensaje::DeEstaPc(dice).codificar());
    matches!(llega, Some(Mensaje::DeEstaPc(pc)) if !pc.nombre.is_empty())
}

impl Mezcla {
    /// Una vez por segundo: así se sabe cuándo despertó.
    pub(crate) fn mirar_sueno(&self) {
        cerrojo(&self.propia).mirar(relojes());
    }

    /// Dónde se escucha y qué otras direcciones tiene esta PC.
    pub fn fijar_direcciones(&self, escucha: IpAddr, otras: &[IpAddr]) {
        let todas = std::iter::once(&escucha).chain(otras.iter().filter(|ip| **ip != escucha));
        let v4 = todas.filter_map(|ip| if let IpAddr::V4(v4) = ip { Some(*v4) } else { None });
        cerrojo(&self.propia).direcciones = v4.collect();
    }

    /// Para las pruebas: la PC que las corre puede no tener batería.
    pub fn fijar_bateria(&self, lector: LeerBateria) {
        cerrojo(&self.propia).bateria = Some(lector);
    }

    pub(crate) fn lector_de_bateria(&self) -> LeerBateria {
        cerrojo(&self.propia).bateria.unwrap_or(bateria)
    }

    pub(crate) fn de_esta_pc(&self) -> DeEstaPc {
        let nombre = nombre_en_la_red();
        let mut propia = cerrojo(&self.propia);
        // El celular puede volver antes que el reloj de cada segundo.
        propia.mirar(relojes());
        propia.contar(nombre)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const fn s(segundos: u64) -> Duration {
        Duration::from_secs(segundos)
    }

    fn suspension(propia: &Propia) -> Option<(u32, u32)> {
        propia.contar(String::new()).suspension.map(|s| (s.duro, s.hace))
    }

    #[test]
    fn dormir_se_nota_y_se_sabe_hace_cuanto() {
        let mut propia = Propia::default();
        // Lo que durmió antes de abrir el programa no cuenta.
        propia.mirar((s(10_000), s(4_000)));
        propia.mirar((s(10_001), s(4_001)));
        assert_eq!(suspension(&propia), None);
        propia.mirar((s(10_842), s(4_002)));
        assert_eq!(suspension(&propia), Some((840, 0)));
        propia.mirar((s(10_849), s(4_009)));
        assert_eq!(suspension(&propia), Some((840, 7)));
        assert_eq!(propia.contar("PC".into()).encendida, 10_849);
        // La última es la que vale.
        propia.mirar((s(10_910), s(4_010)));
        assert_eq!(suspension(&propia), Some((60, 0)));
    }

    /// El programa parado un rato (la PC muy cargada) no es que durmiera.
    #[test]
    fn ir_lento_no_es_dormir() {
        let mut propia = Propia::default();
        propia.mirar((s(100), s(100)));
        propia.mirar((s(160), s(160)));
        propia.mirar((Duration::from_millis(161_016), s(160)));
        assert_eq!(suspension(&propia), None);
    }

    #[test]
    fn los_relojes_y_el_nombre_de_verdad() {
        let (encendida, despierta) = relojes();
        assert!(!despierta.is_zero() && despierta <= encendida + s(1), "{encendida:?} {despierta:?}");
        std::thread::sleep(Duration::from_millis(60));
        let (luego, _) = relojes();
        assert!(luego > encendida && luego < encendida + s(5));
        assert!(!nombre_en_la_red().is_empty());
    }

    #[test]
    fn un_nombre_que_le_llega_vacio_no_sirve_para_buscarla() {
        for (nombre, sirve) in [("PC-1", true), ("", false), ("mi_pc", false), ("compañía", false)] {
            assert_eq!(se_puede_buscar(Propia::default().contar(nombre.into())), sirve, "{nombre}");
        }
    }

    #[test]
    fn la_direccion_donde_escucha_va_la_primera_y_una_vez() {
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let ip = |n| IpAddr::from([10, 0, 0, n]);
        mezcla.fijar_direcciones(ip(3), &[ip(1), ip(3), "::1".parse().unwrap()]);
        assert_eq!(mezcla.de_esta_pc().direcciones, [3, 1].map(|n| Ipv4Addr::new(10, 0, 0, n)));
    }
}
