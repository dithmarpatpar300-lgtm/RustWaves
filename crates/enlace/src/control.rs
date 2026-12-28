//! Controlar la PC desde el celular: la música y los volúmenes, y nada más.
//!
//! Viaja como los demás avisos de [`crate::estado`]. El permiso lo da la PC, y
//! lo mira en cada orden: que aquí se pueda pedir algo no quiere decir que se haga.

use crate::estado::{MARCA, MAX_NOMBRE, limpiar};

const DEL_MIRAR: u8 = 13;
const DEL_PERMISO: u8 = 14;
const DEL_MEDIO: u8 = 15;
const DE_LOS_MEDIOS: u8 = 16;
const DE_LOS_VOLUMENES: u8 = 17;
const DEL_MANDAR: u8 = 18;
const DEL_MOVER: u8 = 19;
const DEL_BAILE: u8 = 20;
const DEL_APARATO: u8 = 24;

/// Bytes de cada texto, como mucho: todo aviso cabe en un datagrama.
pub const MAX_TITULO: usize = 120;
pub const MAX_ARTISTA: usize = 80;
/// El título en la lista para elegir, que va recortado.
const MAX_TITULO_LISTA: usize = 80;
/// Programas con música que caben en la lista para elegir.
pub const MAX_MEDIOS: usize = 6;
/// Programas con su volumen que caben en un aviso.
pub const MAX_PROGRAMAS: usize = 8;

/// Qué está mirando la persona en el celular: la PC solo cuenta eso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mira {
    #[default]
    Nada,
    /// Lo que suena.
    Barra,
    /// Además, los programas y los volúmenes.
    Hoja,
}

/// Todo lo que el celular le puede mandar a la música. Pausar y seguir van
/// aparte: repetir una orden, o perderla, no deja la música al revés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Pausar,
    Seguir,
    Anterior,
    Siguiente,
    /// Llevar la canción ahí, en milisegundos desde que empieza.
    IrA(u32),
}

/// Qué pasó con la última orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Caso {
    /// Todavía no se sabe, o no hubo ninguna.
    #[default]
    Espera,
    Hecho,
    /// El programa no hizo caso.
    SinRespuesta,
}

/// Lo que suena, o está en pausa, en el programa que se controla.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Medio {
    /// Vale mientras el programa de la PC siga abierto.
    pub id: u16,
    pub suena: bool,
    /// Los botones que el programa permite.
    pub pausa: bool,
    pub anterior: bool,
    pub siguiente: bool,
    /// Deja moverse por la canción, y se sabe cuánto dura.
    pub salta: bool,
    /// Número de su carátula, que viaja aparte; 0, no tiene.
    pub caratula: u16,
    /// Por dónde va y cuánto dura, en milisegundos; 0 de duración, no se sabe.
    pub va: u32,
    pub dura: u32,
    pub programa: String,
    pub titulo: String,
    pub artista: String,
}

/// Un programa con música, para elegir cuál se controla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fuente {
    pub id: u16,
    pub suena: bool,
    pub programa: String,
    pub titulo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volumen {
    /// De 0 a 100.
    pub valor: u8,
    pub mudo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programa {
    /// No es el de [`Medio`]: un programa puede tener volumen y no música.
    pub id: u16,
    pub volumen: Volumen,
    /// Se está oyendo en el celular: su barra no se mueve.
    pub en_celular: bool,
    pub nombre: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// El celular. `programa`: el que eligió la persona; 0, el que diga Windows.
    /// `baile`: quiere [`Control::Baile`] para mover el borde.
    Mirar { que: Mira, baile: bool, programa: u16 },
    /// La PC: si este celular puede, y qué pasó con la última orden.
    Permiso { puede: bool, visto: u16, caso: Caso },
    /// La PC: lo que se controla; `None`, no hay nada.
    Medio(Option<Medio>),
    /// La PC: los programas entre los que se puede elegir.
    Medios(Vec<Fuente>),
    /// La PC: sus volúmenes y el último [`Control::Mover`] aplicado. `pc`:
    /// `None` si no hay salida de sonido.
    Volumenes { visto: u16, pc: Option<Volumen>, solo_celular: bool, programas: Vec<Programa> },
    /// El celular. Se repite hasta que [`Control::Permiso`] la confirma; `n`
    /// nunca es 0. `programa`: el de [`Medio`].
    Mandar { n: u16, programa: u16, orden: Orden },
    /// El celular mueve una barra; solo vale la última. `programa`: el de
    /// [`Programa`]; 0, toda la PC.
    Mover { n: u16, programa: u16, valor: u8 },
    /// La PC: alturas de graves, medios y agudos de lo que suena, y sus ritmos.
    /// Nunca es sonido.
    Baile([u8; 6]),
    /// Quien obedece: cuántos pasos tiene su volumen (0, no lo dice) y si puede
    /// medir lo que suena para mandar [`Control::Baile`].
    Aparato { pasos: u8, ondas: bool },
}

fn si(bits: u8, cual: u8) -> bool {
    bits & (1 << cual) != 0
}

/// Junta síes y noes, el primero en el bit más bajo.
fn bits(cuales: &[bool]) -> u8 {
    cuales.iter().enumerate().fold(0, |suma, (i, si)| suma | u8::from(*si) << i)
}

/// Va leyendo un aviso de largo variable; `None` en cuanto falta algo.
struct Lector<'a>(&'a [u8]);

impl Lector<'_> {
    fn tomar<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (primero, resto) = self.0.split_first_chunk::<N>()?;
        self.0 = resto;
        Some(*primero)
    }

    fn u8(&mut self) -> Option<u8> {
        self.tomar::<1>().map(|[b]| b)
    }

    fn u16(&mut self) -> Option<u16> {
        self.tomar().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.tomar().map(u32::from_be_bytes)
    }

    /// Un texto con su largo delante.
    fn texto(&mut self, tope: usize) -> Option<String> {
        let largo = usize::from(self.u8()?);
        let (texto, resto) = self.0.split_at_checked(largo).filter(|_| largo <= tope)?;
        self.0 = resto;
        Some(limpiar(std::str::from_utf8(texto).ok()?, tope))
    }

    fn volumen(&mut self) -> Option<u8> {
        self.u8().filter(|v| *v <= 100)
    }

    /// Una lista con su cuenta delante.
    fn lista<T>(&mut self, tope: usize, uno: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let cuantos = usize::from(self.u8()?);
        (cuantos <= tope).then(|| (0..cuantos).map(|_| uno(self)).collect())?
    }

    /// `que`, si no sobró nada.
    fn acabar<T>(self, que: T) -> Option<T> {
        self.0.is_empty().then_some(que)
    }
}

fn texto(bytes: &mut Vec<u8>, que: &str, tope: usize) {
    let limpio = limpiar(que, tope);
    bytes.push(limpio.len() as u8);
    bytes.extend(limpio.as_bytes());
}

impl Control {
    pub fn codificar(&self) -> Vec<u8> {
        let con = |clase: u8, resto: &[u8]| [&[MARCA, clase], resto].concat();
        match self {
            Control::Mirar { que, baile, programa } => {
                let [p0, p1] = programa.to_be_bytes();
                con(DEL_MIRAR, &[*que as u8, u8::from(*baile), p0, p1])
            }
            Control::Permiso { puede, visto, caso } => {
                let [n0, n1] = visto.to_be_bytes();
                con(DEL_PERMISO, &[u8::from(*puede), n0, n1, *caso as u8])
            }
            Control::Medio(None) => con(DEL_MEDIO, &[0]),
            Control::Medio(Some(m)) => {
                let mut b = con(DEL_MEDIO, &[1]);
                b.extend(m.id.to_be_bytes());
                b.push(bits(&[m.suena, m.pausa, m.anterior, m.siguiente, m.salta]));
                b.extend(m.caratula.to_be_bytes());
                b.extend(m.va.to_be_bytes());
                b.extend(m.dura.to_be_bytes());
                texto(&mut b, &m.programa, MAX_NOMBRE);
                texto(&mut b, &m.titulo, MAX_TITULO);
                texto(&mut b, &m.artista, MAX_ARTISTA);
                b
            }
            Control::Medios(fuentes) => {
                let caben = &fuentes[..fuentes.len().min(MAX_MEDIOS)];
                let mut b = con(DE_LOS_MEDIOS, &[caben.len() as u8]);
                for f in caben {
                    b.extend(f.id.to_be_bytes());
                    b.push(u8::from(f.suena));
                    texto(&mut b, &f.programa, MAX_NOMBRE);
                    texto(&mut b, &f.titulo, MAX_TITULO_LISTA);
                }
                b
            }
            Control::Volumenes { visto, pc, solo_celular, programas } => {
                let caben = &programas[..programas.len().min(MAX_PROGRAMAS)];
                let mut b = con(DE_LOS_VOLUMENES, &visto.to_be_bytes());
                b.push(bits(&[pc.is_some(), pc.is_some_and(|v| v.mudo), *solo_celular]));
                b.push(pc.map_or(0, |v| v.valor.min(100)));
                b.push(caben.len() as u8);
                for p in caben {
                    b.extend(p.id.to_be_bytes());
                    b.push(bits(&[p.volumen.mudo, p.en_celular]));
                    b.push(p.volumen.valor.min(100));
                    texto(&mut b, &p.nombre, MAX_NOMBRE);
                }
                b
            }
            Control::Mandar { n, programa, orden } => {
                let ([n0, n1], [p0, p1]) = (n.to_be_bytes(), programa.to_be_bytes());
                let mut b = con(DEL_MANDAR, &[n0, n1, p0, p1]);
                match orden {
                    Orden::Pausar => b.push(0),
                    Orden::Seguir => b.push(1),
                    Orden::Anterior => b.push(2),
                    Orden::Siguiente => b.push(3),
                    Orden::IrA(ms) => {
                        b.push(4);
                        b.extend(ms.to_be_bytes());
                    }
                }
                b
            }
            Control::Mover { n, programa, valor } => {
                let ([n0, n1], [p0, p1]) = (n.to_be_bytes(), programa.to_be_bytes());
                con(DEL_MOVER, &[n0, n1, p0, p1, *valor])
            }
            Control::Baile(bandas) => con(DEL_BAILE, bandas),
            Control::Aparato { pasos, ondas } => con(DEL_APARATO, &[*pasos, u8::from(*ondas)]),
        }
    }

    /// `None` si no es un aviso de estos o está mal formado. Los de largo fijo
    /// ignoran lo que sobre: es de un programa más nuevo.
    pub(crate) fn leer(bytes: &[u8]) -> Option<Control> {
        let [MARCA, clase, resto @ ..] = bytes else { return None };
        let mut l = Lector(resto);
        match *clase {
            DEL_MIRAR => {
                let [que, baile @ 0..=1, p0, p1] = l.tomar()? else { return None };
                let que = match que {
                    0 => Mira::Nada,
                    1 => Mira::Barra,
                    2 => Mira::Hoja,
                    _ => return None,
                };
                Some(Control::Mirar { que, baile: baile == 1, programa: u16::from_be_bytes([p0, p1]) })
            }
            DEL_PERMISO => {
                let [puede @ 0..=1, n0, n1, caso] = l.tomar()? else { return None };
                let caso = match caso {
                    0 => Caso::Espera,
                    1 => Caso::Hecho,
                    2 => Caso::SinRespuesta,
                    _ => return None,
                };
                Some(Control::Permiso { puede: puede == 1, visto: u16::from_be_bytes([n0, n1]), caso })
            }
            DEL_MEDIO => {
                let medio = match l.u8()? {
                    0 => None,
                    1 => {
                        let (id, b) = (l.u16()?, l.u8()?);
                        let mut medio = Medio {
                            id,
                            suena: si(b, 0),
                            pausa: si(b, 1),
                            anterior: si(b, 2),
                            siguiente: si(b, 3),
                            salta: si(b, 4),
                            caratula: l.u16()?,
                            va: l.u32()?,
                            dura: l.u32()?,
                            programa: l.texto(MAX_NOMBRE)?,
                            titulo: l.texto(MAX_TITULO)?,
                            artista: l.texto(MAX_ARTISTA)?,
                        };
                        // Sin saber cuánto dura no hay por dónde moverse.
                        medio.salta &= medio.dura != 0;
                        Some(medio)
                    }
                    _ => return None,
                };
                l.acabar(Control::Medio(medio))
            }
            DE_LOS_MEDIOS => {
                let fuentes = l.lista(MAX_MEDIOS, |l| {
                    let (id, suena) = (l.u16()?, l.u8().filter(|s| *s <= 1)? == 1);
                    Some(Fuente { id, suena, programa: l.texto(MAX_NOMBRE)?, titulo: l.texto(MAX_TITULO_LISTA)? })
                })?;
                l.acabar(Control::Medios(fuentes))
            }
            DE_LOS_VOLUMENES => {
                let (visto, b, valor) = (l.u16()?, l.u8()?, l.volumen()?);
                let programas = l.lista(MAX_PROGRAMAS, |l| {
                    let (id, b) = (l.u16()?, l.u8()?);
                    let volumen = Volumen { valor: l.volumen()?, mudo: si(b, 0) };
                    Some(Programa { id, volumen, en_celular: si(b, 1), nombre: l.texto(MAX_NOMBRE)? })
                })?;
                let pc = si(b, 0).then_some(Volumen { valor, mudo: si(b, 1) });
                l.acabar(Control::Volumenes { visto, pc, solo_celular: si(b, 2), programas })
            }
            DEL_MANDAR => {
                let (n, programa) = (l.u16().filter(|n| *n != 0)?, l.u16()?);
                let orden = match l.u8()? {
                    0 => Orden::Pausar,
                    1 => Orden::Seguir,
                    2 => Orden::Anterior,
                    3 => Orden::Siguiente,
                    4 => Orden::IrA(l.u32()?),
                    _ => return None,
                };
                Some(Control::Mandar { n, programa, orden })
            }
            DEL_MOVER => {
                let (n, programa) = (l.u16().filter(|n| *n != 0)?, l.u16()?);
                Some(Control::Mover { n, programa, valor: l.volumen()? })
            }
            DEL_BAILE => l.tomar().map(Control::Baile),
            DEL_APARATO => {
                let [pasos, ondas @ 0..=1] = l.tomar()? else { return None };
                Some(Control::Aparato { pasos, ondas: ondas == 1 })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado::Mensaje;

    fn medio() -> Medio {
        Medio {
            id: 40_000,
            suena: true,
            pausa: true,
            anterior: false,
            siguiente: true,
            salta: true,
            caratula: 7,
            va: 61_000,
            dura: 3_600_000,
            programa: "Spotify".into(),
            titulo: "Marea alta".into(),
            artista: "Los Faros".into(),
        }
    }

    fn programa(nombre: &str) -> Programa {
        Programa { id: 3, volumen: Volumen { valor: 100, mudo: false }, en_celular: true, nombre: nombre.into() }
    }

    fn todos() -> Vec<Control> {
        let fuente = |id, titulo: &str| Fuente { id, suena: id == 1, programa: "Chrome".into(), titulo: titulo.into() };
        let volumenes = |pc, programas| Control::Volumenes { visto: 40_000, pc, solo_celular: true, programas };
        vec![
            Control::Mirar { que: Mira::Hoja, baile: true, programa: 40_000 },
            Control::Mirar { que: Mira::Nada, baile: false, programa: 0 },
            Control::Permiso { puede: true, visto: 40_000, caso: Caso::SinRespuesta },
            Control::Permiso { puede: false, visto: 0, caso: Caso::Espera },
            Control::Medio(None),
            Control::Medio(Some(medio())),
            Control::Medio(Some(Medio { id: 1, anterior: true, ..Medio::default() })),
            Control::Medios(vec![fuente(1, "Cómo podar un limonero"), fuente(2, "")]),
            Control::Medios(Vec::new()),
            volumenes(Some(Volumen { valor: 35, mudo: true }), vec![programa("Google Chrome"), programa("")]),
            volumenes(None, Vec::new()),
            Control::Mandar { n: 40_000, programa: 2, orden: Orden::Pausar },
            Control::Mandar { n: 1, programa: 0, orden: Orden::Siguiente },
            Control::Mandar { n: 2, programa: 40_000, orden: Orden::IrA(3_599_999) },
            Control::Mover { n: 40_000, programa: 0, valor: 100 },
            Control::Baile([0, 255, 3, 4, 5, 6]),
            Control::Aparato { pasos: 150, ondas: true },
            Control::Aparato { pasos: 0, ondas: false },
        ]
    }

    #[test]
    fn va_y_vuelve_como_un_aviso_mas() {
        for c in todos() {
            assert_eq!(Mensaje::leer(&c.codificar()), Some(Mensaje::Control(c.clone())));
            assert_eq!(Mensaje::Control(c.clone()).codificar(), c.codificar());
        }
    }

    #[test]
    fn sin_duracion_no_se_salta() {
        let bytes = Control::Medio(Some(Medio { dura: 0, ..medio() })).codificar();
        let Some(Mensaje::Control(Control::Medio(Some(m)))) = Mensaje::leer(&bytes) else { panic!("no se leyó") };
        assert!(!m.salta);
    }

    #[test]
    fn a_medias_no_es_un_aviso() {
        for c in todos() {
            let bytes = c.codificar();
            for corto in 0..bytes.len() {
                assert_eq!(Mensaje::leer(&bytes[..corto]), None, "{c:?} hasta {corto}");
            }
        }
    }

    /// Los de largo fijo admiten algo más al final; los otros, ni un byte.
    #[test]
    fn lo_que_sobra() {
        for c in todos() {
            let fijo = !matches!(c, Control::Medio(_) | Control::Medios(_) | Control::Volumenes { .. });
            let mas = [c.codificar(), vec![0]].concat();
            assert_eq!(Mensaje::leer(&mas), fijo.then_some(Mensaje::Control(c)));
        }
    }

    #[test]
    fn lo_imposible_no_es_un_aviso() {
        for malo in [
            &[2, 13, 3, 0, 0, 0][..], // mira algo que no existe
            &[2, 13, 1, 2, 0, 0],     // baile
            &[2, 14, 2, 0, 0, 0],     // permiso
            &[2, 14, 1, 0, 0, 3],     // caso
            &[2, 15, 2],              // hay
            &[2, 16, 7],              // más de los que caben
            &[2, 16, 1, 0, 1, 2, 0, 0], // suena
            &[2, 17, 0, 0, 1, 101, 0], // volumen de la PC
            &[2, 17, 0, 0, 1, 5, 9],  // más de los que caben
            &[2, 17, 0, 0, 1, 5, 1, 0, 1, 0, 101, 0], // volumen de un programa
            &[2, 18, 0, 0, 0, 1, 0],  // orden sin número
            &[2, 18, 0, 1, 0, 1, 5, 0, 0, 0, 0], // una sexta orden
            &[2, 18, 0, 1, 0, 1, 4, 0, 0, 1], // ir a medias
            &[2, 19, 0, 0, 0, 1, 50], // mover sin número
            &[2, 19, 0, 1, 0, 1, 101], // de más
            &[2, 21, 0, 0, 0, 0, 0, 0], // el que sigue
            &[2, 24, 15, 2],          // ondas
        ] {
            assert_eq!(Mensaje::leer(malo), None, "{malo:?}");
        }
    }

    /// Un texto más largo de lo permitido, o que no es texto, tira el aviso.
    #[test]
    fn los_textos_tienen_tope() {
        let con = |nombre: &[u8]| {
            let largo = nombre.len() as u8;
            [&[2, 16, 1, 0, 1, 1, largo][..], nombre, &[0]].concat()
        };
        assert!(Mensaje::leer(&con(&[b'a'; MAX_NOMBRE])).is_some());
        assert_eq!(Mensaje::leer(&con(&[b'a'; MAX_NOMBRE + 1])), None);
        assert_eq!(Mensaje::leer(&con(&[0xff])), None);
    }

    #[test]
    fn los_textos_se_recortan_y_se_limpian_al_salir() {
        let largo = Medio { titulo: format!("a\n{}", "ñ".repeat(100)), artista: "ü".repeat(90), ..medio() };
        let Some(Mensaje::Control(Control::Medio(Some(m)))) = Mensaje::leer(&Control::Medio(Some(largo)).codificar())
        else {
            panic!("no se leyó");
        };
        assert_eq!(m.titulo, format!("a{}", "ñ".repeat(59)));
        assert_eq!(m.artista, "ü".repeat(40));
    }

    /// Con todo lleno cabe en el datagrama más pequeño que da la conexión.
    #[test]
    fn el_mas_largo_cabe_en_un_datagrama() {
        let t = |n: usize| "a".repeat(2 * n);
        let lleno = Medio { programa: t(MAX_NOMBRE), titulo: t(MAX_TITULO), artista: t(MAX_ARTISTA), ..medio() };
        let fuente = Fuente { id: 1, suena: true, programa: t(MAX_NOMBRE), titulo: t(MAX_TITULO) };
        let volumenes = Control::Volumenes {
            visto: 1,
            pc: None,
            solo_celular: false,
            programas: vec![programa(&t(MAX_NOMBRE)); 2 * MAX_PROGRAMAS],
        };
        for c in [Control::Medio(Some(lleno)), Control::Medios(vec![fuente; 2 * MAX_MEDIOS]), volumenes] {
            let bytes = c.codificar();
            assert!(bytes.len() <= 1100, "{}", bytes.len());
            assert!(Mensaje::leer(&bytes).is_some());
        }
    }
}
