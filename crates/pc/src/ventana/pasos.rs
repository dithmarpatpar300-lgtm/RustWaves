//! Los pasos de «Cómo configurarlo»: qué se sabe de cada uno, por dónde pasa el
//! sonido y cuál toca. Aquí no se dibuja nada.

use enlace::estado::{Mic, Modo};

use super::guia::Estado;
use super::piezas::Icono;
use super::textos::Textos;
use super::{lado, llegada, parlante};
use crate::motor::{Conexion, Vista};
use crate::plataforma;

/// Lo que se quiere hacer con RustWaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tema {
    Microfono,
    Parlante { del_celular: bool },
    Dos,
}

impl Tema {
    /// Sin elegir, el de lo que está encendido.
    pub(super) fn de(v: &Vista) -> Tema {
        match (v.parlante, v.mic == Mic::Encendido) {
            (true, true) => Tema::Dos,
            (true, false) => Tema::Parlante { del_celular: false },
            _ => Tema::Microfono,
        }
    }
}

/// Cada paso, para no perder el que se mira cuando otro cambia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cual {
    Celular,
    Voz,
    Cable,
    App,
    Sonido,
    Volumen,
    Dos,
}

/// Lo que se puede hacer desde un paso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mando {
    NoConecta,
    SitioCable,
    Nivel,
    /// Lo que hay que elegir en la otra aplicación, con el rótulo de su casilla.
    EnTuApp(&'static str),
    Copiar,
    Oir,
    Entendido,
}

pub(super) struct Paso {
    pub(super) cual: Cual,
    /// El eslabón del que habla.
    pub(super) nodo: usize,
    pub(super) estado: Estado,
    pub(super) corto: &'static str,
    pub(super) como: String,
    pub(super) titulo: &'static str,
    pub(super) detalle: String,
    pub(super) mandos: Vec<Mando>,
}

pub(super) struct Nodo {
    pub(super) icono: Icono,
    pub(super) nombre: &'static str,
    pub(super) detalle: String,
    pub(super) estado: Estado,
}

/// Un sonido que recorre la cadena, del eslabón `de` al `a`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hilo {
    pub(super) voz: bool,
    pub(super) de: usize,
    pub(super) a: usize,
    /// Está pasando; si no, se ve el camino.
    pub(super) puede: bool,
    /// Se va perdiendo antes de llegar: falta el cable.
    pub(super) se_pierde: bool,
    /// Cuánto se aparta para no pisar al otro.
    pub(super) carril: f32,
}

pub(super) struct Cadena {
    pub(super) titulo: &'static str,
    pub(super) nodos: Vec<Nodo>,
    pub(super) hilos: Vec<Hilo>,
    /// Los tramos por los que hoy no se puede pasar.
    pub(super) rotos: Vec<bool>,
    /// El tramo que va por la wifi.
    pub(super) wifi: usize,
    pub(super) pasos: Vec<Paso>,
}

const fn si(hecho: bool) -> Estado {
    if hecho { Estado::Hecho } else { Estado::Pendiente }
}

/// Todo lo que se sabe de un tema.
pub(super) fn cadena(tema: Tema, v: &Vista, modo: Modo, t: &Textos) -> Cadena {
    let (g, p) = (t.guia, t.guia.pasos);
    let conectado = v.conexion == Conexion::Conectado;
    // Probando, la voz va a los altavoces: el cable no falta.
    let hay_cable = v.cable || (conectado && modo == Modo::Prueba);
    let habla = conectado && v.mic == Mic::Encendido;
    let suena = parlante::suena(v);
    let cable = if hay_cable { Estado::Hecho } else { Estado::Falta };
    let quien = if conectado { lado::nombre(v, t) } else { t.sin_conexion };

    let nodo = |icono, nombre, detalle: &str, estado| Nodo { icono, nombre, detalle: detalle.into(), estado };
    let n_celular = || nodo(Icono::Celular, g.tu_celular, quien, si(conectado));
    let n_pc = |detalle, estado| nodo(Icono::Pantalla, p.tu_pc, detalle, estado);
    let n_app = || nodo(Icono::Mensaje, p.tu_app, p.apps, Estado::Pendiente);
    let n_oidos = |detalle| nodo(Icono::Audifonos, p.oidos, detalle, Estado::Pendiente);

    let celular = |nodo, sin_vb: bool| {
        let (titulo, dice) = if conectado { p.conectado } else { p.sin_conectar };
        let detalle = match (conectado, sin_vb) {
            (true, true) => format!("{quien}. {dice} {}", p.sin_vb),
            (true, false) => format!("{quien}. {dice}"),
            (false, _) => dice.to_string(),
        };
        let mandos = if conectado { Vec::new() } else { vec![Mando::NoConecta] };
        let (como, estado) = (quien.to_string(), si(conectado));
        Paso { cual: Cual::Celular, nodo, estado, corto: g.tu_celular, como, titulo, detalle, mandos }
    };
    type Par = (&'static str, &'static str);
    let paso = |cual, nodo, estado, (corto, como): Par, (titulo, detalle): Par, mandos| Paso {
        cual,
        nodo,
        estado,
        corto,
        como: como.to_string(),
        titulo,
        detalle: detalle.to_string(),
        mandos,
    };
    let el_cable = |nodo| {
        // Solo VB-CABLE tiene un sitio de donde bajarlo.
        let mandos = if !hay_cable && cfg!(windows) { vec![Mando::SitioCable] } else { Vec::new() };
        let (como, que) = if hay_cable { (p.instalado, p.cable_puesto) } else { (p.falta, p.cable_falta) };
        paso(Cual::Cable, nodo, cable, (g.nodo_cable, como), que, mandos)
    };
    let la_app = |nodo, rotulo, que| {
        let copiar = plataforma::COPIA.then_some(Mando::Copiar);
        let mandos = [Some(Mando::EnTuApp(rotulo)), copiar, Some(Mando::Entendido)].into_iter().flatten().collect();
        paso(Cual::App, nodo, Estado::Pendiente, (p.tu_app, p.elige), que, mandos)
    };
    let oir = |puede: bool| if puede { vec![Mando::Oir] } else { Vec::new() };
    let hilo = |voz, de, a, puede| Hilo { voz, de, a, puede, se_pierde: false, carril: 0.0 };

    match tema {
        Tema::Microfono => {
            let tu_voz = if habla {
                ((p.tu_voz, p.llega), p.voz_llega)
            } else {
                ((p.tu_voz, p.no_llega), (p.di_algo, t.solo_celular))
            };
            Cadena {
                titulo: p.titulos[0],
                nodos: vec![
                    n_celular(),
                    n_pc(p.abierta, Estado::Hecho),
                    nodo(Icono::Enchufe, g.nodo_cable, if hay_cable { p.instalado } else { p.falta }, cable),
                    n_app(),
                ],
                hilos: vec![Hilo { se_pierde: !hay_cable, ..hilo(true, 0, if hay_cable { 3 } else { 1 }, true) }],
                rotos: vec![!conectado, !hay_cable, !hay_cable],
                wifi: 0,
                pasos: vec![
                    celular(0, false),
                    paso(Cual::Voz, 1, si(habla), tu_voz.0, tu_voz.1, vec![Mando::Nivel]),
                    el_cable(2),
                    la_app(3, g.microfono_de_app, p.en_tu_app),
                ],
            }
        }
        Tema::Parlante { del_celular: false } => {
            let (como, que) = if suena { (p.suena, p.encendido) } else { (p.no_suena, p.apagado) };
            Cadena {
                titulo: p.titulos[1],
                nodos: vec![n_pc(p.suena_aqui, Estado::Hecho), n_celular(), n_oidos(p.altavoz_o_audifonos)],
                hilos: vec![hilo(false, 0, 2, suena)],
                rotos: vec![!conectado, !conectado],
                wifi: 0,
                pasos: vec![
                    celular(1, true),
                    paso(Cual::Sonido, 0, si(suena), (p.el_sonido, como), que, oir(conectado && !v.parlante)),
                    paso(
                        Cual::Volumen,
                        2,
                        Estado::Pendiente,
                        (p.el_volumen, p.con_teclas),
                        p.sube,
                        vec![Mando::Entendido],
                    ),
                ],
            }
        }
        Tema::Parlante { del_celular: true } => {
            let llega = llegada::suena(v);
            let (como, que) = if llega { (p.llega, p.cel_llega) } else { (p.se_envia, p.cel_espera) };
            Cadena {
                titulo: p.titulos[2],
                nodos: vec![
                    n_celular(),
                    n_pc(p.abierta, Estado::Hecho),
                    nodo(Icono::Altavoz, p.altavoces, p.los_de_tu_pc, Estado::Pendiente),
                ],
                hilos: vec![hilo(false, 0, 2, llega)],
                rotos: vec![!conectado, false],
                wifi: 0,
                pasos: vec![
                    celular(0, false),
                    paso(Cual::Sonido, 0, si(llega), (p.el_sonido, como), que, Vec::new()),
                    paso(
                        Cual::Volumen,
                        2,
                        Estado::Pendiente,
                        (p.el_volumen, p.con_teclas),
                        p.sube_o_baja,
                        vec![Mando::Entendido],
                    ),
                ],
            }
        }
        Tema::Dos => {
            let como = match (habla, suena) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            };
            let que = if como == 0 { p.dos_van } else { p.dos_faltan };
            let voz = hilo(true, 1, if hay_cable { 3 } else { 2 }, true);
            Cadena {
                titulo: p.titulos[3],
                nodos: vec![
                    n_oidos(p.con_audifonos),
                    n_celular(),
                    n_pc(if hay_cable { p.con_cable } else { p.sin_cable }, cable),
                    n_app(),
                ],
                hilos: vec![
                    Hilo { se_pierde: !hay_cable, carril: -9.0, ..voz },
                    Hilo { carril: 9.0, ..hilo(false, 3, 0, suena) },
                ],
                rotos: vec![!conectado, !conectado, !hay_cable],
                wifi: 1,
                pasos: vec![
                    celular(1, false),
                    el_cable(2),
                    paso(
                        Cual::Dos,
                        0,
                        si(como == 0),
                        (p.audifonos, p.como_van[como]),
                        que,
                        oir(conectado && !v.parlante),
                    ),
                    la_app(3, g.entrada, (p.en_tu_app.0, p.en_tu_app_dos)),
                ],
            }
        }
    }
}

/// El paso que toca: lo que falta, lo primero sin hacer o el último.
pub(super) fn toca(pasos: &[Paso]) -> usize {
    let busca = |f: fn(&Paso) -> bool| pasos.iter().position(f);
    busca(|p| p.estado == Estado::Falta)
        .or_else(|| busca(|p| p.estado != Estado::Hecho))
        .unwrap_or(pasos.len().saturating_sub(1))
}

/// El que viene después de `n`: lo que falta, o lo siguiente sin hacer.
pub(super) fn luego(pasos: &[Paso], n: usize) -> Option<usize> {
    let otros = || (n + 1..pasos.len()).chain(0..n);
    otros()
        .find(|&i| pasos[i].estado == Estado::Falta)
        .or_else(|| otros().find(|&i| pasos[i].estado != Estado::Hecho))
}

/// Qué se está mirando en la guía.
#[derive(Debug, Default)]
pub(super) struct Mirando {
    /// Lo elegido arriba; sin elegir, manda lo que esté encendido.
    pub(super) tema: Option<Tema>,
    /// El paso que se tocó: se queda hasta que se cumple.
    fijo: Option<Cual>,
    visto: Option<(Tema, Cual, Estado)>,
    /// El que se acaba de cumplir, y cuándo.
    cumplido: Option<(Cual, f64)>,
}

/// Lo que se ve que un paso quedó hecho antes de pasar al siguiente.
const CELEBRA: f64 = 0.9;

impl Mirando {
    pub(super) fn elegir_tema(&mut self, tema: Tema) {
        *self = Mirando { tema: Some(tema), ..Mirando::default() };
    }

    pub(super) fn elegir_paso(&mut self, cual: Cual) {
        (self.fijo, self.cumplido) = (Some(cual), None);
    }

    /// El paso que se ve a los `ahora` segundos.
    pub(super) fn paso(&mut self, tema: Tema, pasos: &[Paso], ahora: f64) -> usize {
        let lugar = |cual| pasos.iter().position(|p| p.cual == cual);
        if let Some((era, cual, antes)) = self.visto
            && era == tema
            && antes != Estado::Hecho
            && let Some(n) = lugar(cual)
            && pasos[n].estado == Estado::Hecho
        {
            (self.fijo, self.cumplido) = (None, Some((cual, ahora)));
        }
        self.cumplido = self.cumplido.filter(|(_, cuando)| ahora - cuando < CELEBRA);
        let n = self.cumplido.map(|c| c.0).or(self.fijo).and_then(lugar).unwrap_or_else(|| toca(pasos));
        self.visto = Some((tema, pasos[n].cual, pasos[n].estado));
        n
    }

    /// Si falta pasar solo al siguiente.
    pub(super) fn espera(&self) -> bool {
        self.cumplido.is_some()
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::textos::Idioma;
    use super::*;

    fn vista(cable: bool) -> Vista {
        Vista { conexion: Conexion::Conectado, mic: Mic::Encendido, cable, ..Vista::default() }
    }

    fn es() -> &'static Textos {
        Idioma::Es.textos()
    }

    #[test]
    fn primero_lo_que_falta_y_luego_lo_que_queda() {
        let c = cadena(Tema::Microfono, &vista(false), Modo::Vivo, es());
        let n = toca(&c.pasos);
        assert_eq!(c.pasos[n].cual, Cual::Cable);
        assert_eq!(c.pasos[luego(&c.pasos, n).unwrap()].cual, Cual::App);
        // Con todo puesto queda lo que hace la persona, y nada después.
        let c = cadena(Tema::Microfono, &vista(true), Modo::Vivo, es());
        let n = toca(&c.pasos);
        assert_eq!(c.pasos[n].cual, Cual::App);
        assert_eq!(luego(&c.pasos, n), None);
    }

    #[test]
    fn probando_no_se_dice_que_falta_el_cable() {
        let falta = |modo| cadena(Tema::Microfono, &vista(false), modo, es()).pasos.iter().any(|p| p.estado == Estado::Falta);
        assert!(!falta(Modo::Prueba));
        assert!(falta(Modo::Vivo));
    }

    #[test]
    fn lo_tocado_se_queda_hasta_que_se_cumple_y_entonces_sigue_solo() {
        let sin_voz = Vista { mic: Mic::Apagado, ..vista(true) };
        let antes = cadena(Tema::Microfono, &sin_voz, Modo::Vivo, es()).pasos;
        let mut m = Mirando::default();
        assert_eq!(antes[m.paso(Tema::Microfono, &antes, 0.0)].cual, Cual::Voz);
        m.elegir_paso(Cual::Celular);
        assert_eq!(antes[m.paso(Tema::Microfono, &antes, 5.0)].cual, Cual::Celular);
        m.elegir_paso(Cual::Voz);
        assert_eq!(antes[m.paso(Tema::Microfono, &antes, 6.0)].cual, Cual::Voz);
        // Se enciende el micrófono: se ve hecho un momento y pasa.
        let pasos = cadena(Tema::Microfono, &vista(true), Modo::Vivo, es()).pasos;
        assert_eq!(pasos[m.paso(Tema::Microfono, &pasos, 7.0)].cual, Cual::Voz);
        assert_eq!(pasos[m.paso(Tema::Microfono, &pasos, 7.5)].cual, Cual::Voz);
        assert_eq!(pasos[m.paso(Tema::Microfono, &pasos, 8.0)].cual, Cual::App);
    }
}
