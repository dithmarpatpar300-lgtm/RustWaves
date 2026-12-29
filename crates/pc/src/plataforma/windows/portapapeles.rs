//! El portapapeles de Windows: leerlo cuando la persona lo pide y copiar en él,
//! con las marcas de lo que no debe guardarse.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use eframe::egui::IconData;
use eframe::icon_data::IconDataExt;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_BITMAP, CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::{PCWSTR, w};

use crate::plataforma::Copiado;

/// Con que esté, ningún programa que vigile el portapapeles debe guardarlo.
const SIN_VIGILAR: PCWSTR = w!("ExcludeClipboardContentFromMonitorProcessing");
/// Un número: con 0, ni al historial de Windows ni a la nube.
const HISTORIAL: PCWSTR = w!("CanIncludeInClipboardHistory");
const NUBE: PCWSTR = w!("CanUploadToCloudClipboard");

/// Una captura mayor no se lee: ya serían 256 MB de puntos.
const MAX_PUNTOS: usize = 64 * 1024 * 1024;

/// El portapapeles abierto por este hilo; al soltarlo se cierra.
struct Abierto;

impl Abierto {
    /// Otro programa lo puede tener abierto un instante: se insiste un poco.
    fn nuevo() -> Option<Abierto> {
        for _ in 0..5 {
            // SAFETY: sin ventana dueña.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Abierto);
            }
            thread::sleep(Duration::from_millis(20));
        }
        None
    }

    /// Lo que se saque de ese bloque, mirando solo los bytes que tiene.
    fn bytes<T>(&self, formato: u32, leer: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // SAFETY: el portapapeles está abierto por este hilo y el bloque, tomado
        // mientras se lee; `GlobalSize` dice cuánto mide.
        unsafe {
            let bloque = HGLOBAL(GetClipboardData(formato).ok()?.0);
            let inicio = GlobalLock(bloque).cast::<u8>();
            if inicio.is_null() {
                return None;
            }
            let leido = leer(std::slice::from_raw_parts(inicio, GlobalSize(bloque)));
            let _ = GlobalUnlock(bloque);
            Some(leido)
        }
    }

    fn texto(&self) -> Option<String> {
        self.bytes(numero(CF_UNICODETEXT), texto_de).filter(|t| !t.is_empty())
    }

    /// Ante una marca que no se entiende, es privado.
    fn privado(&self) -> bool {
        let no_quiere = |nombre| {
            let formato = registrado(nombre);
            hay(formato) && self.bytes(formato, dice_que_no).unwrap_or(true)
        };
        hay(registrado(SIN_VIGILAR)) || no_quiere(HISTORIAL) || no_quiere(NUBE)
    }

    fn archivos(&self) -> Vec<PathBuf> {
        // SAFETY: el portapapeles está abierto por este hilo y la lista es suya;
        // cada ruta se escribe en un sitio del tamaño que ella misma dijo, y el cero.
        unsafe {
            let Ok(lista) = GetClipboardData(numero(CF_HDROP)) else { return Vec::new() };
            let lista = HDROP(lista.0);
            (0..DragQueryFileW(lista, u32::MAX, None))
                .map(|i| {
                    let mut ruta = vec![0u16; DragQueryFileW(lista, i, None) as usize + 1];
                    let largo = DragQueryFileW(lista, i, Some(&mut ruta)) as usize;
                    PathBuf::from(OsString::from_wide(&ruta[..largo.min(ruta.len())]))
                })
                .collect()
        }
    }

    /// Windows convierte entre sus formatos de imagen: basta pedir uno.
    fn imagen(&self) -> Option<IconData> {
        // SAFETY: el mapa es del portapapeles, abierto por este hilo; no se libera
        // aquí. `puntos` mide lo que se le declara a `GetDIBits`.
        unsafe {
            let imagen = HBITMAP(GetClipboardData(numero(CF_BITMAP)).ok()?.0);
            let mut mapa = BITMAP::default();
            let tam = size_of::<BITMAP>() as i32;
            if GetObjectW(imagen.into(), tam, Some((&raw mut mapa).cast())) != tam {
                return None;
            }
            let bytes = cuanto_ocupa(mapa.bmWidth, mapa.bmHeight)?;
            let mut pedido = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: mapa.bmWidth,
                    // En negativo: la primera fila es la de arriba.
                    biHeight: -mapa.bmHeight,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let (ancho, alto) = (mapa.bmWidth as u32, mapa.bmHeight as u32);
            let mut puntos = vec![0u8; bytes];
            let pantalla = GetDC(None);
            let sitio = Some(puntos.as_mut_ptr().cast());
            let leidas = GetDIBits(pantalla, imagen, 0, alto, sitio, &mut pedido, DIB_RGB_COLORS);
            ReleaseDC(None, pantalla);
            (leidas as u32 == alto).then(|| {
                a_rgba(&mut puntos);
                IconData { rgba: puntos, width: ancho, height: alto }
            })
        }
    }

    /// Deja `bytes` en ese formato.
    fn poner(&self, formato: u32, bytes: &[u8]) -> bool {
        // SAFETY: el bloque tiene sitio para `bytes` entero. Si Windows lo acepta
        // pasa a ser suyo; si no, se libera aquí.
        unsafe {
            GlobalAlloc(GMEM_MOVEABLE, bytes.len()).is_ok_and(|bloque| {
                let destino = GlobalLock(bloque).cast::<u8>();
                if !destino.is_null() {
                    destino.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                    let _ = GlobalUnlock(bloque);
                    if SetClipboardData(formato, Some(HANDLE(bloque.0))).is_ok() {
                        return true;
                    }
                }
                let _ = GlobalFree(Some(bloque));
                false
            })
        }
    }
}

impl Drop for Abierto {
    fn drop(&mut self) {
        // SAFETY: lo abrió este hilo.
        let _ = unsafe { CloseClipboard() };
    }
}

fn numero(formato: CLIPBOARD_FORMAT) -> u32 {
    formato.0.into()
}

fn registrado(nombre: PCWSTR) -> u32 {
    // SAFETY: nombre fijo terminado en cero.
    unsafe { RegisterClipboardFormatW(nombre) }
}

fn hay(formato: u32) -> bool {
    // SAFETY: solo recibe un número.
    unsafe { IsClipboardFormatAvailable(formato) }.is_ok()
}

/// Hasta el primer cero, o entero si no lo lleva.
fn texto_de(bytes: &[u8]) -> String {
    let letras = bytes.as_chunks().0.iter().map(|l| u16::from_le_bytes(*l)).take_while(|l| *l != 0);
    char::decode_utf16(letras).map(|l| l.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

fn dice_que_no(bytes: &[u8]) -> bool {
    bytes.first_chunk::<4>().is_none_or(|n| u32::from_le_bytes(*n) == 0)
}

/// Los bytes de una imagen de ese tamaño; `None` si no tiene sentido o es enorme.
fn cuanto_ocupa(ancho: i32, alto: i32) -> Option<usize> {
    let lado = |n: i32| usize::try_from(n).ok().filter(|n| *n > 0);
    let puntos = lado(ancho)?.checked_mul(lado(alto)?)?;
    (puntos <= MAX_PUNTOS).then_some(puntos * 4)
}

/// Windows los da como azul, verde, rojo, y en una captura el cuarto no dice nada:
/// sale opaca.
fn a_rgba(puntos: &mut [u8]) {
    for p in puntos.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
}

/// Lo que haya: archivos, texto o una imagen, en ese orden. Una hoja de cálculo
/// deja texto y su dibujo: interesa el texto.
pub fn leer() -> Copiado {
    let imagen = {
        let Some(abierto) = Abierto::nuevo() else { return Copiado::Ocupado };
        let archivos = abierto.archivos();
        if !archivos.is_empty() {
            return Copiado::Archivos(archivos);
        }
        if let Some(texto) = abierto.texto() {
            return Copiado::Texto { texto, privado: abierto.privado() };
        }
        abierto.imagen()
    };
    // Con el portapapeles ya cerrado: pasar una captura grande a PNG tarda.
    imagen.and_then(|i| i.to_png_bytes().ok()).map_or(Copiado::Nada, Copiado::Imagen)
}

/// Deja `texto` en el portapapeles; si es `privado`, con las marcas para que nadie
/// lo guarde, y si no se pudieron poner no se copia. `false` si no se pudo.
pub fn copiar_con(texto: &str, privado: bool) -> bool {
    let letras: Vec<u8> = texto.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    let Some(abierto) = Abierto::nuevo() else { return false };
    // SAFETY: está abierto por este hilo.
    if unsafe { EmptyClipboard() }.is_err() {
        return false;
    }
    let marcas = [SIN_VIGILAR, HISTORIAL, NUBE];
    let puesto = (!privado || marcas.iter().all(|m| abierto.poner(registrado(*m), &0u32.to_le_bytes())))
        && abierto.poner(numero(CF_UNICODETEXT), &letras);
    if !puesto {
        // SAFETY: sigue abierto por este hilo. Que no queden marcas sueltas.
        let _ = unsafe { EmptyClipboard() };
    }
    puesto
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_texto_acaba_en_su_cero_o_en_su_bloque() {
        let bytes = |t: &str| t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(texto_de(&bytes("ñandú 🎧\0basura")), "ñandú 🎧");
        assert_eq!(texto_de(&bytes("sin cero")), "sin cero");
        assert_eq!(texto_de(&[b'a', 0, b'b']), "a", "un byte suelto no cuenta");
        assert_eq!(texto_de(&[0x00, 0xD8, b'a', 0]), "\u{FFFD}a", "media letra");
        assert_eq!(texto_de(&[]), "");
    }

    #[test]
    fn una_marca_en_cero_o_rara_es_privada() {
        assert!(dice_que_no(&[0, 0, 0, 0]));
        assert!(dice_que_no(&[0, 0, 0, 0, 9, 9]));
        assert!(dice_que_no(&[1]) && dice_que_no(&[]));
        assert!(!dice_que_no(&[1, 0, 0, 0]));
    }

    #[test]
    fn una_imagen_sin_tamano_o_enorme_no_se_lee() {
        assert_eq!(cuanto_ocupa(3840, 2160), Some(3840 * 2160 * 4));
        for (ancho, alto) in [(0, 5), (5, 0), (-1, 5), (i32::MAX, i32::MAX), (8193, 8192)] {
            assert_eq!(cuanto_ocupa(ancho, alto), None, "{ancho} {alto}");
        }
    }

    #[test]
    fn la_captura_sale_opaca_con_su_color_y_en_png() {
        // Un punto rojo y uno azul, como los da Windows.
        let mut puntos = vec![0, 0, 200, 0, 200, 0, 0, 7];
        a_rgba(&mut puntos);
        assert_eq!(puntos, [200, 0, 0, 255, 0, 0, 200, 255]);
        let png = IconData { rgba: puntos.clone(), width: 2, height: 1 }.to_png_bytes().unwrap();
        let vuelta = eframe::icon_data::from_png_bytes(&png).unwrap();
        assert_eq!((vuelta.width, vuelta.height, vuelta.rgba), (2, 1, puntos));
    }

    /// Pisa el portapapeles de quien la corre: solo a mano (`--ignored`).
    #[test]
    #[ignore = "pisa el portapapeles"]
    fn copiar_llega_al_portapapeles_y_lo_privado_va_marcado() {
        let vuelta = |privado| {
            assert!(copiar_con("CABLE Output · ñ", privado), "no se pudo copiar");
            match leer() {
                Copiado::Texto { texto, privado } => (texto, privado),
                _ => panic!("no volvió el texto"),
            }
        };
        assert_eq!(vuelta(false), ("CABLE Output · ñ".into(), false));
        assert_eq!(vuelta(true), ("CABLE Output · ñ".into(), true));
        assert!(copiar_con("", false));
    }
}
