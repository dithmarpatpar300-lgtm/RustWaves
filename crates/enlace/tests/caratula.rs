//! La carátula va por su propio canal sin molestar al sonido.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{MAX_CARATULA, Servidor, Sesion, conectar};
use tokio::time::{sleep, timeout};

const PLAZO: Duration = Duration::from_secs(5);

struct Carpeta(PathBuf);
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Las dos puntas de una conexión: el celular y la PC.
async fn pareja(nombre: &str) -> (Sesion, Sesion, Arc<Servidor>, Carpeta) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-caratula-{}-{nombre}", std::process::id()));
    let _ = std::fs::remove_dir_all(&carpeta);
    std::fs::create_dir_all(&carpeta).unwrap();
    let carpeta = Carpeta(carpeta);
    let confianza = Confianza::cargar(&carpeta.0.join("confianza.txt")).unwrap();
    let abierto = Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap());
    let servidor = Arc::new(abierto.unwrap());
    let i = servidor.invitar().unwrap();
    let espera = tokio::spawn({
        let servidor = servidor.clone();
        async move { servidor.aceptar().await.unwrap() }
    });
    let yo = Identidad::nueva().unwrap();
    let celular = conectar(&yo, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
    (celular, espera.await.unwrap(), servidor, carpeta)
}

fn imagen(largo: usize) -> Vec<u8> {
    (0..largo).map(|i| (i % 251) as u8).collect()
}

async fn llega(celular: &Sesion) -> (u16, Vec<u8>) {
    timeout(PLAZO, celular.recibir_caratula()).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn llegan_enteras_y_en_orden() {
    let (celular, pc, _s, _c) = pareja("enteras").await;
    let (una, otra) = (imagen(1), imagen(MAX_CARATULA));
    let envio = tokio::spawn({
        let (una, otra) = (una.clone(), otra.clone());
        async move {
            pc.enviar_caratula(7, &una).await.unwrap();
            pc.enviar_caratula(40_000, &otra).await.unwrap();
            pc
        }
    });
    assert_eq!(llega(&celular).await, (7, una));
    assert_eq!(llega(&celular).await, (40_000, otra));
    envio.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn vacia_o_demasiado_grande_no_sale() {
    let (celular, pc, _s, _c) = pareja("tope").await;
    assert!(pc.enviar_caratula(1, &[]).await.is_err());
    assert!(pc.enviar_caratula(1, &imagen(MAX_CARATULA + 1)).await.is_err());
    assert!(timeout(Duration::from_millis(300), celular.recibir_caratula()).await.is_err());
}

/// Si cambia la canción se deja la que iba: la mitad que llegó no se enseña.
#[tokio::test(flavor = "multi_thread")]
async fn la_que_se_corta_no_cuenta() {
    let (celular, pc, _s, _c) = pareja("corte").await;
    let grande = imagen(MAX_CARATULA);
    let recibe = tokio::spawn(async move { llega(&celular).await });
    assert!(timeout(Duration::from_millis(70), pc.enviar_caratula(1, &grande)).await.is_err());
    timeout(PLAZO, pc.enviar_caratula(2, b"nueva")).await.unwrap().unwrap();
    assert_eq!(recibe.await.unwrap(), (2, b"nueva".to_vec()));
}

/// El celular no puede abrirle canales a la PC.
#[tokio::test(flavor = "multi_thread")]
async fn solo_van_de_la_pc_al_celular() {
    let (celular, _pc, _s, _c) = pareja("sentido").await;
    assert!(timeout(Duration::from_millis(300), celular.enviar_caratula(1, b"no")).await.is_err());
}

/// Con la imagen más grande de camino, el sonido llega entero y a su hora.
#[tokio::test(flavor = "multi_thread")]
async fn el_sonido_no_espera_a_la_caratula() {
    const PAQUETES: usize = 100;
    let (celular, pc, _s, _c) = pareja("sonido").await;
    let (celular, pc) = (Arc::new(celular), Arc::new(pc));
    let caratula = tokio::spawn({
        let pc = pc.clone();
        async move { pc.enviar_caratula(1, &imagen(MAX_CARATULA)).await.unwrap() }
    });
    let recibe = tokio::spawn({
        let celular = celular.clone();
        async move { llega(&celular).await.1.len() }
    });
    let salida = Instant::now();
    let oye = tokio::spawn(async move {
        let mut peor = Duration::ZERO;
        for _ in 0..PAQUETES {
            let datos = timeout(PLAZO, celular.recibir()).await.expect("se perdió sonido").unwrap();
            let mandado = Duration::from_micros(u64::from_be_bytes(datos[..8].try_into().unwrap()));
            peor = peor.max(salida.elapsed().saturating_sub(mandado));
        }
        peor
    });
    for _ in 0..PAQUETES {
        let mut datos = vec![0u8; 400];
        datos[..8].copy_from_slice(&(salida.elapsed().as_micros() as u64).to_be_bytes());
        pc.enviar(Bytes::from(datos)).unwrap();
        sleep(Duration::from_millis(5)).await;
    }
    let peor = oye.await.unwrap();
    assert!(peor < Duration::from_millis(100), "{peor:?}");
    caratula.await.unwrap();
    assert_eq!(recibe.await.unwrap(), MAX_CARATULA);
}
