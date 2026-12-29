//! Lo que se ofrece y lo que se contesta en un envío: tipos, topes y bytes, sin red.
//!
//! Los nombres, textos y enlaces son de la persona: no van a registros ni a
//! errores, y por eso `Archivo` y `Oferta` no enseñan nada en `Debug`.

use std::fmt;

use crate::direccion::{Dicho, leer_texto};
use crate::nombre::{MAX_NOMBRE_ARCHIVO, limpio};

pub const MAX_ARCHIVOS: usize = 100;
pub const MAX_ARCHIVO: u64 = 2 << 30;
pub const MAX_TOTAL: u64 = 4 << 30;
/// Letras de un texto o de un enlace, como mucho.
pub const MAX_LETRAS: usize = 1000;
/// Bytes de una oferta, como mucho: cien nombres largos caben.
pub const MAX_OFERTA: usize = 24 * 1024;
/// Bytes de una respuesta.
pub const RESPUESTA: usize = 25;

const ARCHIVOS: u8 = 1;
const TEXTO: u8 = 2;
const ENLACE: u8 = 3;

#[derive(Clone, PartialEq, Eq)]
pub struct Archivo {
    pub nombre: String,
    pub tamano: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Oferta {
    Archivos(Vec<Archivo>),
    /// `privado`: quien lo copió lo marcó así, como una clave.
    Texto { texto: String, privado: bool },
    Enlace(String),
}

impl fmt::Debug for Archivo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("un archivo")
    }
}

impl fmt::Debug for Oferta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Oferta::Archivos(a) => write!(f, "{} archivos", a.len()),
            Oferta::Texto { .. } => f.write_str("un texto"),
            Oferta::Enlace(_) => f.write_str("un enlace"),
        }
    }
}

/// Lo que contesta quien recibe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    /// Un bit por archivo, en el orden de la lista.
    Acepta(u128),
    /// Un texto o un enlace ya está a la vista.
    Recibido,
    Rechazado,
    NadieContesto,
    Ocupado,
    /// La persona apagó recibir de este equipo.
    NoRecibo,
    /// Demasiados rechazos seguidos: los segundos que faltan.
    EnPausa(u64),
    /// Los bytes que faltan.
    SinEspacio(u64),
    /// La app no está en pantalla y no puede avisar.
    NoALaVista,
    NoValida,
    NoEntiendo,
}

/// Cómo acabó un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resultado {
    Guardado,
    NoAceptado,
    /// Quien recibe no permite este tipo.
    NoPermitido,
    Antivirus,
    /// No se pudo marcar como venido de fuera, y sin eso no se deja.
    SinProteger,
    /// El sistema no dejó guardarlo.
    NoLoDejo,
    /// Quien envía no pudo leerlo.
    NoSeLeyo,
    SinEspacio,
    Fallo,
}

/// Por qué acaba un envío ya aceptado; también es el código con que se corta su
/// canal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motivo {
    Listo,
    Cancelado,
    SinAvance,
    NoValida,
    Corte,
}

impl Motivo {
    pub(crate) fn de(codigo: u64) -> Motivo {
        match codigo {
            0 => Motivo::Listo,
            1 => Motivo::Cancelado,
            2 => Motivo::SinAvance,
            3 => Motivo::NoValida,
            _ => Motivo::Corte,
        }
    }
}

/// Si un texto o un enlace trae algo y no pasa de sus letras.
fn es_corto(texto: &str) -> bool {
    !texto.is_empty() && texto.chars().nth(MAX_LETRAS).is_none()
}

fn caben(archivos: &[Archivo]) -> bool {
    let total = archivos.iter().try_fold(0u64, |suma, a| suma.checked_add(a.tamano));
    (1..=MAX_ARCHIVOS).contains(&archivos.len())
        && archivos.iter().all(|a| a.tamano <= MAX_ARCHIVO)
        && total.is_some_and(|t| t <= MAX_TOTAL)
}

impl Oferta {
    /// La clase, el largo y el cuerpo. `None` si no cumple los topes.
    pub fn codificar(&self) -> Option<Vec<u8>> {
        let (clase, cuerpo) = match self {
            Oferta::Archivos(archivos) if caben(archivos) => {
                let mut cuerpo = vec![archivos.len() as u8];
                for a in archivos {
                    if a.nombre.len() > MAX_NOMBRE_ARCHIVO {
                        return None;
                    }
                    cuerpo.extend(a.tamano.to_be_bytes());
                    cuerpo.push(a.nombre.len() as u8);
                    cuerpo.extend(a.nombre.as_bytes());
                }
                (ARCHIVOS, cuerpo)
            }
            Oferta::Texto { texto, privado } if es_corto(texto) => {
                (TEXTO, [&[u8::from(*privado)], texto.as_bytes()].concat())
            }
            Oferta::Enlace(enlace) if es_corto(enlace) => (ENLACE, [&[0], enlace.as_bytes()].concat()),
            _ => return None,
        };
        Some([&[clase][..], &(cuerpo.len() as u32).to_be_bytes(), &cuerpo].concat())
    }

    /// El largo del cuerpo que anuncia la cabeza, si se entiende y cabe: se mira
    /// antes de reservar memoria.
    pub(crate) fn largo([clase, largo @ ..]: [u8; 5]) -> Result<usize, Respuesta> {
        if !(ARCHIVOS..=ENLACE).contains(&clase) {
            return Err(Respuesta::NoEntiendo);
        }
        let largo = u32::from_be_bytes(largo) as usize;
        if largo <= MAX_OFERTA { Ok(largo) } else { Err(Respuesta::NoValida) }
    }

    /// Lo que se enseña, se escribe y se copia sale ya limpio de aquí. `None` si
    /// no cumple los topes, o si sobra o falta un byte.
    pub fn leer(clase: u8, cuerpo: &[u8]) -> Option<Oferta> {
        if clase == ARCHIVOS {
            return leer_archivos(cuerpo);
        }
        let (&banderas, texto) = cuerpo.split_first()?;
        let texto = std::str::from_utf8(texto).ok().filter(|t| es_corto(t))?;
        let texto = match leer_texto(texto) {
            Dicho::Enlace(d) | Dicho::Raro(d) if clase == ENLACE => return Some(Oferta::Enlace(d.entera().into())),
            // Un texto con forma de enlace sigue siendo el texto que se mandó.
            Dicho::Enlace(_) | Dicho::Raro(_) => texto.into(),
            // Uno que se anuncia como enlace y no lo es se enseña como texto.
            Dicho::Texto(limpio) => limpio,
        };
        (!texto.is_empty()).then_some(Oferta::Texto { texto, privado: banderas & 1 != 0 })
    }

    pub(crate) fn archivos(&self) -> &[Archivo] {
        match self {
            Oferta::Archivos(a) => a,
            _ => &[],
        }
    }
}

fn leer_archivos(cuerpo: &[u8]) -> Option<Oferta> {
    let (&cuantos, mut resto) = cuerpo.split_first()?;
    let mut archivos = Vec::new();
    for _ in 0..cuantos {
        let (&tamano, sigue) = resto.split_first_chunk()?;
        let (&largo, sigue) = sigue.split_first()?;
        let (nombre, sigue) = sigue.split_at_checked(usize::from(largo))?;
        if nombre.len() > MAX_NOMBRE_ARCHIVO {
            return None;
        }
        let nombre = limpio(std::str::from_utf8(nombre).ok()?, MAX_NOMBRE_ARCHIVO);
        archivos.push(Archivo { nombre, tamano: u64::from_be_bytes(tamano) });
        resto = sigue;
    }
    (resto.is_empty() && caben(&archivos)).then_some(Oferta::Archivos(archivos))
}

impl Respuesta {
    pub fn codificar(self) -> [u8; RESPUESTA] {
        let (codigo, dato, aceptados) = match self {
            Respuesta::Acepta(aceptados) => (0, 0, aceptados),
            Respuesta::Recibido => (1, 0, 0),
            Respuesta::Rechazado => (2, 0, 0),
            Respuesta::NadieContesto => (3, 0, 0),
            Respuesta::Ocupado => (4, 0, 0),
            Respuesta::NoRecibo => (5, 0, 0),
            Respuesta::EnPausa(segundos) => (6, segundos, 0),
            Respuesta::SinEspacio(faltan) => (7, faltan, 0),
            Respuesta::NoALaVista => (8, 0, 0),
            Respuesta::NoValida => (9, 0, 0),
            Respuesta::NoEntiendo => (10, 0, 0),
        };
        let mut bytes = [codigo; RESPUESTA];
        bytes[1..9].copy_from_slice(&u64::to_be_bytes(dato));
        bytes[9..].copy_from_slice(&u128::to_be_bytes(aceptados));
        bytes
    }

    pub fn leer(bytes: &[u8; RESPUESTA]) -> Option<Respuesta> {
        let (&codigo, resto) = bytes.split_first()?;
        let (&dato, resto) = resto.split_first_chunk()?;
        let dato = u64::from_be_bytes(dato);
        Some(match codigo {
            0 => Respuesta::Acepta(u128::from_be_bytes(*resto.first_chunk()?)),
            1 => Respuesta::Recibido,
            2 => Respuesta::Rechazado,
            3 => Respuesta::NadieContesto,
            4 => Respuesta::Ocupado,
            5 => Respuesta::NoRecibo,
            6 => Respuesta::EnPausa(dato),
            7 => Respuesta::SinEspacio(dato),
            8 => Respuesta::NoALaVista,
            9 => Respuesta::NoValida,
            10 => Respuesta::NoEntiendo,
            _ => return None,
        })
    }
}

impl Resultado {
    pub(crate) fn leer(codigo: u8) -> Option<Resultado> {
        Some(match codigo {
            0 => Resultado::Guardado,
            1 => Resultado::NoAceptado,
            2 => Resultado::NoPermitido,
            3 => Resultado::Antivirus,
            4 => Resultado::SinProteger,
            5 => Resultado::NoLoDejo,
            6 => Resultado::NoSeLeyo,
            7 => Resultado::SinEspacio,
            8 => Resultado::Fallo,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn archivo(nombre: &str, tamano: u64) -> Archivo {
        Archivo { nombre: nombre.into(), tamano }
    }

    fn leer(bytes: &[u8]) -> Option<Oferta> {
        let (&cabeza, cuerpo) = bytes.split_first_chunk::<5>()?;
        if Oferta::largo(cabeza) != Ok(cuerpo.len()) {
            return None;
        }
        Oferta::leer(cabeza[0], cuerpo)
    }

    #[test]
    fn las_ofertas_van_y_vuelven() {
        for oferta in [
            Oferta::Archivos(vec![archivo("Playa.jpg", 258), archivo("año nuevo.pdf", 0)]),
            Oferta::Texto { texto: "ñu\n\t😀".into(), privado: true },
            Oferta::Texto { texto: "hola".into(), privado: false },
            Oferta::Enlace("https://ejemplo.pe/a?b=1#c".into()),
        ] {
            assert!(leer(&oferta.codificar().unwrap()) == Some(oferta));
        }
    }

    #[test]
    fn los_topes_se_miran_al_mandar_y_al_recibir() {
        let salen = |a: Vec<Archivo>| Oferta::Archivos(a).codificar().is_some();
        assert!(salen(vec![archivo("a", MAX_ARCHIVO); 2]), "4 GB justos");
        assert!(!salen(vec![archivo("a", MAX_ARCHIVO), archivo("a", MAX_ARCHIVO), archivo("a", 1)]));
        assert!(!salen(vec![archivo("a", MAX_ARCHIVO + 1)]));
        assert!(!salen(Vec::new()));
        assert!(!salen(vec![archivo("a", 0); 101]));
        assert!(!salen(vec![archivo(&"a".repeat(201), 0)]));

        // Cien nombres del largo mayor caben.
        let cien = Oferta::Archivos(vec![archivo(&"a".repeat(200), 1); 100]).codificar().unwrap();
        assert!(cien.len() - 5 <= MAX_OFERTA);
        assert!(leer(&cien).is_some());

        let archivos = |cuantos: u8, tamano: u64, puestos: usize| {
            let uno = [&tamano.to_be_bytes()[..], &[1, b'a']].concat();
            Oferta::leer(ARCHIVOS, &[&[cuantos][..], &uno.repeat(puestos)].concat())
        };
        assert!(archivos(2, MAX_ARCHIVO, 2).is_some());
        assert!(archivos(3, MAX_ARCHIVO, 3).is_none(), "pasa del total");
        assert!(archivos(1, MAX_ARCHIVO + 1, 1).is_none());
        assert!(archivos(2, u64::MAX, 2).is_none(), "la suma no da la vuelta");
        assert!(archivos(0, 0, 0).is_none());
        assert!(archivos(101, 0, 101).is_none());
        assert!(archivos(2, 1, 1).is_none(), "falta uno");
        assert!(archivos(1, 1, 2).is_none(), "sobra uno");
        assert!(Oferta::leer(ARCHIVOS, &[&[1][..], &[0; 8], &[201], &[b'a'; 201]].concat()).is_none());
        assert!(Oferta::leer(ARCHIVOS, &[1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0xFF]).is_none(), "no es UTF-8");
    }

    #[test]
    fn la_cabeza_se_mira_antes_de_reservar() {
        assert_eq!(Oferta::largo([1, 0, 0, 0x60, 0]), Ok(MAX_OFERTA));
        assert_eq!(Oferta::largo([1, 0, 0, 0x60, 1]), Err(Respuesta::NoValida));
        assert_eq!(Oferta::largo([2, 0xFF, 0xFF, 0xFF, 0xFF]), Err(Respuesta::NoValida));
        assert_eq!(Oferta::largo([4, 0, 0, 0, 1]), Err(Respuesta::NoEntiendo));
        assert_eq!(Oferta::largo([0, 0, 0, 0, 1]), Err(Respuesta::NoEntiendo));
    }

    /// Mil letras de verdad, no mil bytes.
    #[test]
    fn un_texto_se_cuenta_por_letras() {
        let texto = |n: usize| Oferta::Texto { texto: "😀".repeat(n), privado: false };
        assert!(leer(&texto(1000).codificar().unwrap()) == Some(texto(1000)));
        assert!(texto(1001).codificar().is_none());
        assert!(Oferta::leer(TEXTO, &[&[0][..], "ñ".repeat(1001).as_bytes()].concat()).is_none());
        assert!(texto(0).codificar().is_none() && Oferta::leer(TEXTO, &[0]).is_none());
        assert!(Oferta::leer(ENLACE, &[]).is_none());
    }

    #[test]
    fn lo_recibido_sale_limpio() {
        let malo = [&[1][..], &[0; 8], &[21], br"..\..\Startup\x\a.exe"].concat();
        assert!(Oferta::leer(ARCHIVOS, &malo) == Some(Oferta::Archivos(vec![archivo("a.exe", 0)])));
        // Un enlace que no lo es se queda en texto: no llevará «Abrir».
        let falso = [&[0][..], b"file:///C:/x"].concat();
        assert!(matches!(Oferta::leer(ENLACE, &falso), Some(Oferta::Texto { privado: false, .. })));
    }

    #[test]
    fn las_respuestas_van_y_vuelven() {
        for respuesta in [
            Respuesta::Acepta(1 << 99 | 0b101),
            Respuesta::Recibido,
            Respuesta::Rechazado,
            Respuesta::NadieContesto,
            Respuesta::Ocupado,
            Respuesta::NoRecibo,
            Respuesta::EnPausa(600),
            Respuesta::SinEspacio(u64::MAX),
            Respuesta::NoALaVista,
            Respuesta::NoValida,
            Respuesta::NoEntiendo,
        ] {
            assert_eq!(Respuesta::leer(&respuesta.codificar()), Some(respuesta));
        }
        assert_eq!(Respuesta::leer(&[11; RESPUESTA]), None);
    }

    #[test]
    fn cada_resultado_y_cada_motivo_vuelve_a_ser_el_mismo() {
        for codigo in 0..=8 {
            assert_eq!(Resultado::leer(codigo).map(|r| r as u8), Some(codigo));
        }
        assert_eq!(Resultado::leer(9), None);
        for codigo in 0..=4 {
            assert_eq!(Motivo::de(codigo) as u64, codigo);
        }
        assert_eq!(Motivo::de(99), Motivo::Corte);
    }

    #[test]
    fn ni_los_nombres_ni_los_textos_salen_en_un_registro() {
        let secreto = "secreto".to_string();
        for oferta in [
            Oferta::Archivos(vec![archivo(&secreto, 77)]),
            Oferta::Texto { texto: secreto.clone(), privado: true },
            Oferta::Enlace(secreto.clone()),
        ] {
            assert!(!format!("{oferta:?} {:?}", oferta.archivos()).contains(&secreto));
        }
    }
}
