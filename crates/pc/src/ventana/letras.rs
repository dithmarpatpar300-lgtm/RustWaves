//! Con qué letra se escribe: cinco partes, cada una con su fuente, su tamaño y
//! su grosor. De fábrica, la letra del equipo.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui::epaint::text::{Blob, Fonts, LayoutJob, TextOptions, TextWrapping, VariationCoords};
use eframe::egui::{Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Pos2, Rect};

use crate::{cerrojo, plataforma};

/// Lo que se lee, según para qué está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    /// El nombre de la pantalla y lo que está pasando.
    Titulos,
    /// El nombre de una tarjeta o de un grupo.
    Subtitulos,
    /// Opciones, botones y filas.
    Texto,
    /// Lo que explica, en gris.
    Notas,
    /// Direcciones, versiones, huellas y teclas.
    Codigos,
}

impl Parte {
    pub const TODAS: [Parte; 5] = [Parte::Titulos, Parte::Subtitulos, Parte::Texto, Parte::Notas, Parte::Codigos];
    const NOMBRES: [&str; 5] = ["titulos", "subtitulos", "texto", "notas", "codigos"];

    /// Su tamaño de fábrica, para decirlo.
    const fn base(self) -> i8 {
        [18, 14, 14, 13, 14][self as usize]
    }

    const fn peso(self) -> u16 {
        if matches!(self, Parte::Titulos | Parte::Subtitulos) { SEMI } else { NORMAL }
    }
}

const NORMAL: u16 = 400;
const SEMI: u16 = 600;
const MEDIA: u16 = 500;
/// Nada se escribe más chico.
const MINIMO: i8 = 12;
/// Lo que puede subir o bajar una parte.
const PASOS: std::ops::RangeInclusive<i8> = -1..=2;
/// A cuánto se puede agrandar la ventana, en tanto por ciento.
pub const TAMANOS: [u16; 4] = [100, 115, 130, 150];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Estilo {
    #[default]
    Equipo,
    Serifa,
}

impl Estilo {
    pub const TODOS: [Estilo; 2] = [Estilo::Equipo, Estilo::Serifa];
    const NOMBRES: [&str; 2] = ["equipo", "serifa"];

    const fn fuente(self, parte: Parte) -> Fuente {
        match (self, parte) {
            (_, Parte::Codigos) => Fuente::Fija,
            (Estilo::Serifa, Parte::Titulos) => Fuente::Serifa,
            _ => Fuente::Equipo,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fuente {
    Equipo,
    Serifa,
    /// La que da el mismo ancho a cada letra.
    Fija,
    /// Cualquiera de las instaladas, por su nombre.
    Otra(&'static str),
}

impl Fuente {
    /// La instalada que se llama así. El nombre se guarda una vez para siempre.
    pub fn llamada(nombre: &str) -> Fuente {
        thread_local! {
            static NOMBRES: RefCell<BTreeSet<&'static str>> = const { RefCell::new(BTreeSet::new()) };
        }
        Fuente::Otra(NOMBRES.with_borrow_mut(|n| {
            n.get(nombre).copied().unwrap_or_else(|| {
                let suyo: &'static str = Box::leak(nombre.into());
                n.insert(suyo);
                suyo
            })
        }))
    }

    /// La que se tocó en la lista. Las de fábrica también están ahí.
    pub fn elegida(nombre: &str) -> Fuente {
        let conocidas = [Fuente::Equipo, Fuente::Serifa, Fuente::Fija];
        conocidas.into_iter().find(|f| f.nombre() == nombre).unwrap_or_else(|| Fuente::llamada(nombre))
    }

    /// Con la que se escribe de verdad: si ya no está instalada, la del equipo.
    pub fn puesta(self) -> Fuente {
        if matches!(self, Fuente::Otra(nombre) if pesos_de(nombre).is_empty()) { Fuente::Equipo } else { self }
    }

    /// Cómo la conoce el sistema, y con qué se cambia si no está.
    pub fn nombre(self) -> &'static str {
        let hay = |nombre: &str| !pesos_de(nombre).is_empty();
        let de = |nombres: &'static [&'static str]| nombres.iter().copied().find(|n| hay(n));
        match self {
            Fuente::Equipo => None,
            Fuente::Serifa => de(&plataforma::SERIFA),
            Fuente::Fija => de(&plataforma::FIJA),
            Fuente::Otra(nombre) => Some(nombre).filter(|n| hay(n)),
        }
        .or_else(|| de(&plataforma::EQUIPO))
        .unwrap_or(plataforma::EQUIPO[0])
    }

    /// Los grosores que de verdad tiene.
    pub fn pesos(self) -> Vec<u16> {
        pesos_de(self.nombre())
    }

    /// El más parecido de los que tiene, mejor de más que de menos.
    fn peso(self, pedido: u16) -> u16 {
        let hay = self.pesos();
        hay.iter().copied().find(|p| *p >= pedido).or(hay.last().copied()).unwrap_or(pedido)
    }

    fn a_texto(self) -> &'static str {
        match self {
            Fuente::Equipo => "equipo",
            Fuente::Serifa => "serifa",
            Fuente::Fija => "fija",
            Fuente::Otra(nombre) => nombre,
        }
    }

    fn de_texto(texto: &str) -> Option<Fuente> {
        let conocidas = [Fuente::Equipo, Fuente::Serifa, Fuente::Fija];
        let conocida = conocidas.into_iter().find(|f| f.a_texto() == texto);
        // Aunque hoy no esté: si vuelve a instalarse, sigue siendo la elegida.
        conocida.or_else(|| (!texto.is_empty()).then(|| Fuente::llamada(texto)))
    }
}

thread_local! {
    /// Los grosores de cada fuente ya preguntada: en Linux cuesta un programa.
    static SABIDOS: RefCell<BTreeMap<String, Vec<u16>>> = const { RefCell::new(BTreeMap::new()) };
}

fn pesos_de(nombre: &str) -> Vec<u16> {
    if let Some(pesos) = SABIDOS.with_borrow(|s| s.get(nombre).cloned()) {
        return pesos;
    }
    let pesos = plataforma::pesos_de_fuente(nombre);
    SABIDOS.with_borrow_mut(|s| s.insert(nombre.into(), pesos.clone()));
    pesos
}

/// Cada fuente instalada, con sus grosores.
type Familias = Vec<(String, Vec<u16>)>;

/// Las de la última mirada, de cualquier hilo; vacía si aún no acabó ninguna.
static MIRADAS: Mutex<Familias> = Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    /// Cuántas veces mandó mirar esta ventana.
    pub(super) static MANDADAS: Cell<u32> = const { Cell::new(0) };
}

/// Mira en otro hilo cuáles hay ahora y las guarda: el sistema tarda, y la lista
/// se abriría con un tirón. Mientras, vale la de antes. Al acabar hace `luego`, allí.
pub fn volver_a_mirar(luego: impl FnOnce() + Send + 'static) {
    #[cfg(test)]
    MANDADAS.set(MANDADAS.get() + 1);
    std::thread::spawn(|| {
        guardar(&MIRADAS, mirar());
        luego();
    });
}

/// Si el sistema no dio ninguna, sigue la de antes.
fn guardar(donde: &Mutex<Familias>, hay: Familias) {
    if !hay.is_empty() {
        *cerrojo(donde) = hay;
    }
}

/// Se lo pregunta al sistema. Por orden alfabético.
fn mirar() -> Familias {
    // Con una coma o un salto no se podría guardar cuál es.
    let mut hay = plataforma::familias();
    hay.retain(|(nombre, _)| !nombre.is_empty() && !nombre.contains([',', '\n', '\r']));
    hay.sort_by_cached_key(|(nombre, _)| nombre.to_lowercase());
    hay.dedup_by(|a, b| a.0 == b.0);
    hay
}

/// Las guardadas; si aún no hay, se miran aquí y se guardan.
fn guardadas(donde: &Mutex<Familias>, mirar: impl FnOnce() -> Familias) -> Familias {
    let ya = cerrojo(donde).clone();
    if !ya.is_empty() {
        return ya;
    }
    let hay = mirar();
    guardar(donde, hay.clone());
    hay
}

/// Todas las instaladas en la última mirada, por orden alfabético.
pub fn instaladas() -> Vec<&'static str> {
    let hay = guardadas(&MIRADAS, mirar);
    // Lo sabido es de cada hilo: el que miró no lo deja puesto en este.
    SABIDOS.with_borrow_mut(|s| {
        // Las que se desinstalaron dejan de estar.
        s.clear();
        s.extend(hay.iter().cloned());
    });
    hay.iter()
        .filter_map(|(nombre, _)| match Fuente::llamada(nombre) {
            Fuente::Otra(suyo) => Some(suyo),
            _ => None,
        })
        .collect()
}

/// Lo que la persona cambió en una parte; lo demás sigue al estilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Cambio {
    fuente: Option<Fuente>,
    mas: i8,
    peso: Option<u16>,
    cursiva: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Letras {
    /// Del que parten los cambios.
    estilo: Estilo,
    /// Cuál de `TAMANOS`.
    pub tamano: usize,
    partes: [Cambio; 5],
    /// El estilo con que se escribe mientras la personalizada espera guardada.
    en_su_lugar: Option<Estilo>,
}

impl Letras {
    /// Si hay una personalizada, aunque ahora se escriba con otra.
    pub fn cambiada(&self) -> bool {
        self.partes != [Cambio::default(); 5]
    }

    /// El estilo con que se escribe; `None` es la personalizada.
    pub fn elegido(&self) -> Option<Estilo> {
        if self.cambiada() { self.en_su_lugar } else { Some(self.estilo) }
    }

    /// Los cambios por partes no se pierden: esperan guardados.
    pub fn con_estilo(self, estilo: Estilo) -> Letras {
        if self.cambiada() { Letras { en_su_lugar: Some(estilo), ..self } } else { Letras { estilo, ..self } }
    }

    /// La personalizada, puesta. Cambiarle una parte también la pone.
    pub fn tuya(self) -> Letras {
        Letras { en_su_lugar: None, ..self }
    }

    /// Con la que se escribe.
    fn en_uso(self) -> Letras {
        match self.en_su_lugar {
            Some(estilo) => Letras { estilo, partes: Default::default(), en_su_lugar: None, ..self },
            None => self,
        }
    }

    /// Si alguna parte lleva otra fuente que la de su estilo.
    pub fn cambia_la_fuente(&self, parte: Parte) -> bool {
        self.fuente(parte).puesta() != self.estilo.fuente(parte)
    }

    pub fn con_tamano(self, tamano: usize) -> Letras {
        Letras { tamano, ..self }
    }

    /// Sin los cambios por partes. El estilo puesto sigue; si no, vuelve el suyo.
    pub fn de_fabrica(self) -> Letras {
        let estilo = self.en_su_lugar.unwrap_or(self.estilo);
        Letras { estilo, tamano: self.tamano, ..Letras::default() }
    }

    pub fn fuente(&self, parte: Parte) -> Fuente {
        self.partes[parte as usize].fuente.unwrap_or(self.estilo.fuente(parte))
    }

    pub fn peso(&self, parte: Parte) -> u16 {
        self.fuente(parte).peso(self.partes[parte as usize].peso.unwrap_or(parte.peso()))
    }

    pub fn cursiva(&self, parte: Parte) -> bool {
        self.partes[parte as usize].cursiva
    }

    /// El tamaño que se dice de esa parte.
    pub fn puntos(&self, parte: Parte) -> i8 {
        parte.base() + self.partes[parte as usize].mas
    }

    /// Un punto más o menos, si aún se puede.
    pub fn paso(mut self, parte: Parte, cuanto: i8) -> Option<Letras> {
        let mas = self.partes[parte as usize].mas + cuanto;
        self.partes[parte as usize].mas = mas;
        (PASOS.contains(&mas) && self.puntos(parte) >= MINIMO).then_some(self)
    }

    /// Con otra fuente, su grosor vuelve al de fábrica.
    pub fn con_fuente(mut self, parte: Parte, fuente: Fuente) -> Letras {
        let suya = &mut self.partes[parte as usize];
        suya.fuente = (fuente != self.estilo.fuente(parte)).then_some(fuente);
        suya.peso = None;
        self
    }

    pub fn con_peso(mut self, parte: Parte, peso: u16) -> Letras {
        let de_fabrica = self.fuente(parte).peso(parte.peso());
        self.partes[parte as usize].peso = (peso != de_fabrica).then_some(peso);
        self
    }

    pub fn con_cursiva(mut self, parte: Parte, cursiva: bool) -> Letras {
        self.partes[parte as usize].cursiva = cursiva;
        self
    }

    /// Solo lo que no es de fábrica.
    pub fn a_texto(self) -> String {
        let mut texto = String::new();
        if self.estilo != Estilo::default() {
            texto += &format!("estilo={}\n", Estilo::NOMBRES[self.estilo as usize]);
        }
        if self.tamano > 0 {
            texto += &format!("tamano={}\n", TAMANOS[self.tamano]);
        }
        for (nombre, c) in Parte::NOMBRES.iter().zip(self.partes) {
            if c != Cambio::default() {
                let fuente = c.fuente.map_or("", Fuente::a_texto);
                let peso = c.peso.map(|p| p.to_string()).unwrap_or_default();
                let cursiva = if c.cursiva { "cursiva" } else { "" };
                texto += &format!("parte={nombre},{fuente},{},{peso},{cursiva}\n", c.mas);
            }
        }
        if let Some(estilo) = self.en_su_lugar {
            texto += &format!("en-su-lugar={}\n", Estilo::NOMBRES[estilo as usize]);
        }
        texto
    }

    /// Una línea de las de `a_texto`. Lo que no se entiende no cambia nada.
    pub fn leer(&mut self, linea: &str) {
        let Some((que, valor)) = linea.split_once('=') else { return };
        let estilo = || Estilo::NOMBRES.iter().position(|n| *n == valor).map(|i| Estilo::TODOS[i]);
        match que {
            "estilo" => self.estilo = estilo().unwrap_or(self.estilo),
            // Va después de las partes: sin ninguna no hay qué guardar.
            "en-su-lugar" if self.cambiada() => self.en_su_lugar = estilo(),
            "tamano" => {
                if let Some(i) = TAMANOS.iter().position(|t| t.to_string() == valor) {
                    self.tamano = i;
                }
            }
            "parte" => {
                let campos: Vec<&str> = valor.split(',').collect();
                let [parte, fuente, mas, peso, cursiva] = campos[..] else { return };
                let Some(i) = Parte::NOMBRES.iter().position(|n| *n == parte) else { return };
                let mas = mas.parse().ok().filter(|m| PASOS.contains(m) && Parte::TODAS[i].base() + m >= MINIMO);
                self.partes[i] = Cambio {
                    fuente: Fuente::de_texto(fuente),
                    mas: mas.unwrap_or(0),
                    peso: peso.parse().ok().filter(|p| (100..=900).contains(p)),
                    cursiva: cursiva == "cursiva",
                };
            }
            _ => {}
        }
    }
}

/// Lo que se está mirando y necesita más fuentes que las puestas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Muestra {
    #[default]
    Nada,
    /// Las de los estilos y la personalizada, esté puesta o no.
    Estilos,
}

thread_local! {
    /// Con las que se escribe en esta ventana.
    static PUESTAS: Cell<Letras> = const {
        Cell::new(Letras {
            estilo: Estilo::Equipo,
            tamano: 0,
            partes: [Cambio { fuente: None, mas: 0, peso: None, cursiva: false }; 5],
            en_su_lugar: None,
        })
    };
}

/// Cómo se llama en egui la letra de cada parte.
const FAMILIAS: [&str; 5] = Parte::NOMBRES;
/// La del texto, en negrita: lo elegido y los botones que más importan.
const FUERTE: &str = "fuerte";
/// La de los botones claros, que llevan el texto oscuro.
const OSCURA: &str = "oscura";
/// La del texto, para lo que cambia solo o al mover una barra.
const CIFRAS: &str = "cifras";
/// La del nombre del programa, que no cambia con lo que se ajuste por partes.
const MARCA: &str = "marca";
/// La muestra de la personalizada: con esto delante, el nombre de cada parte.
const TUYA: &str = "tuya ";

/// Pone las letras; se ven desde el cuadro siguiente.
pub fn poner(ctx: &Context, letras: Letras, muestra: Muestra) {
    let mut fuentes = FontDefinitions::default();
    let de_egui = fuentes.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // Varios grosores pueden salir del mismo archivo: se lee una vez.
    let mut leidas = Leidas::new();
    let puestas = letras;
    let letras = puestas.en_uso();
    let mut familia = |nombre: String, fuente: Fuente, peso: u16, titulo: bool| {
        let mut cara = |fuente, peso, titulo| cara(&mut fuentes, &mut leidas, fuente, peso, titulo);
        let mut lista: Vec<String> = cara(fuente, peso, titulo).into_iter().collect();
        // Lo que a esa le falte sale de la del equipo.
        lista.extend(cara(Fuente::Equipo, Fuente::Equipo.peso(NORMAL), false));
        lista.extend(de_egui.iter().cloned());
        fuentes.families.insert(FontFamily::Name(nombre.into()), lista);
    };
    for (nombre, parte) in FAMILIAS.into_iter().zip(Parte::TODAS) {
        familia(nombre.into(), letras.fuente(parte), letras.peso(parte), parte == Parte::Titulos);
    }
    let (texto, peso) = (letras.fuente(Parte::Texto), letras.peso(Parte::Texto));
    familia(FUERTE.into(), texto, texto.peso(peso.max(SEMI)), false);
    familia(OSCURA.into(), texto, texto.peso(peso.max(MEDIA)), false);
    // La de Windows 11 hace el 1 más angosto y la cifra bailaría; la de siempre, no.
    let quieta = if texto == Fuente::Equipo { Fuente::Otra(plataforma::EQUIPO[plataforma::EQUIPO.len() - 1]) } else { texto };
    familia(CIFRAS.into(), quieta, quieta.peso(NORMAL), false);
    let suya = letras.estilo.fuente(Parte::Texto);
    familia(MARCA.into(), suya, suya.peso(NORMAL), false);
    match muestra {
        Muestra::Nada => {}
        Muestra::Estilos => {
            for (estilo, nombre) in Estilo::TODOS.into_iter().zip(Estilo::NOMBRES) {
                let suya = estilo.fuente(Parte::Titulos);
                familia(format!("de {nombre}"), suya, suya.peso(SEMI), true);
            }
            familia("de fija".into(), Fuente::Fija, Fuente::Fija.peso(NORMAL), false);
            if puestas.cambiada() {
                for (nombre, parte) in FAMILIAS.into_iter().zip(Parte::TODAS) {
                    let titulo = parte == Parte::Titulos;
                    familia(format!("{TUYA}{nombre}"), puestas.fuente(parte), puestas.peso(parte), titulo);
                }
            }
        }
    }
    ctx.set_fonts(fuentes);
    PUESTAS.set(puestas);
}

/// Los archivos ya leídos. Una instalada lleva su renglón cambiado, y cuál es
/// dentro del archivo.
type Leidas = BTreeMap<(PathBuf, Option<u32>), Blob>;

/// Carga esa fuente con ese grosor, si aún no está, y devuelve su nombre.
fn cara(
    fuentes: &mut FontDefinitions,
    leidas: &mut Leidas,
    fuente: Fuente,
    peso: u16,
    titulo: bool,
) -> Option<String> {
    let nombre = fuente.nombre();
    // Las que lo saben hacer se dibujan distinto en grande y en chico.
    let optico = if titulo { 28.0 } else { 10.5 };
    let ajena = matches!(fuente, Fuente::Otra(_));
    let clave = format!("{nombre} {peso} {optico} {ajena}");
    if !fuentes.font_data.contains_key(&clave) {
        let (ruta, indice) = plataforma::archivo_de_fuente(nombre, peso)?;
        let cual = (ruta, ajena.then_some(indice));
        if !leidas.contains_key(&cual) {
            let mut datos = leer(&cual.0)?;
            if ajena {
                renglon_parejo(&mut datos, indice);
            }
            leidas.insert(cual.clone(), Arc::new(datos));
        }
        let coords = VariationCoords::new(vec![(*b"wght", f32::from(peso)), (*b"opsz", optico)]);
        let datos = FontData::from_blob(leidas[&cual].clone(), indice);
        // Con el mismo número, unas se ven más grandes que otras y no cabrían.
        let (alto, letra) = medidas(&datos);
        let mut scale = igualada(alto);
        // Una muy ancha tampoco cabría.
        if ajena {
            scale = scale.min(MAS_ANCHA / letra);
        }
        fuentes.font_data.insert(clave.clone(), datos.tweak(FontTweak { scale, coords, ..Default::default() }).into());
    }
    Some(clave)
}

/// Cuánto se achica una fuente para verse del tamaño de la de Windows, según lo
/// que miden sus minúsculas. Por poca diferencia, nada.
fn igualada(alto: f32) -> f32 {
    if alto > 0.53 { (0.5 / alto).max(0.8) } else { 1.0 }
}

/// Lo que puede ocupar de ancho una letra, como mucho: la mayor con la que se
/// comprueba que todo cabe.
const MAS_ANCHA: f32 = 0.55;

/// Lo alta que es una minúscula de esa fuente y lo que ocupa una letra a lo
/// ancho. Se dibujan: no todas lo dicen.
fn medidas(datos: &FontData) -> (f32, f32) {
    let mut sola = FontDefinitions::empty();
    sola.font_data.insert("x".into(), datos.clone().into());
    sola.families.insert(FontFamily::Proportional, vec!["x".into()]);
    let mut fuentes = Fonts::new(TextOptions::default(), sola);
    let mut medir = |que: &str| {
        fuentes.with_pixels_per_point(1.0).layout_no_wrap(que.into(), FontId::proportional(100.0), Color32::WHITE)
    };
    let alto = medir("x").rows[0].glyphs[0].uv_rect.size.y;
    let frase = "Enciende el micrófono del celular";
    (alto / 100.0, medir(frase).size().x / 100.0 / frase.chars().count() as f32)
}

/// Le pone a una fuente el renglón de la de Windows. Las hay que lo piden el
/// doble de alto, y sus líneas se montarían.
fn renglon_parejo(datos: &mut [u8], indice: u32) -> Option<()> {
    fn dos(datos: &[u8], en: usize) -> Option<usize> {
        Some(u16::from_be_bytes(datos.get(en..en + 2)?.try_into().ok()?).into())
    }
    fn cuatro(datos: &[u8], en: usize) -> Option<usize> {
        usize::try_from(u32::from_be_bytes(datos.get(en..en + 4)?.try_into().ok()?)).ok()
    }
    let inicio = if datos.starts_with(b"ttcf") { cuatro(datos, 12 + 4 * indice as usize)? } else { 0 };
    let tablas = dos(datos, inicio + 4)?;
    let tabla = |datos: &[u8], cual: &[u8]| {
        let suya = (0..tablas).map(|i| inicio + 12 + 16 * i).find(|&en| datos.get(en..en + 4) == Some(cual))?;
        cuatro(datos, suya + 8)
    };
    let cuadro = dos(datos, tabla(datos, b"head")? + 18)? as f32;
    let medidas = [1.079, -0.251, 0.0].map(|m| ((m * cuadro) as i16).to_be_bytes());
    for (cual, en) in [(b"hhea", 4), (b"OS/2", 68)] {
        let Some(tabla) = tabla(datos, cual) else { continue };
        for (i, medida) in medidas.iter().enumerate() {
            let en = tabla + en + 2 * i;
            datos.get_mut(en..en + 2)?.copy_from_slice(medida);
        }
    }
    Some(())
}

/// Un nombre ya dibujado, y dónde va respecto del medio de su izquierda.
pub struct Letrero {
    pub imagen: ColorImage,
    pub en: Rect,
}

/// El nombre de una instalada escrito con su propia letra. Se dibuja aparte,
/// para no cargar en la ventana todas las de la lista.
pub fn letrero(ctx: &Context, nombre: &'static str, tam: f32, ancho: f32) -> Letrero {
    let mut definidas = FontDefinitions::default();
    let de_egui = definidas.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let suya = Fuente::Otra(nombre);
    let mut lista: Vec<String> =
        cara(&mut definidas, &mut Leidas::new(), suya, suya.peso(NORMAL), false).into_iter().collect();
    lista.extend(de_egui);
    definidas.families.insert(FontFamily::Proportional, lista);

    let puntos = ctx.pixels_per_point();
    let mut fuentes = Fonts::new(ctx.fonts(|f| *f.options()), definidas);
    let mut trabajo = LayoutJob::simple_singleline(nombre.into(), FontId::proportional(tam), Color32::WHITE);
    trabajo.wrap = TextWrapping::truncate_at_width(ancho);
    let mut vista = fuentes.with_pixels_per_point(puntos);
    let galera = vista.layout_job(trabajo);
    let dibujadas = vista.image();

    // Cada letra, con su sitio en puntos de la pantalla.
    let letras: Vec<_> = galera.rows[0]
        .glyphs
        .iter()
        .filter(|g| !g.uv_rect.is_nothing())
        .map(|g| {
            let en = (g.pos + g.uv_rect.offset) * puntos;
            let [ancho, alto] = [0, 1].map(|i| i32::from(g.uv_rect.max[i]) - i32::from(g.uv_rect.min[i]));
            let (x, y) = (en.x.round() as i32, en.y.round() as i32);
            (g.uv_rect.min.map(i32::from), [x, y, x + ancho, y + alto])
        })
        .collect();
    let borde = |i: usize, elegir: fn(i32, i32) -> i32| letras.iter().map(|(_, r)| r[i]).reduce(elegir).unwrap_or(0);
    let [izq, arriba] = [borde(0, i32::min), borde(1, i32::min)];
    let [ancho, alto] = [borde(2, i32::max) - izq, borde(3, i32::max) - arriba].map(|lado| lado.max(1));
    let mut imagen = ColorImage::filled([ancho as usize, alto as usize], Color32::TRANSPARENT);
    for ([u, v], [x0, y0, x1, y1]) in letras {
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            let tinta = dibujadas[((u + x - x0) as usize, (v + y - y0) as usize)];
            let punto = &mut imagen[((x - izq) as usize, (y - arriba) as usize)];
            // Dos letras pueden tocarse.
            if tinta.a() > punto.a() {
                *punto = tinta;
            }
        }
    }
    let min = Pos2::new(izq as f32, arriba as f32) / puntos;
    let medio = eframe::egui::vec2(0.0, galera.size().y / 2.0);
    let mide = eframe::egui::vec2(ancho as f32, alto as f32) / puntos;
    Letrero { imagen, en: Rect::from_min_size(min - medio, mide) }
}

/// Un archivo de fuente de los que egui sabe leer: con otro, se cae.
fn leer(ruta: &Path) -> Option<Vec<u8>> {
    let datos = std::fs::read(ruta).ok()?;
    let firmas: [&[u8]; 4] = [&[0, 1, 0, 0], b"OTTO", b"true", b"ttcf"];
    firmas.iter().any(|f| datos.starts_with(f)).then_some(datos)
}

/// Los siete tamaños.
fn escala(tam: f32) -> f32 {
    [12.0, 13.0, 14.0, 16.0, 18.0, 20.0].into_iter().find(|t| tam <= t + 0.5).unwrap_or(24.0)
}

fn de(parte: Parte, familia: &str, tam: f32) -> FontId {
    let mas = f32::from(PUESTAS.get().en_uso().partes[parte as usize].mas);
    FontId::new((escala(tam) + mas).max(f32::from(MINIMO)), FontFamily::Name(familia.into()))
}

fn de_parte(parte: Parte, tam: f32) -> FontId {
    de(parte, FAMILIAS[parte as usize], tam)
}

/// Lo que se lee: por debajo de 13 es una nota.
pub fn letra(tam: f32) -> FontId {
    de_parte(if tam < 13.0 { Parte::Notas } else { Parte::Texto }, tam.max(12.5))
}

/// Lo que da nombre: desde 16 es un título.
pub fn negrita(tam: f32) -> FontId {
    de_parte(if tam < 16.0 { Parte::Subtitulos } else { Parte::Titulos }, tam)
}

/// El texto de lo elegido y de los botones que más importan.
pub fn fuerte(tam: f32) -> FontId {
    de(Parte::Texto, FUERTE, tam)
}

/// El texto oscuro de un botón claro. Un punto menos gruesa que [`fuerte`]: egui engorda
/// los bordes de las letras para que las claras se lean sobre oscuro, y a las oscuras
/// las empasta.
pub fn oscura(tam: f32) -> FontId {
    de(Parte::Texto, OSCURA, tam)
}

/// Un número que cambia: todas sus cifras miden lo mismo.
pub fn cifra(tam: f32) -> FontId {
    de(Parte::Texto, CIFRAS, tam)
}

/// El texto de siempre, también en chico.
pub fn normal(tam: f32) -> FontId {
    de_parte(Parte::Texto, tam)
}

/// Direcciones, versiones, huellas y teclas.
pub fn codigo(tam: f32) -> FontId {
    de_parte(Parte::Codigos, tam)
}

/// El nombre del programa y los rótulos que no deben cambiar.
pub fn marca(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name(MARCA.into()))
}

/// Una muestra, si ya está cargada.
fn muestra(ctx: &Context, familia: String, tam: f32) -> Option<FontId> {
    let familia = FontFamily::Name(familia.into());
    ctx.fonts(|f| f.definitions().families.contains_key(&familia)).then(|| FontId::new(tam, familia))
}

/// Los títulos y los códigos de un estilo; con `None`, los de la personalizada.
pub fn de_estilo(ctx: &Context, estilo: Option<Estilo>, titulos: f32, codigos: f32) -> [Option<FontId>; 2] {
    match estilo {
        Some(e) => {
            [(Estilo::NOMBRES[e as usize], titulos), ("fija", codigos)].map(|(n, tam)| muestra(ctx, format!("de {n}"), tam))
        }
        None => [(Parte::Titulos, titulos), (Parte::Codigos, codigos)]
            .map(|(p, tam)| muestra(ctx, format!("{TUYA}{}", FAMILIAS[p as usize]), tam)),
    }
}

/// Una parte como quedaría con la personalizada, aunque ahora se escriba con otra.
pub fn de_tuya(ctx: &Context, parte: Parte, tam: f32) -> Option<FontId> {
    let puestas = PUESTAS.get();
    if !puestas.cambiada() {
        return Some(de_parte(parte, tam));
    }
    let mas = f32::from(puestas.partes[parte as usize].mas);
    muestra(ctx, format!("{TUYA}{}", FAMILIAS[parte as usize]), (escala(tam) + mas).max(f32::from(MINIMO)))
}

/// Si lo escrito con ella va en cursiva.
pub fn inclinada(fuente: &FontId) -> bool {
    let FontFamily::Name(nombre) = &fuente.family else { return false };
    let puestas = PUESTAS.get();
    let (letras, parte) = match nombre.strip_prefix(TUYA) {
        Some(parte) => (puestas, parte),
        None => (puestas.en_uso(), if [FUERTE, CIFRAS].contains(&&**nombre) { "texto" } else { nombre }),
    };
    FAMILIAS.iter().position(|f| *f == parte).is_some_and(|i| letras.partes[i].cursiva)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn vuelta(letras: Letras) -> Letras {
        let mut otras = Letras::default();
        letras.a_texto().lines().for_each(|l| otras.leer(l));
        otras
    }

    fn de_prueba() -> Context {
        let ctx = Context::default();
        poner(&ctx, Letras::default(), Muestra::Nada);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        ctx
    }

    #[cfg(windows)]
    #[test]
    fn solo_se_achican_las_que_se_ven_mas_grandes() {
        let escala = |nombre| {
            let (ruta, indice) = plataforma::archivo_de_fuente(nombre, 400).unwrap();
            igualada(medidas(&FontData::from_blob(Arc::new(leer(&ruta).unwrap()), indice)).0)
        };
        assert_eq!(["Segoe UI", "Georgia", "Consolas"].map(escala), [1.0; 3]);
        assert!((0.88..0.94).contains(&escala("Verdana")), "{}", escala("Verdana"));
    }

    #[test]
    fn lo_elegido_vuelve_igual_y_lo_raro_no_cambia_nada() {
        assert_eq!(Letras::default().a_texto(), "");
        // Una que hoy no está también se recuerda, por si vuelve.
        let otra = Fuente::Otra("No existe");
        let letras = Letras { estilo: Estilo::Serifa, tamano: 2, ..Letras::default() }
            .con_fuente(Parte::Notas, otra)
            .con_cursiva(Parte::Notas, true)
            .paso(Parte::Codigos, 1)
            .unwrap();
        assert_eq!(vuelta(letras), letras);
        let mut raras = letras;
        for linea in ["estilo=nada", "tamano=99", "parte=notas", "parte=pie,,1,,", "otra=1", "nada"] {
            raras.leer(linea);
        }
        assert_eq!(raras, letras);
        // Un tamaño fuera de lo que se ofrece no deja la letra ilegible.
        raras.leer("parte=notas,,-9,5,");
        assert_eq!(raras.puntos(Parte::Notas), 13);
    }

    #[test]
    fn el_tamano_se_mueve_poco_y_nunca_baja_de_doce() {
        let l = Letras::default();
        assert_eq!(l.paso(Parte::Notas, -1).map(|l| l.puntos(Parte::Notas)), Some(12));
        assert!(l.paso(Parte::Notas, -1).unwrap().paso(Parte::Notas, -1).is_none());
        let mas = l.paso(Parte::Texto, 2).unwrap();
        assert!(mas.paso(Parte::Texto, 1).is_none());
        assert_eq!(mas.puntos(Parte::Texto), 16);
    }

    #[test]
    fn volver_a_elegir_lo_de_fabrica_no_cuenta_como_cambio() {
        let l = Letras::default().con_fuente(Parte::Texto, Fuente::Serifa);
        assert!(l.cambiada());
        assert!(!l.con_fuente(Parte::Texto, Fuente::Equipo).cambiada());
        let suyo = l.de_fabrica().peso(Parte::Titulos);
        assert!(!l.de_fabrica().con_peso(Parte::Titulos, suyo).cambiada());
    }

    #[test]
    fn probar_otro_estilo_no_borra_la_personalizada() {
        let tuya = Letras::default().con_fuente(Parte::Texto, Fuente::Serifa).con_cursiva(Parte::Notas, true);
        assert_eq!(tuya.elegido(), None);
        let otra = tuya.con_estilo(Estilo::Serifa);
        assert_eq!((otra.elegido(), otra.cambiada()), (Some(Estilo::Serifa), true));
        // Se escribe con el estilo de fábrica, y la guardada vuelve entera.
        assert_eq!(otra.en_uso(), Letras::default().con_estilo(Estilo::Serifa));
        assert_eq!(otra.tuya(), tuya);
        assert_eq!(vuelta(otra), otra);
        assert_eq!(vuelta(otra).con_estilo(Estilo::Equipo).tuya(), tuya);
    }

    #[test]
    fn solo_volver_a_lo_de_fabrica_borra_la_personalizada() {
        let tuya = Letras::default().con_estilo(Estilo::Serifa).con_cursiva(Parte::Notas, true).con_tamano(2);
        // Puesta, vuelve el estilo del que partió; guardada, sigue el que se usa.
        assert_eq!(tuya.de_fabrica(), Letras::default().con_estilo(Estilo::Serifa).con_tamano(2));
        assert_eq!(tuya.con_estilo(Estilo::Equipo).de_fabrica(), Letras::default().con_tamano(2));
        // Deshecha a mano, tampoco queda nada esperando.
        assert_eq!(tuya.con_cursiva(Parte::Notas, false).elegido(), Some(Estilo::Serifa));
        // Sin partes cambiadas no hay a qué volver.
        let mut suelta = Letras::default();
        suelta.leer("en-su-lugar=serifa");
        assert_eq!(suelta, Letras::default());
    }

    #[test]
    fn solo_hay_siete_tamanos() {
        let mut vistos: Vec<f32> = (90..260).map(|t| escala(t as f32 / 10.0)).collect();
        vistos.dedup();
        assert_eq!(vistos, [12.0, 13.0, 14.0, 16.0, 18.0, 20.0, 24.0]);
    }

    #[test]
    fn una_fuente_que_no_esta_cede_a_la_del_equipo() {
        let falta = Fuente::Otra("No existe");
        assert_eq!(falta.nombre(), Fuente::Equipo.nombre());
        assert_eq!(falta.pesos(), Fuente::Equipo.pesos());
        assert_eq!((falta.puesta(), Fuente::Serifa.puesta()), (Fuente::Equipo, Fuente::Serifa));
    }

    #[test]
    fn la_lista_ya_mirada_no_se_vuelve_a_pedir() {
        let una = |nombre: &str| vec![(nombre.to_string(), vec![400])];
        let donde = Mutex::new(Vec::new());
        // Sin ninguna guardada se espera, y esa se queda.
        assert_eq!(guardadas(&donde, || una("Arial")), una("Arial"));
        assert_eq!(guardadas(&donde, || panic!("ya estaba")), una("Arial"));
        // Otra mirada la pone al día; si el sistema no contesta, sigue la que había.
        guardar(&donde, una("Nueva"));
        guardar(&donde, Vec::new());
        assert_eq!(guardadas(&donde, || panic!("ya estaba")), una("Nueva"));
    }

    /// Los grosores sabidos son de cada hilo: la ventana los tiene aunque mirara otro.
    #[test]
    fn al_pedir_la_lista_se_saben_sus_grosores_en_este_hilo() {
        std::thread::spawn(instaladas).join().unwrap();
        assert!(SABIDOS.with_borrow(BTreeMap::is_empty));
        let hay = instaladas();
        assert!(!hay.is_empty() && SABIDOS.with_borrow(|s| hay.iter().all(|n| s.contains_key(*n))));
    }

    /// Cada una de las instaladas en este equipo, sin dejar ninguna.
    #[test]
    fn todas_las_instaladas_se_dibujan_con_el_mismo_renglon() {
        let ctx = de_prueba();
        for nombre in instaladas() {
            let l = letrero(&ctx, nombre, 16.0, 300.0);
            assert!(l.imagen.pixels().iter().any(|p| p.a() > 128), "{nombre} no se ve");
            assert!(l.en.max.x <= 303.0 && l.en.height() < 40.0, "{nombre}: {:?}", l.en);
            let (ruta, indice) = plataforma::archivo_de_fuente(nombre, 400).unwrap();
            let mut datos = leer(&ruta).unwrap_or_else(|| panic!("{nombre}: no se lee {}", ruta.display()));
            renglon_parejo(&mut datos, indice).unwrap_or_else(|| panic!("{nombre}: no tiene renglón"));
            let mut sola = FontDefinitions::empty();
            sola.font_data.insert("x".into(), FontData::from_blob(Arc::new(datos), indice).into());
            sola.families.insert(FontFamily::Proportional, vec!["x".into()]);
            let alto = Fonts::new(TextOptions::default(), sola)
                .with_pixels_per_point(1.0)
                .row_height(&FontId::proportional(100.0));
            assert!((132.0..134.0).contains(&alto), "{nombre}: {alto}");
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "solo mide"]
    fn cuanto_ocupa_cada_una() {
        for nombre in instaladas() {
            for peso in [400, 700] {
                let (ruta, indice) = plataforma::archivo_de_fuente(nombre, peso).unwrap();
                let (alto, ancho) = medidas(&FontData::from_blob(Arc::new(leer(&ruta).unwrap()), indice));
                let escala = igualada(alto).min(MAS_ANCHA / ancho);
                println!("{:.3} {nombre} {peso} x={alto:.2} ancho={ancho:.3} escala={escala:.2}", ancho * escala);
            }
        }
        let ctx = de_prueba();
        let mut cuestan: Vec<_> = instaladas()
            .into_iter()
            .map(|nombre| {
                let desde = std::time::Instant::now();
                letrero(&ctx, nombre, 16.0, 300.0);
                (desde.elapsed(), nombre)
            })
            .collect();
        cuestan.sort();
        println!("todas: {:?}; peores: {:?}", cuestan.iter().map(|c| c.0).sum::<std::time::Duration>(), &cuestan[cuestan.len().saturating_sub(8)..]);
    }

    #[cfg(windows)]
    #[test]
    fn el_grosor_es_uno_de_los_que_tiene() {
        assert_eq!(Fuente::Serifa.pesos(), [400, 700]);
        assert_eq!(Letras::default().con_estilo(Estilo::Serifa).peso(Parte::Titulos), 700);
        assert_eq!(Letras::default().peso(Parte::Titulos), 600);
    }
}
