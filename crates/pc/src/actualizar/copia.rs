//! Qué clase de copia es esta, que decide cómo se puede actualizar.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copia {
    /// La puso `setup-rustwaves.exe`.
    Instalada,
    Portable,
    /// La puso el `.msi`: se abre la página.
    Msi,
    /// Las sueltas y la de Linux: se abre la página.
    Suelta,
}

impl Copia {
    /// El archivo publicado con que se actualiza sola; las demás copias, desde
    /// la página.
    pub fn archivo(self) -> Option<&'static str> {
        match self {
            Copia::Instalada => Some(SETUP),
            Copia::Portable => Some(PORTABLE),
            Copia::Msi | Copia::Suelta => None,
        }
    }
}

/// El instalador y la portable que anuncia una versión nueva.
pub const SETUP: &str = "setup-rustwaves.exe";
const PORTABLE: &str = "RustWaves-portable-x64.zip";

/// Windows no distingue mayúsculas en las rutas.
pub fn misma_ruta(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

pub fn copia_de(programa: &Path, archivos_de_programa: Option<&Path>, hay_msi: bool) -> Copia {
    let Some(carpeta) = programa.parent() else { return Copia::Suelta };
    if carpeta.join("portable.txt").is_file() {
        // El relevo pone `rustwaves.exe`: con otro nombre se quedaría al lado.
        let se_llama = programa.file_name().is_some_and(|n| n.eq_ignore_ascii_case("rustwaves.exe"));
        return if se_llama { Copia::Portable } else { Copia::Suelta };
    }
    match archivos_de_programa {
        Some(archivos) if misma_ruta(carpeta, &archivos.join("RustWaves")) => {
            if hay_msi { Copia::Msi } else { Copia::Instalada }
        }
        _ => Copia::Suelta,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_sabe_de_que_clase_es_cada_copia() {
        let archivos = Path::new("Archivos de programa");
        let instalada = archivos.join("RustWaves").join("rustwaves.exe");
        assert_eq!(copia_de(&instalada, Some(archivos), false), Copia::Instalada);
        assert_eq!(copia_de(&instalada, Some(Path::new("archivos DE PROGRAMA")), false), Copia::Instalada);
        assert_eq!(copia_de(&instalada, Some(archivos), true), Copia::Msi);
        assert_eq!(copia_de(Path::new("otra/rustwaves.exe"), Some(archivos), true), Copia::Suelta);
        assert_eq!(copia_de(&instalada, None, false), Copia::Suelta);

        let suelta = std::env::temp_dir().join(format!("rustwaves-copia-{}", std::process::id()));
        std::fs::create_dir_all(&suelta).unwrap();
        std::fs::write(suelta.join("portable.txt"), "").unwrap();
        assert_eq!(copia_de(&suelta.join("rustwaves.exe"), Some(archivos), true), Copia::Portable);
        assert_eq!(copia_de(&suelta.join("RUSTWAVES.EXE"), Some(archivos), true), Copia::Portable);
        // Con otro nombre no se le puede relevar: se actualiza desde la página.
        assert_eq!(copia_de(&suelta.join("RustWaves 0.4.1.exe"), Some(archivos), true), Copia::Suelta);
        std::fs::remove_dir_all(&suelta).unwrap();
    }
}
