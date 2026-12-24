//! Saca del colchón lo que la salida pida, en bloques de cualquier tamaño.
//! Corre en el hilo de sonido: no reserva memoria para las muestras ni escribe
//! cifras con cerrojos.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use audio::codec::Decodificador;
use audio::colchon::Paso;
use audio::reloj::Reloj;
use enlace::estado::Modo;

use crate::filtros::Filtros;
use crate::{Mezcla, cerrojo};

/// Recibe el número de cada trama que suena y cuántos milisegundos le quedan
/// por delante en la cola.
pub type Testigo = Box<dyn FnMut(u32, f64) + Send>;

pub struct Reproductor {
    mezcla: Arc<Mezcla>,
    decodificador: Decodificador,
    reloj: Reloj,
    filtros: Filtros,
    /// Muestras ya listas, a la frecuencia de la salida.
    cola: VecDeque<f32>,
    frecuencia: u32,
    testigo: Option<Testigo>,
}

impl Reproductor {
    pub fn nuevo(mezcla: Arc<Mezcla>, frecuencia: u32, testigo: Option<Testigo>) -> Result<Reproductor, audio::Error> {
        Ok(Reproductor {
            mezcla,
            decodificador: Decodificador::nuevo()?,
            reloj: Reloj::para(frecuencia)?,
            filtros: Filtros::default(),
            // Cabe un segundo: no crece mientras suena.
            cola: VecDeque::with_capacity(frecuencia as usize),
            frecuencia,
            testigo,
        })
    }

    pub(crate) fn mezcla(&self) -> Arc<Mezcla> {
        self.mezcla.clone()
    }

    /// Llena `salida` (mono). Lo que no haya se completa con silencio.
    pub fn llenar(&mut self, salida: &mut [f32]) {
        let por_trama = self.frecuencia as usize / 100;
        let suelo = self.mezcla.voz().respuesta.tramas();
        {
            let mut colchon = cerrojo(&self.mezcla.colchon);
            colchon.fijar_bloque(salida.len().div_ceil(por_trama));
            colchon.fijar_suelo(suelo);
        }
        while self.cola.len() < salida.len() {
            if !self.otra_trama() {
                break;
            }
        }
        for muestra in salida.iter_mut() {
            *muestra = self.cola.pop_front().unwrap_or(0.0);
        }
        // Si la ventana está leyendo, este trozo no se dibuja: aquí no se espera.
        if let Ok(mut muestras) = self.mezcla.muestras.try_lock() {
            muestras.anotar(salida, self.frecuencia);
        }
        // Se sigue gastando la voz para que al volver no suene atrasada.
        if self.mezcla.modo() == Modo::Silenciado {
            salida.fill(0.0);
        }
    }

    fn otra_trama(&mut self) -> bool {
        let (paso, reserva, nivel, objetivo, seq) = {
            let mut colchon = cerrojo(&self.mezcla.colchon);
            let nivel = colchon.nivel();
            let paso = colchon.sacar();
            // Falta la que tocaba: la siguiente trae una copia de ella.
            let reserva = match paso {
                Paso::Perdida => colchon.proxima().map(<[u8]>::to_vec),
                _ => None,
            };
            (paso, reserva, nivel, colchon.objetivo(), colchon.ultima_sacada())
        };
        let cuenta = self.mezcla.inicio.elapsed() >= self.mezcla.calentamiento;
        let cifras = &self.mezcla.cifras;
        let sumar = |c: &AtomicU64| {
            if cuenta {
                c.fetch_add(1, Ordering::Relaxed);
            }
        };
        let (pcm, sonada) = match paso {
            Paso::Sonar(carga) => match self.decodificador.decodificar(Some(&carga)) {
                Ok(pcm) => (Ok(pcm), true),
                Err(_) => (self.decodificador.decodificar(None), false),
            },
            Paso::Perdida => {
                sumar(&cifras.perdidas);
                match reserva.and_then(|c| self.decodificador.recuperar(&c).ok()) {
                    Some(pcm) => (Ok(pcm), false),
                    None => (self.decodificador.decodificar(None), false),
                }
            }
            Paso::Vacio => {
                sumar(&cifras.vacios);
                (self.decodificador.decodificar(None), false)
            }
            Paso::Esperar => {
                sumar(&cifras.vacios);
                return false;
            }
        };
        let en_cola = self.cola.len();
        let Ok(mut pcm) = pcm else {
            return false;
        };
        self.filtros.aplicar(&self.mezcla.voz(), &mut pcm);
        let Ok(corregido) = self.reloj.corregir(nivel, objetivo, &pcm) else {
            return false;
        };
        self.cola.extend(corregido);
        cifras.nivel.store(nivel as u64, Ordering::Relaxed);
        cifras.objetivo.store(objetivo as u64, Ordering::Relaxed);
        cifras.factor.store(self.reloj.factor().to_bits(), Ordering::Relaxed);
        if sonada {
            cifras.sonadas.fetch_add(1, Ordering::Relaxed);
            if let (true, Some(testigo)) = (cuenta, &mut self.testigo) {
                testigo(seq, en_cola as f64 * 1000.0 / f64::from(self.frecuencia));
            }
        }
        true
    }
}
