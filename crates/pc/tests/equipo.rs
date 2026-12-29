//! La PC dice qué versión es y qué sabe, y se entera de la del celular.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use enlace::confianza::Confianza;
use enlace::estado::{
    CAP_BATERIAS, CAP_CONTROL, CAP_ENVIAR, CAP_MEJORAS, CAP_MUSICA_A_PC, CAP_PARLANTE, CAP_POR_APP, CAP_VOLUMEN, Equipo,
    Mensaje, Mic, Pedido,
};
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar};
use enlace::voz::{LIMPIAR, Voz};
use novedad::Version;
use pc::Mezcla;
use pc::captura::{Capturar, Entrega, Fuente, Guardia};
use pc::recepcion::Aviso;

/// Que la controlen lo sabe solo en Windows.
const CONTROL: u32 = if cfg!(windows) { CAP_CONTROL } else { 0 };

fn capturar(_: &Fuente, _: Entrega) -> Result<Guardia, String> {
    Err("aquí no se captura".into())
}

/// Lo que la PC avisó del celular, y cuándo.
type Sabido = Arc<Mutex<Vec<(Duration, Option<Equipo>)>>>;

/// Lo que hace el celular en `dura`: un latido cada 300 ms, con su «Equipo» o
/// sin él. Devuelve lo que la PC dijo de sí.
async fn latir(sesion: &Sesion, suyo: Option<Equipo>, dura: Duration) -> Vec<Equipo> {
    let fin = Instant::now() + dura;
    let mut dichos = Vec::new();
    while Instant::now() < fin {
        let latido = Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Prueba".into() };
        sesion.enviar(latido.codificar().into()).unwrap();
        if let Some(equipo) = suyo {
            sesion.enviar(Mensaje::Equipo(equipo).codificar().into()).unwrap();
        }
        let _ = tokio::time::timeout(Duration::from_millis(300), async {
            while let Ok(datos) = sesion.recibir().await {
                if let Some(Mensaje::Equipo(equipo)) = Mensaje::leer(&datos) {
                    dichos.push(equipo);
                }
            }
        })
        .await;
    }
    dichos
}

/// Una PC y un celular recién emparejado con ella.
fn con_la_pc(nombre: &str, capturar: Option<Capturar>, prueba: impl AsyncFnOnce(Sesion, Sabido)) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-equipo-{nombre}-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let sabido = Sabido::default();
        let (suyo, desde) = (sabido.clone(), Instant::now());
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla, capturar, move |aviso| {
            if let Aviso::Equipo(equipo) = aviso {
                suyo.lock().unwrap().push((desde.elapsed(), equipo));
            }
        }));
        let i = servidor.invitar().unwrap();
        let celular = Identidad::nueva().unwrap();
        let sesion = conectar(&celular, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
        prueba(sesion, sabido).await;
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

#[test]
fn la_pc_dice_su_version_y_lo_que_sabe() {
    con_la_pc("sabe", Some(capturar), async |sesion, _| {
        let dichos = latir(&sesion, None, Duration::from_millis(600)).await;
        let siempre = CAP_MUSICA_A_PC | CAP_VOLUMEN | CAP_MEJORAS | CAP_BATERIAS | CAP_ENVIAR | CONTROL;
        let capacidades = CAP_PARLANTE | CAP_POR_APP | siempre;
        let esperado = Equipo { version: Version::ESTA, capacidades, android: 0 };
        assert!(dichos.len() > 1 && dichos.iter().all(|e| *e == esperado), "{dichos:?}");
    });
}

#[test]
fn una_pc_que_no_captura_no_ofrece_el_parlante() {
    con_la_pc("sin-captura", None, async |sesion, _| {
        let dichos = latir(&sesion, None, Duration::from_millis(600)).await;
        let capacidades = CAP_MUSICA_A_PC | CAP_VOLUMEN | CAP_MEJORAS | CAP_BATERIAS | CAP_ENVIAR | CONTROL;
        assert_eq!(dichos.first(), Some(&Equipo { version: Version::ESTA, capacidades, android: 0 }));
    });
}

#[test]
fn un_celular_que_no_dice_nada_es_de_antes() {
    con_la_pc("antiguo", None, async |sesion, sabido| {
        latir(&sesion, None, Duration::from_millis(4_200)).await;
        let visto = sabido.lock().unwrap().clone();
        assert_eq!(visto.len(), 1, "{visto:?}");
        assert!(visto[0].1.is_none() && visto[0].0 >= Duration::from_secs(3), "{visto:?}");
    });
}

/// Hasta la 0.4.0 el celular tira un `Pc` con un byte de más y da la PC por
/// perdida: lo nuevo de la voz no va hasta que él dice qué es.
#[test]
fn lo_nuevo_de_la_voz_solo_va_a_quien_dijo_que_es() {
    con_la_pc("mejoras", None, async |sesion, _| {
        let voz = Voz { limpiar: true, ..Voz::default() };
        sesion.enviar(Mensaje::Mejorar(Pedido { n: 1, campos: LIMPIAR, voz }).codificar().into()).unwrap();
        let suyo = Equipo { version: Version::ESTA, capacidades: 0, android: 0 };
        for (equipo, llega) in [(None, false), (Some(suyo), true)] {
            let mut largos = Vec::new();
            for _ in 0..3 {
                if let Some(equipo) = equipo {
                    sesion.enviar(Mensaje::Equipo(equipo).codificar().into()).unwrap();
                }
                let latido = Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Prueba".into() };
                sesion.enviar(latido.codificar().into()).unwrap();
                let _ = tokio::time::timeout(Duration::from_millis(200), async {
                    while let Ok(datos) = sesion.recibir().await {
                        if let Some(Mensaje::Pc { visto: 1, .. }) = Mensaje::leer(&datos) {
                            largos.push(datos.len());
                        }
                    }
                })
                .await;
            }
            assert!(!largos.is_empty() && largos.iter().all(|l| *l == 11 + usize::from(llega)), "{equipo:?}: {largos:?}");
        }
    });
}

#[test]
fn un_celular_de_ahora_se_anota_una_sola_vez() {
    con_la_pc("actual", None, async |sesion, sabido| {
        let suyo = Equipo { version: Version { mayor: 0, menor: 9, parche: 0 }, capacidades: CAP_PARLANTE, android: 0 };
        latir(&sesion, Some(suyo), Duration::from_millis(3_600)).await;
        let visto: Vec<_> = sabido.lock().unwrap().iter().map(|(_, e)| *e).collect();
        assert_eq!(visto, [Some(suyo)]);
    });
}
