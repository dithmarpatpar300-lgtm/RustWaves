//! La PC y el celular de verdad, conectados dentro de esta máquina.
//!
//! La PC es `pc::recepcion::atender` (lo mismo que corre el programa) sobre la
//! `Mezcla` del [`Motor`] de verdad. Lo que se cambia es lo que tocaría la
//! máquina: la salida de sonido, que no existe, y la captura, que es inventada.
//! El celular es `rustwaves::puerta`, lo que llama Kotlin.

use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use banco::corte::Puente;
use enlace::confianza::Confianza;
use enlace::identidad::Identidad;
use enlace::invitacion::Invitacion;
use enlace::sesion::{Pide, Servidor};
use pc::captura::Capturar;
use pc::motor::{Motor, Opciones, Oyente, Vista};
use pc::{Mezcla, cerrojo};
use rustwaves::puerta;
use tokio::runtime::Runtime;

use crate::Falla;
use crate::sistema::{adelantar, hilos};

/// Ninguna salida se llama así: el motor no la encuentra y no abre ninguna.
const SIN_SALIDA: &str = "salida-que-no-existe-del-laboratorio";
const PLAZO: Duration = Duration::from_secs(10);

pub struct Pareja {
    pub mezcla: Arc<Mezcla>,
    pub motor: Option<Motor>,
    vista: Arc<Mutex<Vista>>,
    pub puente: Option<Puente>,
    /// El celular, por su número: cambia al volver a abrirlo.
    celular: AtomicI64,
    identidad: Vec<u8>,
    guardada: String,
    servidor: Arc<Servidor>,
    entorno: Option<Runtime>,
}

/// Espera a que pase algo, sin pasar de `plazo`; cuánto tardó.
pub fn hasta(que: &str, plazo: Duration, cumple: impl Fn() -> bool) -> Result<Duration, Falla> {
    let desde = Instant::now();
    while !cumple() {
        if desde.elapsed() > plazo {
            return Err(format!("no pasó en {} s: {que}", plazo.as_secs()).into());
        }
        thread::sleep(Duration::from_millis(2));
    }
    Ok(desde.elapsed())
}

impl Pareja {
    /// `con_motor`: sin él, el celular puede mandar su música sin que el motor
    /// abra una salida de verdad; pero no hay «Enviar».
    pub fn nueva(carpeta: &Path, con_motor: bool, con_puente: bool, captura: Capturar) -> Result<Pareja, Falla> {
        let motor = if con_motor {
            let opciones = Opciones {
                salida: Some(SIN_SALIDA.into()),
                // Otra dirección de esta misma máquina: el puerto fijo no choca con
                // las copias que usen 127.0.0.1.
                ip: Some("127.0.0.71".parse()?),
                carpeta: carpeta.join("motor"),
                escondida: true,
                sin_enviar: false,
            };
            std::fs::create_dir_all(&opciones.carpeta)?;
            Some(Motor::arrancar(opciones, Oyente { cambio: Box::new(|| ()), decir: Box::new(|_| ()) })?)
        } else {
            None
        };
        let mezcla = motor.as_ref().map_or_else(|| Arc::new(Mezcla::nueva(Duration::ZERO)), |m| m.mezcla.clone());
        let vista = Arc::<Mutex<Vista>>::default();
        let entorno = pc::prioridad::entorno()?;
        let servidor = {
            let _dentro = entorno.enter();
            let confianza = Confianza::cargar(&carpeta.join("confianza.txt"))?;
            Arc::new(Servidor::abrir(Identidad::nueva()?, confianza, "127.0.0.1:0".parse()?)?)
        };
        let suya = vista.clone();
        let avisar = move |aviso| cerrojo(&suya).aplicar(&aviso);
        entorno.spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), Some(captura), avisar));

        let mut invitacion = servidor.invitar()?;
        let puente = if con_puente { Some(Puente::hacia(invitacion.direccion)?) } else { None };
        if let Some(puente) = &puente {
            invitacion = Invitacion { direccion: puente.direccion, ..invitacion };
        }
        let identidad = puerta::identidad_nueva()?;
        let antes = hilos();
        // Otro hilo hace de persona: escribe en la PC el número que enseña el celular.
        let intento = puerta::intento();
        let persona = thread::spawn({
            let servidor = servidor.clone();
            move || {
                let hay = hasta("el celular enseña su número", PLAZO, || puerta::numero(intento) >= 0).is_ok();
                let pide = servidor.pide().borrow().clone();
                if let (true, Pide::Pregunta(quien)) = (hay, pide) {
                    let n = (puerta::numero(intento) & 0xffff) as u16;
                    servidor.contestar(quien.n, [1000, 100, 10, 1].map(|peso| b'0' + (n / peso % 10) as u8));
                }
            }
        });
        let entra = puerta::emparejar(intento, &identidad, &invitacion.to_texto(), "", "Banco");
        let _ = persona.join();
        let (id, guardada) = entra.map_err(|e| format!("no se emparejó: {e:?}"))?;
        adelantar(&antes);
        let pareja = Pareja {
            mezcla,
            motor,
            vista,
            puente,
            celular: AtomicI64::new(id),
            identidad,
            guardada,
            servidor,
            entorno: Some(entorno),
        };
        pareja.esperar_a_la_pc()?;
        Ok(pareja)
    }

    pub fn celular(&self) -> i64 {
        self.celular.load(Relaxed)
    }

    pub fn conectado(&self) -> bool {
        puerta::estado(self.celular()) == 1
    }

    fn esperar_a_la_pc(&self) -> Result<Duration, Falla> {
        hasta("la PC dice qué es", PLAZO, || self.conectado() && puerta::sabe_parlante(self.celular()) == 1)
    }

    /// La persona cierra la app del celular.
    pub fn cerrar_celular(&self) {
        puerta::cerrar(self.celular());
    }

    /// Y la vuelve a abrir. Con lo guardado al emparejar, que no lleva el nombre de
    /// la PC: así no la busca por la red de casa.
    pub fn abrir_celular(&self) -> Result<Duration, Falla> {
        let antes = hilos();
        self.celular.store(puerta::reconectar(&self.identidad, &self.guardada)?, Relaxed);
        adelantar(&antes);
        self.esperar_a_la_pc()
    }

    /// Enciende el micrófono en el celular.
    pub fn hablar(&self) {
        puerta::avisar(self.celular(), 1, "Celular de laboratorio");
    }

    /// Pide oír la PC y espera a que la PC lo mande.
    pub fn oir(&self) -> Result<Duration, Falla> {
        hasta("la PC cuenta del parlante", PLAZO, || puerta::parlante(self.celular()) >= 0)?;
        puerta::oir(self.celular(), true);
        hasta("la PC manda su sonido", PLAZO, || cerrojo(&self.vista).oido)
    }

    /// Lo que la ventana pide en cada cuadro.
    pub fn vista(&self) -> Vista {
        self.motor.as_ref().map_or_else(|| cerrojo(&self.vista).clone(), Motor::vista)
    }
}

impl Drop for Pareja {
    fn drop(&mut self) {
        puerta::cerrar(self.celular());
        self.servidor.cerrar();
        drop(self.motor.take());
        if let Some(entorno) = self.entorno.take() {
            entorno.shutdown_timeout(Duration::from_secs(2));
        }
    }
}
