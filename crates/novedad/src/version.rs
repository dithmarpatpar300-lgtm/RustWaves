use std::fmt;
use std::str::FromStr;

/// Tres números, como `0.4.1`. El orden de los campos es el de comparación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Version {
    pub mayor: u8,
    pub menor: u8,
    pub parche: u8,
}

impl Version {
    /// La de este programa, la del `Cargo.toml` del espacio de trabajo.
    pub const ESTA: Version = Version {
        mayor: numero(env!("CARGO_PKG_VERSION_MAJOR")),
        menor: numero(env!("CARGO_PKG_VERSION_MINOR")),
        parche: numero(env!("CARGO_PKG_VERSION_PATCH")),
    };
}

/// Un número de la versión, al compilar: si no cabe en un byte, no compila.
const fn numero(texto: &str) -> u8 {
    match u8::from_str_radix(texto, 10) {
        Ok(n) => n,
        Err(_) => panic!("la versión no cabe en un byte"),
    }
}

/// Lo que se lee no es una versión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoEsVersion;

impl FromStr for Version {
    type Err = NoEsVersion;

    /// Solo `n.n.n`, sin espacios, signos ni ceros de más.
    fn from_str(texto: &str) -> Result<Version, NoEsVersion> {
        let mut partes = texto.split('.').map(|parte| {
            let sin_adornos = parte.bytes().all(|b| b.is_ascii_digit()) && !(parte.len() > 1 && parte.starts_with('0'));
            parte.parse::<u8>().ok().filter(|_| sin_adornos).ok_or(NoEsVersion)
        });
        let mut siguiente = || partes.next().ok_or(NoEsVersion)?;
        let version = Version { mayor: siguiente()?, menor: siguiente()?, parche: siguiente()? };
        if partes.next().is_some() {
            return Err(NoEsVersion);
        }
        Ok(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.mayor, self.menor, self.parche)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_y_se_escribe_igual() {
        let v: Version = "0.4.1".parse().unwrap();
        assert_eq!(v, Version { mayor: 0, menor: 4, parche: 1 });
        assert_eq!(v.to_string(), "0.4.1");
    }

    #[test]
    fn se_ordena_por_numero_y_no_por_letra() {
        let v = |t: &str| t.parse::<Version>().unwrap();
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.255.255"));
        assert!(v("0.4.1") > v("0.4.0"));
    }

    #[test]
    fn lo_que_no_es_una_version_se_rechaza() {
        for malo in ["", "1.2", "1.2.3.4", "1.2.x", "256.0.0", "v1.2.3", " 1.2.3", "1.2.3 ", "+1.2.3", "01.2.3", "1..3"] {
            assert!(malo.parse::<Version>().is_err(), "{malo:?}");
        }
    }

    #[test]
    fn la_de_este_programa_es_la_del_espacio_de_trabajo() {
        assert_eq!(Version::ESTA.to_string(), env!("CARGO_PKG_VERSION"));
    }
}
