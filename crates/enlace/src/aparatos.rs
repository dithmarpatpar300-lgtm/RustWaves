//! Lo que cada equipo cuenta de sí mismo: su batería y las de sus aparatos y,
//! la PC, cómo se llama y desde cuándo está encendida.
//!
//! Viaja como los demás avisos de [`crate::estado`]. Vive en memoria: no va a
//! registros ni a archivos, salvo el nombre de la PC emparejada.

use std::net::Ipv4Addr;

use crate::estado::{MARCA, MAX_NOMBRE, limpiar};
use crate::red::es_local;

pub(crate) const DE_LAS_BATERIAS: u8 = 22;
pub(crate) const DE_ESTA_PC: u8 = 23;

/// Baterías que caben en un aviso, con la propia.
pub const MAX_BATERIAS: usize = 5;
/// Minutos hasta llenarse, como mucho: un día.
pub const MAX_FALTA: u16 = 1440;
/// En el sitio de una carga.
const NO_SE_SABE: u8 = 255;
// El estado de una batería, en bits; los demás se ignoran.
const CARGANDO: u8 = 1;
const ESTIMADO: u8 = 2;
const ESTUCHE_CARGANDO: u8 = 4;
/// Bytes del nombre de la PC en la red: lo que admite una etiqueta de DNS.
pub const MAX_NOMBRE_PC: usize = 63;
/// Direcciones de la PC que caben en un aviso.
pub const MAX_DIRECCIONES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aparato {
    /// El propio celular o la propia laptop.
    Equipo = 0,
    Audifonos = 1,
    Mouse = 2,
    Teclado = 3,
    /// Un mando de juegos.
    Mando = 4,
    Lapiz = 5,
    Reloj = 6,
    /// Uno que aquí no se conoce.
    Otro = 255,
}

impl Aparato {
    pub fn de(clase: u8) -> Aparato {
        match clase {
            0 => Aparato::Equipo,
            1 => Aparato::Audifonos,
            2 => Aparato::Mouse,
            3 => Aparato::Teclado,
            4 => Aparato::Mando,
            5 => Aparato::Lapiz,
            6 => Aparato::Reloj,
            _ => Aparato::Otro,
        }
    }
}

/// Lo que falta para llenarse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Falta {
    /// De 1 a [`MAX_FALTA`].
    pub minutos: u16,
    /// Lo calculamos nosotros: no lo dijo el aparato.
    pub estimado: bool,
}

/// El estuche de unos audífonos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estuche {
    /// De 0 a 100.
    pub carga: u8,
    pub cargando: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bateria {
    pub aparato: Aparato,
    /// De 0 a 100; `None` si no se sabe, que en el propio equipo no pasa.
    pub carga: Option<u8>,
    pub cargando: bool,
    /// Solo mientras carga.
    pub falta: Option<Falta>,
    pub estuche: Option<Estuche>,
    /// Hace cuántos minutos lo dijo el aparato; 0, ahora.
    pub hace: u16,
    /// Vacío en la del propio equipo.
    pub nombre: String,
}

impl Bateria {
    /// La del propio equipo.
    pub fn propia(carga: u8, cargando: bool) -> Bateria {
        let nombre = String::new();
        Bateria { aparato: Aparato::Equipo, carga: Some(carga), cargando, falta: None, estuche: None, hace: 0, nombre }
    }
}

/// Escribe solo lo que [`leer_baterias`] acepta: lo que sobra se queda fuera, y
/// un número imposible es que no se sabe.
pub(crate) fn codificar_baterias(baterias: &[Bateria]) -> Vec<u8> {
    let sabida = |carga: Option<u8>| carga.filter(|c| *c <= 100);
    let mut propia = false;
    let caben = baterias.iter().filter(|b| {
        b.aparato != Aparato::Equipo || sabida(b.carga).is_some() && !std::mem::replace(&mut propia, true)
    });
    let mut bytes = vec![MARCA, DE_LAS_BATERIAS, 0];
    for b in caben.take(MAX_BATERIAS) {
        let ajena = b.aparato != Aparato::Equipo;
        let nombre = if ajena { limpiar(&b.nombre, MAX_NOMBRE) } else { String::new() };
        let falta = b.falta.filter(|f| b.cargando && (1..=MAX_FALTA).contains(&f.minutos));
        let estuche = b.estuche.filter(|e| ajena && e.carga <= 100);
        let estado = [
            (CARGANDO, b.cargando),
            (ESTIMADO, falta.is_some_and(|f| f.estimado)),
            (ESTUCHE_CARGANDO, estuche.is_some_and(|e| e.cargando)),
        ];
        let estado = estado.iter().filter(|(_, si)| *si).fold(0, |suma, (bit, _)| suma | bit);
        bytes[2] += 1;
        bytes.extend([b.aparato as u8, sabida(b.carga).unwrap_or(NO_SE_SABE), estado]);
        bytes.extend(falta.map_or(0, |f| f.minutos).to_be_bytes());
        bytes.push(estuche.map_or(NO_SE_SABE, |e| e.carga));
        bytes.extend(if ajena { b.hace } else { 0 }.to_be_bytes());
        bytes.push(nombre.len() as u8);
        bytes.extend(nombre.as_bytes());
    }
    bytes
}

/// Una carga de 0 a 100, o ninguna si no se sabe.
fn leer_carga(byte: u8) -> Option<Option<u8>> {
    match byte {
        0..=100 => Some(Some(byte)),
        NO_SE_SABE => Some(None),
        _ => None,
    }
}

/// Las baterías de un aviso, sin que sobre ni falte un byte.
pub(crate) fn leer_baterias(bytes: &[u8]) -> Option<Vec<Bateria>> {
    let (&cuantas, mut resto) = bytes.split_first()?;
    if usize::from(cuantas) > MAX_BATERIAS {
        return None;
    }
    let mut baterias: Vec<Bateria> = Vec::new();
    for _ in 0..cuantas {
        let &[clase, carga, estado, f0, f1, estuche, h0, h1, largo, ref mas @ ..] = resto else {
            return None;
        };
        let aparato = Aparato::de(clase);
        let (nombre, sigue) = mas.split_at_checked(usize::from(largo))?;
        let (carga, estuche) = (leer_carga(carga)?, leer_carga(estuche)?);
        let (minutos, hace) = (u16::from_be_bytes([f0, f1]), u16::from_be_bytes([h0, h1]));
        let cargando = estado & CARGANDO != 0;
        let de_mas = aparato == Aparato::Equipo
            && (carga.is_none()
                || estuche.is_some()
                || hace != 0
                || !nombre.is_empty()
                || baterias.iter().any(|b| b.aparato == Aparato::Equipo));
        if nombre.len() > MAX_NOMBRE || minutos > MAX_FALTA || minutos > 0 && !cargando || de_mas {
            return None;
        }
        baterias.push(Bateria {
            aparato,
            carga,
            cargando,
            falta: (minutos > 0).then_some(Falta { minutos, estimado: estado & ESTIMADO != 0 }),
            estuche: estuche.map(|carga| Estuche { carga, cargando: estado & ESTUCHE_CARGANDO != 0 }),
            hace,
            nombre: limpiar(std::str::from_utf8(nombre).ok()?, MAX_NOMBRE),
        });
        resto = sigue;
    }
    resto.is_empty().then_some(baterias)
}

/// La última vez que la PC se suspendió, en segundos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suspension {
    pub duro: u32,
    /// Cuánto hace que despertó.
    pub hace: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeEstaPc {
    /// Segundos desde que encendió.
    pub encendida: u32,
    /// `None` si no se suspendió desde que se abrió el programa.
    pub suspension: Option<Suspension>,
    /// El que contesta en la red; vacío si no se puede preguntar por él.
    pub nombre: String,
    /// Las que tiene en la red local.
    pub direcciones: Vec<Ipv4Addr>,
}

/// Si se puede preguntar por ese nombre en la red sin que haga falta traducirlo.
fn es_nombre(nombre: &[u8]) -> bool {
    nombre.len() <= MAX_NOMBRE_PC && nombre.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

/// Una dirección a la que otro equipo de la red puede ir.
fn se_alcanza(ip: Ipv4Addr) -> bool {
    es_local(ip.into()) && !ip.is_loopback()
}

impl DeEstaPc {
    pub(crate) fn codificar(&self) -> Vec<u8> {
        let nombre = if es_nombre(self.nombre.as_bytes()) { self.nombre.as_bytes() } else { &[] };
        let (duro, hace) = self.suspension.map_or((0, u32::MAX), |s| (s.duro, s.hace));
        let mut bytes = vec![MARCA, DE_ESTA_PC];
        bytes.extend([self.encendida, duro, hace].iter().flat_map(|n| n.to_be_bytes()));
        bytes.push(nombre.len() as u8);
        bytes.extend(nombre);
        let caben = self.direcciones.iter().filter(|ip| se_alcanza(**ip)).take(MAX_DIRECCIONES);
        let direcciones: Vec<u8> = caben.flat_map(Ipv4Addr::octets).collect();
        bytes.push((direcciones.len() / 4) as u8);
        bytes.extend(direcciones);
        bytes
    }

    /// Ignora lo que sobre al final: es de un programa más nuevo.
    pub(crate) fn leer(bytes: &[u8]) -> Option<DeEstaPc> {
        let (numeros, resto) = bytes.split_at_checked(12)?;
        let n = |i: usize| Some(u32::from_be_bytes(numeros.get(i..i + 4)?.try_into().ok()?));
        let (encendida, duro, hace) = (n(0)?, n(4)?, n(8)?);
        let (&largo, resto) = resto.split_first()?;
        let (nombre, resto) = resto.split_at_checked(usize::from(largo))?;
        let (&cuantas, resto) = resto.split_first()?;
        let direcciones = resto.get(..usize::from(cuantas) * 4)?;
        if !es_nombre(nombre) || usize::from(cuantas) > MAX_DIRECCIONES {
            return None;
        }
        let direcciones: Vec<Ipv4Addr> = direcciones.as_chunks::<4>().0.iter().map(|ip| (*ip).into()).collect();
        direcciones.iter().all(|ip| se_alcanza(*ip)).then(|| DeEstaPc {
            encendida,
            suspension: (hace != u32::MAX).then_some(Suspension { duro, hace }),
            nombre: String::from_utf8_lossy(nombre).into_owned(),
            direcciones,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado::Mensaje;

    fn bateria(aparato: Aparato, nombre: &str) -> Bateria {
        Bateria { aparato, nombre: nombre.into(), ..Bateria::propia(50, false) }
    }

    /// Lo que se lee de lo que se escribe.
    fn vuelta(baterias: Vec<Bateria>) -> Vec<Bateria> {
        match Mensaje::leer(&Mensaje::Baterias(baterias).codificar()) {
            Some(Mensaje::Baterias(leidas)) => leidas,
            otro => panic!("{otro:?}"),
        }
    }

    fn pc() -> DeEstaPc {
        let direcciones = vec![[192, 168, 0, 240].into(), [10, 0, 0, 7].into()];
        DeEstaPc { encendida: 5, suspension: None, nombre: "PC-1".into(), direcciones }
    }

    #[test]
    fn todas_las_clases_van_y_vuelven() {
        use Aparato::*;
        for aparato in [Equipo, Audifonos, Mouse, Teclado, Mando, Lapiz, Reloj, Otro] {
            let una = vec![bateria(aparato, if aparato == Equipo { "" } else { "ñ" })];
            assert_eq!(vuelta(una.clone()), una);
        }
        // Una clase de un programa más nuevo se enseña sin decir qué es, y los
        // bits de estado que aquí no se conocen no molestan.
        let nueva = [2, 22, 1, 7, 50, 0b1111_1000, 0, 0, 255, 0, 0, 1, b'a'];
        assert_eq!(Mensaje::leer(&nueva), Some(Mensaje::Baterias(vec![bateria(Otro, "a")])));
    }

    #[test]
    fn unas_baterias_mal_formadas_no_son_un_aviso() {
        // Un mouse a 50 y sin nombre, y lo mismo del propio equipo.
        let mouse = [2, 50, 0, 0, 0, 255, 0, 0, 0];
        let propia = [0, 50, 0, 0, 0, 255, 0, 0, 0];
        let aviso = |cuantas: u8, trozos: &[&[u8]]| [&[2, 22, cuantas][..], &trozos.concat()].concat();
        let con = |base: [u8; 9], cambios: &[(usize, u8)]| {
            let mut una = base;
            cambios.iter().for_each(|&(en, valor)| una[en] = valor);
            aviso(1, &[&una])
        };
        for bueno in [
            con(mouse, &[]),
            con(propia, &[]),
            con(mouse, &[(1, 255)]),
            con(mouse, &[(2, 1), (3, 5), (4, 160)]),
            con(propia, &[(2, 3), (4, 1)]),
            con(mouse, &[(5, 100), (6, 255), (7, 255)]),
        ] {
            assert!(Mensaje::leer(&bueno).is_some(), "{bueno:?}");
            for corto in 0..bueno.len() {
                assert_eq!(Mensaje::leer(&bueno[..corto]), None, "{bueno:?} hasta {corto}");
            }
        }
        for malo in [
            aviso(0, &[&[9]]),
            aviso(1, &[&mouse, &[9]]),
            aviso(6, &[&mouse.repeat(6)]),
            // La carga, la del estuche, y el tiempo: más de un día o sin cargar.
            con(mouse, &[(1, 101)]),
            con(mouse, &[(1, 254)]),
            con(mouse, &[(5, 101)]),
            con(mouse, &[(2, 1), (3, 5), (4, 161)]),
            con(mouse, &[(4, 1)]),
            // El nombre: más corto de lo que dice, sin sentido o de más.
            [&con(mouse, &[(8, 2)])[..], b"a"].concat(),
            [&con(mouse, &[(8, 1)])[..], &[0xff]].concat(),
            [&con(mouse, &[(8, 41)])[..], &[b'a'; 41]].concat(),
            // El propio equipo: sin carga, con estuche, de hace rato, con nombre o dos veces.
            con(propia, &[(1, 255)]),
            con(propia, &[(5, 80)]),
            con(propia, &[(7, 1)]),
            [&con(propia, &[(8, 1)])[..], b"a"].concat(),
            aviso(2, &[&propia, &propia]),
        ] {
            assert_eq!(Mensaje::leer(&malo), None, "{malo:?}");
        }
    }

    /// Lo que solo tiene sentido con otra cosa no se escribe sin ella.
    #[test]
    fn de_una_bateria_se_escribe_solo_lo_que_se_sabe() {
        let falta = |minutos| Some(Falta { minutos, estimado: true });
        let estuche = |carga| Some(Estuche { carga, cargando: true });
        let reloj = bateria(Aparato::Reloj, "Fit3");
        let entera = Bateria { cargando: true, falta: falta(1440), estuche: estuche(100), hace: 180, ..reloj.clone() };
        assert_eq!(vuelta(vec![entera.clone()]), [entera]);
        let sin_cargar = Bateria { falta: falta(15), ..reloj.clone() };
        assert_eq!(vuelta(vec![sin_cargar]), vec![reloj.clone()]);
        for minutos in [0, 1441] {
            let cargando = Bateria { cargando: true, ..reloj.clone() };
            assert_eq!(vuelta(vec![Bateria { falta: falta(minutos), ..cargando.clone() }]), [cargando], "{minutos}");
        }
        let imposible = Bateria { carga: Some(101), estuche: estuche(101), ..reloj.clone() };
        assert_eq!(vuelta(vec![imposible]), [Bateria { carga: None, ..reloj }]);

        // La propia: sin carga no va, ni le quita el sitio a la que sí la trae.
        let sin_carga = Bateria { carga: None, ..Bateria::propia(0, false) };
        let de_mas = Bateria { estuche: estuche(50), hace: 9, ..Bateria::propia(50, false) };
        assert_eq!(vuelta(vec![sin_carga, de_mas]), [Bateria::propia(50, false)]);
    }

    /// Lo que se escribe siempre se puede leer, venga como venga.
    #[test]
    fn se_escribe_solo_lo_que_se_puede_leer() {
        let mut muchas = vec![bateria(Aparato::Equipo, "mío"), bateria(Aparato::Equipo, "")];
        muchas.extend(std::iter::repeat_n(bateria(Aparato::Mouse, &"a\n".repeat(60)), 9));
        let leidas = vuelta(muchas);
        assert_eq!(leidas.len(), MAX_BATERIAS);
        assert_eq!(leidas[0], bateria(Aparato::Equipo, ""));
        assert_eq!(leidas[1].nombre, "a".repeat(MAX_NOMBRE));

        let rara = DeEstaPc {
            nombre: "mi_pc".into(),
            direcciones: [
                [127, 0, 0, 1],
                [8, 8, 8, 8],
                [10, 0, 0, 1],
                [10, 0, 0, 2],
                [10, 0, 0, 3],
                [10, 0, 0, 4],
                [10, 0, 0, 5],
            ]
            .map(Ipv4Addr::from)
            .to_vec(),
            ..pc()
        };
        let Some(Mensaje::DeEstaPc(leida)) = Mensaje::leer(&Mensaje::DeEstaPc(rara).codificar()) else {
            panic!("no se leyó");
        };
        assert_eq!(leida.nombre, "");
        assert_eq!(leida.direcciones, [1, 2, 3, 4].map(|n| Ipv4Addr::new(10, 0, 0, n)));
        let larga = DeEstaPc { nombre: "a".repeat(MAX_NOMBRE_PC + 1), ..pc() };
        assert_eq!(DeEstaPc::leer(&larga.codificar()[2..]).unwrap().nombre, "");
        let justa = DeEstaPc { nombre: "a".repeat(MAX_NOMBRE_PC), ..pc() };
        assert_eq!(DeEstaPc::leer(&justa.codificar()[2..]), Some(justa));
    }

    #[test]
    fn lo_que_la_pc_cuenta_mal_formado_no_es_un_aviso() {
        let bueno = Mensaje::DeEstaPc(pc()).codificar();
        for corto in 0..bueno.len() {
            assert_eq!(Mensaje::leer(&bueno[..corto]), None, "{corto}");
        }
        // (posición, valor): un nombre que no se puede preguntar, de más
        // direcciones, y una de internet o de la propia máquina.
        for (en, valor) in [(15, b'.'), (15, 0xff), (15, b' '), (19, 5), (20, 8), (20, 127)] {
            let mut malo = [&bueno[..], &[0; 40]].concat();
            malo[en] = valor;
            assert_eq!(Mensaje::leer(&malo), None, "[{en}] = {valor}");
        }
        assert_eq!(Mensaje::leer(&[&bueno[..], &[9, 9]].concat()), Some(Mensaje::DeEstaPc(pc())));
    }
}
