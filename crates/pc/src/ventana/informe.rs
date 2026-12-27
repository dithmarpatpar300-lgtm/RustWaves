//! El texto de «Copiar informe»: lo que se comprobó, para pegarlo donde se pida
//! ayuda. No lleva nombres de red, de PC ni de celular, direcciones ni códigos.

use novedad::Version;

use super::textos::Idioma;
use crate::actualizar::Copia;
use crate::conecta::{Dice, Fila, Punto};
use crate::fichas::Fecha;
use crate::motor::{Conexion, Vista};
use crate::red::PUERTO;

pub(super) struct Informe<'a> {
    pub idioma: Idioma,
    /// Qué Windows es.
    pub sistema: &'a str,
    pub copia: Copia,
    pub filas: &'a [Fila],
    pub vista: &'a Vista,
    pub ahora: Fecha,
}

impl Informe<'_> {
    pub fn texto(&self) -> String {
        let mut lineas = vec![format!("RustWaves {} · {}", Version::ESTA, self.en("informe de conexión", "connection report"))];
        let mut poner = |que: &str, dice: &str| lineas.push(format!("{que:<10}{dice}"));
        poner("PC", &format!("{}, RustWaves {}", self.sistema, self.copia()));
        poner(self.en("Celular", "Phone"), &self.celular());
        if let Some(app) = self.app() {
            poner("", &app);
        }
        for fila in self.filas {
            let que = match fila.punto {
                Punto::Red => self.en("Red", "Network"),
                Punto::Cortafuegos => "Firewall",
                Punto::RustWaves => self.en("Puerto", "Port"),
                Punto::Cable => self.en("Cable", "Cable"),
            };
            let dice = self.dice(&fila.dice);
            if fila.punto == Punto::RustWaves {
                poner(que, &format!("{PUERTO}, {dice}"));
            } else {
                poner(que, dice);
            }
        }
        lineas.join("\n") + "\n"
    }

    fn en<'t>(&self, es: &'t str, en: &'t str) -> &'t str {
        if self.idioma == Idioma::Es { es } else { en }
    }

    fn copia(&self) -> &'static str {
        match self.copia {
            Copia::Instalada => self.en("instalado", "installed"),
            Copia::Msi => self.en("instalado con el .msi", "installed from the .msi"),
            Copia::Portable => self.en("portable", "portable"),
            Copia::Suelta => self.en("sin instalar", "not installed"),
        }
    }

    fn celular(&self) -> String {
        if self.vista.conexion == Conexion::Conectado {
            return self.en("conectado", "connected").into();
        }
        // El último que llegó, sea cual sea.
        let hace = self.vista.fichas.values().filter_map(|f| f.visto).map(|v| self.ahora.minutos_desde(v)).min();
        let sin = self.en("sin conexión", "not connected");
        match hace {
            None => format!("{sin}; {}", self.en("todavía no llegó ninguno", "none has connected yet")),
            Some(..=0) => format!("{sin}; {}", self.en("el último llegó hace un momento", "last seen just now")),
            Some(m) => {
                let (n, es, en) = match m {
                    ..60 => (m, "min", "min"),
                    60..2880 => (m / 60, "h", "h"),
                    _ => (m / 1440, "días", "days"),
                };
                match self.idioma {
                    Idioma::Es => format!("{sin}; el último llegó hace {n} {es}"),
                    Idioma::En => format!("{sin}; last seen {n} {en} ago"),
                }
            }
        }
    }

    /// Qué app corre, o corría el último en esta sesión.
    fn app(&self) -> Option<String> {
        Some(match self.vista.equipo? {
            None => self.en("RustWaves 0.4.0 o anterior", "RustWaves 0.4.0 or older").into(),
            Some(e) if e.android == 0 => format!("RustWaves {}", e.version),
            Some(e) => format!("Android {}, RustWaves {}", e.android, e.version),
        })
    }

    /// Lo de cada fila, sin el nombre de la red.
    fn dice(&self, dice: &Dice) -> &'static str {
        let (es, en) = match dice {
            Dice::Nada => ("revisando", "checking"),
            Dice::NoSePudo => ("no se pudo comprobar", "couldn't check"),
            Dice::SinRed => ("sin red", "no network"),
            Dice::RedPublica(_) => ("pública", "public"),
            Dice::RedPrivada(_) => ("privada", "private"),
            Dice::RedDominio(_) => ("del trabajo", "work"),
            Dice::RedLista => ("conectada", "connected"),
            Dice::Bloquea => ("no deja entrar al celular", "not letting the phone in"),
            Dice::Deja => ("deja pasar a RustWaves", "lets RustWaves through"),
            Dice::Permiso => ("esperando el permiso de Windows", "waiting for the Windows prompt"),
            Dice::Listo | Dice::ListoPuerto => ("listo", "ready"),
            Dice::OtraCopia => ("lo ocupa otra copia de RustWaves", "taken by another copy of RustWaves"),
            Dice::OtroPrograma => ("lo ocupa otro programa", "taken by another program"),
            Dice::SinEscucha => ("sin abrir", "not open"),
            Dice::CableInstalado => ("instalado", "installed"),
            Dice::CableFalta => ("falta", "missing"),
        };
        if self.idioma == Idioma::Es { es } else { en }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::conecta::Sello;
    use crate::fichas::Ficha;
    use enlace::aparatos::{Aparato, Bateria};
    use enlace::estado::Equipo;
    use enlace::identidad::Identidad;

    const AHORA: Fecha = Fecha { anio: 2026, mes: 12, dia: 26, hora: 18, minuto: 3 };

    fn filas(red: Dice, firewall: Dice) -> Vec<Fila> {
        [(Punto::Red, red), (Punto::Cortafuegos, firewall), (Punto::RustWaves, Dice::Listo), (Punto::Cable, Dice::CableInstalado)]
            .map(|(punto, dice)| Fila { punto, sello: Sello::Bien, dice, boton: None })
            .into()
    }

    fn informe(idioma: Idioma, vista: &Vista, filas: &[Fila]) -> String {
        Informe { idioma, sistema: "Windows 11 (26100)", copia: Copia::Instalada, filas, vista, ahora: AHORA }.texto()
    }

    /// Todo lo que nombra algo, relleno: nada de eso puede salir.
    #[test]
    fn dice_lo_comprobado_y_ningun_nombre() {
        let huella = Identidad::nueva().unwrap().huella();
        let mut vista = Vista { huella: Some(huella), conocidos: vec![huella], ..Vista::default() };
        let visto = Some(AHORA.menos(180));
        let ficha = Ficha { nombre: "NombreCel".into(), apodo: "ApodoCel".into(), visto, ..Ficha::default() };
        vista.fichas.insert(huella, ficha);
        vista.direccion = Some("192.168.7.77:47800".parse().unwrap());
        vista.invitacion = Some(("rustwaves://secreto".into(), std::time::Instant::now()));
        vista.usado = Some((enlace::estado::Clase::Bluetooth, false, "NombreBuds".into()));
        vista.aparatos = vec![Bateria { aparato: Aparato::Reloj, nombre: "NombreReloj".into(), ..Bateria::propia(71, false) }];
        vista.fuente_musica = "NombreApp".into();
        vista.salida_musica = Some("NombreSalida".into());
        vista.equipo = Some(Some(Equipo { version: Version { mayor: 0, menor: 6, parche: 1 }, capacidades: 0, android: 16 }));
        let filas = filas(Dice::RedPrivada("NombreRed".into()), Dice::Bloquea);
        let esta = Version::ESTA;
        let es = informe(Idioma::Es, &vista, &filas);
        assert_eq!(
            es,
            format!(
                "RustWaves {esta} · informe de conexión\n\
                 PC        Windows 11 (26100), RustWaves instalado\n\
                 Celular   sin conexión; el último llegó hace 3 min\n\
                 \x20         Android 16, RustWaves 0.6.1\n\
                 Red       privada\n\
                 Firewall  no deja entrar al celular\n\
                 Puerto    47800, listo\n\
                 Cable     instalado\n"
            )
        );
        let en = informe(Idioma::En, &vista, &filas);
        assert!(en.contains("Phone     not connected; last seen 3 min ago\n"), "{en}");
        for dicho in [es, en] {
            for nombre in ["Nombre", "Apodo", "192.168", "secreto", &huella.to_string()] {
                assert!(!dicho.contains(nombre), "{nombre} en {dicho}");
            }
        }
    }

    #[test]
    fn dice_cuando_llego_el_ultimo() {
        let mut vista = Vista::default();
        let linea = |v: &Vista| informe(Idioma::Es, v, &[]).lines().nth(2).unwrap().to_string();
        assert_eq!(linea(&vista), "Celular   sin conexión; todavía no llegó ninguno");
        for (segundos, hace) in [(0, "un momento"), (59 * 60, "59 min"), (3600, "1 h"), (47 * 3600, "47 h"), (72 * 3600, "3 días")] {
            let huella = Identidad::nueva().unwrap().huella();
            let visto = Some(AHORA.menos(segundos));
            vista.fichas = [(huella, Ficha { visto, ..Ficha::default() })].into();
            assert_eq!(linea(&vista), format!("Celular   sin conexión; el último llegó hace {hace}"));
        }
        vista.conexion = Conexion::Conectado;
        assert_eq!(linea(&vista), "Celular   conectado");
    }
}
