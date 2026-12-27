use std::ops::Deref;
use std::path::{Path, PathBuf};

/// Una carpeta propia de cada prueba: vacía al empezar y borrada al terminar, también si la prueba falla.
pub(crate) struct Carpeta(PathBuf);

impl Carpeta {
    pub(crate) fn nueva(nombre: &str) -> Self {
        let ruta = std::env::temp_dir().join(format!("rustwaves-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        std::fs::create_dir_all(&ruta).unwrap();
        Self(ruta)
    }
}

impl Deref for Carpeta {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
