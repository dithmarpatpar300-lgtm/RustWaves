//! «Por app»: la app que se manda al celular queda casi muda en la PC y lo que
//! se captura de ella se amplifica. El volumen original está además en disco, por
//! si el programa se cierra de golpe: Windows recuerda el de cada app.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use enlace::estado::{App, MAX_APPS};

use crate::captura::Toma;

#[cfg(windows)]
mod wasapi;
#[cfg(windows)]
pub use self::wasapi::{Sesiones, copiado};

/// En Linux todavía no se sabe.
#[cfg(not(windows))]
#[derive(Default)]
pub struct Sesiones {}

#[cfg(not(windows))]
impl Mezclador for Sesiones {
    fn sesiones(&self) -> Vec<Sesion> {
        Vec::new()
    }

    fn nivel(&self, _id: &str) -> f32 {
        0.0
    }

    fn poner_volumen(&self, _id: &str, _volumen: f32) -> bool {
        false
    }

    fn quitar_silencio(&self, _id: &str) {}
}

/// A cuánto se deja la app mandada: -100 dB, que no se oye pero se captura.
pub const BAJO: f32 = 0.00001;
/// Por debajo de esto, el volumen lo puso RustWaves.
pub const BAJADO: f32 = BAJO * 10.0;
/// Cuánto sigue en la lista una app que dejó de sonar: entre canción y canción
/// no debe desaparecer.
pub const RECIENTE: Duration = Duration::from_secs(10);

/// Una sesión del mezclador de Windows. Una app puede tener varias.
#[derive(Debug, Clone)]
pub struct Sesion {
    pub id: String,
    /// Lo que distingue a la app, igual de una vez a otra.
    pub clave: String,
    /// Bajo qué recuerda Windows su volumen: el programa en una salida.
    pub guarda: String,
    pub nombre: String,
    /// Su proceso principal: capturarlo trae también los que cuelgan de él.
    pub raiz: u32,
    pub sonando: bool,
    pub volumen: f32,
    pub mudo: bool,
    /// El pico que se oye ahora, de 0 a 1.
    pub nivel: f32,
}

/// Lo justo del mezclador de Windows. Todo lo que lleva `id` es de una sesión de
/// la última lista: no se vuelve a buscar.
pub trait Mezclador {
    /// Recorre las salidas y los programas: es lo único que tarda.
    fn sesiones(&self) -> Vec<Sesion>;
    fn poner_volumen(&self, id: &str, volumen: f32) -> bool;
    fn quitar_silencio(&self, id: &str);
    /// El pico de esa sesión ahora. Barato: se pide muchas veces por segundo.
    fn nivel(&self, id: &str) -> f32;
}

/// Lo que salió de una vuelta.
#[derive(Debug, Default)]
pub struct Turno {
    /// Cada una con lo fuerte que suena, de 0 a 1.
    pub apps: Vec<(App, f32)>,
    pub tomas: Vec<Toma>,
    /// Las que la persona devolvió a la PC subiéndoles el volumen.
    pub soltadas: Vec<u16>,
}

pub struct PorApp<M: Mezclador> {
    mezclador: M,
    archivo: PathBuf,
    /// El volumen que tenía cada programa en cada salida (`Sesion::guarda`); es
    /// lo que hay en el disco.
    originales: BTreeMap<String, f32>,
    /// Sesiones que se han visto bajadas, cada una con lo que tenía: si suben,
    /// fue la persona.
    bajadas: BTreeMap<String, f32>,
    /// Por proceso, lo que tenía la última sesión que se le oyó: con eso se
    /// amplifica.
    sonaba: BTreeMap<u32, f32>,
    ids: BTreeMap<String, u16>,
    sonaron: BTreeMap<String, Instant>,
    /// Las sesiones de la lista, con su app, para releer solo su medidor.
    vistas: Vec<(String, String, u16)>,
}

impl<M: Mezclador> PorApp<M> {
    /// Lo que quedó bajado la última vez se devuelve en la primera vuelta en que
    /// se vea la app.
    pub fn nuevo(mezclador: M, carpeta: &Path) -> PorApp<M> {
        let archivo = carpeta.join("volumenes.txt");
        let originales = std::fs::read_to_string(&archivo)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .filter_map(|(v, guarda)| Some((guarda.to_string(), v.parse::<f32>().ok()?)))
            // Windows rechaza un volumen de fuera de la escala.
            .filter(|(_, v)| (0.0..=1.0).contains(v))
            .collect();
        PorApp {
            mezclador,
            archivo,
            originales,
            bajadas: BTreeMap::new(),
            sonaba: BTreeMap::new(),
            ids: BTreeMap::new(),
            sonaron: BTreeMap::new(),
            vistas: Vec::new(),
        }
    }

    /// El programa de cada app, para enseñar su icono.
    pub fn rutas(&self) -> BTreeMap<u16, String> {
        self.ids.iter().map(|(clave, id)| (*id, clave.clone())).collect()
    }

    /// Lo fuerte que suena ahora cada app de la lista, de 0 a 1.
    pub fn niveles(&self) -> Vec<(u16, f32)> {
        let mut niveles: BTreeMap<u16, f32> = BTreeMap::new();
        for (sesion, guarda, app) in &self.vistas {
            let suyo = niveles.entry(*app).or_default();
            *suyo = suyo.max(self.como_sonaba(sesion, guarda, self.mezclador.nivel(sesion)));
        }
        niveles.into_iter().collect()
    }

    /// Si el medidor lee lo ya bajado, se amplifica como la captura.
    fn como_sonaba(&self, id: &str, guarda: &str, nivel: f32) -> f32 {
        match self.original(id, guarda) {
            Some(original) if nivel <= BAJADO => nivel * original / BAJO,
            _ => nivel,
        }
    }

    /// Lo que tenía una sesión: lo suyo o, si no se vio entera, lo anotado.
    fn original(&self, id: &str, guarda: &str) -> Option<f32> {
        self.bajadas.get(id).or_else(|| self.originales.get(guarda)).copied()
    }

    /// Si queda algún volumen por devolver.
    pub fn pendiente(&self) -> bool {
        !self.originales.is_empty()
    }

    /// `activo`: el celular está oyendo y se manda «Por app». `elegidas`: las
    /// que se quieren allí.
    pub fn seguir(&mut self, activo: bool, elegidas: &BTreeSet<u16>, ahora: Instant) -> Turno {
        let sesiones = self.mezclador.sesiones();
        for s in &sesiones {
            let n = self.ids.len() as u16;
            self.ids.entry(s.clave.clone()).or_insert(n + 1);
            if s.sonando && !s.mudo && s.volumen > 0.0 {
                self.sonaron.insert(s.clave.clone(), ahora);
            }
        }
        let elegida = |ids: &BTreeMap<String, u16>, s: &Sesion| elegidas.contains(&ids[&s.clave]);
        // La persona subió una que estaba bajada: vuelve entera a la PC.
        let soltadas: BTreeSet<&str> = sesiones
            .iter()
            .filter(|s| activo && elegida(&self.ids, s) && self.bajadas.contains_key(&s.id) && s.volumen > BAJADO)
            .map(|s| s.clave.as_str())
            .collect();

        let mut tomas: Vec<Toma> = Vec::new();
        let mut devueltas: BTreeMap<&str, bool> = BTreeMap::new();
        let mut oidas = BTreeSet::new();
        if !activo {
            self.sonaba.clear();
        }
        for s in &sesiones {
            // A cero la dejó la persona: ni se captura ni se toca.
            if s.volumen == 0.0 {
                continue;
            }
            if activo && elegida(&self.ids, s) && !soltadas.contains(s.clave.as_str()) {
                if let Some(original) = self.bajar(s) {
                    if s.sonando && oidas.insert(s.raiz) {
                        self.sonaba.insert(s.raiz, original);
                    }
                    if !tomas.iter().any(|t| t.pid == s.raiz) {
                        tomas.push(Toma { pid: s.raiz, app: self.ids[&s.clave], ganancia: original / BAJO });
                    }
                }
            } else {
                let Some(original) = self.original(&s.id, &s.guarda) else { continue };
                let hecho = s.volumen > BAJADO || self.mezclador.poner_volumen(&s.id, original);
                *devueltas.entry(s.guarda.as_str()).or_insert(true) &= hecho;
                if hecho {
                    self.bajadas.remove(&s.id);
                }
            }
        }
        // Solo se olvida lo que de verdad se vio y se devolvió.
        let antes = self.originales.len();
        self.originales.retain(|guarda, _| devueltas.get(guarda.as_str()) != Some(&true));
        if self.originales.len() != antes {
            self.anotar();
        }
        for t in &mut tomas {
            if let Some(&original) = self.sonaba.get(&t.pid) {
                t.ganancia = original / BAJO;
            }
        }
        tomas.sort_by_key(|t| t.pid);

        let mut apps: Vec<(App, f32)> = Vec::new();
        let mut vistas = Vec::new();
        for s in &sesiones {
            let id = self.ids[&s.clave];
            let elegida = elegidas.contains(&id) && !soltadas.contains(s.clave.as_str());
            let reciente = self.sonaron.get(&s.clave).is_some_and(|t| ahora.duration_since(*t) <= RECIENTE);
            if !(elegida || reciente) {
                continue;
            }
            vistas.push((s.id.clone(), s.guarda.clone(), id));
            let nivel = self.como_sonaba(&s.id, &s.guarda, s.nivel);
            match apps.iter_mut().find(|(a, _)| a.id == id) {
                Some((_, suyo)) => *suyo = suyo.max(nivel),
                None => apps.push((App { id, elegida, nombre: s.nombre.clone() }, nivel)),
            }
        }
        self.vistas = vistas;
        apps.sort_by(|(a, _), (b, _)| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()).then(a.id.cmp(&b.id)));
        apps.truncate(MAX_APPS);
        let soltadas = soltadas.iter().map(|clave| self.ids[*clave]).collect();
        Turno { apps, tomas, soltadas }
    }

    /// Deja la sesión casi muda y devuelve el volumen que tenía.
    fn bajar(&mut self, s: &Sesion) -> Option<f32> {
        if !self.originales.contains_key(&s.guarda) {
            // Ya bajada y sin apunte: de una vez anterior que se perdió.
            let original = if s.volumen > BAJADO { s.volumen } else { 1.0 };
            // Primero a disco: si se cierra de golpe, se sabe qué devolver. Sin
            // apunte no se baja.
            self.originales.insert(s.guarda.clone(), original);
            if !self.anotar() {
                self.originales.remove(&s.guarda);
                return None;
            }
        }
        let original = if s.volumen > BAJADO { s.volumen } else { self.original(&s.id, &s.guarda)? };
        if s.volumen > BAJADO && !self.mezclador.poner_volumen(&s.id, BAJO) {
            return None;
        }
        self.bajadas.insert(s.id.clone(), original);
        Some(original)
    }

    /// Se escribe aparte y se renombra: un corte no lo deja a medias.
    fn anotar(&self) -> bool {
        if self.originales.is_empty() {
            let _ = std::fs::remove_file(&self.archivo);
            return true;
        }
        let lineas: Vec<String> = self.originales.iter().map(|(guarda, v)| format!("{v}\t{guarda}")).collect();
        let nuevo = self.archivo.with_extension("nuevo");
        std::fs::write(&nuevo, lineas.join("\n")).and_then(|()| std::fs::rename(&nuevo, &self.archivo)).is_ok()
    }
}

impl<M: Mezclador> Drop for PorApp<M> {
    fn drop(&mut self) {
        if self.pendiente() {
            self.seguir(false, &BTreeSet::new(), Instant::now());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Clone, Default)]
    struct Falso(Rc<RefCell<Vec<Sesion>>>);

    impl Falso {
        fn sumar(&self, id: &str, clave: &str, raiz: u32, volumen: f32) {
            self.0.borrow_mut().push(Sesion {
                id: id.into(),
                clave: clave.into(),
                guarda: clave.into(),
                nombre: clave.to_uppercase(),
                raiz,
                sonando: true,
                volumen,
                mudo: false,
                nivel: 0.5,
            });
        }

        fn volumen(&self, id: &str) -> f32 {
            self.0.borrow().iter().find(|s| s.id == id).unwrap().volumen
        }

        fn cambiar(&self, id: &str, como: impl FnOnce(&mut Sesion)) {
            como(self.0.borrow_mut().iter_mut().find(|s| s.id == id).unwrap());
        }
    }

    impl Mezclador for Falso {
        fn sesiones(&self) -> Vec<Sesion> {
            self.0.borrow().clone()
        }

        fn poner_volumen(&self, id: &str, volumen: f32) -> bool {
            self.cambiar(id, |s| s.volumen = volumen);
            true
        }

        fn quitar_silencio(&self, id: &str) {
            self.cambiar(id, |s| s.mudo = false);
        }

        fn nivel(&self, id: &str) -> f32 {
            self.0.borrow().iter().find(|s| s.id == id).unwrap().nivel
        }
    }

    /// Una carpeta propia de cada prueba, vacía al empezar.
    fn carpeta(cual: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("rustwaves-porapp-{cual}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    fn anotado(c: &Path) -> String {
        std::fs::read_to_string(c.join("volumenes.txt")).unwrap_or_default()
    }

    fn solo(id: u16) -> BTreeSet<u16> {
        BTreeSet::from([id])
    }

    /// Chrome a 0,5 (id 1) y foobar a 1 (id 2).
    fn dos(cual: &str) -> (Falso, PorApp<Falso>, PathBuf) {
        let (f, c) = (Falso::default(), carpeta(cual));
        f.sumar("c", "chrome", 10, 0.5);
        f.sumar("f", "foobar", 20, 1.0);
        let mut p = PorApp::nuevo(f.clone(), &c);
        p.seguir(false, &BTreeSet::new(), Instant::now());
        (f, p, c)
    }

    #[test]
    fn baja_solo_la_elegida_anotandolo_y_la_devuelve() {
        let (f, mut p, c) = dos("baja");
        let t = p.seguir(true, &solo(1), Instant::now());
        assert_eq!((f.volumen("c"), f.volumen("f")), (BAJO, 1.0));
        assert_eq!(anotado(&c), "0.5\tchrome");
        assert_eq!(t.tomas, [Toma { pid: 10, app: 1, ganancia: 0.5 / BAJO }]);
        assert_eq!(t.apps.iter().map(|(a, _)| (a.id, a.elegida)).collect::<Vec<_>>(), [(1, true), (2, false)]);
        // Otra vuelta no cambia nada.
        assert_eq!(p.seguir(true, &solo(1), Instant::now()).tomas, t.tomas);
        assert!(p.seguir(true, &BTreeSet::new(), Instant::now()).tomas.is_empty());
        assert_eq!(f.volumen("c"), 0.5);
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn el_medidor_se_lee_sin_volver_a_mirar_las_apps() {
        let (f, mut p, _) = dos("medidor");
        p.seguir(true, &solo(1), Instant::now());
        // La bajada se mide casi muda: se amplía a como sonaba.
        f.cambiar("c", |s| s.nivel = 0.8 * BAJO);
        f.cambiar("f", |s| s.nivel = 0.25);
        let niveles = p.niveles();
        assert_eq!(niveles.iter().map(|&(id, _)| id).collect::<Vec<_>>(), [1, 2]);
        assert!((niveles[0].1 - 0.4).abs() < 0.001 && niveles[1].1 == 0.25, "{niveles:?}");
    }

    #[test]
    fn sin_el_celular_oyendo_no_se_baja_nada() {
        let (f, mut p, c) = dos("inactivo");
        let t = p.seguir(false, &solo(1), Instant::now());
        assert!(t.tomas.is_empty() && t.apps[0].0.elegida);
        assert_eq!(f.volumen("c"), 0.5);
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn si_la_persona_le_sube_el_volumen_vuelve_a_la_pc() {
        let (f, mut p, c) = dos("sube");
        f.sumar("c2", "chrome", 10, 0.5);
        p.seguir(true, &solo(1), Instant::now());
        f.cambiar("c", |s| s.volumen = 0.3);
        let t = p.seguir(true, &solo(1), Instant::now());
        assert_eq!(t.soltadas, [1]);
        assert!(t.tomas.is_empty() && !t.apps[0].0.elegida);
        // La que subió queda como la dejó; la otra, como estaba.
        assert_eq!((f.volumen("c"), f.volumen("c2")), (0.3, 0.5));
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn una_sesion_nueva_de_la_elegida_tambien_se_baja() {
        let (f, mut p, _) = dos("nueva");
        p.seguir(true, &solo(1), Instant::now());
        f.sumar("c2", "chrome", 10, 1.0);
        let t = p.seguir(true, &solo(1), Instant::now());
        assert_eq!(f.volumen("c2"), BAJO);
        // Manda el primer original, y no se captura dos veces.
        assert_eq!(t.tomas, [Toma { pid: 10, app: 1, ganancia: 0.5 / BAJO }]);
    }

    #[test]
    fn tras_un_cierre_brusco_se_devuelve_cuando_la_app_aparece() {
        let (f, mut p, c) = dos("brusco");
        p.seguir(true, &solo(1), Instant::now());
        std::mem::forget(p);
        let chrome = f.0.borrow_mut().remove(0);
        let mut p = PorApp::nuevo(f.clone(), &c);
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!(anotado(&c), "0.5\tchrome", "sigue apuntada");
        f.0.borrow_mut().push(chrome);
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!(f.volumen("c"), 0.5);
        assert!(!p.pendiente());
    }

    #[test]
    fn al_cerrar_se_devuelve() {
        let (f, mut p, c) = dos("cerrar");
        p.seguir(true, &solo(1), Instant::now());
        drop(p);
        assert_eq!(f.volumen("c"), 0.5);
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn la_lista_tiene_lo_que_suena_y_lo_elegido() {
        let (f, mut p, _) = dos("lista");
        f.sumar("m", "mudo", 30, 1.0);
        f.cambiar("m", |s| s.mudo = true);
        let ahora = Instant::now();
        let nombres = |t: &Turno| t.apps.iter().map(|(a, _)| a.nombre.clone()).collect::<Vec<_>>();
        assert_eq!(nombres(&p.seguir(false, &BTreeSet::new(), ahora)), ["CHROME", "FOOBAR"]);
        f.cambiar("c", |s| s.sonando = false);
        f.cambiar("f", |s| s.sonando = false);
        assert_eq!(nombres(&p.seguir(false, &BTreeSet::new(), ahora + RECIENTE / 2)).len(), 2);
        assert_eq!(nombres(&p.seguir(false, &solo(2), ahora + RECIENTE * 2)), ["FOOBAR"]);
    }

    #[test]
    fn al_cambiar_de_salida_cada_una_recupera_su_volumen() {
        let (f, mut p, c) = dos("salidas");
        p.seguir(true, &solo(1), Instant::now());
        // Se conectan unos audífonos: la app abre otra sesión, con lo suyo.
        f.sumar("c2", "chrome", 10, 1.0);
        f.cambiar("c2", |s| s.guarda = "chrome-audifonos".into());
        p.seguir(true, &solo(1), Instant::now());
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!((f.volumen("c"), f.volumen("c2")), (0.5, 1.0));
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn lo_de_una_salida_que_no_esta_se_devuelve_cuando_vuelve() {
        let (f, mut p, c) = dos("desconectada");
        p.seguir(true, &solo(1), Instant::now());
        let parlantes = f.0.borrow_mut().remove(0);
        f.sumar("c2", "chrome", 10, 1.0);
        f.cambiar("c2", |s| s.guarda = "chrome-audifonos".into());
        p.seguir(true, &solo(1), Instant::now());
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!(f.volumen("c2"), 1.0);
        assert_eq!(anotado(&c), "0.5\tchrome", "la de los parlantes sigue apuntada");
        f.0.borrow_mut().push(parlantes);
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!(f.volumen("c"), 0.5);
        assert!(!p.pendiente());
    }

    #[test]
    fn dos_volumenes_de_un_programa_vuelven_como_estaban() {
        let (f, mut p, _) = dos("dos-volumenes");
        f.sumar("c2", "chrome", 10, 0.2);
        p.seguir(true, &solo(1), Instant::now());
        p.seguir(false, &BTreeSet::new(), Instant::now());
        assert_eq!((f.volumen("c"), f.volumen("c2")), (0.5, 0.2));
    }

    #[test]
    fn un_apunte_imposible_no_se_usa() {
        let (f, c) = (Falso::default(), carpeta("imposible"));
        std::fs::write(c.join("volumenes.txt"), "NaN\tchrome\n5\tfoobar").unwrap();
        f.sumar("c", "chrome", 10, BAJO);
        let p = PorApp::nuevo(f.clone(), &c);
        assert!(!p.pendiente());
    }

    #[test]
    fn si_no_se_puede_anotar_no_se_baja() {
        let (f, mut p, c) = dos("sin-disco");
        std::fs::create_dir(c.join("volumenes.txt")).unwrap();
        assert!(p.seguir(true, &solo(1), Instant::now()).tomas.is_empty());
        assert_eq!(f.volumen("c"), 0.5);
        assert!(!p.pendiente());
    }

    #[test]
    fn se_amplifica_como_la_sesion_que_suena() {
        let (f, mut p, _) = dos("suena");
        // Parada en los parlantes a 1 y sonando en los audífonos a 0,2.
        f.cambiar("c", |s| (s.sonando, s.volumen) = (false, 1.0));
        f.sumar("c2", "chrome", 10, 0.2);
        let t = p.seguir(true, &solo(1), Instant::now());
        assert_eq!(t.tomas, [Toma { pid: 10, app: 1, ganancia: 0.2 / BAJO }]);
        // En pausa no cambia: cambiarlo reabriría la captura.
        f.cambiar("c2", |s| s.sonando = false);
        assert_eq!(p.seguir(true, &solo(1), Instant::now()).tomas, t.tomas);
    }

    #[test]
    fn lo_que_la_persona_dejo_a_cero_no_se_toca() {
        let (f, mut p, c) = dos("cero");
        f.cambiar("c", |s| s.volumen = 0.0);
        assert!(p.seguir(true, &solo(1), Instant::now()).tomas.is_empty());
        assert_eq!(f.volumen("c"), 0.0);
        assert_eq!(anotado(&c), "");
    }
}
