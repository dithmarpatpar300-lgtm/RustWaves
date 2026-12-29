//! El canal de un envío: la oferta, la respuesta, los trozos y el resultado de cada archivo.
//!
//! Va uno por envío, de ida y vuelta, y lo abre quien envía. Un archivo sigue al
//! otro solo cuando el primero ya tiene su resultado.
//!
//! ```text
//! Envía → recibe    oferta: clase u8 · largo u32 · cuerpo
//!                   por cada archivo aceptado: trozos (largo u16 · bytes),
//!                   y al acabar 0 u16 · estado u8 (0 entero, 1 no se pudo leer)
//! Recibe → envía    respuesta: 25 bytes
//!                   por cada archivo aceptado: índice u8 · resultado u8
//!                   al final: 255 u8 · motivo u8
//! ```
//!
//! Soltar un canal de `quinn` a medias lo deja como si estuviera completo. Por eso
//! quien envía lo corta siempre ([`Ida`]), y quien recibe dice el final.
//!
//! Esta tarea comparte hilo con la voz: nunca toca el disco.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use quinn::{ReadError, ReadExactError, RecvStream, SendStream, VarInt, WriteError};
use tokio::select;
use tokio::sync::mpsc::{Receiver, channel};
use tokio::time::{sleep, timeout};

use super::{Frenado, Sesion};
use crate::archivos::{Motivo, Oferta, RESPUESTA, Respuesta, Resultado};
use crate::envios::{Cola, Envios, Final, TROZO, Tramo, indices};

/// `quinn` no devuelve el sitio de un pedazo hasta que se confirma entero: con
/// pedazos grandes el freno iría a tirones.
const PEDAZO: usize = 4 * 1024;
/// Trozos que esperan entre la red y el disco.
const EN_COLA: usize = 2;
/// Lo que se espera a que el otro equipo diga por qué cortó.
const PLAZO_MOTIVO: Duration = Duration::from_secs(5);
/// En lugar de un índice: el envío acabó.
const FINAL: u8 = 255;

/// Por qué no se sigue.
enum Falla {
    /// Lo cortó el otro equipo.
    Corto(Motivo),
    /// Mandó algo que no cuadra.
    NoVale(Respuesta),
    /// Se fue la conexión.
    Conexion,
}

impl From<ReadError> for Falla {
    fn from(e: ReadError) -> Falla {
        match e {
            ReadError::Reset(codigo) => Falla::Corto(Motivo::de(codigo.into())),
            _ => Falla::Conexion,
        }
    }
}

impl From<ReadExactError> for Falla {
    fn from(e: ReadExactError) -> Falla {
        match e {
            // Acabó antes de tiempo: no está entero.
            ReadExactError::FinishedEarly(_) => Falla::Corto(Motivo::Corte),
            ReadExactError::ReadError(e) => e.into(),
        }
    }
}

const NO_VALE: Falla = Falla::NoVale(Respuesta::NoValida);

impl From<Final> for Motivo {
    fn from(fin: Final) -> Motivo {
        match fin {
            Final::Listo => Motivo::Listo,
            Final::Cancelado { .. } => Motivo::Cancelado,
            // Quien envía se cansó de esperar la respuesta.
            Final::SinAvance | Final::Contesto(Respuesta::NadieContesto) => Motivo::SinAvance,
            Final::Contesto(_) | Final::Fallo => Motivo::NoValida,
            Final::Corte(_) => Motivo::Corte,
        }
    }
}

/// Quien envía: lo que manda. Al soltarla se corta el canal.
struct Ida(SendStream);
/// Quien envía: lo que le contestan.
struct Avisos {
    recibo: RecvStream,
    /// Un aviso a medio llegar.
    medio: ([u8; 2], usize),
}
/// Quien recibe: lo que llega.
struct Llegada(RecvStream);
/// Quien recibe: lo que contesta.
struct Vuelta(SendStream);

enum Aviso {
    Archivo(usize, Resultado),
    Final(Motivo),
}

impl Ida {
    /// `bytes`: de 1 a [`TROZO`].
    async fn trozo(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        let marco = [&(bytes.len() as u16).to_be_bytes()[..], bytes].concat();
        for pedazo in marco.chunks(PEDAZO) {
            self.0.write_all(pedazo).await?;
        }
        Ok(())
    }

    async fn acabo(&mut self, entero: bool) -> Result<(), WriteError> {
        self.0.write_all(&[0, 0, u8::from(!entero)]).await
    }

    fn cortar(&mut self, motivo: Motivo) {
        // Falla si ya estaba cerrado, y entonces no hay nada que cortar.
        let _ = self.0.reset(VarInt::from_u32(motivo as u32));
    }
}

impl Drop for Ida {
    fn drop(&mut self) {
        self.cortar(Motivo::Corte);
    }
}

impl Avisos {
    async fn respuesta(&mut self) -> Result<Respuesta, Falla> {
        let mut bytes = [0; RESPUESTA];
        self.recibo.read_exact(&mut bytes).await?;
        Respuesta::leer(&bytes).ok_or(NO_VALE)
    }

    /// Se puede soltar a medias sin perder nada.
    async fn siguiente(&mut self) -> Result<Aviso, Falla> {
        let (bytes, van) = &mut self.medio;
        while *van < bytes.len() {
            match self.recibo.read(&mut bytes[*van..]).await? {
                Some(n) => *van += n,
                None => return Err(Falla::Corto(Motivo::Corte)),
            }
        }
        *van = 0;
        let [que, codigo] = *bytes;
        if que == FINAL {
            return Ok(Aviso::Final(Motivo::de(codigo.into())));
        }
        let como = Resultado::leer(codigo).ok_or(NO_VALE)?;
        Ok(Aviso::Archivo(que.into(), como))
    }

    /// Cómo quedó el archivo `i`, el único del que toca hablar: otro índice es
    /// falso o repetido, y nadie guarda uno que no pasó `entero`.
    async fn resultado(&mut self, i: usize, entero: impl Fn() -> bool) -> Result<Resultado, Falla> {
        match self.siguiente().await? {
            Aviso::Archivo(j, como) if j == i && (entero() || como != Resultado::Guardado) => Ok(como),
            Aviso::Archivo(..) | Aviso::Final(Motivo::Listo) => Err(NO_VALE),
            Aviso::Final(motivo) => Err(Falla::Corto(motivo)),
        }
    }

    /// Tras no poder escribir más: por qué cortó.
    async fn motivo(&mut self) -> Falla {
        let busca = async {
            loop {
                match self.siguiente().await {
                    Ok(Aviso::Archivo(..)) => {}
                    Ok(Aviso::Final(motivo)) => return Falla::Corto(motivo),
                    Err(falla) => return falla,
                }
            }
        };
        timeout(PLAZO_MOTIVO, busca).await.unwrap_or(Falla::Corto(Motivo::Corte))
    }
}

impl Llegada {
    async fn oferta(&mut self) -> Result<Oferta, Falla> {
        let mut cabeza = [0; 5];
        self.0.read_exact(&mut cabeza).await?;
        let mut cuerpo = vec![0; Oferta::largo(cabeza).map_err(Falla::NoVale)?];
        self.0.read_exact(&mut cuerpo).await?;
        Oferta::leer(cabeza[0], &cuerpo).ok_or(NO_VALE)
    }

    /// Espera mientras al otro equipo no le toca mandar nada: solo acaba si corta,
    /// si se va o si manda bytes de más. Se puede soltar a medias.
    async fn vigilar(&mut self) -> Falla {
        match self.0.read_chunk(1, true).await {
            Ok(_) => NO_VALE,
            Err(e) => e.into(),
        }
    }

    async fn tramo(&mut self) -> Result<Tramo, Falla> {
        let mut largo = [0; 2];
        self.0.read_exact(&mut largo).await?;
        let largo = usize::from(u16::from_be_bytes(largo));
        if largo > TROZO {
            return Err(NO_VALE);
        }
        if largo == 0 {
            let mut estado = [0];
            self.0.read_exact(&mut estado).await?;
            return Ok(Tramo::Acabo(estado == [0]));
        }
        let mut bytes = vec![0; largo];
        self.0.read_exact(&mut bytes).await?;
        Ok(Tramo::Bytes(bytes.into()))
    }
}

impl Vuelta {
    async fn decir(&mut self, bytes: &[u8]) {
        // Si no sale, el canal se cortó, y eso lo cuenta quien lee.
        let _ = self.0.write_all(bytes).await;
    }

    /// Lo último que se dice. Quien no lo recoja no nos deja esperando.
    async fn despedir(&mut self, bytes: &[u8]) {
        let _ = timeout(PLAZO_MOTIVO, self.decir(bytes)).await;
    }
}

impl Sesion {
    fn final_de(&self, falla: Falla) -> Final {
        match falla {
            Falla::Corto(Motivo::Cancelado) => Final::Cancelado { por_mi: false },
            Falla::Corto(Motivo::SinAvance) => Final::SinAvance,
            Falla::Corto(Motivo::NoValida) => Final::Contesto(Respuesta::NoValida),
            Falla::NoVale(respuesta) => Final::Contesto(respuesta),
            Falla::Corto(Motivo::Listo | Motivo::Corte) | Falla::Conexion => Final::Corte(self.corte()),
        }
    }
}

impl Envios {
    /// Lo de los envíos que vive lo que la conexión. No termina; se suelta con
    /// ella, y al soltarla se corta lo que hubiera en marcha. La conexión cuenta
    /// desde que se llama, no desde que se espera: así el [`Envios::equipo`] que
    /// llegue después ya es suyo.
    pub fn llevar<'a>(&'a self, sesion: &'a Sesion) -> impl Future<Output = ()> + Send + 'a {
        let conectado = self.conectar(sesion);
        async move {
            let id = conectado.id;
            let va = pin!(async { tokio::join!(self.mandar(sesion, id), self.recibir(sesion, id)) });
            // Entera aquí dentro: con usar solo su número, se soltaría al volver. Y
            // después de `va`, para soltarse antes: el disco se entera del corte
            // cuando el envío ya acabó, no en mitad de un archivo.
            let _conectado = conectado;
            va.await;
        }
    }

    async fn mandar(&self, sesion: &Sesion, conexion: u64) {
        loop {
            let (n, oferta) = self.toca_enviar(conexion).await;
            let mut ida = None;
            let fin = select! {
                fin = self.acabado(n) => fin,
                fin = self.mandar_uno(sesion, n, &oferta, &mut ida) => fin.unwrap_or_else(|falla| match falla {
                    // Aquí quien no siguió las reglas es quien recibe.
                    Falla::NoVale(_) => Final::Fallo,
                    otra => sesion.final_de(otra),
                }),
            };
            self.terminar(n, fin);
            if let Some(mut ida) = ida {
                ida.cortar(fin.into());
            }
        }
    }

    /// `ida` queda fuera para poder decir por qué se corta.
    async fn mandar_uno(
        &self,
        sesion: &Sesion,
        n: u32,
        oferta: &Oferta,
        ida: &mut Option<Ida>,
    ) -> Result<Final, Falla> {
        let (envio, recibo) = sesion.conexion.open_bi().await.map_err(|_| Falla::Conexion)?;
        // El sonido y la carátula van antes. Solo falla si ya se cerró.
        let _ = envio.set_priority(-2);
        let ida = ida.insert(Ida(envio));
        let mut avisos = Avisos { recibo, medio: ([0; 2], 0) };
        // Si no la quiso ni leer, la respuesta ya viene.
        let _ = ida.0.write_all(&oferta.codificar().ok_or(NO_VALE)?).await;
        match (avisos.respuesta().await?, oferta) {
            (Respuesta::Acepta(aceptados), Oferta::Archivos(_)) if self.aceptaron(n, aceptados) => {
                let freno = sesion.con_archivo();
                for i in indices(aceptados) {
                    self.mandar_archivo(n, i, ida, &mut avisos, &freno).await?;
                }
                match avisos.siguiente().await? {
                    Aviso::Final(Motivo::Listo) => Ok(Final::Listo),
                    Aviso::Final(motivo) => Err(Falla::Corto(motivo)),
                    Aviso::Archivo(..) => Err(NO_VALE),
                }
            }
            (Respuesta::Recibido, Oferta::Texto { .. } | Oferta::Enlace(_)) => Ok(Final::Listo),
            (Respuesta::Acepta(_) | Respuesta::Recibido, _) => Err(NO_VALE),
            (no, _) => Ok(Final::Contesto(no)),
        }
    }

    async fn mandar_archivo(
        &self,
        n: u32,
        i: usize,
        ida: &mut Ida,
        avisos: &mut Avisos,
        freno: &Frenado<'_>,
    ) -> Result<(), Falla> {
        let (cola, trozos) = channel(EN_COLA);
        self.empieza(n, i, Cola::Leer(cola));
        // Mientras sale, quien recibe puede decir que no pudo con él, o cortar.
        let mut antes = false;
        let salio = {
            let mut sale = pin!(self.mandar_trozos(n, i, ida, trozos, freno));
            loop {
                select! {
                    salio = &mut sale => break salio,
                    como = avisos.resultado(i, || false), if !antes => {
                        self.apuntar(n, i, como?);
                        antes = true;
                    }
                }
            }
        };
        let Ok(entero) = salio else { return Err(avisos.motivo().await) };
        if !antes {
            if entero {
                self.guardando(n, i);
            }
            self.apuntar(n, i, avisos.resultado(i, || entero).await?);
        }
        Ok(())
    }

    /// Si salió entero.
    async fn mandar_trozos(
        &self,
        n: u32,
        i: usize,
        ida: &mut Ida,
        mut trozos: Receiver<Tramo>,
        freno: &Frenado<'_>,
    ) -> Result<bool, WriteError> {
        let entero = loop {
            match trozos.recv().await {
                Some(Tramo::Bytes(bytes)) => {
                    let lento = freno.ajustar();
                    ida.trozo(&bytes).await?;
                    if self.avanza(n, i, bytes.len(), lento).is_some() {
                        break false;
                    }
                }
                Some(Tramo::Acabo(entero)) => break entero,
                None => break false,
            }
        };
        // Despierta ya al disco, si quedaba algo por leer.
        drop(trozos);
        ida.acabo(entero).await?;
        Ok(entero)
    }

    async fn recibir(&self, sesion: &Sesion, conexion: u64) {
        while let Ok((envio, recibo)) = sesion.conexion.accept_bi().await {
            self.recibir_uno(sesion, conexion, Llegada(recibo), Vuelta(envio)).await;
            // Que nadie nos tenga contestando sin parar.
            sleep(self.plazos().entre_ofertas).await;
        }
        // La conexión se fue: quien la lleva se entera y suelta esto.
        std::future::pending().await
    }

    async fn recibir_uno(&self, sesion: &Sesion, conexion: u64, mut llegada: Llegada, mut vuelta: Vuelta) {
        let entra = match self.no_entra(sesion.par()) {
            Some(no) => Err(no),
            None => match timeout(self.plazos().oferta, llegada.oferta()).await {
                Ok(Ok(oferta)) => self.llega(conexion, sesion.par(), oferta),
                Ok(Err(Falla::NoVale(no))) => Err(no),
                // Se arrepintió antes de decir qué era.
                Ok(Err(_)) => return,
                Err(_) => Err(Respuesta::NoValida),
            },
        };
        let (n, oferta, mut contesta) = match entra {
            Ok(entra) => entra,
            Err(no) => return vuelta.despedir(&no.codificar()).await,
        };
        let respuesta = select! {
            biased;
            respuesta = &mut contesta => respuesta.ok(),
            // Hasta contestar no se lee nada más: un byte de más ya no vale.
            falla = llegada.vigilar() => {
                self.retirar(n, sesion.final_de(falla));
                contesta.try_recv().ok()
            }
            _ = self.acabado(n) => contesta.try_recv().ok(),
        };
        let Some(respuesta) = respuesta else { return };
        let Respuesta::Acepta(aceptados) = respuesta else {
            return vuelta.despedir(&respuesta.codificar()).await;
        };
        // También el sí espera aquí dentro: si nadie lo recoge, vence el plazo.
        let recibe = async {
            vuelta.decir(&respuesta.codificar()).await;
            self.recibir_archivos(n, &oferta, aceptados, &mut llegada, &mut vuelta).await
        };
        let fin = select! {
            fin = self.acabado(n) => fin,
            fin = recibe => match fin {
                Ok(()) => Final::Listo,
                Err(falla) => sesion.final_de(falla),
            },
        };
        self.terminar(n, fin);
        vuelta.despedir(&[FINAL, Motivo::from(fin) as u8]).await;
    }

    async fn recibir_archivos(
        &self,
        n: u32,
        oferta: &Arc<Oferta>,
        aceptados: u128,
        llegada: &mut Llegada,
        vuelta: &mut Vuelta,
    ) -> Result<(), Falla> {
        for i in indices(aceptados) {
            let (cola, trozos) = channel(EN_COLA);
            self.empieza(n, i, Cola::Escribir(trozos));
            // Sin cola, el disco ya no quiere más: lo que falte de este se tira.
            let mut cola = Some(cola);
            let mut falta = oferta.archivos()[i].tamano;
            let mut dicho = false;
            loop {
                let tramo = llegada.tramo().await?;
                let mut ultimo = false;
                match &tramo {
                    Tramo::Bytes(bytes) => {
                        // Más de lo anunciado: se corta todo.
                        falta = falta.checked_sub(bytes.len() as u64).ok_or(NO_VALE)?;
                        let como = self.avanza(n, i, bytes.len(), false).filter(|_| !dicho);
                        if let Some(como) = como {
                            vuelta.decir(&[i as u8, como as u8]).await;
                            dicho = true;
                        }
                    }
                    Tramo::Acabo(entero) => {
                        ultimo = true;
                        if *entero && falta != 0 {
                            // Dice que está entero y no lo está: el disco lo borra.
                            cola = None;
                        }
                    }
                }
                let entero = matches!(tramo, Tramo::Acabo(true));
                if let Some(c) = &cola && c.send(tramo).await.is_err() {
                    cola = None;
                }
                if ultimo {
                    if entero && cola.is_some() {
                        self.guardando(n, i);
                    }
                    break;
                }
            }
            drop(cola);
            if !dicho {
                let como = select! {
                    como = self.resultado(n, i) => como,
                    falla = llegada.vigilar() => return Err(falla),
                };
                vuelta.decir(&[i as u8, como as u8]).await;
            }
        }
        // Lo que ya llegó de más también se mira. Lo guardado se queda.
        match timeout(Duration::ZERO, llegada.vigilar()).await {
            Ok(falla) => Err(falla),
            Err(_) => Ok(()),
        }
    }
}
