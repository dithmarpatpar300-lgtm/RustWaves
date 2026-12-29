//! «Enviar» en la PC: el hilo del disco de cada envío, lo que la persona junta para
//! mandar y lo que enseña la ventana.
//!
//! La cuenta y las reglas son de [`Envios`]; aquí están los archivos. Ni la red ni
//! la ventana los tocan: cada envío tiene su hilo, que nace con él y acaba con él.
//! Los nombres y los textos son de la persona: no van a registros ni a `Debug`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use enlace::archivos::{Archivo, MAX_ARCHIVO, MAX_ARCHIVOS, MAX_LETRAS, MAX_TOTAL, Oferta, Respuesta, Resultado};
use enlace::direccion::{Dicho, de_url, leer_texto};
use enlace::envios::{self, Aceptado, Envios, Fase, Final, NoSale, Pieza};
use enlace::identidad::Huella;
use enlace::nombre::{MAX_NOMBRE_ARCHIVO, limpio};
use enlace::tipo::{self, Donde, Tipo, tipo};

use crate::plataforma::{self, Com, Copiado, adjunto, portapapeles, selector};
use crate::recibidos::{self, Recibido};
use crate::ventana::{Idioma, lo_que_paso};
use crate::{cerrojo, motor};

const AQUI: Donde = if cfg!(windows) { Donde::Windows } else { Donde::Linux };
/// Cada cuánto vuelve a preguntar el hilo del disco si nadie lo despierta.
const VUELTA: Duration = Duration::from_secs(1);
/// Lo que tiene la persona para contestar (lo mismo que en `enlace`).
const MINUTO: Duration = Duration::from_secs(60);
/// Lo que se manda sin enseñarlo antes, si no es un programa ni lo copiado.
const SIN_CONFIRMAR: usize = 3;
/// Un `.url` mayor no lo es.
const MAX_URL: u64 = 64 * 1024;

/// Lo que la persona pide de «Enviar».
pub enum Pide {
    /// Lo que soltó en la ventana.
    Archivos(Vec<PathBuf>),
    /// Abrir el selector delante de esa ventana.
    Elegir(Option<isize>),
    /// «Lo copiado» o Ctrl + V.
    LoCopiado,
    /// Mandar la lista que se está enseñando.
    Ofrecer,
    /// Quitar esa lista y por qué no salió.
    Descartar,
    /// «Otra vez» y «Enviar el resto»: lo que falte del que acabó, al mismo celular.
    /// Con otro conectado no sale ([`NoSale::SinConexion`]) y se conserva. Si algo ya
    /// no puede salir, primero se enseña la lista.
    Repetir,
    /// La respuesta a la pregunta número `n`: un bit por archivo; `None`, no.
    Contestar(u32, Option<u128>),
    Cancelar(u32),
    /// Cerró un enlace, un texto o cómo acabó un envío.
    Visto(u32),
    /// Escribir el texto número `n` en esa carpeta: en Linux, donde no se copia.
    GuardarTexto(u32),
    /// Abrir la carpeta donde se guarda lo que llega.
    VerDescargas,
}

/// Por qué algo se queda fuera de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorQue {
    Carpeta,
    AccesoDirecto,
    /// Un `.url` junto a otras cosas: solo, sale como enlace.
    EsEnlace,
    EsteTipo,
    /// Sin acceso, o de la nube y sin tamaño.
    NoSeLeyo,
    MuyGrande,
    /// Entre todos pasan del tope: no sale ninguno.
    PesanMucho,
    Demasiados,
    /// Una clave de más letras de las que caben: no se vuelve archivo.
    ClaveLarga,
    NadaCopiado,
    /// Otro programa tiene abierto el portapapeles.
    PortapapelesOcupado,
}

/// Algo que no sale. El nombre va vacío si no es de un archivo.
#[derive(Clone, PartialEq, Eq)]
pub struct Fuera {
    pub nombre: String,
    pub por: PorQue,
}

impl fmt::Debug for Fuera {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.por)
    }
}

/// Lo que se va a mandar, antes de que salga. Solo se enseña si hay que
/// confirmarlo o algo se queda fuera; si no, sale solo.
#[derive(Debug, Clone, Default)]
pub struct Lista {
    /// `None`: no hay nada que mandar, y `fuera` dice por qué.
    pub oferta: Option<Arc<Oferta>>,
    pub fuera: Arc<Vec<Fuera>>,
    /// Lo que se manda es una captura copiada: su PNG, para enseñarla.
    pub captura: Option<Captura>,
    /// El enlace es la página de un `.url`: el archivo no pasa.
    pub de_url: bool,
    /// El celular que estaba conectado al pedirlo: solo sale hacia él.
    pub para: Option<Huella>,
}

#[derive(Clone)]
pub struct Captura(pub Arc<Vec<u8>>);

impl fmt::Debug for Captura {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Captura")
    }
}

/// Un envío, en marcha o ya acabado y sin cerrar.
#[derive(Clone)]
pub struct EnMarcha {
    pub envio: envios::Vista,
    /// Lo que queda para contestar, con la pregunta en pantalla.
    pub para_contestar: Option<Duration>,
    /// Los que se guardaron con otro nombre, por su lugar en la lista.
    pub nombres: BTreeMap<usize, String>,
    /// De antes de «Enviar el resto»: los que ya habían llegado y, contándolos, los que
    /// ya no se vuelven a mandar.
    pub antes: (usize, usize),
    /// Cuántos mandaría [`Pide::Repetir`]; 0, no hay nada que repetir.
    pub por_repetir: usize,
}

impl fmt::Debug for EnMarcha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.envio)
    }
}

impl EnMarcha {
    /// Los que llegaron, contando los de antes, y de cuántos.
    pub fn llegaron(&self) -> (usize, usize) {
        let ya = self.envio.resultados.iter().filter(|r| **r == Some(Resultado::Guardado)).count();
        // Los que no se aceptaron también cuentan: tampoco llegaron.
        (self.antes.0 + ya, self.antes.1 + self.envio.resultados.len())
    }
}

/// Lo de «Enviar», listo para pintar.
#[derive(Debug, Clone, Default)]
pub struct Vista {
    /// Por qué no se puede enviar ahora; `None`, se puede.
    pub no_se_puede: Option<NoSale>,
    /// Se está mirando lo que la persona soltó o copió.
    pub preparando: bool,
    pub lista: Option<Lista>,
    /// La lista, o lo que se quiso repetir, no salió.
    pub no_salio: Option<NoSale>,
    pub envio: Option<EnMarcha>,
    /// El texto que está a la vista no se pudo guardar.
    pub texto_sin_guardar: bool,
}

impl Vista {
    /// Si cerrar ahora cortaría un envío.
    pub fn a_medias(&self) -> bool {
        let fase = self.envio.as_ref().map(|e| e.envio.fase);
        matches!(fase, Some(Fase::Esperando | Fase::Pasando(_) | Fase::Guardando(_)))
    }
}

/// De dónde salen los bytes de algo que se manda.
#[derive(Clone)]
enum De {
    Ruta(PathBuf),
    /// Una captura o un texto largo: nunca pasan por el disco.
    Memoria(Arc<Vec<u8>>),
}

#[derive(Clone)]
struct Cosa {
    archivo: Archivo,
    de: De,
}

impl Cosa {
    fn de_memoria(nombre: &str, bytes: Vec<u8>) -> Cosa {
        Cosa { archivo: Archivo { nombre: nombre.into(), tamano: bytes.len() as u64 }, de: De::Memoria(Arc::new(bytes)) }
    }

    fn abrir(&self) -> Option<Box<dyn Read + '_>> {
        match &self.de {
            De::Ruta(ruta) => Some(Box::new(File::open(ruta).ok()?)),
            De::Memoria(bytes) => Some(Box::new(&bytes[..])),
        }
    }
}

/// Lo que salió de mirar lo que la persona dio.
#[derive(Default)]
struct Armado {
    oferta: Option<Oferta>,
    /// Vacías si es un enlace o un texto.
    cosas: Vec<Cosa>,
    fuera: Vec<Fuera>,
    /// Como en [`Lista::de_url`].
    de_url: bool,
}

impl Armado {
    fn nada(por: PorQue) -> Armado {
        Armado { fuera: vec![Fuera { nombre: String::new(), por }], ..Armado::default() }
    }

    fn con(cosas: Vec<Cosa>, fuera: Vec<Fuera>) -> Armado {
        if cosas.len() > MAX_ARCHIVOS {
            return Armado::nada(PorQue::Demasiados);
        }
        if cosas.iter().map(|c| c.archivo.tamano).sum::<u64>() > MAX_TOTAL {
            return Armado::nada(PorQue::PesanMucho);
        }
        let oferta = (!cosas.is_empty()).then(|| de_cosas(&cosas));
        Armado { oferta, cosas, fuera, de_url: false }
    }

    fn nuevo(que: Copiado) -> Armado {
        match que {
            Copiado::Nada => Armado::nada(PorQue::NadaCopiado),
            Copiado::Ocupado => Armado::nada(PorQue::PortapapelesOcupado),
            Copiado::Texto { texto, privado } => Armado::de_texto(texto, privado),
            Copiado::Imagen(png) => Armado::con(vec![Cosa::de_memoria("Captura.png", png)], Vec::new()),
            Copiado::Archivos(rutas) => Armado::de_rutas(&rutas),
        }
    }

    fn de_texto(texto: String, privado: bool) -> Armado {
        if texto.trim().is_empty() {
            return Armado::nada(PorQue::NadaCopiado);
        }
        if !privado
            && let Dicho::Enlace(d) | Dicho::Raro(d) = leer_texto(&texto)
            && d.entera().chars().count() <= MAX_LETRAS
        {
            return Armado { oferta: Some(Oferta::Enlace(d.entera().into())), ..Armado::default() };
        }
        if texto.chars().count() <= MAX_LETRAS {
            return Armado { oferta: Some(Oferta::Texto { texto, privado }), ..Armado::default() };
        }
        // Una clave nunca se vuelve archivo: quedaría en el disco del otro.
        if privado {
            return Armado::nada(PorQue::ClaveLarga);
        }
        Armado::con(vec![Cosa::de_memoria("Texto.txt", texto.into_bytes())], Vec::new())
    }

    fn de_rutas(rutas: &[PathBuf]) -> Armado {
        if let [una] = rutas
            && let Some(direccion) = enlace_de(una)
        {
            return Armado { de_url: true, ..Armado::de_texto(direccion, false) };
        }
        let sin_medir = |ruta: &PathBuf| {
            let nombre = limpio(&ruta.file_name().unwrap_or_default().to_string_lossy(), MAX_NOMBRE_ARCHIVO);
            Cosa { archivo: Archivo { nombre, tamano: 0 }, de: De::Ruta(ruta.clone()) }
        };
        Armado::medir(rutas.iter().map(sin_medir).collect(), rutas.len() == 1)
    }

    /// Con lo que mide ahora cada una; las que ya no pueden salir van a `fuera`.
    fn medir(todas: Vec<Cosa>, solo: bool) -> Armado {
        let (mut cosas, mut fuera) = (Vec::new(), Vec::new());
        for mut cosa in todas {
            if let De::Ruta(ruta) = &cosa.de {
                match mirar(ruta, &cosa.archivo.nombre, solo) {
                    Ok(tamano) => cosa.archivo.tamano = tamano,
                    Err(por) => {
                        fuera.push(Fuera { nombre: cosa.archivo.nombre, por });
                        continue;
                    }
                }
            }
            cosas.push(cosa);
        }
        Armado::con(cosas, fuera)
    }

    /// Para enseñarlo antes de que salga.
    fn en_lista(self, sigue: Option<Sigue>) -> (Lista, Vec<Cosa>, Option<Sigue>) {
        // De la memoria solo salen una captura y un texto largo.
        let captura = match &self.cosas[..] {
            [Cosa { archivo, de: De::Memoria(png) }] if archivo.nombre.ends_with(".png") => Some(Captura(png.clone())),
            _ => None,
        };
        let (oferta, fuera, para) = (self.oferta.map(Arc::new), Arc::new(self.fuera), sigue.map(|s| s.par));
        (Lista { oferta, fuera, captura, de_url: self.de_url, para }, self.cosas, sigue)
    }

    /// Si la persona tiene que verlo antes de que salga.
    fn confirmar(&self) -> bool {
        // Lo que un celular no ejecuta también es un programa.
        let programa = |c: &Cosa| {
            matches!(tipo(&c.archivo.nombre, Donde::Android), Tipo::App | Tipo::Programa | Tipo::DeOtroSistema)
        };
        let pocas = (1..=SIN_CONFIRMAR).contains(&self.cosas.len());
        !self.fuera.is_empty() || !pocas || self.cosas.iter().any(programa)
    }
}

fn de_cosas(cosas: &[Cosa]) -> Oferta {
    Oferta::Archivos(cosas.iter().map(|c| c.archivo.clone()).collect())
}

/// Lo que mide, o por qué no sale. `solo`: no va con nada más.
fn mirar(ruta: &Path, nombre: &str, solo: bool) -> Result<u64, PorQue> {
    let datos = fs::metadata(ruta).map_err(|_| PorQue::NoSeLeyo)?;
    if datos.is_dir() {
        return Err(PorQue::Carpeta);
    }
    match tipo(nombre, AQUI) {
        Tipo::NoPasa(tipo::PorQue::AccesoDirecto) => Err(PorQue::AccesoDirecto),
        // Solo, y no era una página: su dirección tampoco sirve.
        Tipo::NoPasa(tipo::PorQue::EsEnlace) if !solo => Err(PorQue::EsEnlace),
        Tipo::NoPasa(_) => Err(PorQue::EsteTipo),
        _ if !datos.is_file() => Err(PorQue::NoSeLeyo),
        _ if datos.len() > MAX_ARCHIVO => Err(PorQue::MuyGrande),
        _ => Ok(datos.len()),
    }
}

/// La página que guarda un `.url`, si es una.
fn enlace_de(ruta: &Path) -> Option<String> {
    let nombre = limpio(&ruta.file_name()?.to_string_lossy(), MAX_NOMBRE_ARCHIVO);
    if tipo(&nombre, AQUI) != Tipo::NoPasa(tipo::PorQue::EsEnlace) || !fs::metadata(ruta).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(ruta).ok()?.take(MAX_URL + 1).read_to_end(&mut bytes).ok()?;
    de_url(&bytes).filter(|url| !matches!(leer_texto(url), Dicho::Texto(_)))
}

/// Si a ese le falta llegar y vale la pena volver a mandarlo.
fn falta(como: Option<Resultado>) -> bool {
    matches!(como, None | Some(Resultado::Fallo | Resultado::SinEspacio | Resultado::NoSeLeyo))
}

/// Cuántos se mandarían otra vez de uno que salió. Un enlace o un texto no llevan
/// archivos: o llegó, o falta él.
fn por_repetir(v: &envios::Vista) -> usize {
    match (&*v.oferta, v.fase) {
        (Oferta::Archivos(_), Fase::Fin(_)) => v.resultados.iter().filter(|r| falta(**r)).count(),
        (_, Fase::Fin(fin)) => usize::from(fin != Final::Listo),
        _ => 0,
    }
}

/// Lo que se está mandando, o lo último que se mandó: se conserva hasta cerrarlo o
/// empezar otro.
struct Salida {
    n: u32,
    cosas: Arc<Vec<Cosa>>,
    antes: (usize, usize),
}

/// Para qué celular es, y lo que ya le había llegado: solo sale hacia él.
#[derive(Clone, Copy)]
struct Sigue {
    par: Huella,
    /// Como en [`EnMarcha::antes`].
    antes: (usize, usize),
}

#[derive(Default)]
struct Datos {
    /// En qué fase está el envío y desde cuándo.
    fase: Option<(u32, Fase, Instant)>,
    /// El último que llegó y ya tiene su hilo.
    con_hilo: u32,
    /// Con qué nombre quedó cada uno, y de qué envío son.
    nombres: (u32, BTreeMap<usize, String>),
    /// La última vez que se pidió preparar algo: lo de antes ya no cuenta.
    tanda: u64,
    preparando: bool,
    lista: Option<(Lista, Vec<Cosa>, Option<Sigue>)>,
    no_salio: Option<NoSale>,
    salida: Option<Salida>,
    /// El texto que se está guardando, y el último que no se pudo.
    guardando: Option<u32>,
    sin_guardar: Option<u32>,
    hilos: usize,
}

/// Cuánto le falta a esa carpeta para que quepa eso.
type Falta = Box<dyn Fn(&Path, u64) -> u64 + Send + Sync>;

/// Lo que se le pregunta a la PC. Las pruebas ponen el suyo.
struct Sistema {
    /// Hay dónde enseñar lo que llega y contestarlo.
    se_ve: bool,
    carpeta: Box<dyn Fn() -> Option<PathBuf> + Send + Sync>,
    bloqueada: Box<dyn Fn() -> bool + Send + Sync>,
    falta: Falta,
    permitido: Box<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl Sistema {
    fn esta_pc() -> Sistema {
        Sistema {
            se_ve: true,
            carpeta: Box::new(recibidos::carpeta),
            bloqueada: Box::new(plataforma::bloqueada),
            falta: Box::new(recibidos::falta),
            permitido: Box::new(adjunto::permitido),
        }
    }
}

/// Se le dice que algo cambió y, si acaba de llegar algo, de quién.
type Oyente = Box<dyn Fn(Option<Huella>) + Send + Sync>;

/// Uno por programa. Nada de lo que se le llama espera al disco.
pub(crate) struct Traspaso {
    pub(crate) envios: Envios,
    datos: Mutex<Datos>,
    /// Acabó un hilo.
    libre: Condvar,
    oyente: OnceLock<Oyente>,
    sistema: Sistema,
}

/// Cuenta un hilo mientras viva, también si no llegó a empezar.
struct Hilo(Arc<Traspaso>);

impl Drop for Hilo {
    fn drop(&mut self) {
        cerrojo(&self.0.datos).hilos -= 1;
        self.0.libre.notify_all();
    }
}

impl Traspaso {
    pub(crate) fn nuevo() -> Arc<Traspaso> {
        Traspaso::con(Sistema::esta_pc())
    }

    /// Para un programa que no enseña lo de «Enviar»: ni lo anuncia ni lo recibe.
    pub(crate) fn sin_ventana() -> Arc<Traspaso> {
        Traspaso::con(Sistema { se_ve: false, ..Sistema::esta_pc() })
    }

    pub(crate) fn se_ve(&self) -> bool {
        self.sistema.se_ve
    }

    fn con(sistema: Sistema) -> Arc<Traspaso> {
        Arc::new_cyclic(|yo: &Weak<Traspaso>| {
            let yo = yo.clone();
            Traspaso {
                envios: Envios::nuevo(move || {
                    if let Some(yo) = yo.upgrade() {
                        yo.cambio();
                    }
                }),
                datos: Mutex::default(),
                libre: Condvar::new(),
                oyente: OnceLock::new(),
                sistema,
            }
        })
    }

    /// Quien quiere saber que algo cambió. No debe tardar: a veces es el hilo de
    /// la red. El avance no avisa.
    pub(crate) fn escuchar(&self, oyente: impl Fn(Option<Huella>) + Send + Sync + 'static) {
        let _ = self.oyente.set(Box::new(oyente));
    }

    fn avisar(&self, llego: Option<Huella>) {
        if let Some(oyente) = self.oyente.get() {
            oyente(llego);
        }
    }

    /// Lo llama la pieza a cada cambio, a veces desde la red.
    fn cambio(self: &Arc<Self>) {
        let mut toca_hilo = false;
        let mut d = cerrojo(&self.datos);
        // Con el cerrojo tomado: dos cambios a la vez no se anotan al revés.
        let v = self.envios.ver();
        if let Some(v) = &v {
            if d.fase.is_none_or(|(n, fase, _)| (n, fase) != (v.n, v.fase)) {
                d.fase = Some((v.n, v.fase, Instant::now()));
            }
            // Empezó otro: lo del anterior ya no se repite.
            if d.salida.as_ref().is_some_and(|s| s.n < v.n) {
                d.salida = None;
            }
            if !v.sale && v.fase == Fase::Mirando && d.con_hilo < v.n {
                (d.con_hilo, toca_hilo) = (v.n, true);
            }
        }
        drop(d);
        if let Some(v) = v.as_ref().filter(|_| toca_hilo) {
            let (n, oferta) = (v.n, v.oferta.clone());
            self.aparte(move |yo| yo.recibir(n, &oferta));
        }
        let llego = |v: &envios::Vista| {
            !v.sale && (v.fase == Fase::ALaVista || v.resultados.contains(&Some(Resultado::Guardado)))
        };
        self.avisar(v.filter(llego).map(|v| v.par));
    }

    /// Un hilo corriente, sin la prioridad del sonido. Si no se pudo crear, no se
    /// hace: la pregunta vence sola.
    fn aparte(self: &Arc<Self>, que: impl FnOnce(&Arc<Traspaso>) + Send + 'static) {
        cerrojo(&self.datos).hilos += 1;
        let hilo = Hilo(self.clone());
        let _ = thread::Builder::new().name("envio".into()).spawn(move || {
            let _com = Com::nuevo();
            que(&hilo.0);
        });
    }

    // ---- Lo que llega ----

    fn recibir(&self, n: u32, oferta: &Oferta) {
        let (no, prohibidos) = self.mirar(oferta);
        self.envios.presentar(n, no, prohibidos);
        self.disco(n, &[]);
    }

    /// Si se le puede preguntar a la persona, y lo que las reglas de esta PC no
    /// dejan guardar.
    fn mirar(&self, oferta: &Oferta) -> (Option<Respuesta>, u128) {
        let s = &self.sistema;
        // No se anunció, pero un celular puede ofrecerlo igual.
        if !s.se_ve {
            return (Some(Respuesta::NoALaVista), 0);
        }
        // Nadie la está mirando: no se hace esperar un minuto al celular.
        if (s.bloqueada)() {
            return (Some(Respuesta::NadieContesto), 0);
        }
        let Oferta::Archivos(archivos) = oferta else { return (None, 0) };
        let Some(carpeta) = (s.carpeta)() else { return (Some(Respuesta::NoValida), 0) };
        // Windows tarda en contestar y mira el final del nombre: una vez por final.
        // Al guardar se le pregunta otra vez por el nombre entero.
        let mut finales = HashMap::new();
        let (mut prohibidos, mut total) = (0u128, 0u64);
        for (i, a) in archivos.iter().enumerate() {
            let suyo = Path::new(&a.nombre).extension().map(|e| e.to_ascii_lowercase());
            if *finales.entry(suyo).or_insert_with(|| (s.permitido)(&carpeta.join(&a.nombre))) {
                total = total.saturating_add(a.tamano);
            } else {
                prohibidos |= 1 << i;
            }
        }
        let falta = (s.falta)(&carpeta, total);
        ((falta > 0).then_some(Respuesta::SinEspacio(falta)), prohibidos)
    }

    fn guardar(&self, a: Aceptado) {
        let como = match (self.sistema.carpeta)() {
            Some(carpeta) => self.escribir(&carpeta, &a),
            None => Resultado::Fallo,
        };
        // El parcial, si no se quedó, ya se borró.
        self.envios.guardado(a, como);
    }

    fn escribir(&self, carpeta: &Path, a: &Aceptado) -> Resultado {
        let mut recibido = match Recibido::nuevo(carpeta, a) {
            Ok(recibido) => recibido,
            Err(no) => return no,
        };
        if let Err(corte) = self.envios.escribir_en(a, &mut recibido) {
            // El disco sabe mejor que la cola qué le pasó.
            return recibido.roto().unwrap_or(corte);
        }
        let como = recibido.guardar();
        if como == Resultado::Guardado && recibido.nombre() != a.archivo().nombre {
            let mut d = cerrojo(&self.datos);
            if d.nombres.0 != a.numero() {
                d.nombres = (a.numero(), BTreeMap::new());
            }
            d.nombres.1.insert(a.indice(), recibido.nombre().into());
        }
        como
    }

    // ---- Lo que sale ----

    /// Mira en su hilo lo que dé `leer`. Si no hace falta confirmarlo, sale.
    fn preparar(self: &Arc<Self>, copiado: bool, leer: impl FnOnce() -> Copiado + Send + 'static) {
        self.preparar_para(self.envios.conectado(), copiado, leer);
    }

    /// Igual, para ese celular: el que estaba al pedirlo.
    fn preparar_para(
        self: &Arc<Self>,
        para: Option<Huella>,
        copiado: bool,
        leer: impl FnOnce() -> Copiado + Send + 'static,
    ) {
        let mut d = cerrojo(&self.datos);
        d.tanda += 1;
        (d.preparando, d.lista, d.no_salio) = (true, None, None);
        let tanda = d.tanda;
        drop(d);
        self.avisar(None);
        self.aparte(move |yo| {
            let armado = Armado::nuevo(leer());
            let sale = !copiado && !armado.confirmar();
            let mut d = cerrojo(&yo.datos);
            // Entretanto pidió otra cosa, o lo descartó.
            if d.tanda != tanda {
                return;
            }
            let sigue = para.map(|par| Sigue { par, antes: (0, 0) });
            (d.preparando, d.lista) = (false, Some(armado.en_lista(sigue)));
            drop(d);
            if sale { yo.ofrecer() } else { yo.avisar(None) }
        });
    }

    fn ofrecer(self: &Arc<Self>) {
        // Se toma: un segundo toque no manda lo mismo otra vez.
        let Some((lista, cosas, sigue)) = cerrojo(&self.datos).lista.take() else { return };
        let salio = lista.oferta.as_ref().is_some_and(|o| self.sacar(Oferta::clone(o), cosas.clone(), sigue));
        if !salio {
            cerrojo(&self.datos).lista.get_or_insert((lista, cosas, sigue));
        }
        self.avisar(None);
    }

    /// Vuelve a mirar en su hilo lo que falta: pudo cambiar desde que se eligió. Si
    /// algo ya no puede salir, se enseña antes, como al elegirlo.
    fn repetir(self: &Arc<Self>) {
        let Some(v) = self.envios.ver().filter(|v| v.sale && matches!(v.fase, Fase::Fin(_))) else { return };
        let mut d = cerrojo(&self.datos);
        // Un segundo toque no manda lo mismo otra vez.
        if d.preparando {
            return;
        }
        let faltan = por_repetir(&v);
        let Some(s) = d.salida.as_ref().filter(|s| s.n == v.n && faltan > 0) else { return };
        let ya = v.resultados.iter().filter(|r| **r == Some(Resultado::Guardado)).count();
        let cerrados = v.resultados.iter().filter(|r| !falta(**r)).count();
        let sigue = Sigue { par: v.par, antes: (s.antes.0 + ya, s.antes.1 + cerrados) };
        let resto: Vec<Cosa> = s.cosas.iter().zip(&v.resultados).filter(|(_, r)| falta(**r)).map(|(c, _)| c.clone()).collect();
        let de_archivos = matches!(*v.oferta, Oferta::Archivos(_));
        (d.preparando, d.no_salio) = (true, None);
        let tanda = d.tanda;
        drop(d);
        self.avisar(None);
        self.aparte(move |yo| {
            let armado = if de_archivos {
                Armado::medir(resto, false)
            } else {
                Armado { oferta: Some(Oferta::clone(&v.oferta)), ..Armado::default() }
            };
            let mut d = cerrojo(&yo.datos);
            // Entretanto pidió otra cosa, o lo descartó.
            if d.tanda != tanda {
                return;
            }
            if d.salida.as_ref().is_none_or(|s| s.n != v.n) {
                // Lo cerró, o ya empezó otro.
            } else if !armado.fuera.is_empty() {
                d.lista = Some(armado.en_lista(Some(sigue)));
            } else if let Some(oferta) = armado.oferta {
                drop(d);
                yo.sacar(oferta, armado.cosas, Some(sigue));
                d = cerrojo(&yo.datos);
            }
            // Si ya se está preparando otra cosa, eso sigue.
            if d.tanda == tanda {
                d.preparando = false;
            }
            drop(d);
            yo.avisar(None);
        });
    }

    /// `false` si no se pudo ofrecer; por qué queda anotado.
    fn sacar(self: &Arc<Self>, oferta: Oferta, cosas: Vec<Cosa>, sigue: Option<Sigue>) -> bool {
        let hecho = self.envios.ofrecer_a(sigue.map(|s| s.par), oferta);
        let mut d = cerrojo(&self.datos);
        d.no_salio = hecho.err();
        let Ok(n) = hecho else { return false };
        let cosas = Arc::new(cosas);
        d.salida = Some(Salida { n, cosas: cosas.clone(), antes: sigue.map_or((0, 0), |s| s.antes) });
        drop(d);
        if !cosas.is_empty() {
            self.aparte(move |yo| yo.disco(n, &cosas));
        }
        true
    }

    /// Lo que le toca al disco de un envío, hasta que acabe. Los archivos que salen
    /// son los de la lista de esta PC: por la red solo viene su número.
    fn disco(&self, n: u32, cosas: &[Cosa]) {
        loop {
            match self.envios.siguiente(n, VUELTA) {
                Pieza::Espera => {}
                Pieza::Escribir(a) => self.guardar(a),
                Pieza::Leer(i) => match cosas.get(i).and_then(Cosa::abrir) {
                    // Si no sale entero, la pieza ya lo dice.
                    Some(mut de) => _ = self.envios.leer_de(n, i, &mut *de),
                    None => self.envios.no_se_leyo(n, i),
                },
                Pieza::Fin => break,
            }
        }
    }

    // ---- La persona ----

    pub(crate) fn hacer(self: &Arc<Self>, que: Pide) {
        match que {
            Pide::Archivos(rutas) => self.preparar(false, move || Copiado::Archivos(rutas)),
            Pide::Elegir(duena) => {
                // Eligiendo puede pasar un buen rato, y entrar otro celular.
                let (yo, para) = (self.clone(), self.envios.conectado());
                selector::elegir(duena, move |rutas| {
                    // Vacío: cerró sin elegir.
                    if !rutas.is_empty() {
                        yo.preparar_para(para, false, move || Copiado::Archivos(rutas));
                    }
                });
            }
            Pide::LoCopiado => self.preparar(true, portapapeles::leer),
            Pide::Ofrecer => self.ofrecer(),
            Pide::Descartar => {
                let mut d = cerrojo(&self.datos);
                d.tanda += 1;
                (d.preparando, d.lista, d.no_salio) = (false, None, None);
                drop(d);
                self.avisar(None);
            }
            Pide::Repetir => self.repetir(),
            Pide::Contestar(n, aceptados) => self.envios.contestar(n, aceptados),
            Pide::Cancelar(n) => self.envios.cancelar(n),
            Pide::Visto(n) => {
                self.envios.visto(n);
                // Uno que sigue en marcha no se olvida.
                if self.envios.ver().is_none_or(|v| v.n != n) {
                    let mut d = cerrojo(&self.datos);
                    d.no_salio = None;
                    if d.salida.as_ref().is_some_and(|s| s.n == n) {
                        d.salida = None;
                    }
                }
                self.avisar(None);
            }
            Pide::GuardarTexto(n) => self.guardar_texto(n),
            Pide::VerDescargas => self.aparte(|yo| {
                if let Some(carpeta) = (yo.sistema.carpeta)() {
                    plataforma::mostrar(&carpeta);
                }
            }),
        }
    }

    /// Solo lo que se enseña como texto: ni un enlace ni una clave van al disco.
    fn guardar_texto(self: &Arc<Self>, n: u32) {
        let Some(v) = self.envios.ver().filter(|v| v.n == n && v.fase == Fase::ALaVista) else { return };
        let Oferta::Texto { texto, privado: false } = &*v.oferta else { return };
        let Dicho::Texto(texto) = leer_texto(texto) else { return };
        // Dos toques seguidos no lo escriben dos veces.
        if cerrojo(&self.datos).guardando.replace(n) == Some(n) {
            return;
        }
        self.aparte(move |yo| {
            let como = (yo.sistema.carpeta)().map(|c| recibidos::guardar_texto(&c, &texto));
            if como == Some(Resultado::Guardado) {
                return yo.hacer(Pide::Visto(n));
            }
            let mut d = cerrojo(&yo.datos);
            (d.guardando, d.sin_guardar) = (None, Some(n));
            drop(d);
            yo.avisar(None);
        });
    }

    pub(crate) fn ver(&self) -> Vista {
        let (v, no_se_puede) = (self.envios.ver(), self.envios.puede_enviar().err());
        let d = cerrojo(&self.datos);
        let texto_sin_guardar = d.sin_guardar.is_some() && d.sin_guardar == v.as_ref().map(|v| v.n);
        let envio = v.map(|v| {
            let desde = d.fase.filter(|(n, fase, _)| (*n, *fase) == (v.n, v.fase)).map(|(_, _, desde)| desde);
            let para_contestar = (v.fase == Fase::Preguntando)
                .then(|| MINUTO.saturating_sub(desde.map_or(Duration::ZERO, |desde| desde.elapsed())));
            let nombres = if d.nombres.0 == v.n { d.nombres.1.clone() } else { BTreeMap::new() };
            let salida = d.salida.as_ref().filter(|s| s.n == v.n);
            let por_repetir = salida.map_or(0, |_| por_repetir(&v));
            EnMarcha { para_contestar, nombres, antes: salida.map_or((0, 0), |s| s.antes), por_repetir, envio: v }
        });
        let lista = d.lista.as_ref().map(|(lista, ..)| lista.clone());
        Vista { no_se_puede, preparando: d.preparando, lista, no_salio: d.no_salio, envio, texto_sin_guardar }
    }

    // ---- El cierre ----

    /// Corta lo que haya en marcha. El otro equipo se entera si aún hay conexión.
    pub(crate) fn cortar(&self) {
        if let Some(v) = self.envios.ver() {
            self.envios.cancelar(v.n);
        }
    }

    /// Espera a que el disco acabe de borrar lo parcial, como mucho `plazo`.
    pub(crate) fn esperar(&self, plazo: Duration) {
        let _ = self.libre.wait_timeout_while(cerrojo(&self.datos), plazo, |d| d.hilos > 0);
    }
}

/// Borra lo que dejara a medias un cierre de golpe, sin que nadie lo espere.
pub(crate) fn barrer() {
    let _ = thread::Builder::new().name("barrer".into()).spawn(|| {
        if let Some(carpeta) = recibidos::carpeta() {
            recibidos::barrer(&carpeta);
        }
    });
}

// ---- El aviso junto al reloj ----

/// Lo que toca hacer con el aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toca {
    Nada,
    /// Título y texto, ya en su idioma y sin nombres de archivo.
    Avisar(String, &'static str),
    /// Igual, pero solo sirve ahora: la pregunta vence.
    AvisarYa(String, &'static str),
    /// Ya no viene al caso: contestó, o tiene la ventana delante.
    Retirar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Momento {
    Pregunta,
    ALaVista,
    Fin(Final),
}

/// Lo que ya se avisó, para decirlo una sola vez.
#[derive(Default)]
pub struct Avisado {
    dicho: Option<(u32, Momento)>,
    puesto: bool,
}

impl Avisado {
    /// `delante`: la persona puede ver la ventana, y entonces no hace falta. Un
    /// aviso no acepta nada: tocarlo solo abre la ventana.
    pub fn toca(&mut self, v: &motor::Vista, idioma: Idioma, delante: bool) -> Toca {
        let envio = v.envio.envio.as_ref();
        let ahora = envio.and_then(|e| {
            let momento = match e.envio.fase {
                Fase::Preguntando => Momento::Pregunta,
                Fase::ALaVista => Momento::ALaVista,
                Fase::Fin(fin) => Momento::Fin(fin),
                _ => return None,
            };
            Some((e.envio.n, momento))
        });
        if self.dicho == ahora && !(delante && self.puesto) {
            return Toca::Nada;
        }
        self.dicho = ahora;
        let texto = envio.zip(ahora).filter(|_| !delante).and_then(|(e, (_, m))| {
            aviso(e, m, v.nombre_de(&e.envio.par), idioma)
        });
        match texto {
            Some((titulo, que)) => {
                self.puesto = true;
                let pregunta = matches!(ahora, Some((_, Momento::Pregunta)));
                if pregunta { Toca::AvisarYa(titulo, que) } else { Toca::Avisar(titulo, que) }
            }
            None if std::mem::take(&mut self.puesto) => Toca::Retirar,
            None => Toca::Nada,
        }
    }
}

fn aviso(e: &EnMarcha, momento: Momento, de: &str, idioma: Idioma) -> Option<(String, &'static str)> {
    let en = |es: &'static str, en: &'static str| if idioma == Idioma::Es { es } else { en };
    let que = cosas(&e.envio.oferta, AQUI, idioma);
    let ver = en("Haz clic para verlo.", "Click to see it.");
    match momento {
        Momento::Pregunta => {
            let titulo = format!("{de} {} {que}", en("quiere enviarte", "wants to send you"));
            Some((titulo, en("Haz clic para responder. Tienes 1 minuto.", "Click to answer. You have 1 minute.")))
        }
        Momento::ALaVista => Some((format!("{de} {} {que}", en("te envió", "sent you")), ver)),
        // Lo mismo que dirá la ventana.
        Momento::Fin(fin) => Some((lo_que_paso(e, fin, de, idioma)?, ver)),
    }
}

/// Qué es para quien lo recibe, sin decir su nombre: «3 fotos», «un programa».
pub fn cosas(oferta: &Oferta, recibe: Donde, idioma: Idioma) -> String {
    let archivos = match oferta {
        Oferta::Archivos(archivos) => archivos,
        Oferta::Enlace(_) => return if idioma == Idioma::Es { "un enlace" } else { "a link" }.into(),
        Oferta::Texto { .. } => return if idioma == Idioma::Es { "un texto" } else { "a text" }.into(),
    };
    // Un celular no ejecuta los de otro sistema, pero se sabe que lo son.
    let suyo = |a: &Archivo| match tipo(&a.nombre, recibe) {
        Tipo::DeOtroSistema if recibe == Donde::Android => Tipo::Programa,
        otro => otro,
    };
    let tipos: Vec<Tipo> = archivos.iter().map(suyo).collect();
    let fotos = tipos.iter().all(|t| *t == Tipo::Foto);
    match (tipos.as_slice(), idioma) {
        ([Tipo::App], Idioma::Es) => "una app".into(),
        ([Tipo::App], Idioma::En) => "an app".into(),
        ([Tipo::Programa], Idioma::Es) => "un programa".into(),
        ([Tipo::Programa], Idioma::En) => "a program".into(),
        ([Tipo::Desconocido], Idioma::Es) => "un archivo poco común".into(),
        ([Tipo::Desconocido], Idioma::En) => "an unusual file".into(),
        ([Tipo::Foto], Idioma::Es) => "una foto".into(),
        ([Tipo::Foto], Idioma::En) => "a photo".into(),
        ([_], Idioma::Es) => "un archivo".into(),
        ([_], Idioma::En) => "a file".into(),
        (varios, Idioma::Es) => format!("{} {}", varios.len(), if fotos { "fotos" } else { "archivos" }),
        (varios, Idioma::En) => format!("{} {}", varios.len(), if fotos { "photos" } else { "files" }),
    }
}

#[cfg(test)]
mod pruebas;
