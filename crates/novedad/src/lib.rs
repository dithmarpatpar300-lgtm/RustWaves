//! Las versiones de RustWaves y el archivo firmado que anuncia una nueva. No
//! toca la red.

mod archivo;
mod claves;
mod memoria;
mod version;

pub use archivo::{Archivo, Fallo, Novedad, Oferta, coincide, leer, ofrece};
pub use claves::CLAVES;
pub use memoria::{Aviso, MAX_TEXTO, Memoria, VERSION_TXT, claves, decidir, direccion, direccion_de, recordar};
pub use version::{NoEsVersion, Version};

#[cfg(test)]
mod pruebas {
    #[test]
    fn las_claves_de_publicar_son_dos_de_verdad() {
        if let Some([una, otra]) = crate::CLAVES {
            assert!(una != otra && una != [0; 32] && otra != [0; 32]);
        }
    }
}
