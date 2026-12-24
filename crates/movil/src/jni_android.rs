//! Las funciones que ve Kotlin (`pe.rustwaves.Nativo`). Solo traducen; lo que
//! falle o entre en pánico llega allá como excepción.

use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JObject, JShortArray, JString};
use jni::sys::{jboolean, jint, jlong};

use crate::{microfono, puerta};

fn fallo(e: enlace::Error) -> Error {
    Error::ParseFailed(e.to_string())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_identidadNueva<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
) -> JByteArray<'a> {
    env.with_env(|env| -> Result<_, Error> { env.byte_array_from_slice(&puerta::identidad_nueva().map_err(fallo)?) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Devuelve «número huella dirección».
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_emparejar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    identidad: JByteArray<'a>,
    qr: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let identidad = env.convert_byte_array(&identidad)?;
        let (id, pc) = puerta::emparejar(&identidad, &qr.try_to_string(env)?).map_err(fallo)?;
        JString::from_str(env, format!("{id} {pc}"))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_reconectar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    identidad: JByteArray<'a>,
    pc: JString<'a>,
) -> jlong {
    env.with_env(|env| -> Result<_, Error> {
        let identidad = env.convert_byte_array(&identidad)?;
        puerta::reconectar(&identidad, &pc.try_to_string(env)?).map_err(fallo)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_enviar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    pcm: JShortArray<'a>,
) -> jboolean {
    env.with_env(|env| -> Result<_, Error> {
        let mut trama = [0i16; 480];
        if pcm.len(env)? != trama.len() {
            return Ok(false);
        }
        pcm.get_region(env, 0, &mut trama)?;
        Ok(puerta::enviar(id, &trama))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_estado<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::estado(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_avisar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    mic: jint,
    nombre: JString<'a>,
) {
    env.with_env(|env| -> Result<_, Error> {
        puerta::avisar(id, mic, &nombre.try_to_string(env)?);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_avisarMicrofono<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    clase: jint,
    respaldo: jboolean,
    nombre: JString<'a>,
) {
    env.with_env(|env| -> Result<_, Error> {
        puerta::avisar_microfono(id, clase, respaldo, &nombre.try_to_string(env)?);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_elegirMicrofono<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    preferencia: jint,
    cable: jboolean,
    bluetooth: jboolean,
    caido: jint,
    pendiente: jboolean,
) -> jint {
    microfono::en_numeros(preferencia, cable, bluetooth, caido, pendiente)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_vigilarMicrofono<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    estado: jint,
    pedido: jint,
    presente: jboolean,
    ruta: jint,
    silenciado: jboolean,
    llamada: jboolean,
    desde_ms: jlong,
) -> jint {
    microfono::vigilar_en_numeros(estado, pedido, presente, ruta, silenciado, llamada, desde_ms)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_pc<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jlong {
    puerta::pc(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_pedir<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    campos: jint,
    ajustes: jint,
) {
    puerta::pedir(id, campos, ajustes);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_calidad<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong, bits: jint) {
    puerta::calidad(id, bits);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_oir<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong, quiere: jboolean) {
    puerta::oir(id, quiere);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_parlante<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::parlante(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_soloCelular<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::solo_celular(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_callar<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong, quiere: jboolean) {
    puerta::callar(id, quiere);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_apps<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::apps(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_elegir<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    por_app: jboolean,
    ids: JString<'a>,
) {
    env.with_env(|env| -> Result<_, Error> {
        puerta::elegir(id, por_app, &ids.try_to_string(env)?);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_sonido<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    pcm: JShortArray<'a>,
) -> jint {
    env.with_env(|env| -> Result<_, Error> {
        let mut trama = [0i16; 1200];
        let cabe = pcm.len(env)?.min(trama.len());
        let salen = puerta::sonido(id, &mut trama[..cabe]);
        pcm.set_region(env, 0, &trama[..salen])?;
        // Nunca pasa de 1200.
        Ok(salen as jint)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Las bandas de las primeras `hasta` muestras, según `medir`.
fn onda<'a>(mut env: EnvUnowned<'a>, pcm: JShortArray<'a>, hasta: jint, medir: fn(&[i16]) -> i64) -> jlong {
    env.with_env(|env| -> Result<_, Error> {
        let mut trama = [0i16; 1200];
        let cabe = pcm.len(env)?.min(trama.len()).min(usize::try_from(hasta).unwrap_or(0));
        pcm.get_region(env, 0, &mut trama[..cabe])?;
        Ok(medir(&trama[..cabe]))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_ondaVoz<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    pcm: JShortArray<'a>,
    hasta: jint,
) -> jlong {
    onda(env, pcm, hasta, puerta::onda_voz)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_ondaPc<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    pcm: JShortArray<'a>,
    hasta: jint,
) -> jlong {
    onda(env, pcm, hasta, puerta::onda_pc)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_cerrar<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::cerrar(id);
}
