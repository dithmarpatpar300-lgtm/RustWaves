//! Acepta al celular emparejado, mete lo que manda en el colchón, le cuenta
//! qué hace la PC con su voz y le manda el sonido de la PC si se lo piden.

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use audio::MAX_CARGA;
use audio::bandas::Bandas;
use audio::codec::CodificadorMusica;
use audio::colchon::Colchon;
use audio::trama::Trama;
use enlace::Error;
use enlace::aparatos::Bateria;
use enlace::estado::{
    App, CAP_BATERIAS, CAP_CONTROL, CAP_ENVIAR, CAP_MEJORAS, CAP_MUSICA_A_PC, CAP_PARLANTE, CAP_POR_APP, CAP_VOLUMEN, Clase,
    Equipo, Mensaje, Mic, SILENCIO, es_posterior,
};
use enlace::identidad::Huella;
use enlace::sesion::{Corte, Servidor, Sesion};
use enlace::voz::Voz;
use novedad::Version;
use tokio::task::JoinHandle;

use crate::captura::{Capturar, Entrega, Fuente, Guardia};
use crate::mando::{Mando, Salida};
use crate::manejada::Turno;
use crate::{Mezcla, cerrojo};

/// Cada cuánto se repite lo que la PC cuenta de sí: un aviso se puede perder.
const PROPIA: Duration = Duration::from_secs(10);
const ENTRE_SESIONES: Duration = Duration::from_millis(500);
/// Cada cuánto se mira si hay algo nuevo que contarle al celular.
const REVISION: Duration = Duration::from_millis(100);
/// Si la captura muere dos veces en este tiempo, no se reabre más.
const REPETIDA: Duration = Duration::from_secs(10);
/// Lo más seguido que se cambia de apps: cada cambio recorre el mezclador.
const ENTRE_ELECCIONES: Duration = Duration::from_millis(100);
/// Sin su «Equipo» este tiempo, el celular es de una versión de antes.
const SIN_EQUIPO: Duration = Duration::from_secs(3);

pub enum Aviso {
    /// Con `true` si acaba de entrar canjeando el código.
    Conectado(Huella, bool),
    Desconectado(Huella, Corte),
    /// Lo que el celular dice de su micrófono y cómo se llama.
    Celular(Mic, String),
    /// Qué versión corre el celular y qué sabe; `None` si es 0.4.0 o anterior.
    Equipo(Option<Equipo>),
    /// Con qué micrófono escucha, si está de respaldo y cómo se llama.
    Microfono(Clase, bool, String),
    /// El celular cambió sus ajustes de voz: así quedaron.
    Voz(Voz),
    /// Si se le está mandando al celular el sonido de la PC y si él ha dicho
    /// que lo oye (con la app en segundo plano Android no le deja empezar).
    Parlante(bool, bool),
    /// Las baterías del celular y de sus aparatos; la suya puede faltar.
    Baterias(Vec<Bateria>),
    /// Lo que el celular dice de su música: si la manda, de qué (vacío, de
    /// todo) y qué app no se deja copiar (vacío, no se sabe cuál).
    Envio { enviando: bool, fuente: String, negada: Option<String> },
    /// Se pidió, pero no se pudo capturar el sonido de la PC.
    SinCaptura(String),
    /// La sesión sigue abierta, pero hace rato que no se oye nada.
    SinNoticias,
    /// El emparejamiento era válido pero no se pudo guardar.
    NoSeGuardo(Error),
}

/// Atiende un celular a la vez: el que llega reemplaza al anterior. Termina
/// cuando el servidor se cierra o la red falla. `avisar` no debe esperar: se
/// llama desde la tarea que recibe.
pub async fn atender(
    servidor: Arc<Servidor>,
    mezcla: Arc<Mezcla>,
    capturar: Option<Capturar>,
    avisar: impl Fn(Aviso) + Send + Sync + 'static,
) {
    let avisar = Arc::new(avisar);
    let mut actual: Option<(Arc<Sesion>, tokio::task::JoinHandle<()>)> = None;
    let mut ultimo: Option<Instant> = None;
    loop {
        let sesion = match servidor.aceptar().await {
            Ok(sesion) => sesion,
            Err(e @ Error::Disco(_)) => {
                avisar(Aviso::NoSeGuardo(e));
                continue;
            }
            Err(_) => break,
        };
        // Dos celulares que se turnan sin parar no deben ocupar toda la PC.
        if let Some(antes) = ultimo {
            tokio::time::sleep(ENTRE_SESIONES.saturating_sub(antes.elapsed())).await;
        }
        ultimo = Some(Instant::now());
        if let Some((vieja, anterior)) = actual.take() {
            // Una suya que llega tarde no lo deja fuera: es un corte del que vuelve solo.
            if vieja.par() == sesion.par() { vieja.cerrar() } else { vieja.reemplazar() }
            anterior.abort();
            // Que no meta nada en el colchón nuevo ni avise después.
            let _ = anterior.await;
        }
        // Cada sesión cuenta sus tramas desde cero y empieza sin mandar sonido.
        *cerrojo(&mezcla.colchon) = Colchon::nuevo();
        mezcla.fijar_parlante(false);
        mezcla.reiniciar_musica();
        let (mezcla, avisar) = (mezcla.clone(), avisar.clone());
        let sesion = Arc::new(sesion);
        let suya = sesion.clone();
        let tarea = tokio::spawn(async move { conversar(suya, mezcla, capturar, &*avisar).await });
        actual = Some((sesion, tarea));
    }
}

/// Lo que recibe la captura: cada trozo sale ya comprimido hacia el celular.
fn hacia(sesion: Arc<Sesion>, mezcla: Arc<Mezcla>, seq: Arc<AtomicU32>) -> Result<Entrega, String> {
    let mut codificador = CodificadorMusica::nuevo().map_err(|e| e.to_string())?;
    // Lo que el celular admite.
    let mut carga = [0u8; MAX_CARGA];
    let mut bandas = Bandas::default();
    Ok(Box::new(move |pcm, apps| {
        let uno = pcm.as_chunks::<2>().0.iter().map(|[i, d]| (f32::from(*i) + f32::from(*d)) / 65_536.0);
        let niveles = bandas.medir(uno);
        mezcla.anotar_ondas(niveles, bandas.ritmos(), apps);
        let Ok(n) = codificador.codificar_en(pcm, &mut carga) else { return };
        let cabecera = Trama::cabecera_musica(seq.fetch_add(1, Ordering::Relaxed));
        // Si no sale, ese trozo se pierde y el celular lo disimula.
        let _ = sesion.enviar([&cabecera[..], &carga[..n]].concat().into());
    }))
}

/// El sonido de la PC hacia el celular de esta sesión.
struct Parlante {
    sesion: Arc<Sesion>,
    capturar: Option<Capturar>,
    guardia: Option<Guardia>,
    /// La cuenta de tramas sigue aunque se pare y se vuelva a empezar.
    seq: Arc<AtomicU32>,
    /// El último pedido del celular aplicado, y si era para oír.
    visto: u16,
    lo_pide: bool,
    /// El último `Callar` del celular aplicado, y lo último que se le dijo de
    /// los altavoces.
    callar_visto: u16,
    solo_dicho: bool,
    /// Qué se le pidió capturar a la que está abierta o abriéndose.
    fuente: Fuente,
    /// El último `Elegir` aplicado y cuándo, y las apps que se le dijeron.
    elegir_visto: u16,
    elegido: Option<Instant>,
    /// Cuándo murió sola la captura por última vez.
    cortada: Option<Instant>,
    apps_dichas: (bool, Vec<App>),
    /// Lo último que se avisó hacia fuera.
    dicho: (bool, bool),
    /// El celular dejó de dar señales: no se captura hasta que vuelva.
    callado: bool,
    /// La captura que Windows está abriendo, fuera del hilo que recibe la voz.
    abriendo: Option<JoinHandle<Result<Guardia, String>>>,
}

impl Parlante {
    /// Una PC que no sabe capturar no dice nada, y el celular no lo ofrece.
    /// Tampoco se contesta mientras se abre la captura ni con el celular
    /// callado: un «no suena» le apagaría el parlante.
    fn contar(&mut self, mezcla: &Mezcla) {
        if self.capturar.is_some() && self.abriendo.is_none() && !self.callado {
            let aviso = Mensaje::Parlante { suena: self.guardia.is_some(), visto: self.visto };
            let _ = self.sesion.enviar(aviso.codificar().into());
            self.solo_dicho = mezcla.solo_celular();
            let aviso = Mensaje::Altavoces { solo_celular: self.solo_dicho, visto: self.callar_visto };
            let _ = self.sesion.enviar(aviso.codificar().into());
            self.apps_dichas = apps(mezcla);
            let (por_app, lista) = self.apps_dichas.clone();
            let aviso = Mensaje::Apps { visto: self.elegir_visto, por_app, apps: lista };
            let _ = self.sesion.enviar(aviso.codificar().into());
        }
    }

    /// Si hay algo nuevo que contarle que no cambie la captura.
    fn atrasado(&self, mezcla: &Mezcla) -> bool {
        mezcla.solo_celular() != self.solo_dicho || apps(mezcla) != self.apps_dichas
    }

    /// Abre o suelta la captura según lo que se quiera; `true` si algo cambió.
    fn seguir(&mut self, mezcla: &Arc<Mezcla>, avisar: &impl Fn(Aviso)) -> bool {
        // La que murió sola se reabre; si vuelve a morir, se apaga el parlante,
        // y con eso Windows y las apps vuelven a oírse en la PC.
        let rota = self.guardia.as_ref().is_some_and(|g| g.caida());
        if rota {
            self.guardia = None;
            if self.cortada.replace(Instant::now()).is_some_and(|t| t.elapsed() < REPETIDA) {
                self.cortada = None;
                mezcla.fijar_parlante(false);
                avisar(Aviso::SinCaptura("la captura se cortó dos veces".into()));
            }
        }
        let cambio = self.abrir_o_soltar(mezcla) || rota;
        // Mientras se reabre por un cambio de apps sigue sonando: si no, las
        // apps recuperarían su volumen y volvería a cambiar.
        let reabriendo = self.abriendo.is_some() && self.dicho.0 && mezcla.parlante() && !self.callado;
        let suena = self.guardia.is_some() || reabriendo;
        if (suena, suena && self.lo_pide) != self.dicho {
            self.dicho = (suena, suena && self.lo_pide);
            avisar(Aviso::Parlante(self.dicho.0, self.dicho.1));
        }
        cambio
    }

    /// Manda a abrir la captura, o la suelta; `true` si se soltó.
    fn abrir_o_soltar(&mut self, mezcla: &Arc<Mezcla>) -> bool {
        let Some(capturar) = self.capturar else { return false };
        if !mezcla.parlante() {
            // La próxima vez el celular tendrá que volver a decir que lo oye.
            self.lo_pide = false;
        }
        if !mezcla.parlante() || self.callado {
            return self.guardia.take().is_some();
        }
        // Cambió qué se manda: se suelta y se abre de nuevo.
        if self.abriendo.is_none() && self.fuente != mezcla.fuente() {
            self.guardia = None;
        }
        if self.guardia.is_none() && self.abriendo.is_none() {
            let (sesion, mezcla, seq) = (self.sesion.clone(), mezcla.clone(), self.seq.clone());
            self.fuente = mezcla.fuente();
            let fuente = self.fuente.clone();
            let abrir = move || hacia(sesion, mezcla, seq).and_then(|entrega| capturar(&fuente, entrega));
            self.abriendo = Some(tokio::task::spawn_blocking(abrir));
        }
        false
    }

    /// Lo que contestó Windows. Si entretanto dejó de quererse, se suelta.
    fn abierta(&mut self, captura: Result<Guardia, String>, mezcla: &Arc<Mezcla>, avisar: &impl Fn(Aviso)) {
        self.abriendo = None;
        match captura {
            Ok(guardia) => {
                // La que no abrió quedaría muda en los dos lados: vuelve a la PC.
                for &id in guardia.sin_abrir() {
                    mezcla.elegir_app(id, false);
                }
                self.guardia = (mezcla.parlante() && !self.callado).then_some(guardia);
            }
            Err(motivo) => {
                mezcla.fijar_parlante(false);
                avisar(Aviso::SinCaptura(motivo));
            }
        }
        self.seguir(mezcla, avisar);
        self.contar(mezcla);
    }
}

/// El aviso con lo que se leyó de la batería de esta PC. Sin ella no se manda
/// nada, salvo que ya se le hubiera dicho: entonces, una vez, que no hay.
fn de_mi_bateria(leida: Option<(u8, bool)>, dicha: &mut bool) -> Option<Mensaje> {
    let antes = std::mem::replace(dicha, leida.is_some());
    let propia = leida.map(|(carga, cargando)| Bateria::propia(carga, cargando));
    (propia.is_some() || antes).then(|| Mensaje::Baterias(propia.into_iter().collect()))
}

/// Si ese celular sabe leer las baterías que se le manden.
fn lee_baterias(equipo: Option<Option<Equipo>>) -> bool {
    equipo.flatten().is_some_and(|e| e.capacidades & CAP_BATERIAS != 0)
}

/// Lo que el celular tiene que saber de «Por app».
fn apps(mezcla: &Mezcla) -> (bool, Vec<App>) {
    (mezcla.por_app(), mezcla.lista_de_apps().into_iter().map(|(app, _)| app).collect())
}

async fn conversar(
    sesion: Arc<Sesion>,
    mezcla: Arc<Mezcla>,
    capturar: Option<Capturar>,
    avisar: &(impl Fn(Aviso) + Send + Sync),
) {
    let mut parlante = Parlante {
        sesion: sesion.clone(),
        capturar,
        guardia: None,
        seq: Arc::default(),
        visto: 0,
        lo_pide: false,
        callar_visto: 0,
        solo_dicho: false,
        fuente: Fuente::Todo,
        elegir_visto: 0,
        elegido: None,
        cortada: None,
        apps_dichas: (false, Vec::new()),
        dicho: (false, false),
        callado: false,
        abriendo: None,
    };
    let par = sesion.par();
    // La música de este celular, manejada desde aquí. Se va con esta tarea,
    // también si se corta a medias.
    let manejada = Turno::nuevo(mezcla.clone());
    avisar(Aviso::Conectado(par, sesion.por_codigo()));
    // Ya se sabe si se recibe de él. Al soltarse con esta tarea, lo que fuera
    // por esta conexión queda cortado.
    let mut lleva_envios = pin!(mezcla.traspaso.envios.llevar(&sesion));
    // Al soltarse, también si esta tarea se corta, no queda nada abierto.
    let mut mando = Mando::nuevo(Salida::nueva(sesion.clone(), mezcla.clone(), capturar), mezcla.clone(), par);
    let novedades = mando.aviso.clone();
    // Lo que, si cambia, se cuenta sin esperar al latido.
    let ahora = || (mezcla.modo(), mezcla.escucha(), mezcla.voz(), mezcla.recibe(), mezcla.volumen_musica());
    // El último pedido de ajustes y el último de volumen aplicados en esta
    // sesión: la siguiente empieza de cero.
    let (mut visto, mut volumen_visto) = (0, 0);
    // Qué es este programa: el parlante solo si sabe capturar. Recibir la
    // música del celular, que él mueva su volumen y mejorar la voz lo sabe siempre. Que la
    // controlen, solo en Windows.
    let capacidades = CAP_MUSICA_A_PC
        | CAP_VOLUMEN
        | CAP_MEJORAS
        | CAP_BATERIAS
        | if mezcla.traspaso.se_ve() { CAP_ENVIAR } else { 0 }
        | if capturar.is_some() { CAP_PARLANTE | CAP_POR_APP } else { 0 }
        | if cfg!(windows) { CAP_CONTROL } else { 0 };
    let soy = Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: 0 }).codificar();
    // Lo que se avisó del celular. Si al rato de conectar no dijo nada de sí,
    // es de antes; un aviso suyo que se pierda no lo parece.
    let (desde, mut su_equipo) = (Instant::now(), None::<Option<Equipo>>);
    let contar = |visto, volumen_visto, su_equipo: Option<Option<Equipo>>| {
        let _ = sesion.enviar(soy.clone().into());
        let dicho @ (modo, escucha, voz, (sonando, parar), volumen) = ahora();
        // Hasta la 0.4.0, que no dice qué es, un aviso con algo de más se tira entero.
        let sabe = su_equipo.flatten().is_some();
        let suya = if sabe { voz } else { Voz { limpiar: false, lejos: false, ..voz } };
        let aviso = Mensaje::Pc { modo, senal: mezcla.senal(), escucha, visto, voz: Some(suya) };
        // Si no sale, el siguiente aviso lo repite.
        let _ = sesion.enviar(aviso.codificar().into());
        let aviso = Mensaje::Recibe { sonando, parar, volumen: Some((volumen, volumen_visto)) };
        let _ = sesion.enviar(aviso.codificar().into());
        dicho
    };
    let mut dicho = contar(visto, volumen_visto, su_equipo);
    // El primero sale enseguida. Un celular de antes no lo conoce y lo ignora.
    let mut propia = tokio::time::interval(PROPIA);
    let mut oido = Instant::now();
    let mut revision = tokio::time::interval(REVISION);
    // La batería de esta PC se lee fuera del hilo que recibe la voz.
    let leer = mezcla.lector_de_bateria();
    let mut leyendo: Option<JoinHandle<Option<(u8, bool)>>> = None;
    let mut bateria_dicha = false;
    // Fuera del `select!`: dentro empezaría de nuevo en cada vuelta.
    let mut llevar = pin!(manejada.llevar(&sesion));
    loop {
        tokio::select! {
            datos = sesion.recibir() => {
                let Ok(datos) = datos else { break };
                if let Ok(trama) = Trama::leer(&datos) {
                    mezcla.meter_voz(trama);
                } else if let Ok(trama) = Trama::leer_musica(&datos) {
                    cerrojo(&mezcla.colchon_musica).meter(trama, mezcla.inicio.elapsed());
                } else if let Some(Mensaje::Envio { enviando, fuente, negada, .. }) = Mensaje::leer(&datos) {
                    // Solo al empezar: si después la persona enciende el parlante
                    // en la PC, no se le apaga (el celular deja de enviar al verlo).
                    if !mezcla.fijar_llega_musica(enviando) && enviando {
                        mezcla.fijar_parlante(false);
                    }
                    avisar(Aviso::Envio { enviando, fuente, negada });
                } else if let Some(Mensaje::Celular { mic, pedido, nombre }) = Mensaje::leer(&datos) {
                    oido = Instant::now();
                    if std::mem::replace(&mut parlante.callado, false) {
                        manejada.presente(true);
                    }
                    avisar(Aviso::Celular(mic, nombre));
                    // Lo soltado mientras callaba se retoma.
                    parlante.seguir(&mezcla, avisar);
                    // Cada pedido se aplica una vez, aunque llegue repetido.
                    if let Some(p) = pedido.filter(|p| es_posterior(p.n, visto)) {
                        visto = p.n;
                        avisar(Aviso::Voz(mezcla.ajustar(p.voz, p.campos)));
                    }
                    // Se contesta cada aviso: el celular marca el ritmo.
                    dicho = contar(visto, volumen_visto, su_equipo);
                    parlante.contar(&mezcla);
                    if let Some(mirar) = manejada.latido() {
                        let _ = sesion.enviar(mirar.codificar().into());
                    }
                    if su_equipo.is_none() && desde.elapsed() >= SIN_EQUIPO {
                        su_equipo = Some(None);
                        manejada.equipo(None);
                        mezcla.traspaso.equipo(None);
                        avisar(Aviso::Equipo(None));
                    }
                } else if let Some(Mensaje::Mejorar(p)) = Mensaje::leer(&datos) {
                    // El mismo pedido por otro camino: la cuenta es una sola.
                    if es_posterior(p.n, visto) {
                        visto = p.n;
                        avisar(Aviso::Voz(mezcla.ajustar(p.voz, p.campos)));
                    }
                    // Se contesta también el repetido: así deja de repetirlo.
                    dicho = contar(visto, volumen_visto, su_equipo);
                } else if let Some(Mensaje::Equipo(equipo)) = Mensaje::leer(&datos) {
                    if su_equipo != Some(Some(equipo)) {
                        su_equipo = Some(Some(equipo));
                        manejada.equipo(Some(equipo));
                        mezcla.traspaso.equipo(Some(equipo));
                        avisar(Aviso::Equipo(Some(equipo)));
                        // La primera sale sin esperar a la siguiente vuelta.
                        if lee_baterias(su_equipo) {
                            leyendo.get_or_insert_with(|| tokio::task::spawn_blocking(leer));
                        }
                    }
                } else if let Some(Mensaje::Baterias(baterias)) = Mensaje::leer(&datos) {
                    avisar(Aviso::Baterias(baterias));
                } else if let Some(Mensaje::Callar { n, quiere }) = Mensaje::leer(&datos) {
                    if es_posterior(n, parlante.callar_visto) {
                        parlante.callar_visto = n;
                        mezcla.fijar_solo_celular(quiere);
                    }
                    // También el repetido: así deja de repetirlo.
                    parlante.contar(&mezcla);
                } else if let Some(Mensaje::Elegir { n, por_app, ids }) = Mensaje::leer(&datos) {
                    let pronto = parlante.elegido.is_some_and(|t| t.elapsed() < ENTRE_ELECCIONES);
                    if es_posterior(n, parlante.elegir_visto) && !pronto {
                        (parlante.elegir_visto, parlante.elegido) = (n, Some(Instant::now()));
                        mezcla.elegir(por_app, &ids);
                    }
                    parlante.seguir(&mezcla, avisar);
                    parlante.contar(&mezcla);
                } else if let Some(Mensaje::Oir { n, quiere }) = Mensaje::leer(&datos) {
                    if es_posterior(n, parlante.visto) {
                        (parlante.visto, parlante.lo_pide) = (n, quiere);
                        if quiere { mezcla.fijar_parlante(true) } else { mezcla.dejar_de_oir() }
                    }
                    parlante.seguir(&mezcla, avisar);
                    // Se contesta también el repetido: así deja de repetirlo.
                    parlante.contar(&mezcla);
                } else if let Some(Mensaje::Volumen { n, valor }) = Mensaje::leer(&datos) {
                    // Solo del que suena aquí: sin envío ni cuenta ni se confirma.
                    if mezcla.llega_musica() && es_posterior(n, volumen_visto) {
                        volumen_visto = n;
                        mezcla.fijar_volumen_musica(valor);
                    }
                    // Se contesta también el repetido: así deja de repetirlo.
                    dicho = contar(visto, volumen_visto, su_equipo);
                } else if let Some(Mensaje::Microfono { clase, respaldo, nombre }) = Mensaje::leer(&datos) {
                    // Acompaña al latido: no se contesta.
                    avisar(Aviso::Microfono(clase, respaldo, nombre));
                } else if let Some(Mensaje::Control(control)) = Mensaje::leer(&datos) {
                    // Lo que cuenta de su música va a un sitio, y lo que pide de la
                    // de esta PC, al otro.
                    if !manejada.oir(&control) {
                        mando.recibir(control, Instant::now());
                    }
                }
            }
            () = &mut llevar => {}
            () = &mut lleva_envios => {}
            _ = propia.tick() => {
                let _ = sesion.enviar(Mensaje::DeEstaPc(mezcla.de_esta_pc()).codificar().into());
                if lee_baterias(su_equipo) {
                    leyendo.get_or_insert_with(|| tokio::task::spawn_blocking(leer));
                }
            }
            leida = async { leyendo.as_mut().expect("solo si se está leyendo").await }, if leyendo.is_some() => {
                leyendo = None;
                if let Some(aviso) = de_mi_bateria(leida.ok().flatten(), &mut bateria_dicha) {
                    let _ = sesion.enviar(aviso.codificar().into());
                }
            }
            // Le dieron o le quitaron el permiso, o Windows contó algo.
            () = mezcla.permiso.notified() => mando.revisar(Instant::now()),
            () = novedades.notified() => mando.revisar(Instant::now()),
            _ = revision.tick() => {
                if ahora() != dicho {
                    dicho = contar(visto, volumen_visto, su_equipo);
                }
                if !parlante.callado && oido.elapsed() >= SILENCIO {
                    parlante.callado = true;
                    manejada.presente(false);
                    avisar(Aviso::SinNoticias);
                }
                mando.revisar(Instant::now());
                // La ventana también puede encenderlo o apagarlo.
                if parlante.seguir(&mezcla, avisar) || parlante.atrasado(&mezcla) {
                    parlante.contar(&mezcla);
                }
            }
            captura = async { parlante.abriendo.as_mut().expect("solo si se está abriendo").await },
                if parlante.abriendo.is_some() =>
            {
                let captura = captura.unwrap_or_else(|_| Err("la captura no arrancó".into()));
                parlante.abierta(captura, &mezcla, avisar);
            }
        }
    }
    mezcla.fijar_llega_musica(false);
    avisar(Aviso::Desconectado(par, sesion.corte().unwrap_or(Corte::Otro)));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_bateria_solo_se_dice_si_antes_la_hubo() {
        let mut dicha = false;
        assert_eq!(de_mi_bateria(None, &mut dicha), None);
        let con = Some(Mensaje::Baterias(vec![Bateria::propia(62, true)]));
        assert_eq!(de_mi_bateria(Some((62, true)), &mut dicha), con);
        // Se repite cada vez que se lee.
        assert_eq!(de_mi_bateria(Some((62, true)), &mut dicha), con);
        assert_eq!(de_mi_bateria(None, &mut dicha), Some(Mensaje::Baterias(Vec::new())));
        assert_eq!(de_mi_bateria(None, &mut dicha), None);
    }
}
