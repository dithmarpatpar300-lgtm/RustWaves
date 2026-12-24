//! Un celular de mentira empareja, manda un tono, se va y vuelve.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use audio::MUESTRAS;
use audio::codec::Codificador;
use audio::trama::Trama;
use bytes::Bytes;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::protocolo::Saludo;
use enlace::sesion::{Corte, Servidor, Sesion, conectar};
use pc::{Destino, Mezcla, abrir};

async fn hablar(sesion: &Sesion) {
    let mut c = Codificador::nuevo().unwrap();
    for seq in 0..100 {
        let carga = c.codificar(&[1000; MUESTRAS]).unwrap();
        sesion.enviar(Bytes::from(Trama { seq, carga }.codificar())).unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn emparejar(servidor: &Servidor) -> Sesion {
    let i = servidor.invitar().unwrap();
    let celular = Identidad::nueva().unwrap();
    conectar(&celular, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap()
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

        let primero = emparejar(&servidor).await;
        let segundo = emparejar(&servidor).await;
        assert_eq!(fin(&primero).await, Some(Corte::Reemplazado));
        assert_eq!(segundo.corte(), None);
        for huella in servidor.conocidos() {
            servidor.olvidar(&huella).unwrap();
        }
        assert_eq!(fin(&segundo).await, Some(Corte::Olvidado));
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
        let sesion = conectar(&celular, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
        hablar(&sesion).await;
        let primera = mezcla.estado().sonadas;
        assert!(primera > 50, "{primera}");
        assert_eq!(servidor.conocidos(), vec![celular.huella()]);

        sesion.cerrar();
        let sesion = conectar(&celular, i.huella, i.direccion, Saludo::Conocido).await.unwrap();
        hablar(&sesion).await;
        // La cuenta vuelve a empezar: sin reiniciar el colchón se tiraría medio
        // segundo y sonarían unas 50.
        let segunda = mezcla.estado().sonadas - primera;
        assert!(segunda > 75, "{segunda}");
        mezcla.fin.store(true, Ordering::Relaxed);
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}
