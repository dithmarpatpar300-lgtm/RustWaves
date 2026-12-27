//! Los clientes abiertos, por número: a Kotlin nunca le llega un puntero.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use audio::MUESTRAS_MUSICA;
use audio::bandas::Bandas;
use enlace::Error;
use enlace::aparatos::{Aparato, Bateria, Estuche, Falta, MAX_FALTA};
use enlace::control::{Mira, Orden};
use enlace::estado::{CAP_CONTROL, CAP_PARLANTE, Clase, Escucha, Mic, Modo};
use enlace::identidad::Identidad;
use enlace::voz::Voz;
use novedad::Version;

use crate::cliente::{Busqueda, Cliente, Estado, PcGuardada};

/// Lo que responde `estado` para un número que no existe.
pub const SIN_CLIENTE: i32 = -1;

/// La primera versión de la PC que sabe de control.
const CON_CONTROL: Version = Version { mayor: 0, menor: 6, parche: 0 };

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

/// Devuelve el número del cliente y la PC para guardar. `anterior`: lo que ya
/// estaba guardado, o vacío.
pub fn emparejar(identidad: &[u8], qr: &str, anterior: &str) -> Result<(i64, String), Error> {
    let anterior = PcGuardada::de_texto(anterior).ok();
    let (cliente, pc) = Cliente::emparejar(Identidad::de_bytes(identidad)?, qr, anterior)?;
    Ok((guardar(cliente), pc.a_texto()))
}

/// Lo que hay que guardar ahora de su PC; vacío si el número no existe.
pub fn pc_guardada(id: i64) -> String {
    cliente(id).map(|c| c.guardada().a_texto()).unwrap_or_default()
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

/// Lo que suena en el celular. `false` si el número no existe o la trama no
/// mide 10 ms.
pub fn enviar_musica(id: i64, pcm: &[i16]) -> bool {
    let (Some(cliente), Ok(trama)) = (cliente(id), <&[i16; MUESTRAS_MUSICA]>::try_from(pcm)) else {
        return false;
    };
    cliente.enviar_musica(trama);
    true
}

/// `negada`: la app que no deja copiar (vacío, no se sabe cuál).
pub fn avisar_envio(id: i64, enviando: bool, fuente: &str, negada: Option<&str>) {
    if let Some(cliente) = cliente(id) {
        cliente.avisar_envio(enviando, fuente, negada);
    }
}

/// -1 si la PC no ha dicho qué es; 0, no sabe tocar lo del celular; 1, sí.
pub fn sabe_recibir(id: i64) -> i32 {
    cliente(id).map_or(-1, |c| c.sabe_recibir())
}

/// Bit 0, la PC está sonando lo del celular; bit 1, pide parar.
pub fn recibe(id: i64) -> i32 {
    cliente(id).map_or(0, |c| c.recibe())
}

/// Si la PC deja que el celular mueva su volumen: -1 no ha dicho qué es; 0, no;
/// 1, sí.
pub fn sabe_volumen(id: i64) -> i32 {
    cliente(id).map_or(-1, |c| c.sabe_volumen())
}

pub fn mover_volumen(id: i64, pasos: i32) {
    if let Some(cliente) = cliente(id) {
        cliente.mover_volumen(pasos);
    }
}

/// El mismo orden que en Kotlin (`Nativo`).
/// Qué Android corre este celular.
pub fn android(version: i32) {
    crate::cliente::ANDROID.store(version.try_into().unwrap_or(0), Ordering::Relaxed);
}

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

/// Busca la PC ya. Con la conexión sana no hace nada.
pub fn buscar(id: i64) {
    if let Some(cliente) = cliente(id) {
        cliente.buscar();
    }
}

pub fn parar_busqueda(id: i64) {
    if let Some(cliente) = cliente(id) {
        cliente.parar_busqueda();
    }
}

/// 0, nada que contar; 1, buscando por un toque; 2, el toque terminó sin
/// encontrarla.
pub fn busqueda(id: i64) -> i32 {
    match cliente(id).map(|c| c.busqueda()) {
        None | Some(Busqueda::Nada) => 0,
        Some(Busqueda::Buscando) => 1,
        Some(Busqueda::SinExito) => 2,
    }
}

/// Otra búsqueda sola, si no hay sesión y se sabe el nombre.
pub fn volvio_la_red(id: i64) {
    if let Some(cliente) = cliente(id) {
        cliente.volvio_la_red();
    }
}

/// Cuántos milisegundos hace que no se oye a la PC.
pub fn callada(id: i64) -> i64 {
    cliente(id).map_or(0, |c| c.callada().as_millis() as i64)
}

/// «encendida duró hace», en segundos (`-1 -1` si no durmió); vacío si la PC de
/// esta conexión aún no lo dijo.
pub fn de_pc(id: i64) -> String {
    match cliente(id).and_then(|c| c.de_pc()) {
        None => String::new(),
        Some((encendida, None)) => format!("{encendida} -1 -1"),
        Some((encendida, Some((duro, hace)))) => format!("{encendida} {duro} {hace}"),
    }
}

/// El nombre de la PC en la red; vacío si no se sabe.
pub fn nombre_pc(id: i64) -> String {
    cliente(id).map(|c| c.guardada().nombre().to_string()).unwrap_or_default()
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

/// Cuántos números lleva cada batería en [`avisar_baterias`].
const NUMEROS_BATERIA: usize = 8;

/// Las baterías de este celular y de sus aparatos. Por cada una, su nombre y
/// ocho números: clase ([`Aparato`]), carga, si está cargando, los minutos que
/// faltan y si son una estimación, la carga del estuche y si está cargando, y
/// hace cuántos minutos se supo. Lo que no puede ser es que no hay dato; si los
/// largos no cuadran, no hay ninguna.
pub fn avisar_baterias(id: i64, numeros: &[i32], nombres: &[String]) {
    let Some(cliente) = cliente(id) else {
        return;
    };
    let (cada, sobra) = numeros.as_chunks::<NUMEROS_BATERIA>();
    let cuadran = sobra.is_empty() && cada.len() == nombres.len();
    let baterias = cada.iter().zip(nombres).filter(|_| cuadran).map(|(n, nombre)| de_numeros(n, nombre));
    // La propia sin carga no dice nada.
    cliente.avisar_baterias(baterias.filter(|b| b.aparato != Aparato::Equipo || b.carga.is_some()).collect());
}

fn de_numeros(numeros: &[i32; NUMEROS_BATERIA], nombre: &str) -> Bateria {
    let [clase, carga, cargando, minutos, estimado, estuche, estuche_cargando, hace] = *numeros;
    let sabida = |carga: i32| u8::try_from(carga).ok().filter(|c| *c <= 100);
    let minutos = u16::try_from(minutos).ok().filter(|m| (1..=MAX_FALTA).contains(m));
    Bateria {
        aparato: u8::try_from(clase).map_or(Aparato::Otro, Aparato::de),
        carga: sabida(carga),
        cargando: cargando == 1,
        falta: minutos.filter(|_| cargando == 1).map(|minutos| Falta { minutos, estimado: estimado == 1 }),
        estuche: sabida(estuche).map(|carga| Estuche { carga, cargando: estuche_cargando == 1 }),
        hace: hace.clamp(0, i32::from(u16::MAX)) as u16,
        nombre: nombre.into(),
    }
}

/// La batería de la PC: -1 sin dato; si no, la carga en los bits 0-7 y, en el
/// 8, si está cargando.
pub fn bateria_pc(id: i64) -> i32 {
    cliente(id).and_then(|c| c.bateria_pc()).map_or(-1, |(carga, cargando)| i32::from(carga) | i32::from(cargando) << 8)
}

/// Lo que dice la PC, en un número: bits 0-3, el modo (0 en vivo, 1
/// silenciado, 2 prueba); 4-7, la señal (0 a 3); 8, si suena en las
/// aplicaciones; 9, si ya lo dijo; 10, si sabe limpiar la voz y acercarla; desde
/// el 16, los ajustes empaquetados ([`Voz::empacar_todo`]).
/// 0 si no hay cliente o aún no lo dijo.
pub fn pc(id: i64) -> i64 {
    let Some((pc, mejora)) = cliente(id).and_then(|c| Some((c.pc()?, c.mejora()))) else {
        return 0;
    };
    let modo = match pc.modo {
        Modo::Vivo => 0,
        Modo::Silenciado => 1,
        Modo::Prueba => 2,
    };
    let apps = i64::from(pc.escucha == Escucha::Apps);
    let ajustes = pc.ajustes.empacar_todo().cast_signed();
    modo | i64::from(pc.senal) << 4 | apps << 8 | 1 << 9 | i64::from(mejora) << 10 | ajustes << 16
}

/// Pide cambiar los `campos` de los ajustes empaquetados. Lo imposible se
/// ignora.
pub fn pedir(id: i64, campos: i32, ajustes: i64) {
    let voz = Voz::desempacar_todo(ajustes.cast_unsigned());
    if let (Some(cliente), Ok(campos), Some(voz)) = (cliente(id), u16::try_from(campos), voz) {
        cliente.pedir(campos, voz);
    }
}

pub fn calidad(id: i64, bits: i32) {
    if let Some(cliente) = cliente(id) {
        cliente.calidad(bits);
    }
}

pub fn oir(id: i64, quiere: bool) {
    if let Some(cliente) = cliente(id) {
        cliente.oir(quiere);
    }
}

/// Lo que la PC dice saber del parlante: -1, no ha dicho qué es (o es 0.4.0 o
/// anterior); 0, no lo tiene; 1, lo tiene.
pub fn sabe_parlante(id: i64) -> i32 {
    let equipo = cliente(id).and_then(|c| c.equipo());
    equipo.map_or(-1, |e| i32::from(e.capacidades & CAP_PARLANTE != 0))
}

/// La versión de la PC, o vacío si no la ha dicho (sin conexión, o 0.4.0 o
/// anterior).
pub fn version_pc(id: i64) -> String {
    cliente(id).and_then(|c| c.equipo()).map(|e| e.version.to_string()).unwrap_or_default()
}

/// -1 si la PC no ha dicho que sepa mandar su sonido; 0, apagado; 1, suena.
pub fn parlante(id: i64) -> i32 {
    cliente(id).and_then(|c| c.parlante()).map_or(-1, i32::from)
}

/// -1 si la PC no ha dicho que sepa callarse; 0, suena en los dos; 1, solo aquí.
pub fn solo_celular(id: i64) -> i32 {
    cliente(id).and_then(|c| c.solo_celular()).map_or(-1, i32::from)
}

pub fn callar(id: i64, quiere: bool) {
    if let Some(cliente) = cliente(id) {
        cliente.callar(quiere);
    }
}

/// Vacío si la PC no ha dicho que sepa mandar «Por app». Si no: en la primera
/// línea 1 o 0 (si manda «Por app») y luego, por cada app, `id`, 1 o 0 (si se
/// manda) y su nombre, separados por tabuladores (un nombre no los lleva).
pub fn apps(id: i64) -> String {
    let Some((por_app, apps)) = cliente(id).and_then(|c| c.apps()) else {
        return String::new();
    };
    let mut texto = u8::from(por_app).to_string();
    for app in apps {
        texto.push_str(&format!("\n{}\t{}\t{}", app.id, u8::from(app.elegida), app.nombre));
    }
    texto
}

/// `ids`: los de las apps que se quieren, separados por comas.
pub fn elegir(id: i64, por_app: bool, ids: &str) {
    let ids: Vec<u16> = ids.split(',').filter_map(|n| n.parse().ok()).collect();
    if let Some(cliente) = cliente(id) {
        cliente.elegir(por_app, &ids);
    }
}

pub fn sonido(id: i64, salida: &mut [i16]) -> usize {
    cliente(id).map_or(0, |c| c.sonido(salida))
}

// Los filtros recuerdan lo anterior: uno para la voz y otro para la música.
static VOZ_MEDIDA: LazyLock<Mutex<Bandas>> = LazyLock::new(Default::default);
static MUSICA_MEDIDA: LazyLock<Mutex<Bandas>> = LazyLock::new(Default::default);

/// La voz que sale, para dibujarla, en bytes (el de más abajo primero): las
/// alturas de graves, medios y agudos, de 0 a 255, y los ritmos de cada uno, en
/// sextos de vaivén por segundo.
pub fn onda_voz(pcm: &[i16]) -> i64 {
    empacar(&VOZ_MEDIDA, pcm.iter().map(|&m| f32::from(m) / 32_768.0))
}

/// Lo mismo de la música de la PC, que viene en dos lados entrelazados.
pub fn onda_pc(pcm: &[i16]) -> i64 {
    let parejas = pcm.as_chunks::<2>().0.iter();
    empacar(&MUSICA_MEDIDA, parejas.map(|&[i, d]| (f32::from(i) + f32::from(d)) / 65_536.0))
}

fn empacar(bandas: &Mutex<Bandas>, muestras: impl Iterator<Item = f32>) -> i64 {
    let mut bandas = bandas.lock().unwrap_or_else(|e| e.into_inner());
    let [graves, medios, agudos] = bandas.medir(muestras).map(|n| n * 255.0);
    let [grave, medio, agudo] = bandas.ritmos().map(|r| r * 6.0);
    let bytes = [graves, medios, agudos, grave, medio, agudo, 0.0, 0.0];
    i64::from_le_bytes(bytes.map(|v| v.round() as u8))
}

/// `que`: 0 nada, 1 la barra, 2 la hoja. `programa`: -1, el que ya estaba; 0, el
/// que diga la PC; desde 1, ese. Lo imposible se ignora, aquí y en los dos
/// siguientes.
pub fn control_mirar(id: i64, que: i32, baile: bool, programa: i32) {
    let que = match que {
        0 => Mira::Nada,
        1 => Mira::Barra,
        2 => Mira::Hoja,
        _ => return,
    };
    // -1: el que ya estaba elegido.
    let Ok(programa) = (programa != -1).then(|| u16::try_from(programa)).transpose() else {
        return;
    };
    if let Some(cliente) = cliente(id) {
        cliente.mirar(que, baile, programa);
    }
}

/// `orden`: 0 pausar, 1 seguir, 2 anterior, 3 siguiente.
pub fn control_mandar(id: i64, programa: i32, orden: i32) {
    let orden = match orden {
        0 => Orden::Pausar,
        1 => Orden::Seguir,
        2 => Orden::Anterior,
        3 => Orden::Siguiente,
        _ => return,
    };
    if let (Some(cliente), Ok(programa)) = (cliente(id), u16::try_from(programa)) {
        cliente.mandar(programa, orden);
    }
}

/// Lleva la canción de ese programa a `ms`.
pub fn control_saltar(id: i64, programa: i32, ms: i64) {
    if let (Some(cliente), Ok(programa), Ok(ms)) = (cliente(id), u16::try_from(programa), u32::try_from(ms)) {
        cliente.mandar(programa, Orden::IrA(ms));
    }
}

/// `programa`: 0, toda la PC. `valor`: de 0 a 100.
pub fn control_mover(id: i64, programa: i32, valor: i32) {
    if let (Some(cliente), Ok(programa), Ok(valor)) = (cliente(id), u16::try_from(programa), u8::try_from(valor)) {
        cliente.mover(programa, valor);
    }
}

/// Todo lo que la pantalla enseña del control, una línea por cosa y los campos
/// separados por tabuladores. El formato está en `Nativo.kt`. Vacío sin conexión.
pub fn control(id: i64) -> String {
    let Some(cliente) = cliente(id) else {
        return String::new();
    };
    let Some(visto) = cliente.control() else {
        return String::new();
    };
    let equipo = cliente.equipo();
    let sabe = equipo.map_or(-1, |e| i32::from(e.capacidades & CAP_CONTROL != 0));
    // La versión delata a una PC anterior; el sistema no viaja, así que de una
    // nueva que no sabe (Linux, por ejemplo) no se sabe el porqué.
    let anterior = equipo.is_some_and(|e| e.capacidades & CAP_CONTROL == 0 && e.version < CON_CONTROL);
    let motivo = if anterior { 1 } else { -1 };
    let puede = visto.puede.map_or(-1, i32::from);
    let (orden, n) = visto.orden;
    let mut texto = format!("{sabe}\t{motivo}\t{puede}\t{}\t{n}", orden as u8);
    let si = u8::from;
    if let Some(m) = visto.medio {
        texto.push_str(&format!(
            "\nmedio\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            m.id,
            si(m.suena),
            si(m.pausa),
            si(m.anterior),
            si(m.siguiente),
            si(m.salta),
            m.caratula,
            m.va,
            m.dura,
            m.programa,
            m.titulo,
            m.artista,
        ));
    }
    for f in visto.medios {
        texto.push_str(&format!("\nfuente\t{}\t{}\t{}\t{}", f.id, si(f.suena), f.programa, f.titulo));
    }
    if let Some(v) = visto.pc {
        texto.push_str(&format!("\npc\t{}\t{}\t{}", v.valor, si(v.mudo), si(visto.solo_celular)));
    }
    for p in visto.programas {
        let (v, en_celular) = (p.volumen, si(p.en_celular));
        texto.push_str(&format!("\nprograma\t{}\t{}\t{}\t{en_celular}\t{}", p.id, v.valor, si(v.mudo), p.nombre));
    }
    texto
}

/// La carátula de número `numero`, si es la que ha llegado.
pub fn control_caratula(id: i64, numero: i32) -> Option<Vec<u8>> {
    cliente(id)?.control_caratula(u16::try_from(numero).ok()?)
}

/// Las bandas de la PC, empaquetadas como en [`onda_pc`]; 0 si no llegan.
pub fn control_baile(id: i64) -> i64 {
    let Some([a, b, c, d, e, f]) = cliente(id).and_then(|c| c.control_baile()) else {
        return 0;
    };
    i64::from_le_bytes([a, b, c, d, e, f, 0, 0])
}

pub fn cerrar(id: i64) {
    // Se suelta fuera del cerrojo: cerrar espera a que salga el adiós.
    let cliente = clientes().remove(&id);
    drop(cliente);
}
