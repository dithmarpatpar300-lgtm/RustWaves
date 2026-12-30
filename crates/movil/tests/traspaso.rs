//! Enviar y recibir de punta a punta: el celular, por la puerta que usa Kotlin,
//! contra una PC hecha con la sesión y los envíos de verdad en 127.0.0.1. Donde
//! Android da descriptores, aquí hay archivos temporales.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use enlace::archivos::{Archivo, Oferta, Respuesta, Resultado};
use enlace::confianza::Confianza;
use enlace::envios::{Envios, Fase, Final, NoSale, Pieza, Vista};
use enlace::estado::{CAP_ENVIAR, Equipo, Mensaje};
use enlace::identidad::Identidad;
use enlace::sesion::{Servidor, Sesion};
use novedad::Version;
use rustwaves::{puerta, traspaso};
use tokio::runtime::Runtime;
use tokio::sync::Notify;

#[path = "../../enlace/tests/comun/emparejar.rs"]
mod emparejar;
#[path = "comun/puerta.rs"]
mod por_la_puerta;

const PLAZO: Duration = Duration::from_secs(10);
/// Los números que lee Kotlin en la cabeza de la vista: dónde están y qué valen.
const FASE: usize = 7;
const FINAL: usize = 9;
const CONTESTO: usize = 10;
const VAN: usize = 19;
const MIRANDO: u8 = 0;
const PREGUNTANDO: u8 = 1;
const PASANDO: u8 = 3;
const A_LA_VISTA: u8 = 5;
const FIN: u8 = 6;

/// El celular tiene un solo sitio para los envíos: las pruebas van de una en una.
static UNA: Mutex<()> = Mutex::new(());

struct Pc {
    _entorno: Runtime,
    envios: Arc<Envios>,
    /// Suelta la conexión; el celular vuelve solo.
    corta: Arc<Notify>,
    carpeta: PathBuf,
    /// El celular, por su número.
    id: i64,
    _una: MutexGuard<'static, ()>,
}

impl Drop for Pc {
    fn drop(&mut self) {
        puerta::cerrar(self.id);
        if let Some(v) = vista() {
            traspaso::visto(v.n);
        }
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

/// Lleva la sesión como la PC: dice qué es y qué sabe, y atiende los envíos.
async fn llevar(sesion: Sesion, envios: Arc<Envios>, capacidades: u32) {
    let soy = Mensaje::Equipo(Equipo { version: Version { mayor: 0, menor: 7, parche: 0 }, capacidades, android: 0 });
    let lleva = envios.llevar(&sesion);
    let charla = async {
        loop {
            let _ = sesion.enviar(soy.codificar().into());
            match tokio::time::timeout(Duration::from_millis(100), sesion.recibir()).await {
                Ok(Ok(datos)) => {
                    if let Some(Mensaje::Equipo(equipo)) = Mensaje::leer(&datos) {
                        envios.equipo(equipo);
                    }
                }
                Ok(Err(_)) => return,
                Err(_) => {}
            }
        }
    };
    tokio::select! {
        () = lleva => {}
        () = charla => {}
    }
}

/// Un celular recién emparejado con ella.
fn pareja(nombre: &str, capacidades: u32) -> Pc {
    let una = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let carpeta = std::env::temp_dir().join(format!("rustwaves-traspaso-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&carpeta);
    std::fs::create_dir_all(&carpeta).unwrap();
    let entorno = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let servidor = {
        let _dentro = entorno.enter();
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap())
    };
    let envios = Arc::new(Envios::nuevo(|| ()));
    let corta = Arc::new(Notify::new());
    let qr = servidor.invitar().unwrap().to_texto();
    entorno.spawn({
        let (servidor, envios, corta) = (servidor.clone(), envios.clone(), corta.clone());
        async move {
            while let Ok(sesion) = servidor.aceptar().await {
                tokio::select! {
                    () = llevar(sesion, envios.clone(), capacidades) => {}
                    () = corta.notified() => {}
                }
            }
        }
    });
    let (id, _) = por_la_puerta::emparejar(&servidor, qr);
    hasta("la PC dice qué es", || !puerta::version_pc(id).is_empty());
    Pc { _entorno: entorno, envios, corta, carpeta, id, _una: una }
}

fn lista(nombre: &str) -> Pc {
    let pc = pareja(nombre, CAP_ENVIAR);
    hasta("los dos pueden enviar", || traspaso::puede(pc.id) == 0 && pc.envios.puede_enviar().is_ok());
    pc
}

fn hasta(que: &str, cumple: impl Fn() -> bool) {
    let limite = Instant::now() + PLAZO;
    while !cumple() {
        assert!(Instant::now() < limite, "no pasa: {que}");
        sleep(Duration::from_millis(2));
    }
}

/// Lo que se lee de los bytes de Kotlin.
struct Visto {
    n: i32,
    bytes: Vec<u8>,
}

fn vista() -> Option<Visto> {
    let bytes = traspaso::ver();
    let n = i32::from_be_bytes(*bytes.first_chunk()?);
    Some(Visto { n, bytes })
}

fn en_fase(fase: u8) -> Visto {
    hasta(&format!("el celular en {fase}"), || vista().is_some_and(|v| v.bytes[FASE] == fase));
    vista().unwrap()
}

/// En «pasando» puede no haber salido nada: aquí el disco ya está en ello.
fn ya_pasa_algo() {
    hasta("pasan bytes", || vista().is_some_and(|v| v.bytes[FASE] == PASANDO && v.bytes[VAN..VAN + 8] != [0; 8]));
}

fn en_pc(pc: &Pc, que: impl Fn(&Vista) -> bool) -> Vista {
    hasta("la PC llega", || pc.envios.ver().is_some_and(|v| que(&v)));
    pc.envios.ver().unwrap()
}

fn acaba_en_pc(pc: &Pc) -> (Final, Vista) {
    let v = en_pc(pc, |v| matches!(v.fase, Fase::Fin(_)));
    let Fase::Fin(fin) = v.fase else { unreachable!() };
    (fin, v)
}

/// Un archivo de verdad, con algo distinto en cada sitio.
fn crear(donde: &Path, nombre: &str, largo: usize) -> (PathBuf, Vec<u8>) {
    let datos: Vec<u8> = (0..largo).map(|i| (i * 7 % 251) as u8).collect();
    let ruta = donde.join(nombre);
    std::fs::write(&ruta, &datos).unwrap();
    (ruta, datos)
}

/// El hilo de `Traspaso.kt`: lee de `de` y escribe en `carpeta`. Devuelve cómo
/// salió cada uno.
fn trabaja(n: i32, de: Vec<PathBuf>, carpeta: PathBuf) -> JoinHandle<Vec<(i32, i32)>> {
    spawn(move || {
        let mut hechos = Vec::new();
        loop {
            match traspaso::siguiente(n) {
                traspaso::FIN => return hechos,
                traspaso::ESPERA => {}
                pieza if pieza & traspaso::ESCRIBIR != 0 => {
                    let i = pieza & 0xFF;
                    let ruta = carpeta.join(format!("recibido-{i}"));
                    let como = traspaso::escribir(n, i, &mut File::create(&ruta).unwrap());
                    if como != 0 {
                        std::fs::remove_file(&ruta).unwrap();
                    }
                    traspaso::guardado(n, i, como);
                    hechos.push((i, como));
                }
                i => match File::open(&de[i as usize]) {
                    Ok(mut archivo) => hechos.push((i, i32::from(traspaso::leer(n, i, &mut archivo)))),
                    Err(_) => traspaso::no_se_leyo(n, i),
                },
            }
        }
    })
}

fn junta<T>(hilo: JoinHandle<T>) -> T {
    hasta("el hilo del disco acaba", || hilo.is_finished());
    hilo.join().unwrap()
}

/// El disco de la PC que recibe, en memoria.
fn guarda_la_pc(pc: &Pc, n: u32) -> JoinHandle<Vec<(String, Vec<u8>)>> {
    let envios = pc.envios.clone();
    spawn(move || {
        let mut disco = Vec::new();
        loop {
            match envios.siguiente(n, PLAZO) {
                Pieza::Escribir(a) => {
                    let mut datos = Vec::new();
                    let como = envios.escribir_en(&a, &mut datos).err().unwrap_or(Resultado::Guardado);
                    disco.push((a.archivo().nombre.clone(), datos));
                    envios.guardado(a, como);
                }
                Pieza::Fin => return disco,
                _ => panic!("no toca"),
            }
        }
    })
}

/// La persona de la PC acepta todo.
fn acepta_la_pc(pc: &Pc) -> u32 {
    let v = en_pc(pc, |v| !v.sale && v.fase == Fase::Mirando);
    pc.envios.presentar(v.n, None, 0);
    pc.envios.contestar(v.n, Some(u128::MAX));
    v.n
}

/// Le llega una oferta y se acepta, como al tocar «Aceptar».
fn acepta_el_celular(cuales: &[i32]) -> i32 {
    let n = en_fase(MIRANDO).n;
    traspaso::presentar(n, traspaso::PREGUNTAR, 0);
    assert_eq!(vista().unwrap().bytes[FASE], PREGUNTANDO);
    traspaso::contestar(n, Some(cuales));
    n
}

fn oferta(lista: &[(&str, u64)]) -> Oferta {
    Oferta::Archivos(lista.iter().map(|&(nombre, tamano)| Archivo { nombre: nombre.into(), tamano }).collect())
}

#[test]
fn envia_archivos_enteros_y_uno_que_no_se_puede_leer() {
    let pc = lista("envia");
    let (uno, datos) = crear(&pc.carpeta, "uno", 300_000);
    let (dos, _) = crear(&pc.carpeta, "dos", 0);
    let nombres = ["Año\t1.jpg", "vacío.txt", "perdido.pdf"].map(String::from).to_vec();
    let n = traspaso::ofrecer_archivos(nombres, &[300_000, 0, 5]);
    assert!(n > 0);
    assert_eq!(traspaso::puede(pc.id), 3, "uno a la vez");
    let hilo = trabaja(n, vec![uno, dos, pc.carpeta.join("no-existe")], pc.carpeta.clone());
    let disco = guarda_la_pc(&pc, acepta_la_pc(&pc));
    let visto = en_fase(FIN);
    assert_eq!((visto.n, visto.bytes[FINAL]), (n, 0));
    assert_eq!(junta(hilo), [(0, 1), (1, 1)]);
    let disco = junta(disco);
    assert!(disco[0].1 == datos && disco[1] == ("vacío.txt".into(), Vec::new()));
    let (fin, v) = acaba_en_pc(&pc);
    assert_eq!(fin, Final::Listo);
    let como = [Resultado::Guardado, Resultado::Guardado, Resultado::NoSeLeyo].map(Some);
    assert_eq!(v.resultados, como);
    traspaso::visto(n);
    assert!(traspaso::ver().is_empty());
    assert_eq!(traspaso::puede(pc.id), 0);
}

#[test]
fn lo_que_no_vale_no_sale() {
    let pc = lista("no-vale");
    let ofrecer = |nombre: &str, tamanos: &[i64]| traspaso::ofrecer_archivos(vec![nombre.into()], tamanos);
    assert_eq!(ofrecer("a.jpg", &[-1]), -4);
    assert_eq!(ofrecer("a.jpg", &[]), -4);
    assert_eq!(ofrecer("a.lnk", &[1]), -4, "un acceso directo no se envía");
    assert_eq!(traspaso::ofrecer_texto("ñ".repeat(1001), false), -4);
    assert!(traspaso::ver().is_empty() && pc.envios.ver().is_none());
}

#[test]
fn recibe_solo_lo_aceptado() {
    let pc = lista("recibe");
    let datos: Vec<u8> = (0..200_000).map(|i| (i % 253) as u8).collect();
    let n = pc.envios.ofrecer(oferta(&[("a.jpg", 200_000), ("b.apk", 3), ("c.pdf", 2)])).unwrap();
    let lee = spawn({
        let (envios, datos) = (pc.envios.clone(), datos.clone());
        move || {
            while let Pieza::Leer(i) = envios.siguiente(n, PLAZO) {
                let suyo = [&datos[..], b"abc", b"pd"][i];
                assert!(envios.leer_de(n, i, &mut &suyo[..]));
            }
        }
    });
    let suyo = acepta_el_celular(&[0, 2, 77, -5]);
    assert_eq!(junta(trabaja(suyo, Vec::new(), pc.carpeta.clone())), [(0, 0), (2, 0)]);
    junta(lee);
    assert_eq!(en_fase(FIN).bytes[FINAL], 0);
    let (fin, v) = acaba_en_pc(&pc);
    assert_eq!(fin, Final::Listo);
    let como = [Resultado::Guardado, Resultado::NoAceptado, Resultado::Guardado].map(Some);
    assert_eq!(v.resultados, como);
    let recibido = |i: i32| std::fs::read(pc.carpeta.join(format!("recibido-{i}"))).ok();
    assert!(recibido(0) == Some(datos) && recibido(1).is_none() && recibido(2) == Some(b"pd".to_vec()));
}

/// Uno que no se pudo ni crear no se escribe, y no estorba al siguiente.
#[test]
fn uno_que_no_cabe_no_estorba_al_siguiente() {
    let pc = lista("no-cabe");
    let n = pc.envios.ofrecer(oferta(&[("a.jpg", 3_000_000), ("b.jpg", 3)])).unwrap();
    let envios = pc.envios.clone();
    let lee = spawn(move || {
        while let Pieza::Leer(i) = envios.siguiente(n, PLAZO) {
            envios.leer_de(n, i, &mut [&vec![7; 3_000_000][..], b"abc"][i]);
        }
    });
    let suyo = acepta_el_celular(&[0, 1]);
    hasta("toca el primero", || traspaso::siguiente(suyo) == traspaso::ESCRIBIR);
    traspaso::guardado(suyo, 0, 7);
    assert_eq!(junta(trabaja(suyo, Vec::new(), pc.carpeta.clone())), [(1, 0)]);
    junta(lee);
    let (fin, v) = acaba_en_pc(&pc);
    assert_eq!(fin, Final::Listo);
    assert_eq!(v.resultados, [Resultado::SinEspacio, Resultado::Guardado].map(Some));
}

#[test]
fn un_enlace_y_un_texto_van_y_vienen() {
    let pc = lista("texto");
    let mandado = |n: i32| {
        assert!(n > 0);
        let v = en_pc(&pc, |v| v.fase == Fase::Mirando);
        pc.envios.presentar(v.n, None, 0);
        assert_eq!(en_fase(FIN).bytes[FINAL], 0);
        pc.envios.visto(v.n);
        v.oferta
    };
    let enlace = traspaso::ofrecer_texto(" HTTPS://a.pe/B ".into(), false);
    assert!(*mandado(enlace) == Oferta::Enlace("https://a.pe/B".into()));
    // Una clave con forma de enlace no pierde que es privada.
    let clave = || Oferta::Texto { texto: "https://a.pe/B".into(), privado: true };
    assert!(*mandado(traspaso::ofrecer_texto("https://a.pe/B".into(), true)) == clave());

    pc.envios.ofrecer(clave()).unwrap();
    let n = en_fase(MIRANDO).n;
    traspaso::presentar(n, traspaso::PREGUNTAR, 0);
    assert_eq!(en_fase(A_LA_VISTA).bytes[51..], [&[1, 0, 14][..], b"https://a.pe/B"].concat());
    assert_eq!(acaba_en_pc(&pc).0, Final::Listo);
    assert_eq!(traspaso::puede(pc.id), 3, "hasta que se cierra, ocupa");
    traspaso::visto(n);
    assert_eq!(traspaso::puede(pc.id), 0);
}

#[test]
fn se_puede_contestar_sin_preguntar() {
    let pc = lista("sin-preguntar");
    pc.envios.ofrecer(oferta(&[("a.jpg", 1)])).unwrap();
    traspaso::presentar(en_fase(MIRANDO).n, 7, 258);
    assert_eq!(acaba_en_pc(&pc).0, Final::Contesto(Respuesta::SinEspacio(258)));
    assert_eq!(en_fase(FIN).bytes[CONTESTO], 7);
    // Entre una oferta y otra, el que recibe descansa un momento.
    pc.envios.ofrecer(oferta(&[("a.jpg", 1)])).unwrap();
    traspaso::presentar(en_fase(MIRANDO).n, 8, 0);
    hasta("no está a la vista", || acaba_en_pc(&pc).0 == Final::Contesto(Respuesta::NoALaVista));
}

/// Quien no quiere recibir de su PC lo dice antes de abrir la conexión.
#[test]
fn sin_permiso_ni_se_mira() {
    let pc = lista("sin-permiso");
    traspaso::permitir("basura", false);
    traspaso::permitir(&puerta::pc_guardada(pc.id), false);
    pc.envios.ofrecer(oferta(&[("a.jpg", 1)])).unwrap();
    assert_eq!(acaba_en_pc(&pc).0, Final::Contesto(Respuesta::NoRecibo));
    assert!(traspaso::ver().is_empty());
    traspaso::permitir(&puerta::pc_guardada(pc.id), true);
    pc.envios.ofrecer(oferta(&[("a.jpg", 1)])).unwrap();
    en_fase(MIRANDO);
}

/// Con la cola llena, los hilos del disco están esperando: cancelar los despierta.
#[test]
fn cancelar_a_mitad_despierta_al_disco_y_borra_lo_parcial() {
    let pc = lista("cancela");
    // Envía el celular y el disco de la PC aún no recoge nada.
    let (ruta, _) = crear(&pc.carpeta, "grande", 4_000_000);
    let n = traspaso::ofrecer_archivos(vec!["a.bin".into()], &[4_000_000]);
    let hilo = trabaja(n, vec![ruta], pc.carpeta.clone());
    let suyo = acepta_la_pc(&pc);
    ya_pasa_algo();
    traspaso::cancelar(n);
    assert_eq!(junta(hilo), [(0, 0)]);
    assert_eq!(en_fase(FIN).bytes[FINAL], 2);
    let disco = guarda_la_pc(&pc, suyo);
    assert_eq!(acaba_en_pc(&pc).0, Final::Cancelado { por_mi: false });
    junta(disco);
    pc.envios.visto(suyo);

    // Recibe el celular y la PC se cansa a mitad.
    let n = pc.envios.ofrecer(oferta(&[("b.jpg", 2_000_000_000)])).unwrap();
    let suyo = acepta_el_celular(&[0]);
    let hilo = trabaja(suyo, Vec::new(), pc.carpeta.clone());
    let envios = pc.envios.clone();
    let lee = spawn(move || {
        assert!(matches!(envios.siguiente(n, PLAZO), Pieza::Leer(0)));
        assert!(!envios.leer_de(n, 0, &mut std::io::repeat(7)));
    });
    // Los dos discos están en ello: lo que llega cuenta antes de que el de aquí lo recoja.
    hasta("el archivo está abierto", || pc.carpeta.join("recibido-0").exists());
    ya_pasa_algo();
    pc.envios.cancelar(n);
    junta(lee);
    assert_ne!(junta(hilo)[0].1, 0);
    assert_eq!(en_fase(FIN).bytes[FINAL], 3);
    assert!(!pc.carpeta.join("recibido-0").exists());
}

/// Cerrar el cliente no espera a quien está leyendo, a quien mira si llegó algo ni
/// a quien pide el siguiente archivo: los corta.
#[test]
fn cerrar_el_cliente_a_mitad_no_se_cuelga() {
    let pc = lista("cierra");
    let (ruta, _) = crear(&pc.carpeta, "grande", 4_000_000);
    let n = traspaso::ofrecer_archivos(vec!["a.bin".into()], &[4_000_000]);
    let disco = trabaja(n, vec![ruta], pc.carpeta.clone());
    let id = pc.id;
    let oido = spawn(move || {
        let mut visto = 0;
        while visto != i64::from(puerta::SIN_CLIENTE) {
            visto = traspaso::esperar(id, visto);
        }
        // Es lo último que mira: si aún no se hubiera cortado, el aviso se quedaría puesto.
        vista().map(|v| v.bytes[FASE])
    });
    acepta_la_pc(&pc);
    ya_pasa_algo();
    let antes = Instant::now();
    puerta::cerrar(id);
    assert!(antes.elapsed() < Duration::from_secs(2), "{:?}", antes.elapsed());
    assert_eq!(junta(oido), Some(FIN));
    assert_eq!(junta(disco), [(0, 0)]);
    let v = en_fase(FIN);
    assert_eq!((v.n, v.bytes[FINAL]), (n, 5), "se cortó, y se sigue viendo cómo acabó");
    assert!(matches!(acaba_en_pc(&pc).0, Final::Corte(_)));
    assert_eq!((traspaso::puede(id), traspaso::ofrecer_texto("a".into(), false)), (1, -1));
    assert_eq!(traspaso::esperar(id, 0), i64::from(puerta::SIN_CLIENTE));
}

#[test]
fn a_una_pc_de_antes_no_se_le_ofrece_nada() {
    let pc = pareja("de-antes", 0);
    assert_eq!((traspaso::puede(pc.id), traspaso::ofrecer_texto("a".into(), false)), (2, -2));
    assert_eq!(traspaso::puede(99), 1, "de un número inventado no se sabe qué es la PC");
    hasta("la PC sí sabe del celular", || pc.envios.puede_enviar() != Err(NoSale::NoSabe));
}

#[test]
fn un_numero_inventado_no_hace_nada() {
    let _una = UNA.lock().unwrap_or_else(|e| e.into_inner());
    for n in [-1, 0, i32::MAX] {
        traspaso::presentar(n, traspaso::PREGUNTAR, 0);
        traspaso::contestar(n, None);
        traspaso::contestar(n, Some(&[-1, 200]));
        traspaso::cancelar(n);
        traspaso::visto(n);
        assert_eq!(traspaso::siguiente(n), traspaso::FIN);
        assert!(!traspaso::leer(n, 0, &mut &b"a"[..]) && !traspaso::leer(n, -1, &mut &b"a"[..]));
        assert_ne!(traspaso::escribir(n, 0, &mut Vec::new()), 0);
        traspaso::no_se_leyo(n, 0);
        traspaso::guardado(n, 0, 0);
    }
}

/// Tras un corte, el celular vuelve solo y se puede enviar otra vez, con otro número.
#[test]
fn se_corta_y_al_volver_se_puede_otra_vez() {
    let pc = lista("vuelve");
    let n = traspaso::ofrecer_archivos(vec!["a.jpg".into()], &[1]);
    en_pc(&pc, |v| v.fase == Fase::Mirando);
    pc.corta.notify_one();
    assert_eq!(en_fase(FIN).bytes[FINAL], 5);
    hasta("vuelve la conexión", || traspaso::puede(pc.id) == 0);
    assert_eq!(traspaso::ofrecer_archivos(vec!["a.jpg".into()], &[1]), n + 1);
}
