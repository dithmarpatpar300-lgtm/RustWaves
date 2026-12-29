//! Lo que cambia según el sistema, elegido aquí y solo aquí: las dos mitades
//! ofrecen las mismas funciones.

use std::path::PathBuf;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;

/// Lo que hay en el portapapeles. Sin `Debug`: su contenido no va a registros.
#[allow(dead_code)] // En Linux solo hay «Nada».
pub enum Copiado {
    Nada,
    /// Otro programa lo tiene abierto.
    Ocupado,
    /// `privado`: quien lo copió pidió que no se guarde, como los gestores de claves.
    Texto { texto: String, privado: bool },
    /// Una captura, ya en PNG.
    Imagen(Vec<u8>),
    Archivos(Vec<PathBuf>),
}

/// Cómo quedó un archivo tras pasar por el antivirus y las reglas del sistema.
#[allow(dead_code)] // En Linux solo hay «Bien».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entregado {
    Bien,
    Virus,
    Politica,
    /// Ya no está, y no se dijo por qué.
    Falta,
}

/// Si es una dirección, lo único que se le pide abrir al sistema: con la ruta de
/// un archivo lo ejecutaría, y unas comillas se saldrían de la orden del navegador.
fn es_direccion(que: &str) -> bool {
    ["https://", "http://", "ms-settings:"].iter().any(|p| que.starts_with(p))
        && !que.contains(|c: char| c == '"' || c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn al_sistema_solo_se_le_pide_abrir_direcciones() {
        for si in ["https://ejemplo.pe/a?b=c#d", "http://ejemplo.pe:8080", "ms-settings:network-status"] {
            assert!(es_direccion(si), "{si}");
        }
        let no = [
            "explorer.exe", r"C:\a.exe", "file:///C:/a.exe", "", "HTTPS", "https:/a", "javascript:1",
            "https://a.pe/\" --otro", "https://a.pe/ b", "https://a.pe/\n", r"\\equipo\a.exe",
        ];
        for no in no {
            assert!(!es_direccion(no), "{no}");
        }
    }

    /// Por su nombre a secas, Windows busca primero junto al programa, donde
    /// podría haber un `explorer.exe` recibido.
    #[test]
    fn abrir_una_pagina_no_busca_un_programa_por_su_nombre() {
        let guia = include_str!("../ventana/guia.rs");
        assert!(!guia.contains("Command"), "la ventana lanza un programa por su cuenta");
        assert!(guia.contains("abrir_enlace("));
    }
}
