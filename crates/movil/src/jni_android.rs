//! Las funciones que ve Kotlin (`pe.rustwaves.Nativo`). Solo traducen; lo que
//! falle o entre en pánico llega allá como excepción.

use audio::MUESTRAS_MUSICA;
use enlace::sesion::NoEntre;
use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JIntArray, JLongArray, JObject, JObjectArray, JShortArray, JString};
use jni::sys::{jboolean, jint, jlong};

use crate::{carga, envio, letra, llamada, microfono, motivo, novedades, puerta};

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

/// Un emparejamiento nuevo, para enseñar su número y poder cancelarlo.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_intento<'a>(_: EnvUnowned<'a>, _: JObject<'a>) -> jlong {
    puerta::intento()
}

/// Lo que da [`puerta::numero`].
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_intentoNumero<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jlong {
    puerta::numero(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_intentoCancelar<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::cancelar(id);
}

/// Devuelve «número huella dirección», y las demás direcciones en otra línea. Si no
/// entró, «0» y por qué: 1 dijeron que no, 2 se acabó el tiempo, 3 el código ya no
/// vale, 4 otro lo leyó antes, 5 no se pudo guardar, 6 se cortó, 7 se canceló.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_emparejar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    intento: jlong,
    identidad: JByteArray<'a>,
    qr: JString<'a>,
    anterior: JString<'a>,
    nombre: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let identidad = env.convert_byte_array(&identidad)?;
        let anterior = anterior.try_to_string(env)?;
        let (qr, nombre) = (qr.try_to_string(env)?, nombre.try_to_string(env)?);
        let motivo = match puerta::emparejar(intento, &identidad, &qr, &anterior, &nombre) {
            Ok((id, pc)) => return JString::from_str(env, format!("{id} {pc}")),
            Err(NoEntre::Fallo(e)) => return Err(fallo(e)),
            Err(NoEntre::Rechazado) => 1,
            Err(NoEntre::Tiempo) => 2,
            Err(NoEntre::Vencido) => 3,
            Err(NoEntre::OtroAntes) => 4,
            Err(NoEntre::SinGuardar) => 5,
            Err(NoEntre::Corte) => 6,
            Err(NoEntre::Cancelado) => 7,
        };
        JString::from_str(env, format!("0 {motivo}"))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_pcGuardada<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::pc_guardada(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlMirar<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    que: jint,
    baile: jboolean,
    programa: jint,
) {
    puerta::control_mirar(id, que, baile, programa);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlMandar<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    programa: jint,
    orden: jint,
) {
    puerta::control_mandar(id, programa, orden);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlSaltar<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    programa: jint,
    ms: jlong,
) {
    puerta::control_saltar(id, programa, ms);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlMover<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    programa: jint,
    valor: jint,
) {
    puerta::control_mover(id, programa, valor);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_control<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::control(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Lo que dice de sí un archivo de fuente; vacío, no sirve.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_leerFuente<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    datos: JByteArray<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let datos = env.convert_byte_array(&datos)?;
        JString::from_str(env, letra::en_renglones(&datos))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_enLlamada<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    modo: jint,
    foco: jint,
    venia: jboolean,
    desde_ms: jlong,
) -> jint {
    llamada::en_numeros(modo, foco, venia, desde_ms)
}

/// `null` si esa carátula no está.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlCaratula<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    numero: jint,
) -> JByteArray<'a> {
    env.with_env(|env| -> Result<_, Error> {
        match puerta::control_caratula(id, numero) {
            Some(imagen) => env.byte_array_from_slice(&imagen),
            None => Ok(JByteArray::default()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_controlBaile<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> jlong {
    puerta::control_baile(id)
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
pub extern "system" fn Java_pe_rustwaves_Nativo_enviarMusica<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    pcm: JShortArray<'a>,
) -> jboolean {
    env.with_env(|env| -> Result<_, Error> {
        let mut trama = [0i16; MUESTRAS_MUSICA];
        if pcm.len(env)? != trama.len() {
            return Ok(false);
        }
        pcm.get_region(env, 0, &mut trama)?;
        Ok(puerta::enviar_musica(id, &trama))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_avisarEnvio<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    enviando: jboolean,
    fuente: JString<'a>,
    hay_negada: jboolean,
    negada: JString<'a>,
) {
    env.with_env(|env| -> Result<_, Error> {
        let negada = negada.try_to_string(env)?;
        puerta::avisar_envio(id, enviando, &fuente.try_to_string(env)?, hay_negada.then_some(negada.as_str()));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_sabeRecibir<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::sabe_recibir(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_recibe<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::recibe(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_volumenEnvio<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    anotado: jint,
    salida_anotada: jint,
    actual: jint,
    salida: jint,
    quiero: jboolean,
    teclas: jboolean,
    su_silencio: jboolean,
) -> jint {
    envio::volumen(anotado, salida_anotada, actual, salida, quiero, teclas, su_silencio)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_teclaVolumen<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    reposo: jint,
    actual: jint,
    antes: jint,
    ahora: jint,
    salida: jint,
    salida_callada: jint,
    salida_ms: jlong,
) -> jint {
    envio::tecla(reposo, actual, antes, ahora, salida, salida_callada, salida_ms)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_sabeVolumen<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::sabe_volumen(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_moverVolumen<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    pasos: jint,
) {
    puerta::mover_volumen(id, pasos);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_vigilarCaptura<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    estado: jint,
    oido: jint,
    hay_medios: jboolean,
    callado: jboolean,
    todo: jboolean,
) -> jint {
    envio::vigilar(estado, oido, hay_medios, callado, todo)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_estado<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::estado(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_buscar<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::buscar(id);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_pararBusqueda<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::parar_busqueda(id);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_busqueda<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::busqueda(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_volvioLaRed<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::volvio_la_red(id);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_callada<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jlong {
    puerta::callada(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_dePc<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::de_pc(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_motivo<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    antes: JString<'a>,
    ahora: JString<'a>,
    de_pc: JString<'a>,
    corte_ms: jlong,
    medido: jboolean,
    debil: jboolean,
    volvio_ms: jlong,
) -> jlong {
    env.with_env(|env| -> Result<_, Error> {
        let (antes, ahora) = (antes.try_to_string(env)?, ahora.try_to_string(env)?);
        let de_pc = de_pc.try_to_string(env)?;
        Ok(motivo::en_numeros(&antes, &ahora, &de_pc, corte_ms, medido, debil, volvio_ms))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_nombrePc<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::nombre_pc(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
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
pub extern "system" fn Java_pe_rustwaves_Nativo_avisarBaterias<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    numeros: JIntArray<'a>,
    nombres: JObjectArray<'a, JString<'a>>,
) {
    env.with_env(|env| -> Result<_, Error> {
        let mut cuentas = vec![0; numeros.len(env)?];
        numeros.get_region(env, 0, &mut cuentas)?;
        let mut textos = Vec::new();
        for i in 0..nombres.len(env)? {
            textos.push(nombres.get_element(env, i)?.try_to_string(env)?);
        }
        puerta::avisar_baterias(id, &cuentas, &textos);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_faltaDeCarga<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    tiempos: JLongArray<'a>,
    cargas: JIntArray<'a>,
    ahora: jlong,
) -> jint {
    env.with_env(|env| -> Result<_, Error> {
        let (mut cuando, mut cuanto) = (vec![0; tiempos.len(env)?], vec![0; cargas.len(env)?]);
        tiempos.get_region(env, 0, &mut cuando)?;
        cargas.get_region(env, 0, &mut cuanto)?;
        Ok(carga::falta_de_carga(&cuando, &cuanto, ahora))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_estucheDeSamsung<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    datos: JByteArray<'a>,
) -> jint {
    env.with_env(|env| -> Result<_, Error> { Ok(carga::estuche_de_samsung(&env.convert_byte_array(&datos)?)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_bateriaPc<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::bateria_pc(id)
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
pub extern "system" fn Java_pe_rustwaves_Nativo_android<'a>(_: EnvUnowned<'a>, _: JObject<'a>, version: jint) {
    puerta::android(version);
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
    ajustes: jlong,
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
pub extern "system" fn Java_pe_rustwaves_Nativo_sabeParlante<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) -> jint {
    puerta::sabe_parlante(id)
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

// --- Buscar versiones: Kotlin baja los bytes y pinta. ---

/// Lee un texto de Kotlin, hace algo con él y le devuelve otro.
fn con_texto<'a>(mut env: EnvUnowned<'a>, texto: JString<'a>, hacer: impl FnOnce(&str) -> String) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, hacer(&texto.try_to_string(env)?)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_direccionVersion<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, novedad::direccion()) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_tocaBuscar<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
    ahora: jlong,
) -> jboolean {
    env.with_env(|env| -> Result<_, Error> {
        Ok(novedades::toca(&memoria.try_to_string(env)?, ahora.try_into().unwrap_or(0)))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_resumenVersion<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
) -> JString<'a> {
    con_texto(env, memoria, novedades::resumen)
}

/// `texto` es `null` si la descarga no llegó.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_buscado<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
    texto: JByteArray<'a>,
    ahora: jlong,
    a_mano: jboolean,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let texto = if texto.is_null() { None } else { Some(env.convert_byte_array(&texto)?) };
        let memoria = memoria.try_to_string(env)?;
        let salida = novedades::buscado(&memoria, texto.as_deref(), ahora.try_into().unwrap_or(0), a_mano);
        JString::from_str(env, salida)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_recordado<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
    texto: JByteArray<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let texto = env.convert_byte_array(&texto)?;
        let memoria = memoria.try_to_string(env)?;
        JString::from_str(env, novedades::recordado(&memoria, &texto))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_direccionApk<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    version: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let direccion = novedades::direccion_apk(&version.try_to_string(env)?);
        JString::from_str(env, direccion)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_comprobarApk<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    ruta: JString<'a>,
    texto: JByteArray<'a>,
) -> jboolean {
    env.with_env(|env| -> Result<_, Error> {
        let texto = env.convert_byte_array(&texto)?;
        Ok(novedades::comprobar_apk(std::path::Path::new(&ruta.try_to_string(env)?), &texto))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_omitirVersion<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
) -> JString<'a> {
    con_texto(env, memoria, novedades::omitir)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_buscarSola<'a>(
    env: EnvUnowned<'a>,
    _: JObject<'a>,
    memoria: JString<'a>,
    sola: jboolean,
) -> JString<'a> {
    con_texto(env, memoria, |m| novedades::automatica(m, sola))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_versionPc<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> { JString::from_str(env, puerta::version_pc(id)) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedecePermiso<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    puede: jboolean,
) {
    puerta::obedece_permiso(id, puede);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceSuena<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    que: jint,
    botones: jboolean,
) {
    puerta::obedece_suena(id, que, botones);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceCancion<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    programa: JString<'a>,
    titulo: JString<'a>,
    artista: JString<'a>,
    dura: jlong,
    va: jlong,
) {
    env.with_env(|env| -> Result<_, Error> {
        let (titulo, artista) = (titulo.try_to_string(env)?, artista.try_to_string(env)?);
        puerta::obedece_cancion(id, programa.try_to_string(env)?, titulo, artista, dura, va);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceAparato<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    pasos: jint,
    ondas: jboolean,
) {
    puerta::obedece_aparato(id, pasos, ondas);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceMide<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> jboolean {
    puerta::obedece_mide(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceOnda<'a>(
    mut env: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    onda: JByteArray<'a>,
    milihercios: jint,
) {
    env.with_env(|env| -> Result<_, Error> {
        puerta::obedece_onda(id, &env.convert_byte_array(&onda)?, milihercios);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceVolumen<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    valor: jint,
    mudo: jboolean,
) {
    puerta::obedece_volumen(id, valor, mudo);
}

/// Bloquea su hilo hasta medio segundo.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceEsperar<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
) -> jlong {
    puerta::obedece_esperar(id)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceVale<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    encargo: jlong,
) -> jboolean {
    puerta::obedece_vale(id, encargo)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_obedeceResultado<'a>(
    _: EnvUnowned<'a>,
    _: JObject<'a>,
    id: jlong,
    encargo: jlong,
    hecho: jboolean,
) {
    puerta::obedece_resultado(id, encargo, hecho);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_rustwaves_Nativo_cerrar<'a>(_: EnvUnowned<'a>, _: JObject<'a>, id: jlong) {
    puerta::cerrar(id);
}
