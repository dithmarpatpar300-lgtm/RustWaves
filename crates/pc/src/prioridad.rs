//! Prioridad de tiempo real, para que el sonido no espere a otros programas.

use audio::{FRECUENCIA, MUESTRAS};
use audio_thread_priority::promote_current_thread_to_real_time;
use tokio::runtime::{Builder, Runtime};

/// Sube la prioridad de este hilo mientras viva. Devuelve si se pudo; sin
/// ella el programa funciona, con más riesgo de cortes.
pub fn subir() -> bool {
    promote_current_thread_to_real_time(MUESTRAS as u32, FRECUENCIA).is_ok()
}

/// El entorno de la red: sus hilos también reciben prioridad.
pub fn entorno() -> std::io::Result<Runtime> {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        // La prioridad no se devuelve y cada hilo que nace deja un identificador abierto en Windows. Con los
        // 10 s de Tokio, los que leen cada 10 s morirían y nacerían sin parar.
        .thread_keep_alive(std::time::Duration::from_secs(60))
        .on_thread_start(|| {
            subir();
        })
        .build()
}
