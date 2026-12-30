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
use enlace::estado::Equipo;
use enlace::identidad::Huella;
use enlace::nombre::{MAX_NOMBRE_ARCHIVO, limpio};
use enlace::tipo::{self, Donde, Tipo, tipo};

use crate::plataforma::{self, Com, Copiado, adjunto, portapapeles, selector};
use crate::recibidos::{self, Recibido};
use crate::ventana::{Idioma, como_vencio, lo_que_paso};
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
/// Lo que se espera a que el celular se conecte.
const ESPERA: Duration = Duration::from_secs(600);
/// Conectado, pero no pudo enseñar la pregunta: cada cuánto se le ofrece otra vez.
const REINTENTO: Duration = Duration::from_secs(10);
/// Lo que se le deja a lo que acaba de llegar antes de que salga lo que espera: lo que
/// dura «Copiar» en el pie.
const PARA_LEERLO: Duration = Duration::from_secs(20);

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
    /// Dejar copiado lo que se guardó del envío número `n`.
    Copiar(u32),
    /// «Otra vez» del que venció: otros 10 minutos. Si ya está conectado, sale al momento.
    OtraEspera,
    /// La ×, o ya se leyó que venció: se olvida.
    OlvidarEspera,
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

    /// Los que se guardaron, con el nombre que tienen en el disco.
    fn guardados(&self) -> impl Iterator<Item = &str> {
        let archivos = if let Oferta::Archivos(archivos) = &*self.envio.oferta { &archivos[..] } else { &[] };
        let cada = archivos.iter().zip(&self.envio.resultados).enumerate();
        cada.filter(|(_, (_, r))| **r == Some(Resultado::Guardado))
            .map(|(i, (a, _))| self.nombres.get(&i).unwrap_or(&a.nombre).as_str())
    }

    /// Si lleva «Copiar»: con algo guardado que no se copia, no lo lleva nada.
    pub fn se_copia(&self) -> bool {
        let mut guardados = self.guardados().map(|nombre| tipo(nombre, AQUI).se_copia()).peekable();
        plataforma::COPIA && !self.envio.sale && guardados.peek().is_some() && guardados.all(|si| si)
    }
}

/// Lo que espera a un celular, para pintarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnEspera {
    pub par: Huella,
    /// Pasaron los 10 minutos.
    pub vencido: bool,
    /// En ese rato sí se conectó: si venció, no fue por eso.
    pub conectado: bool,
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
    /// Si se pudo copiar lo que llegó en `envio`; `None`, no se ha pedido.
    pub copiado: Option<bool>,
    /// Lo que se soltó sin conexión.
    pub espera: Option<EnEspera>,
}

impl Vista {
    /// Si cerrar ahora olvidaría un envío que espera a su celular.
    pub fn esperando(&self) -> bool {
        self.espera.is_some_and(|e| !e.vencido)
    }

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

/// Lo mismo, medido ahora: pudo cambiar o ya no estar. Un enlace o un texto salen como
/// estaban.
fn medir_otra_vez(oferta: &Oferta, cosas: Vec<Cosa>) -> Armado {
    if matches!(oferta, Oferta::Archivos(_)) {
        Armado::medir(cosas, false)
    } else {
        Armado { oferta: Some(oferta.clone()), ..Armado::default() }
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
    /// Si su celular no está, se queda esperándolo: lo arrastrado y lo elegido.
    espera: bool,
}

/// Lo que se soltó sin conexión. Vive solo aquí: ni las rutas ni los nombres van al
/// disco.
struct Espera {
    /// La suya: un hilo que tardó midiendo no saca la que vino después.
    tanda: u64,
    /// Solo sale hacia él.
    par: Huella,
    /// La que la persona vio.
    oferta: Oferta,
    /// Rutas, nunca copias; vacías si es un enlace.
    cosas: Vec<Cosa>,
    /// Según el reloj que también cuenta con la PC dormida.
    hasta: Duration,
    /// Antes no se reintenta con el reloj.
    no_antes: Duration,
    /// Como en [`EnEspera`]: ya se le ofreció, o estaba dentro al vencer.
    conectado: bool,
    como: Como,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Como {
    Espera,
    /// Se está midiendo otra vez, o ya se le ofreció.
    Ofrece,
    Vencio,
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
    /// Para quién es lo último que se pidió preparar.
    para: Option<Huella>,
    lista: Option<(Lista, Vec<Cosa>, Option<Sigue>)>,
    no_salio: Option<NoSale>,
    salida: Option<Salida>,
    /// El texto que se está guardando, y el último que no se pudo.
    guardando: Option<u32>,
    sin_guardar: Option<u32>,
    /// El último que se pidió copiar, y si se pudo.
    copiado: Option<(u32, bool)>,
    /// Lo que espera a su celular, uno solo; y cuántos hubo.
    espera: Option<Espera>,
    esperas: u64,
    hilos: usize,
}

impl Datos {
    /// Con algo esperando no sale nada más. Lo que venció ya no espera.
    fn esperando(&self) -> bool {
        self.espera.as_ref().is_some_and(|e| e.como != Como::Vencio)
    }

    /// Quita la lista, por qué no salió y lo que se esté preparando.
    fn descartar(&mut self) {
        self.tanda += 1;
        (self.preparando, self.lista, self.no_salio) = (false, None, None);
    }

    /// Si ese envío acaba de llegar y nadie lo cerró: la persona aún puede leerlo, y
    /// copiarlo.
    fn recien_llegado(&self, v: &envios::Vista) -> bool {
        let desde = self.fase.filter(|(n, fase, _)| (*n, *fase) == (v.n, v.fase)).map(|(_, _, desde)| desde);
        // Sin anotar todavía: acabó en este momento.
        !v.sale && matches!(v.fase, Fase::Fin(_)) && desde.is_none_or(|desde| desde.elapsed() < PARA_LEERLO)
    }

    /// Cómo va lo que ya se le ofreció a su celular. `true`: no pudo enseñar la pregunta
    /// o se cortó antes de aceptar, y vuelve a esperar con los mismos 10 minutos. Con
    /// cualquier otra cosa es ya un envío como los demás.
    fn vuelve_a_esperar(&mut self, v: &envios::Vista) -> bool {
        let suyo = |e: &&mut Espera| e.como == Como::Ofrece && v.sale && v.par == e.par;
        let Some(e) = self.espera.as_mut().filter(suyo) else { return false };
        let tras = match v.fase {
            Fase::Esperando => return false,
            Fase::Fin(Final::Contesto(Respuesta::NoALaVista | Respuesta::Ocupado)) => REINTENTO,
            Fase::Fin(Final::Corte(_)) if v.aceptados == 0 => Duration::ZERO,
            _ => {
                self.espera = None;
                return false;
            }
        };
        (e.como, e.no_antes, e.conectado) = (Como::Espera, plataforma::relojes().0 + tras, true);
        true
    }
}

/// Cuánto le falta a esa carpeta para que quepa eso.
type Falta = Box<dyn Fn(&Path, u64) -> u64 + Send + Sync>;

/// Deja copiados esos archivos; `false`, no se pudo.
type Copia = Box<dyn Fn(&[PathBuf]) -> bool + Send + Sync>;

/// Lo que se le pregunta a la PC. Las pruebas ponen el suyo.
struct Sistema {
    /// Hay dónde enseñar lo que llega y contestarlo.
    se_ve: bool,
    carpeta: Box<dyn Fn() -> Option<PathBuf> + Send + Sync>,
    bloqueada: Box<dyn Fn() -> bool + Send + Sync>,
    falta: Falta,
    permitido: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    copiar: Copia,
}

impl Sistema {
    fn esta_pc() -> Sistema {
        Sistema {
            se_ve: true,
            carpeta: Box::new(recibidos::carpeta),
            bloqueada: Box::new(plataforma::bloqueada),
            falta: Box::new(recibidos::falta),
            permitido: Box::new(adjunto::permitido),
            copiar: Box::new(portapapeles::copiar_archivos),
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
        let (mut toca_hilo, mut vuelve) = (false, false);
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
            vuelve = d.vuelve_a_esperar(v);
        }
        drop(d);
        // Antes de avisar: que nadie cuente como acabado lo que sigue esperando.
        if let Some(v) = v.as_ref().filter(|_| vuelve) {
            self.envios.visto(v.n);
        }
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
        (d.preparando, d.para, d.lista, d.no_salio) = (true, para, None, None);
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
            let sigue = para.map(|par| Sigue { par, antes: (0, 0), espera: !copiado });
            (d.preparando, d.lista) = (false, Some(armado.en_lista(sigue)));
            drop(d);
            if sale { yo.ofrecer() } else { yo.avisar(None) }
        });
    }

    fn ofrecer(self: &Arc<Self>) {
        let mut d = cerrojo(&self.datos);
        // Uno a la vez: la lista se conserva y no reemplaza a lo que espera.
        if d.lista.is_some() && d.esperando() {
            d.no_salio = Some(NoSale::Ocupado);
            drop(d);
            return self.avisar(None);
        }
        // Se toma: un segundo toque no manda lo mismo otra vez.
        let Some((lista, cosas, sigue)) = d.lista.take() else { return };
        drop(d);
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
        if d.esperando() {
            d.no_salio = Some(NoSale::Ocupado);
            drop(d);
            return self.avisar(None);
        }
        let faltan = por_repetir(&v);
        let Some(s) = d.salida.as_ref().filter(|s| s.n == v.n && faltan > 0) else { return };
        let ya = v.resultados.iter().filter(|r| **r == Some(Resultado::Guardado)).count();
        let cerrados = v.resultados.iter().filter(|r| !falta(**r)).count();
        let sigue = Sigue { par: v.par, antes: (s.antes.0 + ya, s.antes.1 + cerrados), espera: false };
        let resto: Vec<Cosa> = s.cosas.iter().zip(&v.resultados).filter(|(_, r)| falta(**r)).map(|(c, _)| c.clone()).collect();
        (d.preparando, d.para, d.no_salio) = (true, Some(v.par), None);
        let tanda = d.tanda;
        drop(d);
        self.avisar(None);
        self.aparte(move |yo| {
            let armado = medir_otra_vez(&v.oferta, resto);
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

    /// `false` si no se pudo ofrecer ni se queda esperando; por qué queda anotado.
    fn sacar(self: &Arc<Self>, oferta: Oferta, cosas: Vec<Cosa>, sigue: Option<Sigue>) -> bool {
        match (self.envios.ofrecer_a(sigue.map(|s| s.par), oferta.clone()), sigue) {
            (Ok(n), _) => self.salio(n, cosas, sigue.map_or((0, 0), |s| s.antes)),
            (Err(NoSale::SinConexion), Some(Sigue { par, espera: true, .. })) => self.que_espere(par, oferta, cosas),
            // Recién conectado aún no dijo qué es: al decirlo, sale o se sabe que no puede.
            (Err(NoSale::NoSabe), Some(Sigue { par, espera: true, .. })) if !self.envios.dijo_que_no() => {
                self.que_espere(par, oferta, cosas);
            }
            (Err(por), _) => {
                cerrojo(&self.datos).no_salio = Some(por);
                return false;
            }
        }
        true
    }

    /// Ya se ofreció con ese número: le toca al disco.
    fn salio(self: &Arc<Self>, n: u32, cosas: Vec<Cosa>, antes: (usize, usize)) {
        let cosas = Arc::new(cosas);
        let mut d = cerrojo(&self.datos);
        d.no_salio = None;
        // Lo que venció ya no se dice: volvería a salir cuando este acabara.
        d.espera.take_if(|e| e.como == Como::Vencio);
        d.salida = Some(Salida { n, cosas: cosas.clone(), antes });
        drop(d);
        if !cosas.is_empty() {
            self.aparte(move |yo| yo.disco(n, &cosas));
        }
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

    // ---- Lo que espera ----

    /// El celular dijo qué es (`None`, una app de antes): si lo esperaban, sale ya. Lo
    /// llama la red.
    pub(crate) fn equipo(self: &Arc<Self>, equipo: Option<Equipo>) {
        self.envios.equipo(equipo);
        let mut d = cerrojo(&self.datos);
        // Lo primero: una PC que despierta tarde no envía.
        let cambia = self.vencer(&mut d, plataforma::relojes().0) || self.no_sabe(&mut d);
        let toca = self.le_toca(&mut d);
        drop(d);
        self.intentar(toca);
        if cambia {
            self.avisar(None);
        }
    }

    /// Con el reloj de cada segundo: si venció, o si toca ofrecerlo otra vez. `ahora`,
    /// según el que también cuenta con la PC dormida.
    pub(crate) fn mirar_espera(self: &Arc<Self>, ahora: Duration) {
        let mut d = cerrojo(&self.datos);
        // Pudo decirlo justo antes de que algo se quedara esperándolo.
        let cambia = self.vencer(&mut d, ahora) || self.no_sabe(&mut d);
        let puede = d.espera.as_ref().is_some_and(|e| ahora >= e.no_antes);
        let toca = if puede { self.le_toca(&mut d) } else { None };
        drop(d);
        self.intentar(toca);
        if cambia {
            self.avisar(None);
        }
    }

    /// Se olvidó ese celular: lo que lo esperaba y lo que se preparaba para él, también.
    pub(crate) fn olvidar(&self, huella: &Huella) {
        let mut d = cerrojo(&self.datos);
        d.espera.take_if(|e| e.par == *huella);
        if d.para == Some(*huella) {
            d.descartar();
        }
    }

    /// Lo que se soltó sin conexión se queda hasta que entre su celular.
    fn que_espere(&self, par: Huella, oferta: Oferta, cosas: Vec<Cosa>) {
        // Lo que acabó antes deja su sitio en el pie.
        let acabado = self.envios.ver().filter(|v| matches!(v.fase, Fase::Fin(_))).map(|v| v.n);
        if let Some(n) = acabado {
            self.envios.visto(n);
        }
        let mut d = cerrojo(&self.datos);
        d.salida.take_if(|s| Some(s.n) == acabado);
        d.esperas += 1;
        let (tanda, hasta) = (d.esperas, plataforma::relojes().0 + ESPERA);
        let (no_antes, conectado, como) = (Duration::ZERO, false, Como::Espera);
        d.espera = Some(Espera { tanda, par, oferta, cosas, hasta, no_antes, conectado, como });
        d.no_salio = None;
    }

    /// Si el celular al que espera algo está dentro y no sabe recibirlo: ya no lo espera.
    fn no_sabe(&self, d: &mut Datos) -> bool {
        let suya = d.esperando() && d.espera.as_ref().map(|e| e.par) == self.envios.conectado();
        if !suya || !self.envios.dijo_que_no() {
            return false;
        }
        (d.espera, d.no_salio) = (None, Some(NoSale::NoSabe));
        true
    }

    /// Si pasaron los 10 minutos. Con la pregunta ya en el celular no la cortan.
    fn vencer(&self, d: &mut Datos, ahora: Duration) -> bool {
        let Some(e) = d.espera.as_mut().filter(|e| e.como != Como::Vencio && ahora >= e.hasta) else { return false };
        let suyo = |v: &envios::Vista| v.sale && v.par == e.par && !matches!(v.fase, Fase::Fin(_));
        if e.como == Como::Ofrece && self.envios.ver().is_some_and(|v| suyo(&v)) {
            return false;
        }
        e.conectado |= self.envios.conectado() == Some(e.par);
        e.como = Como::Vencio;
        true
    }

    /// Si lo que espera ya puede salir, su tanda, y queda anotado que se le ofrece: la
    /// respuesta de la red puede llegar antes de que se acabe de ofrecer.
    fn le_toca(&self, d: &mut Datos) -> Option<u64> {
        // Ocuparía su sitio en el pie, con su «Copiar».
        if self.envios.ver().is_some_and(|v| d.recien_llegado(&v)) {
            return None;
        }
        let e = d.espera.as_mut().filter(|e| e.como == Como::Espera)?;
        if self.envios.conectado() != Some(e.par) || self.envios.puede_enviar().is_err() {
            return None;
        }
        e.como = Como::Ofrece;
        Some(e.tanda)
    }

    /// Lo mide otra vez, en su hilo, y lo ofrece.
    fn intentar(self: &Arc<Self>, tanda: Option<u64>) {
        let Some(tanda) = tanda else { return };
        self.aparte(move |yo| {
            let d = cerrojo(&yo.datos);
            let Some(e) = d.espera.as_ref().filter(|e| e.tanda == tanda) else { return };
            let (oferta, cosas) = (e.oferta.clone(), e.cosas.clone());
            drop(d);
            yo.sacar_lo_que_espera(tanda, medir_otra_vez(&oferta, cosas));
        });
    }

    /// Medir pudo tardar: se mira una vez si sigue en pie, justo antes de ofrecerlo. Lo
    /// que se quite después ya es un envío, con su × en el pie.
    fn sacar_lo_que_espera(self: &Arc<Self>, tanda: u64, armado: Armado) {
        let mut d = cerrojo(&self.datos);
        let vencio = self.vencer(&mut d, plataforma::relojes().0);
        let Some(par) = d.espera.as_ref().filter(|e| e.tanda == tanda && e.como == Como::Ofrece).map(|e| e.par) else {
            drop(d);
            if vencio {
                self.avisar(None);
            }
            return;
        };
        let Some(oferta) = armado.oferta.clone() else {
            // No queda ninguno que leer.
            d.espera = None;
            d.lista.get_or_insert(armado.en_lista(None));
            drop(d);
            return self.avisar(None);
        };
        drop(d);
        match self.envios.ofrecer_a(Some(par), oferta) {
            // Los que ya no están se cuentan como que no llegaron.
            Ok(n) => self.salio(n, armado.cosas, (0, armado.fuera.len())),
            Err(por) => {
                let mut d = cerrojo(&self.datos);
                let suya = d.espera.as_mut().filter(|e| e.tanda == tanda && e.como == Como::Ofrece);
                match (suya, por) {
                    (Some(_), NoSale::NoValida) => (d.espera, d.no_salio) = (None, Some(por)),
                    // Se fue mientras se medía, o empezó a llegar algo.
                    (Some(e), _) => e.como = Como::Espera,
                    (None, _) => {}
                }
            }
        }
        self.avisar(None);
    }

    // ---- La persona ----

    /// Igual que [`Traspaso::hacer_para`], para lo que no va a ningún celular.
    pub(crate) fn hacer(self: &Arc<Self>, que: Pide) {
        self.hacer_para(None, que);
    }

    /// `ultimo`: para quién es si no hay ninguno conectado.
    pub(crate) fn hacer_para(self: &Arc<Self>, ultimo: Option<Huella>, que: Pide) {
        match que {
            Pide::Archivos(rutas) => {
                self.preparar_para(self.envios.conectado().or(ultimo), false, move || Copiado::Archivos(rutas));
            }
            Pide::Elegir(duena) => {
                // Eligiendo puede pasar un buen rato, y entrar otro celular.
                let (yo, para) = (self.clone(), self.envios.conectado().or(ultimo));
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
                cerrojo(&self.datos).descartar();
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
            Pide::Copiar(n) => self.copiar(n),
            Pide::OtraEspera => {
                let ahora = plataforma::relojes().0;
                let mut d = cerrojo(&self.datos);
                d.esperas += 1;
                let tanda = d.esperas;
                if let Some(e) = d.espera.as_mut().filter(|e| e.como == Como::Vencio) {
                    (e.tanda, e.hasta, e.no_antes) = (tanda, ahora + ESPERA, Duration::ZERO);
                    (e.conectado, e.como) = (false, Como::Espera);
                }
                drop(d);
                self.mirar_espera(ahora);
                self.avisar(None);
            }
            Pide::OlvidarEspera => {
                cerrojo(&self.datos).espera = None;
                self.avisar(None);
            }
        }
    }

    /// Deja copiados los que se guardaron en ese envío y siguen en la carpeta.
    fn copiar(self: &Arc<Self>, n: u32) {
        let suyo = |e: &EnMarcha| e.envio.n == n && matches!(e.envio.fase, Fase::Fin(_)) && e.se_copia();
        let Some(e) = self.ver().envio.filter(suyo) else { return };
        self.aparte(move |yo| {
            let carpeta = (yo.sistema.carpeta)();
            let rutas = carpeta.iter().flat_map(|c| e.guardados().map(|nombre| c.join(nombre)));
            let rutas: Vec<PathBuf> = rutas.filter(|r| r.is_file()).collect();
            let bien = !rutas.is_empty() && (yo.sistema.copiar)(&rutas);
            cerrojo(&yo.datos).copiado = Some((n, bien));
            yo.avisar(None);
        });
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
        let no_se_puede = if d.esperando() { Some(NoSale::Ocupado) } else { no_se_puede };
        let texto_sin_guardar = d.sin_guardar.is_some() && d.sin_guardar == v.as_ref().map(|v| v.n);
        let copiado = d.copiado.filter(|(n, _)| v.as_ref().is_some_and(|v| v.n == *n)).map(|(_, bien)| bien);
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
        let pinta = |e: &Espera| EnEspera { par: e.par, vencido: e.como == Como::Vencio, conectado: e.conectado };
        let espera = d.espera.as_ref().map(pinta);
        let (preparando, no_salio) = (d.preparando, d.no_salio);
        Vista { no_se_puede, preparando, lista, no_salio, envio, texto_sin_guardar, copiado, espera }
    }

    // ---- El cierre ----

    /// Corta lo que haya en marcha y olvida lo que espera. El otro equipo se entera si
    /// aún hay conexión.
    pub(crate) fn cortar(&self) {
        cerrojo(&self.datos).espera = None;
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
    /// Lo que esperaba; su número es 0, que no es de ningún envío.
    Vencio,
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
        let vencido = v.envio.espera.filter(|e| envio.is_none() && e.vencido);
        let ahora = ahora.or(vencido.map(|_| (0, Momento::Vencio)));
        if self.dicho == ahora && !(delante && self.puesto) {
            return Toca::Nada;
        }
        self.dicho = ahora;
        let texto = ahora.filter(|_| !delante).and_then(|(_, m)| match envio {
            Some(e) => aviso(e, m, v.nombre_de(&e.envio.par), idioma),
            None => vencido.map(|e| (como_vencio(e, idioma).into(), para_verlo(idioma))),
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

fn para_verlo(idioma: Idioma) -> &'static str {
    if idioma == Idioma::Es { "Haz clic para verlo." } else { "Click to see it." }
}

fn aviso(e: &EnMarcha, momento: Momento, de: &str, idioma: Idioma) -> Option<(String, &'static str)> {
    let en = |es: &'static str, en: &'static str| if idioma == Idioma::Es { es } else { en };
    let que = cosas(&e.envio.oferta, AQUI, idioma);
    let ver = para_verlo(idioma);
    match momento {
        // No es de ningún envío.
        Momento::Vencio => None,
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
