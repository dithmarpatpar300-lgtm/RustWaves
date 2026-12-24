//! Las salidas de Windows: cuál es la de siempre, y ponerla o quitarla en
//! silencio.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::core::HSTRING;

use super::{Altavoces, Defecto};

pub struct Salidas;

fn enumerador() -> Option<IMMDeviceEnumerator> {
    // SAFETY: COM se abre en este hilo las veces que haga falta; si ya estaba
    // abierto de otra forma, sirve igual, así que el resultado no importa.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
    }
}

fn volumen(salida: &IMMDevice) -> Option<IAudioEndpointVolume> {
    // SAFETY: activa en una salida válida la interfaz que se pide por su tipo.
    unsafe { salida.Activate(CLSCTX_ALL, None).ok() }
}

fn volumen_de(id: &str) -> Option<IAudioEndpointVolume> {
    // SAFETY: el identificador es un texto válido mientras dura la llamada.
    let salida = unsafe { enumerador()?.GetDevice(&HSTRING::from(id)).ok()? };
    // Una desenchufada se deja encontrar, pero no activar.
    volumen(&salida)
}

fn es_mudo(volumen: &IAudioEndpointVolume) -> Option<bool> {
    // SAFETY: la interfaz es válida.
    unsafe { volumen.GetMute().ok().map(|m| m.as_bool()) }
}

impl Altavoces for Salidas {
    fn por_defecto(&self) -> Option<Defecto> {
        // SAFETY: el texto que da `GetId` es de COM y se libera aquí, ya copiado.
        let (salida, id) = unsafe {
            let salida = enumerador()?.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let texto = salida.GetId().ok()?;
            let id = texto.to_string();
            CoTaskMemFree(Some(texto.0.cast_const().cast()));
            (salida, id.ok()?)
        };
        let mudo = es_mudo(&volumen(&salida)?)?;
        Some(Defecto { id, cable: crate::salida::suena_por_el_cable(), mudo })
    }

    fn mudo(&self, id: &str) -> Option<bool> {
        es_mudo(&volumen_de(id)?)
    }

    fn poner_mudo(&self, id: &str, mudo: bool) -> bool {
        // SAFETY: la interfaz es válida; sin contexto de quien cambia.
        volumen_de(id).is_some_and(|v| unsafe { v.SetMute(mudo, std::ptr::null()).is_ok() })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    #[ignore = "silencia un momento la salida de sonido de esta PC"]
    fn calla_y_devuelve_la_salida_de_esta_pc() {
        let antes = Salidas.por_defecto().expect("hay salida");
        assert!(Salidas.poner_mudo(&antes.id, !antes.mudo));
        let cambiado = Salidas.mudo(&antes.id);
        assert!(Salidas.poner_mudo(&antes.id, antes.mudo));
        assert_eq!(cambiado, Some(!antes.mudo));
        assert_eq!(Salidas.mudo(&antes.id), Some(antes.mudo));
    }
}
