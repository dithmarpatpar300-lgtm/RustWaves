//! Qué hace el sonido de la PC cuando otra app se queda con el del celular. En
//! una llamada, de la app que sea, la PC sigue sonando: solo el micrófono es de
//! la llamada.

/// Cómo está el celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Libre,
    Timbra,
    /// Por teléfono o por una app: Android no dice cuál, ni hace falta.
    Llamada,
}

/// Quién tiene el sonido del celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Propio,
    /// Otra app, que lo devolverá al acabar.
    Prestado,
    Perdido,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    Suena,
    Espera,
    /// Se apaga: solo vuelve con un toque.
    Para,
    /// Acabó la llamada y el sonido no es de aquí: hay que pedirlo otra vez.
    Pide,
}

/// Lo que tarda una app en decir que está en llamada tras quedarse con el sonido.
const ESPERA_MS: i64 = 1_500;

/// `venia`: en la mirada anterior había una llamada. `desde_ms`: desde que otra
/// app se quedó con el sonido.
pub fn que_hacer(modo: Modo, foco: Foco, venia: bool, desde_ms: i64) -> Que {
    match (foco, modo) {
        (Foco::Propio, _) | (_, Modo::Llamada) => Que::Suena,
        // Que se oiga que llaman.
        (_, Modo::Timbra) => Que::Espera,
        (_, Modo::Libre) if venia => Que::Pide,
        (Foco::Perdido, _) if desde_ms >= ESPERA_MS => Que::Para,
        _ => Que::Espera,
    }
}

/// [`que_hacer`] con los números de Kotlin. `modo`, el de `AudioManager`; `foco`:
/// 0 propio, 1 prestado, 2 perdido. Devuelve 0 suena, 1 espera, 2 para, 3 pide.
pub fn en_numeros(modo: i32, foco: i32, venia: bool, desde_ms: i64) -> i32 {
    let modo = match modo {
        0 => Modo::Libre,
        1 => Modo::Timbra,
        _ => Modo::Llamada,
    };
    let foco = match foco {
        0 => Foco::Propio,
        1 => Foco::Prestado,
        _ => Foco::Perdido,
    };
    que_hacer(modo, foco, venia, desde_ms) as i32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AJENO: [Foco; 2] = [Foco::Prestado, Foco::Perdido];

    #[test]
    fn en_una_llamada_la_pc_sigue_sonando() {
        for foco in AJENO {
            assert_eq!(que_hacer(Modo::Llamada, foco, false, 0), Que::Suena);
            assert_eq!(que_hacer(Modo::Llamada, foco, true, 600_000), Que::Suena);
        }
    }

    #[test]
    fn si_la_app_avisa_tarde_no_se_apaga_antes() {
        // Primero se queda con el sonido y un momento después dice que es una llamada.
        assert_eq!(que_hacer(Modo::Libre, Foco::Perdido, false, 300), Que::Espera);
        assert_eq!(que_hacer(Modo::Llamada, Foco::Perdido, false, 900), Que::Suena);
    }

    #[test]
    fn mientras_timbra_calla_sin_apagarse() {
        for foco in AJENO {
            assert_eq!(que_hacer(Modo::Timbra, foco, false, 30_000), Que::Espera);
        }
    }

    #[test]
    fn otra_app_de_musica_la_sigue_apagando() {
        assert_eq!(que_hacer(Modo::Libre, Foco::Perdido, false, 5_000), Que::Para);
        assert_eq!(que_hacer(Modo::Libre, Foco::Prestado, false, 5_000), Que::Espera);
    }

    #[test]
    fn al_acabar_la_llamada_se_pide_el_sonido_otra_vez() {
        for foco in AJENO {
            assert_eq!(que_hacer(Modo::Libre, foco, true, 60_000), Que::Pide);
        }
        assert_eq!(que_hacer(Modo::Libre, Foco::Propio, true, 60_000), Que::Suena);
    }

    #[test]
    fn los_numeros_son_los_de_android() {
        // Llamada de una app, del teléfono y timbre.
        assert_eq!([3, 2, 1].map(|modo| en_numeros(modo, 1, false, 0)), [0, 0, 1]);
        assert_eq!(en_numeros(0, 2, false, 9_000), 2);
        assert_eq!(en_numeros(0, 2, true, 9_000), 3);
    }
}
