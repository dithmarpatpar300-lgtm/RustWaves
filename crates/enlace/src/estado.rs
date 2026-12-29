//! Lo que cada equipo le cuenta al otro. Viaja como el sonido, en datagramas
//! cifrados, y se repite: si uno se pierde, llega el siguiente. Que dejen de
//! llegar es la señal perdida.
//!
//! Nada de esto enciende un micrófono: la PC dice qué hace con la voz y cómo
//! está ajustada; el celular, cómo está y qué ajuste pide.

use std::time::Duration;

use novedad::Version;

use crate::aparatos::{self, Bateria, DeEstaPc};
use crate::control::Control;
use crate::nombre::a_la_vista;
use crate::voz::{Campos, DE_SIEMPRE, TODOS, Voz};

/// El primer byte lo distingue del sonido, que empieza por 1.
pub(crate) const MARCA: u8 = 2;
const DEL_CELULAR: u8 = 0;
const DE_LA_PC: u8 = 1;
const DEL_MICROFONO: u8 = 2;
const DEL_OIDO: u8 = 3;
const DEL_PARLANTE: u8 = 4;
const DEL_CALLAR: u8 = 5;
const DE_LOS_ALTAVOCES: u8 = 6;
const DE_LAS_APPS: u8 = 7;
const DEL_ELEGIR: u8 = 8;
const DEL_EQUIPO: u8 = 9;
const DEL_RECIBE: u8 = 10;
const DEL_ENVIO: u8 = 11;
const DEL_VOLUMEN: u8 = 12;
// Del 13 al 20, en `control`.
const DE_MEJORAR: u8 = 21;
// El 22 y el 23, en `aparatos`.

/// Lo que un equipo sabe hacer, en los bits de [`Equipo::capacidades`]. Solo
/// se suman bits nuevos: ninguno cambia de significado.
pub const CAP_PARLANTE: u32 = 1;
/// «Por app» y «Solo el celular».
pub const CAP_POR_APP: u32 = 2;
/// Lo que suena en el celular, en la PC. La PC: sabe recibirlo.
pub const CAP_MUSICA_A_PC: u32 = 4;
/// La PC: el celular puede cambiar el volumen de lo que manda.
pub const CAP_VOLUMEN: u32 = 8;
/// La PC: el celular puede controlar su música y sus volúmenes, si ella le da
/// permiso ([`Control`]).
pub const CAP_CONTROL: u32 = 16;
/// La PC: sabe limpiar la voz y acercarla ([`Mensaje::Mejorar`]).
pub const CAP_MEJORAS: u32 = 32;
/// El celular: la PC puede controlar su música, si él le da permiso. Son los
/// avisos de [`Control`], al revés.
pub const CAP_MI_MUSICA: u32 = 64;
/// Los dos: sabe leer [`Mensaje::Baterias`].
pub const CAP_BATERIAS: u32 = 128;
/// Los dos: sabe recibir y enviar archivos, enlaces y textos ([`crate::envios`]).
pub const CAP_ENVIAR: u32 = 256;
/// Bytes de un nombre (del celular o de su micrófono), como mucho.
pub const MAX_NOMBRE: usize = 40;

/// El ritmo lo marca el celular, para no despertar su radio más de lo que
/// hace falta; la PC contesta a cada aviso y avisa sola si cambia algo.
pub const LATIDO_HABLANDO: Duration = Duration::from_millis(500);
pub const LATIDO_QUIETO: Duration = Duration::from_secs(1);
/// Sin noticias este tiempo, la señal se perdió.
pub const SILENCIO: Duration = Duration::from_millis(2500);

/// Si el número `n` es más nuevo que el `visto` (0, ninguno): un datagrama que
/// llega tarde no deshace lo posterior. La cuenta da la vuelta al pasar de 65535.
pub fn es_posterior(n: u16, visto: u16) -> bool {
    visto == 0 || (1..32768).contains(&n.wrapping_sub(visto))
}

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
    /// pedido aplicado. `voz`: `None` si trae unos ajustes que aquí no existen
    /// (un programa más nuevo); lo demás sigue valiendo.
    Pc { modo: Modo, senal: u8, escucha: Escucha, visto: u16, voz: Option<Voz> },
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
    /// Qué versión corre el otro y qué sabe hacer. Lo mandan los dos con cada
    /// latido; si no llega, es un programa 0.4.0 o anterior.
    Equipo(Equipo),
    /// La PC: si está sonando lo que manda el celular y el número de la última
    /// vez que la persona le dio a «Parar» (0, ninguna). Nunca pide encender.
    /// `volumen`: a cuánto suena, de 0 a 100, y el último [`Mensaje::Volumen`]
    /// aplicado en esta conexión (0, ninguno); `None` si no lo dice.
    Recibe { sonando: bool, parar: u16, volumen: Option<(u8, u16)> },
    /// El celular, mientras manda su sonido: a qué volumen, de 0 a 100, tiene
    /// que quedar en la PC. Se repite como `Oir`.
    Volumen { n: u16, valor: u8 },
    /// El celular: un pedido con algo de lo que una PC de antes no conoce. Va en
    /// lugar del de [`Mensaje::Celular`], con la misma cuenta y el mismo `visto`.
    Mejorar(Pedido),
    /// El celular: si manda su sonido, el último «Parar» que atendió, qué
    /// manda (vacío, todo) y si una app no se deja copiar (vacío, no se sabe
    /// cuál).
    Envio { enviando: bool, parado: u16, fuente: String, negada: Option<String> },
    /// Controlar la música del otro: la de la PC desde el celular, o al revés.
    Control(Control),
    /// Los dos: la batería propia y las de sus aparatos. Vacío, sin dato.
    Baterias(Vec<Bateria>),
    /// La PC: cómo se llama y desde cuándo está encendida, para que el celular
    /// la busque si cambia de dirección y sepa decir por qué se fue.
    DeEstaPc(DeEstaPc),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Equipo {
    pub version: Version,
    /// Bits `CAP_*`; los que no se conozcan se ignoran.
    pub capacidades: u32,
    /// Qué Android corre el celular; 0, no lo dijo o es la PC.
    pub android: u8,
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
        let nombre = de_nombre(std::str::from_utf8(nombre).ok()?);
        apps.push(App { id: u16::from_be_bytes([*i0, *i1]), elegida: *elegida == 1, nombre });
        resto = sigue;
    }
    resto.is_empty().then_some(apps)
}

/// Deja solo lo que se puede enseñar, sin pasar de `tope` bytes.
pub(crate) fn limpiar(texto: &str, tope: usize) -> String {
    let limpio = a_la_vista(texto);
    limpio[..limpio.floor_char_boundary(tope)].trim_end().to_string()
}

fn de_nombre(texto: &str) -> String {
    limpiar(texto, MAX_NOMBRE)
}

impl Mensaje {
    pub fn codificar(&self) -> Vec<u8> {
        match self {
            Mensaje::Celular { mic, pedido, nombre } => {
                let (n, campos, voz) = pedido.map_or((0, 0, Voz::default()), |p| (p.n, p.campos, p.voz));
                let ([n0, n1], [c0, c1]) = (n.to_be_bytes(), campos.to_be_bytes());
                let cabeza = [MARCA, DEL_CELULAR, *mic as u8, n0, n1, c0, c1];
                [&cabeza[..], &voz.empacar().to_be_bytes(), de_nombre(nombre).as_bytes()].concat()
            }
            Mensaje::Microfono { clase, respaldo, nombre } => {
                let cabeza = [MARCA, DEL_MICROFONO, *clase as u8, u8::from(*respaldo)];
                [&cabeza[..], de_nombre(nombre).as_bytes()].concat()
            }
            Mensaje::Pc { modo, senal, escucha, visto, voz } => {
                let [n0, n1] = visto.to_be_bytes();
                let cabeza = [MARCA, DE_LA_PC, *modo as u8, (*senal).min(3), *escucha as u8, n0, n1];
                // Sin voz va un valor que nadie entiende: se vuelve a leer igual.
                let mejoras = voz.map_or(0, Voz::mejoras);
                let voz = voz.map_or(u32::MAX, Voz::empacar);
                let mut bytes = [&cabeza[..], &voz.to_be_bytes()].concat();
                // Al final, y solo si hay algo puesto: desde la 0.4.1 un celular lo
                // ignora; antes tiraba el aviso, y a esos la PC no se lo manda.
                if mejoras != 0 {
                    bytes.push(mejoras);
                }
                bytes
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
                    let nombre = de_nombre(&app.nombre);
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
            Mensaje::Equipo(Equipo { version, capacidades, android }) => {
                let cabeza = [MARCA, DEL_EQUIPO, version.mayor, version.menor, version.parche];
                let mut bytes = [&cabeza[..], &capacidades.to_be_bytes()].concat();
                if *android != 0 {
                    bytes.push(*android);
                }
                bytes
            }
            Mensaje::Recibe { sonando, parar, volumen } => {
                let [n0, n1] = parar.to_be_bytes();
                let mut bytes = vec![MARCA, DEL_RECIBE, u8::from(*sonando), n0, n1];
                if let Some((valor, visto)) = volumen {
                    bytes.push(*valor);
                    bytes.extend(visto.to_be_bytes());
                }
                bytes
            }
            Mensaje::Volumen { n, valor } => {
                let [n0, n1] = n.to_be_bytes();
                vec![MARCA, DEL_VOLUMEN, n0, n1, *valor]
            }
            Mensaje::Mejorar(Pedido { n, campos, voz }) => {
                let ([n0, n1], [c0, c1]) = (n.to_be_bytes(), campos.to_be_bytes());
                let cabeza = [MARCA, DE_MEJORAR, n0, n1, c0, c1];
                [&cabeza[..], &voz.empacar().to_be_bytes(), &[voz.mejoras()]].concat()
            }
            Mensaje::Envio { enviando, parado, fuente, negada } => {
                let [n0, n1] = parado.to_be_bytes();
                let fuente = de_nombre(fuente);
                let cabeza = [MARCA, DEL_ENVIO, u8::from(*enviando), n0, n1];
                let medio = [u8::from(negada.is_some()), fuente.len() as u8];
                let negada = negada.as_deref().map(de_nombre).unwrap_or_default();
                [&cabeza[..], &medio, fuente.as_bytes(), negada.as_bytes()].concat()
            }
            Mensaje::Control(control) => control.codificar(),
            Mensaje::Baterias(baterias) => aparatos::codificar_baterias(baterias),
            Mensaje::DeEstaPc(pc) => pc.codificar(),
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
                let voz = Voz::desempacar(u32::from_be_bytes([*v0, *v1, *v2, *v3]));
                let pedido = match (u16::from_be_bytes([*n0, *n1]), campos) {
                    (0, 0) => None,
                    // Un campo o una voz de un programa más nuevo: sin pedido.
                    (n, campos) if n != 0 && campos != 0 => {
                        voz.filter(|_| campos & !DE_SIEMPRE == 0).map(|voz| Pedido { n, campos, voz })
                    }
                    _ => return None,
                };
                Some(Mensaje::Celular { mic, pedido, nombre: de_nombre(std::str::from_utf8(nombre).ok()?) })
            }
            [MARCA, DEL_MICROFONO, clase, respaldo @ 0..=1, nombre @ ..] if nombre.len() <= MAX_NOMBRE => {
                let clase = match clase {
                    0 => Clase::Celular,
                    1 => Clase::Cable,
                    2 => Clase::Bluetooth,
                    _ => return None,
                };
                let nombre = de_nombre(std::str::from_utf8(nombre).ok()?);
                Some(Mensaje::Microfono { clase, respaldo: *respaldo == 1, nombre })
            }
            // Los de largo fijo ignoran lo que sobre: es de un programa más nuevo.
            [MARCA, DE_LA_PC, modo, senal @ 0..=3, escucha, n0, n1, v0, v1, v2, v3, resto @ ..] => {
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
                // Sin decir nada de las mejoras, apagadas.
                let mejoras = resto.first().copied().unwrap_or(0);
                let voz = Voz::desempacar(u32::from_be_bytes([*v0, *v1, *v2, *v3])).map(|v| v.con_mejoras(mejoras));
                let visto = u16::from_be_bytes([*n0, *n1]);
                Some(Mensaje::Pc { modo, senal: *senal, escucha, visto, voz })
            }
            [MARCA, DEL_OIDO, n0, n1, quiere @ 0..=1, ..] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                (n != 0).then_some(Mensaje::Oir { n, quiere: *quiere == 1 })
            }
            [MARCA, DEL_PARLANTE, suena @ 0..=1, n0, n1, ..] => {
                Some(Mensaje::Parlante { suena: *suena == 1, visto: u16::from_be_bytes([*n0, *n1]) })
            }
            [MARCA, DEL_CALLAR, n0, n1, quiere @ 0..=1, ..] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                (n != 0).then_some(Mensaje::Callar { n, quiere: *quiere == 1 })
            }
            [MARCA, DEL_EQUIPO, mayor, menor, parche, c0, c1, c2, c3, resto @ ..] => {
                let version = Version { mayor: *mayor, menor: *menor, parche: *parche };
                let capacidades = u32::from_be_bytes([*c0, *c1, *c2, *c3]);
                Some(Mensaje::Equipo(Equipo { version, capacidades, android: resto.first().copied().unwrap_or(0) }))
            }
            [MARCA, DE_LOS_ALTAVOCES, solo @ 0..=1, n0, n1, ..] => {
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
            [MARCA, DEL_RECIBE, sonando @ 0..=1, n0, n1, resto @ ..] => {
                let volumen = match resto {
                    [valor @ 0..=100, v0, v1, ..] => Some((*valor, u16::from_be_bytes([*v0, *v1]))),
                    _ => None,
                };
                Some(Mensaje::Recibe { sonando: *sonando == 1, parar: u16::from_be_bytes([*n0, *n1]), volumen })
            }
            [MARCA, DEL_VOLUMEN, n0, n1, valor @ 0..=100, ..] => {
                let n = u16::from_be_bytes([*n0, *n1]);
                (n != 0).then_some(Mensaje::Volumen { n, valor: *valor })
            }
            [MARCA, DE_MEJORAR, n0, n1, c0, c1, v0, v1, v2, v3, mejoras, ..] => {
                let (n, campos) = (u16::from_be_bytes([*n0, *n1]), u16::from_be_bytes([*c0, *c1]));
                let voz = Voz::desempacar(u32::from_be_bytes([*v0, *v1, *v2, *v3]))?.con_mejoras(*mejoras);
                let vale = n != 0 && campos != 0 && campos & !TODOS == 0;
                vale.then_some(Mensaje::Mejorar(Pedido { n, campos, voz }))
            }
            [MARCA, DEL_ENVIO, enviando @ 0..=1, n0, n1, hay @ 0..=1, largo, resto @ ..] => {
                let (fuente, negada) = resto.split_at_checked(usize::from(*largo))?;
                if fuente.len() > MAX_NOMBRE || negada.len() > MAX_NOMBRE || (*hay == 0 && !negada.is_empty()) {
                    return None;
                }
                let texto = |t| Some(de_nombre(std::str::from_utf8(t).ok()?));
                Some(Mensaje::Envio {
                    enviando: *enviando == 1,
                    parado: u16::from_be_bytes([*n0, *n1]),
                    fuente: texto(fuente)?,
                    negada: if *hay == 1 { Some(texto(negada)?) } else { None },
                })
            }
            [MARCA, aparatos::DE_LAS_BATERIAS, resto @ ..] => aparatos::leer_baterias(resto).map(Mensaje::Baterias),
            [MARCA, aparatos::DE_ESTA_PC, resto @ ..] => DeEstaPc::leer(resto).map(Mensaje::DeEstaPc),
            _ => Control::leer(bytes).map(Mensaje::Control),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_pedido_repetido_o_atrasado_no_cuenta() {
        assert!(es_posterior(7, 0), "el primero de la sesión, sea cual sea");
        assert!(es_posterior(8, 7));
        assert!(es_posterior(1, u16::MAX), "al dar la vuelta");
        assert!(!es_posterior(7, 7));
        assert!(!es_posterior(6, 7));
        assert!(!es_posterior(u16::MAX, 1));
        assert!(es_posterior(201, 1), "tras perderse muchos pedidos seguidos");
    }

    fn celular(mic: Mic, pedido: Option<Pedido>, nombre: &str) -> Mensaje {
        Mensaje::Celular { mic, pedido, nombre: nombre.into() }
    }

    #[test]
    fn va_y_vuelve() {
        let voz = Voz { volumen: 70, ..Voz::default() };
        for m in [
            celular(Mic::Llamada, None, "Pixel 8"),
            celular(Mic::Encendido, Some(Pedido { n: 40_000, campos: DE_SIEMPRE, voz }), ""),
            Mensaje::Mejorar(Pedido { n: 40_000, campos: TODOS, voz: Voz { limpiar: true, lejos: true, ..voz } }),
            Mensaje::Pc {
                modo: Modo::Vivo,
                senal: 0,
                escucha: Escucha::Apps,
                visto: 1,
                voz: Some(Voz { lejos: true, ..voz }),
            },
            Mensaje::Microfono { clase: Clase::Bluetooth, respaldo: false, nombre: "Buds".into() },
            Mensaje::Microfono { clase: Clase::Celular, respaldo: true, nombre: String::new() },
            Mensaje::Pc { modo: Modo::Prueba, senal: 3, escucha: Escucha::Apps, visto: 40_000, voz: Some(voz) },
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
            Mensaje::Recibe { sonando: true, parar: 40_000, volumen: None },
            Mensaje::Recibe { sonando: false, parar: 0, volumen: Some((100, 40_000)) },
            Mensaje::Volumen { n: 40_000, valor: 0 },
            Mensaje::Volumen { n: 1, valor: 100 },
            Mensaje::Envio { enviando: true, parado: 0, fuente: String::new(), negada: None },
            Mensaje::Envio { enviando: true, parado: 3, fuente: "Spotify".into(), negada: Some(String::new()) },
            Mensaje::Envio { enviando: false, parado: 40_000, fuente: "a, b".into(), negada: Some("Netflix".into()) },
        ] {
            assert_eq!(Mensaje::leer(&m.codificar()), Some(m));
        }
    }

    #[test]
    fn el_sonido_y_la_basura_no_son_avisos() {
        for malo in [&[][..], &[1, 0, 0, 0, 0, 9], &[2], &[2, 0, 0], &[2, 1, 0, 3]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
        let voz = Some(Voz::default());
        let pc = Mensaje::Pc { modo: Modo::Vivo, senal: 3, escucha: Escucha::Apps, visto: 0, voz };
        let cel = celular(Mic::Apagado, Some(Pedido { n: 1, campos: 1, voz: Voz::default() }), "a");
        // Cada campo fuera de rango, uno a uno: (mensaje, posición, valor).
        for (m, en, valor) in [
            (&pc, 2, 3),     // modo
            (&pc, 3, 4),     // señal
            (&pc, 4, 2),     // escucha
            (&cel, 2, 3),    // micrófono
            (&cel, 4, 0),    // campos sin número de pedido
            (&cel, 6, 0),    // pedido sin campos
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

    #[test]
    fn los_avisos_del_envio_mal_formados_no_son_avisos() {
        let largo = [&[2, 11, 1, 0, 0, 0, 41][..], &[b'a'; 41]].concat();
        for malo in [
            &[2, 10, 2, 0, 1][..],
            &[2, 10, 1, 0],
            &[2, 11, 2, 0, 0, 0, 0],
            &[2, 11, 1, 0, 0, 2, 0],
            // Sin negada no sobra nada.
            &[2, 11, 1, 0, 0, 0, 0, b'a'],
            &[2, 11, 1, 0, 0, 0, 2, b'a'],
            &[2, 11, 1, 0, 0, 0, 1, 0xff],
            &largo,
        ] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
        let entero = Mensaje::Envio { enviando: true, parado: 0, fuente: "Spotify".into(), negada: None }.codificar();
        for corto in 0..entero.len() {
            assert_eq!(Mensaje::leer(&entero[..corto]), None, "{corto}");
        }
    }

    #[test]
    fn el_equipo_dice_su_version_y_lo_que_sabe() {
        let version = "0.4.1".parse().unwrap();
        let equipo = |android| Mensaje::Equipo(Equipo { version, capacidades: CAP_PARLANTE | CAP_POR_APP, android });
        let bytes = [2, 9, 0, 4, 1, 0, 0, 0, 3];
        assert_eq!(equipo(0).codificar(), bytes);
        assert_eq!(Mensaje::leer(&bytes), Some(equipo(0)));
        // Desde la 0.6.1, el celular dice su Android.
        assert_eq!(equipo(16).codificar(), [&bytes[..], &[16]].concat());
        // Uno más nuevo puede contar más cosas al final.
        assert_eq!(Mensaje::leer(&[&bytes[..], &[16, 7, 7]].concat()), Some(equipo(16)));
        for corto in 0..bytes.len() {
            assert_eq!(Mensaje::leer(&bytes[..corto]), None, "{corto}");
        }
    }

    /// Los de largo fijo de un programa más nuevo pueden traer algo más.
    #[test]
    fn lo_que_sobra_en_un_aviso_de_largo_fijo_no_estorba() {
        let voz = Voz { limpiar: true, ..Voz::default() };
        for m in [
            Mensaje::Pc { modo: Modo::Vivo, senal: 1, escucha: Escucha::Apps, visto: 2, voz: Some(voz) },
            Mensaje::Mejorar(Pedido { n: 3, campos: TODOS, voz }),
            Mensaje::Oir { n: 3, quiere: true },
            Mensaje::Parlante { suena: true, visto: 3 },
            Mensaje::Callar { n: 3, quiere: true },
            Mensaje::Altavoces { solo_celular: true, visto: 3 },
            Mensaje::Recibe { sonando: true, parar: 3, volumen: Some((80, 3)) },
            Mensaje::Volumen { n: 3, valor: 85 },
        ] {
            let mas = [m.codificar(), vec![9, 9]].concat();
            assert_eq!(Mensaje::leer(&mas), Some(m));
        }
    }

    /// El volumen va al final: sin él, a medias o fuera de rango, lo demás vale.
    #[test]
    fn un_recibe_sin_volumen_sigue_valiendo() {
        let entero = [2, 10, 1, 0, 3, 85, 1, 2];
        let recibe = |volumen| Some(Mensaje::Recibe { sonando: true, parar: 3, volumen });
        assert_eq!(recibe(Some((85, 258))).unwrap().codificar(), entero);
        assert_eq!(Mensaje::leer(&entero), recibe(Some((85, 258))));
        for corto in 5..entero.len() {
            assert_eq!(Mensaje::leer(&entero[..corto]), recibe(None), "{corto}");
        }
        assert_eq!(Mensaje::leer(&[2, 10, 1, 0, 3, 101, 1, 2]), recibe(None));
    }

    #[test]
    fn un_volumen_mal_formado_no_es_un_aviso() {
        assert_eq!(Mensaje::Volumen { n: 258, valor: 85 }.codificar(), [2, 12, 1, 2, 85]);
        // Sin número, fuera de rango y a medias.
        for malo in [&[2, 12, 0, 0, 85][..], &[2, 12, 0, 1, 101], &[2, 12, 0, 1, 255], &[2, 12, 0, 1], &[2, 12]] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
    }

    #[test]
    fn un_mejorar_mal_formado_no_es_un_aviso() {
        let pedido = |n, campos| Mensaje::Mejorar(Pedido { n, campos, voz: Voz::default() }).codificar();
        let bueno = pedido(1, TODOS);
        for corto in 0..bueno.len() {
            assert_eq!(Mensaje::leer(&bueno[..corto]), None, "{corto}");
        }
        // Sin número, sin campos, con un campo o unos ajustes que no existen.
        let mut rota = bueno.clone();
        rota[9] = 3;
        for malo in [pedido(0, 1), pedido(1, 0), pedido(1, TODOS + 1), rota] {
            assert_eq!(Mensaje::leer(&malo), None, "{malo:?}");
        }
    }

    /// Unos ajustes que no se entienden no dejan sin señal: se ignoran solos.
    #[test]
    fn una_voz_desconocida_no_tira_el_aviso() {
        let voz = Some(Voz::default());
        let mut pc = Mensaje::Pc { modo: Modo::Prueba, senal: 2, escucha: Escucha::Apps, visto: 5, voz }.codificar();
        pc[10] = 3;
        let sin_voz = Mensaje::Pc { modo: Modo::Prueba, senal: 2, escucha: Escucha::Apps, visto: 5, voz: None };
        assert_eq!(Mensaje::leer(&pc), Some(sin_voz.clone()));
        assert_eq!(Mensaje::leer(&sin_voz.codificar()), Some(sin_voz));

        let mut cel = celular(Mic::Encendido, Some(Pedido { n: 1, campos: 1, voz: Voz::default() }), "a").codificar();
        cel[10] = 3;
        assert_eq!(Mensaje::leer(&cel), Some(celular(Mic::Encendido, None, "a")));
        // Lo mismo con un campo que aquí no existe.
        let mut cel = celular(Mic::Encendido, Some(Pedido { n: 1, campos: 1, voz: Voz::default() }), "a").codificar();
        cel[5] = 0x80;
        assert_eq!(Mensaje::leer(&cel), Some(celular(Mic::Encendido, None, "a")));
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

    /// El nombre del celular es quien «quiere enviarte» algo.
    #[test]
    fn un_nombre_no_engana_con_lo_que_no_se_ve() {
        assert_eq!(de_nombre(" Pixel\u{202E}\u{200B}\u{3000}  8\u{FEFF} "), "Pixel 8");
        assert_eq!(de_nombre("\u{2800}\u{3164} "), "", "como si no trajera nombre");
        let justo = de_nombre(&format!("{} bcd", "a".repeat(MAX_NOMBRE - 1)));
        assert_eq!(justo, "a".repeat(MAX_NOMBRE - 1), "ni un espacio colgando al cortar");
        assert_eq!(de_nombre(&justo), justo);
    }
}
