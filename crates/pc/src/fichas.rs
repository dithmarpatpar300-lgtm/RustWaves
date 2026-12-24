//! Lo que la PC recuerda de cada celular emparejado: cómo se llama, cuándo se
//! emparejó y se vio, y sus ajustes de voz. No decide la confianza: eso es de
//! la huella, nunca del nombre.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use enlace::estado::MAX_NOMBRE;
use enlace::identidad::Huella;
use enlace::voz::Voz;

const ARCHIVO: &str = "celulares.txt";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ficha {
    /// El que dice el propio celular.
    pub nombre: String,
    /// El que puso la persona en la PC; manda sobre el otro.
    pub apodo: String,
    pub emparejado: Option<Fecha>,
    pub visto: Option<Fecha>,
    pub voz: Voz,
}

pub type Fichas = HashMap<Huella, Ficha>;

impl Ficha {
    pub fn como_se_llama(&self) -> &str {
        [&self.apodo, &self.nombre].into_iter().find(|n| !n.trim().is_empty()).map_or("Android", String::as_str)
    }
}

/// Deja un apodo que quepa en una línea del archivo y en la pantalla.
pub fn apodo(texto: &str) -> String {
    let mut limpio = String::new();
    for c in texto.trim().chars().filter(|c| !c.is_control()) {
        if limpio.len() + c.len_utf8() > MAX_NOMBRE {
            break;
        }
        limpio.push(c);
    }
    limpio
}

/// Día y hora del reloj de la PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fecha {
    pub anio: u16,
    pub mes: u8,
    pub dia: u8,
    pub hora: u8,
    pub minuto: u8,
}

impl Fecha {
    pub fn ahora() -> Fecha {
        // SAFETY: no recibe nada y devuelve una estructura por valor.
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let corto = |n: u16| u8::try_from(n).unwrap_or_default();
        Fecha { anio: t.wYear, mes: corto(t.wMonth), dia: corto(t.wDay), hora: corto(t.wHour), minuto: corto(t.wMinute) }
    }

    /// Días desde una fecha fija, para saber si fue hoy o ayer.
    pub fn dia_corrido(self) -> i64 {
        let (a, m, d) = (i64::from(self.anio), i64::from(self.mes), i64::from(self.dia));
        // El año empieza en marzo, así el día que sobra queda al final.
        let a = if m <= 2 { a - 1 } else { a };
        365 * a + a / 4 - a / 100 + a / 400 + (153 * ((m + 9) % 12) + 2) / 5 + d
    }

    fn a_texto(self) -> String {
        format!("{:04}-{:02}-{:02} {:02}:{:02}", self.anio, self.mes, self.dia, self.hora, self.minuto)
    }

    fn de_texto(texto: &str) -> Option<Fecha> {
        let mut partes = texto.split(['-', ' ', ':']);
        let mut numero = || partes.next()?.parse::<u16>().ok();
        let anio = numero()?;
        let mut hasta = |tope: u16| numero().filter(|n| *n <= tope).and_then(|n| u8::try_from(n).ok());
        Some(Fecha { anio, mes: hasta(12)?, dia: hasta(31)?, hora: hasta(23)?, minuto: hasta(59)? })
    }
}

fn leer_linea(linea: &str) -> Option<(Huella, Ficha)> {
    let mut campos = linea.split('\t');
    let huella = campos.next()?.parse().ok()?;
    let nombre = campos.next()?.into();
    let apodo = campos.next()?.into();
    let emparejado = Fecha::de_texto(campos.next()?);
    let visto = Fecha::de_texto(campos.next()?);
    // Unos ajustes que no se entienden vuelven a los de fábrica.
    let voz = campos.next()?.parse().ok().and_then(Voz::desempacar).unwrap_or_default();
    Some((huella, Ficha { nombre, apodo, emparejado, visto, voz }))
}

/// Lo que no se entiende se ignora: a ese celular se le verá sin datos.
pub fn cargar(carpeta: &Path) -> Fichas {
    let bytes = std::fs::read(carpeta.join(ARCHIVO)).unwrap_or_default();
    String::from_utf8_lossy(&bytes).lines().filter_map(leer_linea).collect()
}

/// Escribe aparte y renombra: o queda lo viejo o lo nuevo. Los nombres llegan
/// ya sin saltos ni tabuladores.
pub fn guardar(carpeta: &Path, fichas: &Fichas) -> std::io::Result<()> {
    let fecha = |f: Option<Fecha>| f.map(Fecha::a_texto).unwrap_or_default();
    let texto: String = fichas
        .iter()
        .map(|(h, f)| {
            let (emparejado, visto) = (fecha(f.emparejado), fecha(f.visto));
            format!("{h}\t{}\t{}\t{emparejado}\t{visto}\t{}\n", f.nombre, f.apodo, f.voz.empacar())
        })
        .collect();
    let (ruta, temporal) = (carpeta.join(ARCHIVO), carpeta.join("celulares.tmp"));
    let mut archivo = std::fs::File::create(&temporal)?;
    archivo.write_all(texto.as_bytes())?;
    archivo.sync_all()?;
    drop(archivo);
    std::fs::rename(temporal, ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_guardado_vuelve_y_lo_roto_se_ignora() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-fichas-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let fecha = Fecha { anio: 2026, mes: 12, dia: 23, hora: 19, minuto: 7 };
        let entera = Ficha {
            nombre: "Pixel 8".into(),
            apodo: "Mi Pixel".into(),
            emparejado: Some(fecha),
            visto: Some(fecha),
            voz: Voz { volumen: 80, ..Voz::default() },
        };
        let fichas = Fichas::from([(Huella([7; 32]), entera), (Huella([9; 32]), Ficha::default())]);
        guardar(&carpeta, &fichas).unwrap();
        assert_eq!(cargar(&carpeta), fichas);
        // Un byte que no es texto no se lleva por delante las demás fichas.
        let mut bytes = std::fs::read(carpeta.join(ARCHIVO)).unwrap();
        bytes.extend_from_slice(b"\xff\n");
        std::fs::write(carpeta.join(ARCHIVO), bytes).unwrap();
        assert_eq!(cargar(&carpeta), fichas);
        std::fs::write(carpeta.join(ARCHIVO), "roto\nxx\tPixel\n").unwrap();
        assert!(cargar(&carpeta).is_empty());
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn el_apodo_manda_y_se_limpia() {
        let mut f = Ficha { nombre: "SM".into(), ..Ficha::default() };
        assert_eq!(f.como_se_llama(), "SM");
        f.apodo = apodo("  Sala\tazul\n ");
        assert_eq!(f.como_se_llama(), "Salaazul");
        assert_eq!(apodo(&"ñ".repeat(40)).len(), 40);
        assert_eq!(Ficha::default().como_se_llama(), "Android");
    }

    #[test]
    fn ayer_es_un_dia_menos_tambien_al_cambiar_de_mes_y_de_anio() {
        let dia = |anio, mes, dia| Fecha { anio, mes, dia, hora: 0, minuto: 0 }.dia_corrido();
        for (antes, despues) in [
            (dia(2026, 12, 22), dia(2026, 12, 23)),
            (dia(2026, 2, 28), dia(2026, 3, 1)),
            (dia(2028, 2, 29), dia(2028, 3, 1)),
            (dia(2026, 12, 31), dia(2027, 1, 1)),
        ] {
            assert_eq!(despues - antes, 1);
        }
    }
}
