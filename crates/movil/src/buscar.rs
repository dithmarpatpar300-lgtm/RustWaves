//! Encontrar la PC cuando cambia de dirección: la pregunta por su nombre (mDNS,
//! que Windows contesta solo) y en qué orden se prueba lo que se va sabiendo.
//!
//! Puede contestar cualquiera de la red: una dirección de aquí es solo una más que
//! probar. Quien decide si se entra es la huella, en [`enlace::sesion::conectar`].

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use enlace::red::es_local;
use tokio::net::UdpSocket;
use tokio::time::{Instant, sleep, sleep_until};

/// Direcciones nuevas que se prueban, como mucho, en una búsqueda.
const MAX_CANDIDATAS: usize = 4;
const PREGUNTAS: u32 = 3;
const ENTRE_PREGUNTAS: Duration = Duration::from_secs(1);
/// Tras un fallo al recibir, para no dar vueltas en vacío si se repite.
const RESPIRO: Duration = Duration::from_millis(50);

/// Lo más que mide una respuesta: lo que cabe en un paquete de la red local.
const MAX_RESPUESTA: usize = 1500;
const MAX_REGISTROS: u16 = 32;
const MAX_SALTOS: usize = 8;
/// Lo que mide como mucho un nombre de DNS, con sus largos.
const MAX_NOMBRE: usize = 255;

const TIPO_A: u16 = 1;
const CLASE_IN: u16 = 1;
/// En la pregunta, «contéstame directo»: sin esto Windows calla ante un puerto
/// que no es el 5353. En una respuesta quiere decir otra cosa y no se mira.
const BIT_ALTO: u16 = 0x8000;

/// A quién se le pregunta y qué direcciones valen.
pub(crate) struct Red {
    pub(crate) destino: SocketAddr,
    pub(crate) vale: fn(Ipv4Addr) -> bool,
}

impl Default for Red {
    fn default() -> Red {
        Red { destino: (Ipv4Addr::new(224, 0, 0, 251), 5353).into(), vale: se_alcanza }
    }
}

/// Una dirección de la red local que no es la de este mismo celular.
pub(crate) fn se_alcanza(ip: Ipv4Addr) -> bool {
    es_local(ip.into()) && !ip.is_loopback()
}

/// `nombre.local` como viaja: cada parte con su largo delante y un 0 al final.
fn en_cable(nombre: &str) -> Vec<u8> {
    let mut bytes = vec![nombre.len() as u8];
    bytes.extend(nombre.as_bytes());
    bytes.extend(b"\x05local\0");
    bytes
}

pub(crate) fn pregunta(nombre: &str, numero: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    // Número, sin marcas, una pregunta y ningún registro.
    bytes.extend([numero, 0, 1, 0, 0, 0].iter().flat_map(|n| n.to_be_bytes()));
    bytes.extend(en_cable(nombre));
    bytes.extend([TIPO_A, CLASE_IN | BIT_ALTO].iter().flat_map(|n| n.to_be_bytes()));
    bytes
}

/// Lee de a poco y nunca más allá del final.
struct Lector<'a> {
    datos: &'a [u8],
    en: usize,
}

impl<'a> Lector<'a> {
    fn tomar(&mut self, cuantos: usize) -> Option<&'a [u8]> {
        let bytes = self.datos.get(self.en..self.en.checked_add(cuantos)?)?;
        self.en += cuantos;
        Some(bytes)
    }

    fn n(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.tomar(2)?.try_into().ok()?))
    }

    /// Un nombre entero, como lo da [`en_cable`], siguiendo sus saltos.
    fn nombre(&mut self) -> Option<Vec<u8>> {
        let mut nombre = Vec::new();
        let mut trozo = Lector { datos: self.datos, en: self.en };
        // Dónde empieza el trozo que se lee: un salto solo puede ir más atrás.
        let mut empieza = self.en;
        let mut saltos = 0;
        loop {
            let largo = *trozo.tomar(1)?.first()?;
            match largo {
                0 => break,
                1..=63 => {
                    nombre.push(largo);
                    nombre.extend(trozo.tomar(usize::from(largo))?);
                    if nombre.len() >= MAX_NOMBRE {
                        return None;
                    }
                }
                0xc0.. => {
                    let a = usize::from(largo & 0x3f) << 8 | usize::from(*trozo.tomar(1)?.first()?);
                    // Lo que sigue al nombre está tras su primer salto.
                    if saltos == 0 {
                        self.en = trozo.en;
                    }
                    saltos += 1;
                    if a >= empieza || saltos > MAX_SALTOS {
                        return None;
                    }
                    (trozo.en, empieza) = (a, a);
                }
                _ => return None,
            }
        }
        if saltos == 0 {
            self.en = trozo.en;
        }
        nombre.push(0);
        Some(nombre)
    }
}

/// Las direcciones que da una respuesta para `nombre`. `None` si no contesta a
/// la pregunta `numero` o está mal formada: entonces no vale nada de ella.
pub(crate) fn leer(datos: &[u8], nombre: &str, numero: u16) -> Option<Vec<Ipv4Addr>> {
    const ES_RESPUESTA: u16 = 0x8000;
    const FALLO: u16 = 0x000f;
    if datos.len() > MAX_RESPUESTA {
        return None;
    }
    let mut lector = Lector { datos, en: 0 };
    let (suyo, marcas) = (lector.n()?, lector.n()?);
    let (preguntas, respuestas) = (lector.n()?, lector.n()?);
    // De los otros dos grupos de registros no se usa nada.
    lector.tomar(4)?;
    // Windows contesta con el número 0, sea cual sea el de la pregunta.
    let nuestra = suyo == 0 || suyo == numero;
    let cuantos = preguntas.checked_add(respuestas)?;
    if !nuestra || marcas & ES_RESPUESTA == 0 || marcas & FALLO != 0 || cuantos > MAX_REGISTROS {
        return None;
    }
    for _ in 0..preguntas {
        lector.nombre()?;
        lector.tomar(4)?;
    }
    let buscado = en_cable(nombre);
    let mut ips = Vec::new();
    for _ in 0..respuestas {
        let de_quien = lector.nombre()?;
        let (tipo, clase) = (lector.n()?, lector.n()?);
        // Cuánto vale la respuesta: aquí se usa una vez.
        lector.tomar(4)?;
        let largo = lector.n()?;
        let dato = lector.tomar(usize::from(largo))?;
        // El largo de una parte no pasa de 63, así que nunca parece una letra.
        let suyo = tipo == TIPO_A && clase & !BIT_ALTO == CLASE_IN && de_quien.eq_ignore_ascii_case(&buscado);
        if let (true, Ok(ip)) = (suyo, <[u8; 4]>::try_from(dato)) {
            ips.push(ip.into());
        }
    }
    Some(ips)
}

/// La pregunta por el nombre: sale a los 0, 1 y 2 s y se escucha hasta los 3.
struct Pregunta {
    /// Vacío si no se sabe: no se pregunta nada, pero dura lo mismo.
    nombre: String,
    numero: u16,
    desde: Instant,
    hechas: u32,
    enchufe: Option<UdpSocket>,
}

impl Pregunta {
    fn nueva(nombre: &str) -> Pregunta {
        // Cada `RandomState` sale con otra semilla: basta para un número al azar.
        let numero = RandomState::new().hash_one(0) as u16;
        Pregunta { nombre: nombre.to_string(), numero, desde: Instant::now(), hechas: 0, enchufe: None }
    }

    async fn mandar(&mut self, a: SocketAddr) -> io::Result<()> {
        if self.nombre.is_empty() {
            return Ok(());
        }
        if self.enchufe.is_none() {
            self.enchufe = Some(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?);
        }
        if let Some(enchufe) = &self.enchufe {
            enchufe.send_to(&pregunta(&self.nombre, self.numero), a).await?;
        }
        Ok(())
    }

    /// Las direcciones de la siguiente respuesta que valga, primero la de quien
    /// contestó, y quién es; `None` al acabar. Se puede soltar a medias y volver a
    /// llamar.
    async fn siguiente(&mut self, red: &Red) -> Option<(Vec<Ipv4Addr>, IpAddr)> {
        // Uno de más, para notar lo que se pasa.
        let mut datos = [0; MAX_RESPUESTA + 1];
        loop {
            tokio::select! {
                llego = recibir(self.enchufe.as_ref(), &mut datos) => {
                    let Ok((n, origen)) = llego else {
                        sleep(RESPIRO).await;
                        continue;
                    };
                    if origen.port() != red.destino.port() {
                        continue;
                    }
                    let mut ips = leer(&datos[..n], &self.nombre, self.numero).unwrap_or_default();
                    ips.retain(|ip| (red.vale)(*ip));
                    ips.sort_by_key(|ip| IpAddr::V4(*ip) != origen.ip());
                    if !ips.is_empty() {
                        return Some((ips, origen.ip()));
                    }
                }
                () = sleep_until(self.desde + ENTRE_PREGUNTAS * self.hechas) => {
                    if self.hechas == PREGUNTAS {
                        return None;
                    }
                    // Si no se puede mandar, quizá la siguiente sí.
                    let _ = self.mandar(red.destino).await;
                    self.hechas += 1;
                }
            }
        }
    }
}

/// Sin enchufe no llega nada nunca.
async fn recibir(enchufe: Option<&UdpSocket>, datos: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
    match enchufe {
        Some(enchufe) => enchufe.recv_from(datos).await,
        None => std::future::pending().await,
    }
}

/// Quién dio una dirección, en el orden en que se prueban.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fuente {
    /// Contestó ella misma por el nombre.
    Suya,
    /// Contestó otra: puede ser la misma PC, o cualquiera.
    Ajena,
    /// La PC dijo tenerla cuando había conexión.
    Dicha,
}

struct Candidata {
    direccion: SocketAddr,
    fuente: Fuente,
    /// Espera turno, o es la que se prueba.
    espera: bool,
}

/// Una vuelta por las direcciones de la PC, con lo que la búsqueda va sumando.
/// Dice a cuál le toca; nunca hay más de una.
pub(crate) struct Vuelta {
    guardadas: Vec<SocketAddr>,
    /// Las guardadas que aún no se prueban en esta vuelta.
    faltan: Vec<SocketAddr>,
    /// `None` si no se busca o ya se escuchó bastante.
    pregunta: Option<Pregunta>,
    /// Las que dijo tener la PC: solo tras la primera vuelta y si queda sitio.
    dichas: Vec<SocketAddr>,
    /// En el orden en que llegaron. Las probadas se quedan: ninguna vuelve a entrar.
    candidatas: Vec<Candidata>,
}

impl Vuelta {
    /// `busca`: el nombre de la PC y las direcciones que dijo tener, o `None` si
    /// solo se prueban las guardadas, que son una al menos.
    pub(crate) fn nueva(guardadas: &[SocketAddr], busca: Option<(&str, &[Ipv4Addr])>) -> Vuelta {
        let mut vuelta = Vuelta {
            guardadas: guardadas.to_vec(),
            faltan: guardadas.to_vec(),
            pregunta: None,
            dichas: Vec::new(),
            candidatas: Vec::new(),
        };
        if let Some((nombre, dichas)) = busca {
            vuelta.pregunta = Some(Pregunta::nueva(nombre));
            vuelta.dichas = dichas.iter().map(|ip| vuelta.en_su_puerto(*ip)).collect();
            vuelta.dichas.retain(|d| !guardadas.contains(d));
        }
        vuelta
    }

    fn en_su_puerto(&self, ip: Ipv4Addr) -> SocketAddr {
        SocketAddr::new(ip.into(), self.guardadas[0].port())
    }

    /// Empieza otra por las guardadas; la búsqueda sigue donde iba.
    pub(crate) fn otra(&mut self) {
        self.faltan.clone_from(&self.guardadas);
    }

    /// Termina la búsqueda; las guardadas se siguen probando.
    pub(crate) fn parar(&mut self) {
        self.pregunta = None;
        self.dichas.clear();
        self.candidatas.clear();
    }

    pub(crate) fn es_guardada(&self, direccion: SocketAddr) -> bool {
        self.guardadas.contains(&direccion)
    }

    /// Solo se sabe de una: no hay otra que espere.
    pub(crate) fn unica(&self) -> bool {
        self.guardadas.len() == 1 && self.dichas.is_empty()
    }

    /// Una guardada que contestó se adelanta, pero no se prueba dos veces por eso.
    fn en_cola(&self) -> Option<SocketAddr> {
        let toca = |d| self.faltan.contains(d) || !self.guardadas.contains(d);
        let esperan = self.candidatas.iter().filter(|c| c.espera && toca(&c.direccion));
        // De las que empatan, la que llegó antes.
        esperan.min_by_key(|c| c.fuente).map(|c| c.direccion)
    }

    /// Las que ocupan sitio: las guardadas que contestaron no cuentan.
    fn nuevas(&self) -> impl Iterator<Item = &Candidata> {
        self.candidatas.iter().filter(|c| !self.guardadas.contains(&c.direccion))
    }

    fn hay_sitio(&self) -> bool {
        self.nuevas().count() < MAX_CANDIDATAS
    }

    /// Que un equipo de la red no llene los sitios él solo: de las ajenas entra
    /// una, y siempre queda sitio para una de las que dijo la PC.
    fn cabe(&self, fuente: Fuente) -> bool {
        let sitios = MAX_CANDIDATAS - usize::from(!self.dichas.is_empty());
        self.nuevas().count() < sitios && (fuente != Fuente::Ajena || self.nuevas().all(|c| c.fuente != Fuente::Ajena))
    }

    /// La que hay que probar ahora: sigue siendo la misma hasta que se diga que
    /// está [`probada`](Self::probada) o llegue una candidata. `None`, acabó la vuelta.
    pub(crate) fn toca(&mut self) -> Option<SocketAddr> {
        if let Some(direccion) = self.en_cola().or(self.faltan.first().copied()) {
            return Some(direccion);
        }
        if self.dichas.is_empty() || !self.hay_sitio() {
            return None;
        }
        let direccion = self.dichas.remove(0);
        self.candidatas.push(Candidata { direccion, fuente: Fuente::Dicha, espera: true });
        Some(direccion)
    }

    pub(crate) fn probada(&mut self, direccion: SocketAddr) {
        self.candidatas.iter_mut().filter(|c| c.direccion == direccion).for_each(|c| c.espera = false);
        self.faltan.retain(|d| *d != direccion);
    }

    /// Escucha a quien conteste por el nombre. Vuelve cuando algo cambió.
    pub(crate) async fn oir(&mut self, red: &Red) {
        let Some(pregunta) = &mut self.pregunta else { return std::future::pending().await };
        match pregunta.siguiente(red).await {
            Some((ips, origen)) => self.sumar(&ips, origen),
            None => self.pregunta = None,
        }
    }

    /// Las que dio quien contestó por el nombre desde `origen`.
    pub(crate) fn sumar(&mut self, ips: &[Ipv4Addr], origen: IpAddr) {
        for ip in ips {
            let direccion = self.en_su_puerto(*ip);
            let fuente = if IpAddr::V4(*ip) == origen { Fuente::Suya } else { Fuente::Ajena };
            let entra = self.guardadas.contains(&direccion) || self.cabe(fuente);
            if entra && self.candidatas.iter().all(|c| c.direccion != direccion) {
                self.dichas.retain(|d| *d != direccion);
                self.candidatas.push(Candidata { direccion, fuente, espera: true });
            }
        }
    }

    /// Ya no se escucha ni queda candidata por probar, ni de las que dijo la PC.
    pub(crate) fn acabo(&self) -> bool {
        self.pregunta.is_none() && self.en_cola().is_none() && (self.dichas.is_empty() || !self.hay_sitio())
    }
}
