//! Las sesiones del mezclador de Windows en las salidas conectadas, con el
//! nombre y el proceso principal de cada app.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::{Mezclador, Sesion};

#[derive(Default)]
pub struct Sesiones {
    /// El nombre de cada programa se lee una vez.
    nombres: RefCell<HashMap<String, String>>,
    /// El volumen y el medidor de cada sesión de la última lista.
    controles: RefCell<HashMap<String, (ISimpleAudioVolume, Option<IAudioMeterInformation>)>>,
}

fn pico(medidor: &IAudioMeterInformation) -> f32 {
    // SAFETY: la interfaz es válida.
    unsafe { medidor.GetPeakValue() }.unwrap_or(0.0)
}

/// Cada sesión de cada salida conectada, con su control de volumen: una app
/// puede sonar por otra que no es la de siempre, y lo bajado en una se devuelve
/// aunque la de siempre ya sea otra.
fn abiertas() -> Option<Vec<(IAudioSessionControl2, ISimpleAudioVolume)>> {
    // SAFETY: COM se abre en este hilo las veces que haga falta; cada interfaz se
    // pide por su tipo a un objeto válido.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerador: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let salidas = enumerador.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        let mut sesiones = Vec::new();
        for i in 0..salidas.GetCount().ok()? {
            // La que se desconecte a medias no impide ver las demás.
            let Ok(salida) = salidas.Item(i) else { continue };
            let Ok(gestor) = salida.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(lista) = gestor.GetSessionEnumerator() else { continue };
            sesiones.extend((0..lista.GetCount().unwrap_or(0)).filter_map(|j| {
                let control: IAudioSessionControl2 = lista.GetSession(j).ok()?.cast().ok()?;
                let volumen = control.cast().ok()?;
                Some((control, volumen))
            }));
        }
        Some(sesiones)
    }
}

/// La copia de un texto de COM, que se libera aquí.
pub fn copiado(texto: PWSTR) -> Option<String> {
    // SAFETY: lo entregó COM para que se libere, y se lee antes.
    unsafe {
        let copia = texto.to_string().ok();
        CoTaskMemFree(Some(texto.0.cast_const().cast()));
        copia
    }
}

fn hasta_el_cero(texto: &[u16]) -> String {
    String::from_utf16_lossy(&texto[..texto.iter().position(|&c| c == 0).unwrap_or(texto.len())])
}

/// Por cada proceso, su padre y el nombre de su programa.
fn procesos() -> HashMap<u32, (u32, String)> {
    let mut todos = HashMap::new();
    // SAFETY: `uno` lleva su tamaño, como pide Windows; la foto se cierra aquí.
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return todos };
        let mut uno = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut hay = Process32FirstW(foto, &mut uno).is_ok();
        while hay {
            let nombre = hasta_el_cero(&uno.szExeFile).to_lowercase();
            todos.insert(uno.th32ProcessID, (uno.th32ParentProcessID, nombre));
            hay = Process32NextW(foto, &mut uno).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    todos
}

/// El más antiguo de la cadena de padres que sea el mismo programa.
fn raiz(mut pid: u32, procesos: &HashMap<u32, (u32, String)>) -> u32 {
    // Los números de proceso se reutilizan: sin tope podría dar vueltas.
    for _ in 0..16 {
        let Some((padre, nombre)) = procesos.get(&pid) else { break };
        if procesos.get(padre).is_none_or(|(_, suyo)| suyo != nombre) {
            break;
        }
        pid = *padre;
    }
    pid
}

/// El archivo de un programa abierto.
pub fn ruta(pid: u32) -> Option<String> {
    let mut texto = [0u16; 1024];
    let mut largo = texto.len() as u32;
    // SAFETY: `texto` tiene el tamaño que dice `largo`; el proceso se cierra aquí.
    unsafe {
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let leido = QueryFullProcessImageNameW(proceso, PROCESS_NAME_WIN32, PWSTR(texto.as_mut_ptr()), &mut largo);
        let _ = CloseHandle(proceso);
        leido.ok()?;
    }
    Some(String::from_utf16_lossy(&texto[..largo as usize]))
}

/// La «descripción» que el programa trae dentro: «Google Chrome».
fn descripcion(ruta: &str) -> Option<String> {
    let ruta = HSTRING::from(ruta);
    // SAFETY: `datos` tiene el tamaño que Windows pidió y vive mientras se leen
    // los punteros que entrega, que caen dentro de él.
    unsafe {
        let largo = GetFileVersionInfoSizeW(&ruta, None);
        if largo == 0 {
            return None;
        }
        let mut datos = vec![0u8; largo as usize];
        GetFileVersionInfoW(&ruta, None, largo, datos.as_mut_ptr().cast()).ok()?;
        let leer = |clave: &str| {
            let mut donde: *mut c_void = std::ptr::null_mut();
            let mut cuanto = 0;
            let clave = HSTRING::from(clave);
            VerQueryValueW(datos.as_ptr().cast(), PCWSTR(clave.as_ptr()), &mut donde, &mut cuanto)
                .as_bool()
                .then_some((donde, cuanto as usize))
                .filter(|(donde, cuanto)| !donde.is_null() && *cuanto > 0)
        };
        let (idioma, bytes) = leer("\\VarFileInfo\\Translation")?;
        if bytes < 4 {
            return None;
        }
        let par = idioma.cast::<[u16; 2]>().read_unaligned();
        let (texto, letras) = leer(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", par[0], par[1]))?;
        let nombre = hasta_el_cero(std::slice::from_raw_parts(texto.cast::<u16>(), letras));
        Some(nombre.trim().to_string()).filter(|n| !n.is_empty())
    }
}

/// Lo que ponen en su sesión los programas que solo escuchan a otros, como
/// Radixdot: Windows los cuenta como si sonaran, y con el mismo nivel que lo que
/// escuchan. La otra mitad del acuerdo está en su `oido.rs`.
const SOLO_ESCUCHA: &str = "%b{52574156-4553-4C49-5354-454E00000001}";

fn solo_escucha(guarda: &str) -> bool {
    let desde = guarda.len().saturating_sub(SOLO_ESCUCHA.len());
    guarda.get(desde..).is_some_and(|fin| fin.eq_ignore_ascii_case(SOLO_ESCUCHA))
}

impl Mezclador for Sesiones {
    fn sesiones(&self) -> Vec<Sesion> {
        let Some(abiertas) = abiertas() else { return Vec::new() };
        let procesos = procesos();
        let propio = std::process::id();
        let mio = ruta(propio).map(|r| r.to_lowercase());
        let mut nombres = self.nombres.borrow_mut();
        let mut controles = self.controles.borrow_mut();
        controles.clear();
        abiertas
            .into_iter()
            .filter_map(|(control, volumen)| {
                // SAFETY: las interfaces son válidas.
                let (pid, sistema, sonando, puesto, mudo) = unsafe {
                    let pid = control.GetProcessId().ok()?;
                    let sistema = control.IsSystemSoundsSession() == S_OK;
                    let sonando = control.GetState().ok()? == AudioSessionStateActive;
                    (pid, sistema, sonando, volumen.GetMasterVolume().ok()?, volumen.GetMute().ok()?.as_bool())
                };
                if sistema || pid == 0 || pid == propio {
                    return None;
                }
                let exe = procesos.get(&pid)?.1.clone();
                let camino = ruta(pid);
                let clave = camino.as_deref().map_or_else(|| exe.clone(), str::to_lowercase);
                // Otro RustWaves no se manda a sí mismo.
                if Some(&clave) == mio.as_ref() {
                    return None;
                }
                let nombre = nombres
                    .entry(clave.clone())
                    .or_insert_with(|| {
                        let propio = camino.as_deref().and_then(descripcion);
                        propio.unwrap_or_else(|| exe.trim_end_matches(".exe").to_string())
                    })
                    .clone();
                // SAFETY: la interfaz es válida.
                let id = copiado(unsafe { control.GetSessionInstanceIdentifier() }.ok()?)?;
                // SAFETY: la interfaz es válida.
                let guarda = copiado(unsafe { control.GetSessionIdentifier() }.ok()?)?;
                if solo_escucha(&guarda) {
                    return None;
                }
                let medidor = control.cast::<IAudioMeterInformation>().ok();
                let (raiz, nivel) = (raiz(pid, &procesos), medidor.as_ref().map_or(0.0, pico));
                controles.insert(id.clone(), (volumen, medidor));
                Some(Sesion { id, clave, guarda, nombre, raiz, sonando, volumen: puesto, mudo, nivel })
            })
            .collect()
    }

    fn nivel(&self, id: &str) -> f32 {
        self.controles.borrow().get(id).and_then(|(_, medidor)| medidor.as_ref()).map_or(0.0, pico)
    }

    fn poner_volumen(&self, id: &str, nivel: f32) -> bool {
        // SAFETY: la interfaz es válida; sin contexto de quien cambia.
        let poner = |volumen: &ISimpleAudioVolume| unsafe { volumen.SetMasterVolume(nivel, std::ptr::null()).is_ok() };
        self.controles.borrow().get(id).is_some_and(|(volumen, _)| poner(volumen))
    }

    fn quitar_silencio(&self, id: &str) {
        if let Some((volumen, _)) = self.controles.borrow().get(id) {
            // SAFETY: la interfaz es válida; sin contexto de quien cambia.
            let _ = unsafe { volumen.SetMute(false, std::ptr::null()) };
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::captura::{Entrega, Fuente};
    use crate::porapp::{BAJO, PorApp};

    /// Lo hace sonar la copia de estas pruebas que lanza la de abajo.
    #[test]
    #[ignore = "suena un tono: lo usa otra prueba"]
    fn tono_de_prueba() {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

        let salida = cpal::default_host().default_output_device().expect("sin salida");
        let config: cpal::StreamConfig = salida.default_output_config().unwrap().into();
        let (paso, canales) = (440.0 / config.sample_rate as f32, usize::from(config.channels));
        let mut fase = 0.0f32;
        let tono = salida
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
        tono.play().unwrap();
        sleep(Duration::from_secs(8));
    }

    /// De punta a punta, sobre un proceso propio: se baja, se captura
    /// amplificada con su fuerza de antes y se devuelve. Solo a mano.
    #[test]
    #[ignore = "hace sonar un tono flojo y cambia el volumen de ese proceso"]
    fn una_app_de_verdad_se_baja_se_captura_igual_y_se_devuelve() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-tono-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        // Con otro nombre: a sí mismo el programa no se manda.
        let copia = carpeta.join("rustwaves-tono.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &copia).unwrap();
        let mut hijo = std::process::Command::new(&copia)
            .args(["--ignored", "--exact", "porapp::wasapi::pruebas::tono_de_prueba"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        sleep(Duration::from_secs(2));

        let suyas = || -> Vec<f32> {
            let todas = Sesiones::default().sesiones();
            todas.iter().filter(|s| s.raiz == hijo.id()).map(|s| s.volumen).collect()
        };
        let antes = suyas();
        let mut porapp = PorApp::nuevo(Sesiones::default(), &carpeta);
        let lista = porapp.seguir(false, &BTreeSet::new(), Instant::now());
        let (app, nivel) = lista.apps.iter().find(|(a, _)| a.nombre.starts_with("rustwaves-tono")).expect("no aparece");
        let turno = porapp.seguir(true, &BTreeSet::from([app.id]), Instant::now());
        let bajadas = suyas();

        let senal = Arc::new(Mutex::new(Vec::<f32>::new()));
        let suya = senal.clone();
        let entrega: Entrega = Box::new(move |pcm, _| {
            suya.lock().unwrap().extend(pcm.as_chunks::<2>().0.iter().map(|c| f32::from(c[0])));
        });
        let captura = crate::captura::CAPTURAR.unwrap()(&Fuente::Apps(turno.tomas.clone()), entrega).unwrap();
        sleep(Duration::from_secs(2));
        drop(captura);
        drop(porapp);
        let despues = suyas();
        let _ = hijo.kill();
        let _ = hijo.wait();
        let _ = std::fs::remove_dir_all(&carpeta);

        // La cima de la segunda mitad: el tono entero era de 0,02 de la escala.
        let senal = senal.lock().unwrap();
        let cima = senal[senal.len() / 2..].iter().fold(0.0f32, |c, m| c.max(m.abs()));
        let quiere = 0.02 * antes[0] * 32_767.0;
        println!("antes {antes:?}, bajada {bajadas:?}, después {despues:?}, nivel {nivel:.3}");
        println!("{} tomas; cima {cima:.0}, esperada {quiere:.0}", turno.tomas.len());
        assert!(bajadas.iter().all(|&v| v <= BAJO * 2.0), "{bajadas:?}");
        assert_eq!(antes, despues);
        assert!((quiere * 0.8..quiere * 1.25).contains(&cima), "cima {cima}, esperada {quiere}");
    }

    #[test]
    fn el_que_solo_escucha_no_cuenta_y_el_mismo_programa_sonando_si() {
        let programa = r"{0.0.0.00000000}.{73c560f0}|\Device\HarddiskVolume5\radixdot.exe";
        assert!(solo_escucha(&format!("{programa}%b{{52574156-4553-4C49-5354-454E00000001}}")));
        assert!(solo_escucha(&format!("{programa}%b{{52574156-4553-4c49-5354-454e00000001}}")));
        for suena in [format!("{programa}%b{{00000000-0000-0000-0000-000000000000}}"), "ñ".into(), String::new()] {
            assert!(!solo_escucha(&suena), "{suena}");
        }
    }

    /// Con el mezclador de verdad: solo a mano (`--ignored`). No cambia nada.
    #[test]
    #[ignore = "lee el mezclador de esta PC"]
    fn lista_las_sesiones_de_esta_pc() {
        let sesiones = Sesiones::default().sesiones();
        for s in &sesiones {
            println!("{} | raíz {} | sonando {} | {:.2} | mudo {}", s.nombre, s.raiz, s.sonando, s.volumen, s.mudo);
            println!("    pico {}", s.nivel);
            println!("    guarda {}", s.guarda);
        }
        assert!(sesiones.iter().all(|s| !s.id.is_empty() && !s.nombre.is_empty()));
    }
}
