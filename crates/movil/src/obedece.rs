//! Obedecer a la PC: lo que ella pide a la música de este celular y lo que se le
//! cuenta. Es el sentido contrario de [`crate::mando`], con los mismos avisos.
//!
//! Aquí se decide; quien toca Android es Kotlin, en un hilo suyo que espera cada
//! encargo en [`Obediencia::esperar`]. El permiso también lo escribe Kotlin y se
//! mira tres veces: al llegar la orden, al entregarla y justo antes de cumplirla.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use bytes::Bytes;
use enlace::control::{Caso, Control, Medio, Mira, Orden, Volumen};
use enlace::estado::{SILENCIO, es_posterior};
use enlace::sesion::Sesion;
use tokio::sync::Notify;

use crate::ondas::Ondas;

/// Lo que se repite aunque no cambie, por si se perdió. Va con lo que la PC pide
/// en cada latido, para no despertar la radio aparte; un poco menos que el latido
/// quieto, para no saltarse uno.
const CADA: Duration = Duration::from_millis(900);
/// Lo que aguarda un encargo a que Kotlin lo recoja. Es lo que la PC lo espera:
/// después ya no se cumple.
const PLAZO: Duration = Duration::from_secs(1);
/// Lo que se espera, una vez recogido, a que la música haga caso.
const HACER_CASO: Duration = Duration::from_secs(2);
/// Lo más seguido que se atienden órdenes y que se mueve el volumen.
const ORDENES_POR_SEGUNDO: usize = 10;
const ENTRE_MOVIDAS: Duration = Duration::from_millis(100);
/// Lo más que Kotlin se queda esperando en una llamada.
const ESPERA: Duration = Duration::from_millis(500);

/// Lo que Kotlin sabe hacer. Saltar en la canción no está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    Pausar,
    Seguir,
    Anterior,
    Siguiente,
    /// De 0 a 100.
    Volumen(u8),
}

/// Algo que cumplir. Solo vale en la conexión, y con el permiso, en que se pidió.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encargo {
    pub que: Que,
    pub n: u16,
    pub epoca: u32,
}

/// Lo que suena en el celular, sin saber qué es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suena {
    pub suena: bool,
    /// Si las teclas le llegarían.
    pub botones: bool,
}

/// De qué app es y, si se sabe, qué canción. Los textos se limpian al mandarlos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cancion {
    pub programa: String,
    pub titulo: String,
    pub artista: String,
    /// En milisegundos; 0 de duración, no se sabe.
    pub dura: u32,
    pub va: u32,
}

impl Cancion {
    /// Por dónde va quien estaba en `va` en el instante `desde`.
    fn va(&self, desde: Instant, suena: bool, ahora: Instant) -> u32 {
        let pasado = if suena { ahora.saturating_duration_since(desde).as_millis() } else { 0 };
        self.va.saturating_add(u32::try_from(pasado).unwrap_or(u32::MAX)).min(self.dura)
    }
}

/// Lo que aguarda a que Kotlin lo recoja, y hasta cuándo.
struct Pendiente<T> {
    que: T,
    n: u16,
    limite: Instant,
}

/// Lo que nace y muere con cada conexión.
#[derive(Default)]
struct DeSesion {
    /// Qué mira la PC y cuándo pidió algo por última vez; `None`, nunca.
    mira: Mira,
    /// Quiere las ondas de lo que suena.
    baila: bool,
    oida: Option<Instant>,
    /// La última orden atendida, qué pasó y hasta cuándo se la espera.
    visto: u16,
    caso: Caso,
    limite: Option<Instant>,
    /// Cuándo llegó cada una de las del último segundo.
    ordenes: VecDeque<Instant>,
    por_mandar: VecDeque<Pendiente<Que>>,
    /// El último volumen pedido, y el último que Kotlin dio por hecho.
    pedido: u16,
    movido: u16,
    por_mover: Option<Pendiente<u8>>,
    /// Cuándo se recogió el último volumen.
    movida: Option<Instant>,
    /// Hay que contar cómo está el permiso y qué pasó con la última orden.
    decir: bool,
    /// Lo último que se contó de cada cosa, y cuándo se repitió todo. En `medio`,
    /// `va` es donde se supo por última vez: que pase el tiempo no es un cambio.
    aparato: Option<Control>,
    medio: Option<Control>,
    volumenes: Option<Control>,
    contado: Option<Instant>,
    /// Lo recién medido, si aún no salió.
    ondas: Ondas,
    baile: Option<[u8; 6]>,
}

impl DeSesion {
    /// Lo siguiente se cuenta otra vez, aunque no haya cambiado.
    fn repetir(&mut self) {
        (self.aparato, self.medio, self.volumenes, self.contado) = (None, None, None, None);
    }

    /// La PC mira algo de aquí, y sigue ahí.
    fn atenta(&self, ahora: Instant) -> bool {
        self.mira != Mira::Nada && self.oida.is_some_and(|t| ahora.duration_since(t) < SILENCIO)
    }

    fn acabar(&mut self, caso: Caso) {
        if self.visto != 0 && self.caso == Caso::Espera {
            (self.caso, self.decir) = (caso, true);
        }
    }

    fn vencer(&mut self, ahora: Instant) {
        self.por_mandar.retain(|p| ahora < p.limite);
        self.por_mover.take_if(|p| ahora >= p.limite);
        if self.limite.is_some_and(|l| ahora >= l) {
            self.acabar(Caso::SinRespuesta);
        }
    }

    /// Si se puede atender una orden más.
    fn cabe_otra(&mut self, ahora: Instant) -> bool {
        self.ordenes.retain(|t| ahora.duration_since(*t) < Duration::from_secs(1));
        self.ordenes.len() < ORDENES_POR_SEGUNDO
    }

    fn mandar(&mut self, n: u16, orden: Orden, ahora: Instant) {
        // También la repetida se contesta: así deja de repetirla.
        self.decir = true;
        if !es_nuevo(n, self.visto) || !self.cabe_otra(ahora) {
            return;
        }
        self.ordenes.push_back(ahora);
        let limite = ahora + PLAZO;
        (self.visto, self.caso, self.limite) = (n, Caso::Espera, Some(limite));
        let que = match orden {
            Orden::Pausar => Que::Pausar,
            Orden::Seguir => Que::Seguir,
            Orden::Anterior => Que::Anterior,
            Orden::Siguiente => Que::Siguiente,
            // Sin saber qué canción es no hay por dónde llevarla.
            Orden::IrA(_) => return self.acabar(Caso::SinRespuesta),
        };
        self.por_mandar.push_back(Pendiente { que, n, limite });
    }

    /// Desde cuándo se puede volver a mover el volumen, si hay a dónde.
    fn turno_de_mover(&self) -> Option<Instant> {
        self.por_mover.as_ref().and(self.movida).map(|t| t + ENTRE_MOVIDAS)
    }
}

/// `n` nunca es 0: uno así no se podría distinguir de su repetición.
fn es_nuevo(n: u16, visto: u16) -> bool {
    n != 0 && es_posterior(n, visto)
}

/// Lo de Kotlin se conserva entre conexiones: son siempre con la misma PC.
#[derive(Default)]
struct Datos {
    puede: bool,
    suena: Option<Suena>,
    /// La canción, y el instante en que iba por su `va`. `None`: no se sabe nada.
    cancion: Option<(Cancion, Instant)>,
    /// Los pasos del volumen y si mide ondas, como en [`Control::Aparato`].
    aparato: Option<(u8, bool)>,
    /// `None`: no se sabe, o no se puede mover.
    volumen: Option<Volumen>,
    /// Cambia al cortarse y al quitar el permiso: lo recogido antes ya no vale.
    epoca: u32,
    sesion: DeSesion,
}

impl Datos {
    /// Un aviso de la PC. `true`: hay algo que recoger.
    fn oir(&mut self, aviso: &Control, ahora: Instant) -> bool {
        let (puede, s) = (self.puede, &mut self.sesion);
        s.vencer(ahora);
        match *aviso {
            Control::Mirar { que, baile, .. } => {
                (s.mira, s.baila, s.decir) = (que, baile, true);
                if s.contado.is_some_and(|t| ahora.duration_since(t) >= CADA) {
                    s.repetir();
                }
            }
            Control::Mandar { n, orden, .. } if puede => s.mandar(n, orden, ahora),
            Control::Mandar { .. } => s.decir = true,
            // Solo hay un volumen, el de la música.
            Control::Mover { n, programa: 0, valor } => {
                if self.volumen.is_some() && puede && es_nuevo(n, s.pedido) {
                    s.pedido = n;
                    s.por_mover = Some(Pendiente { que: valor, n, limite: ahora + PLAZO });
                }
                s.volumenes = None;
            }
            // Lo demás lo dice quien obedece.
            _ => return false,
        }
        s.oida = Some(ahora);
        !s.por_mandar.is_empty() || s.por_mover.is_some()
    }

    fn permitir(&mut self, puede: bool) {
        if puede == self.puede {
            return;
        }
        self.puede = puede;
        let s = &mut self.sesion;
        // A una PC que nunca preguntó no se le cuenta nada.
        s.decir = s.oida.is_some();
        s.repetir();
        if !puede {
            s.por_mandar.clear();
            s.por_mover = None;
            s.baile = None;
            s.acabar(Caso::SinRespuesta);
            (self.suena, self.cancion, self.aparato, self.volumen) = (None, None, None, None);
            self.pasar();
        }
    }

    fn sonar(&mut self, que: Option<Suena>, ahora: Instant) {
        let sonaba = self.suena.is_some_and(|s| s.suena);
        // Al parar se queda donde iba, y al seguir se cuenta desde ahí.
        if let Some((cancion, desde)) = &mut self.cancion
            && sonaba != que.is_some_and(|s| s.suena)
        {
            (cancion.va, *desde) = (cancion.va(*desde, sonaba, ahora), ahora);
        }
        self.suena = que;
    }

    fn cantar(&mut self, cancion: Option<Cancion>, ahora: Instant) {
        self.cancion = cancion.map(|c| (c, ahora));
        // Puede ser un salto al mismo sitio en que empezó: se cuenta igual.
        self.sesion.medio = None;
    }

    /// Si hay que medir lo que suena: solo para quien lo está viendo.
    fn mide(&self, ahora: Instant) -> bool {
        self.puede && self.sesion.baila && self.sesion.atenta(ahora) && self.suena.is_some_and(|s| s.suena)
    }

    fn ondear(&mut self, onda: &[u8], milihercios: i32, ahora: Instant) {
        // Lo que llega tarde ya no lo quiere nadie: ni se mide.
        if self.mide(ahora) {
            self.sesion.baile = Some(self.sesion.ondas.medir(onda, milihercios));
        }
    }

    fn pasar(&mut self) {
        // Le caben 31 bits en el número que ve Kotlin.
        self.epoca = (self.epoca + 1) & i32::MAX.cast_unsigned();
    }

    /// Lo siguiente que cumplir.
    fn recoger(&mut self, ahora: Instant) -> Option<Encargo> {
        if !self.puede {
            return None;
        }
        let (epoca, s) = (self.epoca, &mut self.sesion);
        s.vencer(ahora);
        if let Some(Pendiente { que, n, .. }) = s.por_mandar.pop_front() {
            if n == s.visto {
                s.limite = Some(ahora + HACER_CASO);
            }
            return Some(Encargo { que, n, epoca });
        }
        if s.turno_de_mover().is_some_and(|t| ahora < t) {
            return None;
        }
        let Pendiente { que, n, .. } = s.por_mover.take()?;
        s.movida = Some(ahora);
        Some(Encargo { que: Que::Volumen(que), n, epoca })
    }

    fn vale(&self, encargo: Encargo) -> bool {
        let se_mueve = !matches!(encargo.que, Que::Volumen(_)) || self.volumen.is_some();
        self.puede && encargo.epoca == self.epoca && se_mueve
    }

    fn acabar(&mut self, encargo: Encargo, hecho: bool) {
        if encargo.epoca != self.epoca {
            return;
        }
        let s = &mut self.sesion;
        if let Que::Volumen(_) = encargo.que {
            // Hecho o no, lo que vale es el volumen que diga Kotlin.
            if es_nuevo(encargo.n, s.movido) {
                s.movido = encargo.n;
            }
        } else if encargo.n == s.visto {
            s.acabar(if hecho { Caso::Hecho } else { Caso::SinRespuesta });
        }
    }

    /// Lo que se le cuenta ahora a la PC, y cuándo volver a mirar.
    fn toca(&mut self, ahora: Instant) -> (Vec<Control>, Option<Instant>) {
        let (puede, s) = (self.puede, &mut self.sesion);
        s.vencer(ahora);
        let mut avisos = Vec::new();
        // El permiso va delante: sin él, la PC no guarda lo demás.
        if std::mem::take(&mut s.decir) {
            // Sin permiso no se cuenta ni qué pasó con lo último que pidió.
            let (visto, caso) = if puede { (s.visto, s.caso) } else { (0, Caso::Espera) };
            avisos.push(Control::Permiso { puede, visto, caso });
        }
        // Van aparte, sin esperar al latido ni repetirse.
        let baile = s.baile.take().filter(|_| s.baila);
        if puede && s.atenta(ahora) {
            let nuevo = |antes: &mut Option<Control>, que: Control| {
                (antes.as_ref() != Some(&que)).then(|| antes.insert(que).clone())
            };
            // Antes que el volumen: dice en qué pasos va.
            if let Some((pasos, ondas)) = self.aparato {
                avisos.extend(nuevo(&mut s.aparato, Control::Aparato { pasos, ondas }));
            }
            // El programa vacío dice que no se sabe qué suena, ni nada suyo.
            let medio = self.suena.map(|Suena { suena, botones: si }| {
                let medio = Medio { suena, pausa: si, anterior: si, siguiente: si, ..Medio::default() };
                match self.cancion.clone() {
                    Some((Cancion { programa, titulo, artista, dura, va }, _)) => {
                        Medio { programa, titulo, artista, dura, va, ..medio }
                    }
                    None => medio,
                }
            });
            if let Some(mut medio) = nuevo(&mut s.medio, Control::Medio(medio)) {
                if let (Control::Medio(Some(m)), Some((cancion, desde))) = (&mut medio, &self.cancion) {
                    m.va = cancion.va(*desde, m.suena, ahora);
                }
                avisos.push(medio);
            }
            if s.mira == Mira::Hoja {
                let (visto, pc) = (s.movido, self.volumen);
                let suyo = Control::Volumenes { visto, pc, solo_celular: false, programas: Vec::new() };
                avisos.extend(nuevo(&mut s.volumenes, suyo));
            }
            avisos.extend(baile.map(Control::Baile));
            s.contado.get_or_insert(ahora);
        }
        (avisos, s.limite.filter(|_| s.visto != 0 && s.caso == Caso::Espera))
    }
}

/// Lo comparten quien lleva la conexión y las llamadas de Kotlin.
#[derive(Default)]
pub struct Obediencia {
    datos: Mutex<Datos>,
    /// Hay algo que recoger.
    encargo: Condvar,
    /// Hay algo que contarle a la PC.
    cambio: Notify,
}

impl Obediencia {
    fn datos(&self) -> MutexGuard<'_, Datos> {
        // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
        self.datos.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Un aviso de control de la PC.
    pub fn oir(&self, aviso: &Control) {
        if self.datos().oir(aviso, Instant::now()) {
            self.encargo.notify_one();
        }
        self.cambio.notify_one();
    }

    /// Se cortó la conexión: no queda nada de lo que pidió.
    pub fn cortar(&self) {
        let mut d = self.datos();
        d.sesion = DeSesion::default();
        d.pasar();
    }

    /// Le cuenta a la PC lo que toca. No termina; se suelta con la conexión.
    pub async fn llevar(&self, sesion: &Sesion) {
        loop {
            let (avisos, proximo) = self.datos().toca(Instant::now());
            for aviso in avisos {
                // Si no sale, se repite.
                let _ = sesion.enviar(Bytes::from(aviso.codificar()));
            }
            match proximo {
                Some(cuando) => tokio::select! {
                    () = tokio::time::sleep_until(cuando.into()) => {}
                    () = self.cambio.notified() => {}
                },
                None => self.cambio.notified().await,
            }
        }
    }

    /// Si la persona deja. Al quitarlo no queda nada en cola y se olvida todo
    /// lo que contó Kotlin: al volver a darlo hay que contarlo otra vez.
    pub fn permitir(&self, puede: bool) {
        self.datos().permitir(puede);
        self.cambio.notify_one();
    }

    /// `None`: no ha sonado nada.
    pub fn suena(&self, que: Option<Suena>) {
        let mut d = self.datos();
        let que = que.filter(|_| d.puede);
        d.sonar(que, Instant::now());
        drop(d);
        self.cambio.notify_one();
    }

    /// `None`: no se sabe qué suena. `va` es por dónde va ahora.
    pub fn cancion(&self, cancion: Option<Cancion>) {
        let mut d = self.datos();
        let cancion = cancion.filter(|_| d.puede);
        d.cantar(cancion, Instant::now());
        drop(d);
        self.cambio.notify_one();
    }

    /// Cuántos pasos tiene su volumen (0, no se dice) y si puede medir ondas.
    pub fn aparato(&self, pasos: u8, ondas: bool) {
        let mut d = self.datos();
        d.aparato = d.puede.then_some((pasos, ondas));
        drop(d);
        self.cambio.notify_one();
    }

    /// Si la PC está viendo las ondas de lo que suena aquí, con permiso.
    pub fn mide(&self) -> bool {
        self.datos().mide(Instant::now())
    }

    /// Un trozo de lo que suena, como en [`Ondas::medir`]. Solo salen seis cifras.
    pub fn onda(&self, onda: &[u8], milihercios: i32) {
        self.datos().ondear(onda, milihercios, Instant::now());
        self.cambio.notify_one();
    }

    /// `None`: ahora no se puede mover, y lo que se pida se rechaza.
    pub fn volumen(&self, volumen: Option<Volumen>) {
        let mut d = self.datos();
        d.volumen = volumen.filter(|_| d.puede);
        if d.volumen.is_none() {
            d.sesion.por_mover = None;
        }
        drop(d);
        self.cambio.notify_one();
    }

    /// Espera lo siguiente que cumplir, [`ESPERA`] como mucho. Mientras tanto no
    /// retiene ningún cerrojo.
    pub fn esperar(&self) -> Option<Encargo> {
        let hasta = Instant::now() + ESPERA;
        let mut d = self.datos();
        loop {
            let ahora = Instant::now();
            let encargo = d.recoger(ahora);
            if encargo.is_some() || ahora >= hasta {
                return encargo;
            }
            let fin = d.sesion.turno_de_mover().map_or(hasta, |t| t.min(hasta));
            let espera = fin.saturating_duration_since(ahora);
            d = self.encargo.wait_timeout(d, espera).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Si todavía hay que cumplirlo: se pregunta justo antes.
    pub fn vale(&self, encargo: Encargo) -> bool {
        self.datos().vale(encargo)
    }

    /// Qué pasó con lo recogido.
    pub fn acabar(&self, encargo: Encargo, hecho: bool) {
        self.datos().acabar(encargo, hecho);
        self.cambio.notify_one();
    }
}

#[cfg(test)]
#[path = "obedece_pruebas.rs"]
mod pruebas;
