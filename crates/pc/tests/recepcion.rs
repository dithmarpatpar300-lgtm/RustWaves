//! Un celular de mentira empareja, manda un tono, se va y vuelve.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use audio::MUESTRAS;
use audio::codec::Codificador;
use audio::trama::Trama;
use bytes::Bytes;
use enlace::aparatos::{Aparato, Bateria, Falta};
use enlace::confianza::Confianza;
use enlace::estado::{CAP_BATERIAS, CAP_MUSICA_A_PC, Equipo, Mensaje, Mic};
use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::sesion::{Corte, Pide, Servidor, Sesion, conectar};
use novedad::Version;
use pc::motor::{Llegada, Vista};
use pc::{Destino, Mezcla, abrir};

#[path = "../../enlace/tests/comun/emparejar.rs"]
mod emparejar;

async fn hablar(sesion: &Sesion) {
    let mut c = Codificador::nuevo().unwrap();
    for seq in 0..100 {
        let carga = c.codificar(&[1000; MUESTRAS]).unwrap();
        sesion.enviar(Bytes::from(Trama { seq, carga }.codificar())).unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn celular_nuevo(servidor: &Servidor) -> Sesion {
    let i = servidor.invitar().unwrap();
    let celular = Identidad::nueva().unwrap();
    emparejar::con(servidor, &celular, &i).await.unwrap()
}

/// Espera el cierre, pasando por alto los avisos que la PC haya mandado antes.
async fn fin(sesion: &Sesion) -> Option<Corte> {
    let cierre = async { while sesion.recibir().await.is_ok() {} };
    tokio::time::timeout(Duration::from_secs(5), cierre).await.unwrap();
    sesion.corte()
}

#[test]
fn el_celular_sabe_si_lo_reemplazaron_o_lo_olvidaron() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-corte-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla, None, |_| {}));

        let primero = celular_nuevo(&servidor).await;
        let segundo = celular_nuevo(&servidor).await;
        assert_eq!(fin(&primero).await, Some(Corte::Reemplazado));
        assert_eq!(segundo.corte(), None);
        for huella in servidor.conocidos() {
            servidor.olvidar(&huella).unwrap();
        }
        assert_eq!(fin(&segundo).await, Some(Corte::Olvidado));
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

/// Una conexión suya que llega tarde no puede dejarlo fuera: es un corte más, del
/// que vuelve solo.
#[test]
fn un_celular_no_se_reemplaza_a_si_mismo() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-mismo-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla, None, |_| {}));

        let i = servidor.invitar().unwrap();
        let celular = Identidad::nueva().unwrap();
        let vieja = emparejar::con(&servidor, &celular, &i).await.unwrap();
        let nueva = conectar(&celular, i.huella, i.direccion).await.unwrap();
        assert_eq!(fin(&vieja).await, Some(Corte::Adios));
        assert_eq!(nueva.corte(), None);
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

async fn hasta_que(se_cumple: impl Fn() -> bool) {
    let hasta = async {
        while !se_cumple() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("no llegó a pasar")
}

fn avisar_envio(sesion: &Sesion, enviando: bool) {
    let aviso = Mensaje::Envio { enviando, parado: 0, fuente: String::new(), negada: None };
    sesion.enviar(aviso.codificar().into()).unwrap();
}

fn latido(sesion: &Sesion) {
    let aviso = Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Prueba".into() };
    sesion.enviar(aviso.codificar().into()).unwrap();
}

/// Lo que llega hasta que la PC diga este «Parar»; devuelve si dice que suena.
async fn esperar_recibe(sesion: &Sesion, quiere: u16) -> bool {
    let hasta = async {
        loop {
            let datos = sesion.recibir().await.unwrap();
            if let Some(Mensaje::Recibe { sonando, parar, .. }) = Mensaje::leer(&datos)
                && parar == quiere
            {
                return sonando;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), hasta).await.expect("la PC no lo dijo")
}

/// Con eso el celular la busca si cambia de dirección. Se dice al conectar, sin
/// esperar a que él pregunte nada.
#[test]
fn la_pc_cuenta_de_si_al_conectar() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-propia-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let ip = std::net::Ipv4Addr::new(192, 168, 0, 240);
        mezcla.fijar_direcciones(ip.into(), &[]);
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla, None, |_| {}));
        let sesion = celular_nuevo(&servidor).await;
        let hasta = async {
            loop {
                let datos = sesion.recibir().await.unwrap();
                if let Some(Mensaje::DeEstaPc(pc)) = Mensaje::leer(&datos) {
                    return pc;
                }
            }
        };
        let pc = tokio::time::timeout(Duration::from_secs(2), hasta).await.expect("la PC no lo dijo");
        assert!(pc.encendida > 0);
        assert_eq!((pc.direcciones, pc.suspension), (vec![ip], None));
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

fn saludar(sesion: &Sesion, capacidades: u32) {
    let aviso = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: 34 });
    sesion.enviar(aviso.codificar().into()).unwrap();
}

fn decir_baterias(sesion: &Sesion, baterias: &[Bateria]) {
    sesion.enviar(Mensaje::Baterias(baterias.to_vec()).codificar().into()).unwrap();
}

/// La primera batería que diga la PC en `plazo`.
async fn bateria_dicha(sesion: &Sesion, plazo: Duration) -> Option<Vec<Bateria>> {
    let hasta = async {
        loop {
            let datos = sesion.recibir().await.unwrap();
            if let Some(Mensaje::Baterias(baterias)) = Mensaje::leer(&datos) {
                return baterias;
            }
        }
    };
    tokio::time::timeout(plazo, hasta).await.ok()
}

/// Solo a quien sabe leerla, y sin esperar a la siguiente vuelta. La del celular
/// es de su conexión: no queda para el que entra después.
#[test]
fn las_baterias_van_en_los_dos_sentidos() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-baterias-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        // La PC que corre esto puede no tener batería.
        mezcla.fijar_bateria(|| Some((74, true)));
        let vista = Arc::new(Mutex::new(Vista::default()));
        let suya = vista.clone();
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla, None, move |aviso| {
            suya.lock().unwrap().aplicar(&aviso);
        }));
        let su_bateria = || vista.lock().unwrap().bateria;

        let primero = celular_nuevo(&servidor).await;
        saludar(&primero, 0);
        assert_eq!(bateria_dicha(&primero, Duration::from_millis(700)).await, None, "no la sabe leer");
        saludar(&primero, CAP_BATERIAS);
        assert_eq!(bateria_dicha(&primero, Duration::from_secs(2)).await, Some(vec![Bateria::propia(74, true)]));

        decir_baterias(&primero, &[Bateria::propia(62, false)]);
        hasta_que(|| su_bateria() == Some((62, false))).await;
        // Sin la suya, solo la de un aparato: el celular queda sin dato.
        let mouse = Bateria { aparato: Aparato::Mouse, nombre: "M".into(), ..Bateria::propia(45, false) };
        let lo_demas = || {
            let v = vista.lock().unwrap();
            (v.falta, v.aparatos.clone())
        };
        decir_baterias(&primero, std::slice::from_ref(&mouse));
        hasta_que(|| su_bateria().is_none()).await;
        assert_eq!(lo_demas(), (None, vec![mouse.clone()]));
        // Con la suya, y con lo que le falta.
        let falta = Some(Falta { minutos: 140, estimado: false });
        let propia = Bateria { falta, ..Bateria::propia(15, true) };
        decir_baterias(&primero, &[propia, mouse.clone()]);
        hasta_que(|| su_bateria() == Some((15, true))).await;
        assert_eq!(lo_demas(), (falta, vec![mouse]));

        let segundo = celular_nuevo(&servidor).await;
        hasta_que(|| su_bateria().is_none()).await;
        assert_eq!(lo_demas(), (None, Vec::new()));
        assert_eq!(bateria_dicha(&segundo, Duration::from_millis(500)).await, None, "aún no dijo que sabe");
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

async fn mandar_musica(sesion: &Sesion) {
    for seq in 0..30 {
        let trama = [&Trama::cabecera_musica(seq)[..], &[0xfc, 0xff, 0xfe]].concat();
        sesion.enviar(trama.into()).unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn la_musica_del_celular_va_a_su_colchon_y_cada_sesion_empieza_de_cero() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-musica-pc-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let vista = Arc::new(Mutex::new(Vista::default()));
        let suya = vista.clone();
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, move |aviso| {
            suya.lock().unwrap().aplicar(&aviso);
        }));
        let llegada = || vista.lock().unwrap().llegada.clone();
        let de_musica = || mezcla.colchon_musica.lock().unwrap().nivel();

        let primero = celular_nuevo(&servidor).await;
        // La PC dice que sabe recibirlo, aunque no sepa mandar el suyo.
        loop {
            let datos = primero.recibir().await.unwrap();
            if let Some(Mensaje::Equipo(equipo)) = Mensaje::leer(&datos) {
                assert!(equipo.capacidades & CAP_MUSICA_A_PC != 0);
                break;
            }
        }
        mandar_musica(&primero).await;
        hasta_que(|| de_musica() > 0).await;
        assert_eq!(mezcla.colchon.lock().unwrap().nivel(), 0, "la música no es voz");

        // Empezar a enviar apaga el parlante; seguir enviando, no.
        mezcla.fijar_parlante(true);
        avisar_envio(&primero, true);
        hasta_que(|| llegada() == Llegada::Suena).await;
        assert!(!mezcla.parlante() && mezcla.llega_musica());
        mezcla.fijar_parlante(true);
        avisar_envio(&primero, true);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(mezcla.parlante(), "lo que se enciende después en la PC se queda");

        mezcla.parar_musica();
        assert!(!esperar_recibe(&primero, 1).await, "sin motor no hay salida que lo toque");
        latido(&primero);
        esperar_recibe(&primero, 1).await;

        // Dejar de enviar vacía el colchón.
        avisar_envio(&primero, false);
        hasta_que(|| llegada() == Llegada::Cortado).await;
        assert!(!mezcla.llega_musica());
        assert_eq!(de_musica(), 0);

        // Lo que llegue tarde no se mezcla con el envío siguiente.
        mandar_musica(&primero).await;
        hasta_que(|| de_musica() > 0).await;
        avisar_envio(&primero, true);
        hasta_que(|| llegada() == Llegada::Suena).await;
        assert_eq!(de_musica(), 0);

        // Otro celular: ni su música, ni su «Parar».
        mandar_musica(&primero).await;
        hasta_que(|| llegada() == Llegada::Suena && de_musica() > 0).await;
        let segundo = celular_nuevo(&servidor).await;
        hasta_que(|| llegada() == Llegada::Espera).await;
        assert_eq!(de_musica(), 0);
        assert!(!mezcla.llega_musica());
        latido(&segundo);
        assert!(!esperar_recibe(&segundo, 0).await);

        // Irse enviando: se corta.
        avisar_envio(&segundo, true);
        hasta_que(|| llegada() == Llegada::Suena).await;
        segundo.cerrar();
        hasta_que(|| llegada() == Llegada::Cortado && !mezcla.llega_musica()).await;
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

fn pedir_volumen(sesion: &Sesion, n: u16, valor: u8) {
    sesion.enviar(Mensaje::Volumen { n, valor }.codificar().into()).unwrap();
}

/// Lo que llega hasta que la PC diga este volumen y este último cambio.
async fn esperar_volumen(sesion: &Sesion, quiere: (u8, u16)) {
    let mut dichos = Vec::new();
    let hasta = async {
        loop {
            let datos = sesion.recibir().await.unwrap();
            if let Some(Mensaje::Recibe { volumen, .. }) = Mensaje::leer(&datos) {
                if volumen == Some(quiere) {
                    return;
                }
                dichos.push(volumen);
            }
        }
    };
    let llego = tokio::time::timeout(Duration::from_secs(5), hasta).await;
    assert!(llego.is_ok(), "la PC no dijo {quiere:?}: {dichos:?}");
}

#[test]
fn el_celular_cambia_el_volumen_solo_mientras_envia() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-volumen-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, |_| {}));

        let i = servidor.invitar().unwrap();
        let celular = Identidad::nueva().unwrap();
        let sesion = emparejar::con(&servidor, &celular, &i).await.unwrap();
        // Lo dice sin que se lo pidan, y antes de aplicar ninguno.
        esperar_volumen(&sesion, (80, 0)).await;

        // Sin enviar no cuenta: ni cambia ni se confirma.
        pedir_volumen(&sesion, 7, 20);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(mezcla.volumen_musica(), 80);

        // Enviando, el mismo aviso repetido ya cuenta.
        avisar_envio(&sesion, true);
        hasta_que(|| mezcla.llega_musica()).await;
        pedir_volumen(&sesion, 7, 20);
        esperar_volumen(&sesion, (20, 7)).await;
        assert_eq!(mezcla.volumen_musica(), 20);

        // Si después se mueve la barra, gana, y el celular se entera solo.
        mezcla.fijar_volumen_musica(60);
        esperar_volumen(&sesion, (60, 7)).await;
        // El repetido se confirma otra vez, pero no deshace la barra; el viejo
        // y el que se pasa de 100 tampoco cambian nada.
        pedir_volumen(&sesion, 7, 20);
        esperar_volumen(&sesion, (60, 7)).await;
        pedir_volumen(&sesion, 6, 10);
        esperar_volumen(&sesion, (60, 7)).await;
        sesion.enviar(vec![2, 12, 0, 8, 101].into()).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(mezcla.volumen_musica(), 60);

        // El último que llega gana a la barra. Los dos topes valen.
        for (n, valor) in [(8, 65), (9, 100), (10, 0)] {
            pedir_volumen(&sesion, n, valor);
            esperar_volumen(&sesion, (valor, n)).await;
        }

        // Al dejar de enviar, las teclas ya no mandan en la PC.
        avisar_envio(&sesion, false);
        hasta_que(|| !mezcla.llega_musica()).await;
        pedir_volumen(&sesion, 11, 90);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(mezcla.volumen_musica(), 0);

        // Una conexión nueva empieza limpia: el volumen se queda y los números
        // vuelven a empezar, aunque el celular cuente otra vez desde 1.
        avisar_envio(&sesion, true);
        hasta_que(|| mezcla.llega_musica()).await;
        let otra = conectar(&celular, i.huella, i.direccion).await.unwrap();
        esperar_volumen(&otra, (0, 0)).await;
        // La de antes ya no cuenta.
        let _ = sesion.enviar(Mensaje::Volumen { n: 12, valor: 33 }.codificar().into());
        avisar_envio(&otra, true);
        hasta_que(|| mezcla.llega_musica()).await;
        assert_eq!(mezcla.volumen_musica(), 0);
        pedir_volumen(&otra, 1, 5);
        esperar_volumen(&otra, (5, 1)).await;
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

/// Mientras se pregunta por uno nuevo, el que está hablando no se entera.
#[test]
fn preguntar_por_uno_nuevo_no_corta_al_que_habla() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-pregunta-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let _salida = abrir(&mezcla, Destino::Muda, None).unwrap();
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, |_| {}));
        let habla = celular_nuevo(&servidor).await;

        let i = servidor.invitar().unwrap();
        let (dice, numero) = tokio::sync::oneshot::channel();
        let nuevo = tokio::spawn(async move {
            let yo = Identidad::nueva().unwrap();
            enlace::sesion::emparejar(&yo, &i, "Nuevo", |n| dice.send(n).unwrap(), std::future::pending()).await
        });
        numero.await.unwrap();
        let antes = mezcla.estado();
        hablar(&habla).await;
        let ahora = mezcla.estado();
        assert!(ahora.sonadas - antes.sonadas > 75, "{}", ahora.sonadas - antes.sonadas);
        assert_eq!(habla.corte(), None);
        let Pide::Pregunta(quien) = servidor.pide().borrow().clone() else { panic!("ya no pregunta") };
        servidor.no_es_mio(quien.n);
        assert!(nuevo.await.unwrap().is_err());
        assert_eq!(habla.corte(), None);
        mezcla.fin.store(true, Ordering::Relaxed);
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

#[test]
fn suena_lo_que_manda_un_celular_emparejado_y_tambien_al_volver() {
    let carpeta: PathBuf = std::env::temp_dir().join(format!("rustwaves-recepcion-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let _salida = abrir(&mezcla, Destino::Muda, None).unwrap();
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, |_| {}));

        // Lo que iría en el QR.
        let texto = servidor.invitar().unwrap().to_texto();
        let i = Invitacion::from_texto(&texto).unwrap();
        let celular = Identidad::nueva().unwrap();
        let sesion = emparejar::con(&servidor, &celular, &i).await.unwrap();
        hablar(&sesion).await;
        let primera = mezcla.estado().sonadas;
        assert!(primera > 50, "{primera}");
        assert_eq!(servidor.conocidos(), vec![celular.huella()]);

        sesion.cerrar();
        let sesion = conectar(&celular, i.huella, i.direccion).await.unwrap();
        hablar(&sesion).await;
        // La cuenta vuelve a empezar: sin reiniciar el colchón se tiraría medio
        // segundo y sonarían unas 50.
        let segunda = mezcla.estado().sonadas - primera;
        assert!(segunda > 75, "{segunda}");
        mezcla.fin.store(true, Ordering::Relaxed);
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}
