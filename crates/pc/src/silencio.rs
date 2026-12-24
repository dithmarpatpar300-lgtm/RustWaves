//! Callar la salida de Windows mientras la PC suena solo en el celular, y
//! devolverla como estaba. Lo que se capturar no se entera del silencio.

use std::path::{Path, PathBuf};

#[cfg(windows)]
mod wasapi;
#[cfg(windows)]
pub use self::wasapi::Salidas;

/// En Linux todavía no se sabe callar la salida (tampoco capturarla).
#[cfg(not(windows))]
pub struct Salidas;

#[cfg(not(windows))]
impl Altavoces for Salidas {
    fn por_defecto(&self) -> Option<Defecto> {
        None
    }

    fn mudo(&self, _id: &str) -> Option<bool> {
        None
    }

    fn poner_mudo(&self, _id: &str, _mudo: bool) -> bool {
        false
    }
}

/// Si la última vez se eligió «Solo el celular».
pub fn recordado(carpeta: &Path) -> bool {
    carpeta.join("solo_celular.txt").is_file()
}

/// Deja anotada la elección; si el disco no deja, dura hasta cerrar.
pub fn recordar(carpeta: &Path, solo: bool) {
    let archivo = carpeta.join("solo_celular.txt");
    let _ = if solo { std::fs::write(archivo, "") } else { std::fs::remove_file(archivo) };
}

/// La salida por la que suena Windows.
pub struct Defecto {
    pub id: String,
    /// El cable virtual: callarlo callaría la voz del celular.
    pub cable: bool,
    pub mudo: bool,
}

/// Lo justo de las salidas de Windows para callarlas.
pub trait Altavoces {
    fn por_defecto(&self) -> Option<Defecto>;
    /// `None` si esa salida ya no está.
    fn mudo(&self, id: &str) -> Option<bool>;
    fn poner_mudo(&self, id: &str, mudo: bool) -> bool;
}

/// La salida que está en silencio porque se eligió «Solo el celular».
struct Callada {
    id: String,
    /// La calló RustWaves: es quien debe devolverla.
    nuestro: bool,
}

/// Qué se ha callado. Lo que hay que devolver está además en disco, por si el
/// programa se cierra de golpe.
pub struct Silencio<A: Altavoces> {
    altavoces: A,
    archivo: PathBuf,
    callada: Option<Callada>,
    /// Las que RustWaves calló y aún no ha podido devolver.
    pendientes: Vec<String>,
}

impl<A: Altavoces> Silencio<A> {
    /// Devuelve primero lo que quedó callado la última vez.
    pub fn nuevo(altavoces: A, carpeta: &Path) -> Silencio<A> {
        let archivo = carpeta.join("altavoces.txt");
        let pendientes = std::fs::read_to_string(&archivo)
            .map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        let mut silencio = Silencio { altavoces, archivo, callada: None, pendientes };
        silencio.devolver_pendientes();
        silencio
    }

    /// Calla o devuelve según `callar`. `true` si la persona quitó el silencio
    /// en Windows: no hay que insistir.
    pub fn seguir(&mut self, callar: bool) -> bool {
        self.devolver_pendientes();
        let defecto = callar.then(|| self.altavoces.por_defecto()).flatten().filter(|d| !d.cable);
        // Lo que se calló y ya no toca: se apagó o Windows cambió de salida.
        if self.callada.as_ref().is_some_and(|c| defecto.as_ref().is_none_or(|d| d.id != c.id)) {
            self.soltar();
        }
        let Some(defecto) = defecto else { return false };
        match &self.callada {
            Some(_) if !defecto.mudo => {
                // La abrió la persona: manda ella.
                self.callada = None;
                self.pendientes.retain(|p| *p != defecto.id);
                self.anotar();
                true
            }
            Some(_) => false,
            None => {
                let nuestro = !defecto.mudo;
                if nuestro {
                    // Primero a disco: si se cierra de golpe, se sabe qué devolver.
                    self.pendientes.push(defecto.id.clone());
                    self.anotar();
                    if !self.altavoces.poner_mudo(&defecto.id, true) {
                        self.pendientes.pop();
                        self.anotar();
                        return false;
                    }
                }
                self.callada = Some(Callada { id: defecto.id, nuestro });
                false
            }
        }
    }

    /// Deja la salida callada ahora como estaba.
    fn soltar(&mut self) {
        let Some(callada) = self.callada.take() else { return };
        if callada.nuestro {
            self.devolver(&callada.id);
        }
    }

    /// Quita el silencio y lo olvida; si la salida no está, queda anotada.
    fn devolver(&mut self, id: &str) {
        if self.altavoces.mudo(id).is_some() && self.altavoces.poner_mudo(id, false) {
            self.pendientes.retain(|p| p != id);
            self.anotar();
        }
    }

    fn devolver_pendientes(&mut self) {
        let en_uso = self.callada.as_ref().map(|c| c.id.clone());
        for id in self.pendientes.clone() {
            if en_uso.as_deref() != Some(&id) {
                self.devolver(&id);
            }
        }
    }

    fn anotar(&self) {
        if self.pendientes.is_empty() {
            let _ = std::fs::remove_file(&self.archivo);
        } else {
            let _ = std::fs::write(&self.archivo, self.pendientes.join("\n"));
        }
    }
}

impl<A: Altavoces> Drop for Silencio<A> {
    fn drop(&mut self) {
        self.soltar();
    }
}

#[cfg(test)]
mod pruebas {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use super::*;

    #[derive(Default)]
    struct Equipo {
        /// Cada salida presente y si está en silencio.
        salidas: BTreeMap<&'static str, bool>,
        defecto: &'static str,
    }

    #[derive(Clone, Default)]
    struct Falsos(Rc<RefCell<Equipo>>);

    impl Falsos {
        fn con(salidas: &[&'static str]) -> Falsos {
            let f = Falsos::default();
            let mut e = f.0.borrow_mut();
            e.salidas = salidas.iter().map(|s| (*s, false)).collect();
            e.defecto = salidas[0];
            drop(e);
            f
        }

        fn es_mudo(&self, id: &str) -> bool {
            self.0.borrow().salidas[id]
        }

        fn a_mano(&self, id: &'static str, mudo: bool) {
            self.0.borrow_mut().salidas.insert(id, mudo);
        }
    }

    impl Altavoces for Falsos {
        fn por_defecto(&self) -> Option<Defecto> {
            let e = self.0.borrow();
            let mudo = *e.salidas.get(e.defecto)?;
            Some(Defecto { id: e.defecto.into(), cable: e.defecto == "cable", mudo })
        }

        fn mudo(&self, id: &str) -> Option<bool> {
            self.0.borrow().salidas.get(id).copied()
        }

        fn poner_mudo(&self, id: &str, mudo: bool) -> bool {
            self.0.borrow_mut().salidas.get_mut(id).map(|m| *m = mudo).is_some()
        }
    }

    /// Una carpeta propia de cada prueba, vacía al empezar.
    fn carpeta(cual: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("rustwaves-silencio-{cual}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    fn anotado(c: &Path) -> String {
        std::fs::read_to_string(c.join("altavoces.txt")).unwrap_or_default()
    }

    #[test]
    fn calla_anotandolo_y_devuelve() {
        let (f, c) = (Falsos::con(&["parlantes"]), carpeta("calla"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        assert!(!s.seguir(true));
        assert!(f.es_mudo("parlantes"));
        assert_eq!(anotado(&c).trim(), "parlantes");
        assert!(!s.seguir(true) && f.es_mudo("parlantes"));
        assert!(!s.seguir(false));
        assert!(!f.es_mudo("parlantes"));
        assert_eq!(anotado(&c), "");
        s.seguir(true);
        // Al cerrar también.
        drop(s);
        assert!(!f.es_mudo("parlantes"));
    }

    #[test]
    fn lo_que_ya_estaba_callado_se_deja_callado() {
        let (f, c) = (Falsos::con(&["parlantes"]), carpeta("ajeno"));
        f.a_mano("parlantes", true);
        let mut s = Silencio::nuevo(f.clone(), &c);
        assert!(!s.seguir(true));
        assert_eq!(anotado(&c), "");
        s.seguir(false);
        assert!(f.es_mudo("parlantes"));
        // Pero si la persona lo abre mientras suena solo en el celular, se le respeta.
        s.seguir(true);
        f.a_mano("parlantes", false);
        assert!(s.seguir(true));
        assert!(!f.es_mudo("parlantes"));
    }

    #[test]
    fn si_la_persona_quita_el_silencio_no_se_insiste() {
        let (f, c) = (Falsos::con(&["parlantes"]), carpeta("quita"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        s.seguir(true);
        f.a_mano("parlantes", false);
        assert!(s.seguir(true), "se avisa para cambiar la preferencia");
        assert!(!f.es_mudo("parlantes"));
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn tras_un_cierre_brusco_se_devuelve_al_abrir() {
        let (f, c) = (Falsos::con(&["parlantes"]), carpeta("brusco"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        s.seguir(true);
        std::mem::forget(s);
        assert!(f.es_mudo("parlantes"));
        let s = Silencio::nuevo(f.clone(), &c);
        assert!(!f.es_mudo("parlantes"));
        assert_eq!(anotado(&c), "");
        drop(s);
    }

    #[test]
    fn al_cambiar_de_salida_se_devuelve_la_anterior_y_se_calla_la_nueva() {
        let (f, c) = (Falsos::con(&["parlantes", "audifonos"]), carpeta("cambia"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        s.seguir(true);
        f.0.borrow_mut().defecto = "audifonos";
        assert!(!s.seguir(true));
        assert!(!f.es_mudo("parlantes") && f.es_mudo("audifonos"));
        assert_eq!(anotado(&c).trim(), "audifonos");
    }

    #[test]
    fn lo_desenchufado_en_silencio_se_devuelve_al_volver() {
        let (f, c) = (Falsos::con(&["usb", "parlantes"]), carpeta("usb"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        s.seguir(true);
        f.0.borrow_mut().salidas.remove("usb");
        f.0.borrow_mut().defecto = "parlantes";
        s.seguir(true);
        s.seguir(false);
        assert_eq!(anotado(&c).trim(), "usb", "sigue apuntada");
        // Windows la recuerda callada.
        f.a_mano("usb", true);
        s.seguir(false);
        assert!(!f.es_mudo("usb"));
        assert_eq!(anotado(&c), "");
    }

    #[test]
    fn la_eleccion_se_recuerda() {
        let c = carpeta("elegido");
        assert!(!recordado(&c), "de fábrica suena en los dos");
        recordar(&c, true);
        assert!(recordado(&c));
        recordar(&c, false);
        assert!(!recordado(&c));
    }

    #[test]
    fn el_cable_nunca_se_calla() {
        let (f, c) = (Falsos::con(&["cable"]), carpeta("cable"));
        let mut s = Silencio::nuevo(f.clone(), &c);
        assert!(!s.seguir(true));
        assert!(!f.es_mudo("cable"));
    }
}
