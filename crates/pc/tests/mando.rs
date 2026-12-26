//! Controlar la PC, con un celular de mentira y la conexión de verdad.

use std::sync::Arc;
use std::time::{Duration, Instant};

use enlace::confianza::Confianza;
use enlace::control::{Caso, Control, Mira, Orden};
use enlace::estado::Mensaje;
use enlace::identidad::{Huella, Identidad};
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar};
use pc::Mezcla;
use pc::captura::{CAPTURAR, Capturar, Entrega, Fuente, Guardia};

const NO: Control = Control::Permiso { puede: false, visto: 0, caso: Caso::Espera };

fn sin_captura(_: &Fuente, _: Entrega) -> Result<Guardia, String> {
    Err("aquí no se captura".into())
}

/// Una PC y un celular recién emparejado, con la huella del celular.
fn con_la_pc(nombre: &str, capturar: Capturar, prueba: impl AsyncFnOnce(Sesion, Arc<Mezcla>, Huella)) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-mando-{nombre}-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), Some(capturar), |_| ()));
        let i = servidor.invitar().unwrap();
        let celular = Identidad::nueva().unwrap();
        let sesion = conectar(&celular, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
        prueba(sesion, mezcla, celular.huella()).await;
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

fn pide(sesion: &Sesion, control: Control) {
    sesion.enviar(Mensaje::Control(control).codificar().into()).unwrap();
}

/// Lo que la PC dice de esto en `dura`.
async fn oye(sesion: &Sesion, dura: Duration) -> Vec<Control> {
    let mut dichos = Vec::new();
    let _ = tokio::time::timeout(dura, async {
        while let Ok(datos) = sesion.recibir().await {
            if let Some(Mensaje::Control(control)) = Mensaje::leer(&datos) {
                dichos.push(control);
            }
        }
    })
    .await;
    dichos
}

#[test]
fn a_un_celular_sin_permiso_solo_se_le_dice_que_no() {
    con_la_pc("sin-permiso", sin_captura, async |sesion, mezcla, _| {
        // El permiso de otro no le sirve.
        mezcla.permitir(Some(Huella([9; 32])));
        pide(&sesion, Control::Mirar { que: Mira::Hoja, baile: true, programa: 0 });
        pide(&sesion, Control::Mandar { n: 1, programa: 0, orden: Orden::Pausar });
        pide(&sesion, Control::Mover { n: 1, programa: 0, valor: 50 });
        let dichos = oye(&sesion, Duration::from_millis(1_500)).await;
        // Sin imprimirlos: si esto fallara, llevarían títulos de verdad.
        assert!(dichos == [NO, NO], "{} avisos", dichos.len());
    });
}

/// De punta a punta con la música de esta PC: solo a mano (`--ignored`). Solo
/// mira, no manda ninguna orden, y no imprime ni títulos ni artistas.
#[test]
#[ignore = "lee la música, los volúmenes y el sonido de esta PC"]
fn con_permiso_llega_lo_que_suena_y_al_quitarlo_no_llega_nada_mas() {
    con_la_pc("de-verdad", CAPTURAR.expect("aquí no se sabe"), async |sesion, mezcla, celular| {
        mezcla.permitir(Some(celular));
        let desde = Instant::now();
        let mirar = Control::Mirar { que: Mira::Hoja, baile: true, programa: 0 };
        let mirando = async {
            let mut dichos = Vec::new();
            while desde.elapsed() < Duration::from_secs(6) {
                pide(&sesion, mirar.clone());
                dichos.extend(oye(&sesion, Duration::from_secs(1)).await);
            }
            dichos
        };
        let imagen = tokio::time::timeout(Duration::from_secs(6), sesion.recibir_caratula());
        let (dichos, imagen) = tokio::join!(mirando, imagen);
        let cuantos = |cual: fn(&Control) -> bool| dichos.iter().filter(|c| cual(c)).count();
        println!(
            "en 6 s: permiso {}, medio {}, medios {}, volúmenes {}, baile {}",
            cuantos(|c| matches!(c, Control::Permiso { puede: true, .. })),
            cuantos(|c| matches!(c, Control::Medio(Some(_)))),
            cuantos(|c| matches!(c, Control::Medios(_))),
            cuantos(|c| matches!(c, Control::Volumenes { .. })),
            cuantos(|c| matches!(c, Control::Baile(_))),
        );
        let imagen = imagen.ok().and_then(Result::ok).map(|(n, bytes)| (n, bytes.len()));
        println!("carátula (número y bytes): {imagen:?}");
        assert!(dichos.iter().any(|c| matches!(c, Control::Medio(_))));

        mezcla.permitir(None);
        pide(&sesion, mirar);
        let dichos = oye(&sesion, Duration::from_secs(2)).await;
        let no = dichos.iter().position(|c| *c == NO).expect("no se dijo");
        assert!(dichos[no..].iter().all(|c| *c == NO), "salió algo después de quitarlo");
    });
}
