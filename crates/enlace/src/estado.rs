//! Lo que cada equipo le cuenta al otro. Viaja como el sonido, en datagramas
//! cifrados, y se repite: si uno se pierde, llega el siguiente. Que dejen de
//! llegar es la señal perdida.
//!
//! Nada de esto enciende un micrófono: la PC dice qué hace con la voz y cómo
//! está ajustada; el celular, cómo está y qué ajuste pide.

use std::time::Duration;

use crate::voz::{Campos, TODOS, Voz};

/// El primer byte lo distingue del sonido, que empieza por 1.
const MARCA: u8 = 2;
const DEL_CELULAR: u8 = 0;
const DE_LA_PC: u8 = 1;
const DEL_MICROFONO: u8 = 2;
const DEL_OIDO: u8 = 3;
const DEL_PARLANTE: u8 = 4;
const DEL_CALLAR: u8 = 5;
const DE_LOS_ALTAVOCES: u8 = 6;
const DE_LAS_APPS: u8 = 7;
const DEL_ELEGIR: u8 = 8;
/// Bytes de un nombre (del celular o de su micrófono), como mucho.
pub const MAX_NOMBRE: usize = 40;

/// El ritmo lo marca el celular, para no despertar su radio más de lo que
/// hace falta; la PC contesta a cada aviso y avisa sola si cambia algo.
pub const LATIDO_HABLANDO: Duration = Duration::from_millis(500);
pub const LATIDO_QUIETO: Duration = Duration::from_secs(1);
/// Sin noticias este tiempo, la señal se perdió.
pub const SILENCIO: Duration = Duration::from_millis(2500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mic {
    #[default]
    Apagado,
    Encendido,
    /// Callado por una llamada.
    Llamada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modo {
    /// La voz llega a las aplicaciones.
    #[default]
    Vivo,
    Silenciado,
    /// Se oye en la propia PC para probar.
    Prueba,
}

/// De dónde entra la voz en el celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clase {
    #[default]
    Celular,
    /// Un micrófono con cable, de 3,5 mm o USB.
    Cable,
    Bluetooth,
}

/// Dónde suena la voz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Escucha {
    /// En los altavoces de la PC.
    #[default]
    Altavoces,
    /// En las aplicaciones que usen el micrófono virtual.
    Apps,
}

/// Un cambio de ajustes que el celular repite hasta que la PC lo confirma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pedido {
    /// Distinto de 0 y distinto en cada pedido nuevo.
    pub n: u16,
    pub campos: Campos,
    pub voz: Voz,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mensaje {
    Celular { mic: Mic, pedido: Option<Pedido>, nombre: String },
    /// Con qué micrófono escucha el celular. Va aparte para que una PC de
    /// antes, que no lo conoce, siga entendiendo lo demás. `respaldo`: se está
    /// en el del celular porque otro se cayó. `nombre`: el del Bluetooth.
    Microfono { clase: Clase, respaldo: bool, nombre: String },
    /// `senal`: 0 sin medir, 1 baja, 2 media, 3 buena. `visto`: el último
    /// pedido aplicado.
    Pc { modo: Modo, senal: u8, escucha: Escucha, visto: u16, voz: Voz },
    /// El celular pide oír la PC, o dejar de oírla. Como [`Pedido`], se
    /// repite hasta que la PC lo confirma; `n` nunca es 0.
    Oir { n: u16, quiere: bool },
    /// Si la PC le está mandando su sonido y el último `Oir` que aplicó. Que
    /// llegue ya dice que esta PC sabe hacerlo.
    Parlante { suena: bool, visto: u16 },
    /// El celular pide que la PC calle mientras él la oye, o que no. Se repite
    /// como `Oir`.
    Callar { n: u16, quiere: bool },
    /// Si la PC está puesta en «Solo el celular» y el último `Callar` que
    /// aplicó. Va aparte para que un celular de antes siga entendiendo lo demás.
    Altavoces { solo_celular: bool, visto: u16 },
    /// Qué apps suenan en la PC, si se manda «Por app» y el último `Elegir`
    /// aplicado. Que llegue ya dice que esta PC sabe hacerlo.
    Apps { visto: u16, por_app: bool, apps: Vec<App> },
    /// Lo que el celular quiere oír: todo, o estas apps. Se repite como `Oir`.
    Elegir { n: u16, por_app: bool, ids: Vec<u16> },
}

/// Una app que suena en la PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Vale mientras el programa de la PC siga abierto.
    pub id: u16,
    /// Se le manda al celular.
    pub elegida: bool,
    pub nombre: String,
}

/// Apps que caben en un aviso.
pub const MAX_APPS: usize = 12;

/// Las apps de un aviso, sin que sobre ni falte un byte.
fn leer_apps(cuantas: u8, mut resto: &[u8]) -> Option<Vec<App>> {
    if usize::from(cuantas) > MAX_APPS {
        return None;
    }
    let mut apps = Vec::new();
    for _ in 0..cuantas {
        let [i0, i1, elegida @ 0..=1, largo, mas @ ..] = resto else { return None };
        let (nombre, sigue) = mas.split_at_checked(usize::from(*largo))?;
        if nombre.len() > MAX_NOMBRE {
            return None;
        }
        let nombre = limpiar(std::str::from_utf8(nombre).ok()?);
        apps.push(App { id: u16::from_be_bytes([*i0, *i1]), elegida: *elegida == 1, nombre });
        resto = sigue;
    }
    resto.is_empty().then_some(apps)
}

/// Deja solo lo que se puede enseñar, sin pasar de `MAX_NOMBRE` bytes.
fn limpiar(nombre: &str) -> String {
    let mut limpio = String::new();
    for c in nombre.chars().filter(|c| !c.is_control()) {
        if limpio.len() + c.len_utf8() > MAX_NOMBRE {
            break;
        }
        limpio.push(c);
    }
    limpio
}

impl Mensaje {
    pub fn codificar(&self) -> Vec<u8> {
        match self {
            Mensaje::Celular { mic, pedido, nombre } => {
                let (n, campos, voz) = pedido.map_or((0, 0, Voz::default()), |p| (p.n, p.campos, p.voz));
                let ([n0, n1], [c0, c1]) = (n.to_be_bytes(), campos.to_be_bytes());
                let cabeza = [MARCA, DEL_CELULAR, *mic as u8, n0, n1, c0, c1];
                [&cabeza[..], &voz.empacar().to_be_bytes(), limpiar(nombre).as_bytes()].concat()
            }
            Mensaje::Microfono { clase, respaldo, nombre } => {
                let cabeza = [MARCA, DEL_MICROFONO, *clase as u8, u8::from(*respaldo)];
                [&cabeza[..], limpiar(nombre).as_bytes()].concat()
            }
            Mensaje::Pc { modo, senal, escucha, visto, voz } => {
                let [n0, n1] = visto.to_be_bytes();
                let cabeza = [MARCA, DE_LA_PC, *modo as u8, (*senal).min(3), *escucha as u8, n0, n1];
                [&cabeza[..], &voz.empacar().to_be_bytes()].concat()
            }
            Mensaje::Oir { n, quiere } => {
                let [n0, n1] = n.to_be_bytes();
                vec![MARCA, DEL_OIDO, n0, n1, u8::from(*quiere)]
            }
            Mensaje::Parlante { suena, visto } => {
                let [n0, n1] = visto.to_be_bytes();
                vec![MARCA, DEL_PARLANTE, u8::from(*suena), n0, n1]
            }
            Mensaje::Callar { n, quiere } => {
                let [n0, n1] = n.to_be_bytes();
                vec![MARCA, DEL_CALLAR, n0, n1, u8::from(*quiere)]
            }
            Mensaje::Altavoces { solo_celular, visto } => {
                let [n0, n1] = visto.to_be_bytes();
                vec![MARCA, DE_LOS_ALTAVOCES, u8::from(*solo_celular), n0, n1]
            }
            Mensaje::Apps { visto, por_app, apps } => {
                let [n0, n1] = visto.to_be_bytes();
                let cuantas = apps.len().min(MAX_APPS);
                let mut bytes = vec![MARCA, DE_LAS_APPS, n0, n1, u8::from(*por_app), cuantas as u8];
                for app in &apps[..cuantas] {
                    let nombre = limpiar(&app.nombre);
                    bytes.extend(app.id.to_be_bytes());
                    bytes.extend([u8::from(app.elegida), nombre.len() as u8]);
                    bytes.extend(nombre.as_bytes());
                }
                bytes
            }
            Mensaje::Elegir { n, por_app, ids } => {
                let [n0, n1] = n.to_be_bytes();
                let cuantas = ids.len().min(MAX_APPS);
                let mut bytes = vec![MARCA, DEL_ELEGIR, n0, n1, u8::from(*por_app), cuantas as u8];
                bytes.extend(ids[..cuantas].iter().flat_map(|id| id.to_be_bytes()));
                bytes
            }
        }
    }

    /// `None` si no es un aviso bien formado (por ejemplo, si es sonido).
    pub fn leer(bytes: &[u8]) -> Option<Mensaje> {
        match bytes {
            [MARCA, DEL_CELULAR, mic, n0, n1, c0, c1, v0, v1, v2, v3, nombre @ ..] if nombre.len() <= MAX_NOMBRE => {
                let mic = match mic {
                    0 => Mic::Apagado,
                    1 => Mic::Encendido,
                    2 => Mic::Llamada,
                    _ => return None,
                };
                let campos = u16::from_be_bytes([*c0, *c1]);
                let voz = Voz::desempacar(u32::from_be_bytes([*v0, *v1, *v2, *v3]))?;
                let pedido = match (u16::from_be_bytes([*n0, *n1]), campos) {
                    (0, 0) => None,
                    (n, campos) if n != 0 && campos != 0 && campos & !TODOS == 0 => Some(Pedido { n, campos, voz }),
                    _ => return None,
                };
                Some(Mensaje::Celular { mic, pedido, nombre: limpiar(std::str::from_utf8(nombre).ok()?) })
            }
            [MARCA, DEL_MICROFONO, clase, respaldo @ 0..=1, nombre @ ..] if nombre.len() <= MAX_NOMBRE => {
                let clase = match clase {
                    0 => Clase::Celular,
                    1 => Clase::Cable,
                    2 => Clase::Bluetooth,
                    _ => return None,
                };
                let nombre = limpiar(std::str::from_utf8(nombre).ok()?);
                Some(Mensaje::Microfono { clase, respaldo: *respaldo == 1, nombre })
            }
            [MARCA, DE_LA_PC, modo, senal @ 0..=3, escucha, n0, n1, v0, v1, v2, v3] => {
                let modo = match modo {
                    0 => Modo::Vivo,
                    1 => Modo::Silenciado,
                    2 => Modo::Prueba,
                    _ => return None,
                };
                let escucha = match escucha {
                    0 => Escucha::Altavoces,
                    1 => Escucha::Apps,
                    _ => return None,
                };
                let voz = Voz::desempacar(u32::from_be_bytes([*v0, *v1, *v2, *v3]))?;
                let visto = u16::from_be_bytes([*n0, *n1]);
                Some(Mensaje::Pc { modo, senal: *senal, escucha, visto, voz })
            }
            [MARCA, DEL_OIDO, n0, n1, quiere @ 0..=1] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                (n != 0).then_some(Mensaje::Oir { n, quiere: *quiere == 1 })
            }
            [MARCA, DEL_PARLANTE, suena @ 0..=1, n0, n1] => {
                Some(Mensaje::Parlante { suena: *suena == 1, visto: u16::from_be_bytes([*n0, *n1]) })
            }
            [MARCA, DEL_CALLAR, n0, n1, quiere @ 0..=1] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                (n != 0).then_some(Mensaje::Callar { n, quiere: *quiere == 1 })
            }
            [MARCA, DE_LOS_ALTAVOCES, solo @ 0..=1, n0, n1] => {
                Some(Mensaje::Altavoces { solo_celular: *solo == 1, visto: u16::from_be_bytes([*n0, *n1]) })
            }
            [MARCA, DE_LAS_APPS, n0, n1, por_app @ 0..=1, cuantas, resto @ ..] => Some(Mensaje::Apps {
                visto: u16::from_be_bytes([*n0, *n1]),
                por_app: *por_app == 1,
                apps: leer_apps(*cuantas, resto)?,
            }),
            [MARCA, DEL_ELEGIR, n0, n1, por_app @ 0..=1, cuantas, resto @ ..] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                let (ids, sobra) = resto.as_chunks::<2>();
                let cuadra = sobra.is_empty() && ids.len() == usize::from(*cuantas) && ids.len() <= MAX_APPS;
                (n != 0 && cuadra).then(|| Mensaje::Elegir {
                    n,
                    por_app: *por_app == 1,
                    ids: ids.iter().map(|id| u16::from_be_bytes(*id)).collect(),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn celular(mic: Mic, pedido: Option<Pedido>, nombre: &str) -> Mensaje {
        Mensaje::Celular { mic, pedido, nombre: nombre.into() }
    }

    #[test]
    fn va_y_vuelve() {
        let voz = Voz { volumen: 70, ..Voz::default() };
        for m in [
            celular(Mic::Llamada, None, "Pixel 8"),
            celular(Mic::Encendido, Some(Pedido { n: 40_000, campos: TODOS, voz }), ""),
            Mensaje::Microfono { clase: Clase::Bluetooth, respaldo: false, nombre: "Buds".into() },
            Mensaje::Microfono { clase: Clase::Celular, respaldo: true, nombre: String::new() },
            Mensaje::Pc { modo: Modo::Prueba, senal: 3, escucha: Escucha::Apps, visto: 40_000, voz },
            Mensaje::Oir { n: 40_000, quiere: true },
            Mensaje::Parlante { suena: true, visto: 40_000 },
            Mensaje::Callar { n: 40_000, quiere: true },
            Mensaje::Altavoces { solo_celular: true, visto: 40_000 },
            Mensaje::Apps {
                visto: 40_000,
                por_app: true,
                apps: vec![
                    App { id: 1, elegida: true, nombre: "Google Chrome".into() },
                    App { id: 40_000, elegida: false, nombre: String::new() },
                ],
            },
            Mensaje::Apps { visto: 0, por_app: false, apps: Vec::new() },
            Mensaje::Elegir { n: 40_000, por_app: true, ids: vec![1, 40_000] },
            Mensaje::Elegir { n: 1, por_app: false, ids: Vec::new() },
        ] {
            assert_eq!(Mensaje::leer(&m.codificar()), Some(m));
        }
    }

    #[test]
    fn el_sonido_y_la_basura_no_son_avisos() {
        for malo in [&[][..], &[1, 0, 0, 0, 0, 9], &[2], &[2, 0, 0], &[2, 1, 0, 3]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
        let pc = Mensaje::Pc { modo: Modo::Vivo, senal: 3, escucha: Escucha::Apps, visto: 0, voz: Voz::default() };
        let cel = celular(Mic::Apagado, Some(Pedido { n: 1, campos: 1, voz: Voz::default() }), "a");
        // Cada campo fuera de rango, uno a uno: (mensaje, posición, valor).
        for (m, en, valor) in [
            (&pc, 2, 3),     // modo
            (&pc, 3, 4),     // señal
            (&pc, 4, 2),     // escucha
            (&pc, 10, 3),    // ajustes imposibles
            (&cel, 2, 3),    // micrófono
            (&cel, 4, 0),    // campos sin número de pedido
            (&cel, 5, 0x80), // campo que no existe
            (&cel, 6, 0),    // pedido sin campos
            (&cel, 10, 3),   // ajustes imposibles
            (&cel, 11, 0xff), // nombre que no es texto
        ] {
            let mut bytes = m.codificar();
            bytes[en] = valor;
            assert_eq!(Mensaje::leer(&bytes), None, "{m:?} [{en}] = {valor}");
        }
        let largo = [celular(Mic::Apagado, None, "").codificar(), vec![b'a'; MAX_NOMBRE + 1]].concat();
        assert_eq!(Mensaje::leer(&largo), None);
        for malo in [&[2, 2, 3, 0][..], &[2, 2, 0, 2], &[2, 2, 0], &[2, 2, 0, 0, 0xff]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
        // Pedir oír sin número, con otro valor o a medias; y lo mismo al contestar.
        for malo in [&[2, 3, 0, 0, 1][..], &[2, 3, 0, 1, 2], &[2, 3, 0, 1], &[2, 4, 2, 0, 1], &[2, 4, 0, 0]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
        // Lo mismo con callar la PC.
        for malo in [&[2, 5, 0, 0, 1][..], &[2, 5, 0, 1, 2], &[2, 5, 0, 1], &[2, 6, 2, 0, 1], &[2, 6, 0, 0]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
    }

    #[test]
    fn las_listas_de_apps_mal_formadas_no_son_avisos() {
        // Sin número de pedido, cuenta que no cuadra, sobra o falta, y de más.
        let demas = [&[2, 8, 0, 1, 1, MAX_APPS as u8 + 1][..], &[0, 1].repeat(MAX_APPS + 1)].concat();
        for malo in [
            &[2, 8, 0, 0, 1, 0][..],
            &[2, 8, 0, 1, 2, 0],
            &[2, 8, 0, 1, 1, 1],
            &[2, 8, 0, 1, 1, 1, 0],
            &[2, 8, 0, 1, 1, 0, 9],
            &demas,
            &[2, 7, 0, 0, 2, 0],
            &[2, 7, 0, 0, 1, 1],
            &[2, 7, 0, 0, 1, 1, 0, 1, 2, 0],
            &[2, 7, 0, 0, 1, 1, 0, 1, 0, 3, b'a'],
            &[2, 7, 0, 0, 1, 0, 9],
        ] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
    }

    /// Una PC de antes sigue entendiendo al celular de ahora.
    #[test]
    fn el_aviso_del_celular_no_cambia() {
        let de_siempre = [&[2, 0, 1, 0, 0, 0, 0][..], &Voz::default().empacar().to_be_bytes(), b"a"].concat();
        assert_eq!(celular(Mic::Encendido, None, "a").codificar(), de_siempre);
    }

    #[test]
    fn el_nombre_se_recorta_y_se_limpia() {
        let m = celular(Mic::Apagado, None, &format!("a\n{}", "ñ".repeat(40)));
        let Some(Mensaje::Celular { nombre, .. }) = Mensaje::leer(&m.codificar()) else {
            panic!("no se leyó");
        };
        assert_eq!(nombre, format!("a{}", "ñ".repeat(19)));
        let m = Mensaje::Microfono { clase: Clase::Bluetooth, respaldo: false, nombre: "a\n".repeat(60) };
        let Some(Mensaje::Microfono { nombre, .. }) = Mensaje::leer(&m.codificar()) else {
            panic!("no se leyó");
        };
        assert_eq!(nombre, "a".repeat(MAX_NOMBRE));
    }
}
