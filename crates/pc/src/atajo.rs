//! Los atajos para silenciarse y para enviar lo copiado: qué teclas valen y qué
//! se dice al pulsarlas. Sin nada de Windows, para probarlo aparte.

use enlace::estado::{Mic, Modo};

/// Para qué son unas teclas. Su número es con el que avisa Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cual {
    Silencio = 1,
    Enviar = 2,
}

impl Cual {
    pub const TODAS: [Cual; 2] = [Cual::Silencio, Cual::Enviar];

    /// Con la que puede chocar.
    pub fn otra(self) -> Cual {
        match self {
            Cual::Silencio => Cual::Enviar,
            Cual::Enviar => Cual::Silencio,
        }
    }

    /// Su sitio en lo que se guarda de las dos.
    pub fn lugar(self) -> usize {
        self as usize - 1
    }
}

/// Una combinación: sus modificadores y la tecla, con el número que le da
/// Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Teclas {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub tecla: u16,
}

const F1: u16 = 0x70;
const F13: u16 = 0x7C;
const F24: u16 = 0x87;

/// Por qué no se puede usar una combinación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rechazo {
    /// Falta Ctrl, Alt o Win.
    Sola,
    /// Con ella el teclado escribe ese carácter.
    Escribe(char),
    /// Ya las usa la otra, encendida.
    Repetida,
    /// Copiar, cortar o pegar: dejarían de funcionar en toda la PC.
    DeTodos,
}

impl Teclas {
    pub const DE_FABRICA: Teclas = Teclas { ctrl: true, alt: true, shift: false, win: false, tecla: b'M' as u16 };

    /// AltGr es Ctrl + Alt: solo así puede escribirse algo.
    pub fn como_alt_gr(self) -> bool {
        self.ctrl && self.alt && !self.win
    }

    /// Si vale, sabiendo qué escribe el teclado con ella.
    pub fn revisar(self, escribe: Option<char>) -> Result<(), Rechazo> {
        let sola = !(self.ctrl || self.alt || self.win);
        if sola && (self.shift || !(F13..=F24).contains(&self.tecla)) {
            return Err(Rechazo::Sola);
        }
        match escribe {
            Some(letra) if self.como_alt_gr() => Err(Rechazo::Escribe(letra)),
            _ => Ok(()),
        }
    }

    /// Todas sus teclas, con el número de Windows: las dos de Win, porque vale
    /// cualquiera.
    pub fn numeros(self) -> Vec<u16> {
        let mods = [(self.ctrl, 0x11), (self.alt, 0x12), (self.shift, 0x10), (self.win, 0x5B), (self.win, 0x5C)];
        mods.into_iter().filter(|m| m.0).map(|m| m.1).chain([self.tecla]).collect()
    }

    /// Lo que se lee en cada tecla dibujada.
    pub fn nombres(self) -> Vec<String> {
        let puestas = [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")];
        let mut nombres: Vec<String> = puestas.iter().filter(|p| p.0).map(|p| p.1.into()).collect();
        nombres.push(nombre(self.tecla));
        nombres
    }

    /// Como se guarda: los modificadores y el número de la tecla.
    pub fn a_texto(self) -> String {
        let mods = [self.ctrl, self.alt, self.shift, self.win];
        let mods: u8 = mods.iter().enumerate().map(|(i, &si)| u8::from(si) << i).sum();
        format!("{mods}+{}", self.tecla)
    }

    pub fn de_texto(texto: &str) -> Option<Teclas> {
        let (mods, tecla) = texto.split_once('+')?;
        let (mods, tecla): (u8, u16) = (mods.parse().ok()?, tecla.parse().ok()?);
        let [ctrl, alt, shift, win] = [1, 2, 4, 8].map(|bit| mods & bit != 0);
        let teclas = Teclas { ctrl, alt, shift, win, tecla };
        (tecla != 0 && teclas.revisar(None).is_ok()).then_some(teclas)
    }
}

fn nombre(tecla: u16) -> String {
    let fijo = match tecla {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "←",
        0x26 => "↑",
        0x27 => "→",
        0x28 => "↓",
        0x2D => "Ins",
        0x2E => "Del",
        0x30..=0x39 | 0x41..=0x5A => return char::from(tecla as u8).to_string(),
        0x60..=0x69 => return format!("Num {}", tecla - 0x60),
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        F1..=F24 => return format!("F{}", tecla - F1 + 1),
        _ => return format!("#{tecla}"),
    };
    fijo.into()
}

/// El dibujo de un cartelito de enviar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dibujo {
    Bien,
    Celular,
    Copiar,
    Subir,
    Alerta,
}

/// Lo que dice el cartelito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cartel {
    Silencio,
    Oyen,
    /// El micrófono del celular está apagado, o no hay celular.
    Encender,
    /// Cómo va lo copiado, o por qué no sale.
    Envio { dibujo: Dibujo, mal: bool },
}

impl Cartel {
    /// Si su círculo va en claro: todo va bien.
    pub fn claro(self) -> bool {
        matches!(self, Cartel::Oyen | Cartel::Envio { mal: false, .. })
    }
}

/// Lo que hace el atajo: qué modo se pide, si se pide alguno, y qué se dice.
/// `manda` es si ahora mismo el menú dejaría tocar «Silenciar el micrófono».
/// Nunca enciende el micrófono.
pub fn al_pulsar(conectado: bool, mic: Mic, modo: Modo, manda: bool) -> Option<(Option<Modo>, Cartel)> {
    if !conectado || mic == Mic::Apagado {
        return Some((None, Cartel::Encender));
    }
    // En una llamada o sin salida no hay nada cierto que decir.
    manda.then_some(match modo {
        Modo::Silenciado => (Some(Modo::Vivo), Cartel::Oyen),
        _ => (Some(Modo::Silenciado), Cartel::Silencio),
    })
}

/// El aviso con sonido, como un archivo WAV en memoria: grave al callarse y
/// agudo al volver. `Encender` no suena: nada cambió. Los de enviar, tampoco.
pub fn tono(cartel: Cartel) -> Option<Vec<u8>> {
    let hercios = match cartel {
        Cartel::Silencio => 440.0,
        Cartel::Oyen => 880.0,
        Cartel::Encender | Cartel::Envio { .. } => return None,
    };
    const POR_SEGUNDO: u32 = 48_000;
    /// 90 ms, con 10 de entrada y de salida para que no haga clic.
    const MUESTRAS: u32 = 4320;
    const BORDE: f32 = 480.0;
    let largo = MUESTRAS * 2;
    let mut wav = Vec::with_capacity(44 + largo as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + largo).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    // PCM, un canal, 16 bits.
    wav.extend([1u16, 1].into_iter().flat_map(u16::to_le_bytes));
    wav.extend([POR_SEGUNDO, POR_SEGUNDO * 2].into_iter().flat_map(u32::to_le_bytes));
    wav.extend([2u16, 16].into_iter().flat_map(u16::to_le_bytes));
    wav.extend(b"data");
    wav.extend(largo.to_le_bytes());
    for i in 0..MUESTRAS {
        let borde = (i.min(MUESTRAS - i) as f32 / BORDE).min(1.0);
        let onda = (std::f32::consts::TAU * hercios * i as f32 / POR_SEGUNDO as f32).sin();
        wav.extend(((onda * borde * 0.18 * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    Some(wav)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn teclas(mods: &str, tecla: u16) -> Teclas {
        let con = |m| mods.contains(m);
        Teclas { ctrl: con('c'), alt: con('a'), shift: con('s'), win: con('w'), tecla }
    }

    #[test]
    fn hace_falta_ctrl_alt_o_win_salvo_de_f13_a_f24() {
        for mods in ["c", "a", "w", "cs", "ca"] {
            assert_eq!(teclas(mods, b'M' as u16).revisar(None), Ok(()), "{mods}");
        }
        for (mods, tecla) in [("", b'M' as u16), ("s", b'M' as u16), ("", 0x7B), ("s", F13), ("", 0x88)] {
            assert_eq!(teclas(mods, tecla).revisar(None), Err(Rechazo::Sola), "{mods} {tecla:#x}");
        }
        assert_eq!(teclas("", F13).revisar(None), Ok(()));
        assert_eq!(teclas("", F24).revisar(None), Ok(()));
    }

    #[test]
    fn lo_que_escribe_un_caracter_con_alt_gr_no_vale() {
        assert_eq!(teclas("ca", b'Q' as u16).revisar(Some('@')), Err(Rechazo::Escribe('@')));
        assert_eq!(teclas("cas", b'E' as u16).revisar(Some('€')), Err(Rechazo::Escribe('€')));
        // Sin ser AltGr no se escribe nada, diga lo que diga el teclado.
        assert_eq!(teclas("c", b'Q' as u16).revisar(Some('q')), Ok(()));
        assert_eq!(teclas("caw", b'Q' as u16).revisar(Some('@')), Ok(()));
    }

    #[test]
    fn se_guarda_y_vuelve_igual_y_lo_raro_no_se_acepta() {
        for t in [Teclas::DE_FABRICA, teclas("csw", 0x2E), teclas("", F13)] {
            assert_eq!(Teclas::de_texto(&t.a_texto()), Some(t));
        }
        // Una M sola guardada a mano dejaría sin esa letra en todo el sistema.
        for raro in ["", "3", "0+77", "3+0", "x+77", "3+99999"] {
            assert_eq!(Teclas::de_texto(raro), None, "{raro}");
        }
        assert_eq!(Teclas::DE_FABRICA.nombres(), ["Ctrl", "Alt", "M"]);
        assert_eq!(teclas("", F13).nombres(), ["F13"]);
    }

    #[test]
    fn las_teclas_dicen_todos_sus_numeros() {
        let numeros = |mods, tecla| {
            let mut n = teclas(mods, tecla).numeros();
            n.sort_unstable();
            n
        };
        assert_eq!(numeros("ca", b'C' as u16), [0x11, 0x12, 0x43]);
        assert_eq!(numeros("sw", b'C' as u16), [0x10, 0x43, 0x5B, 0x5C]);
        assert_eq!(numeros("", F13), [F13]);
    }

    #[test]
    fn el_cartelito_de_enviar_no_suena() {
        for dibujo in [Dibujo::Bien, Dibujo::Celular, Dibujo::Copiar, Dibujo::Subir, Dibujo::Alerta] {
            for mal in [false, true] {
                let cartel = Cartel::Envio { dibujo, mal };
                assert_eq!((tono(cartel), cartel.claro()), (None, !mal), "{cartel:?}");
            }
        }
        assert!(Cartel::Oyen.claro() && !Cartel::Silencio.claro() && !Cartel::Encender.claro());
    }

    #[test]
    fn alterna_voz_y_silencio_y_nunca_enciende_el_microfono() {
        let callar = Some((Some(Modo::Silenciado), Cartel::Silencio));
        assert_eq!(al_pulsar(true, Mic::Encendido, Modo::Vivo, true), callar);
        assert_eq!(al_pulsar(true, Mic::Encendido, Modo::Prueba, true), callar);
        let volver = Some((Some(Modo::Vivo), Cartel::Oyen));
        assert_eq!(al_pulsar(true, Mic::Encendido, Modo::Silenciado, true), volver);
        let nada = Some((None, Cartel::Encender));
        for modo in [Modo::Vivo, Modo::Silenciado, Modo::Prueba] {
            assert_eq!(al_pulsar(true, Mic::Apagado, modo, true), nada);
            assert_eq!(al_pulsar(true, Mic::Apagado, modo, false), nada);
            assert_eq!(al_pulsar(false, Mic::Encendido, modo, false), nada);
        }
        assert_eq!(al_pulsar(true, Mic::Llamada, Modo::Vivo, false), None);
    }

    #[test]
    fn el_tono_es_corto_suave_y_distinto_para_callar_y_volver() {
        let (bajo, alto) = (tono(Cartel::Silencio).unwrap(), tono(Cartel::Oyen).unwrap());
        assert_eq!(tono(Cartel::Encender), None);
        assert_ne!(bajo, alto);
        for wav in [bajo, alto] {
            assert_eq!((&wav[..4], &wav[8..16], wav.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 44 + 8640));
            let muestras: Vec<i16> = wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
            assert_eq!(muestras[0], 0);
            assert!(muestras.iter().all(|m| m.unsigned_abs() < 6000));
        }
    }
}
