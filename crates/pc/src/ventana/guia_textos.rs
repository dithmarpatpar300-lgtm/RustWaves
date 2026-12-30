//! Lo que se lee al emparejar y lo común de la ayuda.

use enlace::sesion::NoEntro;

use super::pasos_textos::{self, TextosPasos};
use super::textos::aqui;

/// Un paso: qué es y qué hacer.
pub type Paso = (&'static str, &'static str);

/// El número que enseña el celular y se escribe en la PC.
pub struct TextosNumero {
    /// El último paso, antes de que alguien lea el código.
    pub paso: Paso,
    /// El título de su página y lo de debajo.
    pub escribe: Paso,
    pub quiere: &'static str,
    /// Lo que va antes y después de lo que queda.
    pub quedan: (&'static str, &'static str),
    pub sin_ver: Paso,
    pub no_es_mio: &'static str,
    /// Con dos intentos por delante, y con uno.
    pub malos: [&'static str; 2],
    nadie: &'static str,
    tres: &'static str,
    tiempo: &'static str,
    anterior: &'static str,
}

impl TextosNumero {
    /// Lo que se lee junto al código nuevo.
    pub fn no_entro(&self, por: NoEntro) -> &'static str {
        match por {
            NoEntro::NoEsMio | NoEntro::SeFue => self.nadie,
            NoEntro::Tres => self.tres,
            NoEntro::Tiempo => self.tiempo,
            NoEntro::Anterior => self.anterior,
        }
    }
}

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
    pub numero: TextosNumero,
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
    numero: TextosNumero {
        paso: ("Escribe aquí el número", "Lo verás en el celular al leer el código."),
        escribe: ("Escribe el número", "Está ahora en la pantalla de ese celular."),
        quiere: "quiere unirse a esta PC",
        quedan: ("Quedan ", ""),
        sin_ver: (
            "¿Tu celular no muestra ningún número?",
            "Entonces otra persona leyó el código. Pulsa «No es mi celular» y no entrará.",
        ),
        no_es_mio: "No es mi celular",
        malos: ["Ese número no es. Te quedan 2 intentos.", "Ese número no es. Te queda 1 intento."],
        nadie: "No entró nadie. Este código es nuevo.",
        tres: "Tres números equivocados: no entró. Este código es nuevo.",
        tiempo: "Se acabó el tiempo y no entró. Este código es nuevo.",
        anterior: "Ese celular tiene un RustWaves anterior. Actualízalo y lee este código nuevo.",
    },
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
    numero: TextosNumero {
        paso: ("Type the number here", "You'll see it on the phone when it scans the code."),
        escribe: ("Type the number", "It's on that phone's screen right now."),
        quiere: "wants to join this PC",
        quedan: ("", " left"),
        sin_ver: (
            "Your phone isn't showing a number?",
            "Then someone else scanned the code. Press “Not my phone” and it won't get in.",
        ),
        no_es_mio: "Not my phone",
        malos: ["That's not the number. 2 tries left.", "That's not the number. 1 try left."],
        nadie: "Nobody got in. This is a new code.",
        tres: "Three wrong numbers, so that phone wasn't paired. This is a new code.",
        tiempo: "Time ran out, so that phone wasn't paired. This is a new code.",
        anterior: "That phone has an older RustWaves. Update it and scan this new code.",
    },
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
