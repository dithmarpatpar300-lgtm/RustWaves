//! Lo que hace la PC, lo muestre una ventana o una consola: escucha, hace
//! sonar, vigila la red y la salida, y deja una `Vista` de cómo está todo.

use std::error::Error;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use enlace::confianza::Confianza;
use enlace::estado::{Clase, Mic, Modo};
use enlace::identidad::Huella;
use enlace::sesion::{Corte, Servidor};
use enlace::voz::{Campos, Voz};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::fichas::{self, Fecha, Fichas};
use crate::recepcion::{Aviso, atender};
use crate::red::{PUERTO, direccion_local, direcciones_privadas};
use crate::{CABLE, Destino, Estado, Mezcla, Salida, abrir, cerrojo, clave, por_defecto, prioridad, salidas};

/// Lo que dura una prueba de micrófono.
pub const PRUEBA: Duration = Duration::from_secs(8);
/// Lo que vale un código de emparejamiento (lo mismo que en `enlace`).
pub const VIGENCIA_QR: Duration = Duration::from_secs(120);
/// Para que la despedida salga antes de cerrar.
const DESPEDIDA: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conexion {
    #[default]
    Esperando,
    Conectado,
    /// Dejó de oírse sin despedirse.
    Perdida,
    /// El celular se despidió.
    Fuera,
}

/// Por qué no hay un código que enseñar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FalloCodigo {
    /// El celular leyó el código, pero no se pudo recordar.
    Guardar,
    Crear,
}

/// Cómo está todo, para mostrarlo.
#[derive(Debug, Clone, Default)]
pub struct Vista {
    pub conexion: Conexion,
    pub mic: Mic,
    /// Con qué micrófono escucha, si está de respaldo y el nombre del
    /// Bluetooth; `None` si no lo dijo (una app de antes).
    pub usado: Option<(Clase, bool, String)>,
    /// Lo que se sabe de cada celular.
    pub fichas: Fichas,
    pub huella: Option<Huella>,
    /// Dónde escucha la PC.
    pub direccion: Option<SocketAddr>,
    /// El texto del QR y cuándo vence.
    pub invitacion: Option<(String, Instant)>,
    /// Se acaba de emparejar un celular.
    pub recien: bool,
    pub conocidos: Vec<Huella>,
    /// La voz va al cable virtual.
    pub cable: bool,
    /// La PC no está en ninguna red.
    pub sin_red: bool,
    /// Hay red, pero no se puede atender al celular.
    pub sin_escucha: bool,
    /// No hay salida de sonido que abrir.
    pub sin_salida: bool,
    /// Hay más de una red: el código puede apuntar a la que no es.
    pub varias_redes: bool,
    pub codigo_fallido: Option<FalloCodigo>,
    /// Olvidados que aún no se pudo quitar del disco: se reintenta.
    pub sin_olvidar: Vec<Huella>,
    /// No se pudo ni abrir la lista: el celular sigue siendo de confianza.
    pub no_se_olvido: bool,
}

impl Vista {
    /// Cómo se llama, o algo legible si no lo dijo o vino en blanco.
    pub fn nombre_de(&self, huella: &Huella) -> &str {
        self.fichas.get(huella).map_or("Android", |f| f.como_se_llama())
    }

    /// Anota que se le acaba de ver.
    fn visto(&mut self, huella: Huella) {
        self.fichas.entry(huella).or_default().visto = Some(Fecha::ahora());
    }

    /// Lo que cambia cuando la recepción avisa de algo.
    pub fn aplicar(&mut self, aviso: &Aviso) {
        match aviso {
            Aviso::Conectado(huella, por_codigo) => {
                if !self.conocidos.contains(huella) {
                    self.conocidos.push(*huella);
                }
                if *por_codigo {
                    // Volvió a emparejarse: ya no hay que olvidarlo.
                    self.sin_olvidar.retain(|h| h != huella);
                    if self.invitacion.take().is_some() {
                        self.recien = true;
                    }
                }
                (self.conexion, self.mic, self.huella) = (Conexion::Conectado, Mic::Apagado, Some(*huella));
                (self.codigo_fallido, self.usado) = (None, None);
                self.visto(*huella);
                // De quien ya estaba emparejado sin ficha no se inventa la fecha.
                if *por_codigo {
                    let ficha = self.fichas.entry(*huella).or_default();
                    ficha.emparejado = ficha.visto;
                }
            }
            // Lo último que manda un celular recién olvidado no cuenta.
            Aviso::Celular(..) | Aviso::Microfono(..) | Aviso::Voz(_) if self.huella.is_none() => {}
            Aviso::Celular(mic, nombre) => {
                (self.conexion, self.mic) = (Conexion::Conectado, *mic);
                if let Some(huella) = self.huella.filter(|_| !nombre.is_empty()) {
                    self.fichas.entry(huella).or_default().nombre.clone_from(nombre);
                }
            }
            Aviso::Microfono(clase, respaldo, nombre) => self.usado = Some((*clase, *respaldo, nombre.clone())),
            Aviso::Voz(voz) => {
                if let Some(huella) = self.huella {
                    self.fichas.entry(huella).or_default().voz = *voz;
                }
            }
            Aviso::SinNoticias => self.conexion = Conexion::Perdida,
            // De un celular olvidado no queda nada que mostrar.
            Aviso::Desconectado(huella, corte) if self.conocidos.contains(huella) => {
                self.conexion = if *corte == Corte::Adios { Conexion::Fuera } else { Conexion::Perdida };
                (self.mic, self.usado) = (Mic::Apagado, None);
                self.visto(*huella);
            }
            Aviso::Desconectado(..) => {}
            // El código ya se gastó: no se vuelve a enseñar.
            Aviso::NoSeGuardo(_) => (self.invitacion, self.codigo_fallido) = (None, Some(FalloCodigo::Guardar)),
        }
    }
}

/// Con el puerto ocupado casi siempre es otra copia abierta (la instalada y la
/// portable guardan sus datos aparte, pero escuchan en el mismo sitio).
fn sin_puerto(e: enlace::Error) -> Box<dyn Error> {
    match e {
        enlace::Error::Disco(io) if io.kind() == std::io::ErrorKind::AddrInUse => "ya hay un RustWaves abierto".into(),
        otro => otro.into(),
    }
}

/// Sin escucha, la lista de confianza se abre aparte.
fn confianza(carpeta: &Path) -> Result<Confianza, enlace::Error> {
    Confianza::cargar(&carpeta.join("confianza.txt"))
}

/// Olvida un celular, con la PC escuchando o no. `Err` si ni se pudo abrir la
/// lista; si no, cómo quedó y si llegó al disco.
#[allow(clippy::type_complexity)]
fn olvidar(
    servidor: Option<&Servidor>,
    carpeta: &Path,
    huella: &Huella,
) -> Result<(Vec<Huella>, Result<(), enlace::Error>), enlace::Error> {
    if let Some(servidor) = servidor {
        let guardado = servidor.olvidar(huella);
        return Ok((servidor.conocidos(), guardado));
    }
    let mut confianza = confianza(carpeta)?;
    let guardado = confianza.olvidar(huella);
    Ok((confianza.lista(), guardado))
}

/// El olvido ya está en disco: se borra también su ficha.
fn borrar_ficha(compartido: &Compartido, carpeta: &Path, huella: &Huella) {
    if cerrojo(&compartido.vista).fichas.remove(huella).is_some() {
        compartido.sin_guardar.store(true, Ordering::Relaxed);
        compartido.guardar_fichas(carpeta);
    }
}

/// Cambia los ajustes de un celular, conectado o no.
fn ajustar(vista: &mut Vista, mezcla: &Mezcla, huella: Huella, pedida: Voz, campos: Campos) -> bool {
    if !vista.conocidos.contains(&huella) {
        return false;
    }
    let de_la_mezcla = vista.huella == Some(huella);
    let ficha = vista.fichas.entry(huella).or_default();
    // Del conectado manda la mezcla: el celular puede estar pidiendo a la vez.
    ficha.voz = if de_la_mezcla { mezcla.ajustar(pedida, campos) } else { ficha.voz.aplicar(pedida, campos) };
    true
}

/// De 1 (entrecortada) a 3 (buena) según lo que sonó y lo que faltó.
pub fn calidad(sonadas: u64, fallos: u64) -> u8 {
    if sonadas + fallos == 0 {
        return 1;
    }
    match fallos * 100 / (sonadas + fallos).max(1) {
        0 => 3,
        1..=4 => 2,
        _ => 1,
    }
}

pub enum Orden {
    Modo(Modo),
    /// Crear un código de emparejamiento nuevo.
    Invitar,
    /// Cerrar el aviso de recién emparejado o el código.
    Entendido,
    Olvidar(Huella),
    /// Cambiar los `Campos` de los ajustes de voz de un celular.
    Ajustar(Huella, Voz, Campos),
    /// Ponerle a un celular el nombre que la persona quiera; vacío, el suyo.
    Renombrar(Huella, String),
    Salir,
}

#[derive(Default, Clone)]
pub struct Opciones {
    pub salida: Option<String>,
    pub ip: Option<IpAddr>,
    /// Donde viven la clave y la lista de confianza.
    pub carpeta: PathBuf,
}

/// Lo que avisa hacia fuera: que la vista cambió, o algo que contar.
pub struct Oyente {
    pub cambio: Box<dyn Fn() + Send + Sync>,
    pub decir: Box<dyn Fn(String) + Send + Sync>,
}

struct Compartido {
    vista: Mutex<Vista>,
    oyente: Oyente,
    /// Las fichas cambiaron y aún no están en disco.
    sin_guardar: AtomicBool,
}

impl Compartido {
    /// El disco se toca de vez en cuando y sin el cerrojo: ni el dibujo ni el
    /// sonido lo esperan.
    fn guardar_fichas(&self, carpeta: &Path) {
        if self.sin_guardar.swap(false, Ordering::Relaxed) {
            let fichas = cerrojo(&self.vista).fichas.clone();
            // Si no se pudo, se reintenta la próxima vez.
            if fichas::guardar(carpeta, &fichas).is_err() {
                self.sin_guardar.store(true, Ordering::Relaxed);
            }
        }
    }

    fn cambiar(&self, como: impl FnOnce(&mut Vista)) {
        como(&mut cerrojo(&self.vista));
        (self.oyente.cambio)();
    }

    fn decir(&self, linea: impl Into<String>) {
        (self.oyente.decir)(linea.into());
    }

    /// Pone una señal de la vista y avisa solo si de verdad cambió.
    fn marcar(&self, cual: fn(&mut Vista) -> &mut bool, valor: bool) {
        let antes = std::mem::replace(cual(&mut cerrojo(&self.vista)), valor);
        if antes != valor {
            (self.oyente.cambio)();
        }
    }
}

pub struct Motor {
    compartido: Arc<Compartido>,
    ordenes: mpsc::UnboundedSender<Orden>,
    pub mezcla: Arc<Mezcla>,
    hilo: Option<thread::JoinHandle<()>>,
}

impl Motor {
    /// Vuelve cuando la PC ya escucha y suena, o con el motivo si no se pudo.
    pub fn arrancar(opciones: Opciones, oyente: Oyente) -> Result<Motor, String> {
        let compartido = Arc::new(Compartido { vista: Mutex::default(), oyente, sin_guardar: AtomicBool::new(false) });
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let (ordenes, recibe) = mpsc::unbounded_channel();
        let (listo, arranque) = std::sync::mpsc::channel();
        let (suyo, suya) = (compartido.clone(), mezcla.clone());
        let hilo = thread::spawn(move || {
            let resultado = prioridad::entorno()
                .map_err(|e| e.to_string())
                .and_then(|entorno| {
                    entorno.block_on(correr(opciones, suyo, suya, recibe, &listo)).map_err(|e| e.to_string())
                });
            if let Err(e) = resultado {
                let _ = listo.send(Err(e));
            }
        });
        arranque.recv().map_err(|_| "no arrancó".to_string())??;
        Ok(Motor { compartido, ordenes, mezcla, hilo: Some(hilo) })
    }

    pub fn vista(&self) -> Vista {
        cerrojo(&self.compartido.vista).clone()
    }

    pub fn ordenar(&self, orden: Orden) {
        // Si el motor ya salió, no queda a quién ordenar.
        let _ = self.ordenes.send(orden);
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        self.ordenar(Orden::Salir);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

/// El servidor abierto y quien lo atiende.
struct Escucha {
    servidor: Arc<Servidor>,
    tarea: JoinHandle<()>,
}

impl Escucha {
    fn abrir(
        carpeta: &std::path::Path,
        ip: IpAddr,
        mezcla: &Arc<Mezcla>,
        compartido: &Arc<Compartido>,
    ) -> Result<Escucha, Box<dyn Error>> {
        let identidad = clave::cargar_o_crear(carpeta)?;
        let mut confianza = confianza(carpeta).map_err(|e| match e {
            enlace::Error::EnUso => "ya hay un RustWaves abierto".into(),
            otro => Box::<dyn Error>::from(otro),
        })?;
        // Antes de escuchar: lo olvidado no vuelve porque el disco no lo sepa.
        for huella in &cerrojo(&compartido.vista).sin_olvidar {
            let _ = confianza.olvidar(huella);
        }
        let direccion = SocketAddr::new(ip, PUERTO);
        let servidor = Arc::new(Servidor::abrir(identidad, confianza, direccion).map_err(sin_puerto)?);
        let suyo = compartido.clone();
        let sonido = mezcla.clone();
        let lista = servidor.clone();
        let tarea = tokio::spawn(atender(servidor.clone(), mezcla.clone(), move |aviso| {
            match &aviso {
                Aviso::Conectado(h, _) => suyo.decir(format!("Conectado: {h}")),
                Aviso::Desconectado(h, _) => suyo.decir(format!("Se desconectó: {h}")),
                Aviso::NoSeGuardo(e) => suyo.decir(format!("No se pudo guardar el emparejamiento: {e}")),
                Aviso::Celular(..) | Aviso::Microfono(..) | Aviso::Voz(_) | Aviso::SinNoticias => {}
            }
            // Uno que se olvidó mientras entraba ya no cuenta.
            if let Aviso::Conectado(huella, _) = &aviso
                && !lista.conocidos().contains(huella)
            {
                return;
            }
            // El latido repite lo mismo: solo se avisa si algo cambió.
            let mut vista = cerrojo(&suyo.vista);
            let de = |v: &Vista| v.huella.and_then(|h| v.fichas.get(&h).cloned());
            let antes = (vista.conexion, vista.mic, vista.huella, vista.codigo_fallido);
            let usado = vista.usado.clone();
            let ficha = de(&vista);
            // La voz se relee con el cerrojo: la ventana pudo cambiarla después.
            let aviso = match aviso {
                Aviso::Voz(_) => Aviso::Voz(sonido.voz()),
                otro => otro,
            };
            vista.aplicar(&aviso);
            let ahora = de(&vista);
            // Antes de que salga la primera respuesta: los ajustes de este celular.
            if let (Aviso::Conectado(..), Some(f)) = (&aviso, &ahora) {
                sonido.fijar_voz(f.voz);
            }
            if ficha != ahora {
                suyo.sin_guardar.store(true, Ordering::Relaxed);
            }
            let cambio = ficha != ahora
                || usado != vista.usado
                || antes != (vista.conexion, vista.mic, vista.huella, vista.codigo_fallido);
            drop(vista);
            if cambio {
                (suyo.oyente.cambio)();
            }
        }));
        compartido.cambiar(|v| {
            v.direccion = Some(servidor.direccion());
            v.conocidos = servidor.conocidos();
        });
        Ok(Escucha { servidor, tarea })
    }

    /// Espera a que se suelten el puerto y el archivo de confianza.
    async fn cerrar(self) {
        self.tarea.abort();
        let _ = self.tarea.await;
    }

    fn invitar(&self, compartido: &Compartido) {
        match self.servidor.invitar() {
            Ok(i) => compartido.cambiar(|v| {
                v.invitacion = Some((i.to_texto(), Instant::now() + VIGENCIA_QR));
                (v.recien, v.codigo_fallido) = (false, None);
            }),
            Err(e) => {
                compartido.decir(format!("No se pudo crear el código: {e}"));
                compartido.cambiar(|v| (v.invitacion, v.codigo_fallido) = (None, Some(FalloCodigo::Crear)));
            }
        }
    }
}

fn abrir_salida(
    mezcla: &Arc<Mezcla>,
    nombre: &Option<String>,
    compartido: &Compartido,
) -> Result<Salida, Box<dyn Error>> {
    let habitual = match nombre {
        Some(n) => Destino::Nombrada(n.clone()),
        None => por_defecto(&salidas()?),
    };
    // Si la salida la eligió la persona, no se le reclama el cable.
    let cable = nombre.is_some() || matches!(&habitual, Destino::Nombrada(n) if n == CABLE);
    compartido.cambiar(|v| v.cable = cable);
    mezcla.fijar_cable(cable);
    // Probar es oírse en los altavoces de la propia PC.
    let destino = if mezcla.modo() == Modo::Prueba { Destino::Altavoz } else { habitual };
    abrir(mezcla, destino, None)
}

/// Cambia de salida: se cierra la anterior antes de abrir la otra. Si falla,
/// el reloj del motor lo reintenta y lo cuenta.
fn reabrir(salida: &mut Option<Salida>, mezcla: &Arc<Mezcla>, nombre: &Option<String>, compartido: &Compartido) {
    drop(salida.take());
    *salida = abrir_salida(mezcla, nombre, compartido).ok();
}

fn anunciar(escucha: &Escucha, ip_elegida: bool, compartido: &Compartido) {
    compartido.decir(format!("RustWaves escucha en {}.", escucha.servidor.direccion()));
    let privadas = direcciones_privadas();
    let varias = !ip_elegida && privadas.len() > 1;
    compartido.marcar(|v| &mut v.varias_redes, varias);
    if varias {
        let lista: Vec<String> = privadas.iter().map(ToString::to_string).collect();
        compartido.decir(format!(
            "Ojo: esta PC tiene varias redes ({}). Si el celular no llega o hay una VPN, usa --ip.",
            lista.join(", ")
        ));
    }
}

async fn correr(
    o: Opciones,
    compartido: Arc<Compartido>,
    mezcla: Arc<Mezcla>,
    mut ordenes: mpsc::UnboundedReceiver<Orden>,
    listo: &std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), Box<dyn Error>> {
    // Al iniciar Windows puede no haber red todavía: el reloj la espera.
    let mut ip = o.ip.or_else(direccion_local);
    // Antes de escuchar: el primero que entre ya encuentra sus ajustes.
    let fichas = fichas::cargar(&o.carpeta);
    compartido.cambiar(|v| v.fichas = fichas);
    let mut escucha = ip.map(|ip| Escucha::abrir(&o.carpeta, ip, &mezcla, &compartido)).transpose()?;
    let mut salida = abrir_salida(&mezcla, &o.salida, &compartido).ok();
    // Sin red la lista se puede ver y olvidar igual.
    if escucha.is_none() && let Ok(c) = confianza(&o.carpeta) {
        compartido.cambiar(|v| v.conocidos = c.lista());
    }
    compartido.marcar(|v| &mut v.sin_red, ip.is_none());
    compartido.marcar(|v| &mut v.sin_salida, salida.is_none());
    if let Some(e) = &escucha {
        anunciar(e, o.ip.is_some(), &compartido);
        if e.servidor.conocidos().is_empty() {
            e.invitar(&compartido);
        }
    }
    let _ = listo.send(Ok(()));

    let mut reloj = tokio::time::interval(Duration::from_secs(1));
    let mut antes = Estado::default();
    // Si en la vuelta anterior el micrófono ya estaba encendido.
    let mut hablaba = false;
    // Para no repetir en cada vuelta que no se pudo abrir.
    let mut dicho_salida = false;
    let mut dicho_red = false;
    // Cuándo acaba la prueba y a qué modo se vuelve.
    let mut prueba: Option<(tokio::time::Instant, Modo)> = None;
    loop {
        let fin_prueba = prueba.map(|p| p.0);
        tokio::select! {
            orden = ordenes.recv() => match (orden, &escucha) {
                (Some(Orden::Modo(modo)), _) => {
                    let previo = mezcla.modo();
                    if modo == previo {
                        continue;
                    }
                    prueba = (modo == Modo::Prueba).then(|| (tokio::time::Instant::now() + PRUEBA, previo));
                    // El cable se suelta antes: ni un bloque de la prueba llega a las aplicaciones.
                    if modo == Modo::Prueba {
                        drop(salida.take());
                    }
                    mezcla.fijar_modo(modo);
                    if modo == Modo::Prueba || previo == Modo::Prueba {
                        reabrir(&mut salida, &mezcla, &o.salida, &compartido);
                    }
                    (compartido.oyente.cambio)();
                }
                (Some(Orden::Invitar), Some(e)) => e.invitar(&compartido),
                (Some(Orden::Entendido), e) => {
                    if let Some(e) = e {
                        e.servidor.cancelar_invitacion();
                    }
                    compartido.cambiar(|v| {
                        (v.invitacion, v.recien) = (None, false);
                        (v.codigo_fallido, v.no_se_olvido) = (None, false);
                    });
                }
                (Some(Orden::Olvidar(huella)), e) => {
                    let hecho = olvidar(e.as_ref().map(|e| &*e.servidor), &o.carpeta, &huella);
                    compartido.cambiar(|v| {
                        v.no_se_olvido = hecho.is_err();
                        let Ok((conocidos, guardado)) = &hecho else { return };
                        v.conocidos.clone_from(conocidos);
                        v.sin_olvidar.retain(|h| *h != huella);
                        if guardado.is_err() {
                            v.sin_olvidar.push(huella);
                        }
                        if v.huella == Some(huella) {
                            (v.huella, v.conexion, v.mic) = (None, Conexion::Esperando, Mic::Apagado);
                        }
                    });
                    match &hecho {
                        Ok((_, Ok(()))) => {
                            borrar_ficha(&compartido, &o.carpeta, &huella);
                            compartido.decir(format!("Olvidado: {huella}"));
                        }
                        Ok((_, Err(falla))) => compartido.decir(format!(
                            "Desconectado, pero no se pudo guardar ({falla}): se reintenta."
                        )),
                        Err(falla) => compartido.decir(format!("No se pudo olvidar: {falla}")),
                    }
                }
                (Some(Orden::Ajustar(huella, pedida, campos)), _) => {
                    let mut vista = cerrojo(&compartido.vista);
                    let hecho = ajustar(&mut vista, &mezcla, huella, pedida, campos);
                    drop(vista);
                    if hecho {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        (compartido.oyente.cambio)();
                    }
                }
                (Some(Orden::Renombrar(huella, nombre)), _) => {
                    let mut vista = cerrojo(&compartido.vista);
                    let conocido = vista.conocidos.contains(&huella);
                    if conocido {
                        vista.fichas.entry(huella).or_default().apodo = fichas::apodo(&nombre);
                    }
                    drop(vista);
                    if conocido {
                        compartido.sin_guardar.store(true, Ordering::Relaxed);
                        (compartido.oyente.cambio)();
                    }
                }
                (Some(Orden::Salir) | None, e) => {
                    if let Some(e) = e {
                        // El celular apaga su micrófono al enterarse.
                        e.servidor.despedir();
                        tokio::time::sleep(DESPEDIDA).await;
                    }
                    break;
                }
                (Some(_), None) => compartido.decir("Sin red por ahora."),
            },
            _ = tokio::time::sleep_until(fin_prueba.unwrap_or_else(tokio::time::Instant::now)), if fin_prueba.is_some() => {
                if let Some((_, previo)) = prueba.take() {
                    mezcla.fijar_modo(previo);
                    reabrir(&mut salida, &mezcla, &o.salida, &compartido);
                    (compartido.oyente.cambio)();
                }
            }
            _ = reloj.tick() => {
                // Red: se reabre si la escucha murió o si la PC cambió de dirección.
                let nueva = o.ip.or_else(direccion_local);
                let muerta = escucha.as_ref().is_none_or(|e| e.tarea.is_finished());
                if let Some(nueva) = nueva.filter(|n| muerta || Some(*n) != ip) {
                    if let Some(vieja) = escucha.take() {
                        vieja.cerrar().await;
                        compartido.cambiar(|v| {
                            (v.conexion, v.mic, v.invitacion) = (Conexion::Esperando, Mic::Apagado, None);
                            v.codigo_fallido = None;
                        });
                    }
                    match Escucha::abrir(&o.carpeta, nueva, &mezcla, &compartido) {
                        Ok(e) => {
                            ip = Some(nueva);
                            dicho_red = false;
                            anunciar(&e, o.ip.is_some(), &compartido);
                            if e.servidor.conocidos().is_empty() {
                                e.invitar(&compartido);
                            }
                            escucha = Some(e);
                        }
                        Err(e) if !dicho_red => {
                            dicho_red = true;
                            compartido.decir(format!("Sin red: {e}. Se reintenta."));
                        }
                        Err(_) => {}
                    }
                }
                compartido.marcar(|v| &mut v.sin_red, nueva.is_none());
                compartido.marcar(|v| &mut v.sin_escucha, nueva.is_some() && escucha.is_none());

                // Lo que no llegó al disco se reintenta. Con un código en
                // pantalla no: olvidar lo anularía.
                let vista = cerrojo(&compartido.vista);
                let pendientes = if vista.invitacion.is_none() { vista.sin_olvidar.clone() } else { Vec::new() };
                drop(vista);
                for huella in pendientes {
                    let servidor = escucha.as_ref().map(|e| &*e.servidor);
                    if matches!(olvidar(servidor, &o.carpeta, &huella), Ok((_, Ok(())))) {
                        borrar_ficha(&compartido, &o.carpeta, &huella);
                        compartido.cambiar(|v| v.sin_olvidar.retain(|h| *h != huella));
                        compartido.decir("Olvido guardado.");
                    }
                }
                compartido.guardar_fichas(&o.carpeta);

                if mezcla.salida_rota.swap(false, Ordering::Relaxed) {
                    if let Some(fallo) = cerrojo(&mezcla.fallo_salida).take() {
                        compartido.decir(format!("Falló la salida de sonido: {fallo}"));
                    }
                    salida = None;
                }
                if salida.is_none() {
                    match abrir_salida(&mezcla, &o.salida, &compartido) {
                        Ok(abierta) => {
                            salida = Some(abierta);
                            dicho_salida = false;
                            compartido.decir("Salida de sonido abierta.");
                        }
                        Err(e) if !dicho_salida => {
                            dicho_salida = true;
                            compartido.decir(format!("Sin salida de sonido: {e}. Se reintenta."));
                        }
                        Err(_) => {}
                    }
                }
                compartido.marcar(|v| &mut v.sin_salida, salida.is_none());

                let ahora = mezcla.estado();
                let vista = cerrojo(&compartido.vista);
                let (conexion, mic) = (vista.conexion, vista.mic);
                drop(vista);
                let senal = match (conexion, mic) {
                    // Recién encendido no hay un segundo entero que medir.
                    (Conexion::Conectado, Mic::Encendido) if hablaba => calidad(
                        ahora.sonadas - antes.sonadas,
                        ahora.perdidas - antes.perdidas + ahora.vacios - antes.vacios,
                    ),
                    (Conexion::Conectado, _) => 3,
                    _ => 0,
                };
                hablaba = conexion == Conexion::Conectado && mic == Mic::Encendido;
                antes = ahora;
                if senal != mezcla.senal() {
                    mezcla.fijar_senal(senal);
                    (compartido.oyente.cambio)();
                }
            }
        }
    }
    compartido.guardar_fichas(&o.carpeta);
    mezcla.fin.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::identidad::Identidad;

    fn huella() -> Huella {
        Identidad::nueva().unwrap().huella()
    }

    #[test]
    fn entrar_con_el_codigo_lo_cierra_y_reconectar_no() {
        let conocido = huella();
        let mut v = Vista {
            conocidos: vec![conocido],
            invitacion: Some(("qr".into(), Instant::now())),
            ..Vista::default()
        };
        v.aplicar(&Aviso::Conectado(conocido, false));
        assert!(v.invitacion.is_some() && !v.recien);
        // También si ese celular ya se conocía: el código ya se gastó.
        v.aplicar(&Aviso::Conectado(conocido, true));
        assert!(v.invitacion.is_none() && v.recien);
        assert_eq!(v.conocidos.len(), 1);
    }

    #[test]
    fn despedirse_no_es_perder_la_senal() {
        let h = huella();
        let mut v = Vista::default();
        v.aplicar(&Aviso::Conectado(h, false));
        v.aplicar(&Aviso::Celular(Mic::Encendido, "SM".into()));
        assert_eq!((v.conexion, v.mic), (Conexion::Conectado, Mic::Encendido));
        assert_eq!(v.fichas[&h].nombre, "SM");
        v.aplicar(&Aviso::SinNoticias);
        assert_eq!(v.conexion, Conexion::Perdida);
        // Un latido sin nombre no borra el que ya se sabía.
        v.aplicar(&Aviso::Celular(Mic::Llamada, String::new()));
        assert_eq!((v.conexion, v.fichas[&h].nombre.as_str()), (Conexion::Conectado, "SM"));
        v.aplicar(&Aviso::Desconectado(h, Corte::Adios));
        assert_eq!((v.conexion, v.mic), (Conexion::Fuera, Mic::Apagado));
        v.aplicar(&Aviso::Desconectado(h, Corte::Otro));
        assert_eq!(v.conexion, Conexion::Perdida);
    }

    #[test]
    fn el_microfono_se_olvida_al_cambiar_de_sesion() {
        let h = huella();
        let mut v = Vista::default();
        let buds = Aviso::Microfono(Clase::Bluetooth, false, "Buds".into());
        // De un celular que no está no queda nada.
        v.aplicar(&buds);
        assert_eq!(v.usado, None);
        v.aplicar(&Aviso::Conectado(h, false));
        v.aplicar(&buds);
        assert_eq!(v.usado, Some((Clase::Bluetooth, false, "Buds".into())));
        v.aplicar(&Aviso::Desconectado(h, Corte::Adios));
        assert_eq!(v.usado, None);
        v.aplicar(&buds);
        v.aplicar(&Aviso::Conectado(h, false));
        assert_eq!(v.usado, None);
    }

    #[test]
    fn un_emparejamiento_sin_guardar_se_ve_hasta_que_entra_otro() {
        let mut v = Vista { invitacion: Some(("qr".into(), Instant::now())), ..Vista::default() };
        v.aplicar(&Aviso::NoSeGuardo(enlace::Error::EnUso));
        assert_eq!(v.codigo_fallido, Some(FalloCodigo::Guardar));
        assert!(v.invitacion.is_none(), "el código gastado no vuelve");
        v.aplicar(&Aviso::Conectado(huella(), false));
        assert_eq!(v.codigo_fallido, None);
    }

    #[test]
    fn emparejar_de_nuevo_anula_el_olvido_pendiente_y_un_olvidado_no_se_ve() {
        let h = huella();
        let mut v = Vista { sin_olvidar: vec![h], ..Vista::default() };
        v.aplicar(&Aviso::Celular(Mic::Encendido, "tarde".into()));
        v.aplicar(&Aviso::Voz(Voz::default()));
        assert_eq!((v.conexion, v.fichas.len()), (Conexion::Esperando, 0));
        v.aplicar(&Aviso::Conectado(h, true));
        assert!(v.sin_olvidar.is_empty());
        v.aplicar(&Aviso::Celular(Mic::Apagado, "  ".into()));
        assert_eq!(v.nombre_de(&h), "Android");
    }

    #[test]
    fn cada_celular_tiene_sus_ajustes_y_un_desconocido_ninguno() {
        use enlace::voz::{VOLUMEN, Voz};

        let (conectado, otro) = (Huella([1; 32]), Huella([2; 32]));
        let mezcla = Mezcla::nueva(Duration::ZERO);
        let mut v = Vista { conocidos: vec![conectado, otro], ..Vista::default() };
        v.aplicar(&Aviso::Conectado(conectado, true));
        assert!(v.fichas[&conectado].emparejado.is_some());
        let alto = Voz { volumen: 90, ..Voz::default() };
        // El del otro no toca lo que está sonando.
        assert!(ajustar(&mut v, &mezcla, otro, alto, VOLUMEN));
        assert_eq!((v.fichas[&otro].voz.volumen, mezcla.voz().volumen), (90, 50));
        assert!(ajustar(&mut v, &mezcla, conectado, alto, VOLUMEN));
        assert_eq!((v.fichas[&conectado].voz.volumen, mezcla.voz().volumen), (90, 90));
        assert!(!ajustar(&mut v, &mezcla, Huella([3; 32]), alto, VOLUMEN));
        assert_eq!(v.fichas.len(), 2);
    }

    #[test]
    fn olvidar_sin_escucha_distingue_lo_hecho_de_lo_que_no() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-olvidar-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let (a, b) = (Huella([1; 32]), Huella([2; 32]));
        let mut c = confianza(&carpeta).unwrap();
        c.recordar(a).unwrap();
        c.recordar(b).unwrap();
        // Con la lista tomada por otro no se olvida nada.
        assert!(olvidar(None, &carpeta, &a).is_err());
        drop(c);
        // Si el disco no deja escribir, se dice.
        std::fs::create_dir(carpeta.join("confianza.tmp")).unwrap();
        let (quedan, guardado) = olvidar(None, &carpeta, &a).unwrap();
        assert!(quedan == [b] && guardado.is_err());
        assert_eq!(confianza(&carpeta).unwrap().lista(), [a, b]);
        std::fs::remove_dir(carpeta.join("confianza.tmp")).unwrap();
        assert!(olvidar(None, &carpeta, &a).unwrap().1.is_ok());
        assert_eq!(confianza(&carpeta).unwrap().lista(), [b]);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn el_puerto_ocupado_se_dice_como_otra_copia_abierta() {
        let ocupado = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let fallo = std::net::UdpSocket::bind(ocupado.local_addr().unwrap()).unwrap_err();
        assert_eq!(sin_puerto(enlace::Error::Disco(fallo)).to_string(), "ya hay un RustWaves abierto");
    }

    #[test]
    fn la_senal_baja_con_los_fallos() {
        assert_eq!(calidad(100, 0), 3);
        assert_eq!(calidad(98, 2), 2);
        assert_eq!(calidad(90, 10), 1);
        assert_eq!(calidad(0, 100), 1);
        // Con el micrófono encendido, que no suene nada no es buena señal.
        assert_eq!(calidad(0, 0), 1);
    }
}
