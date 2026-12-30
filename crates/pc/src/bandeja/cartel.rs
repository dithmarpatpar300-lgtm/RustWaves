//! El cartelito del atajo, abajo al centro del monitor que se está mirando: una
//! ventana propia que no toma el foco ni los clics. Solo existe mientras se ve.
//! Aquí va también su tono, que suena por la salida de Windows.

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetMonitorInfoW, GetTextExtentPoint32W, HBITMAP, HDC, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromWindow, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetForegroundWindow, GetWindowLongPtrW,
    HWND_TOPMOST, KillTimer, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_NCDESTROY, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::icono::distancia;
use crate::atajo::{self, Cartel, Dibujo};
use crate::plataforma;
use crate::salida::suena_por_el_cable;

const CLASE: PCWSTR = w!("RustWavesCartel");
/// Lo que tarda en aparecer y en irse, y lo que se queda, en segundos.
const APARECE: f32 = 0.12;
const DURA: f32 = 1.5;

/// Lo que mide, en puntos de la maqueta.
const ALTO: f32 = 48.0;
/// Lo que ocupa además del texto: el borde, el círculo y los dos huecos.
const SIN_TEXTO: f32 = 12.0 + 28.0 + 12.0 + 20.0;
/// El aire para la sombra: a los lados, arriba y abajo.
const LADOS: f32 = 32.0;
const ARRIBA: f32 = 20.0;
const ABAJO: f32 = 44.0;
/// Lo que se separa de la barra de tareas.
const SOBRE: f32 = 24.0;

/// Lo que se ve a los `t` segundos; `None` cuando ya se fue. Sin animaciones,
/// entra y sale de golpe.
fn opacidad(t: f32, animado: bool) -> Option<u8> {
    let (entra, sale) = if animado { (APARECE, APARECE) } else { (0.0, 0.0) };
    if t >= entra + DURA + sale {
        return None;
    }
    let va = if t < entra {
        t / entra
    } else if t > entra + DURA {
        (entra + DURA + sale - t) / sale
    } else {
        1.0
    };
    Some((va.clamp(0.0, 1.0) * 255.0) as u8)
}

struct Abierto {
    desde: Instant,
    animado: bool,
    puesta: u8,
}

thread_local! {
    /// La que se ve en este hilo, o cero. La pone a cero ella al irse: el número
    /// de una ventana muerta puede acabar siendo de otra.
    static VENTANA: Cell<isize> = const { Cell::new(0) };
}

/// La quita si se está viendo.
pub(super) fn quitar() {
    let ventana = VENTANA.get();
    if ventana != 0 {
        // SAFETY: es de este hilo.
        let _ = unsafe { DestroyWindow(HWND(ventana as *mut _)) };
    }
}

/// Lo enseña, o cambia el que ya se ve. Hay que llamarlo desde el hilo que
/// atiende sus mensajes.
pub(super) fn mostrar(cartel: Cartel, texto: &str) {
    // SAFETY: la clase y su función viven lo que el programa. La ventana es de
    // este hilo; su `Abierto` se suelta al destruirse ella.
    unsafe {
        let mut hwnd = HWND(VENTANA.get() as *mut _);
        if hwnd.0.is_null() {
            let tipo = WNDCLASSW { lpfnWndProc: Some(atender), lpszClassName: CLASE, ..Default::default() };
            RegisterClassW(&tipo);
            let como = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            let Ok(nueva) = CreateWindowExW(como, CLASE, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else {
                return;
            };
            let dentro = Box::new(Abierto { desde: Instant::now(), animado: plataforma::animaciones(), puesta: 0 });
            SetWindowLongPtrW(nueva, GWLP_USERDATA, Box::into_raw(dentro) as isize);
            hwnd = nueva;
            VENTANA.set(nueva.0 as isize);
        }
        let Some(abierto) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Abierto).as_mut() else { return };
        // Si ya se veía, se queda entero y vuelve a contar.
        let visto = if abierto.puesta > 0 && abierto.animado { APARECE } else { 0.0 };
        abierto.desde = Instant::now() - std::time::Duration::from_secs_f32(visto);
        abierto.puesta = opacidad(visto, abierto.animado).unwrap_or(255);
        pintar(hwnd, cartel, texto, abierto.puesta);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(Some(hwnd), 1, 15, None);
    }
}

fn mezcla(alfa: u8) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alfa, AlphaFormat: AC_SRC_ALPHA as u8 }
}

unsafe extern "system" fn atender(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: ahí hay un `Abierto` propio, o cero.
    unsafe {
        let dentro = GetWindowLongPtrW(ventana, GWLP_USERDATA) as *mut Abierto;
        match (mensaje, dentro.as_mut()) {
            (WM_TIMER, Some(abierto)) => match opacidad(abierto.desde.elapsed().as_secs_f32(), abierto.animado) {
                Some(alfa) if alfa != abierto.puesta => {
                    abierto.puesta = alfa;
                    let (como, donde) = (mezcla(alfa), (None, None, None, None));
                    let _ = UpdateLayeredWindow(
                        ventana, donde.0, donde.1, donde.2, donde.3, None, COLORREF(0), Some(&como), ULW_ALPHA,
                    );
                }
                Some(_) => {}
                None => {
                    let _ = KillTimer(Some(ventana), 1);
                    let _ = DestroyWindow(ventana);
                }
            },
            (WM_NCDESTROY, Some(_)) => {
                SetWindowLongPtrW(ventana, GWLP_USERDATA, 0);
                VENTANA.set(0);
                drop(Box::from_raw(dentro));
            }
            _ => return DefWindowProcW(ventana, mensaje, w, l),
        }
    }
    LRESULT(0)
}

/// El monitor de la ventana que está al frente: su área útil y su escala.
fn donde() -> ([i32; 4], f32) {
    let mut ficha = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut x, mut y) = (96, 96);
    // SAFETY: la ficha lleva su tamaño y las salidas viven durante la llamada.
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(monitor, &mut ficha);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    let area = ficha.rcWork;
    ([area.left, area.top, area.right, area.bottom], x as f32 / 96.0)
}

/// Un mapa de bits en memoria, de arriba abajo, con su contexto para dibujar.
struct Lienzo {
    dc: HDC,
    mapa: HBITMAP,
    puntos: *mut u8,
    largo: usize,
}

impl Lienzo {
    fn nuevo(dc: HDC, ancho: i32, alto: i32) -> Option<Lienzo> {
        let cabecera = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ancho,
            biHeight: -alto,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let ficha = BITMAPINFO { bmiHeader: cabecera, ..Default::default() };
        let mut puntos = std::ptr::null_mut();
        // SAFETY: la ficha vive durante la llamada; `puntos` recibe el mapa.
        let mapa = unsafe { CreateDIBSection(Some(dc), &ficha, DIB_RGB_COLORS, &mut puntos, None, 0) }.ok()?;
        // SAFETY: el mapa es nuevo y se suelta junto con el lienzo.
        unsafe { SelectObject(dc, mapa.into()) };
        Some(Lienzo { dc, mapa, puntos: puntos.cast(), largo: (ancho * alto * 4) as usize })
    }

    fn puntos(&mut self) -> &mut [u8] {
        // SAFETY: es el mapa de este lienzo, de ese largo.
        unsafe { std::slice::from_raw_parts_mut(self.puntos, self.largo) }
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        // SAFETY: los dos son propios; primero el contexto, que tiene el mapa puesto.
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.mapa.into());
        }
    }
}

/// Lo que el texto cubre de cada punto, de 0 a 255, y su ancho y alto. Se
/// escribe en blanco sobre negro.
fn letras(texto: &str, escala: f32) -> Option<(Vec<u8>, usize, usize)> {
    let letras: Vec<u16> = texto.encode_utf16().collect();
    // SAFETY: todo lo que se crea se suelta aquí, y las cadenas viven durante
    // las llamadas.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let letra = CreateFontW(
            -(14.0 * escala).round() as i32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
            // Con «Segoe UI» a secas, Windows engorda la normal.
            CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI Semibold"),
        );
        SelectObject(dc, letra.into());
        let mut mide = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &letras, &mut mide);
        let lienzo = Lienzo::nuevo(dc, mide.cx.max(1), mide.cy.max(1));
        let salida = lienzo.map(|mut lienzo| {
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let _ = TextOutW(dc, 0, 0, &letras);
            let cubre = lienzo.puntos().chunks(4).map(|p| p[1]).collect();
            (cubre, mide.cx.max(1) as usize, mide.cy.max(1) as usize)
        });
        let _ = DeleteObject(letra.into());
        salida
    }
}

/// Distancia al borde de un rectángulo redondeado; negativa por dentro.
fn redondeado(p: (f32, f32), centro: (f32, f32), medio: (f32, f32), radio: f32) -> f32 {
    let q = ((p.0 - centro.0).abs() - medio.0 + radio, (p.1 - centro.1).abs() - medio.1 + radio);
    q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - radio
}

/// Distancia al trazo del dibujo, en la rejilla de 24 de la maqueta. Los de
/// enviar llevan los mismos puntos que los de la ventana.
fn dibujo(cartel: Cartel, p: (f32, f32)) -> f32 {
    let linea = |a, b| distancia(p, a, b);
    let trazo = |puntos: &[(f32, f32)]| puntos.windows(2).map(|s| linea(s[0], s[1])).fold(f32::MAX, f32::min);
    let suyo = match cartel {
        Cartel::Silencio | Cartel::Oyen => None,
        Cartel::Encender => Some(Dibujo::Celular),
        Cartel::Envio { dibujo, .. } => Some(dibujo),
    };
    if let Some(suyo) = suyo {
        return match suyo {
            Dibujo::Bien => trazo(&[(5.0, 13.0), (9.0, 17.0), (19.0, 7.0)]),
            Dibujo::Celular => {
                let celular = redondeado(p, (12.0, 12.0), (5.0, 9.0), 2.0).abs();
                celular.min(linea((11.0, 18.0), (13.0, 18.0)))
            }
            Dibujo::Copiar => {
                let detras = [(4.6, 16.4), (4.0, 15.0), (4.0, 5.0), (5.0, 4.0), (15.0, 4.0), (16.0, 5.0)];
                redondeado(p, (14.0, 14.5), (6.0, 6.5), 2.0).abs().min(trazo(&detras))
            }
            Dibujo::Subir => linea((12.0, 16.0), (12.0, 4.0))
                .min(trazo(&[(7.0, 9.0), (12.0, 4.0), (17.0, 9.0)]))
                .min(linea((5.0, 20.0), (19.0, 20.0))),
            Dibujo::Alerta => trazo(&[(12.0, 4.0), (3.0, 20.0), (21.0, 20.0), (12.0, 4.0)])
                .min(linea((12.0, 10.0), (12.0, 14.0)))
                .min(linea((12.0, 16.5), (12.0, 17.5))),
        };
    }
    let capsula = (linea((12.0, 6.0), (12.0, 12.0)) - 3.0).abs();
    let en_arco = |i: u8| {
        let (sen, cos) = (f32::from(i) / 16.0 * std::f32::consts::PI).sin_cos();
        (12.0 - 7.0 * cos, 11.0 + 7.0 * sen)
    };
    let arco = (0..16).map(|i| linea(en_arco(i), en_arco(i + 1))).fold(f32::MAX, f32::min);
    let pie = linea((12.0, 18.0), (12.0, 21.0));
    let cruz = if cartel == Cartel::Silencio { linea((4.0, 3.0), (20.0, 21.0)) } else { f32::MAX };
    capsula.min(arco).min(pie).min(cruz)
}

/// El cartelito entero, en BGRA con la transparencia ya aplicada, como lo pide
/// Windows.
fn puntos(cartel: Cartel, letras: (&[u8], usize, usize), ancho: usize, alto: usize, escala: f32) -> Vec<u8> {
    let (texto, ancho_texto, alto_texto) = letras;
    let medio = ((ancho as f32 / escala) / 2.0 - LADOS, ALTO / 2.0);
    let centro = (LADOS + medio.0, ARRIBA + medio.1);
    let circulo = (LADOS + 12.0 + 14.0, centro.1);
    let (redondo, trazo) = if cartel.claro() { (0xf2 as f32, 0.0) } else { (0x47 as f32, 255.0) };
    let en_x = ((LADOS + 52.0) * escala).round() as usize;
    let en_y = (centro.1 * escala - alto_texto as f32 / 2.0).round() as usize;
    // Cuánto de un punto de la pantalla queda dentro, según su distancia.
    let dentro = |d: f32| (0.5 - d * escala).clamp(0.0, 1.0);
    let mut salida = Vec::with_capacity(ancho * alto * 4);
    for y in 0..alto {
        for x in 0..ancho {
            let p = ((x as f32 + 0.5) / escala, (y as f32 + 0.5) / escala);
            // El color (gris, con la transparencia aplicada) y cuánto tapa.
            let (mut gris, mut tapa) = (0.0f32, 0.0f32);
            let mut encima = |color: f32, alfa: f32| {
                gris = color * alfa + gris * (1.0 - alfa);
                tapa = alfa + tapa * (1.0 - alfa);
            };
            let pastilla = redondeado(p, centro, medio, medio.1);
            let sombra = redondeado((p.0, p.1 - 12.0), centro, medio, medio.1);
            let u = ((16.0 - sombra) / 32.0).clamp(0.0, 1.0);
            encima(0.0, 0.6 * u * u * (3.0 - 2.0 * u) * (1.0 - dentro(pastilla)));
            encima(255.0, 0.12 * (dentro(pastilla - 1.0) - dentro(pastilla)));
            encima(32.0, 0.96 * dentro(pastilla));
            let lejos = (p.0 - circulo.0).hypot(p.1 - circulo.1);
            encima(redondo, dentro(lejos - 14.0));
            // De la rejilla de 24 a los 16 puntos del dibujo.
            let q = ((p.0 - circulo.0) * 1.5 + 12.0, (p.1 - circulo.1) * 1.5 + 12.0);
            if lejos < 14.0 {
                encima(trazo, dentro((dibujo(cartel, q) - 0.85) / 1.5));
            }
            if (en_x..en_x + ancho_texto).contains(&x) && (en_y..en_y + alto_texto).contains(&y) {
                encima(255.0, f32::from(texto[(y - en_y) * ancho_texto + x - en_x]) / 255.0);
            }
            let gris = gris.round() as u8;
            salida.extend([gris, gris, gris, (tapa * 255.0).round() as u8]);
        }
    }
    salida
}

/// Lo dibuja en su sitio, con la escala de ese monitor.
fn pintar(ventana: HWND, cartel: Cartel, texto: &str, alfa: u8) {
    let (area, escala) = donde();
    let Some((cubre, ancho_texto, alto_texto)) = letras(texto, escala) else { return };
    let mide = |puntos: f32| (puntos * escala).round() as i32;
    let ancho = mide(SIN_TEXTO + 2.0 * LADOS) + ancho_texto as i32;
    let alto = mide(ARRIBA + ALTO + ABAJO);
    let en = POINT { x: (area[0] + area[2] - ancho) / 2, y: area[3] - mide(SOBRE + ALTO + ARRIBA) };
    // SAFETY: el contexto es nuevo y lo suelta el lienzo.
    let dc = unsafe { CreateCompatibleDC(None) };
    let Some(mut lienzo) = Lienzo::nuevo(dc, ancho, alto) else { return };
    let letras = (cubre.as_slice(), ancho_texto, alto_texto);
    lienzo.puntos().copy_from_slice(&puntos(cartel, letras, ancho as usize, alto as usize, escala));
    let tamano = SIZE { cx: ancho, cy: alto };
    let origen = POINT::default();
    let como = mezcla(alfa);
    // SAFETY: todo vive durante la llamada; Windows hace su copia.
    let _ = unsafe {
        UpdateLayeredWindow(
            ventana, None, Some(&en), Some(&tamano), Some(dc), Some(&origen), COLORREF(0), Some(&como), ULW_ALPHA,
        )
    };
}

/// Cuál de los dos tonos toca: ninguno si nada cambió, o si la salida de
/// Windows es el cable, que entraría al micrófono.
fn cual_suena(cartel: Cartel, por_el_cable: impl FnOnce() -> bool) -> Option<usize> {
    let cual = match cartel {
        Cartel::Silencio => 0,
        Cartel::Oyen => 1,
        Cartel::Encender | Cartel::Envio { .. } => return None,
    };
    (!por_el_cable()).then_some(cual)
}

/// El tono de ese cartel, solo en los parlantes. La captura de la PC deja fuera
/// a RustWaves, así que tampoco llega al celular.
pub(super) fn sonar(cartel: Cartel) {
    static TONOS: [OnceLock<Option<Vec<u8>>>; 2] = [OnceLock::new(), OnceLock::new()];
    let Some(cual) = cual_suena(cartel, suena_por_el_cable) else { return };
    let Some(wav) = TONOS[cual].get_or_init(|| atajo::tono(cartel)) else { return };
    // SAFETY: con `SND_MEMORY` se le pasa el archivo entero, que no se mueve ni
    // se suelta mientras suena.
    let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tono_nunca_entra_al_cable() {
        assert_eq!(cual_suena(Cartel::Silencio, || false), Some(0));
        assert_eq!(cual_suena(Cartel::Oyen, || false), Some(1));
        assert_eq!(cual_suena(Cartel::Silencio, || true), None);
        assert_eq!(cual_suena(Cartel::Oyen, || true), None);
        // Sin cambio no suena, ni se pregunta por la salida.
        assert_eq!(cual_suena(Cartel::Encender, || unreachable!()), None);
        let envio = Cartel::Envio { dibujo: Dibujo::Bien, mal: false };
        assert_eq!(cual_suena(envio, || unreachable!()), None);
    }

    #[test]
    fn aparece_dura_y_se_va() {
        assert_eq!(opacidad(0.0, true), Some(0));
        assert_eq!(opacidad(APARECE, true), Some(255));
        assert_eq!(opacidad(1.0, true), Some(255));
        assert!(opacidad(APARECE + DURA + APARECE / 2.0, true).is_some_and(|a| (100..160).contains(&a)));
        assert_eq!(opacidad(APARECE + DURA + APARECE, true), None);
        // Con «menos movimiento», de golpe.
        assert_eq!((opacidad(0.0, false), opacidad(DURA, false)), (Some(255), None));
    }

    #[test]
    fn la_pastilla_es_opaca_y_las_esquinas_del_lienzo_no() {
        let (ancho, alto) = (200usize, 112usize);
        let vacio = [0u8; 1];
        let bgra = puntos(Cartel::Oyen, (&vacio, 0, 0), ancho, alto, 1.0);
        let en = |x: usize, y: usize| &bgra[(y * ancho + x) * 4..][..4];
        assert_eq!(en(0, 0)[3], 0);
        // El centro, el gris de la maqueta; el círculo, casi blanco.
        assert_eq!(en(120, 44), [31, 31, 31, 245]);
        assert_eq!(en(58, 32), [0xf2, 0xf2, 0xf2, 255]);
    }

    /// El gris de cada punto del círculo, con lo lejos que está de su centro.
    fn circulo(cartel: Cartel, escala: f32) -> Vec<(f32, u8)> {
        let (ancho, alto) = ((200.0 * escala) as usize, (112.0 * escala) as usize);
        let bgra = puntos(cartel, (&[0], 0, 0), ancho, alto, escala);
        let lejos = |i: usize| {
            let (x, y) = ((i % ancho) as f32 + 0.5, (i / ancho) as f32 + 0.5);
            (x / escala - (LADOS + 26.0)).hypot(y / escala - (ARRIBA + ALTO / 2.0))
        };
        bgra.chunks(4).enumerate().map(|(i, p)| (lejos(i), p[0])).filter(|(d, _)| *d < 13.0).collect()
    }

    #[test]
    fn cada_dibujo_de_enviar_es_distinto_y_cabe_en_su_circulo() {
        for escala in [1.0, 1.5] {
            let mut vistos = vec![circulo(Cartel::Oyen, escala)];
            for dibujo in [Dibujo::Bien, Dibujo::Celular, Dibujo::Copiar, Dibujo::Subir, Dibujo::Alerta] {
                let suyo = circulo(Cartel::Envio { dibujo, mal: false }, escala);
                let trazo = suyo.iter().filter(|(_, gris)| *gris < 0x80).count();
                assert!(trazo as f32 > 8.0 * escala * escala, "{dibujo:?} a {escala}: {trazo} puntos");
                let borde = suyo.iter().filter(|(d, _)| *d > 11.5);
                assert!(borde.clone().count() > 0 && borde.clone().all(|(_, gris)| *gris == 0xf2), "{dibujo:?} toca");
                assert!(!vistos.contains(&suyo), "{dibujo:?} es igual a otro");
                vistos.push(suyo);
            }
        }
    }

    #[test]
    fn lo_que_salio_bien_va_en_claro_y_lo_que_no_en_oscuro() {
        for (dibujo, mal, fondo) in [(Dibujo::Bien, false, 0xf2), (Dibujo::Copiar, true, 0x47)] {
            let suyo = circulo(Cartel::Envio { dibujo, mal }, 1.0);
            assert!(suyo.iter().filter(|(d, _)| *d > 11.5).all(|(_, gris)| *gris == fondo), "{dibujo:?}");
        }
    }
}
