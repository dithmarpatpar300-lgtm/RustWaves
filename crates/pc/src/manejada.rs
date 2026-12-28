//! La música que suena en el celular, manejada desde la PC. Lo que se le pide y
//! lo que él cuenta lo lleva [`enlace::manejo`]; aquí se mira si hay conexión y
//! se deja listo lo que se enseña.
//!
//! Cada conexión trae lo suyo y se lo lleva al soltarse: de un celular a otro no
//! pasa nada. El título, el artista y la app se enseñan y nada más: no van a
//! registros ni a archivos.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use enlace::control::{Control, Medio, Mira, Orden};
use enlace::estado::{CAP_MI_MUSICA, Equipo};
use enlace::manejo::{Manejo, Resultado};
use enlace::sesion::Sesion;
use novedad::Version;
use tokio::sync::Notify;

use crate::{Mezcla, cerrojo};

/// Desde qué versión el celular deja que la PC maneje su música.
const SE_DEJA: Version = Version { mayor: 0, menor: 6, parche: 5 };

/// Al conectar, lo que se espera antes de decir que no dio permiso: si lo tenía
/// dado, lo dice un instante después de saludar.
const ASIENTO: Duration = Duration::from_secs(2);

/// Cómo está la música del celular, lista para pintarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Manejada {
    /// Sin conexión, o el celular aún no lo contó: no se enseña nada.
    #[default]
    Nada,
    /// Es de una versión que no se deja manejar.
    DeAntes,
    /// No le ha dado permiso a esta PC.
    Apagada,
    NadaSuena,
    /// Suena, o está en pausa.
    Hay(Mandos),
}

/// Lo que se puede hacer con ella ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mandos {
    pub suena: bool,
    /// Los botones que valen; el de pausa es también el de seguir.
    pub pausa: bool,
    pub anterior: bool,
    pub siguiente: bool,
    /// El volumen del celular, de 0 a 100. `None`, sin barra: aún no lo dijo, o
    /// su sonido llega a la PC y ya manda el de aquí.
    pub volumen: Option<u8>,
    /// Cuántos pasos tiene ese volumen; 0, no lo dijo.
    pub pasos: u8,
    /// Hay de dónde sacar las ondas de lo que suena.
    pub ondas: bool,
    /// Se le pidió seguir y no hizo caso.
    pub callo: bool,
}

/// Hasta aquí, la canción va por donde se esperaba (ms).
const CERCA: u32 = 1_000;

/// Qué suena. Va aparte de [`Mandos`], y compartida: así no se copian textos en
/// cada cuadro.
#[derive(Clone)]
pub struct Cancion {
    /// La app; vacío, no se sabe. Igual los otros dos.
    pub programa: String,
    pub titulo: String,
    pub artista: String,
    /// Cuánto dura, en milisegundos; 0, no se sabe.
    pub dura: u32,
    /// Por dónde iba, y cuándo.
    iba: u32,
    cuando: Instant,
    suena: bool,
}

impl Cancion {
    /// Recién contada: su `va` es de ahora mismo.
    pub fn nueva(m: Medio) -> Cancion {
        let Medio { programa, titulo, artista, dura, va: iba, suena, .. } = m;
        Cancion { programa, titulo, artista, dura, iba, cuando: Instant::now(), suena }
    }

    /// Por dónde va ahora, en milisegundos.
    pub fn va(&self) -> u32 {
        let pasado = if self.suena { self.cuando.elapsed().as_millis() } else { 0 };
        self.iba.saturating_add(u32::try_from(pasado).unwrap_or(u32::MAX)).min(self.dura)
    }

    /// Si es la misma, vaya por donde vaya.
    pub fn misma(&self, otra: &Cancion) -> bool {
        (&self.titulo, &self.artista, &self.programa) == (&otra.titulo, &otra.artista, &otra.programa)
    }
}

/// Que el tiempo pase no es una novedad; que salte, sí.
impl PartialEq for Cancion {
    fn eq(&self, otra: &Cancion) -> bool {
        self.misma(otra)
            && (self.dura, self.suena) == (otra.dura, otra.suena)
            && self.va().abs_diff(otra.va()) <= CERCA
    }
}

/// Sin sus textos: no pueden acabar en un registro.
impl std::fmt::Debug for Cancion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cancion").field("dura", &self.dura).field("suena", &self.suena).finish_non_exhaustive()
    }
}

/// Lo que la persona le pide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toque {
    Pausar,
    Seguir,
    Anterior,
    Siguiente,
    /// De 0 a 100.
    Volumen(u8),
}

/// Dónde se puede estar viendo: el celular solo cuenta mientras se vea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lugar {
    /// La ficha o la tira.
    Ventana,
    /// El menú del reloj.
    Menu,
    /// Los controles de música de Windows, aunque la ventana esté escondida.
    Controles,
}

/// Lo que comparten la conexión de ahora y quien la enseña.
#[derive(Default)]
pub(crate) struct Acceso {
    dentro: Mutex<Dentro>,
    /// Puede haber algo nuevo que enseñar.
    pub cambio: Notify,
}

#[derive(Default)]
struct Dentro {
    lugares: BTreeSet<Lugar>,
    /// Los que además enseñan sus ondas: medirlas le cuesta batería.
    con_ondas: BTreeSet<Lugar>,
    actual: Option<Arc<Conexion>>,
}

impl Dentro {
    /// Le dice al celular qué se está viendo.
    fn decir(&self) {
        if let Some(conexion) = &self.actual {
            let que = if self.lugares.is_empty() { Mira::Nada } else { Mira::Hoja };
            conexion.manejo.mirar(que, !self.con_ondas.is_empty(), None, true);
        }
    }
}

/// Lo de una conexión con un celular.
struct Conexion {
    manejo: Manejo,
    dicho: Mutex<Dicho>,
}

struct Dicho {
    desde: Instant,
    /// Dio permiso alguna vez en esta conexión: si lo quita, se dice al momento.
    dejo: bool,
    /// Se le oye; `false` si lleva un rato callado.
    presente: bool,
    /// `None`, aún no se sabe; `Some(None)`, es 0.4.0 o anterior.
    equipo: Option<Option<Equipo>>,
    /// Ya contó qué suena: antes, que no haya nada no quiere decir silencio.
    contado: bool,
    /// El número del último «seguir», hasta que suene o se le pida otra cosa.
    seguir: Option<u16>,
}

impl Dicho {
    fn nuevo() -> Dicho {
        Dicho { desde: Instant::now(), dejo: false, presente: true, equipo: None, contado: false, seguir: None }
    }
}

impl Conexion {
    fn nueva() -> Conexion {
        Conexion { manejo: Manejo::nuevo(CAP_MI_MUSICA), dicho: Mutex::new(Dicho::nuevo()) }
    }

    fn se_deja(&self) -> bool {
        cerrojo(&self.dicho).equipo.flatten().is_some_and(|e| e.capacidades & CAP_MI_MUSICA != 0)
    }

    /// Cómo está y, si hay algo que manejar, qué es. `llega`: el sonido del
    /// celular está saliendo por la PC, que ya mide sus ondas.
    fn ver(&self, llega: bool) -> (Manejada, Option<Medio>) {
        let dicho = cerrojo(&self.dicho);
        let Some(equipo) = dicho.equipo.filter(|_| dicho.presente) else { return (Manejada::Nada, None) };
        if equipo.is_none_or(|e| e.capacidades & CAP_MI_MUSICA == 0) {
            let de_antes = equipo.is_none_or(|e| e.version < SE_DEJA);
            return (if de_antes { Manejada::DeAntes } else { Manejada::Nada }, None);
        }
        let en = self.manejo.ver();
        let como = match (en.puede, en.medio) {
            (None, _) => Manejada::Nada,
            (Some(false), _) if dicho.dejo || dicho.desde.elapsed() >= ASIENTO => Manejada::Apagada,
            (Some(false), _) => Manejada::Nada,
            (Some(true), Some(m)) => {
                let mandos = Mandos {
                    suena: m.suena,
                    pausa: m.pausa,
                    anterior: m.anterior,
                    siguiente: m.siguiente,
                    volumen: en.pc.filter(|_| !llega).map(|v| v.valor),
                    pasos: en.pasos,
                    ondas: en.ondas || llega,
                    callo: !m.suena && dicho.seguir.is_some_and(|n| en.orden == (Resultado::SinRespuesta, n)),
                };
                return (Manejada::Hay(mandos), Some(m));
            }
            (Some(true), None) if dicho.contado => Manejada::NadaSuena,
            (Some(true), None) => Manejada::Nada,
        };
        (como, None)
    }

    /// Pide lo que se ve que se puede; lo demás no sale de aquí.
    fn tocar(&self, toque: Toque, llega: bool) {
        let (Manejada::Hay(mandos), Some(medio)) = self.ver(llega) else { return };
        let (vale, orden) = match toque {
            Toque::Volumen(valor) => {
                if mandos.volumen.is_some() {
                    self.manejo.mover(0, valor);
                }
                return;
            }
            Toque::Pausar => (mandos.pausa, Orden::Pausar),
            Toque::Seguir => (mandos.pausa, Orden::Seguir),
            Toque::Anterior => (mandos.anterior, Orden::Anterior),
            Toque::Siguiente => (mandos.siguiente, Orden::Siguiente),
        };
        if !vale {
            return;
        }
        let antes = self.manejo.ver().orden.1;
        self.manejo.mandar(medio.id, orden);
        // Con otra en camino no sale, y vale lo de antes.
        let n = self.manejo.ver().orden.1;
        if n != antes {
            cerrojo(&self.dicho).seguir = (orden == Orden::Seguir).then_some(n);
        }
    }
}

/// La conexión, para quien la atiende. Al soltarla, también si su tarea se corta
/// a medias, no queda nada de ella que enseñar ni a quién mandar.
pub(crate) struct Turno {
    mezcla: Arc<Mezcla>,
    conexion: Arc<Conexion>,
}

impl Turno {
    pub fn nuevo(mezcla: Arc<Mezcla>) -> Turno {
        let mut dentro = cerrojo(&mezcla.manejada.dentro);
        let conexion = Arc::new(Conexion::nueva());
        dentro.actual = Some(conexion.clone());
        dentro.decir();
        drop(dentro);
        mezcla.manejada.cambio.notify_one();
        Turno { mezcla, conexion }
    }

    /// Si se le oye. Callado no se enseña ni se le manda nada.
    pub fn presente(&self, si: bool) {
        cerrojo(&self.conexion.dicho).presente = si;
        self.mezcla.manejada.cambio.notify_one();
    }

    /// Qué dijo que es; `None`, es 0.4.0 o anterior.
    pub fn equipo(&self, equipo: Option<Equipo>) {
        cerrojo(&self.conexion.dicho).equipo = Some(equipo);
        if let Some(equipo) = equipo {
            self.conexion.manejo.equipo(equipo);
        }
        self.mezcla.manejada.cambio.notify_one();
    }

    /// Lo que cuenta de su música. `false` si no es de esto: es lo que pide
    /// cuando el que maneja es él.
    pub fn oir(&self, control: &Control) -> bool {
        let suyo = matches!(
            control,
            Control::Permiso { .. }
                | Control::Medio(_)
                | Control::Volumenes { .. }
                | Control::Aparato { .. }
                | Control::Baile(_)
        );
        if !suyo {
            return false;
        }
        if self.conexion.se_deja() {
            let manejo = &self.conexion.manejo;
            manejo.oir(control.clone());
            // Llega sin parar y no cambia lo que se enseña: quien dibuja las ondas
            // ya lo pregunta en cada cuadro.
            if matches!(control, Control::Baile(_)) {
                return true;
            }
            let puede = manejo.ver().puede == Some(true);
            let mut dicho = cerrojo(&self.conexion.dicho);
            dicho.dejo |= puede;
            dicho.contado = puede && (dicho.contado || matches!(control, Control::Medio(_)));
            // Sonó: la pausa que venga después es otra.
            if matches!(control, Control::Medio(Some(m)) if m.suena) {
                dicho.seguir = None;
            }
            drop(dicho);
            self.mezcla.manejada.cambio.notify_one();
        }
        true
    }

    /// Lo que va con cada respuesta a su latido, si se deja manejar. El «nada»
    /// también se repite: así vuelve un permiso que se perdió por el camino.
    pub fn latido(&self) -> Option<Control> {
        let nada = || Control::Mirar { que: Mira::Nada, baile: false, programa: 0 };
        self.conexion.manejo.latido().or_else(|| self.conexion.se_deja().then(nada))
    }

    /// Manda lo que no espera al latido. No termina: se suelta con la conexión.
    pub async fn llevar(&self, sesion: &Sesion) {
        self.conexion.manejo.llevar(sesion).await;
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        let mut dentro = cerrojo(&self.mezcla.manejada.dentro);
        // Puede que ya haya entrado otro.
        if dentro.actual.as_ref().is_some_and(|c| Arc::ptr_eq(c, &self.conexion)) {
            dentro.actual = None;
        }
        drop(dentro);
        self.mezcla.manejada.cambio.notify_one();
    }
}

impl Mezcla {
    /// Cómo está la música del celular conectado.
    pub fn manejada(&self) -> Manejada {
        self.que_suena().0
    }

    /// Lo mismo, con la canción si se sabe algo de ella.
    pub fn que_suena(&self) -> (Manejada, Option<Cancion>) {
        let actual = cerrojo(&self.manejada.dentro).actual.clone();
        let (como, medio) = actual.map_or((Manejada::Nada, None), |c| c.ver(self.llega_musica()));
        let sabida = |m: &Medio| m.dura > 0 || !m.titulo.is_empty() || !m.programa.is_empty();
        (como, medio.filter(sabida).map(Cancion::nueva))
    }

    /// Graves, medios y agudos de lo que suena en el celular, de 0 a 1, y cuántas
    /// veces vibra cada uno por segundo. Si su sonido llega a la PC se mide aquí;
    /// si no, lo mide él mientras se le mire.
    pub fn onda_del_celular(&self) -> Option<([f32; 3], [f32; 3])> {
        if self.llega_musica() {
            return Some(self.onda_pc());
        }
        let actual = cerrojo(&self.manejada.dentro).actual.clone();
        let [a, b, c, d, e, f] = actual?.manejo.baile()?;
        Some(([a, b, c].map(|alto| f32::from(alto) / 255.0), [d, e, f].map(|ritmo| f32::from(ritmo) / 6.0)))
    }

    /// Una orden para ella. Sin conexión, sin permiso o con ese botón apagado no
    /// hace nada, ni queda para después.
    pub fn tocar(&self, toque: Toque) {
        let actual = cerrojo(&self.manejada.dentro).actual.clone();
        if let Some(conexion) = actual {
            conexion.tocar(toque, self.llega_musica());
        }
    }

    /// Si se está viendo en ese lugar, haya algo que pintar o no: sin esto el
    /// celular no cuenta nada. Repetir lo mismo no cuesta ni manda nada, y se
    /// recuerda de una conexión a otra.
    pub fn mirar_manejada(&self, lugar: Lugar, si: bool) {
        let mut dentro = cerrojo(&self.manejada.dentro);
        let cambio = if si { dentro.lugares.insert(lugar) } else { dentro.lugares.remove(&lugar) };
        if !si {
            dentro.con_ondas.remove(&lugar);
        }
        if cambio {
            dentro.decir();
        }
    }

    /// Si en ese lugar, que ya se mira, se enseñan además sus ondas.
    pub fn mirar_ondas(&self, lugar: Lugar, si: bool) {
        let mut dentro = cerrojo(&self.manejada.dentro);
        let si = si && dentro.lugares.contains(&lugar);
        let cambio = if si { dentro.con_ondas.insert(lugar) } else { dentro.con_ondas.remove(&lugar) };
        if cambio {
            dentro.decir();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::control::{Caso, Volumen};
    use std::time::Duration;

    const SI: Control = Control::Permiso { puede: true, visto: 0, caso: Caso::Espera };
    const NO: Control = Control::Permiso { puede: false, visto: 0, caso: Caso::Espera };

    fn turno() -> (Arc<Mezcla>, Turno) {
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        (mezcla.clone(), Turno::nuevo(mezcla))
    }

    fn equipo(parche: u8, capacidades: u32) -> Option<Equipo> {
        Some(Equipo { version: Version { mayor: 0, menor: 6, parche }, capacidades, android: 0 })
    }

    /// Como si la conexión ya llevara un rato.
    fn asentado(turno: &Turno) {
        cerrojo(&turno.conexion.dicho).desde = Instant::now().checked_sub(ASIENTO).unwrap();
    }

    fn medio(suena: bool) -> Control {
        Control::Medio(Some(Medio { id: 1, suena, pausa: true, anterior: true, siguiente: false, ..Medio::default() }))
    }

    fn volumen(valor: u8) -> Control {
        let pc = Some(Volumen { valor, mudo: false });
        Control::Volumenes { visto: 0, pc, solo_celular: false, programas: Vec::new() }
    }

    fn mandos(suena: bool, volumen: Option<u8>) -> Manejada {
        Manejada::Hay(mandos_de(suena, volumen))
    }

    fn mandos_de(suena: bool, volumen: Option<u8>) -> Mandos {
        let (pausa, anterior, siguiente) = (true, true, false);
        Mandos { suena, pausa, anterior, siguiente, volumen, pasos: 0, ondas: false, callo: false }
    }

    /// Uno que se deja, ya con permiso.
    fn que_se_deja() -> (Arc<Mezcla>, Turno) {
        let (mezcla, turno) = turno();
        turno.equipo(equipo(6, CAP_MI_MUSICA));
        turno.oir(&SI);
        (mezcla, turno)
    }

    fn cancion(suena: bool, va: u32, dura: u32) -> Control {
        let (programa, titulo, artista) = ("Spotify".into(), "Marea alta".into(), "Los Faros".into());
        let m = Medio { id: 1, suena, pausa: true, va, dura, programa, titulo, artista, ..Medio::default() };
        Control::Medio(Some(m))
    }

    fn callo(mezcla: &Mezcla) -> bool {
        matches!(mezcla.manejada(), Manejada::Hay(m) if m.callo)
    }

    #[test]
    fn la_cancion_avanza_sola_y_solo_es_novedad_si_salta() {
        let (mezcla, turno) = que_se_deja();
        let cual = || mezcla.que_suena().1.unwrap();
        turno.oir(&cancion(true, 60_000, 200_000));
        let antes = cual();
        assert_eq!([&antes.titulo, &antes.artista, &antes.programa], ["Marea alta", "Los Faros", "Spotify"]);
        std::thread::sleep(Duration::from_millis(30));
        assert!((60_025..62_000).contains(&antes.va()), "{}", antes.va());
        // El celular lo repite con el tiempo de ahora.
        turno.oir(&cancion(true, antes.va(), 200_000));
        assert!(antes == cual());
        turno.oir(&cancion(true, 90_000, 200_000));
        assert!(antes != cual(), "saltó");
        turno.oir(&cancion(false, antes.va(), 200_000));
        assert!(antes != cual(), "en pausa deja de avanzar");
        // Nunca pasa del final.
        turno.oir(&cancion(true, 199_999, 200_000));
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(cual().va(), 200_000);
        // Sin duración, el tiempo no cuenta.
        turno.oir(&cancion(true, 5_000, 0));
        let antes = cual();
        turno.oir(&cancion(true, 90_000, 0));
        assert!(antes == cual());
        // La que no dice nada de sí no se conoce, y sin permiso no queda ninguna.
        turno.oir(&medio(true));
        assert!(mezcla.que_suena().1.is_none());
        turno.oir(&cancion(true, 0, 0));
        turno.oir(&NO);
        assert!(mezcla.que_suena().1.is_none());
    }

    #[test]
    fn lo_que_suena_no_se_escribe_en_un_registro() {
        let (mezcla, turno) = que_se_deja();
        turno.oir(&cancion(true, 0, 0));
        let dicho = format!("{:?}", mezcla.que_suena());
        assert!(["Marea", "Faros", "Spotify"].iter().all(|que| !dicho.contains(que)), "{dicho}");
    }

    #[test]
    fn si_no_hace_caso_se_dice_hasta_que_suene_o_se_pida_otra_cosa() {
        let (mezcla, turno) = que_se_deja();
        let contesta = |visto, caso| turno.oir(&Control::Permiso { puede: true, visto, caso });
        turno.oir(&medio(false));
        mezcla.tocar(Toque::Seguir);
        assert!(!callo(&mezcla), "aún está en ello");
        contesta(1, Caso::SinRespuesta);
        assert!(callo(&mezcla));
        // Que repita la misma pausa no lo quita; sonar, sí, y no vuelve al parar.
        turno.oir(&medio(false));
        assert!(callo(&mezcla));
        turno.oir(&medio(true));
        turno.oir(&medio(false));
        assert!(!callo(&mezcla));
        // Otra orden también lo quita, y solo se dice si lo que falló fue seguir.
        mezcla.tocar(Toque::Seguir);
        contesta(2, Caso::SinRespuesta);
        assert!(callo(&mezcla));
        mezcla.tocar(Toque::Anterior);
        assert!(!callo(&mezcla));
        contesta(3, Caso::SinRespuesta);
        assert!(!callo(&mezcla));
    }

    #[test]
    fn los_pasos_y_las_ondas_son_los_del_aparato() {
        let (mezcla, turno) = que_se_deja();
        turno.oir(&medio(true));
        assert!(turno.oir(&Control::Aparato { pasos: 15, ondas: true }));
        assert_eq!(mezcla.manejada(), Manejada::Hay(Mandos { pasos: 15, ondas: true, ..mandos_de(true, None) }));
    }

    #[test]
    fn las_ondas_se_piden_solo_donde_se_ven_y_no_despiertan_a_nadie() {
        let (mezcla, turno) = que_se_deja();
        turno.oir(&medio(true));
        let pide = || matches!(turno.latido(), Some(Control::Mirar { baile: true, .. }));
        mezcla.mirar_ondas(Lugar::Ventana, true);
        assert!(!pide(), "ahí no se mira");
        mezcla.mirar_manejada(Lugar::Controles, true);
        assert!(!pide());
        mezcla.mirar_manejada(Lugar::Ventana, true);
        mezcla.mirar_ondas(Lugar::Ventana, true);
        assert!(pide());
        let entorno = crate::prioridad::entorno().unwrap();
        let avisa = || {
            entorno.block_on(async {
                tokio::time::timeout(Duration::from_millis(20), mezcla.manejada.cambio.notified()).await.is_ok()
            })
        };
        assert!(avisa(), "lo de antes");
        assert!(turno.oir(&Control::Baile([255, 0, 51, 6, 12, 60])));
        assert!(!avisa());
        assert_eq!(mezcla.onda_del_celular(), Some(([1.0, 0.0, 0.2], [1.0, 2.0, 10.0])));
        // Si su sonido llega, valen las que mide la PC.
        mezcla.fijar_llega_musica(true);
        mezcla.anotar_ondas([0.5; 3], [3.0; 3], &[]);
        assert_eq!(mezcla.onda_del_celular(), Some(([0.5; 3], [3.0; 3])));
        mezcla.fijar_llega_musica(false);
        // Al dejar de verse la ventana quedan los controles, que no las enseñan.
        mezcla.mirar_manejada(Lugar::Ventana, false);
        assert!(!pide() && mezcla.onda_del_celular().is_none());
    }

    #[test]
    fn cada_caso_se_dice_solo_cuando_se_sabe() {
        let (mezcla, turno) = turno();
        assert_eq!(mezcla.manejada(), Manejada::Nada, "aún no dijo qué es");
        turno.equipo(equipo(5, CAP_MI_MUSICA));
        assert_eq!(mezcla.manejada(), Manejada::Nada, "aún no dijo si deja");
        turno.oir(&NO);
        assert_eq!(mezcla.manejada(), Manejada::Nada, "recién llegado puede que aún no lo haya dicho");
        asentado(&turno);
        assert_eq!(mezcla.manejada(), Manejada::Apagada);
        // Lo que venía de camino sin permiso no se guarda.
        turno.oir(&Control::Medio(None));
        turno.oir(&SI);
        assert_eq!(mezcla.manejada(), Manejada::Nada, "deja, pero aún no contó qué suena");
        turno.oir(&Control::Medio(None));
        assert_eq!(mezcla.manejada(), Manejada::NadaSuena);
        turno.oir(&medio(true));
        assert_eq!(mezcla.manejada(), mandos(true, None));
        turno.oir(&volumen(60));
        assert_eq!(mezcla.manejada(), mandos(true, Some(60)));
        turno.oir(&medio(false));
        assert_eq!(mezcla.manejada(), mandos(false, Some(60)), "en pausa");
        // Al quitarlo se borra lo que se veía.
        turno.oir(&NO);
        assert_eq!(mezcla.manejada(), Manejada::Apagada);
        turno.oir(&SI);
        assert_eq!(mezcla.manejada(), Manejada::Nada);
    }

    #[test]
    fn si_quita_el_permiso_recien_conectado_se_dice_al_momento() {
        let (mezcla, turno) = turno();
        turno.equipo(equipo(5, CAP_MI_MUSICA));
        turno.oir(&SI);
        turno.oir(&NO);
        assert_eq!(mezcla.manejada(), Manejada::Apagada);
    }

    #[test]
    fn a_un_celular_de_antes_se_le_reconoce_por_su_version() {
        for (dijo, espera) in [
            (None, Manejada::DeAntes),
            (equipo(4, 0), Manejada::DeAntes),
            // De los que saben, pero no se ofrece: no se le pide actualizar.
            (equipo(5, 0), Manejada::Nada),
        ] {
            let (mezcla, turno) = turno();
            turno.equipo(dijo);
            // Aunque lo mandara, no lo anunció.
            assert!(turno.oir(&SI) && turno.oir(&medio(true)));
            assert_eq!((mezcla.manejada(), turno.latido()), (espera, None), "{dijo:?}");
        }
    }

    #[test]
    fn callado_o_soltado_no_queda_nada_y_el_viejo_no_borra_al_nuevo() {
        let (mezcla, viejo) = turno();
        viejo.equipo(equipo(5, CAP_MI_MUSICA));
        viejo.oir(&SI);
        viejo.oir(&medio(true));
        viejo.presente(false);
        assert_eq!(mezcla.manejada(), Manejada::Nada);
        viejo.presente(true);
        assert_eq!(mezcla.manejada(), mandos(true, None));
        let nuevo = Turno::nuevo(mezcla.clone());
        assert_eq!(mezcla.manejada(), Manejada::Nada, "no hereda nada");
        nuevo.equipo(equipo(5, CAP_MI_MUSICA));
        nuevo.oir(&NO);
        asentado(&nuevo);
        // La tarea vieja habla y se suelta tarde.
        viejo.oir(&medio(false));
        drop(viejo);
        assert_eq!(mezcla.manejada(), Manejada::Apagada);
        drop(nuevo);
        assert_eq!(mezcla.manejada(), Manejada::Nada);
    }

    #[test]
    fn lo_que_pide_cuando_maneja_el_no_es_de_aqui() {
        let (_mezcla, turno) = turno();
        turno.equipo(equipo(5, CAP_MI_MUSICA));
        for suyo in [
            Control::Mirar { que: Mira::Hoja, baile: true, programa: 0 },
            Control::Mandar { n: 1, programa: 0, orden: Orden::Pausar },
            Control::Mover { n: 1, programa: 0, valor: 50 },
        ] {
            assert!(!turno.oir(&suyo));
        }
        assert!(turno.oir(&NO) && turno.oir(&medio(true)) && turno.oir(&volumen(1)));
        assert!(turno.oir(&Control::Baile([1; 6])) && turno.oir(&Control::Aparato { pasos: 15, ondas: true }));
    }

    #[test]
    fn se_mira_mientras_se_vea_en_algun_sitio() {
        let (mezcla, turno) = turno();
        let mirar = |que| Some(Control::Mirar { que, baile: false, programa: 0 });
        assert_eq!(turno.latido(), None, "no se sabe si se deja");
        turno.equipo(equipo(5, CAP_MI_MUSICA));
        for _ in 0..2 {
            assert_eq!(turno.latido(), mirar(Mira::Nada), "se repite");
        }
        mezcla.mirar_manejada(Lugar::Ventana, true);
        mezcla.mirar_manejada(Lugar::Menu, true);
        mezcla.mirar_manejada(Lugar::Ventana, false);
        assert_eq!(turno.latido(), mirar(Mira::Hoja), "queda el menú");
        // El que entra después también se mira, sin que nadie lo repita.
        let otro = Turno::nuevo(mezcla.clone());
        otro.equipo(equipo(5, CAP_MI_MUSICA));
        assert_eq!(otro.latido(), mirar(Mira::Hoja));
        mezcla.mirar_manejada(Lugar::Menu, false);
        for _ in 0..2 {
            assert_eq!(otro.latido(), mirar(Mira::Nada));
        }
    }

    #[test]
    fn con_su_sonido_en_la_pc_no_hay_barra_ni_se_mueve() {
        let (mezcla, turno) = turno();
        turno.equipo(equipo(5, CAP_MI_MUSICA));
        for dicho in [SI, medio(true), volumen(60)] {
            turno.oir(&dicho);
        }
        mezcla.fijar_llega_musica(true);
        assert_eq!(mezcla.manejada(), Manejada::Hay(Mandos { ondas: true, ..mandos_de(true, None) }));
        mezcla.tocar(Toque::Volumen(10));
        mezcla.fijar_llega_musica(false);
        assert_eq!(mezcla.manejada(), mandos(true, Some(60)));
        // Y sin él, la barra está donde la deja el dedo.
        mezcla.tocar(Toque::Volumen(10));
        assert_eq!(mezcla.manejada(), mandos(true, Some(10)));
    }
}
