//! «Enviar al celular»: el pie de la columna, la caja para elegir qué, lo que se
//! confirma antes de que salga, arrastrar y Ctrl + V.
//!
//! Los nombres y los textos son de la persona: aquí se pintan y a ningún otro
//! sitio van. La ventana no toca el disco: lo que haya que mirar va en un hilo.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use eframe::egui::{
    Align2, Area, Color32, ColorImage, Context, CornerRadius, Event, Id, Key, Order, OutputCommand, Pos2, Rect, Shape,
    Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use enlace::archivos::{Archivo, Oferta, Respuesta, Resultado};
use enlace::direccion::{Dicho, leer_texto};
use enlace::envios::{Fase, Final, NoSale};
use enlace::sesion::Corte;
use enlace::tipo::{Donde, Tipo, tipo};

use super::caja::{AQUI, Caja, Fila, Parte, Toque, peso, resumen};
use super::enviar_textos::{self, llegaron, no_se_leyo, por_que};
use super::piezas::{self, BAJA, BUENA, ENLACE, Icono, MEDIA, SUAVE, TEXTO, VOZ, cifra, con_alfa, letra, negrita};
use super::pregunta::{ESPERA, Guarda, TAPADA, escape, fila_de_enlace};
use super::sitios::Pila;
use super::textos::Idioma;
use super::{Tarjeta, Ventana};
use crate::envio::{EnMarcha, Fuera, Lista, Pide, PorQue, cosas};
use crate::motor::{Orden, Vista};
use crate::plataforma::Copiado;

/// Con más, se enseña cuántos hay de cada tipo.
const A_LA_VISTA: usize = 3;
/// Lo que se queda en el pie: por qué no se pudo, cómo acabó, y cómo acabó si
/// aún se puede hacer algo.
const AVISO: f64 = 5.0;
const ACABO: f64 = 6.0;
const CON_ENLACE: f64 = 20.0;
/// Cada cuánto se mira por dónde va.
const AVANCE: Duration = Duration::from_millis(250);
/// Hasta donde se achica una captura para enseñarla: el doble de su hueco.
const VISTA_PREVIA: [usize; 2] = [640, 208];
const CLARO: Color32 = Color32::from_rgb(0xcf, 0xcf, 0xcf);

/// Lo de «Enviar» que solo sabe la ventana.
#[derive(Default)]
pub(super) struct Enviar {
    /// La caja «Enviar a Pixel 8».
    abierta: bool,
    /// Lo que se está confirmando, para saber cuándo es otra cosa.
    cual: Option<Arc<Oferta>>,
    guarda: Guarda,
    /// «Ver la lista», y la clave a la vista.
    entera: bool,
    destapada: bool,
    previa: Previa,
    /// Por qué no se pudo ni intentar.
    aviso: Option<NoSale>,
    /// Lo que se lee en el pie y desde cuándo.
    desde: Option<(Quien, f64)>,
    arrastre: Option<Arrastre>,
    /// Se pulsó Ctrl + V fuera de un campo.
    pegar: bool,
    /// Se está preguntando si cerrar con un envío a medias, y ya dijo que sí.
    cerrando: bool,
    cerrar_igual: bool,
}

/// La captura que se confirma, achicada.
#[derive(Default)]
enum Previa {
    #[default]
    Nada,
    Viene(Receiver<Option<ColorImage>>),
    Lista(TextureHandle),
}

/// Lo que se tiene cogido sobre la ventana.
struct Arrastre {
    rutas: Vec<PathBuf>,
    /// Lo que pesa, si se sabe de todos.
    peso: Arc<OnceLock<u64>>,
}

/// De qué habla el pie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quien {
    Aviso,
    /// La lista, o repetir, no salió.
    NoSalio,
    /// No había nada que mandar.
    Fuera,
    Envio(u32),
}

/// El renglón que ocupa el pie en lugar de los botones.
struct Renglon {
    quien: Quien,
    dibujo: Option<(Icono, Color32)>,
    que: String,
    /// Lo que lleva, de 0 a 1.
    parte: Option<f32>,
    enlace: Option<(&'static str, Pide)>,
    /// La ×.
    cancelar: Option<Pide>,
    /// Lo que dura a la vista; `None`, hasta que cambie.
    dura: Option<f64>,
}

impl Renglon {
    fn nuevo(quien: Quien, dibujo: Icono, color: Color32, que: impl Into<String>) -> Renglon {
        let dura = Some(if matches!(quien, Quien::Envio(_)) { ACABO } else { AVISO });
        Renglon { quien, dibujo: Some((dibujo, color)), que: que.into(), parte: None, enlace: None, cancelar: None, dura }
    }

    fn con(mut self, enlace: Option<(&'static str, Pide)>) -> Renglon {
        if enlace.is_some() {
            (self.enlace, self.dura) = (enlace, Some(CON_ENLACE));
        }
        self
    }
}

/// El pie de un envío; `None`, siguen los botones.
fn de_envio(e: &EnMarcha, de: &str, idioma: Idioma) -> Option<Renglon> {
    let t = enviar_textos::de(idioma);
    let v = &e.envio;
    let quien = Quien::Envio(v.n);
    let parte = if v.total == 0 { 0.0 } else { (v.van as f64 / v.total as f64).min(1.0) as f32 };
    let avance = |que: String| Renglon {
        quien,
        dibujo: None,
        que,
        parte: Some(parte),
        enlace: None,
        cancelar: Some(Pide::Cancelar(v.n)),
        dura: None,
    };
    match v.fase {
        // La pregunta va encima de la ventana.
        Fase::Mirando | Fase::Preguntando | Fase::ALaVista => None,
        Fase::Esperando => {
            let cancelar = Some(Pide::Cancelar(v.n));
            Some(Renglon { cancelar, dura: None, ..Renglon::nuevo(quien, Icono::Celular, SUAVE, t.acepta) })
        }
        Fase::Pasando(_) | Fase::Guardando(_) if v.sale => {
            let lento = v.lento && matches!(v.fase, Fase::Pasando(_));
            Some(avance(if lento { t.lento } else { t.enviando }.into()))
        }
        Fase::Guardando(i) if archivos(&v.oferta).get(i).is_some_and(|a| lo_mira_el_antivirus(&a.nombre)) => {
            Some(Renglon { dura: None, ..Renglon::nuevo(quien, Icono::Escudo, MEDIA, t.antivirus) })
        }
        Fase::Pasando(i) | Fase::Guardando(i) => {
            // Solo cuentan los que la persona aceptó.
            let todos = v.aceptados.count_ones();
            let va = (v.aceptados & (u128::MAX >> (127 - i.min(127)))).count_ones();
            let que = if todos > 1 { format!("{} {va} {} {todos}", t.recibiendo, t.de) } else { t.recibiendo.into() };
            Some(avance(que))
        }
        Fase::Fin(fin) => como_acabo(e, fin, de, idioma, true),
    }
}

/// Lo que se lee en el pie de uno que acabó, sin el nombre de ningún archivo: es
/// para el aviso junto al reloj.
pub(crate) fn lo_que_paso(e: &EnMarcha, fin: Final, de: &str, idioma: Idioma) -> Option<String> {
    como_acabo(e, fin, de, idioma, false).map(|r| r.que)
}

/// Los de la oferta; ninguno si es un enlace o un texto.
fn archivos(oferta: &Oferta) -> &[Archivo] {
    if let Oferta::Archivos(archivos) = oferta { archivos } else { &[] }
}

/// Lo que esta PC le da a mirar al antivirus.
fn lo_mira_el_antivirus(nombre: &str) -> bool {
    let suyo = tipo(nombre, AQUI);
    cfg!(windows) && (suyo.fuerte() || matches!(suyo, Tipo::Comprimido | Tipo::Macros))
}

/// Cómo acabó, con su causa de verdad; `nombra`, también de qué archivo. `None`: ya
/// lo sabe quien lo hizo.
fn como_acabo(e: &EnMarcha, fin: Final, de: &str, idioma: Idioma, nombra: bool) -> Option<Renglon> {
    let t = enviar_textos::de(idioma);
    let v = &e.envio;
    let quien = Quien::Envio(v.n);
    let (ya, todos) = e.llegaron();
    let mal = |dibujo, que: &str| Renglon::nuevo(quien, dibujo, BAJA, que);
    let mostrar = || (!v.sale).then_some((t.mostrar, Pide::VerDescargas));
    let repetir = |que| (v.sale && e.por_repetir > 0).then_some((que, Pide::Repetir));
    let algunos = || llegaron(ya, todos, idioma);
    // Lo que falta, o lo que sí se guardó.
    let sigue = || repetir(t.el_resto).or_else(mostrar);
    Some(match fin {
        Final::Cancelado { por_mi: true } => return None,
        Final::Contesto(Respuesta::NadieContesto) if !v.sale => {
            let que = format!("{de} {} {}", t.quiso, cosas(&v.oferta, AQUI, idioma));
            Renglon::nuevo(quien, Icono::Info, SUAVE, que)
        }
        // Lo contestó la persona, o el celular ya dice allí por qué no.
        Final::Contesto(_) if !v.sale => return None,
        Final::Contesto(no) => match no {
            Respuesta::Rechazado => mal(Icono::Cerrar, t.no_acepto),
            Respuesta::NadieContesto => mal(Icono::Hora, t.nadie).con(repetir(t.otra_vez)),
            Respuesta::SinEspacio(_) => mal(Icono::Archivo, t.sin_espacio),
            Respuesta::Ocupado => mal(Icono::Subir, t.ocupado).con(repetir(t.otra_vez)),
            Respuesta::NoRecibo => mal(Icono::Escudo, t.no_recibe),
            Respuesta::EnPausa(_) => mal(Icono::Hora, t.en_pausa),
            Respuesta::NoALaVista => mal(Icono::Celular, t.no_a_la_vista).con(repetir(t.otra_vez)),
            _ => mal(Icono::Alerta, t.no_se_envio),
        },
        // Un enlace o un texto no llevan archivos que contar.
        Final::Listo if v.sale && !matches!(*v.oferta, Oferta::Archivos(_)) => {
            Renglon::nuevo(quien, Icono::Bien, BUENA, t.llego)
        }
        Final::Listo if ya == todos && ya > 0 => {
            let que = match (v.sale, archivos(&v.oferta), e.nombres.values().next()) {
                (true, ..) => t.llego.into(),
                (_, [uno], _) if tipo(&uno.nombre, AQUI) == Tipo::Programa => t.programa.into(),
                (_, [_], Some(otro)) if nombra => format!("{} {otro}", t.guardado_como),
                _ => t.guardado.into(),
            };
            Renglon::nuevo(quien, Icono::Bien, BUENA, que).con(mostrar())
        }
        Final::Listo if ya > 0 => Renglon::nuevo(quien, Icono::Bien, BUENA, algunos()).con(sigue()),
        Final::Listo => ninguno(e, idioma, nombra).con(repetir(t.otra_vez)),
        _ if ya > 0 => {
            let dibujo = if matches!(fin, Final::Cancelado { .. }) { Icono::Cerrar } else { Icono::Conexion };
            mal(dibujo, &algunos()).con(sigue())
        }
        Final::Cancelado { .. } => mal(Icono::Cerrar, t.cancelaron),
        Final::Corte(Some(Corte::Reemplazado)) => mal(Icono::Celular, t.otro_celular),
        Final::SinAvance | Final::Corte(_) | Final::Fallo => mal(Icono::Conexion, t.corte).con(repetir(t.otra_vez)),
    })
}

/// No llegó ninguno, y tampoco se cortó: lo que pasó con el primero.
fn ninguno(e: &EnMarcha, idioma: Idioma, nombra: bool) -> Renglon {
    let t = enviar_textos::de(idioma);
    let v = &e.envio;
    let distinto = |r: &&Option<Resultado>| !matches!(r, None | Some(Resultado::NoAceptado));
    let i = v.resultados.iter().position(|r| distinto(&r)).unwrap_or(0);
    let nombre = archivos(&v.oferta).get(i).map_or("", |a| &a.nombre);
    let (dibujo, que) = match (v.resultados.get(i).copied().flatten(), v.sale) {
        (Some(Resultado::NoAceptado), true) => (Icono::Cerrar, t.no_acepto.into()),
        (Some(Resultado::NoSeLeyo), _) if nombra => (Icono::Archivo, no_se_leyo(nombre, idioma)),
        (Some(Resultado::NoSeLeyo), _) => (Icono::Archivo, por_que(PorQue::NoSeLeyo, idioma).into()),
        (Some(Resultado::SinEspacio), true) => (Icono::Archivo, t.sin_espacio.into()),
        (Some(Resultado::SinEspacio), false) => (Icono::Archivo, t.sin_espacio_aqui.into()),
        (Some(Resultado::Antivirus), false) => (Icono::Alerta, t.lo_quito.into()),
        (Some(Resultado::SinProteger), false) => (Icono::Alerta, t.sin_proteger.into()),
        (Some(Resultado::NoLoDejo), false) => (Icono::Alerta, t.no_lo_dejo.into()),
        (_, false) => (Icono::Alerta, t.no_se_guardo.into()),
        (_, true) => (Icono::Alerta, t.no_pudo.into()),
    };
    Renglon::nuevo(Quien::Envio(v.n), dibujo, BAJA, que)
}

/// Por qué no salió, dicho en el pie.
fn de_no_sale(quien: Quien, por: NoSale, idioma: Idioma) -> Renglon {
    let t = enviar_textos::de(idioma);
    let (dibujo, que) = match por {
        NoSale::SinConexion => (Icono::Celular, t.sin_conexion),
        NoSale::NoSabe => (Icono::Subir, t.no_sabe),
        NoSale::Ocupado => (Icono::Subir, t.espera),
        NoSale::NoValida => (Icono::Alerta, t.no_se_envio),
    };
    Renglon::nuevo(quien, dibujo, BAJA, que)
}

/// Nada de lo que dio la persona puede salir.
fn de_fuera(fuera: &[Fuera], idioma: Idioma) -> Option<Renglon> {
    let Fuera { nombre, por } = fuera.first()?;
    let dibujo = match por {
        PorQue::Carpeta => Icono::Programa,
        PorQue::AccesoDirecto => Icono::Compartido,
        PorQue::EsEnlace => Icono::Enlace,
        PorQue::EsteTipo | PorQue::PortapapelesOcupado => Icono::Alerta,
        PorQue::ClaveLarga => Icono::Clave,
        PorQue::NadaCopiado => Icono::Copiar,
        _ => Icono::Archivo,
    };
    let que = match por {
        PorQue::NoSeLeyo if fuera.len() == 1 => no_se_leyo(nombre, idioma),
        _ => por_que(*por, idioma).into(),
    };
    Some(Renglon::nuevo(Quien::Fuera, dibujo, BAJA, que))
}

/// Una fila por causa: el nombre, o cuántos son, y por qué no.
fn filas_de_fuera(fuera: &[Fuera], idioma: Idioma) -> Vec<Fila> {
    let mut causas: Vec<PorQue> = Vec::new();
    for f in fuera {
        if !causas.contains(&f.por) {
            causas.push(f.por);
        }
    }
    let fila = |por: PorQue| {
        let suyos: Vec<&Fuera> = fuera.iter().filter(|f| f.por == por).collect();
        let quien = match suyos[..] {
            [uno] => uno.nombre.clone(),
            _ if por == PorQue::Carpeta => match idioma {
                Idioma::Es => format!("{} carpetas", suyos.len()),
                Idioma::En => format!("{} folders", suyos.len()),
            },
            _ => match idioma {
                Idioma::Es => format!("{} archivos", suyos.len()),
                Idioma::En => format!("{} files", suyos.len()),
            },
        };
        let mut fila = Fila::nueva(Icono::Alerta, "", "");
        fila.trozos = vec![(quien, true), (format!(" · {}", por_que(por, idioma)), false)];
        fila
    };
    causas.into_iter().map(fila).collect()
}

/// Si es un programa donde se abriría, o una app: siempre se confirma.
fn es_programa(nombre: &str) -> bool {
    matches!(tipo(nombre, Donde::Android), Tipo::App | Tipo::Programa | Tipo::DeOtroSistema)
}

/// Achicada en su hilo: una captura de toda la pantalla tarda.
fn achicar(png: Arc<Vec<u8>>, ctx: Context) -> Receiver<Option<ColorImage>> {
    let (manda, recibe) = channel();
    let _ = thread::Builder::new().name("captura".into()).spawn(move || {
        let _ = manda.send(en_chico(&png));
        ctx.request_repaint();
    });
    recibe
}

/// La media de cada cuadro de puntos.
fn en_chico(png: &[u8]) -> Option<ColorImage> {
    let grande = eframe::icon_data::from_png_bytes(png).ok()?;
    let (ancho, alto) = (grande.width as usize, grande.height as usize);
    if ancho == 0 || alto == 0 {
        return None;
    }
    let paso = ancho.div_ceil(VISTA_PREVIA[0]).max(alto.div_ceil(VISTA_PREVIA[1])).max(1);
    let mide = [ancho.div_ceil(paso), alto.div_ceil(paso)];
    let mut puntos = Vec::with_capacity(mide[0] * mide[1]);
    for y in (0..alto).step_by(paso) {
        for x in (0..ancho).step_by(paso) {
            let (mut suma, mut cuantos) = ([0u32; 3], 0);
            for fila in y..(y + paso).min(alto) {
                let desde = (fila * ancho + x) * 4;
                let hasta = (fila * ancho + (x + paso).min(ancho)) * 4;
                for punto in grande.rgba[desde..hasta].as_chunks::<4>().0 {
                    for (s, p) in suma.iter_mut().zip(punto) {
                        *s += u32::from(*p);
                    }
                    cuantos += 1;
                }
            }
            let [r, g, b] = suma.map(|s| (s / cuantos) as u8);
            puntos.push(Color32::from_rgb(r, g, b));
        }
    }
    Some(ColorImage::new(mide, puntos))
}

impl Arrastre {
    fn nuevo(rutas: Vec<PathBuf>, ctx: &Context) -> Arrastre {
        let peso = Arc::new(OnceLock::new());
        let (suyas, dicho, ctx) = (rutas.clone(), peso.clone(), ctx.clone());
        // Una ruta de la red puede tardar en contestar.
        let _ = thread::Builder::new().name("arrastre".into()).spawn(move || {
            let mide = |ruta: &PathBuf| std::fs::metadata(ruta).ok().filter(|m| m.is_file()).map(|m| m.len());
            if let Some(total) = suyas.iter().map(mide).sum::<Option<u64>>() {
                let _ = dicho.set(total);
                ctx.request_repaint();
            }
        });
        Arrastre { rutas, peso }
    }

    /// «Vacaciones.mp4 · 86 MB».
    fn dice(&self, idioma: Idioma) -> String {
        let que = match (&self.rutas[..], idioma) {
            ([una], _) => una.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            (varias, Idioma::Es) => format!("{} archivos", varias.len()),
            (varias, Idioma::En) => format!("{} files", varias.len()),
        };
        self.peso.get().map_or(que.clone(), |p| format!("{que} · {}", peso(*p, idioma)))
    }
}

impl Ventana {
    /// Abre la caja «Enviar a Pixel 8», o dice por qué no se puede.
    pub(super) fn abrir_enviar(&mut self) {
        if self.puede_enviar() {
            self.enviar.abierta = true;
        }
        self.a_la_escena();
    }

    /// El pie está en la columna de las pestañas: ahí se ve cómo va.
    fn a_la_escena(&mut self) {
        self.pila = Pila::default();
        self.eligiendo = None;
    }

    fn puede_enviar(&mut self) -> bool {
        let no = self.fuente.vista().envio.no_se_puede;
        (self.enviar.aviso, self.enviar.desde) = (no, None);
        no.is_none()
    }

    fn pide(&self, que: Pide) {
        self.fuente.ordenar(Orden::Envio(que));
    }

    /// Lo que tapa la ventana: con eso delante no se arrastra ni se pega, y
    /// Escape es suyo.
    pub(super) fn con_algo_encima(&self, v: &Vista) -> bool {
        self.enviar.cerrando || self.enviar.abierta || self.pregunta.abierta(v) || confirma(v).is_some()
    }

    /// Si ahora se puede soltar o pegar algo.
    fn admite(&self, v: &Vista) -> bool {
        // La caja «Enviar a…» lo pide ella misma.
        let otra = self.enviar.cerrando || self.pregunta.abierta(v) || confirma(v).is_some();
        let ocupada = self.emparejando || self.eligiendo_salida || self.eligiendo.is_some() || self.saliendo.is_some();
        !otra && !ocupada
    }

    fn mandar(&mut self, que: Pide) {
        self.enviar.abierta = false;
        if self.puede_enviar() {
            self.pide(que);
        }
        self.a_la_escena();
    }

    /// Lo que se suelta en la ventana o se pega con Ctrl + V.
    pub(super) fn lo_que_entra(&mut self, ctx: &Context, v: &Vista) {
        let pegar = std::mem::take(&mut self.enviar.pegar);
        let (encima, soltadas) = ctx.input(|i| {
            let encima: Vec<PathBuf> = i.raw.hovered_files.iter().filter_map(|f| f.path.clone()).collect();
            (encima, i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>())
        });
        if !self.admite(v) {
            self.enviar.arrastre = None;
            return;
        }
        if !soltadas.is_empty() {
            self.mandar(Pide::Archivos(soltadas));
        } else if pegar {
            self.mandar(Pide::LoCopiado);
        }
        if encima.is_empty() || v.envio.no_se_puede.is_some() {
            self.enviar.arrastre = None;
        } else if self.enviar.arrastre.as_ref().is_none_or(|a| a.rutas != encima) {
            self.enviar.arrastre = Some(Arrastre::nuevo(encima, ctx));
        }
    }

    // ---- Las teclas de copiar ----

    /// Lo que haría `egui` con esas teclas, pero con Ctrl + V fuera de un campo de
    /// texto para enviar. `leer` es el portapapeles.
    pub(super) fn teclas_de_copiar(&mut self, ctx: &Context, eventos: &mut Vec<Event>, leer: fn() -> Copiado) {
        eventos.retain_mut(|evento| {
            let Event::Key { key, pressed: true, modifiers: m, repeat, .. } = *evento else { return true };
            if key == Key::Cut || m.command_only() && key == Key::X || m.shift && key == Key::Delete {
                *evento = Event::Cut;
            } else if key == Key::Copy || m.command_only() && key == Key::C || m.ctrl && key == Key::Insert {
                *evento = Event::Copy;
            } else if key == Key::Paste || m.command_only() && key == Key::V || m.shift && key == Key::Insert {
                if !ctx.text_edit_focused() {
                    self.enviar.pegar |= !repeat;
                    return false;
                }
                let Copiado::Texto { texto, .. } = leer() else { return false };
                *evento = Event::Paste(texto.replace("\r\n", "\n"));
            }
            true
        });
    }

    // ---- El cierre ----

    /// Si hay que preguntar antes de cerrar porque se cortaría un envío.
    pub(super) fn pregunta_al_cerrar(&mut self) -> bool {
        if !self.fuente.vista().envio.a_medias() {
            return false;
        }
        (self.enviar.cerrando, self.enviar.abierta) = (true, false);
        true
    }

    /// La persona dijo «Cerrar igual».
    pub(super) fn cierra_igual(&mut self) -> bool {
        std::mem::take(&mut self.enviar.cerrar_igual)
    }

    // ---- El pie ----

    fn renglon(&self, v: &Vista) -> Option<Renglon> {
        let idioma = self.ajustes.idioma;
        if let Some(por) = self.enviar.aviso {
            return Some(de_no_sale(Quien::Aviso, por, idioma));
        }
        if let Some(por) = v.envio.no_salio {
            let mut suyo = de_no_sale(Quien::NoSalio, por, idioma);
            if let Some(lista) = &v.envio.lista {
                // Quitarlo se llevaría la lista que se está enseñando.
                suyo.dura = None;
                if por == NoSale::SinConexion && lista.para.is_some_and(|p| v.huella.is_some_and(|h| h != p)) {
                    suyo.que = enviar_textos::de(idioma).otro_celular.into();
                }
            }
            return Some(suyo);
        }
        if let Some(Lista { oferta: None, fuera, .. }) = &v.envio.lista {
            return de_fuera(fuera, idioma);
        }
        let e = v.envio.envio.as_ref()?;
        de_envio(e, v.nombre_de(&e.envio.par), idioma)
    }

    /// Lo último de la columna derecha: los dos botones o, en su lugar, cómo va lo
    /// que se envía.
    pub(super) fn pie(&mut self, ui: &mut Ui, zona: Rect, v: &Vista) {
        let t = enviar_textos::de(self.ajustes.idioma);
        let Some(renglon) = self.renglon(v) else {
            self.enviar.desde = None;
            // Ya no hay nada que decir de ese: se olvida.
            if let Some(e) = v.envio.envio.as_ref().filter(|e| matches!(e.envio.fase, Fase::Fin(_))) {
                self.pide(Pide::Visto(e.envio.n));
            }
            let (uno, otro) = zona.split_left_right_at_x(zona.min.x + 152.0);
            if piezas::boton_chico(ui, "enviar", uno, t.enviar, false, Some(Icono::Subir), 6) {
                self.abrir_enviar();
            }
            let otro = otro.with_min_x(otro.min.x + 8.0);
            if piezas::boton_chico(ui, "otro", otro, t.otro, false, None, 6) {
                self.tarjeta = Tarjeta::Datos;
                self.fuente.ordenar(Orden::Invitar);
            }
            return;
        };
        if self.se_fue(ui, &renglon) {
            return;
        }
        let (quien, avanza) = (renglon.quien, renglon.parte.is_some());
        if let Some(que) = pintar(ui, zona, renglon) {
            let mostrar = matches!(que, Pide::VerDescargas);
            self.pide(que);
            if let (true, Quien::Envio(n)) = (mostrar, quien) {
                self.pide(Pide::Visto(n));
            }
        }
        if avanza && ui.input(|i| i.viewport().minimized != Some(true)) {
            ui.ctx().request_repaint_after(AVANCE);
        }
    }

    /// Si ya se leyó bastante, y entonces se quita. El tiempo solo corre con la
    /// ventana delante: quien no estaba lo ve al volver.
    fn se_fue(&mut self, ui: &Ui, r: &Renglon) -> bool {
        let Some(dura) = r.dura.filter(|_| ui.input(|i| i.focused)) else {
            self.enviar.desde = None;
            return false;
        };
        let ahora = ui.input(|i| i.time);
        let desde = match self.enviar.desde {
            Some((quien, desde)) if quien == r.quien => desde,
            _ => ahora,
        };
        self.enviar.desde = Some((r.quien, desde));
        let falta = dura - (ahora - desde);
        if falta > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(falta));
            return false;
        }
        self.enviar.desde = None;
        match r.quien {
            Quien::Aviso => self.enviar.aviso = None,
            Quien::NoSalio | Quien::Fuera => self.pide(Pide::Descartar),
            Quien::Envio(n) => self.pide(Pide::Visto(n)),
        }
        ui.ctx().request_repaint();
        true
    }

    // ---- Lo que va encima ----

    /// Lo que tapa `sitio`, y lo que se arrastra sobre `cuerpo`, la ventana
    /// entera.
    pub(super) fn encima(&mut self, ui: &mut Ui, sitio: Rect, cuerpo: Rect, v: &Vista) {
        let idioma = self.ajustes.idioma;
        // Acabó mientras se preguntaba: ya no se corta nada.
        self.enviar.cerrando &= v.envio.a_medias();
        if self.enviar.cerrando {
            if let Some(igual) = self.pregunta.cerrando(ui, sitio, idioma) {
                (self.enviar.cerrando, self.enviar.cerrar_igual) = (false, igual);
                ui.ctx().request_repaint();
            }
            return;
        }
        if let Some(orden) = self.pregunta.dibujar(ui, sitio, v, idioma) {
            self.fuente.ordenar(orden);
        }
        if self.pregunta.abierta(v) {
            self.enviar.abierta = false;
        } else if let Some((oferta, lista)) = confirma(v) {
            self.enviar.abierta = false;
            self.confirmar(ui, sitio, v, oferta, lista);
            return;
        } else if self.enviar.abierta {
            self.elegir_que(ui, sitio, v);
        }
        self.enviar.cual = None;
        self.enviar.previa = Previa::Nada;
        if let Some(arrastre) = &self.enviar.arrastre {
            let t = enviar_textos::de(idioma);
            soltar(ui, cuerpo, &format!("{} {}", t.suelta, suyo(v)), &arrastre.dice(idioma));
        }
    }

    /// «Enviar a Pixel 8»: qué.
    fn elegir_que(&mut self, ui: &Ui, sitio: Rect, v: &Vista) {
        let t = enviar_textos::de(self.ajustes.idioma);
        // En Linux no hay con qué elegir ni de dónde copiar: se arrastra.
        let cuales = [(Icono::Archivo, t.archivos), (Icono::Copiar, t.copiado)];
        let mut partes = Vec::new();
        if cfg!(windows) {
            partes.push(Parte::Escoge(&cuales));
        }
        partes.push(Parte::Nota(t.tambien));
        let titulo = format!("{} {}", t.a, suyo(v));
        let foco = Some(if cfg!(windows) { "escoge0" } else { "cerrar" });
        let caja = Caja { id: "enviar", titulo: &titulo, cerrar: true, partes, foco, ..Caja::default() };
        let toque = caja.dibujar(ui, sitio);
        match toque {
            Some(Toque::Escoge(0)) => self.mandar(Pide::Elegir(suya())),
            Some(Toque::Escoge(_)) => self.mandar(Pide::LoCopiado),
            Some(_) => self.enviar.abierta = false,
            None if ui.input(|i| i.key_pressed(Key::Escape)) => self.enviar.abierta = false,
            None => return,
        }
        ui.ctx().request_repaint();
    }

    fn confirmar(&mut self, ui: &Ui, sitio: Rect, v: &Vista, oferta: &Arc<Oferta>, lista: &Lista) {
        let idioma = self.ajustes.idioma;
        let t = enviar_textos::de(idioma);
        let otra = self.enviar.cual.as_ref().is_none_or(|c| !Arc::ptr_eq(c, oferta));
        // También al volver a verse, tras una pregunta: el toque era para ella.
        if self.enviar.guarda.llega(ui, 0) || otra {
            self.enviar.guarda.esperar(ui, ESPERA);
        }
        let quieta = self.enviar.guarda.quieta(ui);
        if otra {
            let previa = lista.captura.as_ref().map(|c| Previa::Viene(achicar(c.0.clone(), ui.ctx().clone())));
            self.enviar.previa = previa.unwrap_or_default();
            (self.enviar.cual, self.enviar.entera, self.enviar.destapada) = (Some(oferta.clone()), false, false);
        }
        if let Previa::Viene(de) = &self.enviar.previa {
            match de.try_recv() {
                Ok(Some(imagen)) => {
                    let puesta = ui.ctx().load_texture("captura", imagen, TextureOptions::LINEAR);
                    self.enviar.previa = Previa::Lista(puesta);
                }
                Ok(None) | Err(TryRecvError::Disconnected) => self.enviar.previa = Previa::Nada,
                Err(TryRecvError::Empty) => {}
            }
        }

        let (mut titulo, mut si, mut nota, mut ver) = (t.lo_copiado.to_string(), t.manda, None, None);
        let mut partes = Vec::new();
        match &**oferta {
            Oferta::Enlace(que) => {
                if lista.de_url {
                    (titulo, si, nota) = (t.es_enlace.into(), t.enviarla, Some(t.la_pagina.to_string()));
                }
                partes.push(Parte::Lista(vec![match leer_texto(que) {
                    Dicho::Enlace(d) | Dicho::Raro(d) => fila_de_enlace(Icono::Enlace, &d),
                    Dicho::Texto(que) => Fila::nueva(Icono::Escrito, que, ""),
                }]));
            }
            Oferta::Texto { texto, privado: true } => {
                (titulo, si, nota) = (t.clave.into(), t.igual, Some(t.clave_nota.to_string()));
                let que = if self.enviar.destapada { texto } else { TAPADA };
                let mut fila = Fila::nueva(Icono::Clave, que, "");
                fila.ver = (!self.enviar.destapada).then_some(t.ver);
                partes.push(Parte::Lista(vec![fila]));
            }
            Oferta::Texto { texto, .. } => {
                partes.push(Parte::Lista(vec![Fila::nueva(Icono::Escrito, texto.as_str(), "")]));
            }
            Oferta::Archivos(archivos) => {
                let total = peso(archivos.iter().map(|a| a.tamano).sum(), idioma);
                if lista.captura.is_some() {
                    match &self.enviar.previa {
                        Previa::Viene(_) => partes.push(Parte::Imagen(None)),
                        Previa::Lista(imagen) => partes.push(Parte::Imagen(Some(imagen))),
                        Previa::Nada => {}
                    }
                    nota = Some(format!("{} · {total}", t.captura));
                } else {
                    let quien = lista.para.as_ref().map_or_else(|| suyo(v), |p| v.nombre_de(p));
                    titulo = format!("{} {} {} {quien}", t.manda, cosas(oferta, Donde::Android, idioma), t.hacia);
                    let muchos = archivos.len() > A_LA_VISTA;
                    let filas = if muchos && !self.enviar.entera {
                        resumen(archivos.iter(), idioma)
                    } else {
                        // Una app del celular no lo es aquí, pero allí sí.
                        let fila = |a: &Archivo| match Fila::de(a, idioma) {
                            fila if es_programa(&a.nombre) => Fila { icono: Icono::Ejecutable, ..fila },
                            fila => fila,
                        };
                        archivos.iter().map(fila).collect()
                    };
                    partes.push(Parte::Lista(filas));
                    ver = muchos.then_some(if self.enviar.entera { t.ver_resumen } else { t.ver_lista });
                    nota = match &archivos[..] {
                        [uno] if es_programa(&uno.nombre) && tipo(&uno.nombre, Donde::Android).fuerte() => {
                            Some(t.es_programa.into())
                        }
                        [_] => None,
                        _ => Some(format!("{total} {}", t.en_total)),
                    };
                }
            }
        }
        partes.extend(ver.map(Parte::Ver));
        partes.extend(nota.as_deref().map(Parte::Nota));
        // Detrás del total, que no los cuenta.
        if !lista.fuera.is_empty() {
            partes.push(Parte::Lista(filas_de_fuera(&lista.fuera, idioma)));
        }
        let id = format!("confirmar-{:p}", Arc::as_ptr(oferta));
        // Un Intro de más no manda una clave.
        let foco = Some(if matches!(**oferta, Oferta::Texto { privado: true, .. }) { "gris" } else { "claro" });
        let (gris, claro) = (Some(t.cancelar), Some(si));
        let caja = Caja { id: &id, titulo: &titulo, partes, gris, claro, quieta, foco, ..Caja::default() };
        match caja.dibujar(ui, sitio) {
            Some(Toque::Claro) => self.pide(Pide::Ofrecer),
            Some(Toque::Gris) => self.pide(Pide::Descartar),
            Some(Toque::Ver) => self.enviar.entera = !self.enviar.entera,
            Some(Toque::Destapar) => self.enviar.destapada = true,
            Some(_) => return,
            None if !quieta && escape(ui) => self.pide(Pide::Descartar),
            None => return,
        }
        ui.ctx().request_repaint();
    }
}

/// Lo que se está confirmando, si hay algo que mandar.
fn confirma(v: &Vista) -> Option<(&Arc<Oferta>, &Lista)> {
    let lista = v.envio.lista.as_ref()?;
    Some((lista.oferta.as_ref()?, lista))
}

/// El nombre del celular al que se le envía.
fn suyo(v: &Vista) -> &str {
    v.huella.as_ref().map_or("Android", |h| v.nombre_de(h))
}

/// Esta ventana, para que el selector salga delante de ella.
fn suya() -> Option<isize> {
    #[cfg(windows)]
    return crate::bandeja::con_titulo(super::TITULO);
    #[cfg(not(windows))]
    None
}

/// Lo que se copió de un campo de texto, también para los demás programas: el
/// portapapeles de `egui` es solo suyo.
pub(super) fn copiar_a_todos(ctx: &Context, copiar: fn(&str) -> bool) {
    let copiado = ctx.output(|o| {
        o.commands.iter().rev().find_map(|c| match c {
            OutputCommand::CopyText(que) => Some(que.clone()),
            _ => None,
        })
    });
    if let Some(que) = copiado.filter(|q| !q.is_empty()) {
        copiar(&que);
    }
}

/// Pinta el renglón en `zona`. Devuelve lo que se pide al tocarlo.
fn pintar(ui: &Ui, zona: Rect, r: Renglon) -> Option<Pide> {
    let mut pide = None;
    piezas::tarjeta(ui, zona);
    if let Some(parte) = r.parte.filter(|p| *p > 0.0) {
        let lleno = zona.with_max_x(zona.min.x + zona.width() * parte);
        let pintor = ui.painter().with_clip_rect(lleno.intersect(ui.clip_rect()));
        pintor.rect_filled(zona, CornerRadius::same(8), con_alfa(VOZ, 0.25));
        pintor.vline(lleno.max.x - 1.0, zona.y_range(), Stroke::new(2.0, VOZ));
    }
    let y = zona.center().y;
    let (mut izq, mut der) = (zona.min.x + 12.0, zona.max.x - 12.0);
    if let Some((dibujo, color)) = r.dibujo {
        piezas::icono(ui, dibujo, pos2(izq + 8.0, y), 16.0, color);
        izq += 24.0;
    }
    if let Some(que) = r.cancelar {
        let boton = Rect::from_center_size(pos2(der - 6.5, y), vec2(26.0, 26.0));
        let (tocado, encima) = piezas::zona(ui, "pie-cancelar", boton);
        piezas::icono(ui, Icono::Cerrar, boton.center(), 13.0, if encima { TEXTO } else { CLARO });
        piezas::aro(ui, "pie-cancelar", boton, 6);
        if tocado {
            pide = Some(que);
        }
        der -= 21.0;
    }
    if let Some((que, hace)) = r.enlace {
        let ancho = piezas::ancho_de(ui, que, letra(13.0));
        if piezas::enlace(ui, "pie-enlace", pos2(der, y), Align2::RIGHT_CENTER, que) {
            pide = Some(hace);
        }
        let rect = Rect::from_center_size(pos2(der - ancho / 2.0, y), vec2(ancho + 8.0, 24.0));
        piezas::aro(ui, "pie-enlace", rect, 4);
        der -= ancho + 8.0;
    }
    if let Some(parte) = r.parte {
        let que = format!("{} %", (parte * 100.0).floor());
        let escrito = piezas::texto(ui, pos2(der, y), Align2::RIGHT_CENTER, &que, cifra(13.0), CLARO);
        der = escrito.min.x - 8.0;
    }
    let ancho = der - izq;
    let entero = piezas::galera(ui, &r.que, letra(13.0), TEXTO);
    if entero.size().x <= ancho {
        ui.painter().galley(pos2(izq, y - entero.size().y / 2.0), entero, TEXTO);
        return pide;
    }
    // En dos renglones; un nombre que ni así cabe se corta.
    let mut trabajo = piezas::trabajo(&r.que, letra(12.5), TEXTO, ancho);
    trabajo.wrap.max_rows = 2;
    for trozo in &mut trabajo.sections {
        trozo.format.line_height = Some(15.0);
    }
    let escrito = ui.painter().layout_job(trabajo);
    ui.painter().galley(pos2(izq, y - escrito.size().y / 2.0), escrito, TEXTO);
    pide
}

/// «Suelta para enviar a Pixel 8», sobre toda la ventana.
fn soltar(ui: &Ui, cuerpo: Rect, titulo: &str, que: &str) {
    let area = Area::new(Id::unique("soltar")).order(Order::Foreground).fixed_pos(cuerpo.min).constrain(false);
    area.interactable(false).fade_in(false).show(ui.ctx(), |ui| pintar_soltar(ui, cuerpo, titulo, que));
}

fn pintar_soltar(ui: &Ui, cuerpo: Rect, titulo: &str, que: &str) {
    let pintor = ui.painter().with_clip_rect(cuerpo);
    pintor.rect_filled(cuerpo, CornerRadius::same(8), Color32::from_rgba_unmultiplied(0x16, 0x0a, 0x05, 0xe0));
    let caja = Rect::from_center_size(cuerpo.center(), vec2(640.0, 328.0));
    pintor.extend(Shape::dashed_line(&redondeada(caja.shrink(1.0), 15.0), Stroke::new(2.0, ENLACE), 6.0, 5.0));
    let c = caja.center();
    // El dibujo, el título y lo que es, con 12 entre ellos.
    piezas::icono(ui, Icono::Subir, c - vec2(0.0, 35.0), 32.0, ENLACE);
    let corto = |que: &str, fuente: eframe::egui::FontId| piezas::acortado(ui, que, &fuente, caja.width() - 48.0);
    let titulo = corto(titulo, negrita(18.0));
    piezas::texto_con(&pintor, c + vec2(0.0, 6.0), Align2::CENTER_CENTER, &titulo, negrita(18.0), TEXTO);
    let color = Color32::from_rgb(0xc9, 0xb5, 0xab);
    let que = corto(que, letra(13.0));
    piezas::texto_con(&pintor, c + vec2(0.0, 41.0), Align2::CENTER_CENTER, &que, letra(13.0), color);
}

/// El borde de un rectángulo con esquinas redondas, punto a punto y cerrado.
fn redondeada(caja: Rect, radio: f32) -> Vec<Pos2> {
    let dentro = caja.shrink(radio);
    let esquinas = [(dentro.right_top(), -90.0), (dentro.right_bottom(), 0.0), (dentro.left_bottom(), 90.0)];
    let mut puntos = Vec::new();
    for (centro, desde) in esquinas.into_iter().chain([(dentro.left_top(), 180.0f32)]) {
        for paso in 0..=8u8 {
            let (sen, cos) = (desde + 11.25 * f32::from(paso)).to_radians().sin_cos();
            puntos.push(centro + radio * vec2(cos, sen));
        }
    }
    puntos.push(puntos[0]);
    puntos
}
