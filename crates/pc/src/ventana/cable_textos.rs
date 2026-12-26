//! Lo que dice «Conectar por cable».

pub struct TextosCable {
    /// El enlace de «¿Por qué no conecta?» y el título de la página.
    pub titulo: &'static str,
    /// Arriba, junto a «Volver».
    pub arriba: &'static str,
    pub para: &'static str,
    /// Los tres pasos: qué hacer y cómo.
    pub pasos: [(&'static str, &'static str); 3],
    /// El tercero en Linux, donde aquí no sale el código.
    pub tercero_linux: &'static str,
    /// El aviso de los datos móviles.
    pub datos: (&'static str, &'static str),
    pub esperando: (&'static str, &'static str),
    pub ayuda: &'static str,
    pub ayudas: [(&'static str, &'static str); 3],
    pub ultimo: &'static str,
    pub lee: &'static str,
    /// Va antes de lo que le queda al código.
    pub vence: &'static str,
    /// Los pasos ya cumplidos; el tercero va antes del nombre del celular.
    pub hecho: [(&'static str, &'static str); 3],
    /// La red del cable está como pública.
    pub publica: (&'static str, &'static str),
    pub conectado: &'static str,
    pub por_cable: &'static str,
    pub tu_pc: &'static str,
    pub si_sacas: &'static str,
}

pub const ES: TextosCable = TextosCable {
    titulo: "Conectar por cable",
    arriba: "Ayuda › Conectar por cable",
    para: "Para cuando no hay wifi, o se corta.",
    pasos: [
        ("Une el celular y la PC con su cable", "Uno que pase datos. Algunos solo cargan."),
        ("Activa «Compartir internet por USB»", "En los ajustes del celular, donde compartes internet."),
        ("Abre RustWaves en el celular", "Si no conecta solo, lee el código de la derecha."),
    ],
    tercero_linux: "Si no conecta solo, emparéjalo desde «Celulares».",
    datos: ("Ojo con tus datos móviles", "La PC usa el internet del celular, aunque tenga el suyo."),
    esperando: ("Esperando tu celular", "Sigue los pasos. El código saldrá aquí."),
    ayuda: "Si no aparece",
    ayudas: [
        ("El cable solo carga", "Prueba con otro cable."),
        ("Falta un paso en el celular", "Activa «Compartir internet por USB»."),
        ("Windows no reconoce el celular", "Apaga y vuelve a encender esa opción en el celular."),
    ],
    ultimo: "Falta el último paso",
    lee: "Lee este código con RustWaves.",
    vence: "Vence en",
    hecho: [
        ("El cable", "El celular está unido a esta PC."),
        ("Compartir internet por USB", "Activado en el celular."),
        ("RustWaves", "Conectado con "),
    ],
    publica: ("La red del cable", "Está como red pública y Windows no deja entrar."),
    conectado: "Conectado por cable",
    por_cable: "El sonido va por el cable.",
    tu_pc: "Tu PC",
    si_sacas: "Si sacas el cable, RustWaves lo busca otra vez por el wifi.",
};

pub const EN: TextosCable = TextosCable {
    titulo: "Connect by cable",
    arriba: "Help › Connect by cable",
    para: "For when there's no Wi-Fi, or it drops.",
    pasos: [
        ("Plug the phone into the PC with its cable", "One that carries data. Some only charge."),
        ("Turn on “USB tethering”", "In the phone's settings, where you share the internet."),
        ("Open RustWaves on the phone", "If it doesn't connect on its own, scan the code on the right."),
    ],
    tercero_linux: "If it doesn't connect on its own, pair it from “Phones”.",
    datos: ("Watch your mobile data", "The PC uses the phone's internet, even if it has its own."),
    esperando: ("Waiting for your phone", "Follow the steps. The code will show up here."),
    ayuda: "If it doesn't show up",
    ayudas: [
        ("The cable only charges", "Try another cable."),
        ("One step left on the phone", "Turn on “USB tethering”."),
        ("Windows doesn't recognize the phone", "Turn that option off and on again on the phone."),
    ],
    ultimo: "One last step",
    lee: "Scan this code with RustWaves.",
    vence: "Expires in",
    hecho: [
        ("The cable", "The phone is plugged into this PC."),
        ("USB tethering", "Turned on in the phone."),
        ("RustWaves", "Connected to "),
    ],
    publica: ("The cable network", "It is set as public and Windows won't let the phone in."),
    conectado: "Connected by cable",
    por_cable: "The sound goes through the cable.",
    tu_pc: "Your PC",
    si_sacas: "If you unplug it, RustWaves looks for the PC on Wi-Fi again.",
};
