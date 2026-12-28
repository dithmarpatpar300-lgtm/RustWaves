//! Quien maneja la música del otro equipo: lo que le pide y lo que él cuenta.
//! Es la misma pieza en los dos sentidos. Aquí «la PC» es el equipo manejado y
//! «el celular», el que maneja, como en [`crate::control`].
//!
//! Títulos, artistas y carátulas viven solo aquí, en memoria: no van a
//! registros ni a archivos, y se borran al quitarse el permiso o al cortarse.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::control::{Caso, Control, Fuente, Medio, Mira, Orden, Programa, Volumen};
use bytes::Bytes;
use tokio::sync::Notify;

use crate::estado::Equipo;
use crate::sesion::Sesion;

/// Cada cuánto se repite lo que la PC aún no confirma.
const REPITE: Duration = Duration::from_millis(200);
/// Sin confirmar este tiempo se olvida: nada queda para cuando vuelva la señal.
const PLAZO: Duration = Duration::from_secs(1);
/// Lo mismo si ya dijo que la tiene y está en ello: la música puede tardar 2 s en
/// hacer caso, y falta que llegue la noticia.
const PLAZO_EN_ELLO: Duration = Duration::from_millis(2_500);
/// Como mucho 20 valores de una barra por segundo.
const ENTRE_VALORES: Duration = Duration::from_millis(50);
/// Sin otro aviso de baile este tiempo, el borde se aquieta.
const BAILE_VALE: Duration = Duration::from_millis(300);
/// Lo que se espera, tras un salto hecho, a que la PC cuente el sitio nuevo.
const ASENTAR: Duration = Duration::from_secs(2);
/// Hasta aquí, dos posiciones de la canción son la misma (ms).
const CERCA: u32 = 1_500;

/// Cómo va la última orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resultado {
    #[default]
    Ninguna,
    Esperando,
    Hecha,
    SinRespuesta,
}

/// Lo que la pantalla enseña de la PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnControl {
    /// Si la PC deja; `None` si aún no lo dijo.
    pub puede: Option<bool>,
    /// La última orden y su número (0, ninguna).
    pub orden: (Resultado, u16),
    /// Lo que suena, con lo que lleva avanzado hasta ahora.
    pub medio: Option<Medio>,
    pub medios: Vec<Fuente>,
    /// El volumen de toda la PC; `None` si no tiene salida o aún no lo dijo.
    pub pc: Option<Volumen>,
    pub solo_celular: bool,
    pub programas: Vec<Programa>,
    /// Cuántos pasos tiene su volumen; 0, no lo dijo.
    pub pasos: u8,
    /// Puede mandar las bandas de lo que suena.
    pub ondas: bool,
}

/// Una orden o una barra movida que la PC aún no confirma.
struct Pendiente {
    n: u16,
    aviso: Control,
    desde: Instant,
    /// Cuándo se olvida.
    limite: Instant,
    /// Cuándo toca mandarlo otra vez.
    sale: Instant,
}

impl Pendiente {
    fn es_salto(&self) -> bool {
        matches!(self.aviso, Control::Mandar { orden: Orden::IrA(_), .. })
    }

    fn vencido(&self, ahora: Instant) -> bool {
        ahora >= self.limite
    }

    /// Lleva tanto que ya no estorba a otra.
    fn tarda(&self, ahora: Instant) -> bool {
        ahora >= self.desde + PLAZO
    }

    /// El aviso, si ya le toca salir.
    fn toca(&mut self, ahora: Instant) -> Option<Control> {
        (ahora >= self.sale).then(|| {
            self.sale = ahora + REPITE;
            self.aviso.clone()
        })
    }

    /// Cuándo hay que volver a mirarlo.
    fn vence(&self) -> Instant {
        self.sale.min(self.limite)
    }
}

/// A dónde se pidió llevar la canción. Mientras tanto se enseña ese sitio.
struct Salto {
    ms: u32,
    /// Cuándo dijo la PC que está hecho.
    hecho: Option<Instant>,
}

impl Salto {
    /// Por dónde va la canción según el salto.
    fn va(&self, suena: bool, ahora: Instant) -> u32 {
        let desde = self.hecho.filter(|_| suena);
        self.ms.saturating_add(desde.map_or(0, |h| en_ms(ahora.duration_since(h))))
    }
}

fn en_ms(cuanto: Duration) -> u32 {
    u32::try_from(cuanto.as_millis()).unwrap_or(u32::MAX)
}

/// Lo que se borra en cuanto se quita el permiso.
#[derive(Default)]
struct Suyo {
    /// Con cuándo llegó, para calcular por dónde va.
    medio: Option<(Medio, Instant)>,
    medios: Vec<Fuente>,
    pc: Option<Volumen>,
    solo_celular: bool,
    programas: Vec<Programa>,
    pasos: u8,
    ondas: bool,
    baile: Option<([u8; 6], Instant)>,
    caratula: Option<(u16, Vec<u8>)>,
    orden: Option<Pendiente>,
    salto: Option<Salto>,
    mover: Option<Pendiente>,
    ultima: (Resultado, u16),
}

impl Suyo {
    fn oir_medio(&mut self, medio: Option<Medio>, ahora: Instant) {
        let cual = |m: &Medio| (m.id, m.titulo.clone(), m.artista.clone());
        if self.medio.as_ref().map(|(m, _)| cual(m)) != medio.as_ref().map(cual) {
            // Es otra canción: el salto era para la de antes.
            self.salto = None;
            if self.orden.as_ref().is_some_and(Pendiente::es_salto) {
                (self.orden, self.ultima.0) = (None, Resultado::Ninguna);
            }
        }
        // Cuando la PC ya cuenta el sitio nuevo, manda ella.
        self.salto = self.salto.take().filter(|s| {
            s.hecho.is_none() || medio.as_ref().is_some_and(|m| m.va.abs_diff(s.va(m.suena, ahora)) > CERCA)
        });
        self.medio = medio.map(|m| (m, ahora));
    }
}

/// Lo que vale mientras dura la sesión; los números empiezan de cero en cada una.
#[derive(Default)]
struct DeSesion {
    /// La PC dijo que sabe de control: sin eso no se le manda nada de esto.
    sabe: bool,
    puede: Option<bool>,
    /// Hay que decirle ya qué se mira, aunque sea nada.
    decir: bool,
    n_orden: u16,
    n_mover: u16,
    movido: Option<Instant>,
    suyo: Suyo,
}

#[derive(Default)]
struct Datos {
    // Lo que mira la pantalla se conserva entre sesiones; el programa elegido
    // no, porque la PC los numera de nuevo en cada una.
    que: Mira,
    baile: bool,
    programa: u16,
    sesion: DeSesion,
}

impl Datos {
    fn mirar(&self) -> Control {
        Control::Mirar { que: self.que, baile: self.baile, programa: self.programa }
    }

    /// Da por perdido lo que no se confirmó a tiempo.
    fn vencer(&mut self, ahora: Instant) {
        let s = &mut self.sesion.suyo;
        if s.orden.as_ref().is_some_and(|p| p.vencido(ahora)) {
            s.ultima.0 = Resultado::SinRespuesta;
            (s.orden, s.salto) = (None, None);
        }
        if s.mover.as_ref().is_some_and(|p| p.vencido(ahora)) {
            s.mover = None;
        }
        let vale = |hecho: Instant| ahora < hecho + ASENTAR;
        s.salto = s.salto.take().filter(|salto| salto.hecho.is_none_or(vale));
    }

    /// Lo que sale ahora, sin esperar al latido, y cuándo volver a mirar.
    fn toca(&mut self, ahora: Instant) -> (Vec<Control>, Option<Instant>) {
        self.vencer(ahora);
        if !self.sesion.sabe {
            return (Vec::new(), None);
        }
        let mirar = std::mem::take(&mut self.sesion.decir).then(|| self.mirar());
        let DeSesion { suyo, movido, .. } = &mut self.sesion;
        let orden = suyo.orden.as_mut().and_then(|p| p.toca(ahora));
        let mover = suyo.mover.as_mut().and_then(|p| p.toca(ahora));
        if mover.is_some() {
            *movido = Some(ahora);
        }
        let proximo = [&suyo.orden, &suyo.mover].into_iter().flatten().map(Pendiente::vence).min();
        (mirar.into_iter().chain(orden).chain(mover).collect(), proximo)
    }
}

/// Lo comparten quien lleva la conexión y lo que pregunta la pantalla.
pub struct Manejo {
    /// El bit con que el otro dice que se deja manejar.
    capacidad: u32,
    datos: Mutex<Datos>,
    /// Hay algo que mandar ya.
    cambio: Notify,
    /// La PC acaba de decir que sabe de control.
    sabe: Notify,
}

impl Manejo {
    /// `capacidad`: `CAP_CONTROL` para manejar la PC; `CAP_MI_MUSICA`, el celular.
    pub fn nuevo(capacidad: u32) -> Manejo {
        Manejo { capacidad, datos: Mutex::default(), cambio: Notify::new(), sabe: Notify::new() }
    }

    fn datos(&self) -> MutexGuard<'_, Datos> {
        // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
        self.datos.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// La PC dijo qué es.
    pub fn equipo(&self, pc: Equipo) {
        let mut d = self.datos();
        let sabe = pc.capacidades & self.capacidad != 0;
        if sabe && !d.sesion.sabe {
            // Al volver hay que contarle qué se estaba mirando.
            d.sesion.decir = d.que != Mira::Nada;
            self.cambio.notify_one();
            self.sabe.notify_one();
        }
        d.sesion.sabe = sabe;
    }

    /// Un aviso de control de la PC.
    pub fn oir(&self, aviso: Control) {
        let ahora = Instant::now();
        let mut d = self.datos();
        d.vencer(ahora);
        let cuenta = matches!(
            aviso,
            Control::Medio(_)
                | Control::Medios(_)
                | Control::Volumenes { .. }
                | Control::Baile(_)
                | Control::Aparato { .. }
        );
        // Sigue contando algo que ya no se mira: no le llegó el «nada».
        if cuenta && d.que == Mira::Nada {
            d.sesion.decir = true;
        }
        let puede = d.sesion.puede == Some(true);
        let Datos { programa, sesion: s, .. } = &mut *d;
        match aviso {
            Control::Permiso { puede: false, .. } => {
                (s.puede, s.suyo) = (Some(false), Suyo::default());
            }
            Control::Permiso { puede: true, visto, caso } => {
                s.puede = Some(true);
                let resultado = match caso {
                    Caso::Espera => {
                        if let Some(p) = s.suyo.orden.as_mut().filter(|p| p.n == visto) {
                            p.limite = p.desde + PLAZO_EN_ELLO;
                        }
                        return;
                    }
                    Caso::Hecho => Resultado::Hecha,
                    Caso::SinRespuesta => Resultado::SinRespuesta,
                };
                if s.suyo.orden.as_ref().is_some_and(|p| p.n == visto) {
                    (s.suyo.orden, s.suyo.ultima) = (None, (resultado, visto));
                    if resultado == Resultado::SinRespuesta {
                        s.suyo.salto = None;
                    } else if let Some(salto) = &mut s.suyo.salto {
                        salto.hecho.get_or_insert(ahora);
                    }
                }
            }
            // Sin permiso no se guarda nada, ni lo que venía de camino.
            _ if !puede => {}
            Control::Medio(medio) => s.suyo.oir_medio(medio, ahora),
            Control::Medios(medios) => {
                // El elegido ya no está: vuelve a mandar la PC.
                if !medios.iter().any(|f| f.id == *programa) {
                    *programa = 0;
                }
                s.suyo.medios = medios;
            }
            Control::Volumenes { visto, pc, solo_celular, programas } => {
                if s.suyo.mover.as_ref().is_some_and(|p| p.n == visto) {
                    s.suyo.mover = None;
                }
                (s.suyo.pc, s.suyo.solo_celular, s.suyo.programas) = (pc, solo_celular, programas);
            }
            Control::Baile(bandas) => s.suyo.baile = Some((bandas, ahora)),
            Control::Aparato { pasos, ondas } => (s.suyo.pasos, s.suyo.ondas) = (pasos, ondas),
            // Lo que manda el celular no lo manda la PC.
            Control::Mirar { .. } | Control::Mandar { .. } | Control::Mover { .. } => {}
        }
    }

    /// Lo que va con cada latido.
    pub fn latido(&self) -> Option<Control> {
        let mut d = self.datos();
        let toca = d.sesion.sabe && (d.que != Mira::Nada || d.sesion.decir);
        toca.then(|| {
            d.sesion.decir = false;
            d.mirar()
        })
    }

    /// Se cortó la sesión: se borra todo lo de la PC y lo elegido vuelve a ser
    /// lo que ella diga.
    pub fn cortar(&self) {
        let mut d = self.datos();
        (d.programa, d.sesion) = (0, DeSesion::default());
    }

    /// Lo del control que vive lo que la sesión: manda lo que toca y recibe las
    /// carátulas. No termina; se suelta con ella.
    pub async fn llevar(&self, sesion: &Sesion) {
        tokio::join!(self.mandar_lo_que_toca(sesion), self.recibir_caratulas(sesion));
    }

    async fn mandar_lo_que_toca(&self, sesion: &Sesion) {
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

    async fn recibir_caratulas(&self, sesion: &Sesion) {
        // Solo se aceptan de una PC que sabe de esto.
        while !self.datos().sesion.sabe {
            self.sabe.notified().await;
        }
        while let Ok((numero, imagen)) = sesion.recibir_caratula().await {
            let mut d = self.datos();
            // No se repite: puede llegar antes que el permiso, pero no después de quitarlo.
            if d.sesion.puede != Some(false) {
                d.sesion.suyo.caratula = Some((numero, imagen));
            }
        }
    }

    /// Qué está mirando la persona: la PC solo cuenta eso. Se recuerda aunque
    /// no haya conexión. `programa` es el que acaba de elegir (`None`, el que ya
    /// estaba; 0, el que diga la PC): sin señal no se elige, porque el número
    /// sería de la conexión de antes.
    pub fn mirar(&self, que: Mira, baile: bool, programa: Option<u16>, conectado: bool) {
        let mut d = self.datos();
        let programa = programa.filter(|p| *p == 0 || conectado).unwrap_or(d.programa);
        if (d.que, d.baile, d.programa) == (que, baile, programa) {
            return;
        }
        (d.que, d.baile, d.programa) = (que, baile, programa);
        d.sesion.decir = true;
        self.cambio.notify_one();
    }

    /// Una orden a la música, de una en una. Sin permiso o con otra
    /// en camino no hace nada; un salto sí reemplaza al salto anterior, y
    /// cualquiera, a la que lleva más de un segundo en ello.
    pub fn mandar(&self, programa: u16, orden: Orden) {
        let ahora = Instant::now();
        let mut d = self.datos();
        d.vencer(ahora);
        let s = &mut d.sesion;
        let salto = if let Orden::IrA(ms) = orden { Some(Salto { ms, hecho: None }) } else { None };
        let ocupada =
            s.suyo.orden.as_ref().is_some_and(|p| !p.tarda(ahora) && (salto.is_none() || !p.es_salto()));
        if !s.sabe || s.puede != Some(true) || ocupada {
            return;
        }
        if salto.is_some() {
            if !s.suyo.medio.as_ref().is_some_and(|(m, _)| m.salta && m.id == programa) {
                return;
            }
            s.suyo.salto = salto;
        }
        let n = s.n_orden.checked_add(1).unwrap_or(1);
        s.n_orden = n;
        let aviso = Control::Mandar { n, programa, orden };
        s.suyo.orden = Some(Pendiente { n, aviso, desde: ahora, limite: ahora + PLAZO, sale: ahora });
        s.suyo.ultima = (Resultado::Esperando, n);
        self.cambio.notify_one();
    }

    /// Mueve una barra (`programa` 0, toda la PC). Solo vale el último valor.
    pub fn mover(&self, programa: u16, valor: u8) {
        if valor > 100 {
            return;
        }
        let ahora = Instant::now();
        let mut d = self.datos();
        let s = &mut d.sesion;
        if !s.sabe || s.puede != Some(true) {
            return;
        }
        let n = s.n_mover.checked_add(1).unwrap_or(1);
        s.n_mover = n;
        let aviso = Control::Mover { n, programa, valor };
        let sale = s.movido.map_or(ahora, |antes| ahora.max(antes + ENTRE_VALORES));
        s.suyo.mover = Some(Pendiente { n, aviso, desde: ahora, limite: ahora + PLAZO, sale });
        self.cambio.notify_one();
    }

    /// Lo que hay que enseñar.
    pub fn ver(&self) -> EnControl {
        let ahora = Instant::now();
        let mut d = self.datos();
        d.vencer(ahora);
        let (puede, s) = (d.sesion.puede, &d.sesion.suyo);
        let medio = s.medio.as_ref().map(|(medio, llegado)| {
            let mut medio = medio.clone();
            if let Some(salto) = &s.salto {
                medio.va = salto.va(medio.suena, ahora);
            } else if medio.suena {
                medio.va = medio.va.saturating_add(en_ms(ahora.duration_since(*llegado)));
            }
            if medio.dura != 0 {
                medio.va = medio.va.min(medio.dura);
            }
            medio
        });
        let (mut pc, mut programas) = (s.pc, s.programas.clone());
        // Mientras no se confirme, la barra está donde la dejó el dedo.
        if let Some(Control::Mover { programa, valor, .. }) = s.mover.as_ref().map(|p| &p.aviso) {
            let suyo = match programa {
                0 => pc.as_mut(),
                id => programas.iter_mut().find(|p| p.id == *id).map(|p| &mut p.volumen),
            };
            if let Some(volumen) = suyo {
                volumen.valor = *valor;
            }
        }
        let (orden, medios, solo_celular) = (s.ultima, s.medios.clone(), s.solo_celular);
        EnControl { puede, orden, medio, medios, pc, solo_celular, programas, pasos: s.pasos, ondas: s.ondas }
    }

    /// La carátula de número `numero`, si es la que ha llegado.
    pub fn caratula(&self, numero: u16) -> Option<Vec<u8>> {
        let d = self.datos();
        let (suyo, imagen) = d.sesion.suyo.caratula.as_ref()?;
        (d.sesion.puede == Some(true) && *suyo == numero).then(|| imagen.clone())
    }

    /// Las bandas de lo que suena en la PC, mientras sigan llegando.
    pub fn baile(&self) -> Option<[u8; 6]> {
        let d = self.datos();
        let (bandas, llegado) = d.sesion.suyo.baile?;
        (d.baile && d.que != Mira::Nada && llegado.elapsed() < BAILE_VALE).then_some(bandas)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado::{CAP_CONTROL, CAP_MI_MUSICA};

    /// Cada sentido mira su bit: al celular no se le pide nada por decir el de la PC.
    #[test]
    fn solo_se_maneja_a_quien_dice_que_se_deja() {
        let equipo = |capacidades| Equipo { version: "0.6.4".parse().unwrap(), capacidades, android: 0 };
        for (suya, otra) in [(CAP_CONTROL, CAP_MI_MUSICA), (CAP_MI_MUSICA, CAP_CONTROL)] {
            let manejo = Manejo::nuevo(suya);
            manejo.mirar(Mira::Hoja, false, None, true);
            manejo.equipo(equipo(otra));
            assert_eq!(manejo.latido(), None);
            manejo.equipo(equipo(suya));
            assert_eq!(manejo.latido(), Some(Control::Mirar { que: Mira::Hoja, baile: false, programa: 0 }));
        }
    }

    const SI: Control = Control::Permiso { puede: true, visto: 0, caso: Caso::Espera };

    fn celular() -> Manejo {
        let manejo = Manejo::nuevo(CAP_MI_MUSICA);
        manejo.mirar(Mira::Hoja, true, None, true);
        manejo.equipo(Equipo { version: "0.6.6".parse().unwrap(), capacidades: CAP_MI_MUSICA, android: 0 });
        manejo.oir(SI);
        manejo
    }

    /// Como si esa orden se hubiera dado hace un rato.
    fn atrasar(manejo: &Manejo, cuanto: Duration) {
        let mut d = manejo.datos();
        let orden = d.sesion.suyo.orden.as_mut().unwrap();
        (orden.desde, orden.limite) = (orden.desde - cuanto, orden.limite - cuanto);
    }

    #[test]
    fn a_la_que_esta_en_ello_se_la_espera_mas() {
        let ms = Duration::from_millis;
        for (en_ello, pasan, queda) in [
            (false, ms(900), Resultado::Esperando),
            (false, ms(1_100), Resultado::SinRespuesta),
            (true, ms(2_300), Resultado::Esperando),
            (true, ms(2_600), Resultado::SinRespuesta),
        ] {
            let manejo = celular();
            manejo.mandar(0, Orden::Seguir);
            if en_ello {
                manejo.oir(Control::Permiso { puede: true, visto: 1, caso: Caso::Espera });
            }
            atrasar(&manejo, pasan);
            assert_eq!(manejo.ver().orden, (queda, 1), "{en_ello}, {pasan:?}");
        }
    }

    /// La que se contesta tarde no deja mudos a los otros botones.
    #[test]
    fn otra_orden_reemplaza_a_la_que_tarda() {
        let manejo = celular();
        manejo.mandar(0, Orden::Seguir);
        manejo.oir(Control::Permiso { puede: true, visto: 1, caso: Caso::Espera });
        manejo.mandar(0, Orden::Siguiente);
        assert_eq!(manejo.ver().orden, (Resultado::Esperando, 1));
        atrasar(&manejo, Duration::from_millis(1_100));
        manejo.mandar(0, Orden::Siguiente);
        manejo.oir(Control::Permiso { puede: true, visto: 1, caso: Caso::SinRespuesta });
        assert_eq!(manejo.ver().orden, (Resultado::Esperando, 2));
    }

    /// Lo que dijo de sí mismo se va con el permiso, como lo demás.
    #[test]
    fn sus_pasos_y_sus_ondas_duran_lo_que_el_permiso() {
        let manejo = celular();
        let dice = |m: &Manejo| (m.ver().pasos, m.ver().ondas);
        assert_eq!(dice(&manejo), (0, false));
        manejo.oir(Control::Aparato { pasos: 15, ondas: true });
        assert_eq!(dice(&manejo), (15, true));
        manejo.oir(Control::Permiso { puede: false, visto: 0, caso: Caso::Espera });
        manejo.oir(Control::Aparato { pasos: 15, ondas: true });
        assert_eq!(dice(&manejo), (0, false));
    }
}
