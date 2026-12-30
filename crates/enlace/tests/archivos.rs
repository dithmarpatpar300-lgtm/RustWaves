//! «Enviar» de punta a punta: dos equipos con su disco en memoria, por una conexión
//! de verdad, y un equipo tramposo hecho a mano.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use bytes::Bytes;
use enlace::archivos::{Archivo, MAX_ARCHIVO, Oferta, RESPUESTA, Respuesta, Resultado};
use enlace::confianza::Confianza;
use enlace::envios::{Envios, Fase, Final, NoSale, Pieza, Vista};
use enlace::estado::{CAP_ENVIAR, Equipo};
use enlace::identidad::{Huella, Identidad};
use enlace::protocolo::{Saludo, codificar};
use enlace::sesion::{Servidor, Sesion, conectar, configuracion_cliente};
use novedad::Version;
use quinn::{Connection, Endpoint, RecvStream, SendStream};
use tokio::time::{sleep, timeout};

#[path = "comun/emparejar.rs"]
mod emparejar;

const PLAZO: Duration = Duration::from_secs(10);
/// Para comprobar que algo no pasa.
const RATO: Duration = Duration::from_millis(200);

struct Carpeta(PathBuf);
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn servidor(nombre: &str) -> (Arc<Servidor>, Carpeta) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-archivos-{}-{nombre}", std::process::id()));
    let _ = std::fs::remove_dir_all(&carpeta);
    std::fs::create_dir_all(&carpeta).unwrap();
    let carpeta = Carpeta(carpeta);
    let confianza = Confianza::cargar(&carpeta.0.join("confianza.txt")).unwrap();
    let abierto = Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap());
    (Arc::new(abierto.unwrap()), carpeta)
}

/// Un equipo con la pieza de verdad.
struct Lado {
    envios: Arc<Envios>,
    sesion: Arc<Sesion>,
    lleva: tokio::task::JoinHandle<()>,
}

impl Drop for Lado {
    fn drop(&mut self) {
        self.lleva.abort();
    }
}

/// Al cambiar mira la pieza, como hará el programa: con el cerrojo tomado se
/// quedaría colgada.
fn envios() -> Arc<Envios> {
    let yo: Arc<OnceLock<Weak<Envios>>> = Arc::default();
    let envios = Arc::new(Envios::nuevo({
        let yo = yo.clone();
        move || drop(yo.get().and_then(Weak::upgrade).map(|e| e.ver()))
    }));
    yo.set(Arc::downgrade(&envios)).unwrap();
    envios
}

fn llevar(envios: &Arc<Envios>, sesion: &Arc<Sesion>) -> tokio::task::JoinHandle<()> {
    let (envios, sesion) = (envios.clone(), sesion.clone());
    tokio::spawn(async move { envios.llevar(&sesion).await })
}

fn equipo(capacidades: u32) -> Equipo {
    Equipo { version: Version { mayor: 0, menor: 7, parche: 0 }, capacidades, android: 0 }
}

async fn lado(envios: Arc<Envios>, sesion: Sesion, capacidades: u32) -> Lado {
    let sesion = Arc::new(sesion);
    let lleva = llevar(&envios, &sesion);
    // La tarea se anota al empezar, y olvida lo que supiera el de antes.
    timeout(PLAZO, async {
        while envios.puede_enviar() != Err(NoSale::NoSabe) {
            sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .unwrap();
    envios.equipo(equipo(capacidades));
    Lado { envios, sesion, lleva }
}

/// Las dos puntas: el celular y la PC.
async fn pareja(nombre: &str) -> (Lado, Lado, Arc<Servidor>, Carpeta) {
    let (servidor, carpeta) = servidor(nombre);
    let yo = Identidad::nueva().unwrap();
    let i = servidor.invitar().unwrap();
    let (celular, pc) = tokio::join!(emparejar::con(&servidor, &yo, &i), servidor.aceptar());
    let celular = lado(envios(), celular.unwrap(), CAP_ENVIAR).await;
    let pc = lado(envios(), pc.unwrap(), CAP_ENVIAR).await;
    (celular, pc, servidor, carpeta)
}

impl Lado {
    async fn hasta(&self, que: impl Fn(&Vista) -> bool) -> Vista {
        let espera = async {
            loop {
                if let Some(v) = self.envios.ver().filter(|v| que(v)) {
                    return v;
                }
                sleep(Duration::from_millis(2)).await;
            }
        };
        match timeout(PLAZO, espera).await {
            Ok(v) => v,
            Err(_) => panic!("se quedó en {:?}", self.envios.ver().map(|v| v.fase)),
        }
    }

    async fn en(&self, fase: Fase) -> Vista {
        self.hasta(|v| v.fase == fase).await
    }

    async fn acaba(&self) -> (Final, Vista) {
        let v = self.hasta(|v| matches!(v.fase, Fase::Fin(_))).await;
        let Fase::Fin(fin) = v.fase else { unreachable!() };
        (fin, v)
    }

    /// Llega una oferta y se le pregunta a la persona.
    async fn pregunta(&self) -> Vista {
        let n = self.en(Fase::Mirando).await.n;
        self.envios.presentar(n, None, 0);
        self.envios.ver().unwrap()
    }
}

fn archivos(lista: &[(&str, u64)]) -> Oferta {
    Oferta::Archivos(lista.iter().map(|&(nombre, tamano)| Archivo { nombre: nombre.into(), tamano }).collect())
}

fn texto(texto: &str) -> Oferta {
    Oferta::Texto { texto: texto.into(), privado: false }
}

fn bytes(largo: usize) -> Vec<u8> {
    (0..largo).map(|i| (i * 7 % 251) as u8).collect()
}

/// El hilo del disco de quien envía. `None`, un archivo que no se puede abrir.
fn lee(envios: &Arc<Envios>, n: u32, disco: Vec<Option<Vec<u8>>>) -> JoinHandle<Vec<(usize, bool)>> {
    let envios = envios.clone();
    std::thread::spawn(move || {
        let mut hechos = Vec::new();
        loop {
            match envios.siguiente(n, PLAZO) {
                Pieza::Leer(i) => match &disco[i] {
                    Some(datos) => hechos.push((i, envios.leer_de(n, i, &mut &datos[..]))),
                    None => envios.no_se_leyo(n, i),
                },
                Pieza::Fin => return hechos,
                Pieza::Escribir(_) => panic!("quien envía no escribe"),
                Pieza::Espera => panic!("nadie despertó al disco"),
            }
        }
    })
}

type Escrito = (String, usize, Vec<u8>, Result<(), Resultado>);

/// El de quien recibe: guarda en memoria, también lo que quedó a medias.
fn escribe(envios: &Arc<Envios>, n: u32) -> JoinHandle<Vec<Escrito>> {
    let envios = envios.clone();
    std::thread::spawn(move || {
        let mut disco = Vec::new();
        loop {
            match envios.siguiente(n, PLAZO) {
                Pieza::Escribir(a) => {
                    assert_eq!(a.numero(), n);
                    let mut datos = Vec::new();
                    let salio = envios.escribir_en(&a, &mut datos);
                    disco.push((a.archivo().nombre.clone(), a.indice(), datos, salio));
                    envios.guardado(a, salio.err().unwrap_or(Resultado::Guardado));
                }
                Pieza::Fin => return disco,
                Pieza::Leer(_) => panic!("quien recibe no lee"),
                Pieza::Espera => panic!("nadie despertó al disco"),
            }
        }
    })
}

/// Un hilo que no se despierta al cortar dejaría la prueba colgada.
async fn junta<T: Send + 'static>(hilo: JoinHandle<T>) -> T {
    let espera = tokio::task::spawn_blocking(move || hilo.join().unwrap());
    timeout(PLAZO, espera).await.expect("el hilo del disco sigue esperando").unwrap()
}

const CANCELO: Final = Final::Cancelado { por_mi: true };
const CANCELARON: Final = Final::Cancelado { por_mi: false };
const NO_VALIDA: Final = Final::Contesto(Respuesta::NoValida);

// ---- Lo normal ----

/// En los dos sentidos por la misma conexión, y solo lo aceptado.
#[tokio::test(flavor = "multi_thread")]
async fn llegan_enteros_y_solo_los_aceptados() {
    let (celular, pc, _s, _c) = pareja("enteros").await;
    for (de, a) in [(&celular, &pc), (&pc, &celular), (&celular, &pc)] {
        let disco = [bytes(3_000_000), Vec::new(), bytes(5), bytes(16 * 1024)];
        let lista = [("Playa.jpg", 3_000_000), ("vacio.txt", 0), ("no.pdf", 5), ("justo.pdf", 16 * 1024)];
        let n = de.envios.ofrecer(archivos(&lista)).unwrap();
        let v = a.pregunta().await;
        assert_eq!((v.fase, v.sale, v.par, v.total), (Fase::Preguntando, false, a.sesion.par(), 3_016_389));
        let (lee, escribe) = (lee(&de.envios, n, disco.clone().map(Some).to_vec()), escribe(&a.envios, v.n));
        a.envios.contestar(v.n, Some(0b1011));

        let hechos = [Some(Resultado::Guardado), Some(Resultado::Guardado), Some(Resultado::NoAceptado), Some(Resultado::Guardado)];
        for lado in [de, a] {
            let (fin, v) = lado.acaba().await;
            assert_eq!(fin, Final::Listo);
            assert_eq!((v.resultados, v.aceptados), (hechos.to_vec(), 0b1011));
            assert_eq!((v.van, v.total), (3_016_384, 3_016_384));
        }
        assert_eq!(junta(lee).await, [(0, true), (1, true), (3, true)]);
        let esperado = [0, 1, 3].map(|i| (lista[i].0.to_string(), i, disco[i].clone(), Ok(())));
        assert!(junta(escribe).await == esperado);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cien_archivos_seguidos() {
    let (celular, pc, _s, _c) = pareja("cien").await;
    let n = pc.envios.ofrecer(archivos(&[("a.jpg", 10); 100])).unwrap();
    let v = celular.pregunta().await;
    let (lee, escribe) = (lee(&pc.envios, n, vec![Some(bytes(10)); 100]), escribe(&celular.envios, v.n));
    celular.envios.contestar(v.n, Some(u128::MAX));
    assert_eq!(pc.acaba().await.0, Final::Listo);
    assert_eq!(junta(lee).await.len(), 100);
    assert_eq!(junta(escribe).await.len(), 100);
}

/// Se ven de uno en uno, y al cerrarlos no queda nada en memoria.
#[tokio::test(flavor = "multi_thread")]
async fn un_texto_se_queda_a_la_vista_hasta_cerrarlo() {
    let (celular, pc, _s, _c) = pareja("texto").await;
    let clave = Oferta::Texto { texto: "contraseña".into(), privado: true };
    celular.envios.ofrecer(clave.clone()).unwrap();
    let v = pc.pregunta().await;
    assert_eq!(v.fase, Fase::ALaVista);
    assert!(*v.oferta == clave);
    assert_eq!(celular.acaba().await.0, Final::Listo);
    assert_eq!(pc.envios.puede_enviar(), Err(NoSale::Ocupado));
    assert!(matches!(pc.envios.siguiente(v.n, PLAZO), Pieza::Fin));

    celular.envios.ofrecer(Oferta::Enlace("https://ejemplo.pe/".into())).unwrap();
    assert_eq!(celular.acaba().await.0, Final::Contesto(Respuesta::Ocupado));
    pc.envios.visto(v.n);
    assert!(pc.envios.ver().is_none());

    celular.envios.ofrecer(Oferta::Enlace("https://ejemplo.pe/".into())).unwrap();
    pc.pregunta().await;
    assert_eq!(celular.acaba().await.0, Final::Listo);
    // Sobrevive a la conexión.
    pc.sesion.cerrar();
    sleep(RATO).await;
    assert_eq!(pc.envios.ver().unwrap().fase, Fase::ALaVista);
}

/// Al chocar, ninguno de los dos se queda esperando.
#[tokio::test(flavor = "multi_thread")]
async fn dos_ofertas_cruzadas_se_contestan_ocupado() {
    let (celular, pc, _s, _c) = pareja("cruzadas").await;
    celular.envios.ofrecer(archivos(&[("a.jpg", 1)])).unwrap();
    // Con la PC cargada, la del celular puede llegar antes de que salga esta.
    let sale = pc.envios.ofrecer(texto("hola"));
    assert!(matches!(sale, Ok(_) | Err(NoSale::Ocupado)), "{sale:?}");
    assert_eq!(celular.envios.ofrecer(texto("otro")), Err(NoSale::Ocupado));
    // Si uno ya oyó «ocupado» cuando le llega la del otro, esa sí entra.
    let ya = |v: &Vista| matches!(v.fase, Fase::Mirando | Fase::Fin(Final::Contesto(Respuesta::Ocupado)));
    tokio::select! {
        _ = celular.hasta(ya) => {}
        _ = pc.hasta(ya) => {}
    }

    let (malo, pc, _s, _c) = con_tramposo("cruzadas-2", CAP_ENVIAR).await;
    let n = pc.envios.ofrecer(texto("hola")).unwrap();
    let (_envio, mut recibo) = malo.abre(&texto("hola").codificar().unwrap()).await;
    assert_eq!(respuesta(&mut recibo).await, Some(Respuesta::Ocupado));
    let v = pc.envios.ver().unwrap();
    assert_eq!((v.n, v.fase), (n, Fase::Esperando), "lo suyo sigue");
    let _canal = malo.contesta(&Respuesta::Ocupado.codificar()).await;
    assert_eq!(pc.acaba().await.0, Final::Contesto(Respuesta::Ocupado));
    // Y se puede volver a intentar.
    pc.envios.ofrecer(texto("hola")).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_que_no_cumple_no_sale() {
    let (celular, _pc, _s, _c) = pareja("topes").await;
    for mala in [
        archivos(&[]),
        archivos(&[("a.jpg", MAX_ARCHIVO + 1)]),
        archivos(&[("a.jpg", 1), ("acceso.lnk", 1)]),
        texto(&"a".repeat(1001)),
        texto(""),
    ] {
        assert_eq!(celular.envios.ofrecer(mala), Err(NoSale::NoValida));
    }
    assert!(celular.envios.ver().is_none());
}

/// Con sonido va más lento, y se dice.
#[tokio::test(flavor = "multi_thread")]
async fn con_sonido_va_lento() {
    let (celular, pc, _s, _c) = pareja("sonido").await;
    let n = celular.envios.ofrecer(archivos(&[("a.jpg", 100_000)])).unwrap();
    let v = pc.pregunta().await;
    celular.sesion.enviar(Bytes::from_static(&[1; 40])).unwrap();
    let (lee, escribe) = (lee(&celular.envios, n, vec![Some(bytes(100_000))]), escribe(&pc.envios, v.n));
    pc.envios.contestar(v.n, Some(1));
    assert!(celular.acaba().await.1.lento);
    junta(lee).await;
    junta(escribe).await;
}

// ---- Lo que sale mal en un disco ----

/// Uno falla y los demás siguen, en los dos equipos con el mismo resultado.
#[tokio::test(flavor = "multi_thread")]
async fn un_archivo_que_falla_no_arrastra_a_los_demas() {
    let (celular, pc, _s, _c) = pareja("fallos").await;
    let lista = [("roto.jpg", 9), ("corto.jpg", 40_000), ("largo.jpg", 5), ("lleno.mp4", 9_000_000), ("bien.jpg", 7)];
    let n = celular.envios.ofrecer(archivos(&lista)).unwrap();
    let v = pc.pregunta().await;
    // El segundo mengua y el tercero crece mientras se envían.
    let disco = vec![None, Some(bytes(30_000)), Some(bytes(6)), Some(bytes(9_000_000)), Some(bytes(7))];
    let lee = lee(&celular.envios, n, disco);
    let escribe = std::thread::spawn({
        let envios = pc.envios.clone();
        move || {
            loop {
                match envios.siguiente(v.n, PLAZO) {
                    // Se queda sin sitio, y lo dice sin leer nada.
                    Pieza::Escribir(a) if a.indice() == 3 => envios.guardado(a, Resultado::SinEspacio),
                    Pieza::Escribir(a) => {
                        let salio = envios.escribir_en(&a, &mut Vec::new());
                        envios.guardado(a, salio.err().unwrap_or(Resultado::Guardado));
                    }
                    Pieza::Fin => return,
                    _ => panic!(),
                }
            }
        }
    });
    pc.envios.contestar(v.n, Some(0b11111));
    let no_se_leyo = Some(Resultado::NoSeLeyo);
    let esperado = [no_se_leyo, no_se_leyo, no_se_leyo, Some(Resultado::SinEspacio), Some(Resultado::Guardado)];
    for lado in [&celular, &pc] {
        let (fin, v) = lado.acaba().await;
        assert_eq!((fin, v.resultados), (Final::Listo, esperado.to_vec()));
    }
    let hechos = junta(lee).await;
    assert_eq!(hechos, [(1, false), (2, false), (3, false), (4, true)], "no se leen 9 MB para nada");
    junta(escribe).await;
}

struct SinSitio;
impl std::io::Write for SinSitio {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::StorageFull.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Un disco lleno a mitad, y un hilo que muere sin decir nada.
#[tokio::test(flavor = "multi_thread")]
async fn sin_sitio_a_mitad_y_un_hilo_que_se_cae() {
    let (celular, pc, _s, _c) = pareja("sitio").await;
    let n = celular.envios.ofrecer(archivos(&[("a.mp4", 2_000_000), ("b.jpg", 3)])).unwrap();
    let v = pc.pregunta().await;
    let lee = lee(&celular.envios, n, vec![Some(bytes(2_000_000)), Some(bytes(3))]);
    pc.envios.contestar(v.n, Some(0b11));
    let envios = pc.envios.clone();
    let hilo = std::thread::spawn(move || {
        let Pieza::Escribir(a) = envios.siguiente(v.n, PLAZO) else { panic!() };
        let salio = envios.escribir_en(&a, &mut SinSitio);
        assert_eq!(salio, Err(Resultado::SinEspacio));
        envios.guardado(a, Resultado::SinEspacio);
        let Pieza::Escribir(a) = envios.siguiente(v.n, PLAZO) else { panic!() };
        drop(a);
    });
    junta(hilo).await;
    let (fin, v) = celular.acaba().await;
    assert_eq!(fin, Final::Listo);
    assert_eq!(v.resultados, [Some(Resultado::SinEspacio), Some(Resultado::Fallo)]);
    junta(lee).await;
}

// ---- Cancelar y cortar ----

#[tokio::test(flavor = "multi_thread")]
async fn cancelar_antes_de_la_respuesta() {
    let (celular, pc, _s, _c) = pareja("cancela-antes").await;
    // Quien envía, con la pregunta a la vista.
    let n = celular.envios.ofrecer(archivos(&[("a.jpg", 1)])).unwrap();
    let v = pc.pregunta().await;
    celular.envios.cancelar(n);
    assert_eq!(celular.acaba().await.0, CANCELO);
    assert_eq!(pc.acaba().await.0, CANCELARON);
    // Un clic que llega tarde ya no acepta nada.
    pc.envios.contestar(v.n, Some(1));
    assert_eq!(pc.envios.ver().unwrap().fase, Fase::Fin(CANCELARON));

    // Quien recibe, mientras todavía mira y ya con la pregunta.
    for pregunta in [false, true] {
        celular.envios.ofrecer(archivos(&[("a.jpg", 1)])).unwrap();
        let v = if pregunta { pc.pregunta().await } else { pc.en(Fase::Mirando).await };
        // Con otro número, nada.
        pc.envios.cancelar(v.n - 1);
        assert_eq!(pc.envios.ver().unwrap().fase, v.fase);
        pc.envios.cancelar(v.n);
        assert_eq!(celular.acaba().await.0, Final::Contesto(Respuesta::Rechazado));
        // Dos rechazos seguidos y el que se canceló ya son tres: aquí no toca.
        if !pregunta {
            pc.envios.permitir(pc.sesion.par(), true);
        }
    }
}

/// Un archivo que no se acaba nunca: da unos bytes y espera.
struct Eterno {
    van: usize,
    sigue: mpsc::Receiver<()>,
}
impl std::io::Read for Eterno {
    fn read(&mut self, en: &mut [u8]) -> std::io::Result<usize> {
        if self.van > 100_000 {
            let _ = self.sigue.recv_timeout(PLAZO);
            return Err(std::io::ErrorKind::Other.into());
        }
        self.van += en.len();
        Ok(en.len())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Como {
    CancelaQuienEnvia,
    CancelaQuienRecibe,
    SueltaQuienEnvia,
    SueltaQuienRecibe,
    Cierra,
}

/// A mitad de un archivo, de todas las formas: los dos hilos del disco se enteran,
/// lo escrito no pasa por entero y no queda nada en marcha.
#[tokio::test(flavor = "multi_thread")]
async fn cortar_a_mitad_despierta_a_los_dos_discos() {
    for como in [
        Como::CancelaQuienEnvia,
        Como::CancelaQuienRecibe,
        Como::SueltaQuienEnvia,
        Como::SueltaQuienRecibe,
        Como::Cierra,
    ] {
        let (celular, pc, _s, _c) = pareja("mitad").await;
        let n = celular.envios.ofrecer(archivos(&[("a.mp4", MAX_ARCHIVO)])).unwrap();
        let v = pc.pregunta().await;
        let (suelta, sigue) = mpsc::channel();
        let envios = celular.envios.clone();
        let lee = std::thread::spawn(move || {
            let Pieza::Leer(0) = envios.siguiente(n, PLAZO) else { panic!() };
            let salio = envios.leer_de(n, 0, &mut Eterno { van: 0, sigue });
            (salio, matches!(envios.siguiente(n, PLAZO), Pieza::Fin))
        });
        let escribe = escribe(&pc.envios, v.n);
        pc.envios.contestar(v.n, Some(1));
        pc.hasta(|v| v.van > 60_000).await;

        match como {
            Como::CancelaQuienEnvia => celular.envios.cancelar(n),
            Como::CancelaQuienRecibe => pc.envios.cancelar(v.n),
            Como::SueltaQuienEnvia => celular.lleva.abort(),
            Como::SueltaQuienRecibe => pc.lleva.abort(),
            Como::Cierra => celular.sesion.cerrar(),
        }
        let (aqui, alla) = (celular.acaba().await.0, pc.acaba().await);
        let corte = |f| matches!(f, Final::Corte(_));
        match como {
            Como::CancelaQuienEnvia => assert_eq!((aqui, alla.0), (CANCELO, CANCELARON)),
            Como::CancelaQuienRecibe => assert_eq!((aqui, alla.0), (CANCELARON, CANCELO)),
            _ => assert!(corte(aqui) && corte(alla.0), "{como:?}: {aqui:?} {:?}", alla.0),
        }
        assert_ne!(alla.1.resultados, [ENTERO], "{como:?}");
        let _ = suelta.send(());
        assert_eq!(junta(lee).await, (false, true));
        let escrito = junta(escribe).await;
        assert_eq!(escrito[0].3, Err(Resultado::Fallo), "{como:?}: un trozo no es un archivo");
    }
}

/// Lo mismo mientras quien recibe guarda uno ya entero. Lo que se quedó, se quedó.
#[tokio::test(flavor = "multi_thread")]
async fn cancelar_mientras_se_guarda() {
    for quien_envia in [true, false] {
        let (celular, pc, _s, _c) = pareja("guardando").await;
        let n = celular.envios.ofrecer(archivos(&[("a.jpg", 5), ("b.jpg", 5)])).unwrap();
        let v = pc.pregunta().await;
        let lee = lee(&celular.envios, n, vec![Some(bytes(5)); 2]);
        pc.envios.contestar(v.n, Some(0b11));
        let Pieza::Escribir(a) = pc.envios.siguiente(v.n, PLAZO) else { panic!() };
        let (envios, hilo) = (pc.envios.clone(), std::thread::spawn);
        let a = junta(hilo(move || {
            envios.escribir_en(&a, &mut Vec::new()).unwrap();
            a
        }))
        .await;
        celular.en(Fase::Guardando(0)).await;
        pc.en(Fase::Guardando(0)).await;
        if quien_envia { celular.envios.cancelar(n) } else { pc.envios.cancelar(v.n) }
        let fin = (celular.acaba().await.0, pc.acaba().await.0);
        assert_eq!(fin, if quien_envia { (CANCELO, CANCELARON) } else { (CANCELARON, CANCELO) });
        pc.envios.guardado(a, Resultado::Guardado);
        assert_eq!(pc.envios.ver().unwrap().resultados, [Some(Resultado::Guardado), None]);
        assert!(matches!(pc.envios.siguiente(v.n, PLAZO), Pieza::Fin));
        junta(lee).await;
    }
}

/// Si la persona rechaza y enseguida envía otra cosa, el rechazo sale igual.
#[tokio::test(flavor = "multi_thread")]
async fn rechazar_y_enviar_enseguida() {
    let (celular, pc, _s, _c) = pareja("enseguida").await;
    let n = celular.envios.ofrecer(archivos(&[("a.jpg", 1)])).unwrap();
    let v = pc.pregunta().await;
    pc.envios.contestar(v.n, None);
    let otro = pc.envios.ofrecer(texto("no, esto")).unwrap();
    assert_eq!(otro, v.n + 1);
    // El mismo número en los dos sería casualidad: cada uno lleva los suyos.
    celular.hasta(|v| v.n != n || matches!(v.fase, Fase::Fin(Final::Contesto(Respuesta::Rechazado)))).await;
}

// ---- Permiso y pausa ----

#[tokio::test(flavor = "multi_thread")]
async fn tres_rechazos_seguidos_y_pausa_aunque_se_reconecte() {
    let (servidor, _c) = servidor("pausa");
    let yo = Identidad::nueva().unwrap();
    let i = servidor.invitar().unwrap();
    let (los_del_celular, los_de_la_pc) = (envios(), envios());
    let mut primera = true;
    // Rechaza, acepta (y la cuenta vuelve a empezar), y tres que no: una la
    // rechaza, otra la cancela el celular y en la otra se va.
    for vuelta in 0..5 {
        let entrar = async {
            if std::mem::take(&mut primera) {
                emparejar::con(&servidor, &yo, &i).await.unwrap()
            } else {
                conectar(&yo, i.huella, i.direccion).await.unwrap()
            }
        };
        let (celular, pc) = tokio::join!(entrar, servidor.aceptar());
        let celular = lado(los_del_celular.clone(), celular, CAP_ENVIAR).await;
        let pc = lado(los_de_la_pc.clone(), pc.unwrap(), CAP_ENVIAR).await;
        let n = celular.envios.ofrecer(archivos(&[("a.jpg", 0)])).unwrap();
        assert_eq!(n, vuelta + 1, "los números no vuelven a empezar");
        let v = pc.pregunta().await;
        match vuelta {
            0 | 2 => pc.envios.contestar(v.n, None),
            1 => {
                pc.envios.contestar(v.n, Some(1));
                pc.envios.cancelar(v.n);
            }
            3 => celular.envios.cancelar(n),
            _ => celular.sesion.cerrar(),
        }
        pc.acaba().await;
        celular.acaba().await;
    }
    let (celular, pc) = tokio::join!(conectar(&yo, i.huella, i.direccion), servidor.aceptar());
    let celular = lado(los_del_celular, celular.unwrap(), CAP_ENVIAR).await;
    let pc = lado(los_de_la_pc, pc.unwrap(), CAP_ENVIAR).await;
    celular.envios.ofrecer(archivos(&[("a.jpg", 0)])).unwrap();
    let fin = celular.acaba().await.0;
    assert!(matches!(fin, Final::Contesto(Respuesta::EnPausa(590..=600))), "{fin:?}");
    assert!(matches!(pc.envios.ver().unwrap().fase, Fase::Fin(_)), "no se le enseña nada");

    pc.envios.permitir(pc.sesion.par(), false);
    celular.envios.ofrecer(texto("hola")).unwrap();
    assert_eq!(celular.acaba().await.0, Final::Contesto(Respuesta::NoRecibo));
}

// ---- Un equipo que no sigue las reglas ----

/// Una conexión autorizada sin nada de lo nuestro al otro lado.
struct Tramposo {
    conexion: Connection,
    _punto: Endpoint,
}

async fn con_tramposo(nombre: &str, capacidades: u32) -> (Tramposo, Lado, Arc<Servidor>, Carpeta) {
    let (servidor, carpeta) = servidor(nombre);
    let i = servidor.invitar().unwrap();
    let punto = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    let huella: Huella = i.huella;
    let config = configuracion_cliente(&Identidad::nueva().unwrap(), huella).unwrap();
    let conexion = punto.connect_with(config, i.direccion, "rustwaves").unwrap().await.unwrap();
    let (mut envio, mut recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(&Saludo::Emparejar { codigo: i.codigo, nombre: Some("Prueba".into()) })).await.unwrap();
    envio.finish().unwrap();
    let mut pide = [0u8; 5];
    recibo.read_exact(&mut pide).await.unwrap();
    emparejar::escribir(&servidor, pide[1..].try_into().unwrap());
    assert_eq!(recibo.read_to_end(1).await.unwrap(), [0]);
    let pc = lado(envios(), servidor.aceptar().await.unwrap(), capacidades).await;
    (Tramposo { conexion, _punto: punto }, pc, servidor, carpeta)
}

impl Tramposo {
    async fn abre(&self, bytes: &[u8]) -> (SendStream, RecvStream) {
        let (mut envio, recibo) = timeout(PLAZO, self.conexion.open_bi()).await.unwrap().unwrap();
        envio.write_all(bytes).await.unwrap();
        (envio, recibo)
    }

    async fn contesta(&self, bytes: &[u8]) -> (SendStream, RecvStream) {
        let (mut envio, recibo) = timeout(PLAZO, self.conexion.accept_bi()).await.unwrap().unwrap();
        envio.write_all(bytes).await.unwrap();
        (envio, recibo)
    }
}

async fn respuesta(recibo: &mut RecvStream) -> Option<Respuesta> {
    let mut bytes = [0; RESPUESTA];
    timeout(PLAZO, recibo.read_exact(&mut bytes)).await.unwrap().unwrap();
    Respuesta::leer(&bytes)
}

/// Una 0.6.6 no atiende otro canal: no se le abre ninguno.
#[tokio::test(flavor = "multi_thread")]
async fn a_una_version_de_antes_no_se_le_abre_nada() {
    let (viejo, pc, _s, _c) = con_tramposo("viejo", 255).await;
    assert_eq!(pc.envios.puede_enviar(), Err(NoSale::NoSabe));
    assert_eq!(pc.envios.ofrecer(texto("hola")), Err(NoSale::NoSabe));
    assert!(pc.envios.ver().is_none());
    assert!(timeout(RATO, viejo.conexion.accept_bi()).await.is_err());
    // Y sin conexión, tampoco.
    pc.lleva.abort();
    timeout(PLAZO, async {
        while pc.envios.puede_enviar() != Err(NoSale::SinConexion) {
            sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap();
    pc.envios.equipo(equipo(CAP_ENVIAR));
    assert_eq!(pc.envios.puede_enviar(), Err(NoSale::SinConexion));
}

#[tokio::test(flavor = "multi_thread")]
async fn una_oferta_mal_hecha_no_llega_a_nadie() {
    let (malo, pc, _s, _c) = con_tramposo("mala", CAP_ENVIAR).await;
    // Un largo enorme, una clase nueva, una lista vacía y un archivo de más de 2 GB.
    let grande = [&[1, 0, 0, 0, 11, 1][..], &(MAX_ARCHIVO + 1).to_be_bytes(), &[1, b'a']].concat();
    for (oferta, esperada) in [
        (&[1, 0xFF, 0xFF, 0xFF, 0xFF][..], Respuesta::NoValida),
        (&[9, 0, 0, 0, 1, 0], Respuesta::NoEntiendo),
        (&[1, 0, 0, 0, 1, 0], Respuesta::NoValida),
        (&grande, Respuesta::NoValida),
    ] {
        let (_envio, mut recibo) = malo.abre(oferta).await;
        assert_eq!(respuesta(&mut recibo).await, Some(esperada));
    }
    assert!(pc.envios.ver().is_none());
}

/// Los nombres se limpian al llegar, y lo que no pasa no pasa aunque la ventana
/// lo acepte.
#[tokio::test(flavor = "multi_thread")]
async fn los_nombres_llegan_limpios_y_los_prohibidos_se_apagan() {
    let (malo, pc, _s, _c) = con_tramposo("prohibidos", CAP_ENVIAR).await;
    let nombres = [r"..\..\Inicio\a.jpg", "Informe\u{202E}.LNK", "politica.jpg"];
    let (mut envio, mut recibo) = malo.abre(&archivos(&nombres.map(|n| (n, 1))).codificar().unwrap()).await;
    let n = pc.en(Fase::Mirando).await.n;
    // La ventana no puede aceptar por su cuenta: antes hay que preguntar.
    pc.envios.contestar(n, Some(0b111));
    assert_eq!(pc.envios.ver().unwrap().fase, Fase::Mirando);
    pc.envios.presentar(n, None, 0b100);
    let v = pc.envios.ver().unwrap();
    let Oferta::Archivos(lista) = &*v.oferta else { panic!() };
    assert!(lista.iter().map(|a| a.nombre.as_str()).eq(["a.jpg", "Informe.LNK", "politica.jpg"]));
    assert_eq!(v.prohibidos, 0b110);
    pc.envios.contestar(n, Some(u128::MAX));
    assert_eq!(respuesta(&mut recibo).await, Some(Respuesta::Acepta(0b001)));
    let escribe = escribe(&pc.envios, n);
    envio.write_all(&[0, 1, 42, 0, 0, 0]).await.unwrap();
    let (fin, v) = pc.acaba().await;
    let no = Some(Resultado::NoPermitido);
    assert_eq!((fin, v.resultados), (Final::Listo, vec![Some(Resultado::Guardado), no, no]));
    assert!(junta(escribe).await == [("a.jpg".to_string(), 0, vec![42], Ok(()))]);
    let mut resto = [0; 4];
    recibo.read_exact(&mut resto).await.unwrap();
    assert_eq!(resto, [0, 0, 255, 0], "guardado, y listo");
}

/// Ni un byte se guarda antes de aceptar.
#[tokio::test(flavor = "multi_thread")]
async fn mandar_antes_de_tiempo_quita_la_pregunta() {
    let (malo, pc, _s, _c) = con_tramposo("antes", CAP_ENVIAR).await;
    let oferta = archivos(&[("a.jpg", 1)]).codificar().unwrap();
    let (mut envio, mut recibo) = malo.abre(&oferta).await;
    let v = pc.pregunta().await;
    envio.write_all(&[0, 1, 42, 0, 0, 0]).await.unwrap();
    assert_eq!(pc.acaba().await.0, NO_VALIDA);
    assert_eq!(respuesta(&mut recibo).await, Some(Respuesta::NoValida));
    pc.envios.contestar(v.n, Some(1));
    assert!(matches!(pc.envios.siguiente(v.n, PLAZO), Pieza::Fin));
}

/// Quitar la pregunta cuenta como un rechazo, se quite como se quite: si no, se
/// podría preguntar sin parar.
#[tokio::test(flavor = "multi_thread")]
async fn quitar_la_pregunta_tres_veces_da_la_pausa() {
    type Quitar = fn(&mut SendStream);
    let formas: [(&str, Quitar); 6] = [
        ("cancelar", |e| e.reset(1u32.into()).unwrap()),
        ("sin avanzar", |e| e.reset(2u32.into()).unwrap()),
        ("no vale", |e| e.reset(3u32.into()).unwrap()),
        ("un código nuevo", |e| e.reset(99u32.into()).unwrap()),
        ("cerrar", |e| e.finish().unwrap()),
        ("un byte de más", |_| ()),
    ];
    let oferta = archivos(&[("a.jpg", 1)]).codificar().unwrap();
    for (i, (forma, quitar)) in formas.into_iter().enumerate() {
        let (malo, pc, _s, _c) = con_tramposo(&format!("quitar-{i}"), CAP_ENVIAR).await;
        for vuelta in 0..3 {
            let (mut envio, _recibo) = malo.abre(&oferta).await;
            // También mientras el disco todavía mira.
            if vuelta == 0 { pc.en(Fase::Mirando).await } else { pc.pregunta().await };
            quitar(&mut envio);
            if forma == "un byte de más" {
                envio.write_all(&[0]).await.unwrap();
            }
            pc.acaba().await;
        }
        let (_envio, mut recibo) = malo.abre(&oferta).await;
        let dice = respuesta(&mut recibo).await;
        assert!(matches!(dice, Some(Respuesta::EnPausa(590..=600))), "{forma}: {dice:?}");
    }
}

/// Lo que manda quien envía, tras aceptarle dos archivos de 3 bytes.
async fn con_estos_bytes(nombre: &str, bytes: &[u8]) -> (Final, Vec<Option<Resultado>>, Vec<Escrito>, Vec<u8>) {
    let (malo, pc, _s, _c) = con_tramposo(nombre, CAP_ENVIAR).await;
    let oferta = archivos(&[("a.jpg", 3), ("b.jpg", 3)]).codificar().unwrap();
    let (mut envio, mut recibo) = malo.abre(&oferta).await;
    let v = pc.pregunta().await;
    let escribe = escribe(&pc.envios, v.n);
    pc.envios.contestar(v.n, Some(0b11));
    assert_eq!(respuesta(&mut recibo).await, Some(Respuesta::Acepta(0b11)));
    // Uno a uno, para no adelantarse al resultado.
    let mut dicho = Vec::new();
    for (i, archivo) in bytes.split(|b| *b == b'|').enumerate() {
        if i > 0 {
            let mut resultado = [0; 2];
            recibo.read_exact(&mut resultado).await.unwrap();
            dicho.extend(resultado);
        }
        let _ = envio.write_all(archivo).await;
    }
    let (fin, v) = pc.acaba().await;
    dicho.extend(timeout(PLAZO, recibo.read_to_end(100)).await.unwrap().unwrap());
    (fin, v.resultados, junta(escribe).await, dicho)
}

const ENTERO: Option<Resultado> = Some(Resultado::Guardado);

#[tokio::test(flavor = "multi_thread")]
async fn bytes_de_mas_y_de_menos() {
    // De menos y dice «entero»: ese se borra y el otro sigue.
    let (fin, resultados, escrito, dicho) = con_estos_bytes("menos", b"\0\x02ab\0\0\0|\0\x03abc\0\0\0").await;
    assert_eq!((fin, resultados), (Final::Listo, vec![Some(Resultado::Fallo), ENTERO]));
    assert_eq!((escrito[0].3, escrito[1].3), (Err(Resultado::Fallo), Ok(())));
    assert_eq!(dicho, [0, 8, 1, 0, 255, 0]);

    // De más en el segundo: se corta. El primero se queda.
    let (fin, resultados, escrito, dicho) = con_estos_bytes("mas", b"\0\x03abc\0\0\0|\0\x02ab\0\x02cd\0\0\0").await;
    assert_eq!((fin, resultados[0]), (NO_VALIDA, ENTERO));
    assert_ne!(resultados[1], ENTERO);
    // El corte puede llegar antes de que el disco lo recoja.
    assert!(escrito.iter().skip(1).all(|e| e.3 == Err(Resultado::Fallo)));
    assert_eq!(dicho, [0, 0, 255, 3]);

    // Un trozo más grande de lo permitido.
    let (fin, resultados, ..) = con_estos_bytes("trozo", b"\xFF\xFFabc").await;
    assert_eq!(fin, NO_VALIDA);
    assert!(!resultados.contains(&ENTERO));

    // Acaba el canal a medias, que para `quinn` es como si estuviera completo.
    let (malo, pc, _s, _c) = con_tramposo("medias", CAP_ENVIAR).await;
    let (mut envio, _recibo) = malo.abre(&archivos(&[("a.jpg", 3)]).codificar().unwrap()).await;
    let v = pc.pregunta().await;
    let escribe = escribe(&pc.envios, v.n);
    pc.envios.contestar(v.n, Some(1));
    envio.write_all(b"\0\x02ab").await.unwrap();
    envio.finish().unwrap();
    assert_eq!(pc.acaba().await.0, Final::Corte(None));
    assert!(junta(escribe).await.iter().all(|e| e.3 == Err(Resultado::Fallo)));
}

/// Algo tras el último archivo: se corta, y lo guardado se queda.
#[tokio::test(flavor = "multi_thread")]
async fn bytes_tras_el_ultimo() {
    let (malo, pc, _s, _c) = con_tramposo("tras", CAP_ENVIAR).await;
    let (mut envio, _recibo) = malo.abre(&archivos(&[("a.jpg", 1)]).codificar().unwrap()).await;
    let v = pc.pregunta().await;
    pc.envios.contestar(v.n, Some(1));
    envio.write_all(&[0, 1, 42, 0, 0, 0]).await.unwrap();
    let Pieza::Escribir(a) = pc.envios.siguiente(v.n, PLAZO) else { panic!() };
    let envios = pc.envios.clone();
    let a = junta(std::thread::spawn(move || {
        envios.escribir_en(&a, &mut Vec::new()).unwrap();
        a
    }))
    .await;
    envio.write_all(&[7]).await.unwrap();
    assert_eq!(pc.acaba().await.0, NO_VALIDA);
    pc.envios.guardado(a, Resultado::Guardado);
    assert_eq!(pc.envios.ver().unwrap().resultados, [ENTERO]);
}

/// Lo que vuelve también se comprueba: a quien envía no se le engaña.
#[tokio::test(flavor = "multi_thread")]
async fn respuestas_y_resultados_falsos() {
    let (malo, pc, _s, _c) = con_tramposo("falsos", CAP_ENVIAR).await;
    let acepta = |m: u128| Respuesta::Acepta(m).codificar().to_vec();
    let con = |m: u128, resto: &[u8]| [&acepta(m)[..], resto].concat();
    // Tres archivos y se aceptan el primero y el último.
    for (que, bytes) in [
        ("nada aceptado", acepta(0)),
        ("uno que no está en la lista", acepta(0b1001)),
        ("un archivo no es un texto", Respuesta::Recibido.codificar().to_vec()),
        ("una respuesta desconocida", vec![77; RESPUESTA]),
        ("guardado sin haberlo mandado", con(0b101, &[0, 0])),
        ("un índice que no está", con(0b101, &[9, 8])),
        ("el de uno no aceptado", con(0b101, &[1, 8])),
        ("el de otro que aún no toca", con(0b101, &[2, 8])),
        ("repetido", con(0b101, &[0, 8, 0, 8])),
        ("un resultado desconocido", con(0b101, &[0, 99])),
        ("listo sin decir cómo quedaron", con(0b101, &[255, 0])),
    ] {
        let n = pc.envios.ofrecer(archivos(&[("a.jpg", 2), ("b.jpg", 2), ("c.jpg", 2)])).unwrap();
        // El primero se atasca al leerlo: el tramposo habla antes.
        let (suelta, sigue) = mpsc::channel::<()>();
        let envios = pc.envios.clone();
        let hilo = std::thread::spawn(move || {
            while let Pieza::Leer(i) = envios.siguiente(n, PLAZO) {
                if i == 0 {
                    let _ = sigue.recv_timeout(Duration::from_millis(300));
                }
                envios.leer_de(n, i, &mut &[1u8, 2][..]);
            }
        });
        let canal = malo.contesta(&bytes).await;
        let (fin, v) = pc.acaba().await;
        assert_eq!(fin, Final::Fallo, "{que}");
        assert!(!v.resultados.contains(&ENTERO), "{que}");
        drop(suelta);
        junta(hilo).await;
        drop(canal);
    }
    // A un texto no se le acepta nada.
    pc.envios.ofrecer(texto("hola")).unwrap();
    let _canal = malo.contesta(&acepta(1)).await;
    assert_eq!(pc.acaba().await.0, Final::Fallo);
}
