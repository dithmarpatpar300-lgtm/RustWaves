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
/// Cómo se escribe el permiso; cualquier otra cosa es que no.
const CONTROLA: &str = "controla";
/// Lo mismo con lo de «Enviar».
const NO_RECIBE: &str = "no-recibe";
const YA_RECIBIO: &str = "ya-recibio";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ficha {
    /// El que dice el propio celular.
    pub nombre: String,
    /// El que puso la persona en la PC; manda sobre el otro.
    pub apodo: String,
    pub emparejado: Option<Fecha>,
    pub visto: Option<Fecha>,
    pub voz: Voz,
    /// «Puede controlar esta PC». Solo lo da y lo quita la persona en la PC.
    pub controla: bool,
    /// La persona apagó «Recibir de este celular». De fábrica se recibe.
    pub no_recibe: bool,
    /// Ya llegó algo de él: la primera vez se explica más.
    pub ya_recibio: bool,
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

/// Día y hora del reloj de la PC. Se compara de año a minuto: el orden de los campos
/// cuenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fecha {
    pub anio: u16,
    pub mes: u8,
    pub dia: u8,
    pub hora: u8,
    pub minuto: u8,
}

impl Fecha {
    pub fn ahora() -> Fecha {
        crate::plataforma::ahora()
    }

    fn minutos(self) -> i64 {
        self.dia_corrido() * 1440 + i64::from(self.hora) * 60 + i64::from(self.minuto)
    }

    pub fn minutos_desde(self, antes: Fecha) -> i64 {
        self.minutos() - antes.minutos()
    }

    /// La que era hace `segundos`, al minuto.
    pub fn menos(self, segundos: u64) -> Fecha {
        let antes = self.minutos() - i64::try_from(segundos / 60).unwrap_or_default();
        let (dia, minutos) = (antes.div_euclid(1440), antes.rem_euclid(1440));
        // Lo contrario de `dia_corrido`: de días contados desde marzo a fecha.
        let z = dia - 1;
        let era = z.div_euclid(146_097);
        let de_era = z.rem_euclid(146_097);
        let anio = (de_era - de_era / 1460 + de_era / 36_524 - de_era / 146_096) / 365;
        let del_anio = de_era - (365 * anio + anio / 4 - anio / 100);
        let marzo = (5 * del_anio + 2) / 153;
        let mes = if marzo < 10 { marzo + 3 } else { marzo - 9 };
        let corto = |n: i64| u8::try_from(n).unwrap_or_default();
        Fecha {
            anio: u16::try_from(anio + era * 400 + i64::from(mes <= 2)).unwrap_or_default(),
            mes: corto(mes),
            dia: corto(del_anio - (153 * marzo + 2) / 5 + 1),
            hora: corto(minutos / 60),
            minuto: corto(minutos % 60),
        }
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
    // Una línea de antes no lo trae: sin permiso.
    let controla = campos.next() == Some(CONTROLA);
    // Lo de la 0.6.1; sin ello, apagado.
    let voz = voz.con_mejoras(campos.next().and_then(|n| n.parse().ok()).unwrap_or(0));
    // Hasta la 0.6.6 acaba ahí: se recibe, y aún no llegó nada.
    let no_recibe = campos.next() == Some(NO_RECIBE);
    let ya_recibio = campos.next() == Some(YA_RECIBIO);
    Some((huella, Ficha { nombre, apodo, emparejado, visto, voz, controla, no_recibe, ya_recibio }))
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
            let si = |vale: bool, palabra| if vale { palabra } else { "" };
            let controla = si(f.controla, CONTROLA);
            let envio = format!("{}\t{}", si(f.no_recibe, NO_RECIBE), si(f.ya_recibio, YA_RECIBIO));
            let (voz, mejoras) = (f.voz.empacar(), f.voz.mejoras());
            format!("{h}\t{}\t{}\t{emparejado}\t{visto}\t{voz}\t{controla}\t{mejoras}\t{envio}\n", f.nombre, f.apodo)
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
    fn hace_un_rato_cruza_el_dia_el_mes_y_el_anio() {
        let fecha = |anio, mes, dia, hora, minuto| Fecha { anio, mes, dia, hora, minuto };
        assert_eq!(fecha(2027, 3, 1, 0, 10).menos(20 * 60), fecha(2027, 2, 28, 23, 50));
        assert_eq!(fecha(2028, 3, 1, 12, 0).menos(24 * 60 * 60), fecha(2028, 2, 29, 12, 0));
        assert_eq!(fecha(2027, 1, 1, 0, 0).menos(60), fecha(2026, 12, 31, 23, 59));
        // Cuatro años enteros, día a día.
        let mut antes = fecha(2030, 1, 1, 8, 30);
        for _ in 0..1461 {
            let ayer = antes.menos(24 * 60 * 60);
            assert_eq!(ayer.dia_corrido() + 1, antes.dia_corrido(), "{antes:?}");
            assert!((1..=12).contains(&ayer.mes) && (1..=31).contains(&ayer.dia), "{ayer:?}");
            antes = ayer;
        }
        assert_eq!(antes, fecha(2026, 1, 1, 8, 30));
    }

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
            voz: Voz { volumen: 80, limpiar: true, ..Voz::default() },
            controla: true,
            no_recibe: true,
            ya_recibio: true,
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
    fn el_permiso_solo_vale_escrito_tal_cual() {
        let h = Huella([7; 32]);
        let linea = |resto: &str| leer_linea(&format!("{h}\tPixel\t\t\t\t0{resto}")).map(|(_, f)| f.controla);
        // La de la 0.5.3 no lo trae.
        assert_eq!(linea(""), Some(false));
        assert_eq!(linea("\tcontrola"), Some(true));
        for otro in ["\t", "\t1", "\ttrue", "\tControla", "\tcontrola ", "\t\tcontrola"] {
            assert_eq!(linea(otro), Some(false), "{otro:?}");
        }
        assert!(!Ficha::default().controla);
    }

    #[test]
    fn las_mejoras_solo_valen_si_la_ficha_las_trae() {
        let h = Huella([7; 32]);
        let mejoras = |resto: &str| {
            leer_linea(&format!("{h}\tPixel\t\t\t\t{}\t{resto}", Voz::default().empacar())).unwrap().1.voz.mejoras()
        };
        // La de la 0.6.0 acaba en el permiso.
        for (resto, esperadas) in [("controla", 0), ("", 0), ("controla\t1", 1), ("\t3", 3), ("\tx", 0), ("\t900", 0)] {
            assert_eq!(mejoras(resto), esperadas, "{resto:?}");
        }
    }

    #[test]
    fn una_ficha_de_antes_recibe_y_aun_no_recibio_nada() {
        let h = Huella([7; 32]);
        let envio = |resto: &str| {
            let (_, f) = leer_linea(&format!("{h}\tPixel\t\t\t\t0\tcontrola\t3{resto}")).unwrap();
            assert!(f.controla && f.voz.mejoras() == 3, "lo de antes no se mueve: {resto:?}");
            (f.no_recibe, f.ya_recibio)
        };
        // La primera es la de la 0.6.6.
        for (resto, esperado) in [
            ("", (false, false)),
            ("\t\t", (false, false)),
            ("\tno-recibe\t", (true, false)),
            ("\t\tya-recibio", (false, true)),
            ("\tno-recibe\tya-recibio", (true, true)),
            ("\t1\ttrue", (false, false)),
        ] {
            assert_eq!(envio(resto), esperado, "{resto:?}");
        }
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
