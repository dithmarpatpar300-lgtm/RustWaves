//! A dónde va el sonido: a una salida del sistema o a ninguna parte pero al
//! mismo compás.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

use audio::{FRECUENCIA, MUESTRAS};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

pub use crate::plataforma::CABLE;
use crate::musica::ReproductorMusica;
use crate::plataforma::{anfitrion, formato, nombre, se_oye};
use crate::{Mezcla, Reproductor, TRAMA, Testigo, a_compas, prioridad};

#[derive(Debug, PartialEq)]
pub enum Destino {
    /// Para medir sin sonido.
    Muda,
    /// La salida por defecto del sistema.
    Altavoz,
    /// La primera cuyo nombre contenga este texto.
    Nombrada(String),
}

/// Sin `--salida`: el cable si lo hay; si no, la salida del sistema.
pub fn por_defecto(nombres: &[String]) -> Destino {
    let cable = CABLE.to_lowercase();
    if nombres.iter().any(|n| n.to_lowercase().contains(&cable)) {
        Destino::Nombrada(CABLE.to_string())
    } else {
        Destino::Altavoz
    }
}

/// Si es una de las entradas del cable: lo que suene ahí entra al micrófono
/// virtual.
pub fn es_el_cable(nombre: &str) -> bool {
    nombre.to_lowercase().starts_with("cable in")
}

/// Si el sonido del sistema está saliendo ahora por el cable.
pub fn suena_por_el_cable() -> bool {
    let por_defecto = anfitrion().ok().and_then(|h| h.default_output_device());
    por_defecto.is_some_and(|d| es_el_cable(&nombre(&d)))
}

/// Los nombres de las salidas de sonido.
pub fn salidas() -> Result<Vec<String>, Box<dyn Error>> {
    Ok(anfitrion()?.output_devices()?.map(|d| nombre(&d)).collect())
}

fn dispositivo(destino: &Destino) -> Result<cpal::Device, Box<dyn Error>> {
    let host = anfitrion()?;
    let hallado = match destino {
        Destino::Nombrada(texto) => {
            let texto = texto.to_lowercase();
            host.output_devices()?.find(|d| nombre(d).to_lowercase().contains(&texto))
        }
        _ => host.default_output_device().filter(se_oye),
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
    let (config, formato) = formato(&dispositivo)?;
    let reproductor = Reproductor::nuevo(mezcla.clone(), config.sample_rate, testigo)?;
    let stream = match formato {
        cpal::SampleFormat::F32 => emitir_en::<f32>(&dispositivo, config, reproductor)?,
        cpal::SampleFormat::I16 => emitir_en::<i16>(&dispositivo, config, reproductor)?,
        otro => return Err(format!("formato de salida no previsto: {otro}").into()),
    };
    stream.play()?;
    Ok(Salida::Altavoz(stream))
}

/// Una salida donde puede sonar el celular: lo que la distingue para el sistema
/// y el nombre con que se enseña, que puede repetirse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aparato {
    pub id: String,
    pub nombre: String,
}

fn identidad(salida: &cpal::Device) -> Option<String> {
    salida.id().ok().map(|id| id.id().to_string())
}

/// Las salidas donde puede sonar el celular: todas menos las del cable.
pub fn salidas_de_musica() -> Vec<Aparato> {
    let Some(todas) = anfitrion().ok().and_then(|h| h.output_devices().ok()) else { return Vec::new() };
    // El cable se reconoce por `nombre`, que en Linux no es el que se enseña.
    sin_el_cable(todas.filter_map(|d| {
        let visible = d.description().ok()?.name().to_string();
        Some((nombre(&d), Aparato { id: identidad(&d)?, nombre: visible }))
    }))
}

fn sin_el_cable(todas: impl Iterator<Item = (String, Aparato)>) -> Vec<Aparato> {
    let cable = CABLE.to_lowercase();
    let sirve = |(n, _): &(String, Aparato)| !es_el_cable(n) && !n.to_lowercase().contains(&cable);
    let mut hay: Vec<Aparato> = todas.filter(sirve).map(|(_, aparato)| aparato).collect();
    // A los repetidos, un número delante: por la derecha se recortan.
    for n in (1..hay.len()).rev() {
        let antes = hay[..n].iter().filter(|a| a.nombre == hay[n].nombre).count();
        if antes > 0 {
            hay[n].nombre = format!("({}) {}", antes + 1, hay[n].nombre);
        }
    }
    hay
}

/// Dónde suena: la elegida si está; si no, la general del sistema; si no, otra.
/// Nunca el cable del micrófono, que no está entre las que `hay`. `None` si no
/// hay ninguna.
pub fn destino_de_musica(elegida: Option<&str>, por_defecto: Option<&str>, hay: &[Aparato]) -> Option<String> {
    let preferida = [elegida, por_defecto].into_iter().flatten().find_map(|id| hay.iter().find(|a| a.id == id));
    preferida.or(hay.first()).map(|a| a.id.clone())
}

/// La identidad de la salida general del sistema.
pub fn general() -> Option<String> {
    identidad(&anfitrion().ok()?.default_output_device()?)
}

/// Abre la salida con esa identidad para tocar la música del celular.
pub fn abrir_musica(mezcla: &Arc<Mezcla>, elegida: &str) -> Result<Salida, Box<dyn Error>> {
    let dispositivo = anfitrion()?.output_devices()?.find(|d| identidad(d).as_deref() == Some(elegida));
    let dispositivo = dispositivo.ok_or("no se encontró la salida de sonido")?;
    let (mut config, formato) = formato(&dispositivo)?;
    // En Linux el formato se pide, y el de la voz es mono.
    if cfg!(target_os = "linux") {
        config.channels = 2;
    }
    let reproductor = ReproductorMusica::nuevo(mezcla.clone(), config.sample_rate)?;
    let stream = match formato {
        cpal::SampleFormat::F32 => emitir_musica_en::<f32>(&dispositivo, config, reproductor)?,
        cpal::SampleFormat::I16 => emitir_musica_en::<i16>(&dispositivo, config, reproductor)?,
        otro => return Err(format!("formato de salida no previsto: {otro}").into()),
    };
    stream.play()?;
    Ok(Salida::Altavoz(stream))
}

fn emitir_musica_en<T: SizedSample + FromSample<f32>>(
    dispositivo: &cpal::Device,
    config: cpal::StreamConfig,
    mut reproductor: ReproductorMusica,
) -> Result<cpal::Stream, Box<dyn Error>> {
    let canales = usize::from(config.channels);
    let mut estereo = Vec::with_capacity(2 * config.sample_rate as usize);
    let rota = reproductor.mezcla();
    Ok(dispositivo.build_output_stream(
        config,
        move |datos: &mut [T], _: &cpal::OutputCallbackInfo| {
            estereo.resize(2 * (datos.len() / canales), 0.0);
            reproductor.llenar(&mut estereo);
            repartir(&estereo, datos, canales);
        },
        // Con su propia bandera: la voz no se toca.
        move |e| {
            if mata_la_salida(e.kind()) {
                rota.musica_rota.store(true, Ordering::Relaxed);
            }
        },
        None,
    )?)
}

/// Pone izquierda y derecha en los dos primeros canales y calla el resto; a un
/// dispositivo mono le llega el promedio.
fn repartir<T: SizedSample + FromSample<f32>>(estereo: &[f32], datos: &mut [T], canales: usize) {
    for (cuadro, &[izquierda, derecha]) in datos.chunks_mut(canales).zip(estereo.as_chunks::<2>().0) {
        match cuadro {
            [uno] => *uno = T::from_sample((izquierda + derecha) / 2.0),
            [i, d, resto @ ..] => {
                (*i, *d) = (T::from_sample(izquierda), T::from_sample(derecha));
                resto.fill(T::from_sample(0.0));
            }
            [] => {}
        }
    }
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
    use super::{Aparato, Destino, destino_de_musica, mata_la_salida, por_defecto, sin_el_cable};
    use cpal::ErrorKind;

    #[cfg(target_os = "linux")]
    #[test]
    fn con_el_microfono_puesto_la_voz_va_a_su_salida() {
        let nombres = ["alsa_output.pci-0000.analog-stereo".to_string(), "rustwaves_interno".to_string()];
        assert_eq!(por_defecto(&nombres), Destino::Nombrada("rustwaves_interno".to_string()));
        assert_eq!(por_defecto(&nombres[..1]), Destino::Altavoz);
    }

    #[cfg(windows)]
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
    fn cualquiera_de_las_entradas_del_cable_cuenta_como_cable() {
        for n in ["CABLE Input (VB-Audio Virtual Cable)", "CABLE In 16ch (VB-Audio Virtual Cable)", "cable input"] {
            assert!(super::es_el_cable(n), "{n}");
        }
        for n in ["Speakers (Realtek(R) Audio)", "Cableado (USB Audio)", ""] {
            assert!(!super::es_el_cable(n), "{n}");
        }
    }

    #[test]
    fn la_musica_suena_en_la_elegida_y_nunca_en_el_cable() {
        // El nombre con que se reconoce el cable, la identidad y lo que se enseña.
        let cable = if cfg!(windows) { "CABLE Input (VB-Audio Virtual Cable)" } else { "rustwaves_interno" };
        let todas = [
            (cable, "{0}", "RustWaves-interno"),
            ("CABLE In 16ch (VB-Audio Virtual Cable)", "{1}", "CABLE In 16ch"),
            ("alsa_output.hdmi1", "{2}", "Monitor"),
            ("alsa_output.hdmi2", "{3}", "Monitor"),
        ];
        let aparato = |id: &str, nombre: &str| Aparato { id: id.into(), nombre: nombre.into() };
        let hay = sin_el_cable(todas.map(|(n, id, visible)| (n.to_string(), aparato(id, visible))).into_iter());
        assert_eq!(hay, [aparato("{2}", "Monitor"), aparato("{3}", "(2) Monitor")]);
        let destino = |elegida, general| destino_de_musica(elegida, general, &hay);
        let es = |id: &str| Some(id.to_string());
        // Con el mismo nombre, manda la identidad.
        assert_eq!(destino(Some("{3}"), Some("{2}")), es("{3}"));
        assert_eq!(destino(Some("desenchufada"), Some("{3}")), es("{3}"));
        assert_eq!(destino(None, Some("{3}")), es("{3}"));
        // Ni como la general del sistema ni como la elegida.
        assert_eq!(destino(None, Some("{0}")), es("{2}"));
        assert_eq!(destino(Some("{1}"), Some("{0}")), es("{2}"));
        assert_eq!(destino(None, None), es("{2}"));
        assert_eq!(destino_de_musica(Some("{0}"), Some("{0}"), &[]), None);
    }

    #[test]
    fn un_mono_recibe_el_promedio_y_los_demas_canales_callan() {
        let estereo = [0.5, -0.25, 1.0, 0.0];
        let mut cuatro = [9.0f32; 8];
        super::repartir(&estereo, &mut cuatro, 4);
        assert_eq!(cuatro, [0.5, -0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let mut dos = [9.0f32; 4];
        super::repartir(&estereo, &mut dos, 2);
        assert_eq!(dos, estereo);
        let mut uno = [9.0f32; 2];
        super::repartir(&estereo, &mut uno, 1);
        assert_eq!(uno, [0.125, 0.5]);
    }

    #[test]
    fn solo_los_avisos_dejan_viva_la_salida() {
        assert!(mata_la_salida(ErrorKind::DeviceNotAvailable));
        assert!(mata_la_salida(ErrorKind::HostUnavailable));
        assert!(mata_la_salida(ErrorKind::BackendError));
        assert!(!mata_la_salida(ErrorKind::Xrun));
    }
}
