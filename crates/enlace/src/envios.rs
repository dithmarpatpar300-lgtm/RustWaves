//! El envío en marcha, igual en los dos equipos: lo que ve la persona, lo que hace el
//! disco y lo que viaja.
//!
//! Aquí se lleva la cuenta y se decide; lo que va por la red está en
//! `sesion::entrega`. Hay un envío a la vez en total, y la pieza es una por
//! programa: sobrevive a las conexiones, que se le van sumando con `llevar`.
//!
//! El disco lo toca un hilo aparte, uno por envío, que pide su trabajo con
//! [`Envios::siguiente`]. La red nunca espera al disco ni al revés: entre los dos
//! hay una cola corta, y si se cierra sin que acabe el archivo, está cortado.

use std::collections::{HashMap, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::{mpsc, oneshot, watch};

use crate::archivos::{Archivo, Oferta, Respuesta, Resultado};
use crate::estado::{CAP_ENVIAR, Equipo};
use crate::identidad::Huella;
use crate::nombre::{MAX_NOMBRE_ARCHIVO, limpio};
use crate::sesion::{Corte, Sesion};
use crate::tipo::{Donde, tipo};

/// Bytes de un trozo, como mucho.
pub(crate) const TROZO: usize = 16 * 1024;
/// Rechazos seguidos que dan lugar a la pausa.
const RECHAZOS: u32 = 3;
/// La velocidad es la de los últimos 3 s, anotada cada medio segundo.
const ENTRE_MUESTRAS: Duration = Duration::from_millis(500);
const MUESTRAS: usize = 6;
/// Antes de este rato, la velocidad y lo que falta serían un invento.
const PARA_MEDIR: Duration = Duration::from_secs(1);

const AQUI: Donde = if cfg!(target_os = "android") {
    Donde::Android
} else if cfg!(windows) {
    Donde::Windows
} else {
    Donde::Linux
};

pub(crate) struct Plazos {
    /// Para que llegue entera una oferta.
    pub(crate) oferta: Duration,
    /// Para que el disco diga si se puede preguntar.
    mirar: Duration,
    /// Para que conteste la persona. Lo cuenta quien recibe.
    contestar: Duration,
    /// Lo que espera quien envía: los tres de arriba y un margen para la red.
    respuesta: Duration,
    /// Sin avanzar nada. Un archivo de la nube puede tardar en dar su primer byte.
    avance: Duration,
    /// Tras [`RECHAZOS`] seguidos.
    pausa: Duration,
    /// Entre una oferta y la siguiente.
    pub(crate) entre_ofertas: Duration,
}

impl Plazos {
    const DE_SIEMPRE: Plazos = Plazos {
        oferta: Duration::from_secs(5),
        mirar: Duration::from_secs(5),
        contestar: Duration::from_secs(60),
        respuesta: Duration::from_secs(75),
        avance: Duration::from_secs(120),
        pausa: Duration::from_secs(600),
        entre_ofertas: Duration::from_millis(500),
    };
}

/// Por qué no se puede enviar ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSale {
    SinConexion,
    /// El otro equipo tiene una versión de antes.
    NoSabe,
    /// Hay otro envío, o un enlace o un texto a la vista.
    Ocupado,
    /// Pasa de los topes o lleva un tipo que no se envía.
    NoValida,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Quien recibe: el disco mira si se puede preguntar.
    Mirando,
    /// Quien recibe: a la espera de la persona.
    Preguntando,
    /// Quien envía: a la espera de la respuesta.
    Esperando,
    Pasando(usize),
    /// Ya pasó entero y quien recibe lo está guardando.
    Guardando(usize),
    /// Un enlace o un texto recibido, hasta que la persona lo cierre.
    ALaVista,
    Fin(Final),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Final {
    /// Llegó hasta el final. Cómo acabó cada archivo está en los resultados.
    Listo,
    Contesto(Respuesta),
    Cancelado { por_mi: bool },
    SinAvance,
    Corte(Option<Corte>),
    /// El otro equipo no siguió las reglas.
    Fallo,
}

/// Lo que se enseña de un envío.
#[derive(Debug, Clone)]
pub struct Vista {
    pub n: u32,
    pub par: Huella,
    /// Sale de este equipo.
    pub sale: bool,
    pub oferta: Arc<Oferta>,
    /// Un bit por archivo que no se puede aceptar.
    pub prohibidos: u128,
    pub aceptados: u128,
    pub fase: Fase,
    /// Si se corta, el que iba a medias queda sin decir o en `Fallo`: solo llegó
    /// lo que pone `Guardado`.
    pub resultados: Vec<Option<Resultado>>,
    /// Bytes que ya pasaron, de `total`: los de los aceptados.
    pub van: u64,
    pub total: u64,
    /// 0 si aún no se sabe.
    pub por_segundo: u64,
    /// Va más lento por el sonido. Solo lo sabe quien envía.
    pub lento: bool,
    pub queda: Option<Duration>,
}

/// Lo que le toca al hilo del disco.
pub enum Pieza {
    /// Nada todavía: se vuelve a preguntar.
    Espera,
    /// Abrir ese archivo y dárselo a [`Envios::leer_de`], o decir que
    /// [`Envios::no_se_leyo`].
    Leer(usize),
    /// Crearlo, llenarlo con [`Envios::escribir_en`], dejarlo en su sitio y decir
    /// cómo quedó con [`Envios::guardado`].
    Escribir(Aceptado),
    /// No queda nada que hacer.
    Fin,
}

/// Un archivo que la persona aceptó. Solo nace de su respuesta, y sin él no se
/// escribe nada. Soltarlo sin decir cómo quedó cuenta como un fallo.
pub struct Aceptado {
    dentro: Arc<Dentro>,
    n: u32,
    i: usize,
    archivo: Archivo,
}

impl Aceptado {
    pub fn indice(&self) -> usize {
        self.i
    }

    pub fn archivo(&self) -> &Archivo {
        &self.archivo
    }

    /// El del envío.
    pub fn numero(&self) -> u32 {
        self.n
    }
}

impl Drop for Aceptado {
    fn drop(&mut self) {
        self.dentro.apuntar(self.n, self.i, Resultado::Fallo);
    }
}

/// Lo que pasa por la cola entre la red y el disco. Si se cierra sin `Acabo`, el
/// archivo quedó cortado.
pub(crate) enum Tramo {
    Bytes(Bytes),
    /// `false`: quien envía no pudo leerlo.
    Acabo(bool),
}

/// La punta de la cola que le toca al disco.
pub(crate) enum Cola {
    Leer(mpsc::Sender<Tramo>),
    Escribir(mpsc::Receiver<Tramo>),
}

/// El archivo que le toca al disco.
struct Turno {
    i: usize,
    /// Su hilo ya lo recogió.
    dado: bool,
    cola: Option<Cola>,
}

struct Envio {
    n: u32,
    /// La conexión por la que va.
    conexion: u64,
    par: Huella,
    sale: bool,
    oferta: Arc<Oferta>,
    prohibidos: u128,
    aceptados: u128,
    fase: Fase,
    resultados: Vec<Option<Resultado>>,
    van: u64,
    total: u64,
    lento: bool,
    muestras: VecDeque<(Instant, u64)>,
    /// La última vez que avanzó algo; desde ahí cuentan los plazos.
    avance: Instant,
    turno: Option<Turno>,
    /// Por aquí sale la respuesta hacia la red.
    contesta: Option<oneshot::Sender<Respuesta>>,
    /// Quien ofrece quitó la pregunta antes de la respuesta.
    retirada: bool,
}

/// Un bit por cada uno de los primeros `cuantos`.
fn todos(cuantos: usize) -> u128 {
    1u128.checked_shl(cuantos as u32).map_or(u128::MAX, |b| b - 1)
}

/// Los archivos que marca `mascara`, en el orden de la lista.
pub(crate) fn indices(mascara: u128) -> impl Iterator<Item = usize> {
    (0..128).filter(move |i| mascara >> i & 1 == 1)
}

impl Envio {
    /// Todavía hay algo que hacer entre los dos equipos.
    fn vive(&self) -> bool {
        !matches!(self.fase, Fase::ALaVista | Fase::Fin(_))
    }

    fn pasa_a(&mut self, fase: Fase) {
        (self.fase, self.avance) = (fase, Instant::now());
    }

    fn responde(&mut self, respuesta: Respuesta) {
        if let Some(contesta) = self.contesta.take() {
            // Si la red ya no espera, se cortó, y eso lo cuenta ella.
            let _ = contesta.send(respuesta);
        }
    }

    fn suma(&self, mascara: u128) -> u64 {
        let archivos = self.oferta.archivos();
        indices(mascara).filter_map(|i| archivos.get(i)).map(|a| a.tamano).sum()
    }

    fn acepta(&mut self, aceptados: u128) {
        self.aceptados = aceptados;
        self.total = self.suma(aceptados);
        for (i, r) in self.resultados.iter_mut().enumerate() {
            *r = match (aceptados >> i & 1, self.prohibidos >> i & 1) {
                (1, _) => None,
                (_, 1) => Some(Resultado::NoPermitido),
                _ => Some(Resultado::NoAceptado),
            };
        }
        self.pasa_a(Fase::Pasando(aceptados.trailing_zeros() as usize));
        self.muestras = VecDeque::from([(self.avance, 0)]);
    }

    /// Cuándo se acaba la paciencia, y qué se dice entonces.
    fn limite(&self, plazos: &Plazos) -> Option<(Instant, Final)> {
        let (plazo, fin) = match self.fase {
            Fase::Mirando => (plazos.mirar, Final::Contesto(Respuesta::NoValida)),
            Fase::Preguntando => (plazos.contestar, Final::Contesto(Respuesta::NadieContesto)),
            Fase::Esperando => (plazos.respuesta, Final::Contesto(Respuesta::NadieContesto)),
            // Guardar puede tardar lo que quiera el antivirus.
            Fase::Guardando(i)
                if self.resultados[i].is_none() && (self.sale || self.turno.as_ref().is_some_and(|t| t.dado)) =>
            {
                return None;
            }
            Fase::Pasando(_) | Fase::Guardando(_) => (plazos.avance, Final::SinAvance),
            Fase::ALaVista | Fase::Fin(_) => return None,
        };
        Some((self.avance + plazo, fin))
    }

    fn vista(&self) -> Vista {
        let ahora = Instant::now();
        let por_segundo = match self.muestras.front() {
            Some(&(desde, habia)) if self.vive() && ahora - desde >= PARA_MEDIR => {
                ((self.van - habia) as f64 / (ahora - desde).as_secs_f64()) as u64
            }
            _ => 0,
        };
        let falta = self.total - self.van;
        let queda = matches!(self.fase, Fase::Pasando(_)).then(|| falta.checked_div(por_segundo)).flatten();
        Vista {
            n: self.n,
            par: self.par,
            sale: self.sale,
            oferta: self.oferta.clone(),
            prohibidos: self.prohibidos,
            aceptados: self.aceptados,
            fase: self.fase,
            resultados: self.resultados.clone(),
            van: self.van,
            total: self.total,
            por_segundo,
            lento: self.lento,
            queda: queda.map(Duration::from_secs),
        }
    }
}

/// Lo que se recuerda de cada equipo emparejado, por su huella: ni reconectar ni
/// lo que diga una oferta lo cambia.
struct Par {
    recibe: bool,
    rechazos: u32,
    pausa: Option<Instant>,
}

impl Default for Par {
    fn default() -> Par {
        Par { recibe: true, rechazos: 0, pausa: None }
    }
}

struct Conexion {
    id: u64,
    par: Huella,
    /// Si el otro equipo sabe enviar y recibir; `None`, aún no dijo qué es.
    sabe: Option<bool>,
}

#[derive(Default)]
struct Datos {
    /// El número del último envío: no vuelve a empezar al reconectar.
    n: u32,
    conexiones: u64,
    conexion: Option<Conexion>,
    envio: Option<Envio>,
    pares: HashMap<Huella, Par>,
}

impl Datos {
    fn el(&mut self, n: u32) -> Option<&mut Envio> {
        self.envio.as_mut().filter(|e| e.n == n)
    }

    /// El envío `n`, si todavía hay algo que hacer con él.
    fn vivo(&mut self, n: u32) -> Option<&mut Envio> {
        self.el(n).filter(|e| e.vive())
    }

    fn ocupado(&self) -> bool {
        self.envio.as_ref().is_some_and(|e| !matches!(e.fase, Fase::Fin(_)))
    }

    fn puede_enviar(&self) -> Result<&Conexion, NoSale> {
        let conexion = self.conexion.as_ref().ok_or(NoSale::SinConexion)?;
        if conexion.sabe != Some(true) {
            return Err(NoSale::NoSabe);
        }
        if self.ocupado() { Err(NoSale::Ocupado) } else { Ok(conexion) }
    }

    fn nuevo(&mut self, conexion: u64, par: Huella, oferta: Oferta) -> &mut Envio {
        self.n += 1;
        let archivos = oferta.archivos();
        let prohibidos = archivos.iter().enumerate().filter(|(_, a)| !tipo(&a.nombre, AQUI).pasa());
        let mut e = Envio {
            n: self.n,
            conexion,
            par,
            sale: true,
            prohibidos: prohibidos.fold(0, |m, (i, _)| m | 1 << i),
            aceptados: 0,
            fase: Fase::Esperando,
            resultados: vec![None; archivos.len()],
            van: 0,
            total: 0,
            lento: false,
            muestras: VecDeque::new(),
            avance: Instant::now(),
            turno: None,
            contesta: None,
            retirada: false,
            oferta: Arc::new(oferta),
        };
        e.total = e.suma(todos(e.resultados.len()));
        self.envio.insert(e)
    }

    fn acaba(&mut self, n: u32, fin: Final, plazos: &Plazos) {
        let Some(e) = self.vivo(n) else { return };
        let preguntaba = !e.sale && matches!(e.fase, Fase::Mirando | Fase::Preguntando);
        e.pasa_a(Fase::Fin(fin));
        // Cierra la cola: el hilo del disco se entera al momento.
        e.turno = None;
        if let Final::Contesto(respuesta) = fin {
            e.responde(respuesta);
        }
        // Quien ofrece y se va antes de la respuesta también cuenta: si no, podría
        // preguntar sin parar. No se mira con qué código se fue, que lo elige él.
        let rechazo = e.retirada || matches!(fin, Final::Contesto(Respuesta::Rechazado) | Final::Corte(_));
        let huella = e.par;
        if preguntaba && rechazo {
            let par = self.pares.entry(huella).or_default();
            par.rechazos += 1;
            if par.rechazos >= RECHAZOS {
                (par.rechazos, par.pausa) = (0, Some(Instant::now() + plazos.pausa));
            }
        }
    }
}

struct Dentro {
    datos: Mutex<Datos>,
    /// Despierta al hilo del disco.
    disco: Condvar,
    /// Despierta a la red.
    red: watch::Sender<()>,
    al_cambiar: Box<dyn Fn() + Send + Sync>,
    plazos: Plazos,
}

impl Dentro {
    fn datos(&self) -> MutexGuard<'_, Datos> {
        // Cada cambio deja el dato entero, así que un cerrojo envenenado se puede usar.
        self.datos.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hace un cambio y despierta a quien lo espere. Al programa se le avisa ya
    /// sin el cerrojo, y solo si hay algo distinto que enseñar.
    fn cambiar<T>(&self, hacer: impl FnOnce(&mut Datos) -> T) -> T {
        let se_ve = |d: &Datos| d.envio.as_ref().map(|e| (e.n, e.fase, e.resultados.iter().flatten().count()));
        let mut d = self.datos();
        let antes = se_ve(&d);
        let sale = hacer(&mut d);
        let cambio = antes != se_ve(&d);
        drop(d);
        self.disco.notify_all();
        self.red.send_replace(());
        if cambio {
            (self.al_cambiar)();
        }
        sale
    }

    fn apuntar(&self, n: u32, i: usize, como: Resultado) {
        self.cambiar(|d| {
            let Some(e) = d.el(n) else { return };
            // Ya cortado, solo importa lo que de verdad se quedó.
            if !e.vive() && como != Resultado::Guardado {
                return;
            }
            if e.aceptados >> i & 1 == 1 && e.resultados[i].is_none() {
                e.resultados[i] = Some(como);
                (e.turno, e.avance) = (None, Instant::now());
            }
        });
    }
}

/// Uno por programa, compartido por la pantalla, el disco y la conexión.
pub struct Envios(Arc<Dentro>);

impl Envios {
    /// `al_cambiar` avisa de que [`Envios::ver`] enseña otra fase; el avance no
    /// avisa. Puede llamar a esta misma pieza, y no debe tardar: a veces corre en
    /// el hilo de la red.
    pub fn nuevo(al_cambiar: impl Fn() + Send + Sync + 'static) -> Envios {
        Envios::con_plazos(al_cambiar, Plazos::DE_SIEMPRE)
    }

    fn con_plazos(al_cambiar: impl Fn() + Send + Sync + 'static, plazos: Plazos) -> Envios {
        Envios(Arc::new(Dentro {
            datos: Mutex::default(),
            disco: Condvar::new(),
            red: watch::Sender::new(()),
            al_cambiar: Box::new(al_cambiar),
            plazos,
        }))
    }

    // ---- La persona ----

    /// Si se recibe de ese equipo. Sin decirlo, sí.
    pub fn permitir(&self, par: Huella, recibe: bool) {
        self.0.datos().pares.entry(par).or_default().recibe = recibe;
    }

    /// Lo ofrece al otro equipo y devuelve su número.
    pub fn ofrecer(&self, oferta: Oferta) -> Result<u32, NoSale> {
        self.ofrecer_a(None, oferta)
    }

    /// Con `para`, solo si el conectado es ese: para lo que quedó pendiente de uno.
    /// Con otro en su lugar, es [`NoSale::SinConexion`].
    pub fn ofrecer_a(&self, para: Option<Huella>, oferta: Oferta) -> Result<u32, NoSale> {
        let oferta = match oferta {
            Oferta::Archivos(mut archivos) => {
                for a in &mut archivos {
                    a.nombre = limpio(&a.nombre, MAX_NOMBRE_ARCHIVO);
                }
                Oferta::Archivos(archivos)
            }
            otra => otra,
        };
        let vale = oferta.codificar().is_some() && oferta.archivos().iter().all(|a| tipo(&a.nombre, AQUI).pasa());
        self.0.cambiar(|d| {
            // Con el mismo cerrojo con que sale: no cambia entre mirar y ofrecer.
            if para.is_some_and(|para| d.conexion.as_ref().is_none_or(|c| c.par != para)) {
                return Err(NoSale::SinConexion);
            }
            let &Conexion { id, par, .. } = d.puede_enviar()?;
            if !vale {
                return Err(NoSale::NoValida);
            }
            Ok(d.nuevo(id, par, oferta).n)
        })
    }

    /// La respuesta de la persona: un bit por archivo, o `None` si lo rechaza. Lo
    /// que no pasa se apaga aquí otra vez, diga lo que diga la ventana.
    pub fn contestar(&self, n: u32, aceptados: Option<u128>) {
        self.0.cambiar(|d| {
            let Some(e) = d.vivo(n).filter(|e| e.fase == Fase::Preguntando) else { return };
            let aceptados = aceptados.unwrap_or(0) & todos(e.resultados.len()) & !e.prohibidos;
            if aceptados == 0 {
                return d.acaba(n, Final::Contesto(Respuesta::Rechazado), &self.0.plazos);
            }
            e.acepta(aceptados);
            e.responde(Respuesta::Acepta(aceptados));
            let huella = e.par;
            d.pares.entry(huella).or_default().rechazos = 0;
        });
    }

    /// En cualquier momento, desde cualquiera de los dos equipos. Antes de
    /// contestar es lo mismo que rechazar.
    pub fn cancelar(&self, n: u32) {
        self.0.cambiar(|d| {
            let Some(e) = d.vivo(n) else { return };
            let fin = match e.fase {
                Fase::Mirando | Fase::Preguntando => Final::Contesto(Respuesta::Rechazado),
                _ => Final::Cancelado { por_mi: true },
            };
            d.acaba(n, fin, &self.0.plazos);
        });
    }

    /// La persona cerró un enlace, un texto o cómo acabó un envío: se olvida.
    pub fn visto(&self, n: u32) {
        self.0.cambiar(|d| {
            if d.el(n).is_some_and(|e| !e.vive()) {
                d.envio = None;
            }
        });
    }

    pub fn ver(&self) -> Option<Vista> {
        self.0.datos().envio.as_ref().map(Envio::vista)
    }

    pub fn puede_enviar(&self) -> Result<(), NoSale> {
        self.0.datos().puede_enviar().map(|_| ())
    }

    /// El equipo que está conectado, se le pueda enviar o no.
    pub fn conectado(&self) -> Option<Huella> {
        self.0.datos().conexion.as_ref().map(|c| c.par)
    }

    // ---- El hilo del disco ----

    /// Tras [`Fase::Mirando`]: `no` contesta sin preguntar; `None` se lo pregunta a
    /// la persona o, si es un enlace o un texto, lo deja a la vista. `prohibidos`:
    /// los que este equipo no permite, además de los de siempre.
    pub fn presentar(&self, n: u32, no: Option<Respuesta>, prohibidos: u128) {
        self.0.cambiar(|d| {
            let Some(e) = d.vivo(n).filter(|e| e.fase == Fase::Mirando) else { return };
            e.prohibidos |= prohibidos & todos(e.resultados.len());
            match no {
                // Aceptar es solo de la persona.
                Some(Respuesta::Acepta(_) | Respuesta::Recibido) => {
                    d.acaba(n, Final::Contesto(Respuesta::NoValida), &self.0.plazos);
                }
                Some(no) => d.acaba(n, Final::Contesto(no), &self.0.plazos),
                None if e.resultados.is_empty() => {
                    e.pasa_a(Fase::ALaVista);
                    e.responde(Respuesta::Recibido);
                }
                None => e.pasa_a(Fase::Preguntando),
            }
        });
    }

    /// Espera hasta `plazo` a que haya algo que hacer. Cada archivo se da una vez.
    pub fn siguiente(&self, n: u32, plazo: Duration) -> Pieza {
        let nada = |d: &mut Datos| d.vivo(n).is_some_and(|e| e.turno.as_ref().is_none_or(|t| t.dado));
        let espera = self.0.disco.wait_timeout_while(self.0.datos(), plazo, nada);
        let (mut d, _) = espera.unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.vivo(n) else { return Pieza::Fin };
        let Some(turno) = e.turno.as_mut().filter(|t| !t.dado) else { return Pieza::Espera };
        turno.dado = true;
        let i = turno.i;
        if e.sale {
            return Pieza::Leer(i);
        }
        Pieza::Escribir(Aceptado { dentro: self.0.clone(), n, i, archivo: e.oferta.archivos()[i].clone() })
    }

    /// La cola del archivo `i`, que solo se da una vez, y su tamaño.
    fn cola(&self, n: u32, i: usize) -> Option<(Cola, u64)> {
        let mut d = self.0.datos();
        let e = d.vivo(n)?;
        let cola = e.turno.as_mut().filter(|t| t.i == i)?.cola.take()?;
        Some((cola, e.oferta.archivos()[i].tamano))
    }

    /// Lee el archivo entero para enviarlo, y espera mientras la red no puede con
    /// más. `false` si no salió entero: no se pudo leer, no mide lo que se dijo o
    /// se cortó. No vale desde un hilo de tokio.
    pub fn leer_de(&self, n: u32, i: usize, de: &mut dyn Read) -> bool {
        let Some((Cola::Leer(cola), mut falta)) = self.cola(n, i) else { return false };
        while falta > 0 {
            let mut bytes = vec![0; falta.min(TROZO as u64) as usize];
            // Al soltar la cola a medias, quien envía dice que no se pudo leer.
            if de.read_exact(&mut bytes).is_err() || cola.blocking_send(Tramo::Bytes(bytes.into())).is_err() {
                return false;
            }
            falta -= falta.min(TROZO as u64);
        }
        // Si creció mientras tanto, lo enviado no es el archivo.
        let acaba = matches!(de.read_exact(&mut [0]), Err(e) if e.kind() == ErrorKind::UnexpectedEof);
        acaba && cola.blocking_send(Tramo::Acabo(true)).is_ok()
    }

    /// Escribe el archivo entero, según llega. Con un error hay que borrar lo
    /// escrito y contarlo con [`Envios::guardado`]. No vale desde un hilo de tokio.
    pub fn escribir_en(&self, a: &Aceptado, en: &mut dyn Write) -> Result<(), Resultado> {
        let Some((Cola::Escribir(mut cola), _)) = self.cola(a.n, a.i) else { return Err(Resultado::Fallo) };
        let fallo = |e: std::io::Error| match e.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Resultado::SinEspacio,
            _ => Resultado::Fallo,
        };
        loop {
            match cola.blocking_recv() {
                Some(Tramo::Bytes(bytes)) => en.write_all(&bytes).map_err(fallo)?,
                Some(Tramo::Acabo(true)) => return en.flush().map_err(fallo),
                Some(Tramo::Acabo(false)) => return Err(Resultado::NoSeLeyo),
                None => return Err(Resultado::Fallo),
            }
        }
    }

    /// Cómo quedó. [`Resultado::Guardado`], solo con el archivo ya en su sitio.
    pub fn guardado(&self, a: Aceptado, como: Resultado) {
        self.0.apuntar(a.n, a.i, como);
    }

    /// No se pudo abrir para enviarlo.
    pub fn no_se_leyo(&self, n: u32, i: usize) {
        drop(self.cola(n, i));
    }

    // ---- La conexión ----

    /// El otro equipo dijo qué es; `None`, una app de antes, que no lo dice.
    pub fn equipo(&self, equipo: impl Into<Option<Equipo>>) {
        let sabe = equipo.into().is_some_and(|e| e.capacidades & CAP_ENVIAR != 0);
        if let Some(conexion) = &mut self.0.datos().conexion {
            conexion.sabe = Some(sabe);
        }
    }

    /// Si ya se sabe que el otro equipo no sabe enviar ni recibir. Recién conectado, aún
    /// no: [`NoSale::NoSabe`] puede ser solo que no lo ha dicho.
    pub fn dijo_que_no(&self) -> bool {
        self.0.datos().conexion.as_ref().is_some_and(|c| c.sabe == Some(false))
    }

    pub(crate) fn plazos(&self) -> &Plazos {
        &self.0.plazos
    }

    /// Una conexión nueva. Lo que fuera por la anterior queda cortado.
    pub(crate) fn conectar<'a>(&'a self, sesion: &'a Sesion) -> Conectado<'a> {
        let id = self.0.cambiar(|d| {
            if let Some(n) = d.envio.as_ref().map(|e| e.n) {
                d.acaba(n, Final::Corte(None), &self.0.plazos);
            }
            d.conexiones += 1;
            d.conexion = Some(Conexion { id: d.conexiones, par: sesion.par(), sabe: None });
            d.conexiones
        });
        Conectado { envios: self, sesion, id }
    }

    async fn esperar<T>(&self, mut listo: impl FnMut(&mut Datos) -> Option<T>) -> T {
        let mut red = self.0.red.subscribe();
        loop {
            let sale = listo(&mut self.0.datos());
            if let Some(sale) = sale {
                return sale;
            }
            // Solo falla sin quien avise, y lo tiene `self`.
            let _ = red.changed().await;
        }
    }

    /// El siguiente que haya que mandar por esta conexión.
    pub(crate) async fn toca_enviar(&self, conexion: u64) -> (u32, Arc<Oferta>) {
        self.esperar(|d| {
            let e = d.envio.as_ref()?;
            let toca = e.sale && e.conexion == conexion && e.fase == Fase::Esperando;
            toca.then(|| (e.n, e.oferta.clone()))
        })
        .await
    }

    /// Lo que se contesta a ese equipo sin mirar siquiera qué ofrece.
    pub(crate) fn no_entra(&self, par: Huella) -> Option<Respuesta> {
        let d = self.0.datos();
        if let Some(par) = d.pares.get(&par) {
            if !par.recibe {
                return Some(Respuesta::NoRecibo);
            }
            let falta = par.pausa.and_then(|hasta| hasta.checked_duration_since(Instant::now()));
            if let Some(falta) = falta {
                return Some(Respuesta::EnPausa(falta.as_secs() + 1));
            }
        }
        d.ocupado().then_some(Respuesta::Ocupado)
    }

    /// Una oferta recibida entera: su número y por dónde saldrá la respuesta.
    pub(crate) fn llega(
        &self,
        conexion: u64,
        par: Huella,
        oferta: Oferta,
    ) -> Result<(u32, Arc<Oferta>, oneshot::Receiver<Respuesta>), Respuesta> {
        self.0.cambiar(|d| {
            // Pudo empezar otro mientras llegaba.
            if d.ocupado() {
                return Err(Respuesta::Ocupado);
            }
            let (contesta, respuesta) = oneshot::channel();
            let e = d.nuevo(conexion, par, oferta);
            (e.sale, e.fase, e.contesta) = (false, Fase::Mirando, Some(contesta));
            Ok((e.n, e.oferta.clone(), respuesta))
        })
    }

    /// Quien envía: le aceptaron estos. `false` si no son de la lista.
    pub(crate) fn aceptaron(&self, n: u32, aceptados: u128) -> bool {
        self.0.cambiar(|d| {
            let Some(e) = d.vivo(n) else { return false };
            let vale = aceptados != 0 && aceptados & !todos(e.resultados.len()) == 0;
            if vale {
                e.acepta(aceptados);
            }
            vale
        })
    }

    pub(crate) fn empieza(&self, n: u32, i: usize, cola: Cola) {
        self.0.cambiar(|d| {
            let Some(e) = d.vivo(n) else { return };
            // Lo que un archivo cortado no llegó a pasar también queda atrás.
            e.van = e.suma(e.aceptados & todos(i));
            e.turno = Some(Turno { i, dado: false, cola: Some(cola) });
            e.pasa_a(Fase::Pasando(i));
        });
    }

    /// Pasaron más bytes del archivo `i`. Devuelve cómo quedó, si ya se sabe: el
    /// disco no pudo con él y lo que falta sobra.
    pub(crate) fn avanza(&self, n: u32, i: usize, bytes: usize, lento: bool) -> Option<Resultado> {
        let mut d = self.0.datos();
        let e = d.vivo(n)?;
        let ahora = Instant::now();
        e.van += bytes as u64;
        (e.lento, e.avance) = (lento, ahora);
        if e.muestras.back().is_some_and(|m| ahora - m.0 >= ENTRE_MUESTRAS) {
            e.muestras.push_back((ahora, e.van));
            if e.muestras.len() > MUESTRAS {
                e.muestras.pop_front();
            }
        }
        e.resultados[i]
    }

    /// Ya pasó entero; ahora se guarda.
    pub(crate) fn guardando(&self, n: u32, i: usize) {
        self.0.cambiar(|d| {
            if let Some(e) = d.vivo(n) {
                e.pasa_a(Fase::Guardando(i));
            }
        });
    }

    pub(crate) fn apuntar(&self, n: u32, i: usize, como: Resultado) {
        self.0.apuntar(n, i, como);
    }

    /// Espera a que el disco diga cómo quedó.
    pub(crate) async fn resultado(&self, n: u32, i: usize) -> Resultado {
        self.esperar(|d| d.vivo(n)?.resultados[i]).await
    }

    /// Espera a que acabe por este lado: porque lo cancelan, porque se corta o
    /// porque vence un plazo.
    pub(crate) async fn acabado(&self, n: u32) -> Final {
        let mut red = self.0.red.subscribe();
        loop {
            let limite = {
                let mut d = self.0.datos();
                match d.el(n) {
                    // Ya hay otro en su lugar: solo pudo quitarlo la persona.
                    None => return Final::Cancelado { por_mi: true },
                    Some(e) => match e.fase {
                        Fase::Fin(fin) => return fin,
                        _ => e.limite(&self.0.plazos),
                    },
                }
            };
            match limite {
                Some((cuando, fin)) if cuando <= Instant::now() => self.terminar(n, fin),
                Some((cuando, _)) => tokio::select! {
                    () = tokio::time::sleep_until(cuando.into()) => {}
                    _ = red.changed() => {}
                },
                None => {
                    let _ = red.changed().await;
                }
            }
        }
    }

    /// Si ya había acabado, se queda como estaba.
    pub(crate) fn terminar(&self, n: u32, fin: Final) {
        self.0.cambiar(|d| d.acaba(n, fin, &self.0.plazos));
    }

    /// Quien ofrece se fue, o mandó algo, sin esperar la respuesta.
    pub(crate) fn retirar(&self, n: u32, fin: Final) {
        self.0.cambiar(|d| {
            if let Some(e) = d.vivo(n) {
                e.retirada = true;
            }
            d.acaba(n, fin, &self.0.plazos);
        });
    }
}

/// Una conexión en marcha. Al soltarse, también si su tarea se corta, lo que
/// fuera por ella queda cortado y el disco se entera.
pub(crate) struct Conectado<'a> {
    envios: &'a Envios,
    sesion: &'a Sesion,
    pub(crate) id: u64,
}

impl Drop for Conectado<'_> {
    fn drop(&mut self) {
        let fin = Final::Corte(self.sesion.corte());
        self.envios.0.cambiar(|d| {
            if let Some(n) = d.envio.as_ref().filter(|e| e.conexion == self.id).map(|e| e.n) {
                d.acaba(n, fin, &self.envios.0.plazos);
            }
            // La siguiente pudo llegar antes de que esta se soltara.
            if d.conexion.as_ref().is_some_and(|c| c.id == self.id) {
                d.conexion = None;
            }
        });
    }
}

/// Los plazos, acortados; lo demás está en `tests/archivos.rs`.
#[cfg(test)]
mod pruebas {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::confianza::Confianza;
    use crate::identidad::Identidad;
    use crate::emparejar_de_prueba as emparejar;
    use crate::sesion::Servidor;

    const TOPE: Duration = Duration::from_secs(10);
    const CORTO: Duration = Duration::from_millis(150);

    async fn sesiones(nombre: &str) -> (Sesion, Sesion, Servidor) {
        let archivo = std::env::temp_dir().join(format!("rustwaves-envios-{}-{nombre}.txt", std::process::id()));
        let _ = std::fs::remove_file(&archivo);
        let confianza = Confianza::cargar(&archivo).unwrap();
        let servidor =
            Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap();
        let (yo, i) = (Identidad::nueva().unwrap(), servidor.invitar().unwrap());
        let (celular, pc) = tokio::join!(emparejar::con(&servidor, &yo, &i), servidor.aceptar());
        let _ = std::fs::remove_file(&archivo);
        let _ = std::fs::remove_file(archivo.with_extension("lock"));
        (celular.unwrap(), pc.unwrap(), servidor)
    }

    fn uno(tamano: u64) -> Oferta {
        Oferta::Archivos(vec![Archivo { nombre: "a.jpg".into(), tamano }])
    }

    async fn hasta(envios: &Envios, que: impl Fn(&Vista) -> bool) -> Vista {
        let espera = async {
            loop {
                if let Some(v) = envios.ver().filter(|v| que(v)) {
                    return v;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        };
        tokio::time::timeout(TOPE, espera).await.expect("no llegó")
    }

    async fn fin(envios: &Envios) -> Final {
        let v = hasta(envios, |v| matches!(v.fase, Fase::Fin(_))).await;
        let Fase::Fin(fin) = v.fase else { unreachable!() };
        fin
    }

    /// Corre `prueba` con las dos piezas conectadas: quien envía y quien recibe.
    async fn con(nombre: &str, envia: Plazos, recibe: Plazos, prueba: impl AsyncFnOnce(&Arc<Envios>, &Envios)) {
        let (a, b, _servidor) = sesiones(nombre).await;
        let (de, para) = (Arc::new(Envios::con_plazos(|| (), envia)), Envios::con_plazos(|| (), recibe));
        let (lleva_a, lleva_b) = (de.llevar(&a), para.llevar(&b));
        let sabe = Equipo { version: novedad::Version { mayor: 0, menor: 7, parche: 0 }, capacidades: CAP_ENVIAR, android: 0 };
        // La conexión cuenta desde que se llama a `llevar`, no desde que se espera.
        de.equipo(sabe);
        para.equipo(sabe);
        tokio::select! {
            _ = async { tokio::join!(lleva_a, lleva_b) } => panic!("no termina"),
            () = prueba(&de, &para) => {}
        }
    }

    const NADIE: Final = Final::Contesto(Respuesta::NadieContesto);

    #[test]
    fn los_plazos_son_los_del_diseno() {
        let p = Plazos::DE_SIEMPRE;
        assert_eq!([p.oferta, p.mirar, p.contestar, p.avance, p.pausa].map(|p| p.as_secs()), [5, 5, 60, 120, 600]);
        assert!(p.respuesta > p.oferta + p.mirar + p.contestar, "quien cuenta es quien recibe");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn si_nadie_mira_o_nadie_contesta_se_dice_y_no_cuenta_como_rechazo() {
        let recibe = Plazos { mirar: CORTO, contestar: CORTO, entre_ofertas: Duration::ZERO, ..Plazos::DE_SIEMPRE };
        con("nadie", Plazos::DE_SIEMPRE, recibe, async |de, para| {
            for _ in 0..RECHAZOS + 1 {
                de.ofrecer(uno(1)).unwrap();
                assert_eq!(fin(de).await, Final::Contesto(Respuesta::NoValida));
            }
            for _ in 0..RECHAZOS + 1 {
                de.ofrecer(uno(1)).unwrap();
                let v = hasta(para, |v| v.fase == Fase::Mirando).await;
                para.presentar(v.n, None, 0);
                assert_eq!((fin(de).await, fin(para).await), (NADIE, NADIE));
                // Con el mismo clic, tarde.
                para.contestar(v.n, Some(1));
                assert_eq!(fin(para).await, NADIE);
            }
        })
        .await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn quien_envia_no_espera_la_respuesta_para_siempre() {
        let envia = Plazos { respuesta: CORTO, ..Plazos::DE_SIEMPRE };
        con("respuesta", envia, Plazos::DE_SIEMPRE, async |de, para| {
            de.ofrecer(uno(1)).unwrap();
            assert_eq!((fin(de).await, fin(para).await), (NADIE, Final::SinAvance));
        })
        .await;
    }

    /// Sin avanzar se corta en los dos lados, lo vea quien lo vea primero.
    #[tokio::test(flavor = "multi_thread")]
    async fn sin_avanzar_se_corta() {
        for lo_ve_quien_envia in [true, false] {
            let corto = Plazos { avance: CORTO, ..Plazos::DE_SIEMPRE };
            let (envia, recibe) =
                if lo_ve_quien_envia { (corto, Plazos::DE_SIEMPRE) } else { (Plazos::DE_SIEMPRE, corto) };
            // Nadie lee el archivo: no sale ni un byte.
            con("avance", envia, recibe, async |de, para| {
                de.ofrecer(uno(1)).unwrap();
                let v = hasta(para, |v| v.fase == Fase::Mirando).await;
                para.presentar(v.n, None, 0);
                para.contestar(v.n, Some(1));
                assert_eq!((fin(de).await, fin(para).await), (Final::SinAvance, Final::SinAvance));
            })
            .await;
        }
    }

    /// El antivirus puede tardar lo que quiera, pero alguien tiene que haberlo
    /// recogido.
    #[tokio::test(flavor = "multi_thread")]
    async fn el_plazo_no_corre_mientras_se_guarda() {
        // Entre paso y paso hay otro hilo: con la PC ocupada, CORTO no le alcanza.
        let avance = CORTO * 4;
        for lo_recoge in [true, false] {
            let corto = || Plazos { avance, ..Plazos::DE_SIEMPRE };
            con("guarda", corto(), corto(), async |de, para| {
                let n = de.ofrecer(uno(3)).unwrap();
                let v = hasta(para, |v| v.fase == Fase::Mirando).await;
                para.presentar(v.n, None, 0);
                para.contestar(v.n, Some(1));
                let lee = std::thread::spawn({
                    let de = de.clone();
                    move || {
                        assert!(matches!(de.siguiente(n, TOPE), Pieza::Leer(0)));
                        assert!(de.leer_de(n, 0, &mut &b"abc"[..]));
                    }
                });
                hasta(de, |v| v.fase == Fase::Guardando(0)).await;
                hasta(para, |v| v.fase == Fase::Guardando(0)).await;
                lee.join().unwrap();
                let recogido = lo_recoge.then(|| {
                    let Pieza::Escribir(a) = para.siguiente(v.n, TOPE) else { panic!() };
                    a
                });
                tokio::time::sleep(avance * 2).await;
                if let Some(a) = recogido {
                    assert_eq!(para.ver().unwrap().fase, Fase::Guardando(0));
                    para.guardado(a, Resultado::Guardado);
                    assert_eq!((fin(de).await, fin(para).await), (Final::Listo, Final::Listo));
                } else {
                    assert_eq!((fin(de).await, fin(para).await), (Final::SinAvance, Final::SinAvance));
                }
            })
            .await;
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn la_pausa_se_acaba_sola() {
        let recibe = Plazos { pausa: CORTO, entre_ofertas: Duration::ZERO, ..Plazos::DE_SIEMPRE };
        con("pausa", Plazos::DE_SIEMPRE, recibe, async |de, para| {
            for _ in 0..RECHAZOS {
                de.ofrecer(uno(1)).unwrap();
                let v = hasta(para, |v| v.fase == Fase::Mirando).await;
                para.presentar(v.n, None, 0);
                para.contestar(v.n, None);
                assert_eq!(fin(de).await, Final::Contesto(Respuesta::Rechazado));
            }
            de.ofrecer(uno(1)).unwrap();
            assert_eq!(fin(de).await, Final::Contesto(Respuesta::EnPausa(1)));
            tokio::time::sleep(CORTO).await;
            de.ofrecer(uno(1)).unwrap();
            hasta(para, |v| v.fase == Fase::Mirando).await;
        })
        .await;
    }

    /// Otra conexión llega antes de que se suelte la de antes: lo que iba por la
    /// vieja se corta, y al soltarse la vieja no estropea la nueva.
    #[tokio::test(flavor = "multi_thread")]
    async fn una_conexion_nueva_reemplaza_a_la_anterior() {
        let ((a, _b, _s), (c, _d, _t)) = (sesiones("vieja").await, sesiones("nueva").await);
        let veces = Arc::new(AtomicU32::new(0));
        let envios = Envios::nuevo({
            let veces = veces.clone();
            move || {
                veces.fetch_add(1, Ordering::Relaxed);
            }
        });
        let sabe = Equipo { version: novedad::Version { mayor: 0, menor: 7, parche: 0 }, capacidades: CAP_ENVIAR, android: 0 };
        let vieja = envios.llevar(&a);
        envios.equipo(sabe);
        let n = envios.ofrecer(uno(1)).unwrap();
        let nueva = envios.llevar(&c);
        assert_eq!(fin(&envios).await, Final::Corte(None));
        assert_eq!(envios.puede_enviar(), Err(NoSale::NoSabe), "lo que se sabía era de la otra");
        assert!(!envios.dijo_que_no(), "aún no dijo nada");
        envios.equipo(None);
        assert!(envios.dijo_que_no() && envios.puede_enviar() == Err(NoSale::NoSabe));
        envios.equipo(sabe);
        assert!(!envios.dijo_que_no());
        assert_eq!(envios.ofrecer(uno(1)), Ok(n + 1));
        drop(vieja);
        assert_eq!(envios.ver().unwrap().fase, Fase::Esperando);
        assert_eq!(veces.load(Ordering::Relaxed), 3, "una vez por cada cosa distinta que enseñar");
        drop(nueva);
        assert_eq!(envios.ver().unwrap().fase, Fase::Fin(Final::Corte(None)));
        assert_eq!(envios.puede_enviar(), Err(NoSale::SinConexion));
    }

    #[test]
    fn la_velocidad_es_la_de_los_ultimos_segundos() {
        let mut d = Datos::default();
        let e = d.nuevo(1, Huella([0; 32]), uno(10_000));
        assert_eq!((e.vista().total, e.vista().queda), (10_000, None));
        e.acepta(1);
        e.van = 1_000;
        assert_eq!(e.vista().por_segundo, 0, "recién empezado sería un invento");
        let hace = |ms| Instant::now() - Duration::from_millis(ms);
        e.muestras = VecDeque::from([(hace(2_000), 0)]);
        let v = e.vista();
        assert!((450..=500).contains(&v.por_segundo), "{}", v.por_segundo);
        assert!((18..=20).contains(&v.queda.unwrap().as_secs()));
        e.van = 0;
        assert_eq!(e.vista().queda, None, "parado no se sabe cuánto falta");
    }
}
