use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::{Codigo, Invitacion};
use enlace::protocolo::{Saludo, codificar};
use enlace::sesion::{Servidor, Sesion, conectar, configuracion_cliente};
use tokio::time::timeout;

#[path = "comun/emparejar.rs"]
mod emparejar;

const LOCAL: &str = "127.0.0.1:0";
const PLAZO: Duration = Duration::from_secs(5);

struct Carpeta(PathBuf);
impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let d = std::env::temp_dir().join(format!("rustwaves-enlace-{}-{nombre}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Carpeta(d)
    }
    fn confianza(&self) -> Confianza {
        Confianza::cargar(&self.0.join("confianza.txt")).unwrap()
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn servidor(c: &Carpeta, id: Identidad) -> Arc<Servidor> {
    Arc::new(Servidor::abrir(id, c.confianza(), LOCAL.parse().unwrap()).unwrap())
}

fn aceptar(s: &Arc<Servidor>) -> tokio::task::JoinHandle<Sesion> {
    let s = s.clone();
    tokio::spawn(async move { s.aceptar().await.unwrap() })
}

/// Empareja `id` con el servidor y devuelve las dos puntas.
async fn pareja(s: &Arc<Servidor>, id: &Identidad) -> (Sesion, Sesion) {
    let i = s.invitar().unwrap();
    let espera = aceptar(s);
    let cliente = emparejar::con(s, id, &i).await.unwrap();
    (cliente, timeout(PLAZO, espera).await.unwrap().unwrap())
}

fn recordado(c: &Carpeta, id: &Identidad) -> bool {
    let texto = std::fs::read_to_string(c.0.join("confianza.txt")).unwrap_or_default();
    texto.contains(&id.huella().to_string())
}

async fn nadie_entra(s: &Arc<Servidor>) {
    assert!(timeout(Duration::from_secs(1), s.aceptar()).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn emparejar_y_enviar() {
    let c = Carpeta::nueva("enviar");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let yo = Identidad::nueva().unwrap();
    let (cliente, pc) = pareja(&s, &yo).await;
    assert!(pc.par() == yo.huella());
    cliente.enviar(Bytes::from_static(b"hola")).unwrap();
    assert_eq!(&timeout(PLAZO, pc.recibir()).await.unwrap().unwrap()[..], b"hola");
    pc.enviar(Bytes::from_static(b"oido")).unwrap();
    assert_eq!(&timeout(PLAZO, cliente.recibir()).await.unwrap().unwrap()[..], b"oido");
}

#[tokio::test(flavor = "multi_thread")]
async fn un_equipo_recordado_vuelve_sin_codigo() {
    let c = Carpeta::nueva("vuelve");
    let pc_clave = Identidad::nueva().unwrap();
    let huella_pc = pc_clave.huella();
    let yo = Identidad::nueva().unwrap();
    let s = servidor(&c, pc_clave);
    let _sesiones = pareja(&s, &yo).await;

    let espera = aceptar(&s);
    conectar(&yo, huella_pc, s.direccion()).await.unwrap();
    timeout(PLAZO, espera).await.unwrap().unwrap();

    // Otro servidor sobre el mismo archivo de confianza, con el primero ya cerrado.
    drop(s);
    let s2 = servidor(&c, Identidad::nueva().unwrap());
    let i = s2.invitar().unwrap();
    let espera = aceptar(&s2);
    conectar(&yo, i.huella, i.direccion).await.unwrap();
    timeout(PLAZO, espera).await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn un_desconocido_sin_codigo_no_entra() {
    let c = Carpeta::nueva("desconocido");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let intruso = Identidad::nueva().unwrap();
    assert!(conectar(&intruso, i.huella, i.direccion).await.is_err());
    assert!(emparejar::con(&s, &intruso, &Invitacion { codigo: Codigo([0; 16]), ..i }).await.is_err());
    nadie_entra(&s).await;
    assert!(!recordado(&c, &intruso));
}

#[tokio::test(flavor = "multi_thread")]
async fn la_invitacion_no_sirve_dos_veces() {
    let c = Carpeta::nueva("dos-veces");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let primero = Identidad::nueva().unwrap();
    let segundo = Identidad::nueva().unwrap();
    let _a = emparejar::con(&s, &primero, &i).await.unwrap();
    assert!(emparejar::con(&s, &segundo, &i).await.is_err());
    assert!(!recordado(&c, &segundo));
}

#[tokio::test(flavor = "multi_thread")]
async fn el_cliente_rechaza_a_una_pc_falsa() {
    let c = Carpeta::nueva("falsa");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let otra = Identidad::nueva().unwrap().huella();
    let yo = Identidad::nueva().unwrap();
    assert!(emparejar::con(&s, &yo, &Invitacion { huella: otra, ..i }).await.is_err());
    nadie_entra(&s).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_enviado_antes_de_autorizar_no_llega() {
    let c = Carpeta::nueva("antes");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let yo = Identidad::nueva().unwrap();
    let espera = aceptar(&s);

    let punto = quinn::Endpoint::client(LOCAL.parse::<SocketAddr>().unwrap()).unwrap();
    let config = configuracion_cliente(&yo, i.huella).unwrap();
    let conexion = punto.connect_with(config, i.direccion, "rustwaves").unwrap().await.unwrap();
    conexion.send_datagram(Bytes::from_static(b"antes")).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (mut envio, mut recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(&Saludo::Emparejar { codigo: i.codigo, nombre: Some("Prueba".into()) })).await.unwrap();
    envio.finish().unwrap();
    let mut pide = [0u8; 5];
    recibo.read_exact(&mut pide).await.unwrap();
    // Con el número ya a la vista tampoco entra nada.
    conexion.send_datagram(Bytes::from_static(b"esperando")).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    emparejar::escribir(&s, pide[1..].try_into().unwrap());
    assert_eq!(recibo.read_to_end(1).await.unwrap(), [0]);

    let pc = timeout(PLAZO, espera).await.unwrap().unwrap();
    conexion.send_datagram(Bytes::from_static(b"despues")).unwrap();
    assert_eq!(&timeout(PLAZO, pc.recibir()).await.unwrap().unwrap()[..], b"despues");
}

#[tokio::test(flavor = "multi_thread")]
async fn olvidar_expulsa() {
    let c = Carpeta::nueva("olvidar");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let yo = Identidad::nueva().unwrap();
    let huella_pc = s.invitar().unwrap().huella;
    let (cliente, _pc) = pareja(&s, &yo).await;
    s.olvidar(&yo.huella()).unwrap();
    assert!(timeout(PLAZO, cliente.recibir()).await.unwrap().is_err(), "la sesión abierta sigue viva");
    assert!(conectar(&yo, huella_pc, s.direccion()).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn las_conexiones_mudas_no_bloquean() {
    let c = Carpeta::nueva("mudas");
    let s = servidor(&c, Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let mut mudas = Vec::new();
    for _ in 0..6 {
        let punto = quinn::Endpoint::client(LOCAL.parse::<SocketAddr>().unwrap()).unwrap();
        let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
        let intento = punto.connect_with(config, i.direccion, "rustwaves").unwrap();
        mudas.push(tokio::spawn(async move {
            let conexion = intento.await;
            tokio::time::sleep(Duration::from_secs(30)).await;
            drop((conexion, punto));
        }));
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let espera = aceptar(&s);
    let yo = Identidad::nueva().unwrap();
    let cliente = timeout(
        Duration::from_secs(7),
        emparejar::con(&s, &yo, &i),
    )
    .await;
    assert!(cliente.expect("tardó demasiado").is_ok());
    timeout(PLAZO, espera).await.unwrap().unwrap();
    mudas.iter().for_each(|m| m.abort());
}

#[tokio::test]
async fn no_se_escucha_fuera_de_la_red_local() {
    let c = Carpeta::nueva("fuera");
    for dir in ["0.0.0.0:0", "8.8.8.8:0"] {
        let id = Identidad::nueva().unwrap();
        assert!(Servidor::abrir(id, c.confianza(), dir.parse().unwrap()).is_err(), "{dir}");
    }
}
