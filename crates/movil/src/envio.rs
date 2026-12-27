//! Lo que suena en el celular, hacia la PC: comprimirlo, numerarlo, esperar
//! turno en la red sin tapar la voz, y decidir qué hacer con el volumen y con
//! una app que no se deja copiar. Sin Android: se prueba en la PC.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use audio::codec::CodificadorMusica;
use audio::trama::{CABECERA, Trama};
use audio::{MAX_CARGA, MUESTRAS_MUSICA};
use bytes::{Bytes, BytesMut};

/// Bits por segundo, en estéreo: cabe en los 400 bytes de una trama.
const BITS: i32 = 192_000;
/// Sin tramas más de este tiempo, la cuenta salta lo que faltó. Es lo menos que
/// guarda el colchón de la PC: un frenazo más corto no la deja callada.
const PAUSA: Duration = Duration::from_millis(250);
/// Libre que tiene que haber en la cola de la sesión para meter música.
pub const LIBRE: usize = 6 * 1024;
/// Tramas que esperan turno como mucho: 300 ms.
pub const TOPE: usize = 30;

/// La música que espera turno. Cuando no cabe, cae la más vieja.
#[derive(Default)]
pub struct Cola(VecDeque<Bytes>);

impl Cola {
    pub fn meter(&mut self, trama: Bytes) {
        if self.0.len() == TOPE {
            self.0.pop_front();
        }
        self.0.push_back(trama);
    }

    /// La siguiente, si en la cola de la sesión quedan `libre` bytes de sobra.
    pub fn sacar(&mut self, libre: usize) -> Option<Bytes> {
        if libre < LIBRE {
            return None;
        }
        self.0.pop_front()
    }

    pub fn vaciar(&mut self) {
        self.0.clear();
    }
}

/// El número de la trama que llega `desde` la anterior, si a la siguiente le
/// tocaba `seq`. Una pausa salta la cuenta: la PC calla ese rato y no se atrasa.
pub fn seq_tras(seq: u32, desde: Duration) -> u32 {
    if desde <= PAUSA {
        return seq;
    }
    // Una trama cada 10 ms, y la de ahora es la última de las que caben.
    seq.wrapping_add((desde.as_millis() / 10) as u32 - 1)
}

/// Lo que cada trama de música reutiliza.
pub(crate) struct Subida {
    codificador: CodificadorMusica,
    seq: u32,
    anterior: Option<Instant>,
    paquete: BytesMut,
}

impl Subida {
    pub(crate) fn nueva() -> Result<Subida, audio::Error> {
        Ok(Subida {
            codificador: CodificadorMusica::nuevo_a(BITS)?,
            seq: 0,
            anterior: None,
            paquete: BytesMut::with_capacity(TOPE * (CABECERA + MAX_CARGA)),
        })
    }

    /// La trama lista para salir; `None` si no se pudo comprimir.
    pub(crate) fn trama(&mut self, pcm: &[i16; MUESTRAS_MUSICA]) -> Option<Bytes> {
        let ahora = Instant::now();
        if let Some(antes) = self.anterior.replace(ahora) {
            self.seq = seq_tras(self.seq, ahora - antes);
        }
        self.paquete.reserve(CABECERA + MAX_CARGA);
        self.paquete.extend_from_slice(&Trama::cabecera_musica(self.seq));
        self.paquete.resize(CABECERA + MAX_CARGA, 0);
        let Ok(escritos) = self.codificador.codificar_en(pcm, &mut self.paquete[CABECERA..]) else {
            self.paquete.clear();
            return None;
        };
        self.paquete.truncate(CABECERA + escritos);
        self.seq = self.seq.wrapping_add(1);
        Some(self.paquete.split().freeze())
    }
}

/// Lo que responde [`volumen`].
const NADA: i32 = 0;
const SILENCIAR: i32 = 1;
const DEVOLVER: i32 = 2;
const OLVIDAR: i32 = 3;
const CONTAR: i32 = 4;
const ESPERAR: i32 = 5;
const HEREDAR: i32 = 6;
/// `anotado` cuando aún no hay nota del volumen.
const SIN_NOTA: i32 = -1;
/// `anotado` cuando el silencio es de la persona y aún no se tocó.
const SU_SILENCIO: i32 = -3;

/// Qué hacer con el volumen de medios del celular. `anotado`: el que había
/// antes de silenciar (-1, sin nota; -2, no tocarlo más; -3, el silencio es de
/// la persona) y en qué salida; `actual` y `salida`, los de ahora (0 también si
/// está en silencio); `quiero`: si se envía y se pidió silenciar; `teclas`: si
/// mueven la PC, y entonces el celular calla en 1 y en silencio, no en 0;
/// `su_silencio`: si está en silencio y no lo puso el envío. Devuelve 0 nada, 1
/// anotar y silenciar, 2 devolver, 3 olvidar, 4 contarlo con [`tecla`], 5
/// esperar a la primera tecla sin tocar nada, 6 lo mismo en la salida de ahora,
/// que heredó el silencio de la anotada.
pub fn volumen(
    anotado: i32,
    salida_anotada: i32,
    actual: i32,
    salida: i32,
    quiero: bool,
    teclas: bool,
    su_silencio: bool,
) -> i32 {
    match anotado {
        // Android no dice qué volumen tenía: no hay cómo devolverlo.
        SIN_NOTA if quiero && teclas && su_silencio && actual == 0 => ESPERAR,
        SU_SILENCIO if quiero && teclas && salida == salida_anotada && actual > 0 => CONTAR,
        // Se quitaron los audífonos y el silencio es de todas las salidas.
        0.. | SU_SILENCIO if quiero && teclas && salida != salida_anotada && actual == 0 => HEREDAR,
        // Con las teclas se anota también el 0, porque una puede subirlo.
        SIN_NOTA if quiero && (actual > 0 || teclas) => SILENCIAR,
        // Ya estaba en 0: no hay nada que devolver después.
        SIN_NOTA if quiero => OLVIDAR,
        // Solo se toca la salida que se silenció.
        0.. if salida != salida_anotada => NADA,
        0.. if quiero && teclas => if actual > 0 { CONTAR } else { NADA },
        // Unos audífonos que se callaron en 1 vuelven sin el silencio.
        0.. if !quiero && (teclas || actual <= 1) => DEVOLVER,
        // La persona lo subió: es suyo.
        0.. if actual > 0 => OLVIDAR,
        _ => NADA,
    }
}

/// Lo que responde [`tecla`], en los dos bits bajos.
const CALLAR: i32 = 1;
const REPONER: i32 = 2;
const ANOTAR: i32 = 3;

/// Tras cambiar la salida, este tiempo no se cuentan teclas: al volver, unos
/// audífonos traen su volumen.
const SALIDA_NUEVA_MS: i64 = 1_000;

/// Con las teclas para la PC, algo movió el volumen de medios. `reposo`: en
/// cuánto se dejó (1 y en silencio o, si el celular no admite eso, 0; -1, en el
/// silencio de la persona y sin saberlo); `actual`: el de ahora, 0 en silencio;
/// `antes` y `ahora`: los del aviso de Android, -1 si no los trae; `salida_ms`:
/// cuánto lleva por esa salida.
///
/// Devuelve qué hacer (bits 0 y 1: 0 nada; 1, callar y bajar lo que pase del
/// reposo; 2, volver a ponerlo; 3, `antes` es el que tenía la persona: anotarlo
/// y callar) y, desde el bit 2 y con signo, los pasos para la PC. Se cuenta la
/// distancia al reposo y no los avisos: Android los junta.
pub fn tecla(
    reposo: i32,
    actual: i32,
    antes: i32,
    ahora: i32,
    salida: i32,
    salida_callada: i32,
    salida_ms: i64,
) -> i32 {
    // Cada salida tiene su volumen: el de otra no es para la PC.
    if salida != salida_callada {
        return NADA;
    }
    if reposo < 0 {
        let es_tecla = antes >= 0 && ahora >= 0 && salida_ms >= SALIDA_NUEVA_MS;
        let pasos = if es_tecla { (if actual > 0 { actual } else { ahora }) - antes } else { 0 };
        // Callar no pierde el volumen; bajarlo, sí.
        return match pasos {
            0 if actual > 0 => CALLAR,
            0 => NADA,
            _ => ANOTAR | pasos << 2,
        };
    }
    let (hacer, pasos) = if actual > 0 {
        (CALLAR, actual - reposo)
    } else if reposo > 0 && ahora == 0 {
        // Bajar no quita el silencio: solo se ve en el aviso. Si no venía del
        // reposo, lo puso en 0 otro, o este mismo envío antes.
        (REPONER, if antes > reposo { 0 } else { -1 })
    } else {
        return NADA;
    };
    hacer | if salida_ms < SALIDA_NUEVA_MS { 0 } else { pasos } << 2
}

/// Puntos de la PC, de 0 a 100, por cada paso del celular.
const PUNTOS: i32 = 5;

/// El volumen que toca pedir a la PC, desde el último pedido o el que ella dijo.
pub fn volumen_pedido(desde: u8, pasos: i32) -> u8 {
    i32::from(desde).saturating_add(pasos.saturating_mul(PUNTOS)).clamp(0, 100) as u8
}

/// Lo copiado en una vuelta, para [`vigilar`]: llegaron muestras y alguna no
/// era cero.
const SONIDO: i32 = 2;

/// En el estado de [`vigilar`]. Lo que es de la fuente, y Kotlin borra al
/// cambiarla: las vueltas seguidas de ceros, que el volumen ya se devolvió por
/// ellos, que una app no deja copiar y las miradas seguidas en silencio (hasta 3).
const CUENTA: i32 = 0xFF;
const DEVUELTO: i32 = 1 << 8;
const NO_DEJA: i32 = 1 << 10;
const EN_SILENCIO: i32 = 1 << 13;
const ASENTADO: i32 = 3 * EN_SILENCIO;
/// Lo que dura todo el envío: el celular tiene que sonar aunque se pidiera
/// silenciarlo, ya se silenció otra vez tras devolver el volumen y la copia no
/// depende del volumen.
const QUE_SUENE: i32 = 1 << 9;
const INSISTIDO: i32 = 1 << 11;
const COMPROBADA: i32 = 1 << 12;

/// Vueltas de 250 ms con solo ceros hasta devolver el volumen (2 s) y hasta
/// decir que una app no deja copiar (3 s).
const PARA_DEVOLVER: i32 = 8;
const PARA_AVISAR: i32 = 12;

/// Cada 250 ms, con lo copiado desde la vuelta anterior (`oido`: 0, nada; 1,
/// solo ceros; 3, sonido). `estado` es lo que devolvió la vez anterior (0 al
/// empezar a enviar); `hay_medios`, si una app dice que suena; `callado`, si el
/// envío tiene ahora el volumen en 0; `todo`, si se envía todo lo que suene.
///
/// Ceros con algo sonando pueden ser por el volumen en 0: primero se devuelve
/// y, si siguen, es que una app no deja copiar. En cuanto llega sonido se
/// silencia otra vez, una sola. Si algo se copia ya en silencio, la copia no
/// depende del volumen y no se vuelve a devolver.
pub fn vigilar(estado: i32, oido: i32, hay_medios: bool, callado: bool, todo: bool) -> i32 {
    let silencio = if callado { ((estado & ASENTADO) + EN_SILENCIO).min(ASENTADO) } else { 0 };
    let estado = estado & !ASENTADO | silencio;
    // Sin muestras no se comprobó nada.
    if oido == 0 {
        return estado;
    }
    // Justo tras silenciar aún puede llegar lo de antes: no prueba nada.
    let asentado = silencio == ASENTADO;
    let cuenta = ((estado & CUENTA) + 1).min(CUENTA);
    let estado = estado & !(CUENTA | NO_DEJA);
    if oido & SONIDO != 0 {
        let estado = if asentado { estado | COMPROBADA } else { estado };
        if estado & (QUE_SUENE | INSISTIDO) == QUE_SUENE {
            return estado & !(QUE_SUENE | DEVUELTO) | INSISTIDO;
        }
        return estado;
    }
    if !hay_medios {
        return estado;
    }
    // Con apps elegidas, lo que suena puede ser otra: el volumen no es sospechoso.
    if todo && asentado && estado & (COMPROBADA | DEVUELTO) == 0 && cuenta >= PARA_DEVOLVER {
        return estado | DEVUELTO | QUE_SUENE;
    }
    estado | cuenta | if cuenta >= PARA_AVISAR { NO_DEJA } else { 0 }
}
