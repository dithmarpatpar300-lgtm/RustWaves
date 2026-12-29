//! Lo de enviar y recibir que ve Kotlin (`Nativo.traspaso…`). Solo traduce a
//! [`crate::traspaso`], que nunca retiene un cliente: las que esperan pueden
//! quedarse aquí mientras otro hilo lo cierra.

use std::fs::File;
use std::os::fd::FromRawFd;

use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JIntArray, JLongArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jint, jlong};

use crate::traspaso;

/// Hace algo sin leer nada de Kotlin. Un pánico llega allá como excepción.
fn hacer<T: Default>(mut env: EnvUnowned<'_>, que: impl FnOnce() -> T) -> T {
    env.with_env(|_| -> Result<_, Error> { Ok(que()) }).resolve::<ThrowRuntimeExAndDefault>()
}

/// El archivo de un descriptor que Kotlin soltó con `detachFd`: desde aquí es de
/// Rust, que lo cierra al soltarlo, acabe como acabe la llamada.
fn de_descriptor(fd: jint) -> Option<File> {
    // SAFETY: Kotlin lo entrega una vez y ya no lo usa ni lo cierra.
    (fd >= 0).then(|| unsafe { File::from_raw_fd(fd) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoPermitir<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    pc: JString<'a>,
    recibe: jboolean,
) {
    env.with_env(|env| -> Result<_, Error> {
        traspaso::permitir(&pc.try_to_string(env)?, recibe);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoPuede<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> jint {
    hacer(env, || traspaso::puede(id))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoOfrecer<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    nombres: JObjectArray<'a, JString<'a>>,
    tamanos: JLongArray<'a>,
) -> jint {
    env.with_env(|env| -> Result<_, Error> {
        let mut textos = Vec::new();
        for i in 0..nombres.len(env)? {
            textos.push(nombres.get_element(env, i)?.try_to_string(env)?);
        }
        let mut cuanto = vec![0; tamanos.len(env)?];
        tamanos.get_region(env, 0, &mut cuanto)?;
        Ok(traspaso::ofrecer_archivos(textos, &cuanto))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoOfrecerTexto<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    texto: JString<'a>,
    privado: jboolean,
) -> jint {
    env.with_env(|env| -> Result<_, Error> { Ok(traspaso::ofrecer_texto(texto.try_to_string(env)?, privado)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// `aceptados` es `null` si se rechaza.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoContestar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    aceptados: JIntArray<'a>,
) {
    env.with_env(|env| -> Result<_, Error> {
        if aceptados.is_null() {
            traspaso::contestar(n, None);
            return Ok(());
        }
        let mut cuales = vec![0; aceptados.len(env)?];
        aceptados.get_region(env, 0, &mut cuales)?;
        traspaso::contestar(n, Some(&cuales));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoCancelar<'a>(env: EnvUnowned<'a>, _: JObject<'a>, n: jint) {
    hacer(env, || traspaso::cancelar(n));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoVisto<'a>(env: EnvUnowned<'a>, _: JObject<'a>, n: jint) {
    hacer(env, || traspaso::visto(n));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoVer<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
) -> JByteArray<'a> {
    env.with_env(|env| -> Result<_, Error> { env.byte_array_from_slice(&traspaso::ver()) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Bloquea su hilo hasta el siguiente cambio.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoEsperar<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    visto: jlong,
) -> jlong {
    hacer(env, || traspaso::esperar(id, visto))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoTipo<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    nombre: JString<'a>,
) -> jint {
    env.with_env(|env| -> Result<_, Error> { Ok(traspaso::tipo_de(&nombre.try_to_string(env)?)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoMirarTexto<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    texto: JString<'a>,
) -> JByteArray<'a> {
    env.with_env(|env| -> Result<_, Error> {
        env.byte_array_from_slice(&traspaso::mirar_texto(&texto.try_to_string(env)?))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoDeUrl<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    contenido: JByteArray<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let contenido = env.convert_byte_array(&contenido)?;
        JString::from_str(env, traspaso::enlace_de_url(&contenido))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

// --- El hilo del disco. ---

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoPresentar<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    no: jint,
    dato: jlong,
) {
    hacer(env, || traspaso::presentar(n, no, dato));
}

/// Bloquea su hilo.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoSiguiente<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
) -> jint {
    hacer(env, || traspaso::siguiente(n))
}

/// Bloquea su hilo mientras lee. El descriptor pasa a ser de Rust.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoLeer<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    i: jint,
    fd: jint,
) -> jboolean {
    let archivo = de_descriptor(fd);
    hacer(env, move || match archivo {
        Some(mut archivo) => traspaso::leer(n, i, &mut archivo),
        None => {
            traspaso::no_se_leyo(n, i);
            false
        }
    })
}

/// Lo mismo con algo que está en la memoria: no deja copia en el disco.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoLeerDeMemoria<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    i: jint,
    bytes: JByteArray<'a>,
) -> jboolean {
    env.with_env(|env| -> Result<_, Error> {
        let bytes = env.convert_byte_array(&bytes)?;
        Ok(traspaso::leer(n, i, &mut &bytes[..]))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoNoSeLeyo<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    i: jint,
) {
    hacer(env, || traspaso::no_se_leyo(n, i));
}

/// Bloquea su hilo mientras escribe. El descriptor pasa a ser de Rust y vuelve
/// cerrado: después ya se puede dejar a la vista.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoEscribir<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    i: jint,
    fd: jint,
) -> jint {
    let archivo = de_descriptor(fd);
    hacer(env, move || match archivo {
        Some(mut archivo) => traspaso::escribir(n, i, &mut archivo),
        None => traspaso::NO_LO_DEJO,
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_traspasoGuardado<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    n: jint,
    i: jint,
    como: jint,
) {
    hacer(env, || traspaso::guardado(n, i, como));
}
