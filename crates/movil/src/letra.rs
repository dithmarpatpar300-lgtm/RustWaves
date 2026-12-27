//! Lo que dice de sí un archivo de fuente que la persona abre en el celular. El
//! archivo es ajeno: ninguna medida suya se cree sin comprobar que cabe.

/// Lo que hace falta para guardarla y usarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letra {
    pub nombre: String,
    pub peso: u16,
    pub cursiva: bool,
    /// Si los lleva todos en uno, desde cuál hasta cuál.
    pub pesos: Option<(u16, u16)>,
}

/// Más tablas que esto no trae ninguna fuente de verdad.
const TABLAS: usize = 128;
/// Las letras sin las que no se leería la app.
const NUESTRAS: [char; 5] = ['a', 'ñ', 'A', '0', '?'];

/// `None` si no es una fuente .ttf u .otf, o si no tiene nuestras letras.
pub fn leer(datos: &[u8]) -> Option<Letra> {
    let firmas: [&[u8]; 3] = [&[0, 1, 0, 0], b"OTTO", b"true"];
    if !firmas.iter().any(|f| datos.starts_with(f)) {
        return None;
    }
    let cuantas = dos(datos, 4)?.min(TABLAS);
    let suya = |en: usize| {
        let desde = cuatro(datos, en + 8)?;
        datos.get(desde..desde.checked_add(cuatro(datos, en + 12)?)?)
    };
    let todas = || (0..cuantas).map(|i| 12 + 16 * i);
    // A medio bajar dice bien lo que es, pero le faltan dibujos.
    if !todas().all(|en| suya(en).is_some()) {
        return None;
    }
    let tabla = |cual: &[u8; 4]| suya(todas().find(|&en| datos.get(en..en + 4) == Some(cual))?);
    let mapa = letras_de(tabla(b"cmap")?)?;
    if !NUESTRAS.iter().all(|c| mapa.tiene(u32::from(*c))) {
        return None;
    }
    let os2 = tabla(b"OS/2")?;
    Some(Letra {
        nombre: nombre(tabla(b"name")?)?,
        peso: dos(os2, 4)? as u16,
        cursiva: dos(os2, 62)? & 1 != 0,
        pesos: tabla(b"fvar").and_then(pesos),
    })
}

/// [`leer`] en renglones: nombre, peso, 1 si es cursiva y, si los lleva todos,
/// desde y hasta. Vacío, no sirve.
pub fn en_renglones(datos: &[u8]) -> String {
    leer(datos).map_or(String::new(), |l| {
        let (desde, hasta) = l.pesos.unwrap_or((0, 0));
        format!("{}\n{}\n{}\n{desde}\n{hasta}", l.nombre, l.peso, i32::from(l.cursiva))
    })
}

fn dos(datos: &[u8], en: usize) -> Option<usize> {
    Some(u16::from_be_bytes(datos.get(en..en.checked_add(2)?)?.try_into().ok()?).into())
}

fn cuatro(datos: &[u8], en: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(datos.get(en..en.checked_add(4)?)?.try_into().ok()?)).ok()
}

/// El de la familia, sin el grosor: el 16 si está y, si no, el 1.
fn nombre(tabla: &[u8]) -> Option<String> {
    let textos = tabla.get(dos(tabla, 4)?..)?;
    let mut mejor: Option<(u8, String)> = None;
    for i in 0..dos(tabla, 2)? {
        let en = 6 + 12 * i;
        let [sistema, _, idioma, cual, largo, desde] =
            [0, 2, 4, 6, 8, 10].map(|mas| dos(tabla, en + mas)).into_iter().collect::<Option<Vec<_>>>()?[..]
        else {
            return None;
        };
        // Cuanto menos, mejor: el de la familia entera, y en inglés.
        let lejos = match cual {
            16 => 0,
            1 => 4,
            _ => continue,
        } + u8::from(sistema != 3) * 2
            + u8::from(sistema == 3 && idioma != 0x409);
        let Some(letras) = textos.get(desde..desde + largo) else { continue };
        let dicho = if sistema == 1 {
            letras.iter().filter(|b| b.is_ascii()).map(|b| char::from(*b)).collect()
        } else {
            let pares: Vec<u16> = letras.as_chunks::<2>().0.iter().map(|p| u16::from_be_bytes(*p)).collect();
            String::from_utf16_lossy(&pares)
        };
        let dicho = limpio(&dicho);
        if dicho.contains(char::is_alphanumeric) && mejor.as_ref().is_none_or(|(antes, _)| lejos < *antes) {
            mejor = Some((lejos, dicho));
        }
    }
    mejor.map(|(_, dicho)| dicho)
}

/// Será también el de su carpeta, donde cada byte que no es una letra ocupa tres:
/// que quepa, y que no lleve nada con otro sentido.
fn limpio(dicho: &str) -> String {
    let mut ocupa = 0;
    let suyas = dicho.chars().filter(|c| !c.is_control() && !",;|/\\".contains(*c)).take_while(|c| {
        ocupa += if c.is_ascii_alphanumeric() { 1 } else { 3 * c.len_utf8() };
        ocupa <= 240
    });
    suyas.take(60).collect::<String>().trim().to_string()
}

/// Desde qué grosor hasta cuál llega.
fn pesos(tabla: &[u8]) -> Option<(u16, u16)> {
    let (desde, cuantos, mide) = (dos(tabla, 4)?, dos(tabla, 8)?, dos(tabla, 10)?);
    let en = (0..cuantos).map(|i| desde + mide * i).find(|&en| tabla.get(en..en + 4) == Some(b"wght"))?;
    Some((dos(tabla, en + 4)? as u16, dos(tabla, en + 12)? as u16))
}

/// La lista de letras que tiene la fuente: en tramos cortos o largos.
enum Mapa<'a> {
    Cortos(&'a [u8]),
    Largos(&'a [u8]),
}

fn letras_de(tabla: &[u8]) -> Option<Mapa<'_>> {
    (0..dos(tabla, 2)?).find_map(|i| {
        let en = 4 + 8 * i;
        let sistema = (dos(tabla, en)?, dos(tabla, en + 2)?);
        // Solo las que van por Unicode.
        if !matches!(sistema, (0, _) | (3, 1 | 10)) {
            return None;
        }
        let suya = tabla.get(cuatro(tabla, en + 4)?..)?;
        match dos(suya, 0)? {
            4 => Some(Mapa::Cortos(suya)),
            12 => Some(Mapa::Largos(suya)),
            _ => None,
        }
    })
}

impl Mapa<'_> {
    fn tiene(&self, letra: u32) -> bool {
        self.dibujo(letra as usize).is_some_and(|d| d != 0)
    }

    fn dibujo(&self, letra: usize) -> Option<usize> {
        match self {
            Mapa::Cortos(t) => {
                let doble = dos(t, 6)?;
                let i = (0..doble / 2).find(|i| dos(t, 14 + 2 * i).is_some_and(|fin| fin >= letra))?;
                let inicio = dos(t, 16 + doble + 2 * i)?;
                if inicio > letra {
                    return None;
                }
                let suma = dos(t, 16 + 2 * doble + 2 * i)?;
                let salto = 16 + 3 * doble + 2 * i;
                let dibujo = match dos(t, salto)? {
                    0 => letra,
                    mas => match dos(t, salto + mas + 2 * (letra - inicio))? {
                        0 => return Some(0),
                        otro => otro,
                    },
                };
                Some((dibujo + suma) & 0xFFFF)
            }
            Mapa::Largos(t) => (0..cuatro(t, 12)?.min(t.len() / 12)).find_map(|i| {
                let en = 16 + 12 * i;
                let (inicio, fin) = (cuatro(t, en)?, cuatro(t, en + 4)?);
                (inicio..=fin).contains(&letra).then_some(())?;
                Some(cuatro(t, en + 8)? + letra - inicio)
            }),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una de las que trae el sistema donde se prueba.
    fn del_sistema(nombres: &[&str]) -> Vec<u8> {
        let windows = std::env::var("WINDIR").unwrap_or_default();
        let carpetas = [format!("{windows}/Fonts"), "/usr/share/fonts/truetype/dejavu".into()];
        let rutas = carpetas.iter().flat_map(|c| nombres.iter().map(move |n| format!("{c}/{n}")));
        rutas.into_iter().find_map(|r| std::fs::read(r).ok()).expect("alguna hay")
    }

    #[test]
    fn dice_su_familia_y_su_grosor() {
        let negrita = leer(&del_sistema(&["verdanab.ttf", "DejaVuSans-Bold.ttf"])).unwrap();
        assert!(["Verdana", "DejaVu Sans"].contains(&negrita.nombre.as_str()), "{}", negrita.nombre);
        assert_eq!((negrita.peso, negrita.cursiva, negrita.pesos), (700, false, None));
        let renglones = en_renglones(&del_sistema(&["verdanab.ttf", "DejaVuSans-Bold.ttf"]));
        assert_eq!(renglones, format!("{}\n700\n0\n0\n0", negrita.nombre));
    }

    #[cfg(windows)]
    #[test]
    fn sabe_si_los_lleva_todos_si_es_cursiva_y_si_no_se_lee() {
        let todos = leer(&del_sistema(&["bahnschrift.ttf"])).unwrap();
        assert_eq!((todos.nombre.as_str(), todos.pesos), ("Bahnschrift", Some((300, 700))));
        assert!(leer(&del_sistema(&["verdanai.ttf"])).unwrap().cursiva);
        // De dibujos.
        assert_eq!(leer(&del_sistema(&["wingding.ttf"])), None);
    }

    #[test]
    fn el_nombre_sirve_de_carpeta() {
        assert_eq!(limpio(" Mi/letra\\, la;1|\n "), "Miletra la1");
        assert_eq!(limpio(&"字".repeat(60)).chars().count(), 26);
        assert!(!limpio("..").contains(char::is_alphanumeric));
    }

    #[test]
    fn un_archivo_roto_o_que_no_es_no_tumba_nada() {
        assert_eq!(leer(b""), None);
        assert_eq!(en_renglones(b"PK\x03\x04 esto es un zip"), "");
        let buena = del_sistema(&["verdana.ttf", "DejaVuSans.ttf"]);
        assert!(leer(&buena).is_some());
        for corte in [4, 11, 12, 60, 300, 4_000, buena.len() / 2, buena.len() - 64] {
            assert_eq!(leer(&buena[..corte]), None, "cortada en {corte}");
        }
        // Cada byte de la cabecera, cambiado por el peor.
        for i in 4..600 {
            let mut rota = buena.clone();
            rota[i] = 0xFF;
            leer(&rota);
        }
    }
}
