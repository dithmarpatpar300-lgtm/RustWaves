//! El número al emparejar: leer el código solo sirve para pedir entrar. La PC manda
//! cuatro cifras a ese celular y no lo recuerda hasta que alguien las escribe en ella.
//!
//! Hay una pregunta como mucho, y vive en [`Estado`]. Quien la saca decide cómo
//! acaba; los demás la encuentran vacía.

use std::future::pending;

use quinn::crypto::rustls::HandshakeData;
use quinn::{ReadExactError, RecvStream, SendStream};
use ring::rand::{SecureRandom, SystemRandom};
use tokio::select;
use tokio::sync::{oneshot, watch};
use tokio::time::sleep_until;

use super::*;
use crate::estado::MAX_NOMBRE;
use crate::invitacion::Codigo;
use crate::protocolo::{NO_ENTRA, NUMERO, OTRO_ANTES, SIN_GUARDAR, TIEMPO, VENCIDO};

/// Lo que hay para escribir el número.
pub const PLAZO_NUMERO: Duration = Duration::from_secs(60);
/// Las veces que se puede escribir.
pub const INTENTOS: u8 = 3;
/// Lo que se espera a que el celular oiga el final.
const PLAZO_FINAL: Duration = Duration::from_secs(3);
/// Lo que el celular espera de más: la PC cuenta el minuto y contesta siempre.
const MARGEN: Duration = Duration::from_secs(5);
/// Lo que se espera a que la despedida salga por la red.
const PLAZO_ADIOS: Duration = Duration::from_millis(500);

/// Lo que se puede enseñar de quien pide entrar. El número no está, a propósito.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quiere {
    /// Cuál es, para no contestar a otra.
    pub n: u32,
    /// Cómo dice llamarse. Puede venir vacío.
    pub nombre: String,
    pub vence: Instant,
    /// Los intentos que quedan.
    pub quedan: u8,
}

/// Por qué no entró.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoEntro {
    NoEsMio,
    /// Se escribió mal las tres veces.
    Tres,
    Tiempo,
    /// El celular se fue: canceló o se quedó sin red.
    SeFue,
    /// Su app es de antes y no sabe enseñar el número.
    Anterior,
}

/// Lo que pasa con quien quiere emparejarse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Pide {
    #[default]
    Nadie,
    Pregunta(Quiere),
    /// Acertó: su sesión está por llegar.
    Entro,
    Acabo(NoEntro),
}

/// Por qué este celular no se emparejó.
#[derive(Debug)]
pub enum NoEntre {
    /// En la PC dijeron que no, o el número se escribió mal tres veces.
    Rechazado,
    Tiempo,
    /// El código ya no vale.
    Vencido,
    /// La PC pregunta por otro celular que leyó ese código antes.
    OtroAntes,
    SinGuardar,
    /// Se perdió la conexión con el número a la vista.
    Corte,
    Cancelado,
    /// Lo que falla antes de que la PC conteste.
    Fallo(Error),
}

impl From<Error> for NoEntre {
    fn from(e: Error) -> NoEntre {
        NoEntre::Fallo(e)
    }
}

/// Cómo acabó una pregunta.
pub(super) enum Fin {
    Entro,
    No(NoEntro),
    /// Se anuló el código.
    Anulada,
    SinGuardar(Error),
}

pub(super) struct Pregunta {
    quiere: Quiere,
    par: Huella,
    /// El resumen del código que canjeó.
    codigo: Vec<u8>,
    numero: [u8; 4],
    conexion: Connection,
    fin: oneshot::Sender<Fin>,
}

/// Lo que se decide al leer un saludo.
pub(super) enum Paso {
    Entra,
    No(u8),
    Pregunta(Espera),
}

/// Lo que hace falta para esperar el final de una pregunta.
pub(super) struct Espera {
    n: u32,
    numero: [u8; 4],
    vence: Instant,
    fin: oneshot::Receiver<Fin>,
}

/// Cuatro cifras al azar, todas igual de probables.
fn cifras() -> Result<[u8; 4], Error> {
    loop {
        let mut dos = [0u8; 2];
        SystemRandom::new().fill(&mut dos).map_err(|_| Error::Formato("no hay azar del sistema"))?;
        // Los que sobran por encima de 60 000 harían más probables unas que otras.
        if let Some(n) = Some(u16::from_be_bytes(dos)).filter(|n| *n < 60_000) {
            return Ok([1000, 100, 10, 1].map(|peso| b'0' + (n / peso % 10) as u8));
        }
    }
}

impl Estado {
    /// Con el código del QR. Los de la lista entran sin número: su clave ya se probó.
    pub(super) fn emparejar(
        &mut self,
        codigo: &Codigo,
        nombre: Option<String>,
        par: Huella,
        conexion: &Connection,
    ) -> Result<Paso, Error> {
        // A una app de antes solo se le puede decir que no.
        let no = |motivo| Paso::No(if nombre.is_some() { motivo } else { RECHAZADO });
        let suyo = resumir(codigo);
        if self.pregunta.as_ref().is_some_and(|p| p.par != par && p.codigo == suyo) {
            return Ok(no(OTRO_ANTES));
        }
        let ahora = Instant::now();
        if !self.pendiente.as_mut().is_some_and(|p| p.canjear(codigo, ahora)) {
            return Ok(no(VENCIDO));
        }
        if self.confianza.contiene(&par) {
            return Ok(Paso::Entra);
        }
        let Some(nombre) = nombre else {
            self.pide.send_replace(Pide::Acabo(NoEntro::Anterior));
            return Ok(Paso::No(RECHAZADO));
        };
        let numero = cifras()?;
        self.ultima = self.ultima.wrapping_add(1);
        let (n, vence) = (self.ultima, ahora + self.plazo);
        let (dice, fin) = oneshot::channel();
        let quiere = Quiere { n, nombre, vence, quedan: INTENTOS };
        self.pide.send_replace(Pide::Pregunta(quiere.clone()));
        self.pregunta = Some(Pregunta { quiere, par, codigo: suyo, numero, conexion: conexion.clone(), fin: dice });
        Ok(Paso::Pregunta(Espera { n, numero, vence, fin }))
    }

    pub(super) fn contestar(&mut self, n: u32, escrito: [u8; 4], ahora: Instant) {
        let Some(p) = self.pregunta.as_mut().filter(|p| p.quiere.n == n) else { return };
        if p.conexion.close_reason().is_some() {
            return self.acabar(n, Fin::No(NoEntro::SeFue));
        }
        if ahora >= p.quiere.vence {
            return self.acabar(n, Fin::No(NoEntro::Tiempo));
        }
        if p.numero != escrito {
            p.quiere.quedan -= 1;
            if p.quiere.quedan == 0 {
                return self.acabar(n, Fin::No(NoEntro::Tres));
            }
            self.pide.send_replace(Pide::Pregunta(p.quiere.clone()));
            return;
        }
        let (par, conexion) = (p.par, p.conexion.clone());
        // El único sitio donde se recuerda a un celular nuevo.
        let fin = match self.confianza.recordar(par) {
            // Se fue mientras se guardaba: quien cancela no queda en la lista.
            Ok(()) if conexion.close_reason().is_some() => {
                let _ = self.confianza.olvidar(&par);
                Fin::No(NoEntro::SeFue)
            }
            Ok(()) => {
                self.abrir(par, conexion);
                Fin::Entro
            }
            Err(e) => Fin::SinGuardar(e),
        };
        self.acabar(n, fin);
    }

    /// Saca la pregunta `n`, si sigue ahí, y dice cómo acabó.
    pub(super) fn acabar(&mut self, n: u32, fin: Fin) {
        let Some(p) = self.pregunta.take_if(|p| p.quiere.n == n) else { return };
        self.pide.send_replace(match fin {
            Fin::Entro => Pide::Entro,
            Fin::No(por) => Pide::Acabo(por),
            Fin::Anulada | Fin::SinGuardar(_) => Pide::Nadie,
        });
        // Sin nadie esperando no hay a quién decírselo.
        let _ = p.fin.send(fin);
    }

    /// El código y la pregunta dejan de valer.
    pub(super) fn anular(&mut self) {
        self.pendiente = None;
        if let Some(n) = self.pregunta.as_ref().map(|p| p.quiere.n) {
            self.acabar(n, Fin::Anulada);
        }
    }

    /// La de la pregunta `n` acertó, pero su sesión no llegó a nadie. Si ya hubo otra
    /// después, lo publicado es de esa.
    pub(super) fn no_llego(&self, n: u32) {
        self.pide.send_if_modified(|p| {
            let entraba = *p == Pide::Entro && self.ultima == n;
            if entraba {
                *p = Pide::Nadie;
            }
            entraba
        });
    }
}

impl Servidor {
    /// Lo que pasa con quien quiere emparejarse. Con un préstamo de este valor no se
    /// llama a nada más del servidor: se esperarían el uno al otro.
    pub fn pide(&self) -> watch::Receiver<Pide> {
        cerrojo(&self.estado).pide.subscribe()
    }

    /// Lo que la persona escribió. A una pregunta que ya acabó no le hace nada.
    pub fn contestar(&self, n: u32, cifras: [u8; 4]) {
        cerrojo(&self.estado).contestar(n, cifras, Instant::now());
    }

    /// «No es mi celular».
    pub fn no_es_mio(&self, n: u32) {
        cerrojo(&self.estado).acabar(n, Fin::No(NoEntro::NoEsMio));
    }
}

/// Un celular con su número a la vista. Al soltarse, por lo que sea, no deja la
/// pregunta puesta ni la conexión abierta.
pub(super) struct EnEspera {
    espera: Espera,
    par: Huella,
    conexion: Connection,
    envio: SendStream,
    estado: Arc<Mutex<Estado>>,
}

impl Drop for EnEspera {
    fn drop(&mut self) {
        cerrojo(&self.estado).acabar(self.espera.n, Fin::No(NoEntro::SeFue));
    }
}

impl EnEspera {
    pub(super) fn nueva(
        espera: Espera,
        par: Huella,
        conexion: Connection,
        envio: SendStream,
        estado: Arc<Mutex<Estado>>,
    ) -> EnEspera {
        EnEspera { espera, par, conexion, envio, estado }
    }

    /// Cuál es su pregunta.
    pub(super) fn n(&self) -> u32 {
        self.espera.n
    }

    /// Manda el número y espera a que se conteste, a que el celular se vaya o a que
    /// pase el plazo.
    pub(super) async fn esperar(mut self) -> Result<Sesion, Error> {
        let fin = self.fin().await;
        let conexion = self.conexion.clone();
        let (motivo, error) = match fin {
            Fin::Entro => {
                // Si algo falla, al soltar la sesión la conexión se cierra.
                let mut sesion = Sesion::nueva(conexion, self.par);
                sesion.por_codigo = true;
                let entra = timeout(PLAZO_FINAL, dejar_entrar(&sesion, &mut self.envio)).await;
                return entra.map_err(|_| Error::Rechazado)?.map(|()| sesion);
            }
            Fin::No(NoEntro::Tiempo) => (TIEMPO, Error::Rechazado),
            Fin::No(_) => (NO_ENTRA, Error::Rechazado),
            Fin::Anulada => (VENCIDO, Error::Rechazado),
            Fin::SinGuardar(e) => (SIN_GUARDAR, e),
        };
        let _ = timeout(PLAZO_FINAL, negar(&mut self.envio, motivo)).await;
        conexion.close(VarInt::from_u32(0), b"no entra");
        Err(error)
    }

    async fn fin(&mut self) -> Fin {
        let [a, b, c, d] = self.espera.numero;
        let envio = &mut self.envio;
        // Un celular que no deje escribirle no retrasa ni el plazo ni la respuesta.
        let mandar = async {
            let _ = envio.write_all(&[NUMERO, a, b, c, d]).await;
            pending::<()>().await
        };
        let por = select! {
            fin = &mut self.espera.fin => return fin.unwrap_or(Fin::Anulada),
            _ = self.conexion.closed() => NoEntro::SeFue,
            () = sleep_until(self.espera.vence.into()) => NoEntro::Tiempo,
            () = mandar => NoEntro::SeFue,
        };
        // Si alguien contestó en ese mismo momento, vale lo suyo.
        cerrojo(&self.estado).acabar(self.espera.n, Fin::No(por));
        (&mut self.espera.fin).await.unwrap_or(Fin::Anulada)
    }
}

/// Dice que no y espera a que se oiga.
pub(super) async fn negar(envio: &mut SendStream, motivo: u8) -> Result<(), Error> {
    envio.write_all(&[motivo]).await.map_err(fallo)?;
    envio.finish().map_err(fallo)?;
    let _ = envio.stopped().await;
    Ok(())
}

// --- El celular. ---

/// Cierra lo que haya abierto y espera un momento a que salga.
async fn despedirse(punto: &Endpoint) {
    punto.close(VarInt::from_u32(0), b"adios");
    let _ = timeout(PLAZO_ADIOS, punto.wait_idle()).await;
}

/// Se empareja con la PC de la invitación. `al_numero`: lo que hay que enseñar, si la
/// PC pregunta. Con `cancelar` se deja, y la PC lo nota al momento.
pub async fn emparejar(
    identidad: &Identidad,
    i: &Invitacion,
    nombre: &str,
    al_numero: impl FnOnce([u8; 4]),
    cancelar: impl Future<Output = ()>,
) -> Result<Sesion, NoEntre> {
    let punto = salida(i.direccion)?;
    let entrar = async {
        let config = configuracion_cliente(identidad, i.huella)?;
        let (conexion, primero, mut recibo) = timeout(PLAZO_CONECTAR, pedir(&punto, config, i, nombre))
            .await
            .map_err(|_| fallo("se agotó el plazo"))??;
        let ultimo = if primero == NUMERO {
            let espera = async {
                let mut cifras = [0u8; 4];
                recibo.read_exact(&mut cifras).await.map_err(|_| NoEntre::Corte)?;
                if !cifras.iter().all(u8::is_ascii_digit) {
                    return Err(Error::Formato("número").into());
                }
                al_numero(cifras);
                byte(&mut recibo).await.map_err(|_| NoEntre::Corte)
            };
            timeout(PLAZO_NUMERO + MARGEN, espera).await.map_err(|_| NoEntre::Corte)??
        } else {
            primero
        };
        Err(match ultimo {
            ACEPTADO => return Ok(Sesion::nueva(conexion, i.huella)),
            TIEMPO => NoEntre::Tiempo,
            VENCIDO => NoEntre::Vencido,
            OTRO_ANTES => NoEntre::OtroAntes,
            SIN_GUARDAR => NoEntre::SinGuardar,
            _ => NoEntre::Rechazado,
        })
    };
    let sale = select! {
        biased;
        () = cancelar => Err(NoEntre::Cancelado),
        sale = entrar => sale,
    };
    if sale.is_err() {
        despedirse(&punto).await;
    }
    sale
}

/// Conecta, saluda y devuelve lo primero que contesta la PC.
async fn pedir(
    punto: &Endpoint,
    config: ClientConfig,
    i: &Invitacion,
    nombre: &str,
) -> Result<(Connection, u8, RecvStream), Error> {
    let conexion = llegar(punto, config, i.direccion).await?;
    // Lo acordado en esta misma conexión, y nada más: un fallo no baja de versión.
    let acordado = conexion
        .handshake_data()
        .and_then(|d| d.downcast::<HandshakeData>().ok())
        .and_then(|d| d.protocol)
        .ok_or(Error::Formato("versión"))?;
    let con_numero = acordado == ALPN[0];
    let nombre = con_numero.then(|| crate::estado::limpiar(nombre, MAX_NOMBRE));
    let (mut envio, mut recibo) = conexion.open_bi().await.map_err(perdida)?;
    envio.write_all(&codificar(&Saludo::Emparejar { codigo: i.codigo, nombre })).await.map_err(fallo)?;
    envio.finish().map_err(fallo)?;
    let primero = match byte(&mut recibo).await.map_err(fallo)? {
        // Una PC de antes solo rechaza un código porque ya no vale.
        RECHAZADO if !con_numero => VENCIDO,
        otro => otro,
    };
    Ok((conexion, primero, recibo))
}

async fn byte(recibo: &mut RecvStream) -> Result<u8, ReadExactError> {
    let mut uno = [0u8];
    recibo.read_exact(&mut uno).await?;
    Ok(uno[0])
}

#[cfg(test)]
#[path = "numero_pruebas.rs"]
mod pruebas;
