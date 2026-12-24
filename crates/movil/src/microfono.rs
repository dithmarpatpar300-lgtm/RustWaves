//! Qué micrófono del celular toca (lo que la persona eligió, frente a lo que
//! hay enchufado o conectado y a lo que se cayó mientras hablaba) y cuándo el
//! que se usa se da por caído.

use enlace::estado::Clase;

/// Lo que la persona eligió. Se guarda en el celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Preferencia {
    /// El de cable si está; si no, el del celular. Nunca Bluetooth.
    #[default]
    Auto,
    Celular,
    Cable,
    Bluetooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eleccion {
    pub usar: Clase,
    /// Lo que sigue caído.
    pub caido: Option<Clase>,
    /// Se está en el del celular porque el otro se cayó.
    pub respaldo: bool,
    /// Ofrecer pasar al Bluetooth que ha vuelto o llegado.
    pub volver: bool,
    /// Avisar de que no es el Bluetooth el que escucha.
    pub aviso_bt: bool,
}

/// `pendiente`: el Bluetooth elegido no estaba al empezar a hablar.
pub fn elegir(
    preferencia: Preferencia,
    cable: bool,
    bluetooth: bool,
    caido: Option<Clase>,
    pendiente: bool,
) -> Eleccion {
    // El cable que vuelve se usa solo; el Bluetooth, cuando la persona lo pida.
    let caido = caido.filter(|&c| !(c == Clase::Cable && cable));
    let automatico = if cable { Clase::Cable } else { Clase::Celular };
    let usar = match preferencia {
        _ if caido.is_some() => Clase::Celular,
        Preferencia::Celular => Clase::Celular,
        Preferencia::Bluetooth if bluetooth && !pendiente => Clase::Bluetooth,
        _ => automatico,
    };
    // Uno que llega tarde tampoco toma la voz sin un toque.
    let esperado = pendiente && preferencia == Preferencia::Bluetooth;
    let volver = bluetooth && (caido == Some(Clase::Bluetooth) || esperado);
    Eleccion {
        usar,
        caido,
        respaldo: caido.is_some(),
        volver,
        aviso_bt: bluetooth && usar != Clase::Bluetooth && !volver,
    }
}

/// [`elegir`] con los números de Kotlin: la preferencia (0 automático, 1
/// celular, 2 cable, 3 Bluetooth) y lo caído (0 nada, 1 cable, 2 Bluetooth).
/// Devuelve: bits 0-1 lo que hay que usar, 2 respaldo, 3 volver, 4 aviso del
/// Bluetooth, 5-6 lo caído.
pub fn en_numeros(preferencia: i32, cable: bool, bluetooth: bool, caido: i32, pendiente: bool) -> i32 {
    let preferencia = match preferencia {
        1 => Preferencia::Celular,
        2 => Preferencia::Cable,
        3 => Preferencia::Bluetooth,
        _ => Preferencia::Auto,
    };
    let e = elegir(preferencia, cable, bluetooth, clase(caido).filter(|&c| c != Clase::Celular), pendiente);
    e.usar as i32
        | i32::from(e.respaldo) << 2
        | i32::from(e.volver) << 3
        | i32::from(e.aviso_bt) << 4
        | e.caido.map_or(0, |c| c as i32) << 5
}

fn clase(numero: i32) -> Option<Clase> {
    match numero {
        0 => Some(Clase::Celular),
        1 => Some(Clase::Cable),
        2 => Some(Clase::Bluetooth),
        _ => None,
    }
}

/// Miradas seguidas (una cada 250 ms) con la voz entrando por otro lado que
/// hacen una caída: un cambio de ruta de un instante no lo es.
const MALAS: u8 = 4;

/// Lo que se espera a que un Bluetooth empiece a entregar la voz.
const LLEGADA_MS: i64 = 3_000;

/// Lo que se recuerda del micrófono en uso entre mirada y mirada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vigilia {
    /// La voz ya entró por el micrófono pedido.
    pub llego: bool,
    pub malas: u8,
}

/// Cómo está, ahora, el micrófono que se pidió.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mirada {
    pub pedido: Clase,
    /// Sigue en la lista de entradas.
    pub presente: bool,
    /// La voz entra por él; `None`, no se sabe.
    pub entra: Option<bool>,
    /// Otra app tiene el micrófono.
    pub silenciado: bool,
    pub llamada: bool,
    /// Desde que se abrió la grabadora.
    pub desde_ms: i64,
}

/// Lo que queda recordado y si el micrófono pedido se dio por caído.
pub fn vigilar(antes: Vigilia, m: Mirada) -> (Vigilia, bool) {
    let tranquilo = Vigilia { malas: 0, ..antes };
    if m.pedido == Clase::Celular || m.llamada {
        return (tranquilo, false);
    }
    if !m.presente {
        return (tranquilo, true);
    }
    // El cable solo cae si desaparece; un Bluetooth se va sin salir de la lista.
    if m.pedido != Clase::Bluetooth || m.silenciado {
        return (tranquilo, false);
    }
    match m.entra {
        None => (antes, false),
        Some(true) => (Vigilia { llego: true, malas: 0 }, false),
        Some(false) if antes.llego => {
            let malas = antes.malas.saturating_add(1).min(MALAS);
            (Vigilia { malas, ..antes }, malas >= MALAS)
        }
        Some(false) => (antes, m.desde_ms > LLEGADA_MS),
    }
}

/// [`vigilar`] con los números de Kotlin. `estado` y el resultado: bit 0 llegó,
/// 1-3 miradas malas, 4 cayó. `ruta` es la clase por la que entra la voz, o -1.
pub fn vigilar_en_numeros(
    estado: i32,
    pedido: i32,
    presente: bool,
    ruta: i32,
    silenciado: bool,
    llamada: bool,
    desde_ms: i64,
) -> i32 {
    let antes = Vigilia { llego: estado & 1 != 0, malas: (estado >> 1 & 7) as u8 };
    let pedido = clase(pedido).unwrap_or(Clase::Celular);
    let entra = clase(ruta).map(|r| r == pedido);
    let (queda, cayo) =
        vigilar(antes, Mirada { pedido, presente, entra, silenciado, llamada, desde_ms });
    i32::from(queda.llego) | i32::from(queda.malas) << 1 | i32::from(cayo) << 4
}
