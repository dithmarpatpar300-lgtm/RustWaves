//! Lo que dice «Enviar al celular»: el pie, sus cajas y cómo acaba cada envío.

use super::textos::Idioma;
use crate::envio::PorQue;

pub(super) struct TextosEnviar {
    pub enviar: &'static str,
    pub otro: &'static str,
    /// Delante del nombre del celular.
    pub a: &'static str,
    pub archivos: &'static str,
    pub copiado: &'static str,
    /// Cómo más se manda algo: donde hay selector y portapapeles, y donde no.
    pub tambien: &'static str,
    pub suelta: &'static str,
    /// Delante de lo que es y de `hacia` con el nombre: «Enviar 3 fotos a Pixel 8».
    pub manda: &'static str,
    pub hacia: &'static str,
    pub lo_copiado: &'static str,
    pub clave: &'static str,
    pub clave_nota: &'static str,
    pub igual: &'static str,
    /// De un `.url`: título, por qué y botón.
    pub es_enlace: &'static str,
    pub la_pagina: &'static str,
    pub enviarla: &'static str,
    pub ver: &'static str,
    pub captura: &'static str,
    pub en_total: &'static str,
    pub es_programa: &'static str,
    pub cancelar: &'static str,
    pub ver_lista: &'static str,
    pub ver_resumen: &'static str,

    pub acepta: &'static str,
    pub enviando: &'static str,
    pub lento: &'static str,
    pub recibiendo: &'static str,
    pub de: &'static str,
    pub antivirus: &'static str,

    pub copiar: &'static str,
    pub mostrar: &'static str,
    pub otra_vez: &'static str,
    pub el_resto: &'static str,

    pub llego: &'static str,
    pub guardado: &'static str,
    /// Junto a dos acciones, que con el otro no caben.
    pub guardado_corto: &'static str,
    /// Encima del nombre con el que quedó.
    pub guardado_como: &'static str,
    pub ya_copiado: &'static str,
    pub sin_copiar: &'static str,
    pub programa: &'static str,
    pub lo_quito: &'static str,
    pub sin_proteger: &'static str,
    pub no_lo_dejo: &'static str,
    pub no_se_guardo: &'static str,
    pub sin_espacio_aqui: &'static str,
    /// Delante de lo que se quiso enviar.
    pub quiso: &'static str,

    pub no_acepto: &'static str,
    pub nadie: &'static str,
    pub sin_espacio: &'static str,
    pub ocupado: &'static str,
    pub no_recibe: &'static str,
    pub en_pausa: &'static str,
    pub no_a_la_vista: &'static str,
    pub no_se_envio: &'static str,
    pub no_pudo: &'static str,
    pub cancelaron: &'static str,
    pub corte: &'static str,
    pub otro_celular: &'static str,

    pub sin_conexion: &'static str,
    pub no_sabe: &'static str,
    pub espera: &'static str,

    /// Sin conexión: al arrastrar, y en la caja «Enviar a…».
    pub luego: &'static str,
    pub luego_caja: &'static str,
    pub abre: &'static str,
    /// Delante del nombre del celular, si hay otro conectado.
    pub esperando_a: &'static str,
    pub no_se_conecto: &'static str,
    pub ya_espera: &'static str,
}

const ES: TextosEnviar = TextosEnviar {
    enviar: "Enviar al celular",
    otro: "Emparejar otro",
    a: "Enviar a",
    archivos: "Archivos y fotos",
    copiado: "Lo copiado",
    tambien: if cfg!(windows) {
        "También puedes arrastrar aquí o pulsar Ctrl + V."
    } else {
        "Arrastra a esta ventana lo que quieras enviar."
    },
    suelta: "Suelta para enviar a",
    manda: "Enviar",
    hacia: "a",
    lo_copiado: "Enviar lo copiado",
    clave: "Parece una clave",
    clave_nota: "En tu celular también llegará tapada.",
    igual: "Enviar igual",
    es_enlace: "Esto es un enlace",
    la_pagina: "El archivo no pasa, pero la página sí.",
    enviarla: "Enviarla",
    ver: "Ver",
    captura: "Captura",
    en_total: "en total.",
    es_programa: "Es un programa. Tu celular te pedirá confirmarlo aparte.",
    cancelar: "Cancelar",
    ver_lista: "Ver la lista",
    ver_resumen: "Ver el resumen",
    acepta: "Acepta en tu celular",
    enviando: "Enviando",
    lento: "Más lento, por el sonido",
    recibiendo: "Recibiendo",
    de: "de",
    antivirus: "Tu antivirus lo está revisando…",
    copiar: "Copiar",
    mostrar: "Mostrar",
    otra_vez: "Otra vez",
    el_resto: "Enviar el resto",
    llego: "Llegó a tu celular",
    guardado: "Guardado en Descargas",
    guardado_corto: "Guardado",
    guardado_como: "Guardado como",
    ya_copiado: "Copiado. Pégalo con Ctrl + V",
    sin_copiar: "No se pudo copiar",
    programa: "Programa guardado",
    lo_quito: "Tu antivirus lo quitó",
    sin_proteger: "No se pudo proteger. Se borró",
    no_lo_dejo: "Windows no dejó guardarlo",
    no_se_guardo: "No se pudo guardar",
    sin_espacio_aqui: "No hay espacio en la PC",
    quiso: "quiso enviarte",
    no_acepto: "Tu celular no lo aceptó",
    nadie: "Nadie contestó en tu celular",
    sin_espacio: "No hay espacio en tu celular",
    ocupado: "Tu celular está con otro envío",
    no_recibe: "Tu celular no recibe de esta PC",
    en_pausa: "Tu celular no acepta envíos por ahora",
    no_a_la_vista: "RustWaves no está a la vista en tu celular",
    no_se_envio: "No se envió",
    no_pudo: "Tu celular no pudo guardarlo",
    cancelaron: "Lo cancelaron en tu celular",
    corte: "Se cortó la conexión",
    otro_celular: "Otro celular tomó el lugar",
    sin_conexion: "Tu celular no está conectado",
    no_sabe: "Actualiza RustWaves en tu celular",
    espera: "Espera a que termine este envío",
    luego: "No está conectado: le llegará cuando abras RustWaves en él.",
    luego_caja: "No está conectado: los archivos le llegarán cuando abras RustWaves en él.",
    abre: "Abre RustWaves en tu celular",
    esperando_a: "Esperando a",
    no_se_conecto: "Tu celular no se conectó",
    ya_espera: "Ya hay un envío esperando",
};

const EN: TextosEnviar = TextosEnviar {
    enviar: "Send to phone",
    otro: "Pair another",
    a: "Send to",
    archivos: "Files and photos",
    copiado: "What I copied",
    tambien: if cfg!(windows) {
        "You can also drag here or press Ctrl + V."
    } else {
        "Drag what you want to send onto this window."
    },
    suelta: "Drop to send to",
    manda: "Send",
    hacia: "to",
    lo_copiado: "Send what you copied",
    clave: "This looks like a password",
    clave_nota: "It will arrive hidden on your phone too.",
    igual: "Send anyway",
    es_enlace: "This is a link",
    la_pagina: "The file can't be sent, but the page can.",
    enviarla: "Send it",
    ver: "Show",
    captura: "Screenshot",
    en_total: "in total.",
    es_programa: "It's a program. Your phone will ask you to confirm it separately.",
    cancelar: "Cancel",
    ver_lista: "See the list",
    ver_resumen: "See the summary",
    acepta: "Accept on your phone",
    enviando: "Sending",
    lento: "Slower, to protect sound",
    recibiendo: "Receiving",
    de: "of",
    antivirus: "Your antivirus is checking it…",
    copiar: "Copy",
    mostrar: "Show",
    otra_vez: "Try again",
    el_resto: "Send the rest",
    llego: "It reached your phone",
    guardado: "Saved to Downloads",
    guardado_corto: "Saved",
    guardado_como: "Saved as",
    ya_copiado: "Copied. Paste it with Ctrl + V",
    sin_copiar: "Couldn't copy it",
    programa: "Program saved",
    lo_quito: "Your antivirus removed it",
    sin_proteger: "Couldn't protect it. Deleted",
    no_lo_dejo: "Windows didn't let it be saved",
    no_se_guardo: "It couldn't be saved",
    sin_espacio_aqui: "Your PC is out of space",
    quiso: "wanted to send you",
    no_acepto: "Your phone didn't accept it",
    nadie: "Nobody answered on your phone",
    sin_espacio: "Your phone is out of space",
    ocupado: "Your phone is busy with another transfer",
    no_recibe: "Your phone doesn't receive from this PC",
    en_pausa: "Your phone isn't accepting transfers for now",
    no_a_la_vista: "RustWaves isn't on screen on your phone",
    no_se_envio: "It wasn't sent",
    no_pudo: "Your phone couldn't save it",
    cancelaron: "It was cancelled on your phone",
    corte: "The connection was lost",
    otro_celular: "Another phone took its place",
    sin_conexion: "Your phone isn't connected",
    no_sabe: "Update RustWaves on your phone",
    espera: "Wait for this transfer to finish",
    luego: "It isn't connected: it will arrive when you open RustWaves on it.",
    luego_caja: "It isn't connected: files will arrive when you open RustWaves on it.",
    abre: "Open RustWaves on your phone",
    esperando_a: "Waiting for",
    no_se_conecto: "Your phone didn't connect",
    ya_espera: "A transfer is already waiting",
};

pub(super) fn de(idioma: Idioma) -> &'static TextosEnviar {
    match idioma {
        Idioma::Es => &ES,
        Idioma::En => &EN,
    }
}

/// «Llegaron 62 de 100».
pub(super) fn llegaron(cuantos: usize, todos: usize, idioma: Idioma) -> String {
    match idioma {
        Idioma::Es if cuantos == 1 => format!("Llegó 1 de {todos}"),
        Idioma::Es => format!("Llegaron {cuantos} de {todos}"),
        Idioma::En => format!("{cuantos} of {todos} arrived"),
    }
}

/// «No se pudo leer Playa.jpg».
pub(super) fn no_se_leyo(nombre: &str, idioma: Idioma) -> String {
    if idioma == Idioma::Es { format!("No se pudo leer {nombre}") } else { format!("Couldn't read {nombre}") }
}

/// Por qué algo se queda fuera, sin decir su nombre.
pub(super) fn por_que(por: PorQue, idioma: Idioma) -> &'static str {
    let (es, en) = match por {
        PorQue::Carpeta => ("Las carpetas no: envía un .zip", "Not folders: send a .zip"),
        PorQue::AccesoDirecto => ("Los accesos directos no se envían", "Shortcuts can't be sent"),
        PorQue::EsEnlace => ("Esto es un enlace. Envíalo solo", "This is a link. Send it on its own"),
        PorQue::EsteTipo => ("Este tipo no se envía", "This type can't be sent"),
        PorQue::NoSeLeyo => ("No se pudo leer", "It couldn't be read"),
        PorQue::MuyGrande => ("Es demasiado grande: hasta 2 GB", "It's too big: up to 2 GB"),
        PorQue::PesanMucho => ("Es demasiado: hasta 4 GB por envío", "Too much: up to 4 GB at once"),
        PorQue::Demasiados => ("Son demasiados: hasta 100 archivos", "Too many: up to 100 files"),
        PorQue::ClaveLarga => {
            ("Es una clave demasiado larga. No se envió", "The password is too long. It wasn't sent")
        }
        PorQue::NadaCopiado => ("No hay nada copiado", "Nothing is copied"),
        PorQue::PortapapelesOcupado => {
            ("Otro programa usa lo copiado. Prueba otra vez", "Another program is using it. Try again")
        }
    };
    if idioma == Idioma::Es { es } else { en }
}
