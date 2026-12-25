//! El colchón: ordena lo que llega, marca las pérdidas y guarda lo justo
//! según lo irregular que esté la red.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use crate::trama::Trama;

/// Duración de una trama, en milisegundos.
const TRAMA_MS: f64 = 10.0;
const MINIMO: usize = 2;
const MAXIMO: usize = 12;
/// Cuánto puede pasarse del objetivo antes de tirar lo más viejo.
const MARGEN: usize = 4;
/// Tramas seguidas que se disimulan con el colchón vacío antes de reiniciar.
const DISIMULO: u8 = 5;
/// Un salto de secuencia mayor que esto (5 s) no es de la red, salvo que venga
/// tras un corte y el colchón ya esté vacío.
const SALTO: u32 = 500;
/// Tras tantos paquetes seguidos fuera de lugar (0,5 s), se empieza de nuevo:
/// el emisor reinició su cuenta.
const DESFASE: u8 = 50;
/// Llegadas que se miran para medir la irregularidad (2 s).
const VENTANA: usize = 200;
/// Con margen adaptable: hasta cuánto crece por un atraso (200 ms).
const PICO_MAXIMO: usize = 20;
/// Llegadas sin un atraso así de grande antes de empezar a olvidarlo (2 min):
/// los atascos del wifi suelen repetirse.
const CALMA: u32 = 12_000;
/// Pasada la calma, cada cuántas llegadas se baja una trama (10 s).
const OLVIDO: u32 = 1_000;
/// Con margen adaptable, cuánto puede sobrar antes de tirar: una ráfaga se
/// gasta poco a poco con el ajuste de reloj.
const MARGEN_ADAPTABLE: usize = 20;
/// Más atraso que este no es la red que titubea sino un corte: no se aprende.
const CORTE_MS: f64 = 1000.0;
/// El de la música que llega a la PC, que aguanta más retraso: espera 250 ms,
/// aprende hasta 600 y un atraso así de largo ya es un corte.
const SUELO_LARGO: usize = 25;
const MAXIMO_LARGO: usize = 60;
const CORTE_LARGO_MS: f64 = 600.0;

#[derive(Debug, PartialEq, Eq)]
pub enum Paso {
    Sonar(Vec<u8>),
    /// Falta esta trama y ya llegaron otras después.
    Perdida,
    /// No hay nada que sonar: se disimula sin avanzar, y lo que venga con
    /// atraso sonará.
    Vacio,
    /// Aún no hay bastante para sonar.
    Esperar,
}

pub struct Colchon {
    tramas: BTreeMap<u64, Vec<u8>>,
    /// La siguiente por sonar; lo anterior ya es tarde.
    siguiente: u64,
    /// El número extendido más alto visto, para seguir la vuelta de `u32`.
    ultimo: Option<u64>,
    /// Tiempo de viaje relativo de las últimas llegadas, en milisegundos.
    viajes: VecDeque<f64>,
    objetivo: usize,
    sonando: bool,
    /// Cuántas veces seguidas se ha encontrado vacío.
    vacio: u8,
    /// Tramas que la salida pide de una vez.
    bloque: usize,
    /// Paquetes seguidos tardíos o con un salto imposible.
    fuera: u8,
    /// Lo mínimo que se guarda, aunque la red vaya bien.
    suelo: usize,
    /// Si el margen crece con los atrasos grandes y sueltos, que la medida
    /// corriente no ve.
    adaptable: bool,
    /// Tramas que pide el peor atraso reciente.
    pico: usize,
    /// Llegadas desde el último atraso del tamaño de `pico`.
    calma: u32,
    /// Hasta dónde pueden crecer el objetivo y `pico`, y desde qué atraso es
    /// un corte.
    maximo: usize,
    pico_maximo: usize,
    corte_ms: f64,
}

impl Colchon {
    pub fn nuevo() -> Colchon {
        Colchon {
            tramas: BTreeMap::new(),
            siguiente: 0,
            ultimo: None,
            viajes: VecDeque::with_capacity(VENTANA),
            objetivo: MINIMO,
            sonando: false,
            vacio: 0,
            bloque: 1,
            fuera: 0,
            suelo: MINIMO,
            adaptable: false,
            pico: 0,
            calma: 0,
            maximo: MAXIMO,
            pico_maximo: PICO_MAXIMO,
            corte_ms: CORTE_MS,
        }
    }

    pub fn largo() -> Colchon {
        Colchon {
            objetivo: SUELO_LARGO,
            suelo: SUELO_LARGO,
            adaptable: true,
            maximo: MAXIMO_LARGO,
            pico_maximo: MAXIMO_LARGO,
            corte_ms: CORTE_LARGO_MS,
            ..Colchon::nuevo()
        }
    }

    /// Cuántas tramas guardar como mínimo: menos es menos retraso, más aguanta
    /// mejor una red floja.
    pub fn fijar_suelo(&mut self, tramas: usize) {
        let tramas = tramas.clamp(MINIMO, self.maximo);
        if tramas != self.suelo {
            self.suelo = tramas;
            // Al bajar, la siguiente medida lo acomoda.
            self.objetivo = self.objetivo.max(tramas + self.bloque - 1);
        }
    }

    /// Para la música: el margen crece cuando la red se atasca, baja despacio
    /// cuando se calma, y lo que sobra tras una ráfaga no se salta.
    pub fn adaptar(&mut self) {
        self.adaptable = true;
    }

    /// Cuántas tramas pide la salida de una vez: el colchón tiene que
    /// cubrirlas además de la irregularidad de la red.
    pub fn fijar_bloque(&mut self, tramas: usize) {
        let tramas = tramas.clamp(1, MAXIMO);
        if tramas != self.bloque {
            self.objetivo = self.objetivo + tramas - self.bloque;
            self.bloque = tramas;
        }
    }

    pub fn meter(&mut self, t: Trama, llegada: Duration) {
        let salto = self.ultimo.map_or(0, |u| t.seq.wrapping_sub(u as u32).cast_signed());
        let lejos = salto.unsigned_abs() > SALTO;
        let tardia = !lejos && self.ultimo.is_some() && self.extension(t.seq) < self.siguiente;
        if lejos || tardia {
            self.fuera += 1;
            // Vacío y callado, un salto hacia adelante es lo que sigue a un
            // corte largo: esperar solo perdería su principio.
            let tras_corte = lejos && salto > 0 && self.tramas.is_empty() && !self.sonando;
            if !tras_corte && self.fuera < DESFASE {
                return;
            }
            // La red sigue igual de irregular: se conserva el objetivo.
            *self = Colchon {
                objetivo: self.objetivo,
                bloque: self.bloque,
                suelo: self.suelo,
                adaptable: self.adaptable,
                pico: self.pico,
                maximo: self.maximo,
                pico_maximo: self.pico_maximo,
                corte_ms: self.corte_ms,
                ..Colchon::nuevo()
            };
        }
        self.fuera = 0;
        let seq = self.extension(t.seq);
        self.ultimo = Some(self.ultimo.map_or(seq, |u| u.max(seq)));
        self.medir(seq, llegada);
        if seq < self.siguiente {
            return;
        }
        self.tramas.insert(seq, t.carga);
        let margen = if self.adaptable { MARGEN_ADAPTABLE } else { MARGEN };
        if self.tramas.len() > self.objetivo + margen + self.bloque - 1 {
            while self.tramas.len() > self.objetivo {
                if let Some((viejo, _)) = self.tramas.pop_first() {
                    self.siguiente = viejo + 1;
                }
            }
        }
    }

    /// Se llama una vez cada 10 ms.
    pub fn sacar(&mut self) -> Paso {
        let Some(&primera) = self.tramas.keys().next() else {
            // Un atraso corto no debe reiniciar el colchón: se disimula un
            // rato, y ese rato queda guardado como margen.
            if self.sonando && self.vacio < DISIMULO {
                self.vacio += 1;
                return Paso::Vacio;
            }
            self.sonando = false;
            return Paso::Esperar;
        };
        self.vacio = 0;
        if !self.sonando {
            if self.tramas.len() < self.objetivo {
                return Paso::Esperar;
            }
            self.sonando = true;
            self.siguiente = primera;
        }
        // Un salto mayor que todo el colchón no se rellena con pérdidas.
        if primera - self.siguiente > (self.maximo + MARGEN) as u64 {
            self.siguiente = primera;
        }
        let actual = self.siguiente;
        self.siguiente += 1;
        match self.tramas.remove(&actual) {
            Some(carga) => Paso::Sonar(carga),
            None => Paso::Perdida,
        }
    }

    /// La trama que toca sonar, si ya llegó.
    pub fn proxima(&self) -> Option<&[u8]> {
        self.tramas.get(&self.siguiente).map(Vec::as_slice)
    }

    /// Número de secuencia de lo último que se sacó (sonido o pérdida).
    pub fn ultima_sacada(&self) -> u32 {
        self.siguiente.wrapping_sub(1) as u32
    }

    pub fn nivel(&self) -> usize {
        self.tramas.len()
    }

    pub fn objetivo(&self) -> usize {
        self.objetivo
    }

    /// El número de secuencia sin la vuelta de `u32`.
    fn extension(&self, seq: u32) -> u64 {
        // Se empieza lejos de cero para que "anterior a la primera" no dé negativo.
        let ultimo = self.ultimo.unwrap_or((1 << 32) + u64::from(seq));
        ultimo.saturating_add_signed(i64::from(seq.wrapping_sub(ultimo as u32).cast_signed()))
    }

    fn medir(&mut self, seq: u64, llegada: Duration) {
        if self.viajes.len() == VENTANA {
            self.viajes.pop_front();
        }
        // El reloj del emisor es otro: solo importa la diferencia entre viajes.
        let base = (seq as i64 - (1i64 << 32)) as f64 * TRAMA_MS;
        self.viajes.push_back(llegada.as_secs_f64() * 1000.0 - base);
        let mejor = self.viajes.iter().copied().fold(f64::INFINITY, f64::min);
        // Sin ordenar todo ni reservar: el hilo de sonido espera este cerrojo.
        let mut desvios = [0.0f64; VENTANA];
        let n = self.viajes.len();
        for (d, v) in desvios.iter_mut().zip(&self.viajes) {
            *d = v - mejor;
        }
        let (_, &mut p95, _) = desvios[..n].select_nth_unstable_by((n - 1) * 95 / 100, f64::total_cmp);
        let red = ((p95 / TRAMA_MS).ceil() as usize + 1).clamp(self.suelo, self.maximo);
        if self.adaptable {
            self.recordar(self.viajes[n - 1] - mejor);
        }
        self.objetivo = red.max(self.pico) + self.bloque - 1;
    }

    /// Guarda el peor atraso reciente y lo va olvidando.
    fn recordar(&mut self, atraso_ms: f64) {
        if atraso_ms >= self.corte_ms {
            return;
        }
        let pide = ((atraso_ms / TRAMA_MS).ceil() as usize + 1).min(self.pico_maximo);
        if pide >= self.pico {
            self.pico = pide;
            self.calma = 0;
        } else {
            self.calma += 1;
            if self.calma == CALMA {
                self.pico -= 1;
                self.calma -= OLVIDO;
            }
        }
    }
}

impl Default for Colchon {
    fn default() -> Colchon {
        Colchon::nuevo()
    }
}
