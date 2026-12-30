//! Los detalles menores de la auditoría del enlace.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use enlace::Error;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::{Codigo, Pendiente};
use enlace::protocolo::{Saludo, codificar};
use enlace::sesion::{Servidor, Sesion, configuracion_cliente};
use tokio::time::timeout;

#[path = "comun/emparejar.rs"]
mod emparejar;

const LOCAL: &str = "127.0.0.1:0";
const PLAZO: Duration = Duration::from_secs(5);

struct Carpeta(PathBuf);
impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let d = std::env::temp_dir().join(format!("rustwaves-menor-{}-{nombre}", std::process::id()));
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

async fn pareja(s: &Arc<Servidor>, id: &Identidad) -> (Sesion, Sesion) {
    let i = s.invitar().unwrap();
    let otro = s.clone();
    let espera = tokio::spawn(async move { otro.aceptar().await.unwrap() });
    let cliente = emparejar::con(s, id, &i).await.unwrap();
    (cliente, timeout(PLAZO, espera).await.unwrap().unwrap())
}

#[test]
fn m1_un_archivo_vacio_o_cortado_da_error() {
    let c = Carpeta::nueva("cortado");
    std::fs::write(c.archivo(), "").unwrap();
    assert!(Confianza::cargar(&c.archivo()).is_err(), "vacío");
    std::fs::remove_file(c.archivo()).unwrap();
    let mut confianza = Confianza::cargar(&c.archivo()).unwrap();
    confianza.recordar(Identidad::nueva().unwrap().huella()).unwrap();
    confianza.recordar(Identidad::nueva().unwrap().huella()).unwrap();
    drop(confianza);
    let entero = std::fs::read_to_string(c.archivo()).unwrap();
    let cortado = &entero[..entero.trim_end().rfind('\n').unwrap() + 1];
    std::fs::write(c.archivo(), cortado).unwrap();
    assert!(Confianza::cargar(&c.archivo()).is_err(), "cortado al final de una línea");
}

#[tokio::test(flavor = "multi_thread")]
async fn m2_si_no_se_puede_guardar_la_pc_se_entera() {
    let c = Carpeta::nueva("sin-guardar");
    let s = servidor(&c);
    let i = s.invitar().unwrap();
    std::fs::create_dir(c.0.join("confianza.tmp")).unwrap();
    let yo = Identidad::nueva().unwrap();
    assert!(emparejar::con(&s, &yo, &i).await.is_err());
    let aviso = timeout(Duration::from_secs(2), s.aceptar()).await.expect("la PC no se entera");
    assert!(matches!(aviso, Err(Error::Disco(_))));
}

#[test]
fn m3_dos_programas_no_comparten_el_archivo() {
    let c = Carpeta::nueva("doble");
    let primero = Confianza::cargar(&c.archivo()).unwrap();
    assert!(Confianza::cargar(&c.archivo()).is_err());
    drop(primero);
    assert!(Confianza::cargar(&c.archivo()).is_ok());
}

#[test]
fn m4_los_codigos_falsos_no_anulan_la_invitacion() {
    let t = std::time::Instant::now();
    let (mut p, codigo) = Pendiente::nueva(t).unwrap();
    for _ in 0..50 {
        assert!(!p.canjear(&Codigo([0; 16]), t));
    }
    assert!(p.canjear(&codigo, t));
}

#[tokio::test(flavor = "multi_thread")]
async fn m6_cancelar_u_olvidar_anulan_la_invitacion() {
    let c = Carpeta::nueva("cancelar");
    let s = servidor(&c);
    let yo = Identidad::nueva().unwrap();
    for olvidando in [false, true] {
        let i = s.invitar().unwrap();
        if olvidando {
            s.olvidar(&Identidad::nueva().unwrap().huella()).unwrap();
        } else {
            s.cancelar_invitacion();
        }
        let r = emparejar::con(&s, &yo, &i).await;
        assert!(r.is_err(), "olvidando = {olvidando}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn m7_hay_un_tope_de_ritmo() {
    let c = Carpeta::nueva("ritmo");
    let s = servidor(&c);
    let (cliente, pc) = pareja(&s, &Identidad::nueva().unwrap()).await;
    let envio = tokio::spawn(async move {
        for _ in 0..100 {
            for _ in 0..10 {
                cliente.enviar(Bytes::from_static(b"voz")).unwrap();
            }
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(PLAZO).await;
        drop(cliente);
    });
    let mut recibidos = 0;
    while let Ok(Ok(_)) = timeout(Duration::from_millis(200), pc.recibir()).await {
        recibidos += 1;
    }
    envio.abort();
    assert!((100..=450).contains(&recibidos), "llegaron {recibidos}");
}

#[tokio::test(flavor = "multi_thread")]
async fn m8_el_motivo_ajeno_no_llega_a_los_errores() {
    let c = Carpeta::nueva("motivo");
    let s = servidor(&c);
    let i = s.invitar().unwrap();
    let punto = quinn::Endpoint::client(LOCAL.parse::<SocketAddr>().unwrap()).unwrap();
    let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
    let conexion = punto.connect_with(config, i.direccion, "rustwaves").unwrap().await.unwrap();
    let (mut envio, mut recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(&Saludo::Emparejar { codigo: i.codigo, nombre: Some("Prueba".into()) })).await.unwrap();
    envio.finish().unwrap();
    let mut pide = [0u8; 5];
    recibo.read_exact(&mut pide).await.unwrap();
    emparejar::escribir(&s, pide[1..].try_into().unwrap());
    recibo.read_to_end(1).await.unwrap();
    let pc = timeout(PLAZO, s.aceptar()).await.unwrap().unwrap();
    conexion.close(9u32.into(), b"TEXTO-AJENO");
    let error = timeout(PLAZO, pc.recibir()).await.unwrap().unwrap_err().to_string();
    assert!(!error.contains("TEXTO-AJENO"), "{error}");
}
