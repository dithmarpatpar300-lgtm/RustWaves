//! Acepta al celular emparejado, mete lo que manda en el colchón y le cuenta
//! qué hace la PC con su voz.

use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::colchon::Colchon;
use audio::trama::Trama;
use enlace::Error;
use enlace::estado::{Clase, Mensaje, Mic, SILENCIO};
use enlace::identidad::Huella;
use enlace::sesion::{Corte, Servidor, Sesion};
use enlace::voz::Voz;

use crate::{Mezcla, cerrojo};

const ENTRE_SESIONES: Duration = Duration::from_millis(500);
/// Cada cuánto se mira si hay algo nuevo que contarle al celular.
const REVISION: Duration = Duration::from_millis(100);

pub enum Aviso {
    /// Con `true` si acaba de entrar canjeando el código.
    Conectado(Huella, bool),
    Desconectado(Huella, Corte),
    /// Lo que el celular dice de su micrófono y cómo se llama.
    Celular(Mic, String),
    /// Con qué micrófono escucha, si está de respaldo y cómo se llama.
    Microfono(Clase, bool, String),
    /// El celular cambió sus ajustes de voz: así quedaron.
    Voz(Voz),
    /// La sesión sigue abierta, pero hace rato que no se oye nada.
    SinNoticias,
    /// El emparejamiento era válido pero no se pudo guardar.
    NoSeGuardo(Error),
}

/// Atiende un celular a la vez: el que llega reemplaza al anterior. Termina
/// cuando el servidor se cierra o la red falla. `avisar` no debe esperar: se
/// llama desde la tarea que recibe.
pub async fn atender(servidor: Arc<Servidor>, mezcla: Arc<Mezcla>, avisar: impl Fn(Aviso) + Send + Sync + 'static) {
    let avisar = Arc::new(avisar);
    let mut actual: Option<(Arc<Sesion>, tokio::task::JoinHandle<()>)> = None;
    let mut ultimo: Option<Instant> = None;
    loop {
        let sesion = match servidor.aceptar().await {
            Ok(sesion) => sesion,
            Err(e @ Error::Disco(_)) => {
                avisar(Aviso::NoSeGuardo(e));
                continue;
            }
            Err(_) => break,
        };
        // Dos celulares que se turnan sin parar no deben ocupar toda la PC.
        if let Some(antes) = ultimo {
            tokio::time::sleep(ENTRE_SESIONES.saturating_sub(antes.elapsed())).await;
        }
        ultimo = Some(Instant::now());
        if let Some((vieja, anterior)) = actual.take() {
            vieja.reemplazar();
            anterior.abort();
            // Que no meta nada en el colchón nuevo ni avise después.
            let _ = anterior.await;
        }
        // Cada sesión cuenta sus tramas desde cero.
        *cerrojo(&mezcla.colchon) = Colchon::nuevo();
        let (mezcla, avisar) = (mezcla.clone(), avisar.clone());
        let sesion = Arc::new(sesion);
        let suya = sesion.clone();
        let tarea = tokio::spawn(async move { conversar(&suya, &mezcla, &*avisar).await });
        actual = Some((sesion, tarea));
    }
}

/// Si el pedido `n` es más nuevo que el `visto`: un datagrama que llega tarde
/// no deshace lo posterior. La cuenta da la vuelta al pasar de 65535.
fn es_posterior(n: u16, visto: u16) -> bool {
    visto == 0 || (1..32768).contains(&n.wrapping_sub(visto))
}

async fn conversar(sesion: &Sesion, mezcla: &Mezcla, avisar: &(impl Fn(Aviso) + Send + Sync)) {
    let par = sesion.par();
    avisar(Aviso::Conectado(par, sesion.por_codigo()));
    // Lo que, si cambia, se cuenta sin esperar al latido.
    let ahora = || (mezcla.modo(), mezcla.escucha(), mezcla.voz());
    // El último pedido de ajustes aplicado en esta sesión.
    let mut visto = 0;
    let contar = |visto| {
        let dicho @ (modo, escucha, voz) = ahora();
        let aviso = Mensaje::Pc { modo, senal: mezcla.senal(), escucha, visto, voz };
        // Si no sale, el siguiente aviso lo repite.
        let _ = sesion.enviar(aviso.codificar().into());
        dicho
    };
    let mut dicho = contar(visto);
    let mut oido = Instant::now();
    let mut callado = false;
    let mut revision = tokio::time::interval(REVISION);
    loop {
        tokio::select! {
            datos = sesion.recibir() => {
                let Ok(datos) = datos else { break };
                if let Ok(trama) = Trama::leer(&datos) {
                    cerrojo(&mezcla.colchon).meter(trama, mezcla.inicio.elapsed());
                } else if let Some(Mensaje::Celular { mic, pedido, nombre }) = Mensaje::leer(&datos) {
                    (oido, callado) = (Instant::now(), false);
                    avisar(Aviso::Celular(mic, nombre));
                    // Cada pedido se aplica una vez, aunque llegue repetido.
                    if let Some(p) = pedido.filter(|p| es_posterior(p.n, visto)) {
                        visto = p.n;
                        avisar(Aviso::Voz(mezcla.ajustar(p.voz, p.campos)));
                    }
                    // Se contesta cada aviso: el celular marca el ritmo.
                    dicho = contar(visto);
                } else if let Some(Mensaje::Microfono { clase, respaldo, nombre }) = Mensaje::leer(&datos) {
                    // Acompaña al latido: no se contesta.
                    avisar(Aviso::Microfono(clase, respaldo, nombre));
                }
            }
            _ = revision.tick() => {
                if ahora() != dicho {
                    dicho = contar(visto);
                }
                if !callado && oido.elapsed() >= SILENCIO {
                    callado = true;
                    avisar(Aviso::SinNoticias);
                }
            }
        }
    }
    avisar(Aviso::Desconectado(par, sesion.corte().unwrap_or(Corte::Otro)));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_pedido_repetido_o_atrasado_no_cuenta() {
        assert!(es_posterior(7, 0), "el primero de la sesión, sea cual sea");
        assert!(es_posterior(8, 7));
        assert!(es_posterior(1, u16::MAX), "al dar la vuelta");
        assert!(!es_posterior(7, 7));
        assert!(!es_posterior(6, 7));
        assert!(!es_posterior(u16::MAX, 1));
        assert!(es_posterior(201, 1), "tras perderse muchos pedidos seguidos");
    }
}
