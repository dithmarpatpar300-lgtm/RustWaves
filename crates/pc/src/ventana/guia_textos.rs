//! Lo que se lee al emparejar y lo común de la ayuda.

use super::pasos_textos::{self, TextosPasos};
use super::textos::aqui;

/// Un paso: qué es y qué hacer.
pub type Paso = (&'static str, &'static str);

pub struct TextosGuia {
    pub pasos: &'static TextosPasos,
    /// Los tres momentos de arriba: red, emparejar y configurar.
    pub momentos: [&'static str; 3],
    pub emparejar: &'static str,
    pub una_vez: &'static str,
    pub red_lista: Paso,
    pub sin_red: Paso,
    pub la_app: Paso,
    pub leer: Paso,
    pub configura: Paso,
    /// Lo que va antes y después del tiempo que le queda al código.
    pub sirve: (&'static str, &'static str),
    pub qr_sin_red: &'static str,
    pub no_conecta: &'static str,
    pub recorrido: &'static str,
    pub revisa: &'static str,
    pub revisiones: [Paso; 3],
    pub volver_pasos: &'static str,

    pub titulo: &'static str,
    pub los_dos: &'static str,
    pub sitio_cable: &'static str,
    /// El eslabón del cable en la cadena.
    pub nodo_cable: &'static str,
    pub tu_celular: &'static str,
    pub nombre_copiar: &'static str,
    pub nombre_copiado: &'static str,
    pub microfono_de_app: &'static str,
    pub entrada: &'static str,
    pub por_wifi: &'static str,
    pub acerca: &'static str,
}

pub const ES: TextosGuia = TextosGuia {
    pasos: &pasos_textos::ES,
    momentos: ["Red", "Emparejar", "Configurar"],
    emparejar: "Empareja tu celular",
    una_vez: "Se hace una sola vez.",
    red_lista: ("Red lista", "Esta PC está en tu red. El celular debe usar la misma."),
    sin_red: ("Esta PC no tiene red", "Conéctala a tu wifi o por cable. Se reintenta solo."),
    la_app: ("La app en tu celular", "¿Aún no la tienes? Descárgala en"),
    leer: ("Toca «Leer código QR»", "Y apunta la cámara a este código."),
    configura: ("Configura", "Al emparejar se abre la guía según lo que quieras hacer."),
    sirve: ("Sirve", "más"),
    qr_sin_red: "El código aparece cuando la PC tenga red.",
    no_conecta: "¿No conecta?",
    recorrido: "Ver el recorrido completo",
    revisa: "Revisa estas tres cosas",
    revisiones: [
        ("La misma red", "El celular, al wifi de la misma red que la PC, aunque ella use cable. Si hay VPN, apágala."),
        ("Los permisos", aqui(
            "Permite «red local» en el celular. En la PC, la red debe ser «privada» y el firewall debe dejar pasar a RustWaves.",
            "Permite «red local» en el celular. En la PC, si usas cortafuegos, deja pasar el puerto UDP 47800 en tu red.",
        )),
        ("El código", "¿Venció al emparejar? Pulsa «Crear otro código», bajo el código."),
    ],
    volver_pasos: "Volver a los pasos",
    titulo: "Cómo configurarlo",
    los_dos: "Los dos",
    sitio_cable: "Sitio de VB-Audio",
    nodo_cable: aqui("VB-CABLE", "Micrófono virtual"),
    tu_celular: "Tu celular",
    nombre_copiar: "Copiar nombre",
    nombre_copiado: "Copiado",
    microfono_de_app: "Micrófono",
    entrada: "Entrada",
    por_wifi: "por tu wifi",
    acerca: "Acerca de RustWaves",
};

pub const EN: TextosGuia = TextosGuia {
    pasos: &pasos_textos::EN,
    momentos: ["Network", "Pair", "Set up"],
    emparejar: "Pair your phone",
    una_vez: "You only do this once.",
    red_lista: ("Network ready", "This PC is on your network. The phone must use the same one."),
    sin_red: ("This PC has no network", "Connect it to Wi-Fi or a cable. It will retry on its own."),
    la_app: ("The app on your phone", "Don't have it yet? Download it at"),
    leer: ("Tap “Scan QR code”", "And point the camera at this code."),
    configura: ("Set it up", "After pairing, the guide opens for what you want to do."),
    sirve: ("Valid for", "more"),
    qr_sin_red: "The code shows up when the PC has a network.",
    no_conecta: "Not connecting?",
    recorrido: "See the full walkthrough",
    revisa: "Check these three things",
    revisiones: [
        ("The same network", "Put the phone on the Wi-Fi of the PC's network, even if the PC uses a cable. If there's a VPN, turn it off."),
        ("Permissions", aqui(
            "Allow “local network” on the phone. On the PC, the network must be “private” and the firewall must let RustWaves through.",
            "Allow “local network” on the phone. On the PC, if you use a firewall, open UDP port 47800 to your network.",
        )),
        ("The code", "Expired while pairing? Press “New code” under the code."),
    ],
    volver_pasos: "Back to the steps",
    titulo: "How to set it up",
    los_dos: "Both",
    sitio_cable: "VB-Audio website",
    nodo_cable: aqui("VB-CABLE", "Virtual microphone"),
    tu_celular: "Your phone",
    nombre_copiar: "Copy name",
    nombre_copiado: "Copied",
    microfono_de_app: "Microphone",
    entrada: "Input",
    por_wifi: "over your Wi-Fi",
    acerca: "About RustWaves",
};
