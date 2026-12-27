//! Lo que se lee en «Letras».

use super::guia_textos::Paso;
use super::textos::aqui;

pub struct TextosLetras {
    pub cual: &'static str,
    /// Los estilos, en el orden de `Estilo::TODOS`.
    pub estilos: [Paso; 2],
    /// La que se hizo por partes. «Georgia y 1 más»; «Segoe UI, a tu medida».
    pub personalizado: &'static str,
    pub y_mas: Paso,
    pub a_tu_medida: &'static str,
    pub tamano: Paso,
    pub por_partes: Paso,
    /// «Por partes»: cada una y su muestra.
    pub a_tu_gusto: &'static str,
    pub de_fabrica: &'static str,
    pub partes: [Paso; 5],
    pub fuente: &'static str,
    /// La del equipo, la de remates y la de ancho fijo, donde no tienen nombre.
    pub fuentes: [&'static str; 3],
    pub otra: &'static str,
    pub grosor: &'static str,
    /// Normal, media, seminegrita y negrita.
    pub grosores: [&'static str; 4],
    pub cursiva: Paso,
    /// «Tus fuentes»: su nombre, el buscador, «2 de 132» y cuando no hay ninguna.
    pub tus: &'static str,
    pub buscar: &'static str,
    pub de: &'static str,
    pub ninguna: Paso,
}

pub const ES: TextosLetras = TextosLetras {
    cual: "¿Con qué letra lees mejor?",
    estilos: [
        ("Del equipo", aqui("La letra de Windows.", "La letra de tu sistema.")),
        ("Con serifa", "Títulos con remates."),
    ],
    personalizado: "Personalizado",
    y_mas: ("y", "más"),
    a_tu_medida: "a tu medida",
    tamano: ("Tamaño", "Agranda la ventana."),
    por_partes: ("Ajustar por partes", "Fuente, tamaño, grosor y cursiva"),
    a_tu_gusto: "Cada parte, a tu gusto",
    de_fabrica: "Volver a lo de fábrica",
    partes: [
        ("Títulos", "Micrófono"),
        ("Subtítulos", "Cómo suena tu voz"),
        ("Texto", "Volumen"),
        ("Notas", "Si la voz se rompe, bájalo."),
        ("Códigos", "192.168.1.20"),
    ],
    fuente: "Fuente",
    fuentes: ["Del sistema", "Con serifa", "Fija"],
    otra: "Otra…",
    grosor: "Grosor",
    grosores: ["Normal", "Media", "Seminegrita", "Negrita"],
    cursiva: ("Cursiva", "En textos largos cansa más la vista."),
    tus: "Tus fuentes",
    buscar: "Buscar",
    de: "de",
    ninguna: ("Ninguna se llama así", "Si la acabas de instalar, vuelve a abrir esta página."),
};

pub const EN: TextosLetras = TextosLetras {
    cual: "Which font reads best for you?",
    estilos: [
        ("System", aqui("Windows' own font.", "Your system's own font.")),
        ("Serif", "Titles with serifs."),
    ],
    personalizado: "Custom",
    y_mas: ("and", "more"),
    a_tu_medida: "your way",
    tamano: ("Size", "Grows the window."),
    por_partes: ("Adjust by part", "Font, size, weight and italics"),
    a_tu_gusto: "Each part, your way",
    de_fabrica: "Reset to defaults",
    partes: [
        ("Titles", "Microphone"),
        ("Subtitles", "How your voice sounds"),
        ("Body", "Volume"),
        ("Notes", "If it breaks up, lower it."),
        ("Codes", "192.168.1.20"),
    ],
    fuente: "Font",
    fuentes: ["System", "Serif", "Fixed"],
    otra: "Other…",
    grosor: "Weight",
    grosores: ["Regular", "Medium", "Semibold", "Bold"],
    cursiva: ("Italics", "Harder to read in long texts."),
    tus: "Your fonts",
    buscar: "Search",
    de: "of",
    ninguna: ("No font by that name", "If you just installed it, reopen this page."),
};
