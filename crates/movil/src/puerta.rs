//! Los clientes abiertos, por número: a Kotlin nunca le llega un puntero.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use enlace::Error;
use enlace::estado::{Clase, Escucha, Mic, Modo};
use enlace::identidad::Identidad;
use enlace::voz::Voz;

use crate::cliente::{Cliente, Estado, PcGuardada};

/// Lo que responde `estado` para un número que no existe.
pub const SIN_CLIENTE: i32 = -1;

static CLIENTES: LazyLock<Mutex<HashMap<i64, Arc<Cliente>>>> = LazyLock::new(Default::default);
static SIGUIENTE: AtomicI64 = AtomicI64::new(1);

fn clientes() -> std::sync::MutexGuard<'static, HashMap<i64, Arc<Cliente>>> {
    CLIENTES.lock().unwrap_or_else(|e| e.into_inner())
}

fn cliente(id: i64) -> Option<Arc<Cliente>> {
    clientes().get(&id).cloned()
}

fn guardar(cliente: Cliente) -> i64 {
    let id = SIGUIENTE.fetch_add(1, Ordering::Relaxed);
    clientes().insert(id, Arc::new(cliente));
    id
}

/// Una identidad para este celular. Lleva la clave: Kotlin la guarda cifrada.
pub fn identidad_nueva() -> Result<Vec<u8>, Error> {
    Ok(Identidad::nueva()?.a_bytes())
}

/// Devuelve el número del cliente y la PC para guardar.
pub fn emparejar(identidad: &[u8], qr: &str) -> Result<(i64, String), Error> {
    let (cliente, pc) = Cliente::emparejar(Identidad::de_bytes(identidad)?, qr)?;
    Ok((guardar(cliente), pc.a_texto()))
}

pub fn reconectar(identidad: &[u8], pc: &str) -> Result<i64, Error> {
    let cliente = Cliente::reconectar(Identidad::de_bytes(identidad)?, PcGuardada::de_texto(pc)?)?;
    Ok(guardar(cliente))
}

/// `false` si el número no existe o la trama no mide 10 ms.
pub fn enviar(id: i64, pcm: &[i16]) -> bool {
    let (Some(cliente), Ok(trama)) = (cliente(id), <&[i16; 480]>::try_from(pcm)) else {
        return false;
    };
    cliente.enviar(trama);
    true
}

/// El mismo orden que en Kotlin (`Nativo`).
pub fn estado(id: i64) -> i32 {
    match cliente(id).map(|c| c.estado()) {
        None => SIN_CLIENTE,
        Some(Estado::Conectando) => 0,
        Some(Estado::Conectado) => 1,
        Some(Estado::SinPc) => 2,
        Some(Estado::Reemplazado) => 3,
        Some(Estado::Olvidado) => 4,
        Some(Estado::PcCerrada) => 5,
        Some(Estado::Perdida) => 6,
    }
}

/// `mic`: 0 apagado, 1 encendido, 2 en llamada.
pub fn avisar(id: i64, mic: i32, nombre: &str) {
    let mic = match mic {
        1 => Mic::Encendido,
        2 => Mic::Llamada,
        _ => Mic::Apagado,
    };
    if let Some(cliente) = cliente(id) {
        cliente.avisar(mic, nombre);
    }
}

/// `clase`: 0 celular, 1 cable, 2 Bluetooth.
pub fn avisar_microfono(id: i64, clase: i32, respaldo: bool, nombre: &str) {
    let clase = match clase {
        1 => Clase::Cable,
        2 => Clase::Bluetooth,
        _ => Clase::Celular,
    };
    if let Some(cliente) = cliente(id) {
        cliente.avisar_microfono(clase, respaldo, nombre);
    }
}

/// Lo que dice la PC, en un número: bits 0-3, el modo (0 en vivo, 1
/// silenciado, 2 prueba); 4-7, la señal (0 a 3); 8, si suena en las
/// aplicaciones; 9, si ya lo dijo; desde el 16, los ajustes empaquetados.
/// 0 si no hay cliente o aún no lo dijo.
pub fn pc(id: i64) -> i64 {
    let Some(pc) = cliente(id).and_then(|c| c.pc()) else {
        return 0;
    };
    let modo = match pc.modo {
        Modo::Vivo => 0,
        Modo::Silenciado => 1,
        Modo::Prueba => 2,
    };
    let apps = i64::from(pc.escucha == Escucha::Apps);
    modo | i64::from(pc.senal) << 4 | apps << 8 | 1 << 9 | i64::from(pc.ajustes.empacar()) << 16
}

/// Pide cambiar los `campos` de los ajustes empaquetados. Lo imposible se
/// ignora.
pub fn pedir(id: i64, campos: i32, ajustes: i32) {
    // Kotlin no tiene enteros sin signo: el bit más alto llega como negativo.
    let voz = Voz::desempacar(ajustes.cast_unsigned());
    if let (Some(cliente), Ok(campos), Some(voz)) = (cliente(id), u16::try_from(campos), voz) {
        cliente.pedir(campos, voz);
    }
}

pub fn calidad(id: i64, bits: i32) {
    if let Some(cliente) = cliente(id) {
        cliente.calidad(bits);
    }
}

pub fn cerrar(id: i64) {
    // Se suelta fuera del cerrojo: cerrar espera a que salga el adiós.
    let cliente = clientes().remove(&id);
    drop(cliente);
}
