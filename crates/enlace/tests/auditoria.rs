//! Un caso por cada hallazgo importante de la auditoría del enlace.

use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use enlace::Error;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar, configuracion_cliente};
use tokio::time::timeout;

const LOCAL: &str = "127.0.0.1:0";
const PLAZO: Duration = Duration::from_secs(5);

struct Carpeta(PathBuf);
impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let d = std::env::temp_dir().join(format!("rustwaves-audit-{}-{nombre}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Carpeta(d)
    }
    fn archivo(&self) -> PathBuf {
        self.0.join("confianza.txt")
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn servidor(c: &Carpeta) -> Arc<Servidor> {
    let confianza = Confianza::cargar(&c.archivo()).unwrap();
    let id = Identidad::nueva().unwrap();
    Arc::new(Servidor::abrir(id, confianza, LOCAL.parse().unwrap()).unwrap())
}

async fn emparejar(s: &Arc<Servidor>, id: &Identidad) -> (Sesion, Sesion) {
    let i = s.invitar().unwrap();
    let otro = s.clone();
    let espera = tokio::spawn(async move { otro.aceptar().await.unwrap() });
    let cliente = conectar(id, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
    (cliente, timeout(PLAZO, espera).await.unwrap().unwrap())
}

/// Manda audio y olvida al equipo antes de que la PC lo lea.
async fn llenar_la_cola(cliente: &Sesion) {
    for _ in 0..50 {
        cliente.enviar(Bytes::from_static(b"voz")).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn olvidar_descarta_lo_que_estaba_en_cola() {
    let c = Carpeta::nueva("cola");
    let s = servidor(&c);
    let yo = Identidad::nueva().unwrap();
    let (cliente, pc) = emparejar(&s, &yo).await;
    llenar_la_cola(&cliente).await;
    s.olvidar(&yo.huella()).unwrap();
    assert!(timeout(PLAZO, pc.recibir()).await.unwrap().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn olvidar_corta_aunque_falle_el_disco() {
    let c = Carpeta::nueva("disco");
    let s = servidor(&c);
    let yo = Identidad::nueva().unwrap();
    let huella_pc = s.invitar().unwrap().huella;
    let (cliente, _pc) = emparejar(&s, &yo).await;
    std::fs::create_dir(c.0.join("confianza.tmp")).unwrap();
    assert!(matches!(s.olvidar(&yo.huella()), Err(Error::Disco(_))));
    assert!(timeout(PLAZO, cliente.recibir()).await.unwrap().is_err(), "la sesión sigue viva");
    assert!(conectar(&yo, huella_pc, s.direccion(), Saludo::Conocido).await.is_err(), "volvió a entrar");
}

#[test]
fn si_no_se_puede_guardar_el_archivo_anterior_queda_intacto() {
    let c = Carpeta::nueva("intacto");
    let primera = Identidad::nueva().unwrap().huella();
    let mut confianza = Confianza::cargar(&c.archivo()).unwrap();
    confianza.recordar(primera).unwrap();
    let antes = std::fs::read_to_string(c.archivo()).unwrap();
    std::fs::create_dir(c.0.join("confianza.tmp")).unwrap();
    assert!(confianza.recordar(Identidad::nueva().unwrap().huella()).is_err());
    assert_eq!(std::fs::read_to_string(c.archivo()).unwrap(), antes);
}

#[tokio::test(flavor = "multi_thread")]
async fn soltar_la_sesion_de_la_pc_la_cierra() {
    let c = Carpeta::nueva("soltar");
    let s = servidor(&c);
    let (cliente, pc) = emparejar(&s, &Identidad::nueva().unwrap()).await;
    drop(pc);
    let visto = timeout(Duration::from_secs(2), cliente.recibir()).await;
    assert!(visto.expect("el celular sigue conectado").is_err());
}

/// Primeros paquetes repetidos desde otras direcciones, sin terminar TLS.
#[tokio::test(flavor = "multi_thread")]
async fn los_paquetes_repetidos_no_ocupan_cupos() {
    let c = Carpeta::nueva("repetidos");
    let s = servidor(&c);
    let i = s.invitar().unwrap();
    let mut paquetes = Vec::new();
    for _ in 0..6 {
        let trampa = UdpSocket::bind(LOCAL).unwrap();
        trampa.set_read_timeout(Some(PLAZO)).unwrap();
        let punto = quinn::Endpoint::client(LOCAL.parse::<SocketAddr>().unwrap()).unwrap();
        let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
        let intento = punto.connect_with(config, trampa.local_addr().unwrap(), "rustwaves").unwrap();
        let tarea = tokio::spawn(intento);
        let mut buf = [0u8; 2000];
        let (n, _) = trampa.recv_from(&mut buf).unwrap();
        paquetes.push(buf[..n].to_vec());
        tarea.abort();
        punto.close(0u32.into(), b"");
    }
    let falsos: Vec<UdpSocket> = paquetes
        .iter()
        .map(|p| {
            let u = UdpSocket::bind(LOCAL).unwrap();
            u.send_to(p, i.direccion).unwrap();
            u
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(200)).await;

    let otro = s.clone();
    let espera = tokio::spawn(async move { otro.aceptar().await.unwrap() });
    let yo = Identidad::nueva().unwrap();
    let cliente = timeout(
        Duration::from_secs(2),
        conectar(&yo, i.huella, i.direccion, Saludo::Emparejar(i.codigo)),
    )
    .await;
    let _cliente = cliente.expect("los paquetes repetidos ocupan los cupos").unwrap();
    timeout(PLAZO, espera).await.unwrap().unwrap();
    drop(falsos);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_se_conecta_fuera_de_la_red_local() {
    let yo = Identidad::nueva().unwrap();
    let huella = Identidad::nueva().unwrap().huella();
    let destino: SocketAddr = "8.8.8.8:47800".parse().unwrap();
    let r = timeout(PLAZO, conectar(&yo, huella, destino, Saludo::Conocido)).await.unwrap();
    assert!(matches!(r, Err(Error::Formato(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn un_saludo_demasiado_largo_se_corta_enseguida() {
    let c = Carpeta::nueva("largo");
    let s = servidor(&c);
    let i = s.invitar().unwrap();
    let punto = quinn::Endpoint::client(LOCAL.parse::<SocketAddr>().unwrap()).unwrap();
    let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
    let conexion = punto.connect_with(config, i.direccion, "rustwaves").unwrap().await.unwrap();
    let (mut envio, _recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&[1u8; 100]).await.unwrap();
    assert!(timeout(Duration::from_secs(1), conexion.closed()).await.is_ok());
}
