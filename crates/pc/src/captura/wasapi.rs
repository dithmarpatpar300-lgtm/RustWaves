//! La captura de Windows: el «loopback por proceso», que entrega o la mezcla de
//! todo lo que suena menos lo de este proceso, o solo lo de las apps que se le
//! digan.

use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use audio::MUESTRAS_MUSICA;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
    IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient, PROCESS_LOOPBACK_MODE,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVE_FORMAT_PCM, WAVEFORMATEX,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{IUnknown, Interface, Ref, implement};

use super::juntas::Juntas;
use super::{EnMarcha, Entrega, Fuente, Guardia, Toma};

/// Lo que se espera a que Windows entregue la captura.
const ESPERA: Duration = Duration::from_secs(3);
/// Cada cuánto, como mucho, se mira si hay que parar.
const VUELTA_MS: u32 = 10;
/// Con «Por app», sin nada que entregar en este tiempo se manda silencio: el
/// celular no debe notar un hueco.
const HUECO: Duration = Duration::from_millis(40);
const TROZO: Duration = Duration::from_millis(10);
/// Un hueco mayor no se rellena: si la PC durmió, sería mandar de golpe el
/// silencio de todo ese rato.
const MAX_HUECO: Duration = Duration::from_secs(1);
/// Si Windows no contesta en este tiempo, no se captura.
const ARRANQUE: Duration = Duration::from_secs(10);

struct Captura {
    sigue: Arc<AtomicBool>,
    caida: Arc<AtomicBool>,
    sin_abrir: Vec<u16>,
    hilo: Option<thread::JoinHandle<()>>,
}

impl EnMarcha for Captura {
    fn caida(&self) -> bool {
        self.caida.load(Ordering::Relaxed)
    }

    fn sin_abrir(&self) -> &[u16] {
        &self.sin_abrir
    }
}

impl Drop for Captura {
    fn drop(&mut self) {
        self.sigue.store(false, Ordering::Relaxed);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

pub fn capturar(fuente: &Fuente, entrega: Entrega) -> Result<Guardia, String> {
    let sigue = Arc::new(AtomicBool::new(true));
    let caida = Arc::new(AtomicBool::new(false));
    let (suya, su_caida) = (sigue.clone(), caida.clone());
    let fuente = fuente.clone();
    let (listo, arranque) = mpsc::channel();
    let hilo = thread::Builder::new()
        .name("captura".into())
        .spawn(move || hilo(&fuente, entrega, &suya, &su_caida, &listo))
        .map_err(|e| e.to_string())?;
    let mut captura = Captura { sigue, caida, sin_abrir: Vec::new(), hilo: Some(hilo) };
    // Se vuelve cuando ya captura, o con el motivo si no se pudo.
    match arranque.recv_timeout(ARRANQUE) {
        Ok(listo) => captura.sin_abrir = listo?,
        Err(_) => {
            // Atascado en Windows: se deja el hilo, que esperarlo colgaría.
            captura.hilo = None;
            return Err("la captura no arrancó".into());
        }
    }
    Ok(Box::new(captura))
}

/// Las apps que no se pudieron capturar, o el motivo de no capturar nada.
type Listo = mpsc::Sender<Result<Vec<u16>, String>>;

fn hilo(fuente: &Fuente, entrega: Entrega, sigue: &AtomicBool, caida: &AtomicBool, listo: &Listo) {
    // SAFETY: se abre COM en este hilo y se cierra al salir, con todo soltado.
    unsafe {
        if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
            let _ = listo.send(Err(e.message()));
            return;
        }
        let hecho = Evento::nuevo().and_then(|hay| match fuente {
            Fuente::Todo => todo(&hay, entrega, sigue, listo),
            Fuente::Apps(tomas) => apps(tomas, &hay, entrega, sigue, listo),
        });
        if let Err(e) = hecho {
            // Antes de arrancar lo lee quien espera; a medias, la marca.
            caida.store(true, Ordering::Relaxed);
            let _ = listo.send(Err(e.message()));
        }
        CoUninitialize();
    }
}

fn avisar_listo(listo: &Listo, sin_abrir: Vec<u16>) -> impl Sized {
    let _ = listo.send(Ok(sin_abrir));
    audio_thread_priority::promote_current_thread_to_real_time(480, audio::FRECUENCIA)
}

/// Junta lo que llega en trozos de 10 ms hasta que se pida parar.
fn todo(hay: &Evento, mut entrega: Entrega, sigue: &AtomicBool, listo: &Listo) -> windows::core::Result<()> {
    // SAFETY: no recibe nada.
    let propio = unsafe { GetCurrentProcessId() };
    let abierta = Abierta::nueva(propio, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, false, hay)?;
    let _prioridad = avisar_listo(listo, Vec::new());
    let mut trozo = [0i16; MUESTRAS_MUSICA];
    let mut llenas = 0;
    while sigue.load(Ordering::Relaxed) {
        hay.esperar();
        abierta.leer(|datos: Option<&[i16]>, n| {
            for i in 0..n {
                trozo[llenas] = datos.map_or(0, |d| d[i]);
                llenas += 1;
                if llenas == MUESTRAS_MUSICA {
                    entrega(&trozo, &[]);
                    llenas = 0;
                }
            }
        })?;
    }
    Ok(())
}

/// Captura cada app por separado, en coma flotante porque llegan casi mudas, y
/// entrega la suma.
fn apps(tomas: &[Toma], hay: &Evento, mut entrega: Entrega, sigue: &AtomicBool, listo: &Listo) -> windows::core::Result<()> {
    // Una app que no abre no impide mandar las demás, pero se dice si sigue
    // abierta: quedaría muda en la PC y en el celular.
    let (mut abiertas, mut sin_abrir) = (Vec::new(), Vec::new());
    for t in tomas {
        match Abierta::nueva(t.pid, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, true, hay) {
            Ok(abierta) => abiertas.push((abierta, *t)),
            Err(_) if vive(t.pid) => sin_abrir.push(t.app),
            Err(_) => {}
        }
    }
    let mut juntas = Juntas::nuevas(abiertas.iter().map(|(_, t)| (t.app, t.ganancia)));
    let _prioridad = avisar_listo(listo, sin_abrir);
    let mut ultimo = Instant::now();
    while sigue.load(Ordering::Relaxed) {
        hay.esperar();
        for (i, (abierta, toma)) in abiertas.iter().enumerate() {
            let leido = abierta.leer(|datos: Option<&[f32]>, n| match datos {
                Some(d) => juntas.meter(i, d),
                None => juntas.meter(i, &vec![0.0; n]),
            });
            // La de una app recién cerrada se queda callada; otro fallo tumba
            // la captura.
            if let Err(e) = leido
                && vive(toma.pid)
            {
                return Err(e);
            }
        }
        while let Some(trozo) = juntas.sacar() {
            entrega(&trozo, &juntas.medidas());
            ultimo = Instant::now();
        }
        rellenar(&mut ultimo, Instant::now, sigue, || {
            let resto = juntas.resto();
            entrega(&resto, &juntas.medidas());
        });
    }
    Ok(())
}

/// Pone los trozos que faltan desde el `ultimo` para que no se note un hueco. Uno
/// de más de `MAX_HUECO` se salta: se sigue desde ahora.
fn rellenar(ultimo: &mut Instant, reloj: impl Fn() -> Instant, sigue: &AtomicBool, mut poner: impl FnMut()) {
    while sigue.load(Ordering::Relaxed) {
        let ahora = reloj();
        let hueco = ahora.saturating_duration_since(*ultimo);
        if hueco > MAX_HUECO {
            *ultimo = ahora;
            return;
        }
        if hueco < HUECO {
            return;
        }
        poner();
        *ultimo += TROZO;
    }
}

/// Si ese proceso sigue abierto.
fn vive(pid: u32) -> bool {
    // SAFETY: el proceso se abre solo para saber que está y se cierra aquí.
    unsafe {
        let Ok(proceso) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let _ = CloseHandle(proceso);
    }
    true
}

/// El evento con el que Windows avisa de que hay sonido.
struct Evento(HANDLE);

impl Evento {
    fn nuevo() -> windows::core::Result<Evento> {
        // SAFETY: un evento propio, sin nombre.
        unsafe { CreateEventW(None, false, false, None).map(Evento) }
    }

    fn esperar(&self) {
        // SAFETY: el evento vive mientras `self`.
        unsafe { WaitForSingleObject(self.0, VUELTA_MS) };
    }
}

impl Drop for Evento {
    fn drop(&mut self) {
        // SAFETY: lo creó `nuevo` y nadie más lo cierra.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Aviso(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Aviso_Impl {
    fn ActivateCompleted(&self, _: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// El cliente de sonido del árbol de `pid`, o de todo lo demás, según `modo`.
fn activar(pid: u32, modo: PROCESS_LOOPBACK_MODE) -> windows::core::Result<IAudioClient> {
    // En el montón: si Windows no contesta, debe seguir ahí.
    let mut parametros = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: modo },
        },
    });
    let bloque = BLOB { cbSize: size_of_val(&*parametros) as u32, pBlobData: (&raw mut *parametros).cast() };
    // No debe liberarse: apunta a `parametros`, que es de esta función.
    let pedido = Box::new(ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 { blob: bloque },
            }),
        },
    }));
    let (hecho, espera) = mpsc::channel();
    let aviso: IActivateAudioInterfaceCompletionHandler = Aviso(hecho).into();
    // SAFETY: `pedido` y `parametros` viven hasta que Windows contesta, que se
    // espera aquí mismo; el resultado se pide después del aviso.
    unsafe {
        let operacion = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const **pedido),
            &aviso,
        )?;
        if espera.recv_timeout(ESPERA).is_err() {
            // Windows aún puede leer lo pedido: no se libera.
            std::mem::forget((pedido, parametros));
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
        }
        let mut resultado = windows::core::HRESULT::default();
        let mut interfaz: Option<IUnknown> = None;
        operacion.GetActivateResult(&mut resultado, &mut interfaz)?;
        resultado.ok()?;
        interfaz.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?.cast()
    }
}

struct Abierta {
    cliente: IAudioClient,
    lector: IAudioCaptureClient,
}

impl Drop for Abierta {
    fn drop(&mut self) {
        // SAFETY: la interfaz es válida.
        let _ = unsafe { self.cliente.Stop() };
    }
}

impl Abierta {
    /// Capturando ya, en estéreo a 48 kHz: coma flotante o enteros de 16.
    fn nueva(pid: u32, modo: PROCESS_LOOPBACK_MODE, flotante: bool, hay: &Evento) -> windows::core::Result<Abierta> {
        let cliente = activar(pid, modo)?;
        let (etiqueta, bits) = if flotante { (WAVE_FORMAT_IEEE_FLOAT, 32u16) } else { (WAVE_FORMAT_PCM, 16) };
        // Se pide ya en el formato que se usa; Windows convierte si hace falta.
        let formato = WAVEFORMATEX {
            wFormatTag: etiqueta as u16,
            nChannels: 2,
            nSamplesPerSec: audio::FRECUENCIA,
            nAvgBytesPerSec: audio::FRECUENCIA * u32::from(bits / 4),
            nBlockAlign: bits / 4,
            wBitsPerSample: bits,
            cbSize: 0,
        };
        // SAFETY: `formato` vive durante `Initialize`; el evento es propio.
        unsafe {
            cliente.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                200_000,
                0,
                &formato,
                None,
            )?;
            let lector: IAudioCaptureClient = cliente.GetService()?;
            cliente.SetEventHandle(hay.0)?;
            cliente.Start()?;
            Ok(Abierta { cliente, lector })
        }
    }

    /// Pasa cada paquete pendiente: sus muestras (`None` si es silencio) y
    /// cuántas son. `T` tiene que ser el formato con que se abrió.
    fn leer<T: Copy>(&self, mut paquete: impl FnMut(Option<&[T]>, usize)) -> windows::core::Result<()> {
        // SAFETY: entre `GetBuffer` y `ReleaseBuffer`, `datos` tiene `cuadros`
        // cuadros de dos muestras del formato pedido, alineadas.
        unsafe {
            while self.lector.GetNextPacketSize()? > 0 {
                let (mut datos, mut cuadros, mut marcas) = (std::ptr::null_mut::<u8>(), 0, 0);
                self.lector.GetBuffer(&mut datos, &mut cuadros, &mut marcas, None, None)?;
                let n = cuadros as usize * 2;
                let mudo = marcas & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                paquete((!mudo).then(|| std::slice::from_raw_parts(datos.cast::<T>(), n)), n);
                self.lector.ReleaseBuffer(cuadros)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// Cuánto hay de un tono en la señal (algoritmo de Goertzel), en amplitud.
    fn tono(senal: &[f32], hz: f32) -> f32 {
        let c = 2.0 * (std::f32::consts::TAU * hz / audio::FRECUENCIA as f32).cos();
        let (a, b) = senal.iter().fold((0.0, 0.0), |(a, b), &m| (m + c * a - b, a));
        (a * a + b * b - c * a * b).max(0.0).sqrt() * 2.0 / senal.len() as f32
    }

    /// Lo que se pone tras un hueco, y cuánto hueco queda. Se corta a las 1000.
    fn tras(hueco: Duration) -> (u32, Duration) {
        let (antes, sigue) = (Instant::now(), AtomicBool::new(true));
        let (ahora, mut ultimo, mut puestos) = (antes + hueco, antes, 0);
        rellenar(&mut ultimo, || ahora, &sigue, || {
            puestos += 1;
            assert!(puestos < 1000, "no para de rellenar");
        });
        (puestos, ahora - ultimo)
    }

    #[test]
    fn un_hueco_corto_se_rellena_y_uno_largo_se_salta() {
        let ms = Duration::from_millis;
        assert_eq!(tras(ms(39)), (0, ms(39)));
        assert_eq!(tras(ms(50)), (2, ms(30)));
        assert_eq!(tras(ms(1000)), (97, ms(30)));
        // Una PC que durmió: se sigue desde ahora.
        assert_eq!(tras(ms(1001)), (0, ms(0)));
        assert_eq!(tras(Duration::from_secs(8 * 3600)), (0, ms(0)));
    }

    #[test]
    fn si_se_pide_parar_no_se_rellena_mas() {
        let (antes, sigue) = (Instant::now(), AtomicBool::new(true));
        let (mut ultimo, mut puestos) = (antes, 0);
        rellenar(&mut ultimo, || antes + Duration::from_millis(500), &sigue, || {
            puestos += 1;
            sigue.store(puestos < 3, Ordering::Relaxed);
        });
        assert_eq!(puestos, 3);
    }

    /// El relleno con pasos en cualquier orden y un reloj de mentira, que también
    /// corre mientras se pone cada trozo.
    #[test]
    fn el_relleno_aguanta_los_pasos_en_cualquier_orden() {
        const PASOS: &[&str] = &[
            // Se rellena, llega sonido, se pide parar (o al poner un trozo) y se
            // empieza otra captura.
            "rellena", "suena", "para", "para_a_la_1", "para_a_la_50", "otra",
            // Lo que tarda en ponerse cada trozo, y la PC que se duerme a medias.
            "rapido", "lento_1ms", "lento_9ms", "lento_12ms", "duerme_a_medias",
            "10ms", "39ms", "40ms", "41ms", "50ms", "999ms", "1000ms", "1001ms", "1h",
        ];
        // De las que propuso Muse Ember, ya achicadas.
        const ESCRITAS: &str = "
            para_a_la_1 50ms rellena rellena
            999ms 50ms rellena
            1000ms duerme_a_medias rellena
            lento_12ms 999ms rellena
        ";
        const HORA: Duration = Duration::from_secs(3600);
        let ms = |t: &str| Duration::from_millis(t.trim_end_matches("ms").parse().unwrap());
        crate::secuencias::probar(PASOS, ESCRITAS, 100_000, |pasos| {
            let sigue = AtomicBool::new(true);
            let ahora = std::cell::Cell::new(Instant::now());
            // `cuenta`: hasta dónde debería estar puesto.
            let (mut ultimo, mut cuenta) = (ahora.get(), ahora.get());
            let (mut tarda, mut parar_al, mut dormir) = (Duration::ZERO, None::<u32>, false);
            for paso in pasos {
                match *paso {
                    "rellena" => {}
                    "suena" => (ultimo, cuenta) = (ahora.get(), ahora.get()),
                    "para" => sigue.store(false, Ordering::Relaxed),
                    "para_a_la_1" => parar_al = Some(1),
                    "para_a_la_50" => parar_al = Some(50),
                    "otra" => {
                        sigue.store(true, Ordering::Relaxed);
                        (ultimo, cuenta, parar_al, dormir) = (ahora.get(), ahora.get(), None, false);
                    }
                    "rapido" => tarda = Duration::ZERO,
                    "duerme_a_medias" => dormir = true,
                    "1h" => ahora.set(ahora.get() + HORA),
                    _ => match paso.strip_prefix("lento_") {
                        Some(cuanto) => tarda = ms(cuanto),
                        None => ahora.set(ahora.get() + ms(paso)),
                    },
                }
                if *paso != "rellena" {
                    continue;
                }
                let (desde, seguia, mut puestos, mut mal) = (ahora.get(), sigue.load(Ordering::Relaxed), 0u32, None);
                rellenar(&mut ultimo, || ahora.get(), &sigue, || {
                    puestos += 1;
                    let hueco = ahora.get().saturating_duration_since(cuenta);
                    if !sigue.load(Ordering::Relaxed) {
                        mal = mal.or(Some("pone un trozo tras pedir parar"));
                    } else if hueco > MAX_HUECO {
                        mal = mal.or(Some("rellena un hueco de más de un segundo"));
                    } else if hueco < HUECO {
                        mal = mal.or(Some("rellena un hueco que no se nota"));
                    }
                    cuenta += TROZO;
                    ahora.set(ahora.get() + tarda + if dormir && puestos == 2 { HORA } else { Duration::ZERO });
                    dormir &= puestos != 2;
                    parar_al = parar_al.map(|n| n - 1).filter(|n| {
                        sigue.fetch_and(*n != 0, Ordering::Relaxed);
                        *n != 0
                    });
                    if puestos > 2_000 {
                        mal = mal.or(Some("no para de rellenar"));
                        sigue.store(false, Ordering::Relaxed);
                    }
                });
                let si = |cumple: bool, mal| if cumple { Ok(()) } else { Err(mal) };
                mal.map_or(Ok(()), Err)?;
                si(seguia || puestos == 0, "rellena parada")?;
                // Si ponerlos tarda, también se pone lo que pasa mientras tanto.
                si(TROZO * puestos <= MAX_HUECO + (ahora.get() - desde), "pone más de un segundo de una vez")?;
                let salto = ultimo == ahora.get() && ultimo - cuenta > MAX_HUECO;
                si(ultimo == cuenta || salto, "pierde la cuenta")?;
                let parada = !sigue.load(Ordering::Relaxed);
                si(parada || ahora.get() - ultimo < HUECO, "deja un hueco que se nota")?;
                cuenta = ultimo;
            }
            Ok(())
        });
    }

    /// Con el sonido de verdad: solo a mano (`--ignored`), con un tono de 440 Hz
    /// sonando en otro programa. Este proceso hace sonar uno de 1000 Hz, que no
    /// debe capturarse. Lo capturado no sale de la memoria.
    #[test]
    #[ignore = "captura el sonido de la PC"]
    fn captura_lo_de_otros_programas_y_no_lo_propio() {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

        let salida = cpal::default_host().default_output_device().expect("sin salida");
        let config: cpal::StreamConfig = salida.default_output_config().unwrap().into();
        let (paso, canales) = (1000.0 / config.sample_rate as f32, usize::from(config.channels));
        let mut fase = 0.0f32;
        let propio = salida
            .build_output_stream(
                config,
                move |datos: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for cuadro in datos.chunks_mut(canales) {
                        fase = (fase + paso).fract();
                        cuadro.fill(0.02 * (std::f32::consts::TAU * fase).sin());
                    }
                },
                |_| {},
                None,
            )
            .unwrap();
        propio.play().unwrap();

        let izquierda = Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
        let suya = izquierda.clone();
        let trozos = Arc::new(AtomicUsize::new(0));
        let suyos = trozos.clone();
        let entrega: Entrega = Box::new(move |pcm, _| {
            suyos.fetch_add(1, Ordering::Relaxed);
            suya.lock().unwrap().extend(pcm.as_chunks::<2>().0.iter().map(|c| f32::from(c[0])));
        });
        let captura = capturar(&Fuente::Todo, entrega).expect("no capturó");
        thread::sleep(Duration::from_secs(2));
        drop(captura);

        let senal = izquierda.lock().unwrap();
        let (trozos, fuera, dentro) = (trozos.load(Ordering::Relaxed), tono(&senal, 440.0), tono(&senal, 1000.0));
        let cima = senal.iter().fold(0.0f32, |c, m| c.max(m.abs()));
        println!("{trozos} trozos de 10 ms; 440 Hz {fuera:.0}, 1000 Hz {dentro:.0}, cima {cima:.0}");
        assert!(trozos > 150, "{trozos}");
        assert!(fuera > 100.0 && dentro < fuera / 10.0, "440 Hz {fuera}, 1000 Hz {dentro}");
    }

    /// «Por app» sin apps manda silencio a su paso; no toca ninguna app.
    #[test]
    #[ignore = "usa la captura de Windows"]
    fn por_app_sin_ninguna_manda_silencio_a_su_paso() {
        let trozos = Arc::new(AtomicUsize::new(0));
        let suyos = trozos.clone();
        let entrega: Entrega = Box::new(move |pcm, _| {
            assert!(pcm.iter().all(|&m| m == 0));
            suyos.fetch_add(1, Ordering::Relaxed);
        });
        let captura = capturar(&Fuente::Apps(Vec::new()), entrega).expect("no arrancó");
        thread::sleep(Duration::from_secs(2));
        drop(captura);
        let trozos = trozos.load(Ordering::Relaxed);
        println!("{trozos} trozos en 2 s");
        assert!((185..=205).contains(&trozos), "{trozos}");
    }
}
