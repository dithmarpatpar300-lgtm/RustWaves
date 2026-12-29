//! foobar2000 no le dice a Windows por dónde va la canción ni deja moverla. Lo
//! dice su propia ventana: se lee de su barra de estado y se mueve tocando su
//! barra de avance, sin traerla al frente. También minimizada. Si la persona
//! esconde una de las dos, se queda sin barra, como antes.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, FindWindowExW, GetClassNameW, GetClientRect, GetWindowThreadProcessId, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_GETTEXT, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_USER,
};
use windows::core::{BOOL, w};

use crate::porapp::ruta;

/// Como se llama ante Windows, y su archivo.
const PROGRAMA: &str = "foobar2000.exe";
const CLASE_ESTADO: &str = "ATL:msctls_statusbar32";
const CLASE_AVANCE: &str = "{596C5150-D8FF-4ed4-81AB-99B3DDA08AF1}";
/// Enciende o apaga un cartelito.
const TTM_ACTIVATE: u32 = WM_USER + 1;
/// Lo que se espera a cada mensaje si está ocupado.
const PLAZO_MS: u32 = 100;
/// El recorrido de su barra empieza y acaba a estos puntos de las orillas.
const MARGEN: f64 = 7.0;

pub fn es_foobar(aumid: &str) -> bool {
    aumid.eq_ignore_ascii_case(PROGRAMA)
}

/// Lo último que dijo su barra de estado y desde cuándo: solo da segundos
/// enteros, y entre uno y otro la canción sigue.
#[derive(Default)]
pub struct Reloj(Cell<Option<(u32, u32, Instant)>>);

impl Reloj {
    /// Por dónde va y cuánto dura, en milisegundos, y hace cuánto que lo dijo.
    pub fn leer(&self, ahora: Instant) -> Option<(u32, u32, Duration)> {
        let (va, dura) = tiempos(&Ventanas::buscar(es_suyo)?.estado())?;
        Some(self.seguir(va, dura, ahora))
    }

    fn seguir(&self, va: u32, dura: u32, ahora: Instant) -> (u32, u32, Duration) {
        let desde = match self.0.get() {
            Some((v, d, desde)) if (v, d) == (va, dura) => desde,
            _ => ahora,
        };
        self.0.set(Some((va, dura, desde)));
        // Parado se queda en el mismo segundo: no puede pasar de él.
        (va, dura, ahora.duration_since(desde).min(Duration::from_secs(1)))
    }
}

/// Lleva la canción a `ms`; `false` si no se pudo. Llegar a su barra tarda si está
/// ocupado: `puede` se pregunta ya al ir a tocarla.
pub fn ir_a(ms: u32, puede: &dyn Fn() -> bool) -> bool {
    Ventanas::buscar(es_suyo).is_some_and(|v| v.ir_a(ms, puede))
}

/// Cualquiera puede ponerle a su ventana el nombre de las de foobar2000.
fn es_suyo(pid: u32) -> bool {
    ruta(pid).is_some_and(|r| r.to_lowercase().ends_with(&format!("\\{PROGRAMA}")))
}

struct Ventanas {
    estado: HWND,
    avance: HWND,
}

impl Ventanas {
    /// Las de ahora: cambian si la persona cambia su aspecto.
    fn buscar(es_suyo: impl Fn(u32) -> bool) -> Option<Ventanas> {
        unsafe extern "system" fn una(ventana: HWND, a: LPARAM) -> BOOL {
            let mut clase = [0u16; 64];
            // SAFETY: `a` es el `Ventanas` de abajo, vivo mientras se recorren.
            unsafe {
                let halladas = &mut *(a.0 as *mut Ventanas);
                let n = usize::try_from(GetClassNameW(ventana, &mut clase)).unwrap_or(0);
                match String::from_utf16_lossy(&clase[..n]).as_str() {
                    CLASE_ESTADO => halladas.estado = ventana,
                    CLASE_AVANCE => halladas.avance = ventana,
                    _ => {}
                }
            }
            true.into()
        }
        let mut principal = HWND::default();
        // SAFETY: solo recorre ventanas; lo que se presta vive en cada llamada.
        unsafe {
            while let Ok(otra) = FindWindowExW(None, Some(principal), w!("{97E27FAA-C0B3-4b8e-A693-ED7881E99FC1}"), None) {
                principal = otra;
                let mut pid = 0;
                GetWindowThreadProcessId(otra, Some(&mut pid));
                if !es_suyo(pid) {
                    continue;
                }
                let mut halladas = Ventanas { estado: HWND::default(), avance: HWND::default() };
                let _ = EnumChildWindows(Some(otra), Some(una), LPARAM(&raw mut halladas as isize));
                if !halladas.estado.is_invalid() && !halladas.avance.is_invalid() {
                    return Some(halladas);
                }
            }
        }
        None
    }

    fn estado(&self) -> String {
        let mut letras = [0u16; 512];
        let mut n = 0;
        // SAFETY: Windows copia el texto como mucho hasta donde se le dice.
        unsafe {
            let (cabe, en) = (WPARAM(letras.len()), LPARAM(letras.as_mut_ptr() as isize));
            SendMessageTimeoutW(self.estado, WM_GETTEXT, cabe, en, SMTO_ABORTIFHUNG, PLAZO_MS, Some(&mut n));
        }
        String::from_utf16_lossy(&letras[..n.min(letras.len())])
    }

    fn ir_a(&self, ms: u32, puede: &dyn Fn() -> bool) -> bool {
        let Some((_, dura)) = tiempos(&self.estado()) else { return false };
        self.tocar(f64::from(ms.min(dura)) / f64::from(dura), puede)
    }

    /// Toca su barra de avance en ese punto, de 0 a 1, si aún se `puede`.
    fn tocar(&self, a: f64, puede: &dyn Fn() -> bool) -> bool {
        // SAFETY: son ventanas ajenas y los mensajes solo llevan números.
        unsafe {
            let manda = |ventana, que, w, l| {
                SendMessageTimeoutW(ventana, que, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, PLAZO_MS, None).0 != 0
            };
            let mut caja = RECT::default();
            if GetClientRect(self.avance, &mut caja).is_err() {
                return false;
            }
            let margen = MARGEN * f64::from(GetDpiForWindow(self.avance)) / 96.0;
            let x = (margen + a.clamp(0.0, 1.0) * (f64::from(caja.right) - 2.0 * margen)).round() as isize;
            let en = (caja.bottom as isize / 2) << 16 | x;
            // Enseñaría el cartelito del tiempo por la pantalla: se apagan los
            // suyos ese instante.
            let hilo = GetWindowThreadProcessId(self.avance, None);
            let cartelitos = |ver: usize| {
                let mut cartel = HWND::default();
                while let Ok(otro) = FindWindowExW(None, Some(cartel), w!("tooltips_class32"), None) {
                    cartel = otro;
                    if GetWindowThreadProcessId(otro, None) == hilo {
                        manda(otro, TTM_ACTIVATE, ver, 0);
                    }
                }
            };
            cartelitos(0);
            let hecho = puede() && {
                let toco = manda(self.avance, WM_LBUTTONDOWN, 1, en);
                // Pase lo que pase se suelta: si no, se quedaría arrastrando.
                let solto = manda(self.avance, WM_LBUTTONUP, 0, en);
                toco && solto
            };
            cartelitos(1);
            hecho
        }
    }
}

/// «2:04 / 4:03» dentro de un texto, en milisegundos.
fn tiempos(texto: &str) -> Option<(u32, u32)> {
    let ms = |t: &str| -> Option<u32> {
        let segundos = t.split(':').try_fold(0u32, |suma, parte| {
            suma.checked_mul(60)?.checked_add(parte.parse::<u32>().ok()?)
        })?;
        t.contains(':').then(|| segundos.checked_mul(1000)).flatten()
    };
    let (antes, luego) = texto.rsplit_once(" / ")?;
    let (va, dura) = (ms(antes.rsplit(' ').next()?)?, ms(luego.split(' ').next()?)?);
    (dura > 0 && va <= dura).then_some((va, dura))
}

#[cfg(test)]
mod pruebas {
    use std::cell::RefCell;

    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_POPUP,
    };

    use super::*;

    #[test]
    fn el_tiempo_sale_de_la_barra_de_estado() {
        assert_eq!(tiempos("FLAC | 1013 kbps | 44100 Hz | stereo | 2:06 / 4:48"), Some((126_000, 288_000)));
        assert_eq!(tiempos("MP3 | 1:00:05 / 1:02:00 | algo"), Some((3_605_000, 3_720_000)));
        for no in ["Playback stopped.", "FLAC | 2:04", "AC / DC", "0:10 / 0:00", "5:00 / 4:00", "9999999:00 / 9999999:01", ""] {
            assert_eq!(tiempos(no), None, "{no}");
        }
    }

    #[test]
    fn entre_segundo_y_segundo_la_cancion_sigue_y_en_pausa_no_pasa_de_ahi() {
        let (reloj, t) = (Reloj::default(), Instant::now());
        let ms = Duration::from_millis;
        assert_eq!(reloj.seguir(5000, 9000, t), (5000, 9000, ms(0)));
        assert_eq!(reloj.seguir(5000, 9000, t + ms(750)), (5000, 9000, ms(750)));
        assert_eq!(reloj.seguir(6000, 9000, t + ms(1000)), (6000, 9000, ms(0)));
        assert_eq!(reloj.seguir(6000, 9000, t + ms(9000)), (6000, 9000, ms(1000)));
        assert_eq!(reloj.seguir(6000, 7000, t + ms(9100)), (6000, 7000, ms(0)), "otra canción");
    }

    thread_local! {
        /// Lo que le llegó a las ventanas de mentira de esta prueba.
        static LLEGO: RefCell<Vec<(u32, usize)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn apuntar(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if [TTM_ACTIVATE, WM_LBUTTONDOWN, WM_LBUTTONUP].contains(&mensaje) {
            LLEGO.with_borrow_mut(|hay| hay.push((mensaje, w.0)));
            return LRESULT(0);
        }
        // SAFETY: lo que no es de la prueba, como lo haría cualquier ventana.
        unsafe { DefWindowProcW(ventana, mensaje, w, l) }
    }

    /// El permiso se quita mientras apaga los cartelitos, que puede tardar: ya no
    /// se toca, y quedan encendidos como estaban.
    #[test]
    fn el_permiso_se_mira_ya_al_ir_a_tocar_su_barra() {
        // SAFETY: los nombres son fijos y las ventanas, que no se ven, son de este hilo.
        let [cartel, avance] = [w!("tooltips_class32"), w!("AvanceDeMentira")].map(|clase| unsafe {
            let tipo = WNDCLASSW { lpfnWndProc: Some(apuntar), lpszClassName: clase, ..Default::default() };
            RegisterClassW(&tipo);
            let nada = WINDOW_EX_STYLE(0);
            CreateWindowExW(nada, clase, w!(""), WS_POPUP, 0, 0, 200, 20, None, None, None, None).expect("sin ventana")
        });
        let suyas = Ventanas { estado: HWND::default(), avance };
        let (apaga, enciende) = ((TTM_ACTIVATE, 0), (TTM_ACTIVATE, 1));

        assert!(suyas.tocar(0.5, &|| true));
        assert_eq!(LLEGO.take(), [apaga, (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0), enciende]);
        assert!(!suyas.tocar(0.5, &|| LLEGO.with_borrow(Vec::is_empty)));
        assert_eq!(LLEGO.take(), [apaga, enciende]);

        for ventana in [cartel, avance] {
            // SAFETY: es de este hilo y ya no se usa.
            let _ = unsafe { DestroyWindow(ventana) };
        }
    }

    /// Con un foobar2000 de prueba sonando, nunca con el de la persona: lo abre
    /// `scripts/probar-foobar.ps1`.
    #[test]
    #[ignore = "mueve la canción de foobar2000"]
    fn de_verdad_va_a_donde_se_le_pide() {
        let pid: u32 = std::env::var("FOOBAR").expect("falta cuál").parse().unwrap();
        let suyas = || Ventanas::buscar(|p| p == pid).expect("sin ventana");
        let ahora = || tiempos(&suyas().estado()).expect("sin tiempo");
        let (_, dura) = ahora();
        // Cerca del final no debe pasar a la siguiente.
        for a in [0.5, 0.1, 0.9, 0.25, 0.96, 0.0] {
            let ms = (f64::from(dura) * a) as u32;
            let antes = Instant::now();
            assert!(suyas().ir_a(ms, &|| true));
            let tardo = antes.elapsed();
            std::thread::sleep(Duration::from_millis(400));
            let (va, _) = ahora();
            println!("{ms} -> {va} ({tardo:?})");
            // Un punto de su barra son varias décimas; y ya sonó un rato.
            assert!(va.abs_diff(ms) <= 2500, "{ms} -> {va}");
        }
        let antes = Instant::now();
        for _ in 0..100 {
            ahora();
        }
        println!("leer: {:?}", antes.elapsed() / 100);
    }
}
