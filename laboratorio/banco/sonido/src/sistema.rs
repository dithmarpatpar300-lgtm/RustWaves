//! Lo que se le pregunta a Windows: procesador, memoria, hilos y archivos.
//! Declarado a mano para no sumar una dependencia.

use std::ffi::c_void;
use std::process::Child;
use std::time::Duration;
use std::{ptr, thread};

type Asa = *mut c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tiempo {
    bajo: u32,
    alto: u32,
}

impl Tiempo {
    fn n(self) -> u64 {
        u64::from(self.alto) << 32 | u64::from(self.bajo)
    }
}

/// PROCESS_MEMORY_COUNTERS_EX.
#[repr(C)]
#[derive(Default)]
struct Memoria {
    mide: u32,
    fallos: u32,
    tamanos: [usize; 8],
    privada: usize,
}

/// THREADENTRY32.
#[repr(C)]
#[derive(Default)]
struct HiloVisto {
    mide: u32,
    usos: u32,
    id: u32,
    proceso: u32,
    prioridad: i32,
    ajuste: i32,
    marcas: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemTimes(quieto: *mut Tiempo, nucleo: *mut Tiempo, usuario: *mut Tiempo) -> i32;
    fn GetProcessTimes(p: Asa, nace: *mut Tiempo, acaba: *mut Tiempo, nucleo: *mut Tiempo, usuario: *mut Tiempo) -> i32;
    fn GetCurrentProcess() -> Asa;
    fn GetCurrentThread() -> Asa;
    fn GetProcessHandleCount(p: Asa, cuantos: *mut u32) -> i32;
    fn K32GetProcessMemoryInfo(p: Asa, memoria: *mut Memoria, mide: u32) -> i32;
    fn CreateToolhelp32Snapshot(que: u32, proceso: u32) -> Asa;
    fn Thread32First(foto: Asa, hilo: *mut HiloVisto) -> i32;
    fn Thread32Next(foto: Asa, hilo: *mut HiloVisto) -> i32;
    fn OpenThread(permiso: u32, se_hereda: i32, id: u32) -> Asa;
    fn SetThreadPriority(hilo: Asa, prioridad: i32) -> i32;
    fn OpenProcess(permiso: u32, se_hereda: i32, id: u32) -> Asa;
    fn WaitForSingleObject(cosa: Asa, ms: u32) -> u32;
    fn CloseHandle(cosa: Asa) -> i32;
}

/// Lo gastado hasta ahora, en unidades de 100 ns sumando todos los núcleos.
#[derive(Clone, Copy)]
pub struct Gasto {
    ocupado: u64,
    todo: u64,
    mio: u64,
    carga: u64,
}

fn de_un_proceso(p: Asa) -> u64 {
    let [mut a, mut b, mut nucleo, mut usuario] = [Tiempo::default(); 4];
    // SAFETY: los cuatro viven durante la llamada; `p` es de quien llama.
    unsafe { GetProcessTimes(p, &mut a, &mut b, &mut nucleo, &mut usuario) };
    nucleo.n() + usuario.n()
}

pub fn gasto(carga: Option<&Child>) -> Gasto {
    use std::os::windows::io::AsRawHandle;
    let [mut quieto, mut nucleo, mut usuario] = [Tiempo::default(); 3];
    // SAFETY: los tres viven durante la llamada.
    unsafe { GetSystemTimes(&mut quieto, &mut nucleo, &mut usuario) };
    // El del núcleo incluye el quieto.
    let todo = nucleo.n() + usuario.n();
    Gasto {
        ocupado: todo - quieto.n(),
        todo,
        // SAFETY: es una seña fija, que no se cierra.
        mio: de_un_proceso(unsafe { GetCurrentProcess() }),
        carga: carga.map_or(0, |c| de_un_proceso(c.as_raw_handle())),
    }
}

/// En porcentaje de toda la PC.
#[derive(Clone, Copy)]
pub struct Uso {
    pub total: f64,
    pub mio: f64,
    pub carga: f64,
}

impl Uso {
    pub fn entre(a: Gasto, b: Gasto) -> Uso {
        let parte = |n: u64| 100.0 * n as f64 / (b.todo - a.todo).max(1) as f64;
        Uso { total: parte(b.ocupado - a.ocupado), mio: parte(b.mio - a.mio), carga: parte(b.carga - a.carga) }
    }

    /// Lo de los demás programas.
    pub fn ajeno(&self) -> f64 {
        (self.total - self.mio - self.carga).max(0.0)
    }
}

/// THREAD_PRIORITY_TIME_CRITICAL.
const LO_MAS: i32 = 15;

/// Los hilos de este programa, por su número.
pub fn hilos() -> Vec<u32> {
    const HILOS: u32 = 4;
    let mut lista = Vec::new();
    let mut visto = HiloVisto { mide: size_of::<HiloVisto>() as u32, ..HiloVisto::default() };
    // SAFETY: `visto` dice lo que mide y vive hasta cerrar la foto.
    unsafe {
        let foto = CreateToolhelp32Snapshot(HILOS, 0);
        if foto as isize == -1 {
            return lista;
        }
        let mut hay = Thread32First(foto, &mut visto);
        while hay != 0 {
            if visto.proceso == std::process::id() {
                lista.push(visto.id);
            }
            hay = Thread32Next(foto, &mut visto);
        }
        CloseHandle(foto);
    }
    lista
}

/// Pone por delante los hilos que no estaban en `antes`: son los del celular, que
/// en la vida real tiene su propio procesador.
pub fn adelantar(antes: &[u32]) -> usize {
    const CAMBIAR: u32 = 0x20;
    let nuevos = hilos().into_iter().filter(|id| !antes.contains(id));
    nuevos
        .filter(|&id| {
            // SAFETY: un hilo de este programa; el asa se cierra aquí.
            unsafe {
                let hilo = OpenThread(CAMBIAR, 0, id);
                let hecho = !hilo.is_null() && SetThreadPriority(hilo, LO_MAS) != 0;
                if !hilo.is_null() {
                    CloseHandle(hilo);
                }
                hecho
            }
        })
        .count()
}

/// Pone por delante el hilo que llama, sin dejar nada abierto.
pub fn adelantarse() -> bool {
    // SAFETY: es la seña fija del hilo que llama, que no se cierra.
    unsafe { SetThreadPriority(GetCurrentThread(), LO_MAS) != 0 }
}

/// Lo que tiene tomado este programa.
#[derive(Clone, Copy, Default)]
pub struct Tomado {
    /// Memoria privada, en KB.
    pub memoria: u64,
    pub hilos: u64,
    /// Asas de Windows: archivos, enchufes de red, hilos y demás.
    pub asas: u64,
}

pub fn tomado() -> Tomado {
    let mut memoria = Memoria { mide: size_of::<Memoria>() as u32, ..Memoria::default() };
    let mut asas = 0;
    // SAFETY: los dos viven durante la llamada y `memoria` dice lo que mide.
    unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut memoria, size_of::<Memoria>() as u32);
        GetProcessHandleCount(GetCurrentProcess(), &mut asas);
    }
    Tomado { memoria: memoria.privada as u64 / 1024, hilos: hilos().len() as u64, asas: u64::from(asas) }
}

/// Cierra este programa si acaba el que lo abrió, o si pasa `tope`.
pub fn vigilar(padre: Option<u32>, tope: Duration) {
    const ESPERAR: u32 = 0x0010_0000;
    const SIGUE: u32 = 258;
    thread::spawn(move || {
        // SAFETY: solo se espera por él; el asa dura lo que el programa.
        let asa = padre.map_or(ptr::null_mut(), |id| unsafe { OpenProcess(ESPERAR, 0, id) });
        let desde = std::time::Instant::now();
        loop {
            // SAFETY: el asa sigue abierta.
            if padre.is_some() && (asa.is_null() || unsafe { WaitForSingleObject(asa, 0) } != SIGUE) {
                std::process::exit(5);
            }
            if desde.elapsed() > tope {
                eprintln!("Pasó el tope de {} s: se cierra solo.", tope.as_secs());
                std::process::exit(4);
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}
