//! Enviar y recibir archivos, textos y enlaces, tal como lo llama Kotlin.
//!
//! Hay un [`Envios`] para todo el programa, fuera de los clientes: sobrevive a la
//! conexión, y quien espera aquí nunca retiene un cliente, así que cerrarlo corta
//! el envío sin aguardar a nadie. Los números de envío inventados o viejos no
//! hacen nada.
//!
//! Lo que se enseña sale en bytes con sus largos delante ([`ver`]): un nombre o un
//! texto ajeno puede llevar cualquier separador.

use std::io::{Read, Write};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use enlace::archivos::{Archivo, Oferta, RESPUESTA, Respuesta, Resultado};
use enlace::direccion::{Dicho, de_url, leer_texto};
use enlace::envios::{Aceptado, Envios, Fase, Final, NoSale, Pieza, Vista};
use enlace::sesion::Corte;
use enlace::tipo::{Donde, PorQue, Tipo, tipo};

use crate::PcGuardada;
use crate::puerta::{self, SIN_CLIENTE};

/// Lo que devuelve [`siguiente`] cuando no es un archivo.
pub const ESPERA: i32 = -1;
pub const FIN: i32 = -2;
/// En [`siguiente`]: ese archivo se recibe; sin él, se envía.
pub const ESCRIBIR: i32 = 1 << 8;
/// En [`presentar`]: que conteste la persona.
pub const PREGUNTAR: i32 = -1;
/// En [`guardado`]: Android no lo dejó crear.
pub const NO_LO_DEJO: i32 = 5;

/// Lo que [`siguiente`] retiene su hilo si no pasa nada. Cualquier cambio lo despierta.
const PLAZO: Duration = Duration::from_secs(30);

static ENVIOS: LazyLock<Envios> = LazyLock::new(|| Envios::nuevo(avisar));

/// Cuántos cambios van; quien espera compara con el que vio.
static CAMBIOS: Mutex<i64> = Mutex::new(1);
static CAMBIO: Condvar = Condvar::new();

/// Los que recogió un hilo de Kotlin y aún no dice cómo quedaron.
static ACEPTADOS: Mutex<Vec<Aceptado>> = Mutex::new(Vec::new());

pub(crate) fn envios() -> &'static Envios {
    &ENVIOS
}

fn cerrojo<T>(dato: &'static Mutex<T>) -> MutexGuard<'static, T> {
    // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
    dato.lock().unwrap_or_else(|e| e.into_inner())
}

/// Despierta a quien esté en [`esperar`]. A veces corre en el hilo de la red.
pub(crate) fn avisar() {
    *cerrojo(&CAMBIOS) += 1;
    CAMBIO.notify_all();
}

/// Espera a que [`ver`] enseñe otra cosa que cuando se devolvió `visto` (0, la
/// primera vez), o a que se cierre ese cliente: entonces, [`SIN_CLIENTE`]. El
/// avance no cuenta como cambio. Mientras no pase nada no gasta nada.
pub fn esperar(id: i64, visto: i64) -> i64 {
    let mut van = cerrojo(&CAMBIOS);
    loop {
        // Con el cerrojo: quien cierra el cliente avisa después de quitarlo.
        if !puerta::existe(id) {
            return i64::from(SIN_CLIENTE);
        }
        if *van != visto {
            return *van;
        }
        van = CAMBIO.wait(van).unwrap_or_else(|e| e.into_inner());
    }
}

// ---- La persona ----

/// Si se recibe de esa PC, que va tal como se guarda. Antes de abrir su cliente:
/// después ya podría haber ofrecido algo. Sin decirlo, sí.
pub fn permitir(pc: &str, recibe: bool) {
    if let Ok(pc) = PcGuardada::de_texto(pc) {
        envios().permitir(pc.huella, recibe);
    }
}

fn no_sale(motivo: NoSale) -> i32 {
    match motivo {
        NoSale::SinConexion => 1,
        NoSale::NoSabe => 2,
        NoSale::Ocupado => 3,
        NoSale::NoValida => 4,
    }
}

/// 0, se puede enviar; 1, sin conexión, o la PC aún no dice qué es; 2, es de una
/// versión que no sabe; 3, hay otro envío, o un enlace o un texto a la vista.
pub fn puede(id: i64) -> i32 {
    match envios().puede_enviar() {
        Ok(()) => 0,
        // Recién conectada no es lo mismo que antigua.
        Err(NoSale::NoSabe) if !puerta::se_sabe_que_es(id) => no_sale(NoSale::SinConexion),
        Err(motivo) => no_sale(motivo),
    }
}

/// El número del envío, desde 1; si no sale, el porqué de [`puede`] en negativo, y
/// -4 si pasa de los topes o lleva algo que no se envía.
fn ofrecer(oferta: Oferta) -> i32 {
    envios().ofrecer(oferta).map_or_else(|motivo| -no_sale(motivo), a_numero)
}

fn a_numero(n: u32) -> i32 {
    // Harían falta dos mil millones de envíos sin cerrar la app.
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub fn ofrecer_archivos(nombres: Vec<String>, tamanos: &[i64]) -> i32 {
    let tamanos: Option<Vec<u64>> = tamanos.iter().map(|&t| u64::try_from(t).ok()).collect();
    match tamanos {
        Some(tamanos) if tamanos.len() == nombres.len() => {
            let archivos = nombres.into_iter().zip(tamanos);
            ofrecer(Oferta::Archivos(archivos.map(|(nombre, tamano)| Archivo { nombre, tamano }).collect()))
        }
        _ => -no_sale(NoSale::NoValida),
    }
}

/// Si todo el texto es un enlace, va como enlace, salvo que sea privado: la PC lo
/// tiene que tapar.
pub fn ofrecer_texto(texto: String, privado: bool) -> i32 {
    match leer_texto(&texto) {
        Dicho::Enlace(d) | Dicho::Raro(d) if !privado => ofrecer(Oferta::Enlace(d.entera().into())),
        _ => ofrecer(Oferta::Texto { texto, privado }),
    }
}

/// `aceptados`: cuáles de la lista; `None` lo rechaza. Los que no pasan se apagan
/// en Rust otra vez.
pub fn contestar(n: i32, aceptados: Option<&[i32]>) {
    let bit = |i: &i32| u32::try_from(*i).ok().and_then(|i| 1u128.checked_shl(i)).unwrap_or(0);
    con(n, |n| envios().contestar(n, aceptados.map(|a| a.iter().map(bit).fold(0, |m, b| m | b))));
}

pub fn cancelar(n: i32) {
    con(n, |n| envios().cancelar(n));
}

/// La persona cerró la hoja de lo que ya acabó, o un enlace o un texto.
pub fn visto(n: i32) {
    con(n, |n| envios().visto(n));
}

fn con<T>(n: i32, hacer: impl FnOnce(u32) -> T) -> Option<T> {
    u32::try_from(n).ok().map(hacer)
}

/// Lo que se enseña del envío, como lo lee `VistaTraspaso.kt`; vacío si no hay.
pub fn ver() -> Vec<u8> {
    envios().ver().map(|v| empacar(&v)).unwrap_or_default()
}

/// Qué clase de archivo es, por su nombre, en números de `TipoTraspaso`.
pub fn tipo_de(nombre: &str) -> i32 {
    i32::from(numero_de_tipo(tipo(nombre, Donde::Android)))
}

/// Lo que se enseñaría de un texto antes de enviarlo: empieza por la clase, como
/// el contenido de [`ver`].
pub fn mirar_texto(texto: &str) -> Vec<u8> {
    let mut hoja = Hoja::default();
    let dicho = leer_texto(texto);
    hoja.byte(if matches!(dicho, Dicho::Texto(_)) { TEXTO } else { ENLACE });
    hoja.dicho(dicho, false);
    hoja.0
}

/// La dirección que guarda un `.url`; vacía si no la hay.
pub fn enlace_de_url(contenido: &[u8]) -> String {
    de_url(contenido).unwrap_or_default()
}

// ---- El hilo del disco ----

/// Tras `Mirando`: `no` es [`PREGUNTAR`] o el número de una respuesta
/// ([`Respuesta::codificar`]), con los segundos o los bytes que faltan en `dato`.
pub fn presentar(n: i32, no: i32, dato: i64) {
    let no = (no != PREGUNTAR).then(|| respuesta(no, dato).unwrap_or(Respuesta::NoValida));
    con(n, |n| envios().presentar(n, no, 0));
}

fn respuesta(codigo: i32, dato: i64) -> Option<Respuesta> {
    let mut bytes = [0; RESPUESTA];
    bytes[0] = u8::try_from(codigo).ok()?;
    bytes[1..9].copy_from_slice(&dato.max(0).to_be_bytes());
    Respuesta::leer(&bytes)
}

/// Bloquea su hilo hasta que haya algo que hacer: el índice de un archivo, con
/// [`ESCRIBIR`] si se recibe; [`ESPERA`], se vuelve a preguntar; [`FIN`], ya nada.
pub fn siguiente(n: i32) -> i32 {
    let Some(pieza) = con(n, |n| envios().siguiente(n, PLAZO)) else { return FIN };
    match pieza {
        Pieza::Espera => ESPERA,
        Pieza::Leer(i) => i as i32,
        Pieza::Escribir(aceptado) => {
            let i = aceptado.indice() as i32;
            cerrojo(&ACEPTADOS).push(aceptado);
            i | ESCRIBIR
        }
        Pieza::Fin => {
            // Lo que su hilo dejó sin decir es un fallo.
            cerrojo(&ACEPTADOS).retain(|a| a_numero(a.numero()) != n);
            FIN
        }
    }
}

/// Lee el archivo para enviarlo. Bloquea su hilo. `false`, no salió entero.
pub fn leer(n: i32, i: i32, de: &mut dyn Read) -> bool {
    let i = usize::try_from(i).unwrap_or(usize::MAX);
    con(n, |n| envios().leer_de(n, i, de)).unwrap_or(false)
}

/// No se pudo abrir para enviarlo.
pub fn no_se_leyo(n: i32, i: i32) {
    if let Ok(i) = usize::try_from(i) {
        con(n, |n| envios().no_se_leyo(n, i));
    }
}

fn recoger(n: i32, i: i32) -> Option<Aceptado> {
    let mut aceptados = cerrojo(&ACEPTADOS);
    let cual = aceptados.iter().position(|a| a_numero(a.numero()) == n && a.indice() as i32 == i)?;
    Some(aceptados.swap_remove(cual))
}

/// Escribe el archivo según llega. Bloquea su hilo. 0 si quedó entero; si no, el
/// número del resultado: hay que borrarlo y decirlo con [`guardado`].
pub fn escribir(n: i32, i: i32, en: &mut dyn Write) -> i32 {
    // Fuera del cerrojo: puede tardar lo que tarde en llegar.
    let Some(aceptado) = recoger(n, i) else { return Resultado::Fallo as i32 };
    let como = envios().escribir_en(&aceptado, en);
    cerrojo(&ACEPTADOS).push(aceptado);
    como.err().unwrap_or(Resultado::Guardado) as i32
}

/// Cómo quedó, en números de `ResultadoTraspaso`. 0, solo con el archivo ya en su sitio.
pub fn guardado(n: i32, i: i32, como: i32) {
    let como = match como {
        0 => Resultado::Guardado,
        NO_LO_DEJO => Resultado::NoLoDejo,
        6 => Resultado::NoSeLeyo,
        7 => Resultado::SinEspacio,
        // Lo demás no pasa en el celular.
        _ => Resultado::Fallo,
    };
    if let Some(aceptado) = recoger(n, i) {
        envios().guardado(aceptado, como);
    }
}

// ---- Lo que se enseña, en bytes. El mismo orden que en `VistaTraspaso.kt`. ----

const ARCHIVOS: u8 = 1;
const TEXTO: u8 = 2;
const ENLACE: u8 = 3;
/// En lugar de un resultado: aún no se sabe.
const SIN_DECIR: u8 = 255;

#[derive(Default)]
struct Hoja(Vec<u8>);

impl Hoja {
    fn byte(&mut self, b: u8) {
        self.0.push(b);
    }

    fn numero(&mut self, n: i64) {
        self.0.extend(n.to_be_bytes());
    }

    /// Los bytes que mide, en dos, y sus bytes. Los de una oferta siempre caben; uno
    /// más largo solo puede venir de [`mirar_texto`], y ahí basta el principio.
    fn texto(&mut self, t: &str) {
        let t = &t[..t.floor_char_boundary(usize::from(u16::MAX))];
        self.0.extend((t.len() as u16).to_be_bytes());
        self.0.extend(t.as_bytes());
    }

    /// Un texto: si es privado y qué dice. Un enlace: si es raro, su dominio y entero.
    fn dicho(&mut self, dicho: Dicho, privado: bool) {
        let raro = matches!(dicho, Dicho::Raro(_));
        match dicho {
            Dicho::Texto(texto) => {
                self.byte(u8::from(privado));
                self.texto(&texto);
            }
            Dicho::Enlace(d) | Dicho::Raro(d) => {
                self.byte(u8::from(raro));
                self.texto(d.dominio());
                self.texto(d.entera());
            }
        }
    }
}

fn numero_de_tipo(tipo: Tipo) -> u8 {
    match tipo {
        Tipo::Programa => 0,
        Tipo::App => 1,
        Tipo::DeOtroSistema => 2,
        Tipo::Macros => 3,
        Tipo::Comprimido => 4,
        Tipo::Foto => 5,
        Tipo::Video => 6,
        Tipo::Musica => 7,
        Tipo::Pdf => 8,
        Tipo::Documento => 9,
        Tipo::Desconocido => 10,
        Tipo::NoPasa(PorQue::AccesoDirecto) => 11,
        Tipo::NoPasa(PorQue::EsEnlace) => 12,
        Tipo::NoPasa(PorQue::EsteTipo) => 13,
    }
}

/// Con números de Java: enteros con el byte más alto delante.
///
/// ```text
/// n i32 · sale u8 · lento u8 · clase u8 · fase u8 · índice u8
/// final u8 · respuesta u8 · dato i64 (segundos o bytes que faltan, o por qué se cortó)
/// van i64 · total i64 · por segundo i64 · quedan i64 (segundos; -1, no se sabe)
/// archivos: cuántos u8 y, por cada uno, tamaño i64 · tipo u8 · señas u8 (1 no pasa,
///           2 aceptado, 4 fuerte) · resultado u8 · nombre
/// ```
fn empacar(v: &Vista) -> Vec<u8> {
    let mut hoja = Hoja(a_numero(v.n).to_be_bytes().to_vec());
    hoja.byte(u8::from(v.sale));
    hoja.byte(u8::from(v.lento));
    hoja.byte(match *v.oferta {
        Oferta::Archivos(_) => ARCHIVOS,
        Oferta::Texto { .. } => TEXTO,
        Oferta::Enlace(_) => ENLACE,
    });
    let (fase, indice) = match v.fase {
        Fase::Mirando => (0, 0),
        Fase::Preguntando => (1, 0),
        Fase::Esperando => (2, 0),
        Fase::Pasando(i) => (3, i),
        Fase::Guardando(i) => (4, i),
        Fase::ALaVista => (5, 0),
        Fase::Fin(_) => (6, 0),
    };
    hoja.byte(fase);
    hoja.byte(indice as u8);
    let (fin, contesto, dato) = match v.fase {
        Fase::Fin(Final::Contesto(respuesta)) => {
            let dato = match respuesta {
                Respuesta::EnPausa(dato) | Respuesta::SinEspacio(dato) => i64::try_from(dato).unwrap_or(i64::MAX),
                _ => 0,
            };
            (1, respuesta.codificar()[0], dato)
        }
        Fase::Fin(Final::Cancelado { por_mi: true }) => (2, 0, 0),
        Fase::Fin(Final::Cancelado { por_mi: false }) => (3, 0, 0),
        Fase::Fin(Final::SinAvance) => (4, 0, 0),
        Fase::Fin(Final::Corte(corte)) => (5, 0, match corte {
            Some(Corte::Reemplazado) => 1,
            Some(Corte::Olvidado) => 2,
            Some(Corte::Salio) => 3,
            _ => 0,
        }),
        Fase::Fin(Final::Fallo) => (6, 0, 0),
        // Sin acabar no se mira.
        _ => (0, 0, 0),
    };
    hoja.byte(fin);
    hoja.byte(contesto);
    hoja.numero(dato);
    for cuanto in [v.van, v.total, v.por_segundo] {
        hoja.numero(i64::try_from(cuanto).unwrap_or(i64::MAX));
    }
    hoja.numero(v.queda.map_or(-1, |q| i64::try_from(q.as_secs()).unwrap_or(i64::MAX)));
    match &*v.oferta {
        Oferta::Archivos(archivos) => {
            hoja.byte(archivos.len() as u8);
            for (i, a) in archivos.iter().enumerate() {
                let tipo = tipo(&a.nombre, Donde::Android);
                let en = |mascara: u128| u8::from(mascara >> i & 1 == 1);
                hoja.numero(i64::try_from(a.tamano).unwrap_or(i64::MAX));
                hoja.byte(numero_de_tipo(tipo));
                hoja.byte(en(v.prohibidos) | en(v.aceptados) << 1 | u8::from(tipo.fuerte()) << 2);
                hoja.byte(v.resultados.get(i).copied().flatten().map_or(SIN_DECIR, |r| r as u8));
                hoja.texto(&a.nombre);
            }
        }
        // Un texto con forma de enlace sigue siendo un texto.
        Oferta::Texto { texto, privado } => hoja.dicho(Dicho::Texto(texto.clone()), *privado),
        Oferta::Enlace(enlace) => match leer_texto(enlace) {
            // No pasa: así sale de `Oferta::leer` y de [`ofrecer_texto`]. Sin «Abrir», por si acaso.
            Dicho::Texto(texto) => {
                hoja.byte(1);
                hoja.texto(&texto);
                hoja.texto(&texto);
            }
            dicho => hoja.dicho(dicho, false),
        },
    }
    hoja.0
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use enlace::identidad::Huella;

    use super::*;

    fn vista(oferta: Oferta, fase: Fase) -> Vista {
        Vista {
            n: 7,
            par: Huella([0; 32]),
            sale: false,
            oferta: Arc::new(oferta),
            prohibidos: 0,
            aceptados: 0,
            fase,
            resultados: Vec::new(),
            van: 0,
            total: 0,
            por_segundo: 0,
            lento: false,
            queda: None,
        }
    }

    fn en_letras(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Los mismos bytes están en `VistaTraspasoPrueba.kt`: si cambia uno, cambian los dos.
    #[test]
    fn los_bytes_que_lee_kotlin() {
        let archivo = |nombre: &str, tamano| Archivo { nombre: nombre.into(), tamano };
        let lista = vec![archivo("a\tñ\n.jpg", 258), archivo("juego.apk", 0), archivo("x.lnk", 1)];
        let v = Vista {
            sale: true,
            lento: true,
            prohibidos: 0b100,
            aceptados: 0b011,
            resultados: vec![Some(Resultado::Guardado), None, Some(Resultado::NoPermitido)],
            van: 258,
            total: 300,
            por_segundo: 21,
            queda: Some(Duration::from_secs(2)),
            ..vista(Oferta::Archivos(lista), Fase::Pasando(1))
        };
        let cabeza = "00000007" .to_string() + "01" + "01" + "01" + "03" + "01" + "00" + "00" + "0000000000000000";
        let cuentas = "0000000000000102" .to_string() + "000000000000012c" + "0000000000000015" + "0000000000000002";
        let archivos = "03".to_string()
            + "0000000000000102" + "05" + "02" + "00" + "0009" + "6109c3b10a2e6a7067"
            + "0000000000000000" + "01" + "06" + "ff" + "0009" + "6a7565676f2e61706b"
            + "0000000000000001" + "0b" + "01" + "02" + "0005" + "782e6c6e6b";
        assert_eq!(en_letras(&empacar(&v)), cabeza + &cuentas + &archivos);

        let fin = Fase::Fin(Final::Contesto(Respuesta::SinEspacio(258)));
        let texto = vista(Oferta::Texto { texto: "ñ".into(), privado: true }, fin);
        let sin_cuentas = "000000000000000000000000000000000000000000000000ffffffffffffffff";
        let cabeza = "00000007" .to_string() + "00" + "00" + "02" + "06" + "00" + "01" + "07" + "0000000000000102";
        assert_eq!(en_letras(&empacar(&texto)), cabeza + sin_cuentas + "01" + "0002" + "c3b1");

        let enlace = vista(Oferta::Enlace("https://a.pe/b".into()), Fase::ALaVista);
        let cabeza = "00000007" .to_string() + "00" + "00" + "03" + "05" + "00" + "00" + "00" + "0000000000000000";
        let suyo = "00".to_string() + "0004" + "612e7065" + "000e" + "68747470733a2f2f612e70652f62";
        assert_eq!(en_letras(&empacar(&enlace)), cabeza + sin_cuentas + &suyo);
    }

    #[test]
    fn un_texto_se_mira_antes_de_enviarlo() {
        assert_eq!(en_letras(&mirar_texto("hola")), "02000004686f6c61");
        assert_eq!(en_letras(&mirar_texto(" HTTP://A.pe ")), "03000004612e7065000b687474703a2f2f612e7065");
        let largo = mirar_texto(&"ñ".repeat(100_000));
        assert_eq!(largo.len(), 4 + 65_534, "media letra no sale");
    }

    #[test]
    fn todas_las_respuestas_se_pueden_decir() {
        assert_eq!(respuesta(7, 258), Some(Respuesta::SinEspacio(258)));
        assert_eq!(respuesta(7, -1), Some(Respuesta::SinEspacio(0)));
        assert_eq!(respuesta(8, 0), Some(Respuesta::NoALaVista));
        assert_eq!((respuesta(-3, 0), respuesta(99, 0), respuesta(256, 0)), (None, None, None));
    }
}
