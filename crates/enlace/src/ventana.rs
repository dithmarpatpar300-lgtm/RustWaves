//! Cuánto puede ir de camino sin que la otra parte lo confirme: el sonido y,
//! aparte, el archivo que se esté enviando.
//!
//! El control de fábrica (Cubic) está hecho para archivos: tras un corte del
//! wifi espera una confirmación antes de mandar más, y el sonido sigue callado
//! varios segundos con la red ya buena.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use quinn::congestion::{Controller, ControllerFactory};

/// Con la red andando. Voz y música suman unos 40 KB por segundo: caben 300 ms
/// de ida y vuelta. Más grande, en un wifi lento la música atrasaría la voz.
const NORMAL: u64 = 16 * 1024;
/// Con la red callada se sigue mandando, así lo primero que pase ya es sonido
/// nuevo. Cubre los 10 s que tarda en darse por perdida la conexión.
const ANCHA: u64 = 512 * 1024;
/// Sin confirmaciones durante este tiempo, la red está callada.
const CALLADA: Duration = Duration::from_millis(200);

/// Lo que puede llevar de camino un archivo, por encima de lo del sonido.
const MINIMO: u64 = 4 * 1200;
const AL_EMPEZAR: u64 = 8 * 1200;
/// Con sonido, un wifi que se cae de golpe lo atrasa menos de 0,1 s; sin él no
/// lo oye nadie. Medido: ver «ensayo-del-freno» de la 0.7.0.
const TOPE_CON_SONIDO: u64 = 32 * 1024;
pub(crate) const TOPE: u64 = 512 * 1024;
/// La cola que se le deja formar al archivo.
const COLA: Duration = Duration::from_millis(8);
/// Cada cuánto se olvida la confirmación más rápida: la red cambia.
const TRAMO: Duration = Duration::from_secs(5);

/// Lo que comparten la ventana de una conexión y quien manda el archivo.
#[derive(Debug)]
pub(crate) struct Freno {
    activo: AtomicBool,
    extra: AtomicU64,
    tope: AtomicU64,
}

impl Freno {
    fn nuevo() -> Arc<Freno> {
        Arc::new(Freno {
            activo: AtomicBool::new(false),
            extra: AtomicU64::new(AL_EMPEZAR),
            tope: AtomicU64::new(TOPE_CON_SONIDO),
        })
    }

    /// El de una conexión, a partir de la copia de su ventana que da `quinn`.
    pub(crate) fn de(ventana: Box<dyn Controller>) -> Option<Arc<Freno>> {
        ventana.into_any().downcast::<Ventana>().ok().map(|v| v.freno)
    }

    pub(crate) fn empezar(&self) {
        self.extra.store(AL_EMPEZAR, Relaxed);
        self.activo.store(true, Relaxed);
    }

    pub(crate) fn acabar(&self) {
        self.activo.store(false, Relaxed);
    }

    pub(crate) fn hay_sonido(&self, hay: bool) {
        self.tope.store(if hay { TOPE_CON_SONIDO } else { TOPE }, Relaxed);
    }

    /// Bytes de archivo que pueden ir de camino.
    pub(crate) fn extra(&self) -> u64 {
        self.extra.load(Relaxed).min(self.tope.load(Relaxed))
    }
}

#[derive(Clone)]
struct Ventana {
    /// La hora de la última confirmación.
    confirmado: Instant,
    freno: Arc<Freno>,
    /// Número y hora de lo que va de camino. Solo se lleva con un archivo.
    salieron: VecDeque<(u64, Instant)>,
    /// La confirmación más rápida de este tramo y la del anterior.
    base: [Duration; 2],
    tramo: Instant,
    /// Lo de esta vuelta: la confirmación más rápida, lo que salió y lo perdido.
    vuelta: Instant,
    mejor: Duration,
    salio: u64,
    perdido: u64,
}

impl Ventana {
    fn nueva(ahora: Instant) -> Ventana {
        Ventana {
            confirmado: ahora,
            freno: Freno::nuevo(),
            salieron: VecDeque::new(),
            base: [Duration::MAX; 2],
            tramo: ahora,
            vuelta: ahora,
            mejor: Duration::MAX,
            salio: 0,
            perdido: 0,
        }
    }

    fn bytes(&self, ahora: Instant) -> u64 {
        if ahora.saturating_duration_since(self.confirmado) > CALLADA {
            return ANCHA;
        }
        NORMAL + if self.con_archivo() { self.freno.extra() } else { 0 }
    }

    fn con_archivo(&self) -> bool {
        self.freno.activo.load(Relaxed)
    }

    /// Lo que tardó en confirmarse lo más nuevo que ya llegó.
    fn anotar(&mut self, ahora: Instant, mayor: Option<u64>) {
        let mut hora = None;
        while let Some(&(n, salio)) = self.salieron.front().filter(|s| Some(s.0) <= mayor) {
            hora = (Some(n) == mayor).then_some(salio);
            self.salieron.pop_front();
        }
        let Some(hora) = hora else { return };
        let tardo = ahora.saturating_duration_since(hora);
        if ahora.saturating_duration_since(self.tramo) > TRAMO {
            (self.base, self.tramo) = ([Duration::MAX, self.base[0]], ahora);
        }
        self.base[0] = self.base[0].min(tardo);
        self.mejor = self.mejor.min(tardo);
    }

    /// Una vez por vuelta de la red: más sitio si contesta pronto, menos en
    /// cuanto se forma cola o se pierde más del 2 %.
    fn ajustar(&mut self, ahora: Instant) {
        let base = self.base[0].min(self.base[1]);
        if self.mejor == Duration::MAX || ahora.saturating_duration_since(self.vuelta) < base.max(COLA) {
            return;
        }
        let cola = self.mejor.saturating_sub(base);
        let extra = self.freno.extra();
        let nuevo = if cola > COLA {
            (extra as f64 * (COLA.as_secs_f64() / cola.as_secs_f64()).max(0.5)) as u64
        } else if self.perdido > 3 * 1200 && self.perdido > self.salio / 50 {
            extra / 10 * 7
        } else if cola >= COLA / 2 {
            extra + 1200
        } else if self.salio > extra / 4 {
            extra + extra / 4 + 1200
        } else {
            // No se está usando: no hay motivo para crecer.
            extra
        };
        self.freno.extra.store(nuevo.clamp(MINIMO, self.freno.tope.load(Relaxed)), Relaxed);
        (self.vuelta, self.mejor, self.salio, self.perdido) = (ahora, Duration::MAX, 0, 0);
    }
}

impl Controller for Ventana {
    fn on_sent(&mut self, ahora: Instant, bytes: u64, numero: u64) {
        if self.con_archivo() {
            self.salio += bytes;
            self.salieron.push_back((numero, ahora));
        } else {
            // Cada archivo mide la red desde cero.
            self.salieron.clear();
            (self.base, self.tramo) = ([Duration::MAX; 2], ahora);
            (self.vuelta, self.mejor, self.salio, self.perdido) = (ahora, Duration::MAX, 0, 0);
        }
    }

    fn on_end_acks(&mut self, ahora: Instant, _: u64, _: bool, mayor: Option<u64>) {
        self.confirmado = ahora;
        if self.con_archivo() {
            self.anotar(ahora, mayor);
            self.ajustar(ahora);
        }
    }

    // El ritmo lo pone el sonido: mandar menos por una pérdida solo lo cortaría.
    // Quien cede es el archivo.
    fn on_congestion_event(&mut self, _: Instant, _: Instant, _: bool, perdidos: u64) {
        self.perdido += perdidos;
    }

    fn on_mtu_update(&mut self, _: u16) {}

    /// Mira el reloj aquí y no al mandar: con la ventana llena no se manda
    /// nada, y nunca se abriría.
    fn window(&self) -> u64 {
        self.bytes(Instant::now())
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(self.clone())
    }

    fn initial_window(&self) -> u64 {
        NORMAL
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

pub(crate) struct Ventanas;

impl ControllerFactory for Ventanas {
    fn build(self: Arc<Self>, ahora: Instant, _: u16) -> Box<dyn Controller> {
        Box::new(Ventana::nueva(ahora))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una red que confirma cada paquete a los `tarda` ms, durante `vueltas`
    /// de 10 ms. Sigue desde `desde` y devuelve dónde quedó.
    fn red(v: &mut Ventana, desde: Instant, primero: u64, vueltas: u64, tarda: u64) -> (Instant, u64) {
        let ms = Duration::from_millis;
        for i in 0..vueltas {
            let salio = desde + ms(i * 10);
            for p in 0..40 {
                v.on_sent(salio, 1200, primero + i * 40 + p);
            }
            v.on_end_acks(salio + ms(tarda), 0, false, Some(primero + i * 40 + 39));
        }
        (desde + ms(vueltas * 10 + tarda), primero + vueltas * 40)
    }

    #[test]
    fn solo_se_abre_con_la_red_callada_y_una_confirmacion_la_cierra() {
        let inicio = Instant::now();
        let ms = |n| inicio + Duration::from_millis(n);
        let mut v = Ventana::nueva(inicio);
        assert_eq!(v.bytes(ms(200)), NORMAL);
        assert_eq!(v.bytes(ms(201)), ANCHA);
        // Abierta siempre, en un wifi lento la música taparía la voz.
        v.on_end_acks(ms(210), 0, false, Some(2));
        assert_eq!(v.bytes(ms(410)), NORMAL);
        assert_eq!(v.bytes(ms(411)), ANCHA);
    }

    #[test]
    fn sin_archivo_todo_sigue_como_antes() {
        let mut v = Ventana::nueva(Instant::now());
        let (fin, n) = red(&mut v, Instant::now(), 0, 50, 4);
        assert_eq!((v.bytes(fin), v.salieron.len()), (NORMAL, 0));
        v.freno.empezar();
        let (fin, _) = red(&mut v, fin, n, 50, 4);
        assert!(v.bytes(fin) > NORMAL);
        v.freno.acabar();
        assert_eq!(v.bytes(fin), NORMAL);
    }

    #[test]
    fn el_archivo_crece_hasta_su_tope_y_con_sonido_es_menor() {
        let mut v = Ventana::nueva(Instant::now());
        v.freno.empezar();
        v.freno.hay_sonido(true);
        let (fin, n) = red(&mut v, Instant::now(), 0, 100, 4);
        assert_eq!(v.freno.extra(), TOPE_CON_SONIDO);
        v.freno.hay_sonido(false);
        // Con 48 KB por vuelta, crece mientras los use.
        red(&mut v, fin, n, 100, 4);
        assert!(v.freno.extra() > 4 * TOPE_CON_SONIDO, "{}", v.freno.extra());
        // Empieza el sonido: cede ya, sin esperar a la vuelta siguiente.
        v.freno.hay_sonido(true);
        assert_eq!(v.freno.extra(), TOPE_CON_SONIDO);
    }

    #[test]
    fn el_archivo_cede_si_se_forma_cola_o_se_pierde() {
        let mut v = Ventana::nueva(Instant::now());
        v.freno.empezar();
        v.freno.hay_sonido(false);
        let (fin, n) = red(&mut v, Instant::now(), 0, 100, 4);
        let antes = v.freno.extra();
        v.on_congestion_event(fin, fin, false, 20 * 1200);
        let (fin, n) = red(&mut v, fin, n, 1, 4);
        assert!(v.freno.extra() < antes);
        // La red pasa a tardar 60 ms: baja al mínimo y ahí se queda.
        red(&mut v, fin, n, 30, 60);
        assert_eq!(v.freno.extra(), MINIMO);
    }
}
