//! Lo que se le pregunta al teclado. No se vigila: al elegir las teclas de un
//! atajo solo se mira lo que llegó a la propia ventana, y después, si unas ya se
//! soltaron.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, MAPVK_VK_TO_VSC, MapVirtualKeyExW, ToUnicodeEx, VK_CONTROL,
    VK_ESCAPE, VK_LCONTROL, VK_LWIN, VK_MENU, VK_RMENU, VK_RWIN, VK_SHIFT,
};

use crate::atajo::Teclas;

/// Las que solo acompañan, y Esc, que cancela.
fn no_cuenta(tecla: u16) -> bool {
    matches!(tecla, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) || tecla == VK_ESCAPE.0
}

/// La combinación que está pulsada ahora en la ventana de este hilo.
pub(super) fn pulsada() -> Option<Teclas> {
    // SAFETY: una consulta sin punteros; el bit alto dice que está abajo.
    let abajo = |tecla: u16| unsafe { GetKeyState(i32::from(tecla)) } < 0;
    // Antes de la 8 son botones del ratón.
    let tecla = (0x08..=0xFE).find(|&t| !no_cuenta(t) && abajo(t))?;
    let (ctrl, alt, shift) = (abajo(VK_CONTROL.0), abajo(VK_MENU.0), abajo(VK_SHIFT.0));
    Some(Teclas { ctrl, alt, shift, win: abajo(VK_LWIN.0) || abajo(VK_RWIN.0), tecla })
}

/// Si alguna de esas teclas sigue abajo, esté donde esté el teclado.
pub(super) fn apretadas(teclas: &[u16]) -> bool {
    // SAFETY: una consulta sin punteros; el bit alto dice que está abajo.
    teclas.iter().any(|&t| unsafe { GetAsyncKeyState(i32::from(t)) } < 0)
}

/// El carácter que escribe el teclado actual con esa combinación, si es de las
/// que escriben.
pub(super) fn escribe(teclas: Teclas) -> Option<char> {
    if !teclas.como_alt_gr() {
        return None;
    }
    let mut estado = [0u8; 256];
    let mut puestas = vec![VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU];
    puestas.extend(teclas.shift.then_some(VK_SHIFT));
    puestas.iter().for_each(|t| estado[usize::from(t.0)] = 0x80);
    let mut letras = [0u16; 8];
    let tecla = u32::from(teclas.tecla);
    // SAFETY: el estado y la salida viven durante las llamadas.
    let cuantas = unsafe {
        let teclado = GetKeyboardLayout(0);
        let rastreo = MapVirtualKeyExW(tecla, MAPVK_VK_TO_VSC, Some(teclado));
        // Con el 4 el teclado queda como estaba: ni una tecla muerta a medias.
        ToUnicodeEx(tecla, rastreo, &estado, &mut letras, 4, Some(teclado))
    };
    // Menos de cero es una tecla muerta: también escribe.
    let cuantas = if cuantas < 0 { 1 } else { cuantas as usize };
    char::decode_utf16(letras.into_iter().take(cuantas)).flatten().find(|c| !c.is_control())
}
