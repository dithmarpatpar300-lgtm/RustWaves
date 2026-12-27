//! «¿Por qué no conecta?»: qué dice cada punto, y el hilo que se lo pregunta al
//! sistema. La decisión es lógica sola; lo que se le pregunta a Windows está en
//! `conecta/windows.rs`.

use std::net::IpAddr;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{Real, quien_ocupa, sigue_abierta};

use crate::cerrojo;

/// En Linux no se averigua de quién es el puerto.
#[cfg(not(windows))]
pub fn quien_ocupa(_puerto: u16) -> Ocupante {
    Ocupante::Otro
}

#[cfg(not(windows))]
pub fn sigue_abierta(_proceso: u32) -> bool {
    false
}

/// Los bits de los perfiles del cortafuegos de Windows.
pub const DOMINIO: i32 = 1;
pub const PRIVADO: i32 = 2;
pub const PUBLICO: i32 = 4;
/// Los protocolos de una regla que dejan pasar lo de RustWaves.
pub const UDP: i32 = 17;
pub const CUALQUIERA: i32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Categoria {
    Privada,
    Publica,
    /// La de una empresa.
    Dominio,
}

impl Categoria {
    fn perfil(self) -> i32 {
        match self {
            Categoria::Privada => PRIVADO,
            Categoria::Publica => PUBLICO,
            Categoria::Dominio => DOMINIO,
        }
    }
}

/// La red de la dirección por la que escucha RustWaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Red {
    pub nombre: String,
    pub categoria: Categoria,
}

/// Una regla del cortafuegos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regla {
    pub programa: String,
    pub activa: bool,
    pub entrada: bool,
    pub permite: bool,
    pub protocolo: i32,
    pub perfiles: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cortafuegos {
    /// Los perfiles en los que está encendido.
    pub encendido: i32,
    /// Los perfiles en los que corta toda entrada, diga lo que diga una regla.
    pub cierra_todo: i32,
    pub reglas: Vec<Regla>,
}

/// Quién ocupa el puerto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ocupante {
    /// Otro RustWaves, al que se le puede pedir que se cierre.
    Copia(u32),
    Otro,
}

/// Lo que se le preguntó al sistema: aún nada, no se pudo, o la respuesta.
pub type Lectura<T> = Option<Option<T>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sello {
    Bien,
    /// Impide conectar.
    Mal,
    /// Conecta, pero falta algo.
    Ojo,
    /// No se sabe.
    Nada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Punto {
    Red,
    Cortafuegos,
    RustWaves,
    Cable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dice {
    /// Aún no se ha leído.
    Nada,
    NoSePudo,
    SinRed,
    RedPublica(String),
    RedPrivada(String),
    RedDominio(String),
    /// En Linux no se sabe si es pública.
    RedLista,
    Bloquea,
    Deja,
    Permiso,
    Listo,
    /// En Linux, con lo del cortafuegos.
    ListoPuerto,
    OtraCopia,
    OtroPrograma,
    SinEscucha,
    CableInstalado,
    CableFalta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    Arreglar,
    Cambiar,
    Cerrar(u32),
    Instalar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    pub punto: Punto,
    pub sello: Sello,
    pub dice: Dice,
    pub boton: Option<Boton>,
}

/// Con lo que se deciden las filas.
pub struct Datos<'a> {
    pub windows: bool,
    pub sin_red: bool,
    pub sin_escucha: bool,
    pub ocupado: Option<Ocupante>,
    pub cable: bool,
    pub red: &'a Lectura<Red>,
    pub cortafuegos: &'a Lectura<Cortafuegos>,
    /// Windows está preguntando por el permiso, o se acaba de conceder.
    pub arreglando: bool,
    /// La ruta de este programa.
    pub programa: &'a str,
}

/// Si el cortafuegos deja entrar a `programa` en ese perfil. Una regla que
/// bloquea gana a las que permiten.
pub fn deja_pasar(c: &Cortafuegos, programa: &str, perfil: i32) -> bool {
    if c.encendido & perfil == 0 {
        return true;
    }
    let suyo = programa.to_lowercase();
    let suyas: Vec<&Regla> = c
        .reglas
        .iter()
        .filter(|r| r.activa && r.entrada && r.perfiles & perfil != 0 && matches!(r.protocolo, UDP | CUALQUIERA))
        .filter(|r| r.programa.to_lowercase() == suyo)
        .collect();
    c.cierra_todo & perfil == 0 && suyas.iter().any(|r| r.permite) && suyas.iter().all(|r| r.permite)
}

fn fila(punto: Punto, sello: Sello, dice: Dice, boton: Option<Boton>) -> Fila {
    Fila { punto, sello, dice, boton }
}

fn la_red(d: &Datos) -> Fila {
    let de = |sello, dice, boton| fila(Punto::Red, sello, dice, boton);
    if d.sin_red {
        return de(Sello::Mal, Dice::SinRed, None);
    }
    if !d.windows {
        return de(Sello::Bien, Dice::RedLista, None);
    }
    match d.red {
        None => de(Sello::Nada, Dice::Nada, None),
        Some(None) => de(Sello::Nada, Dice::NoSePudo, None),
        Some(Some(red)) => {
            let nombre = red.nombre.clone();
            match red.categoria {
                Categoria::Privada => de(Sello::Bien, Dice::RedPrivada(nombre), None),
                Categoria::Publica => de(Sello::Mal, Dice::RedPublica(nombre), Some(Boton::Cambiar)),
                Categoria::Dominio => de(Sello::Bien, Dice::RedDominio(nombre), None),
            }
        }
    }
}

fn el_cortafuegos(d: &Datos) -> Fila {
    let de = |sello, dice, boton| fila(Punto::Cortafuegos, sello, dice, boton);
    if d.arreglando {
        return de(Sello::Nada, Dice::Permiso, None);
    }
    // Qué perfil mirar lo dice la red.
    let red = d.red.as_ref().map(|r| r.as_ref().filter(|_| !d.sin_red));
    match (red, d.cortafuegos) {
        (None, _) | (_, None) => de(Sello::Nada, Dice::Nada, None),
        (Some(None), _) | (_, Some(None)) => de(Sello::Nada, Dice::NoSePudo, None),
        (Some(Some(red)), Some(Some(c))) => {
            if deja_pasar(c, d.programa, red.categoria.perfil()) {
                return de(Sello::Bien, Dice::Deja, None);
            }
            // La regla que se pone es de redes privadas: si ya está, si se corta
            // toda entrada o en la red de una empresa, «Arreglar» no cambiaría
            // nada.
            let sirve = red.categoria != Categoria::Dominio
                && c.cierra_todo & PRIVADO == 0 && !deja_pasar(c, d.programa, PRIVADO);
            de(Sello::Mal, Dice::Bloquea, sirve.then_some(Boton::Arreglar))
        }
    }
}

fn rustwaves(d: &Datos) -> Fila {
    let de = |sello, dice, boton| fila(Punto::RustWaves, sello, dice, boton);
    match d.ocupado {
        _ if d.sin_red => de(Sello::Nada, Dice::NoSePudo, None),
        Some(Ocupante::Copia(proceso)) => de(Sello::Mal, Dice::OtraCopia, Some(Boton::Cerrar(proceso))),
        Some(Ocupante::Otro) => de(Sello::Mal, Dice::OtroPrograma, None),
        None if d.sin_escucha => de(Sello::Mal, Dice::SinEscucha, None),
        None => de(Sello::Bien, if d.windows { Dice::Listo } else { Dice::ListoPuerto }, None),
    }
}

/// Las filas de la página, en orden. En Linux, solo la red y RustWaves.
pub fn filas(d: &Datos) -> Vec<Fila> {
    if !d.windows {
        return vec![la_red(d), rustwaves(d)];
    }
    let cable = if d.cable {
        fila(Punto::Cable, Sello::Bien, Dice::CableInstalado, None)
    } else {
        fila(Punto::Cable, Sello::Ojo, Dice::CableFalta, Some(Boton::Instalar))
    };
    vec![la_red(d), el_cortafuegos(d), rustwaves(d), cable]
}

/// La red del adaptador que tiene esa dirección: las demás (Hyper-V, WSL, una
/// VPN) no cuentan.
pub fn red_de(ip: IpAddr, adaptadores: &[(String, Vec<IpAddr>)], redes: &[(String, Red)]) -> Option<Red> {
    let (suyo, _) = adaptadores.iter().find(|(_, suyas)| suyas.contains(&ip))?;
    redes.iter().find(|(id, _)| id.eq_ignore_ascii_case(suyo)).map(|(_, red)| red.clone())
}

/// Cada cuánto se mira con la página a la vista.
pub const CADA: Duration = Duration::from_secs(2);
/// Si leer las reglas tarda más que `LENTO`, se releen cada `CADA_LENTO`.
const LENTO: Duration = Duration::from_millis(100);
const CADA_LENTO: Duration = Duration::from_secs(10);
/// Lo que se espera a que la regla aparezca tras conceder el permiso.
const PLAZO_REGLA: Duration = Duration::from_secs(10);

/// Si toca releer las reglas, `desde` la última vez, que costó `tardo`.
fn toca_releer(desde: Duration, tardo: Duration) -> bool {
    desde >= if tardo > LENTO { CADA_LENTO } else { CADA }
}

/// Lo que la página le pide al sistema. Aparte, para poder probarla sin tocarlo.
pub trait Sistema: Send + Sync {
    /// La ruta de este programa.
    fn programa(&self) -> String;
    fn red(&self, ip: Option<IpAddr>) -> Option<Red>;
    fn cortafuegos(&self) -> Option<Cortafuegos>;
    /// Pide permiso de administrador para poner la regla; `false` si no se dio.
    fn permitir(&self) -> bool;
    /// Pide a otra copia que se cierre del todo.
    fn cerrar(&self, proceso: u32);
}

/// En Linux no se pregunta nada: la red y el puerto ya los sabe el motor.
#[cfg(not(windows))]
pub struct Real;

#[cfg(not(windows))]
impl Sistema for Real {
    fn programa(&self) -> String {
        String::new()
    }

    fn red(&self, _: Option<IpAddr>) -> Option<Red> {
        None
    }

    fn cortafuegos(&self) -> Option<Cortafuegos> {
        None
    }

    fn permitir(&self) -> bool {
        false
    }

    fn cerrar(&self, _: u32) {}
}

/// Lo último que contestó el sistema.
#[derive(Debug, Clone, Default)]
pub struct Visto {
    pub red: Lectura<Red>,
    pub cortafuegos: Lectura<Cortafuegos>,
    pub arreglando: bool,
}

type Avisar = Box<dyn Fn() + Send>;

/// Las preguntas al sistema, en su propio hilo: la ventana no las espera. Solo
/// pregunta cuando se le pide, así que sin la página a la vista no hace nada.
pub struct Revision {
    sistema: Arc<dyn Sistema>,
    /// La ruta de este programa.
    pub programa: String,
    visto: Arc<Mutex<Visto>>,
    pedir: Option<mpsc::Sender<(Option<IpAddr>, Avisar)>>,
    pedido: Option<Instant>,
    /// Desde cuándo está todo bien en la PC y sin celular.
    pub bien_desde: Option<Instant>,
    /// Cuándo se copió el informe.
    pub copiado: Option<Instant>,
}

impl Revision {
    pub fn con(sistema: Arc<dyn Sistema>) -> Revision {
        let programa = sistema.programa();
        Revision { sistema, programa, visto: Arc::default(), pedir: None, pedido: None, bien_desde: None, copiado: None }
    }

    pub fn visto(&self) -> Visto {
        cerrojo(&self.visto).clone()
    }

    pub fn cerrar(&self, proceso: u32) {
        self.sistema.cerrar(proceso);
    }

    /// Pregunta, si hace ya `CADA` de la última vez. `avisar` se llama al saber.
    pub fn mirar(&mut self, ip: Option<IpAddr>, avisar: impl Fn() + Send + 'static) {
        if self.pedido.is_some_and(|p| p.elapsed() < CADA) {
            return;
        }
        // Si la página no estuvo a la vista, la espera empieza de nuevo.
        if self.pedido.is_some_and(|p| p.elapsed() > 2 * CADA) {
            self.bien_desde = None;
        }
        self.pedido = Some(Instant::now());
        let pedir = self.pedir.get_or_insert_with(|| {
            let (pedir, llegan) = mpsc::channel::<(Option<IpAddr>, Avisar)>();
            let (sistema, visto) = (self.sistema.clone(), self.visto.clone());
            thread::spawn(move || preguntar(&*sistema, &visto, llegan));
            pedir
        });
        let _ = pedir.send((ip, Box::new(avisar)));
    }

    /// Pone la regla con permiso de administrador y comprueba que quedó.
    pub fn arreglar(&self, avisar: impl Fn() + Send + 'static) {
        if std::mem::replace(&mut cerrojo(&self.visto).arreglando, true) {
            return;
        }
        let (sistema, visto) = (self.sistema.clone(), self.visto.clone());
        thread::spawn(move || {
            let concedido = sistema.permitir();
            let limite = Instant::now() + PLAZO_REGLA;
            loop {
                let leido = sistema.cortafuegos();
                let puesta = leido.as_ref().is_some_and(|c| deja_pasar(c, &sistema.programa(), PRIVADO));
                cerrojo(&visto).cortafuegos = Some(leido);
                if !concedido || puesta || Instant::now() >= limite {
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
            cerrojo(&visto).arreglando = false;
            avisar();
        });
    }
}

fn preguntar(sistema: &dyn Sistema, visto: &Mutex<Visto>, llegan: mpsc::Receiver<(Option<IpAddr>, Avisar)>) {
    // Cuándo se leyeron las reglas y lo que costó.
    let mut reglas: Option<(Instant, Duration)> = None;
    while let Ok((ip, avisar)) = llegan.recv() {
        let red = sistema.red(ip);
        cerrojo(visto).red = Some(red);
        let toca = reglas.is_none_or(|(cuando, tardo)| toca_releer(cuando.elapsed(), tardo));
        // Mientras se arregla, las lee quien arregla.
        if toca && !cerrojo(visto).arreglando {
            let antes = Instant::now();
            let leido = sistema.cortafuegos();
            reglas = Some((Instant::now(), antes.elapsed()));
            cerrojo(visto).cortafuegos = Some(leido);
        }
        avisar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const YO: &str = r"C:\Program Files\RustWaves\rustwaves.exe";

    fn casa(categoria: Categoria) -> Red {
        Red { nombre: "Casa".into(), categoria }
    }

    fn regla(permite: bool) -> Regla {
        Regla { programa: YO.into(), activa: true, entrada: true, permite, protocolo: UDP, perfiles: PRIVADO }
    }

    fn con(reglas: Vec<Regla>) -> Cortafuegos {
        Cortafuegos { encendido: DOMINIO | PRIVADO | PUBLICO, cierra_todo: 0, reglas }
    }

    /// Las filas de Windows con todo lo demás bien.
    fn con_datos(red: Lectura<Red>, cortafuegos: Lectura<Cortafuegos>, cambiar: impl FnOnce(&mut Datos)) -> Vec<Fila> {
        let mut d = Datos {
            windows: true,
            sin_red: false,
            sin_escucha: false,
            ocupado: None,
            cable: true,
            red: &red,
            cortafuegos: &cortafuegos,
            arreglando: false,
            programa: YO,
        };
        cambiar(&mut d);
        filas(&d)
    }

    fn la(filas: &[Fila], punto: Punto) -> (Sello, Dice, Option<Boton>) {
        let f = filas.iter().find(|f| f.punto == punto).expect("fila");
        (f.sello, f.dice.clone(), f.boton)
    }

    fn todo_bien() -> (Lectura<Red>, Lectura<Cortafuegos>) {
        (Some(Some(casa(Categoria::Privada))), Some(Some(con(vec![regla(true)]))))
    }

    #[test]
    fn con_todo_bien_salen_las_cuatro_en_verde_y_sin_botones() {
        let (red, cf) = todo_bien();
        let filas = con_datos(red, cf, |_| {});
        assert_eq!(filas.len(), 4);
        assert!(filas.iter().all(|f| f.sello == Sello::Bien && f.boton.is_none()), "{filas:?}");
        assert_eq!(la(&filas, Punto::Red).1, Dice::RedPrivada("Casa".into()));
        assert_eq!(la(&filas, Punto::Cortafuegos).1, Dice::Deja);
    }

    #[test]
    fn la_red_bien_mal_y_sin_poder_leerse() {
        let (_, cf) = todo_bien();
        let publica = con_datos(Some(Some(casa(Categoria::Publica))), cf.clone(), |_| {});
        let esperado = (Sello::Mal, Dice::RedPublica("Casa".into()), Some(Boton::Cambiar));
        assert_eq!(la(&publica, Punto::Red), esperado);
        let sin = con_datos(Some(None), cf.clone(), |d| d.sin_red = true);
        assert_eq!(la(&sin, Punto::Red), (Sello::Mal, Dice::SinRed, None));
        let no_se = con_datos(Some(None), cf.clone(), |_| {});
        assert_eq!(la(&no_se, Punto::Red), (Sello::Nada, Dice::NoSePudo, None));
        let aun = con_datos(None, cf.clone(), |_| {});
        assert_eq!(la(&aun, Punto::Red), (Sello::Nada, Dice::Nada, None));
        // Sin saber la red no se sabe qué perfil mira el cortafuegos.
        assert_eq!(la(&no_se, Punto::Cortafuegos), (Sello::Nada, Dice::NoSePudo, None));
    }

    #[test]
    fn el_cortafuegos_bien_mal_y_sin_poder_leerse() {
        let red = Some(Some(casa(Categoria::Privada)));
        let nada = con_datos(red.clone(), Some(Some(con(Vec::new()))), |_| {});
        let mal = (Sello::Mal, Dice::Bloquea, Some(Boton::Arreglar));
        assert_eq!(la(&nada, Punto::Cortafuegos), mal);
        let no_se = con_datos(red.clone(), Some(None), |_| {});
        assert_eq!(la(&no_se, Punto::Cortafuegos), (Sello::Nada, Dice::NoSePudo, None));
        let espera = con_datos(red.clone(), Some(Some(con(Vec::new()))), |d| d.arreglando = true);
        assert_eq!(la(&espera, Punto::Cortafuegos), (Sello::Nada, Dice::Permiso, None));
        // Apagado en ese perfil, deja pasar aunque no haya regla.
        let apagado = Cortafuegos { encendido: PUBLICO, ..con(Vec::new()) };
        let apagado = con_datos(red.clone(), Some(Some(apagado)), |_| {});
        assert_eq!(la(&apagado, Punto::Cortafuegos), (Sello::Bien, Dice::Deja, None));
        // Si corta toda entrada, ninguna regla lo arregla.
        let cerrado = Cortafuegos { cierra_todo: PRIVADO, ..con(vec![regla(true)]) };
        let cerrado = con_datos(red, Some(Some(cerrado)), |_| {});
        assert_eq!(la(&cerrado, Punto::Cortafuegos), (Sello::Mal, Dice::Bloquea, None));
    }

    #[test]
    fn solo_vale_la_regla_de_este_programa_encendida_y_de_su_perfil() {
        let ok = regla(true);
        let casos = [
            ("otro programa", Regla { programa: r"C:\otro\rustwaves.exe".into(), ..ok.clone() }),
            ("apagada", Regla { activa: false, ..ok.clone() }),
            ("de salida", Regla { entrada: false, ..ok.clone() }),
            ("de otro perfil", Regla { perfiles: PUBLICO, ..ok.clone() }),
            ("de TCP", Regla { protocolo: 6, ..ok.clone() }),
            ("que bloquea", regla(false)),
        ];
        for (que, regla) in casos {
            assert!(!deja_pasar(&con(vec![regla]), YO, PRIVADO), "{que}");
        }
        assert!(deja_pasar(&con(vec![Regla { protocolo: CUALQUIERA, perfiles: i32::MAX, ..ok.clone() }]), YO, PRIVADO));
        // Windows guarda la ruta con las mayúsculas de quien la anotó.
        assert!(deja_pasar(&con(vec![Regla { programa: YO.to_uppercase(), ..ok.clone() }]), YO, PRIVADO));
        // La de bloquear gana a la que permite, pero solo si le toca.
        assert!(!deja_pasar(&con(vec![ok.clone(), regla(false)]), YO, PRIVADO));
        let de_otros = Regla { programa: r"C:\otro.exe".into(), ..regla(false) };
        assert!(deja_pasar(&con(vec![ok, de_otros]), YO, PRIVADO));
    }

    /// Con la red pública, una regla solo de redes privadas no basta, y
    /// «Arreglar» no cambiaría nada.
    #[test]
    fn con_la_red_publica_arreglar_no_se_ofrece_si_la_regla_ya_esta() {
        let publica = Some(Some(casa(Categoria::Publica)));
        let con_regla = con_datos(publica.clone(), Some(Some(con(vec![regla(true)]))), |_| {});
        assert_eq!(la(&con_regla, Punto::Cortafuegos), (Sello::Mal, Dice::Bloquea, None));
        let sin_regla = con_datos(publica, Some(Some(con(Vec::new()))), |_| {});
        assert_eq!(la(&sin_regla, Punto::Cortafuegos).2, Some(Boton::Arreglar));
    }

    #[test]
    fn en_la_red_de_una_empresa_no_se_ofrece_arreglar() {
        let filas = con_datos(Some(Some(casa(Categoria::Dominio))), Some(Some(con(Vec::new()))), |_| {});
        assert_eq!(la(&filas, Punto::Cortafuegos), (Sello::Mal, Dice::Bloquea, None));
    }

    #[test]
    fn rustwaves_dice_quien_ocupa_el_puerto() {
        let (red, cf) = todo_bien();
        let copia = con_datos(red.clone(), cf.clone(), |d| d.ocupado = Some(Ocupante::Copia(7)));
        assert_eq!(la(&copia, Punto::RustWaves), (Sello::Mal, Dice::OtraCopia, Some(Boton::Cerrar(7))));
        let otro = con_datos(red.clone(), cf.clone(), |d| d.ocupado = Some(Ocupante::Otro));
        assert_eq!(la(&otro, Punto::RustWaves), (Sello::Mal, Dice::OtroPrograma, None));
        let sorda = con_datos(red.clone(), cf.clone(), |d| d.sin_escucha = true);
        assert_eq!(la(&sorda, Punto::RustWaves), (Sello::Mal, Dice::SinEscucha, None));
        let sin_red = con_datos(red, cf, |d| d.sin_red = true);
        assert_eq!(la(&sin_red, Punto::RustWaves), (Sello::Nada, Dice::NoSePudo, None));
    }

    #[test]
    fn el_cable_que_falta_no_impide_conectar() {
        let (red, cf) = todo_bien();
        let sin = con_datos(red, cf, |d| d.cable = false);
        assert_eq!(la(&sin, Punto::Cable), (Sello::Ojo, Dice::CableFalta, Some(Boton::Instalar)));
    }

    #[test]
    fn en_linux_solo_salen_la_red_y_rustwaves() {
        let filas = con_datos(None, None, |d| d.windows = false);
        let puntos: Vec<Punto> = filas.iter().map(|f| f.punto).collect();
        assert_eq!(puntos, [Punto::Red, Punto::RustWaves]);
        assert_eq!(la(&filas, Punto::Red), (Sello::Bien, Dice::RedLista, None));
        assert_eq!(la(&filas, Punto::RustWaves), (Sello::Bien, Dice::ListoPuerto, None));
    }

    #[test]
    fn las_reglas_lentas_se_releen_de_tarde_en_tarde() {
        let (rapido, lento) = (Duration::from_millis(20), Duration::from_millis(150));
        assert!(toca_releer(CADA, rapido) && !toca_releer(CADA / 2, rapido));
        assert!(!toca_releer(CADA, lento) && toca_releer(CADA_LENTO, lento));
    }

    #[test]
    fn de_dos_adaptadores_cuenta_el_de_la_direccion_de_rustwaves() {
        let de_casa: IpAddr = "192.168.0.10".parse().unwrap();
        let virtual_: IpAddr = "172.20.0.1".parse().unwrap();
        let adaptadores = [("{WSL}".to_string(), vec![virtual_]), ("{ABC}".to_string(), vec![de_casa])];
        let redes = [
            ("{wsl}".to_string(), Red { nombre: "Red no identificada".into(), categoria: Categoria::Publica }),
            ("{abc}".to_string(), casa(Categoria::Privada)),
        ];
        assert_eq!(red_de(de_casa, &adaptadores, &redes), Some(casa(Categoria::Privada)));
        assert_eq!(red_de("10.0.0.1".parse().unwrap(), &adaptadores, &redes), None);
        assert_eq!(red_de(de_casa, &adaptadores, &redes[..1]), None);
    }
}
