//! Qué pasos dan instalar y desinstalar, y en qué orden. Los pasos no saben
//! nada de Windows: se le piden a un `Sistema`, que las pruebas simulan.

mod obra;
mod real;
mod textos;
mod ventana;

use eframe::egui;

use crate::ventana::textos::Idioma;
pub use ventana::{Estado, Obra, Orden, Ventana};

/// Cómo se abren las ventanas de instalar y quitar. La usa también la que
/// revisa el dibujo.
pub fn como_abrir() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustWaves")
            .with_icon(egui::IconData { rgba: include_bytes!("../../icono.rgba").to_vec(), width: 64, height: 64 })
            .with_inner_size(ventana::TAMANO)
            .with_min_inner_size(ventana::TAMANO)
            .with_max_inner_size(ventana::TAMANO)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true),
        centered: true,
        ..Default::default()
    }
}

fn mostrar(inicial: Estado, hay_cable: bool) -> Result<(), String> {
    eframe::run_native(
        "RustWaves",
        como_abrir(),
        Box::new(move |cc| {
            let obra = obra::DeVerdad::nueva(cc.egui_ctx.clone(), inicial, hay_cable);
            Ok(Box::new(Ventana::nueva(cc, Box::new(obra), Idioma::del_sistema())))
        }),
    )
    .map_err(|e| e.to_string())
}

/// `--instalar`: solo desde la carpeta de paso que prepara
/// `setup-rustwaves.exe`, donde nadie sin permiso puede cambiar nada.
pub fn abrir_instalador() -> Result<(), String> {
    if !real::Windows::nuevo()?.desde(real::PREPARACION) {
        let es = paquete::en_espanol();
        let que = if es { "para instalar, abre setup-rustwaves.exe" } else { "to install, open setup-rustwaves.exe" };
        return Err(que.into());
    }
    mostrar(Estado::Elegir, obra::hay_cable())
}

/// `--desinstalar`: pide permiso, se muda fuera de la carpeta que va a borrar
/// y abre la ventana.
pub fn abrir_desinstalador() -> Result<(), String> {
    let windows = real::Windows::nuevo()?;
    if !real::es_administrador() {
        // Si la persona dice que no al permiso, no hay nada que contarle.
        let _ = real::pedir_permiso("--desinstalar");
        return Ok(());
    }
    if windows.desde_instalado() {
        return real::mudarse(&windows);
    }
    mostrar(Estado::Quitar, false)?;
    real::borrar_al_salir(&windows);
    Ok(())
}

/// El paquete del cable tal como estaba al armar este instalador.
pub struct Descarga {
    pub url: &'static str,
    pub bytes: u64,
    pub huella: [u8; 32],
}

/// VB-CABLE, de VB-Audio. Si cambian el archivo, se anota el nuevo y sale otro
/// instalador.
pub const CABLE: Descarga = Descarga {
    url: "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip",
    bytes: 1_324_680,
    huella: [
        0xbc, 0x44, 0xe8, 0x97, 0x41, 0x91, 0xa5, 0xa2, 0x42, 0x7d, 0x6c, 0x97, 0x9e, 0x2d, 0xab, 0x08, 0xdb, 0xb0,
        0x99, 0x25, 0xf3, 0xf4, 0x35, 0xdf, 0xa2, 0xf0, 0xba, 0x3e, 0x45, 0xb6, 0xeb, 0x90,
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Programa,
    Cortafuegos,
    Descarga,
    Cable,
}

/// Por qué el cable no quedó puesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Descarga,
    /// Lo bajado no es lo que se esperaba: no se abre.
    Huella,
    SinInstalar,
    Cancelado,
    /// VB-Audio ya no entrega ese archivo: reintentar no sirve.
    NoServido,
    /// No se llegó a abrir su instalador.
    NoAbierto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cable {
    YaEstaba,
    Instalado,
    NoPedido,
    Falta(Motivo),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hecho {
    pub cable: Cable,
    /// `false` si no se pudo poner la regla del cortafuegos.
    pub cortafuegos: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Está instalado con el `.msi`: hay que quitarlo antes.
    PorMsi,
    Sistema(String),
}

pub trait Sistema {
    fn hay_cable(&self) -> bool;
    fn hay_msi(&self) -> bool;
    /// Cierra el RustWaves instalado, si está abierto.
    fn cerrar_programa(&mut self) -> Result<(), String>;
    fn copiar_programa(&mut self) -> Result<(), String>;
    fn crear_acceso(&mut self) -> Result<(), String>;
    fn registrar(&mut self) -> Result<(), String>;
    fn abrir_cortafuegos(&mut self) -> Result<(), String>;
    /// Baja el paquete del cable y lo entrega. `avance` recibe los bytes que
    /// van y devuelve `false` para cortar.
    fn bajar_cable(&mut self, de: &Descarga, avance: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Motivo>;
    /// Abre el instalador de VB-Audio que se bajó y espera a que se cierre.
    fn correr_cable(&mut self) -> Result<(), Motivo>;
    fn quitar_cortafuegos(&mut self) -> Result<(), String>;
    fn quitar_acceso(&mut self) -> Result<(), String>;
    /// Quita el arranque con Windows solo si es el de este programa.
    fn quitar_arranque(&mut self) -> Result<(), String>;
    fn borrar_datos(&mut self) -> Result<(), String>;
    fn borrar_programa(&mut self) -> Result<(), String>;
    fn quitar_registro(&mut self) -> Result<(), String>;
}

/// `avisar` recibe el paso y los bytes bajados; devuelve `false` si la persona
/// canceló la descarga.
pub type Aviso<'a> = &'a mut dyn FnMut(Paso, u64) -> bool;

/// Instala el programa y, si se pide y falta, el cable.
pub fn instalar(s: &mut impl Sistema, cable: Option<&Descarga>, avisar: Aviso) -> Result<Hecho, Fallo> {
    if s.hay_msi() {
        return Err(Fallo::PorMsi);
    }
    avisar(Paso::Programa, 0);
    s.cerrar_programa()
        .and_then(|()| s.copiar_programa())
        // La entrada de «Aplicaciones» antes que nada más: si lo que sigue
        // falla, lo copiado se puede quitar.
        .and_then(|()| s.registrar())
        .and_then(|()| s.crear_acceso())
        .map_err(Fallo::Sistema)?;
    avisar(Paso::Cortafuegos, 0);
    // Sin la regla el programa queda instalado; se avisa al final.
    let cortafuegos = s.abrir_cortafuegos().is_ok();
    let cable = match cable {
        Some(de) => poner_cable(s, de, avisar),
        None if s.hay_cable() => Cable::YaEstaba,
        None => Cable::NoPedido,
    };
    Ok(Hecho { cable, cortafuegos })
}

/// Solo el cable: también sirve para reintentar.
pub fn poner_cable(s: &mut impl Sistema, de: &Descarga, avisar: Aviso) -> Cable {
    if s.hay_cable() {
        return Cable::YaEstaba;
    }
    if !avisar(Paso::Descarga, 0) {
        return Cable::Falta(Motivo::Cancelado);
    }
    let bajado = match s.bajar_cable(de, &mut |n| avisar(Paso::Descarga, n)) {
        Ok(bajado) => bajado,
        Err(motivo) => return Cable::Falta(motivo),
    };
    // Lo que no sea exactamente lo anotado al armar, no se abre.
    if bajado.len() as u64 != de.bytes || paquete::huella(&bajado) != de.huella {
        return Cable::Falta(Motivo::Huella);
    }
    // Última ocasión de cancelar: después se abre el instalador de VB-Audio.
    if !avisar(Paso::Cable, 0) {
        return Cable::Falta(Motivo::Cancelado);
    }
    match s.correr_cable() {
        Ok(()) if s.hay_cable() => Cable::Instalado,
        Ok(()) => Cable::Falta(Motivo::SinInstalar),
        Err(motivo) => Cable::Falta(motivo),
    }
}

/// Quita lo que se puso. Sigue aunque algo falle y devuelve los fallos. La
/// entrada de «Aplicaciones» se queda si el programa no se pudo borrar. El
/// cable no se toca: otros programas pueden usarlo.
pub fn desinstalar(s: &mut impl Sistema, borrar_datos: bool) -> Vec<String> {
    let mut fallos = Vec::new();
    let mut anotar = |hecho: Result<(), String>| {
        let bien = hecho.is_ok();
        fallos.extend(hecho.err());
        bien
    };
    anotar(s.cerrar_programa());
    anotar(s.quitar_cortafuegos());
    anotar(s.quitar_acceso());
    anotar(s.quitar_arranque());
    if borrar_datos {
        anotar(s.borrar_datos());
    }
    if anotar(s.borrar_programa()) {
        anotar(s.quitar_registro());
    }
    fallos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const BYTES: &[u8] = b"paquete del cable de mentira";

    fn de_mentira() -> Descarga {
        Descarga { url: "https://ejemplo", bytes: BYTES.len() as u64, huella: paquete::huella(BYTES) }
    }

    /// Apunta lo que se le pide.
    struct Simulado {
        pasos: Vec<&'static str>,
        cable: bool,
        msi: bool,
        bajado: Result<Vec<u8>, Motivo>,
        el_instalador_instala: bool,
        rotos: Vec<&'static str>,
    }

    impl Simulado {
        fn nuevo() -> Simulado {
            Simulado {
                pasos: Vec::new(),
                cable: false,
                msi: false,
                bajado: Ok(BYTES.to_vec()),
                el_instalador_instala: true,
                rotos: Vec::new(),
            }
        }

        fn hacer(&mut self, paso: &'static str) -> Result<(), String> {
            self.pasos.push(paso);
            if self.rotos.contains(&paso) { Err(format!("falló {paso}")) } else { Ok(()) }
        }
    }

    impl Sistema for Simulado {
        fn hay_cable(&self) -> bool {
            self.cable
        }
        fn hay_msi(&self) -> bool {
            self.msi
        }
        fn cerrar_programa(&mut self) -> Result<(), String> {
            self.hacer("cerrar")
        }
        fn copiar_programa(&mut self) -> Result<(), String> {
            self.hacer("copiar")
        }
        fn crear_acceso(&mut self) -> Result<(), String> {
            self.hacer("acceso")
        }
        fn registrar(&mut self) -> Result<(), String> {
            self.hacer("registro")
        }
        fn abrir_cortafuegos(&mut self) -> Result<(), String> {
            self.hacer("cortafuegos")
        }
        fn bajar_cable(&mut self, _: &Descarga, avance: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Motivo> {
            self.pasos.push("bajar");
            if !avance(3) {
                return Err(Motivo::Cancelado);
            }
            self.bajado.clone()
        }
        fn correr_cable(&mut self) -> Result<(), Motivo> {
            self.pasos.push("correr");
            self.cable = self.el_instalador_instala;
            Ok(())
        }
        fn quitar_cortafuegos(&mut self) -> Result<(), String> {
            self.hacer("-cortafuegos")
        }
        fn quitar_acceso(&mut self) -> Result<(), String> {
            self.hacer("-acceso")
        }
        fn quitar_arranque(&mut self) -> Result<(), String> {
            self.hacer("-arranque")
        }
        fn borrar_datos(&mut self) -> Result<(), String> {
            self.hacer("-datos")
        }
        fn borrar_programa(&mut self) -> Result<(), String> {
            self.hacer("-programa")
        }
        fn quitar_registro(&mut self) -> Result<(), String> {
            self.hacer("-registro")
        }
    }

    fn correr(s: &mut Simulado, con_cable: bool) -> Result<Hecho, Fallo> {
        instalar(s, con_cable.then_some(&de_mentira()), &mut |_, _| true)
    }

    #[test]
    fn instala_el_programa_y_despues_el_cable() {
        let mut s = Simulado::nuevo();
        let mut avisos = Vec::new();
        let hecho = instalar(&mut s, Some(&de_mentira()), &mut |paso, n| {
            avisos.push((paso, n));
            true
        });
        assert_eq!(hecho, Ok(Hecho { cable: Cable::Instalado, cortafuegos: true }));
        assert_eq!(s.pasos, ["cerrar", "copiar", "registro", "acceso", "cortafuegos", "bajar", "correr"]);
        let pasos: Vec<Paso> = avisos.iter().map(|a| a.0).collect();
        assert_eq!(pasos, [Paso::Programa, Paso::Cortafuegos, Paso::Descarga, Paso::Descarga, Paso::Cable]);
        assert_eq!(avisos[3].1, 3);
    }

    #[test]
    fn con_el_cable_puesto_o_sin_pedirlo_no_se_baja_nada() {
        let mut s = Simulado { cable: true, ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true).map(|h| h.cable), Ok(Cable::YaEstaba));
        assert!(!s.pasos.contains(&"bajar"));
        let mut s = Simulado::nuevo();
        assert_eq!(correr(&mut s, false).map(|h| h.cable), Ok(Cable::NoPedido));
        assert!(!s.pasos.contains(&"bajar"));
    }

    #[test]
    fn lo_que_no_coincide_con_la_huella_no_se_abre() {
        for otro in [b"paquete del cable de mentirA".to_vec(), Vec::new(), [BYTES, b"x"].concat()] {
            let mut s = Simulado { bajado: Ok(otro), ..Simulado::nuevo() };
            assert_eq!(correr(&mut s, true).map(|h| h.cable), Ok(Cable::Falta(Motivo::Huella)));
            assert!(!s.pasos.contains(&"correr"));
        }
    }

    #[test]
    fn sin_descarga_cancelado_o_cerrado_sin_instalar_el_programa_queda() {
        let mut s = Simulado { bajado: Err(Motivo::Descarga), ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true).map(|h| h.cable), Ok(Cable::Falta(Motivo::Descarga)));
        assert!(s.pasos.contains(&"copiar") && !s.pasos.contains(&"correr"));

        let mut s = Simulado::nuevo();
        let hecho = instalar(&mut s, Some(&de_mentira()), &mut |paso, _| paso != Paso::Descarga);
        assert_eq!(hecho.map(|h| h.cable), Ok(Cable::Falta(Motivo::Cancelado)));
        assert!(!s.pasos.contains(&"correr"));

        let mut s = Simulado { el_instalador_instala: false, ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true).map(|h| h.cable), Ok(Cable::Falta(Motivo::SinInstalar)));
    }

    #[test]
    fn un_fallo_del_cortafuegos_no_para_y_uno_al_copiar_si() {
        let mut s = Simulado { rotos: vec!["cortafuegos"], ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true), Ok(Hecho { cable: Cable::Instalado, cortafuegos: false }));
        let mut s = Simulado { rotos: vec!["copiar"], ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true), Err(Fallo::Sistema("falló copiar".into())));
        assert_eq!(s.pasos, ["cerrar", "copiar"]);
    }

    #[test]
    fn cancelar_cuando_ya_se_bajo_no_abre_el_instalador() {
        let mut s = Simulado::nuevo();
        let hecho = instalar(&mut s, Some(&de_mentira()), &mut |paso, _| paso != Paso::Cable);
        assert_eq!(hecho.map(|h| h.cable), Ok(Cable::Falta(Motivo::Cancelado)));
        assert!(!s.pasos.contains(&"correr"));
    }

    #[test]
    fn si_falla_el_acceso_ya_se_puede_desinstalar() {
        let mut s = Simulado { rotos: vec!["acceso"], ..Simulado::nuevo() };
        assert!(correr(&mut s, false).is_err());
        assert!(s.pasos.contains(&"registro"));
    }

    #[test]
    fn si_esta_instalado_con_el_msi_no_se_toca_nada() {
        let mut s = Simulado { msi: true, ..Simulado::nuevo() };
        assert_eq!(correr(&mut s, true), Err(Fallo::PorMsi));
        assert!(s.pasos.is_empty());
    }

    #[test]
    fn desinstalar_conserva_los_datos_salvo_que_se_pida_y_nunca_toca_el_cable() {
        let mut s = Simulado::nuevo();
        assert!(desinstalar(&mut s, false).is_empty());
        assert_eq!(s.pasos, ["cerrar", "-cortafuegos", "-acceso", "-arranque", "-programa", "-registro"]);
        let mut s = Simulado::nuevo();
        desinstalar(&mut s, true);
        assert!(s.pasos.contains(&"-datos"));
    }

    #[test]
    fn si_algo_falla_al_quitar_se_sigue_y_la_entrada_queda_para_reintentar() {
        let mut s = Simulado { rotos: vec!["-acceso"], ..Simulado::nuevo() };
        assert_eq!(desinstalar(&mut s, false), ["falló -acceso"]);
        assert!(s.pasos.contains(&"-registro"));
        let mut s = Simulado { rotos: vec!["-programa"], ..Simulado::nuevo() };
        assert_eq!(desinstalar(&mut s, false), ["falló -programa"]);
        assert!(!s.pasos.contains(&"-registro"));
    }
}
