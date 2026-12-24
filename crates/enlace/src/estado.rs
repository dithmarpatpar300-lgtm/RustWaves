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
