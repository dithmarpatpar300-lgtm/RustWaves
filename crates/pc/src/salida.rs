//! A dónde va el sonido: a una salida de Windows o a ninguna parte pero al
//! mismo compás.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

use audio::{FRECUENCIA, MUESTRAS};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

use crate::{Mezcla, Reproductor, TRAMA, Testigo, a_compas, prioridad};

#[derive(Debug, PartialEq)]
pub enum Destino {
    /// Para medir sin sonido.
    Muda,
    /// La salida por defecto de Windows.
    Altavoz,
    /// La primera cuyo nombre contenga este texto.
    Nombrada(String),
}

/// La entrada del cable virtual (VB-CABLE): lo que llega sale por «CABLE
/// Output», que las demás aplicaciones usan como micrófono.
pub const CABLE: &str = "CABLE Input";

/// Sin `--salida`: el cable si está instalado; si no, la salida de Windows.
pub fn por_defecto(nombres: &[String]) -> Destino {
    let cable = CABLE.to_lowercase();
    if nombres.iter().any(|n| n.to_lowercase().contains(&cable)) {
        Destino::Nombrada(CABLE.to_string())
    } else {
        Destino::Altavoz
    }
}

fn nombre(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_default()
}

/// Los nombres de las salidas de sonido de Windows.
pub fn salidas() -> Result<Vec<String>, Box<dyn Error>> {
    Ok(cpal::default_host().output_devices()?.map(|d| nombre(&d)).collect())
}

fn dispositivo(destino: &Destino) -> Result<cpal::Device, Box<dyn Error>> {
    let host = cpal::default_host();
    let hallado = match destino {
        Destino::Nombrada(texto) => {
            let texto = texto.to_lowercase();
            host.output_devices()?.find(|d| nombre(d).to_lowercase().contains(&texto))
        }
        _ => host.default_output_device(),
    };
    Ok(hallado.ok_or("no se encontró la salida de sonido")?)
}

/// Mientras exista, suena. El hilo mudo termina solo al pedirse el fin.
pub enum Salida {
    Altavoz(cpal::Stream),
    Muda,
}

pub fn abrir(mezcla: &Arc<Mezcla>, destino: Destino, testigo: Option<Testigo>) -> Result<Salida, Box<dyn Error>> {
    if let Destino::Muda = destino {
        let mut reproductor = Reproductor::nuevo(mezcla.clone(), FRECUENCIA, testigo)?;
        let mezcla = mezcla.clone();
        thread::spawn(move || {
            prioridad::subir();
            let mut bloque = [0.0; MUESTRAS];
            a_compas(&mezcla, TRAMA, || reproductor.llenar(&mut bloque));
        });
        return Ok(Salida::Muda);
    }
    let dispositivo = dispositivo(&destino)?;
    let config = dispositivo.default_output_config()?;    let reproductor = Reproductor::nuevo(mezcla.clone(), config.sample_rate(), testigo)?;
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => emitir_en::<f32>(&dispositivo, config.into(), reproductor)?,
        cpal::SampleFormat::I16 => emitir_en::<i16>(&dispositivo, config.into(), reproductor)?,
        otro => return Err(format!("formato de salida no previsto: {otro}").into()),
    };
    stream.play()?;
    Ok(Salida::Altavoz(stream))
}

/// Ante cualquier error la librería cierra la salida, salvo estos avisos.
fn mata_la_salida(error: cpal::ErrorKind) -> bool {
    use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    !matches!(error, Xrun | RealtimeDenied | DeviceChanged)
}

fn emitir_en<T: SizedSample + FromSample<f32>>(
    dispositivo: &cpal::Device,
    config: cpal::StreamConfig,
    mut reproductor: Reproductor,
) -> Result<cpal::Stream, Box<dyn Error>> {
    let canales = usize::from(config.channels);
    let mut mono = Vec::with_capacity(config.sample_rate as usize);
    let mezcla = reproductor.mezcla();
    let rota = mezcla.clone();
    Ok(dispositivo.build_output_stream(
        config,
        move |datos: &mut [T], info: &cpal::OutputCallbackInfo| {
            let momento = info.timestamp();
            mezcla.anotar_salida(datos.len() / canales, momento.playback.duration_since(momento.callback));
            mono.resize(datos.len() / canales, 0.0);
            reproductor.llenar(&mut mono);
            for (cuadro, muestra) in datos.chunks_mut(canales).zip(&mono) {
                cuadro.fill(T::from_sample(*muestra));
            }
        },
        // Sin escribir aquí: la consola puede estar congelada.
        move |e| {
            if mata_la_salida(e.kind()) {
                if let Ok(mut fallo) = rota.fallo_salida.try_lock() {
                    *fallo = Some(e.to_string());
                }
                rota.salida_rota.store(true, Ordering::Relaxed);
            }
        },
        None,
    )?)
}

#[cfg(test)]
mod pruebas {
    use super::{Destino, mata_la_salida, por_defecto};
    use cpal::ErrorKind;

    #[test]
    fn con_vb_cable_instalado_la_voz_va_al_cable() {
        let nombres = [
            "Speakers (Realtek(R) Audio)".to_string(),
            "CABLE In 16ch (VB-Audio Virtual Cable)".to_string(),
            "CABLE Input (VB-Audio Virtual Cable)".to_string(),
        ];
        assert_eq!(por_defecto(&nombres), Destino::Nombrada("CABLE Input".to_string()));
        assert_eq!(por_defecto(&nombres[..1]), Destino::Altavoz);
    }

    #[test]
    fn solo_los_avisos_dejan_viva_la_salida() {
        assert!(mata_la_salida(ErrorKind::DeviceNotAvailable));
        assert!(mata_la_salida(ErrorKind::HostUnavailable));
        assert!(mata_la_salida(ErrorKind::BackendError));
        assert!(!mata_la_salida(ErrorKind::Xrun));
    }
}
