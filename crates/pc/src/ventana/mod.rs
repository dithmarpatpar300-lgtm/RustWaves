//! La ventana de la PC, según las maquetas 6 y 11. Solo lee la `Vista` del motor
//! y le manda órdenes; se redibuja cuando algo cambia o mientras la voz se mueve.

mod acerca;
mod actualizar;
mod actualizar_textos;
mod ajustes;
mod aparatos;
mod bajada;
mod banda;
mod bateria;
mod cadena;
mod caja;
mod caras;
mod cable;
mod cable_textos;
mod celulares;
mod conecta;
mod conecta_textos;
mod configurar;
mod controles;
mod deshacer;
mod enviar;
mod enviar_textos;
mod guia;
mod guia_textos;
mod hoja_atajo;
mod hoja_letras;
mod hoja_opciones;
mod hoja_ruido;
mod hoja_ventana;
mod hoja_voz;
mod hojas;
mod hojas_textos;
mod informe;
mod isla;
mod lado;
pub(crate) mod letras;
mod letras_textos;
mod llamada;
mod llegada;
mod menu;
mod musica;
mod numero;
mod ondas;
mod parlante;
mod pasos;
mod pasos_textos;
pub(crate) mod piezas;
mod pregunta;
mod pregunta_textos;
#[cfg(test)]
mod rapidez;
mod senal;
mod sitios;
pub(crate) mod textos;
#[cfg(test)]
mod toques;
mod transicion;
mod tus_fuentes;
mod voz;

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand, ViewportId, pos2, vec2,
};
use enlace::estado::{Mic, Modo};
use enlace::identidad::Huella;
use novedad::Version;

use self::ajustes::Ajustes;
use self::celulares::{DESPEDIDA, Tarjeta};
use self::deshacer::Deshacer;
use self::enviar::Enviar;
use self::pasos::Mirando;
use self::letras::{Letras, Muestra, Parte as ParteDeLetras};
use self::llamada::Llamada;
use self::piezas::{Icono, SUAVE, TEXTO, VOZ, marca, texto, velo};
use self::pregunta::Pregunta;
use self::senal::{Desde, Medida, Voz, analizar};
use self::sitios::{Pagina, Parte, Pila};
use self::textos::Textos;
use self::transicion::Transito;
use crate::actualizar::{ABIERTO, Actualizador, Busqueda, Cambio};
use crate::atajo::{Cual, Teclas};
use crate::conecta::Ocupante;
use crate::motor::{Conexion, Motor, Opciones, Orden, Oyente, Vista};
use crate::{EN_PANTALLA, Mezcla, captura, cerrojo, plataforma};

pub(crate) use self::enviar::{como_vencio, lo_que_paso};
pub use self::controles::{Controles, Puestos};
pub use self::isla::{MicDicho, ParaIsla, Pide};
pub use self::menu::{Estado, Evento, Lugar, Reloj};
pub use self::sitios::Hoja;
pub use self::textos::Idioma;
pub use crate::plataforma::avisar_fallo;

const TITULO: &str = "RustWaves";
/// Con lo que Windows la abre al iniciar sesión: solo junto al reloj.
pub(crate) const ESCONDIDO: &str = "--escondido";
const TAMANO: [f32; 2] = [768.0, 496.0];
/// Unos 30 cuadros por segundo mientras algo se mueve.
const CUADRO: Duration = Duration::from_millis(33);
/// Lo menos que dura un cuadro: unos 200 por segundo como mucho.
const PASO: Duration = Duration::from_millis(5);
/// Los cuadros seguidos que salen sin esperar: con ellos se abre la ventana y se contesta a un toque.
const SIN_FRENO: u8 = 3;
/// Lo que tarda la onda en limpiarse al cortarse la voz.
const LIMPIEZA: f32 = 1.4;

/// De dónde salen los datos: el motor, o uno de mentira para revisar el dibujo.
pub trait Fuente {
    fn vista(&self) -> Vista;
    fn mezcla(&self) -> &Arc<Mezcla>;
    fn ordenar(&self, orden: Orden);
}

impl Fuente for Motor {
    fn vista(&self) -> Vista {
        Motor::vista(self)
    }

    fn mezcla(&self) -> &Arc<Mezcla> {
        &self.mezcla
    }

    fn ordenar(&self, orden: Orden) {
        Motor::ordenar(self, orden);
    }
}

/// Lo que está pasando, en una palabra: de aquí sale todo lo que se ve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Momento {
    Saliendo,
    SinRed,
    SinEscucha,
    Esperando,
    Fuera,
    Perdida,
    Mudada,
    Llamada,
    SinSalida,
    SinCable,
    Apagado,
    Prueba,
    Mudo,
    Hablando,
}

impl Momento {
    fn de(v: &Vista, modo: Modo, saliendo: bool) -> Momento {
        match (saliendo, v.conexion, v.mic) {
            (true, ..) => Momento::Saliendo,
            // Mientras la voz siga llegando no se tapa: hay que poder silenciar.
            _ if v.sin_red && v.conexion != Conexion::Conectado => Momento::SinRed,
            _ if v.sin_escucha => Momento::SinEscucha,
            (_, Conexion::Esperando, _) => Momento::Esperando,
            (_, Conexion::Fuera, _) => Momento::Fuera,
            (_, Conexion::Perdida, _) => Momento::Perdida,
            (_, Conexion::Mudada, _) => Momento::Mudada,
            (_, _, Mic::Llamada) => Momento::Llamada,
            _ if v.sin_salida => Momento::SinSalida,
            _ if !v.cable => Momento::SinCable,
            (_, _, Mic::Apagado) => Momento::Apagado,
            _ => match modo {
                Modo::Vivo => Momento::Hablando,
                Modo::Silenciado => Momento::Mudo,
                Modo::Prueba => Momento::Prueba,
            },
        }
    }

    /// Hay onda solo cuando la voz está sonando en algún sitio.
    fn vivo(self) -> bool {
        matches!(self, Momento::Hablando | Momento::Prueba)
    }

    /// Desde qué lado se limpia la onda: el de quien la cortó.
    fn desde(self) -> Desde {
        match self {
            Momento::Mudo | Momento::Saliendo | Momento::SinSalida => Desde::Pc,
            Momento::Perdida | Momento::Mudada | Momento::SinRed | Momento::SinEscucha => Desde::Ambos,
            _ => Desde::Celular,
        }
    }

    /// Si la PC puede elegir qué hacer con la voz.
    fn manda(self) -> bool {
        matches!(self, Momento::Apagado | Momento::Prueba | Momento::Mudo | Momento::Hablando)
    }

    fn titulo(self, t: &Textos) -> &'static str {
        match self {
            Momento::Saliendo => t.t_saliendo,
            Momento::SinRed => t.t_sin_red,
            Momento::SinEscucha => t.t_sin_escucha,
            Momento::SinSalida => t.t_sin_salida,
            Momento::Esperando => t.t_esperando,
            Momento::Fuera => t.t_fuera,
            Momento::Perdida => t.t_perdida,
            Momento::Mudada => t.t_mudada,
            Momento::Llamada => t.t_llamada,
            Momento::SinCable => t.t_cable,
            Momento::Apagado => t.t_apagado,
            Momento::Prueba => t.t_prueba,
            Momento::Mudo => t.t_mudo,
            Momento::Hablando => t.t_hablando,
        }
    }

    fn pista(self, t: &Textos) -> &'static str {
        match self {
            Momento::Prueba => t.pista_prueba,
            Momento::Mudo => t.pista_mudo,
            Momento::SinCable => t.pista_cable,
            Momento::Apagado => t.pista_apagado,
            Momento::Fuera => t.pista_fuera,
            Momento::Perdida => t.pista_perdida,
            Momento::Mudada => t.pista_mudada,
            Momento::SinRed => t.pista_sin_red,
            Momento::SinEscucha => t.pista_sin_escucha,
            Momento::SinSalida => t.pista_sin_salida,
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pestana {
    #[default]
    Voz,
    Parlante,
    Senal,
}

/// Lo que ocupa la ventana bajo la barra, sin nada abierto encima.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sitio {
    /// «Voz» o «Señal», según la pestaña.
    Voz,
    Celulares,
}

pub struct Ventana {
    fuente: Box<dyn Fuente>,
    carpeta: PathBuf,
    ajustes: Ajustes,
    mica: bool,
    pestana: Pestana,
    /// Milisegundos que enseña el muestrario.
    zoom: u32,
    voz: Voz,
    /// La onda del sonido, en el sentido que se mira.
    sonido: senal::Sonido,
    /// La onda de cada app del parlante, suavizada.
    ondas_apps: BTreeMap<u16, [f32; 3]>,
    /// El icono de cada app; `None` si no tiene y va su letra.
    iconos: BTreeMap<u16, Option<egui::TextureHandle>>,
    /// Aquí se sabe capturar el sonido; si no, solo hay «Celular → PC».
    captura: bool,
    /// En «Parlante» se mira lo que llega del celular, y no lo que se le manda.
    del_celular: bool,
    /// El celular que ya mandaba su música, y si ya se le mandaba la de la PC.
    encendidos: (Option<Huella>, bool),
    /// Cuándo volvió ese celular tras perderse, mientras aún no sigue enviando.
    reconectado: Option<Instant>,
    /// El volumen pedido que el motor aún no ha puesto, y cuándo se pidió.
    volumen_pedido: Option<(u8, Instant)>,
    /// La lista de salidas está abierta.
    eligiendo_salida: bool,
    /// Se acaba de abrir: falta llevarla a la que está puesta.
    lista_nueva: bool,
    onda: Box<[f32; EN_PANTALLA]>,
    frecuencia: u32,
    avanzado: Instant,
    /// Lo que se abrió encima: la ayuda y los ajustes.
    pila: Pila,
    /// Cómo se pasa de una página a otra.
    transito: Transito,
    /// Lo que se mira en «Cómo configurarlo».
    guia: Mirando,
    /// Recién emparejado: la ayuda se abrió sola.
    estrenando: bool,
    /// Se está emparejando un celular.
    emparejando: bool,
    /// Lo que cambió el último modo de voz elegido.
    deshacer: Option<Deshacer>,
    /// Desde cuándo se oye uno mismo.
    prueba_desde: Option<Instant>,
    /// La guía ya se abrió sola porque faltaba el cable.
    avisado_cable: bool,
    /// El cable ya se vio desde que se abrió.
    visto_cable: bool,
    avisado_bateria: bateria::Avisado,
    /// Al emparejar, se está mirando qué revisar.
    no_conecta: bool,
    sitio: Sitio,
    /// El celular tocado en la lista.
    elegido: Option<Huella>,
    tarjeta: Tarjeta,
    /// El que se está olvidando, mientras se limpia su onda.
    olvidando: Option<(Huella, Instant)>,
    inicio: bool,
    copiado: Option<Instant>,
    saliendo: Option<Instant>,
    /// La búsqueda de versiones nuevas; sin claves no hay.
    busqueda: Option<Box<dyn Busqueda>>,
    /// Dónde decir, tras el primer cuadro, qué versión abrió.
    avisar_abierto: Option<PathBuf>,
    /// Se pidió actualizar con sonido en marcha y falta que lo confirmen.
    preguntando_actualizar: bool,
    /// Cómo va llegando lo que se baja, para su barra.
    ritmo: bajada::Ritmo,
    /// El icono junto al reloj, donde lo hay.
    reloj: Option<Box<dyn Reloj>>,
    /// Solo se ve su icono: no hay nada que dibujar.
    escondida: bool,
    /// Se esconde en este cuadro: es el último que se ve, y va entero.
    ultimo: bool,
    /// El menú del icono, abierto, y cuántos se han abierto.
    menu: Option<menu::Menu>,
    menus: u32,
    /// Las teclas de un atajo que se están eligiendo.
    eligiendo: Option<(Cual, hoja_atajo::Eligiendo)>,
    /// Las que Windows tiene pedidas de cada uno, y si no dio las guardadas.
    atajo_puesto: [Option<Teclas>; 2],
    atajo_ocupado: [bool; 2],
    /// Lo que falta tras pulsar las de enviar, y el último envío del que ya se dijo en
    /// un cartelito cómo acabó.
    llamada: Option<Llamada>,
    dicho: Option<u32>,
    /// Aún no se sabe si soltó las teclas de enviar, Intro, Esc y Espacio: la caja no
    /// atiende nada.
    sin_soltar: bool,
    /// Lo que «¿Por qué no conecta?» le pregunta al sistema.
    revision: crate::conecta::Revision,
    /// Si una dirección es la del internet que comparte un celular por USB.
    es_usb: fn(IpAddr) -> bool,
    cable: cable::Cable,
    numero: numero::Numero,
    /// Al esconderla se anuló el código o la pregunta; y si era el código de «Conectar
    /// por cable».
    anulado: Option<bool>,
    /// La ficha y la tira de la música del celular, y si en este cuadro se ve el
    /// sitio de una de ellas.
    asomos: (musica::Asomo, musica::Asomo),
    mira_musica: bool,
    /// Cómo bailan las ondas de la ficha, y si en este cuadro las tiene que medir
    /// el celular.
    baile: musica::Baile,
    baila_musica: bool,
    /// El volumen que se le pidió en la ficha y aún no se ve puesto, y el último
    /// mandado con el toque de ahora.
    pedido_en_ficha: Option<(u8, Instant)>,
    mandado_en_ficha: Option<u8>,
    /// Los controles de música del sistema, donde los hay.
    controles: Option<controles::Asidos>,
    /// Las letras que ya tiene egui, y cuál se ajusta en «Por partes».
    letras_puestas: (Letras, Muestra),
    parte: ParteDeLetras,
    /// «Tus fuentes», mientras se mira.
    tus_fuentes: Option<tus_fuentes::TusFuentes>,
    /// El tamaño que ya tiene la ventana, de `TAMANOS`, y a dónde va al cambiarlo.
    agrandada: usize,
    lugar_nuevo: Option<egui::Pos2>,
    /// Lo que se le envía al celular, y lo que llega de él.
    enviar: Enviar,
    pregunta: Pregunta,
    /// Lo menos que dura un cuadro, y cuándo empezó el último.
    paso: Duration,
    empezado: Option<Instant>,
    /// Cuántos cuadros van sin que pase un `paso` entre uno y otro.
    seguidos: u8,
}

impl Ventana {
    pub fn nueva(cc: &eframe::CreationContext, fuente: Box<dyn Fuente>, carpeta: PathBuf, pestana: Pestana) -> Ventana {
        let ajustes = Ajustes::cargar(&carpeta);
        letras::poner(&cc.egui_ctx, ajustes.letras, Muestra::Nada);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
        // El tamaño se elige en «Letras»; con las teclas, lo dibujado no cabría.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        cc.egui_ctx.set_zoom_factor(f32::from(letras::TAMANOS[ajustes.letras.tamano]) / 100.0);
        Ventana::con(fuente, carpeta, pestana, ajustes, plataforma::mica(), plataforma::inicia_con_la_sesion())
    }

    fn con(
        fuente: Box<dyn Fuente>,
        carpeta: PathBuf,
        pestana: Pestana,
        ajustes: Ajustes,
        mica: bool,
        inicio: bool,
    ) -> Ventana {
        Ventana {
            letras_puestas: (ajustes.letras, Muestra::Nada),
            parte: ParteDeLetras::Titulos,
            tus_fuentes: None,
            agrandada: 0,
            lugar_nuevo: None,
            fuente,
            ajustes,
            carpeta,
            mica,
            pestana,
            zoom: 10,
            voz: Voz::default(),
            sonido: senal::Sonido::default(),
            ondas_apps: BTreeMap::new(),
            iconos: BTreeMap::new(),
            captura: captura::CAPTURAR.is_some(),
            del_celular: false,
            encendidos: (None, false),
            reconectado: None,
            volumen_pedido: None,
            eligiendo_salida: false,
            lista_nueva: false,
            onda: Box::new([0.0; EN_PANTALLA]),
            frecuencia: audio::FRECUENCIA,
            avanzado: Instant::now(),
            pila: Pila::default(),
            transito: Transito::default(),
            guia: Mirando::default(),
            estrenando: false,
            emparejando: false,
            deshacer: None,
            prueba_desde: None,
            avisado_cable: false,
            visto_cable: false,
            avisado_bateria: bateria::Avisado::default(),
            no_conecta: false,
            sitio: Sitio::Voz,
            elegido: None,
            tarjeta: Tarjeta::Datos,
            olvidando: None,
            inicio,
            copiado: None,
            saliendo: None,
            busqueda: None,
            avisar_abierto: None,
            preguntando_actualizar: false,
            ritmo: bajada::Ritmo::default(),
            reloj: None,
            escondida: false,
            ultimo: false,
            menu: None,
            menus: 0,
            eligiendo: None,
            atajo_puesto: [None; 2],
            atajo_ocupado: [false; 2],
            llamada: None,
            dicho: None,
            sin_soltar: false,
            revision: crate::conecta::Revision::con(Arc::new(crate::conecta::Real)),
            es_usb: crate::red::es_usb,
            cable: cable::Cable::default(),
            numero: numero::Numero::default(),
            anulado: None,
            asomos: Default::default(),
            mira_musica: false,
            baile: Default::default(),
            baila_musica: false,
            pedido_en_ficha: None,
            mandado_en_ficha: None,
            controles: None,
            enviar: Enviar::default(),
            pregunta: Pregunta::default(),
            paso: PASO,
            empezado: None,
            seguidos: 0,
        }
    }

    /// Con otro freno; en cero, ninguno. Es para medir una versión contra otra.
    pub fn con_paso(mut self, paso: Duration) -> Ventana {
        self.paso = paso;
        self
    }

    /// Con otro sistema al que preguntarle. Es para revisar el dibujo.
    pub fn con_sistema(mut self, sistema: Arc<dyn crate::conecta::Sistema>) -> Ventana {
        self.revision = crate::conecta::Revision::con(sistema);
        self
    }

    /// Abre en «Conectar por cable», con la respuesta que se diga. Es para
    /// revisar el dibujo.
    pub fn en_cable(mut self, es_usb: fn(IpAddr) -> bool) -> Ventana {
        (self.pila, self.es_usb) = (Pila::con(&[Pagina::Guia, Pagina::Conecta, Pagina::Cable]), es_usb);
        self
    }

    /// Con su icono junto al reloj; `escondida`, solo con él.
    pub fn con_reloj(mut self, reloj: Box<dyn Reloj>, escondida: bool) -> Ventana {
        (self.reloj, self.escondida) = (Some(reloj), escondida);
        self
    }

    pub fn con_busqueda(mut self, busqueda: Box<dyn Busqueda>) -> Ventana {
        self.busqueda = Some(busqueda);
        self.ver_como_fue();
        self
    }

    /// Recién actualizado, o devuelto a la versión de antes, se abre contándolo.
    fn ver_como_fue(&mut self) {
        if self.busqueda().is_some_and(|b| matches!(b.cambio, Cambio::Hecho(_) | Cambio::Volvio)) {
            self.pila = Pila::con(&[Pagina::Acerca]);
        }
    }

    /// Abre en «Acerca de RustWaves». Es para revisar el dibujo.
    pub fn en_acerca(mut self) -> Ventana {
        self.pila = Pila::con(&[Pagina::Guia, Pagina::Acerca]);
        self
    }

    /// Abre en la lista de celulares, preguntando por uno si se pide. Es para
    /// revisar el dibujo.
    pub fn en_celulares(mut self, preguntando: Option<Huella>) -> Ventana {
        self.sitio = Sitio::Celulares;
        if preguntando.is_some() {
            (self.elegido, self.tarjeta) = (preguntando, Tarjeta::Olvidar(Instant::now()));
        }
        self
    }

    /// Abre en una página de «Ajustes». Es para revisar el dibujo.
    pub fn en_ajustes(mut self, hoja: Hoja) -> Ventana {
        let camino: &[Hoja] = match hoja {
            Hoja::Portada => &[Hoja::Portada],
            Hoja::Fino => &[Hoja::Portada, Hoja::Ruido, Hoja::Fino],
            Hoja::Partes => &[Hoja::Portada, Hoja::Letras, Hoja::Partes],
            Hoja::OtraFuente => &[Hoja::Portada, Hoja::Letras, Hoja::Partes, Hoja::OtraFuente],
            _ => &[Hoja::Portada, hoja],
        };
        self.pila = Pila::con(&camino.iter().map(|&h| Pagina::Ajustes(h)).collect::<Vec<_>>());
        self
    }

    /// En «Parlante» abre en «Celular → PC». Es para revisar el dibujo.
    pub fn mirando_al_celular(mut self) -> Ventana {
        self.del_celular = true;
        self
    }

    /// Abre en la ayuda. Es para revisar el dibujo.
    pub fn en_ayuda(mut self) -> Ventana {
        self.pila = Pila::con(&[Pagina::Guia]);
        self
    }

    /// Abre en «¿No conecta?». Es para revisar el dibujo.
    pub fn en_conecta(mut self) -> Ventana {
        self.pila = Pila::con(&[Pagina::Guia, Pagina::Conecta]);
        self
    }

    fn ir(&mut self, sitio: Sitio) {
        // Los avisos ya leídos se quitan al dejar la lista.
        if self.sitio == Sitio::Celulares && sitio != Sitio::Celulares {
            self.fuente.ordenar(Orden::Entendido);
        }
        (self.sitio, self.tarjeta) = (sitio, Tarjeta::Datos);
    }

    /// Mueve la onda un cuadro, si ya toca.
    fn avanzar(&mut self, vivo: bool) {
        let pasado = self.avanzado.elapsed();
        // Los redibujos por el ratón no deben acelerar la onda.
        if pasado < CUADRO - Duration::from_millis(3) || !(vivo || self.voz.se_mueve()) {
            return;
        }
        self.avanzado = Instant::now();
        let nueva: Option<Medida> = vivo.then(|| {
            let muestras = cerrojo(&self.fuente.mezcla().muestras);
            muestras.copiar(&mut self.onda);
            self.frecuencia = muestras.frecuencia;
            drop(muestras);
            analizar(&self.onda, self.frecuencia)
        });
        self.voz.avanzar(nueva, self.ajustes.reaccion, pasado.as_secs_f32().min(0.1), LIMPIEZA);
    }

    fn guardar(&mut self, ajustes: Ajustes) {
        if ajustes != self.ajustes {
            self.ajustes = ajustes;
            ajustes.guardar(&self.carpeta);
        }
    }

    /// Lo que se atiende en cada pase, se vea o no la ventana.
    fn seguir(&mut self, ctx: &egui::Context) {
        self.agrandar(ctx);
        // Solo se pregunta si cierra la persona: el instalador y Windows, no.
        let del_menu = self.atender_menu(ctx);
        let mut salir = self.cierra_igual();
        while let Some(evento) = self.reloj.as_ref().and_then(|r| r.evento()) {
            match evento {
                Evento::Abrir => self.volver(ctx),
                Evento::Menu(lugar) => self.abrir_menu(ctx, lugar),
                Evento::Cerrar => salir = true,
                Evento::Atajo => self.atajo_pulsado(),
                Evento::LoCopiado => self.enviar_con_teclas(ctx),
                Evento::Isla(que) => self.pide_la_isla(que),
            }
        }
        let del_aspa = ctx.input(|i| i.viewport().close_requested()) && !self.con_icono();
        if (del_menu || del_aspa) && !salir && self.saliendo.is_none() && self.pregunta_al_cerrar() {
            if del_aspa {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            self.volver(ctx);
        } else {
            self.cierre(ctx, salir || del_menu);
        }
        self.seguir_atajo(ctx);
        self.seguir_llamada(ctx);
        self.contar(ctx);
        self.contar_a_la_isla();
        self.seguir_controles();
        self.dejar_de_mirar_tapada(ctx);
    }

    /// Cerrar despacio: el celular se entera ya y la onda se apaga aquí, si se
    /// ve. Con el icono puesto, la X solo la esconde y se cierra al pedir `salir`.
    fn cierre(&mut self, ctx: &egui::Context, salir: bool) {
        let pedido = ctx.input(|i| i.viewport().close_requested());
        // Cerrar no puede dejar sin hacer un olvido ya confirmado.
        if (pedido || salir)
            && let Some((huella, _)) = self.olvidando.take()
        {
            self.fuente.ordenar(Orden::Olvidar(huella));
        }
        if let Some(desde) = self.saliendo {
            let nada_que_ver = self.escondida || self.voz.apagado.p >= 1.0;
            if nada_que_ver || desde.elapsed().as_secs_f32() >= LIMPIEZA {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(CUADRO);
            }
        } else if pedido && !salir && self.con_icono() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.esconder(ctx);
        } else if salir || pedido && self.voz.apagado.p < 1.0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.saliendo = Some(Instant::now());
            if let Some(reloj) = &self.reloj {
                reloj.despedirse();
            }
            self.cerrar_menu(ctx);
            self.fuente.ordenar(Orden::Salir);
            ctx.request_repaint_after(CUADRO);
        }
    }

    /// Si la X solo la esconde: queda su icono.
    fn con_icono(&self) -> bool {
        self.reloj.as_ref().is_some_and(|r| r.puesto())
    }

    /// Deja solo el icono. Sin nadie mirando no queda ni un código ni una pregunta.
    fn ocultar(&mut self, ctx: &egui::Context) {
        let v = self.fuente.vista();
        // Con el aviso de que no entró, el código nuevo está por salir si aún no está.
        if v.invitacion.is_some() || v.pregunta.is_some() || v.no_entro.is_some() {
            self.anulado = Some(std::mem::take(&mut self.cable.invito));
            self.fuente.ordenar(Orden::Entendido);
        }
        (self.escondida, self.ultimo) = (true, true);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    /// Lo mismo, y la primera vez se dice dónde queda.
    fn esconder(&mut self, ctx: &egui::Context) {
        self.ocultar(ctx);
        if let Some(reloj) = self.reloj.as_ref().filter(|_| !self.ajustes.avisado) {
            let (titulo, que) = self.ajustes.idioma.textos().menu.sigue;
            reloj.avisar(titulo, que);
            self.guardar(Ajustes { avisado: true, ..self.ajustes });
        }
    }

    /// La abre la persona, por su cuenta.
    fn volver(&mut self, ctx: &egui::Context) {
        if let Some(llamada) = &mut self.llamada {
            llamada.se_queda();
        }
        self.ensenar(ctx);
    }

    /// La enseña y la trae al frente, esté escondida, minimizada o detrás.
    fn ensenar(&mut self, ctx: &egui::Context) {
        if self.saliendo.is_some() {
            return;
        }
        self.escondida = false;
        // Si acertó mientras se escondía ya no hace falta otro código.
        if let Some(del_cable) = self.anulado.take().filter(|_| !self.fuente.vista().recien) {
            self.cable.invito = del_cable;
            self.fuente.ordenar(Orden::Invitar);
        }
        // La que abrió escondida sigue tapada.
        #[cfg(windows)]
        crate::bandeja::tapar(TITULO, false);
        for orden in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] {
            ctx.send_viewport_cmd(orden);
        }
    }

    /// Las pestañas de arriba, con un punto en lo que está encendido.
    fn pestanas(&mut self, ui: &mut Ui, centro: eframe::egui::Pos2, t: &Textos, v: &Vista) {
        let habla = v.conexion == Conexion::Conectado && v.mic == Mic::Encendido;
        let suena = parlante::suena(v) || llegada::llega(v);
        let sitios = [
            (Some(Pestana::Voz), t.microfono, habla.then_some(VOZ)),
            (Some(Pestana::Parlante), t.parlante, suena.then_some(parlante::SONIDO)),
            (Some(Pestana::Senal), t.senal, None),
            (None, t.celulares, None),
        ];
        let opciones: Vec<piezas::Opcion> = sitios
            .iter()
            .map(|&(_, texto, punto)| piezas::Opcion { texto, icono: punto.map(Icono::Punto) })
            .collect();
        let zona = Rect::from_center_size(centro, vec2(94.0 * sitios.len() as f32, 32.0));
        let elegida = match self.sitio {
            Sitio::Voz => sitios.iter().position(|s| s.0 == Some(self.pestana)),
            Sitio::Celulares => Some(sitios.len() - 1),
        };
        if let Some(n) = piezas::selector(ui, "pestana", zona, &opciones, elegida, true) {
            match sitios[n].0 {
                Some(pestana) => {
                    self.pestana = pestana;
                    self.ir(Sitio::Voz);
                }
                None => self.ir(Sitio::Celulares),
            }
        }
    }

    fn barra(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista) {
        let mover = ui.interact(rect, egui::Id::unique("barra"), Sense::drag());
        if mover.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let medio = rect.center().y;
        piezas::hilo_min(ui, pos2(rect.min.x + 22.0, medio), 16.0, VOZ);
        texto(ui, pos2(rect.min.x + 38.0, medio), Align2::LEFT_CENTER, "RustWaves", marca(13.0), TEXTO);
        match self.pila.arriba() {
            Some(pagina) => self.volver_y_titulo(ui, rect, t, pagina),
            None if self.emparejando => self.momentos(ui, rect.min.x + 200.0, medio, t, v),
            None => self.pestanas(ui, rect.center(), t, v),
        }
        let cerrar = Rect::from_center_size(pos2(rect.max.x - 25.0, medio), vec2(38.0, 30.0));
        let achicar = cerrar.translate(vec2(-40.0, 0.0));
        for (id, zona) in [("cerrar", cerrar), ("achicar", achicar)] {
            let (tocado, encima) = piezas::zona(ui, id, zona);
            if encima {
                let fondo = if id == "cerrar" { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { velo(0.08) };
                ui.painter().rect_filled(zona, CornerRadius::same(5), fondo);
            }
            let trazo = Stroke::new(1.0, if encima { TEXTO } else { SUAVE });
            let c = zona.center();
            if id == "cerrar" {
                ui.painter().line_segment([c - vec2(4.5, 4.5), c + vec2(4.5, 4.5)], trazo);
                ui.painter().line_segment([c - vec2(4.5, -4.5), c + vec2(4.5, -4.5)], trazo);
                if tocado {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            } else {
                ui.painter().hline(c.x - 5.0..=c.x + 5.0, c.y, trazo);
                if tocado {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
        }
        let tuerca = pos2(achicar.min.x - 16.0, medio);
        let parte = self.pila.parte();
        let nueva = self.version_nueva().is_some();
        for (id, que, en, cual) in [
            ("tuerca", Icono::Tuerca, tuerca, Parte::Ajustes),
            ("como", Icono::Ayuda, tuerca - vec2(30.0, 0.0), Parte::Ayuda),
        ] {
            // Al emparejar, los pasos ya están delante: no hay «?».
            if self.emparejando && cual == Parte::Ayuda {
                continue;
            }
            let puesto = parte == Some(cual);
            let (tocado, encima) = piezas::zona(ui, id, Rect::from_center_size(en, vec2(28.0, 28.0)));
            if puesto || encima {
                ui.painter().circle_filled(en, 14.0, velo(if puesto { 0.12 } else { 0.08 }));
            }
            piezas::icono(ui, que, en, 17.0, if puesto || encima { TEXTO } else { SUAVE });
            if cual == Parte::Ajustes && nueva {
                ui.painter().circle_filled(en + vec2(8.0, -7.0), 3.5, VOZ);
            }
            if tocado {
                self.tocar_parte(cual);
            }
        }
    }
}

impl eframe::App for Ventana {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    /// Corre también con la ventana minimizada, cuando no se dibuja.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frenar(ctx);
        self.seguir(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.cuadro(ui);
        if plataforma::COPIA {
            enviar::copiar_a_todos(ui.ctx(), plataforma::copiar);
        }
    }

    /// Donde se llega al portapapeles, sus teclas llegan sin traducir.
    fn raw_input_hook(&mut self, ctx: &egui::Context, entrada: &mut egui::RawInput) {
        if plataforma::COPIA {
            self.teclas_de_copiar(ctx, &mut entrada.events, plataforma::portapapeles::leer);
        }
    }
}

impl Ventana {
    /// Una página de las que se abren encima.
    fn pagina(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista, momento: Momento, pagina: Pagina) {
        if let Pagina::Ajustes(hoja) = pagina {
            self.hoja(ui, cuerpo, t, v, momento, hoja);
            return;
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(cuerpo));
        ui.multiply_opacity(self.transito.pagina(ui.ctx()));
        match pagina {
            Pagina::Guia => self.configurar(&mut ui, cuerpo, t, v, momento),
            Pagina::Conecta => self.si_no_conecta(&ui, cuerpo, t, v),
            Pagina::Cable => self.por_cable_usb(&ui, cuerpo, t, v),
            _ => self.acerca(&mut ui, cuerpo, t, v, momento),
        }
    }

    /// La pantalla no hace esperar: sin esto, mientras algo se anima saldrían miles
    /// de cuadros por segundo que nadie llega a ver.
    fn frenar(&mut self, ctx: &egui::Context) {
        let seguido = self.empezado.is_some_and(|e| e.elapsed() < self.paso);
        self.seguidos = if seguido { self.seguidos.saturating_add(1) } else { 0 };
        if let Some(falta) = self.falta(ctx) {
            std::thread::sleep(falta);
        }
        self.empezado = Some(Instant::now());
    }

    /// Lo que hay que esperar para este cuadro: solo si ya van varios seguidos. El que
    /// contesta a un toque sale ya, y la que no se ve no espera.
    fn falta(&self, ctx: &egui::Context) -> Option<Duration> {
        if self.escondida || ctx.input(|i| i.viewport().minimized) == Some(true) {
            return None;
        }
        // Un mouse que se mueve puede avisar mil veces por segundo: no cuenta como toque.
        let toque = |e: &egui::Event| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_));
        if self.seguidos <= SIN_FRENO || ctx.input(|i| i.events.iter().any(toque)) {
            return None;
        }
        self.paso.checked_sub(self.empezado?.elapsed())
    }

    /// Un cuadro, se vea o no. Aparte de `eframe`, así las pruebas lo pueden tocar.
    fn cuadro(&mut self, ui: &mut Ui) {
        self.mostrar_menu(ui.ctx());
        // Windows sigue pidiendo cuadros de la que está escondida.
        if std::mem::take(&mut self.ultimo) || !self.escondida {
            self.dibujar(ui);
        }
        // Pasado el primero: el programa abre.
        if let Some(senal) = self.avisar_abierto.take() {
            let _ = std::fs::write(senal, Version::ESTA.to_string());
            // Solo ya abierto: si no llegara, se vuelve a la versión de antes, que
            // no entendería la entrada nueva.
            #[cfg(windows)]
            plataforma::renovar_inicio();
        }
    }

    fn dibujar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        piezas::seguir_teclado(&ctx);
        let miraba = self.letras_puestas.1;
        self.seguir_letras(&ctx);
        // Al entrar en «Letras»: así salen también las recién instaladas.
        if miraba == Muestra::Nada && self.letras_puestas.1 == Muestra::Estilos {
            letras::volver_a_mirar(|| {});
        }
        let vista = self.fuente.vista();
        let t = self.ajustes.idioma.textos();
        let momento = Momento::de(&vista, self.fuente.mezcla().modo(), self.saliendo.is_some());
        // En la ayuda y en los ajustes se ve llegar aunque falte el cable.
        let hasta_aqui = momento == Momento::SinCable && vista.mic == Mic::Encendido && self.pila.arriba().is_some();
        let se_ve = momento.vivo() || hasta_aqui;
        self.avanzar(se_ve);
        self.seguir_sentido(&vista);

        let todo = ui.max_rect();
        // Sobre Mica va un velo de la cuarta parte, para suavizarla; sin ella, liso.
        let fondo = Color32::from_rgba_unmultiplied(30, 28, 30, if self.mica { 64 } else { 255 });
        ui.painter().rect(todo, CornerRadius::same(8), fondo, Stroke::new(1.0, velo(0.12)), StrokeKind::Inside);

        self.seguir_pregunta(&ctx, &vista);
        let en_el_cable = self.pila.arriba() == Some(Pagina::Cable);
        // Al esconderse se dibuja uno más: tampoco ahí queda un código abierto.
        if !en_el_cable || self.escondida {
            self.anular_codigo_del_cable(&vista);
            self.cable = Default::default();
        }
        // El código de «Conectar por cable» se lee en su página, no en «Emparejar».
        let con_codigo = vista.invitacion.is_some() || vista.codigo_fallido.is_some();
        let leido = vista.pregunta.is_some() || vista.no_entro.is_some();
        self.emparejando = (con_codigo || leido) && !vista.recien && !en_el_cable;
        self.no_conecta &= self.emparejando;
        self.estrenar(vista.recien);
        // Con el celular dentro y sin cable, la voz no llega a ningún sitio:
        // la guía se abre sola, una vez.
        // Si ya estaba y falta un instante con el micrófono apagado, no se salta a nada.
        self.visto_cable |= vista.conexion == Conexion::Conectado && vista.cable;
        let importa = !self.visto_cable || vista.mic == Mic::Encendido;
        let sin_cable = vista.conexion == Conexion::Conectado && !vista.cable && !vista.sin_salida;
        if sin_cable && importa && !self.avisado_cable && !self.emparejando {
            self.avisado_cable = true;
            if self.pila.parte() != Some(Parte::Ayuda) {
                self.tocar_parte(Parte::Ayuda);
            }
        }
        self.lo_que_entra(&ctx, &vista);
        let tapada = self.con_algo_encima(&vista);
        // Con otra página o una caja encima las teclas son suyas; también el Escape que
        // las cierra en este mismo cuadro.
        let quien = vista.pregunta.as_ref();
        let quien = quien.filter(|_| self.emparejando && self.pila.arriba().is_none() && !tapada);
        self.numero.escribe = quien.is_some();
        if let Some(quien) = quien {
            self.teclear_numero(&ctx, quien);
        }
        // «Volver» y Escape hacen lo mismo: suben un nivel.
        // Si se están eligiendo teclas, Escape solo cancela eso.
        if self.pila.arriba().is_some()
            && !tapada
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && self.eligiendo.take().is_none()
        {
            self.subir();
        }
        let barra = Rect::from_min_size(todo.min, vec2(todo.width(), 48.0));
        self.barra(ui, barra, t, &vista);
        let en_onda = !self.emparejando && self.sitio == Sitio::Voz && self.pestana == Pestana::Voz;
        self.transito.seguir(&ctx, self.pila.arriba(), self.pila.hondo(), en_onda);
        let cuerpo = Rect::from_min_max(pos2(todo.min.x + 8.0, barra.max.y + 8.0), todo.max - vec2(8.0, 8.0));
        // El olvido se ordena aunque ya se haya dejado la vista.
        if let Some((huella, desde)) = self.olvidando {
            if desde.elapsed() >= DESPEDIDA {
                self.olvidando = None;
                self.fuente.ordenar(Orden::Olvidar(huella));
            } else {
                ctx.request_repaint_after(CUADRO);
            }
        }
        let lado = Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max);
        let escena = Rect::from_min_max(cuerpo.min, pos2(lado.min.x - 8.0, cuerpo.max.y));
        // Una caja tapa la escena; donde no hay columna aparte, todo. Lo de debajo se
        // ve igual, pero ni el teclado llega a él.
        let con_columna = self.pila.arriba().is_none() && !self.emparejando;
        let sitio = if con_columna { escena } else { cuerpo };
        let mut debajo = ui.new_child(egui::UiBuilder::new().max_rect(sitio));
        if tapada {
            debajo.disable();
            debajo.set_opacity(1.0);
        }
        // Si se está dibujando la escena de «Parlante».
        let mut en_parlante = false;
        match self.pila.arriba() {
            Some(pagina) => self.pagina(&mut debajo, cuerpo, t, &vista, momento, pagina),
            None if self.emparejando => self.emparejar(&mut debajo, cuerpo, t, &vista),
            None if self.sitio == Sitio::Celulares => self.celulares(ui, cuerpo, t, &vista, momento),
            None => {
                if self.pestana == Pestana::Parlante {
                    en_parlante = true;
                    self.escena_parlante(&mut debajo, escena, t, &vista, momento);
                    self.lado_parlante(ui, lado, t, &vista, momento);
                } else {
                    let pista = match (momento, vista.ocupado) {
                        (Momento::Esperando | Momento::Mudada, _) if vista.varias_redes => t.redes,
                        (Momento::Perdida, _) if vista.la_busca_solo() => t.pista_perdida_busca,
                        (Momento::SinEscucha, Some(Ocupante::Copia(_))) => t.pista_otra_copia,
                        (Momento::SinEscucha, Some(Ocupante::Otro)) => t.pista_otro_programa,
                        _ => momento.pista(t),
                    };
                    self.escena(&mut debajo, escena, t, momento, pista);
                    self.lado(ui, lado, t, &vista, momento);
                    // Al cerrar «Ajustes», la onda vuelve a su sitio por encima.
                    if let Some(u) = self.transito.onda(&ctx) {
                        self.banda_suya(ui, cuerpo, t, &vista, momento, 0, u);
                    }
                }
            }
        }

        self.encima(ui, sitio, cuerpo, &vista);

        self.decir_si_se_mira(&ctx);

        // Sin nada que se mueva no se vuelve a dibujar hasta que pase algo.
        // Las ondas del parlante también se mueven, si se están viendo.
        let del_celular = en_parlante && self.mira_al_celular();
        let ondas = if del_celular {
            llegada::suena(&vista)
        } else {
            en_parlante && vista.conexion == Conexion::Conectado && vista.parlante
        } || en_parlante && !self.sonido.apagado.quieto();
        self.eligiendo_salida &= del_celular;
        if (se_ve || self.voz.se_mueve() || ondas) && !ctx.input(|i| i.viewport().minimized == Some(true)) {
            ctx.request_repaint_after(CUADRO);
        }
    }
}

/// Las opciones de la ventana: `--salida NOMBRE`, `--ip DIRECCIÓN` y la de
/// abrirse al iniciar sesión.
pub fn opciones(mut args: impl Iterator<Item = String>) -> Option<Opciones> {
    let mut o = Opciones::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--salida" => o.salida = Some(args.next()?),
            "--ip" => o.ip = Some(args.next()?.parse().ok()?),
            // Donde no hay icono se abre como siempre: si no, no habría cómo verla.
            ESCONDIDO => o.escondida = cfg!(windows),
            _ => return None,
        }
    }
    Some(o)
}

/// Cómo se abre la ventana. La usa también la que revisa el dibujo.
pub fn como_abrir() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITULO)
            .with_icon(egui::IconData { rgba: include_bytes!("../../icono.rgba").to_vec(), width: 64, height: 64 })
            .with_inner_size(TAMANO)
            .with_min_inner_size(TAMANO)
            .with_max_inner_size(TAMANO)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true),
        centered: true,
        // Con ellas traducidas no se sabría de Ctrl + V más que si hay un texto.
        clipboard_shortcuts: !plataforma::COPIA,
        ..Default::default()
    }
}

pub fn abrir(mut opciones: Opciones) -> Result<(), String> {
    opciones.carpeta = crate::carpeta()?;
    let carpeta = opciones.carpeta.clone();
    // Una sola abierta con los mismos datos: si ya la hay, se muestra esa.
    #[cfg(windows)]
    if !crate::bandeja::ser_la_unica(&carpeta) {
        return Ok(());
    }
    // Antes de crear la ventana: también se abre antes con el procesador lleno.
    #[cfg(windows)]
    crate::prioridad::subir_el_programa();
    let mut como = como_abrir();
    let tamano = Ajustes::cargar(&carpeta).letras.tamano;
    let mide = egui::Vec2::from(TAMANO) * f32::from(letras::TAMANOS[tamano]) / 100.0;
    como.viewport = como.viewport.with_inner_size(mide).with_min_inner_size(mide).with_max_inner_size(mide);
    // Al iniciar sesión no se le quita el teclado a nadie.
    como.viewport.active = Some(!opciones.escondida);
    eframe::run_native(
        TITULO,
        como,
        Box::new(move |cc| {
            // A la ventana, aunque en ese momento se dibuje el menú.
            let despertar = |ctx: egui::Context| move || ctx.request_repaint_of(ViewportId::ROOT);
            #[cfg(windows)]
            let escondida = opciones.escondida;
            #[cfg(windows)]
            if escondida {
                // `eframe` enseña la ventana tras su primer cuadro: tapada, no
                // se llega a ver.
                crate::bandeja::tapar(TITULO, true);
                cc.egui_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
            }
            let ctx = cc.egui_ctx.clone();
            let oyente = Oyente { cambio: Box::new(despertar(ctx.clone())), decir: Box::new(|_| {}) };
            let motor = Motor::arrancar(opciones, oyente)?;
            // Ya abrió: lo que dejó una versión que no abrió sobra.
            #[cfg(windows)]
            crate::instalar::limpiar_portable();
            crate::al_apagar(motor.despedida());
            #[cfg(windows)]
            let nivel = motor.mezcla.medidor();
            let (en_uso, avisar) = (Box::new(motor.en_uso()), Box::new(despertar(ctx.clone())));
            let busqueda = Actualizador::nuevo(carpeta.clone(), en_uso, avisar);
            let mut ventana = Ventana::nueva(cc, Box::new(motor), carpeta.clone(), Pestana::Voz);
            #[cfg(windows)]
            match crate::bandeja::Bandeja::nueva(&carpeta, nivel, despertar(ctx.clone())) {
                Some(bandeja) => ventana = ventana.con_reloj(Box::new(bandeja), escondida),
                // Sin icono no habría cómo volver a ella.
                None if escondida => ventana.volver(&ctx),
                None => {}
            }
            #[cfg(windows)]
            if let Some(suya) = crate::bandeja::con_titulo(TITULO) {
                let controles = crate::controles::DeWindows::nuevos(suya, despertar(ctx.clone()));
                ventana = ventana.con_controles(Box::new(controles));
            }
            ventana.avisar_abierto = Some(carpeta.join(ABIERTO));
            Ok(Box::new(match busqueda {
                Some(busqueda) => ventana.con_busqueda(Box::new(busqueda)),
                None => ventana,
            }))
        }),
    )
    .map_err(|e| match e {
        eframe::Error::AppCreation(motivo) => motivo.to_string(),
        otro => otro.to_string(),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una ventana sin nada detrás, con un cuadro que empieza justo ahora: puesto
    /// algo por delante, lo que tarde esta PC en llegar no cuenta.
    fn recien_dibujada() -> Ventana {
        struct Nada(Arc<Mezcla>);
        impl Fuente for Nada {
            fn vista(&self) -> Vista {
                Vista::default()
            }
            fn mezcla(&self) -> &Arc<Mezcla> {
                &self.0
            }
            fn ordenar(&self, _: Orden) {}
        }
        let fuente = Box::new(Nada(Arc::new(Mezcla::nueva(Duration::ZERO))));
        let ajustes = Ajustes::de_fabrica(Idioma::Es);
        let mut v = Ventana::con(fuente, PathBuf::new(), Pestana::Voz, ajustes, false, false);
        (v.empezado, v.seguidos) = (Some(Instant::now() + Duration::from_secs(60)), SIN_FRENO + 1);
        v
    }

    #[test]
    fn un_cuadro_seguido_espera_y_desde_quieta_o_sin_verse_no() {
        let ctx = egui::Context::default();
        let mut v = recien_dibujada();
        assert_eq!(v.falta(&ctx), Some(PASO));
        v.escondida = true;
        assert_eq!(v.falta(&ctx), None);
        v.escondida = false;
        for (minimizada, espera) in [(true, None), (false, Some(PASO))] {
            let mut entrada = egui::RawInput::default();
            entrada.viewports.entry(ViewportId::ROOT).or_default().minimized = Some(minimizada);
            let mut falta = None;
            ctx.run_ui(entrada, |ui| falta = v.falta(ui.ctx())).textures_delta.clear();
            assert_eq!(falta, espera, "minimizada: {minimizada}");
        }
        for (evento, espera) in [
            (egui::Event::PointerMoved(pos2(9.0, 9.0)), Some(PASO)),
            (egui::Event::Text("a".into()), None),
        ] {
            let mut falta = None;
            let entrada = egui::RawInput { events: vec![evento.clone()], ..Default::default() };
            ctx.run_ui(entrada, |ui| falta = v.falta(ui.ctx())).textures_delta.clear();
            assert_eq!(falta, espera, "{evento:?}");
        }
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        v.seguidos = SIN_FRENO;
        assert_eq!(v.falta(&ctx), None, "los primeros salen ya");
        v.seguidos = SIN_FRENO + 1;
        v.empezado = Instant::now().checked_sub(PASO * 2);
        assert_eq!(v.falta(&ctx), None);
        v.empezado = None;
        assert_eq!(v.falta(&ctx), None);
    }

    #[test]
    fn la_ventana_no_pasa_de_un_cuadro_cada_paso() {
        let (ctx, mut marco, mut v) = (egui::Context::default(), eframe::Frame::_new_kittest(), recien_dibujada());
        (v.empezado, v.seguidos) = (None, 0);
        let desde = Instant::now();
        for _ in 0..=20 + SIN_FRENO {
            eframe::App::logic(&mut v, &ctx, &mut marco);
        }
        assert!(desde.elapsed() >= PASO * 20, "{:?}", desde.elapsed());
    }

    /// El freno con un reloj aparte: lo que habría que esperar se suma sin
    /// esperarlo. Lo que esta PC tarda en cada cuenta se descuenta justo.
    #[test]
    fn el_freno_aguanta_los_pasos_en_cualquier_orden() {
        const PASOS: &[&str] = &[
            "cuadro", "esconde", "vuelve", "minimiza", "restaura", "1ms", "2ms", "4999us", "5ms", "5001us", "16ms", "1s",
        ];
        // De las que propuso Muse Ember, ya achicadas.
        const ESCRITAS: &str = "
            cuadro esconde cuadro vuelve cuadro
            cuadro minimiza cuadro restaura cuadro
            minimiza cuadro 5ms restaura cuadro
            cuadro 2ms 2ms 1ms cuadro
            cuadro cuadro cuadro cuadro cuadro 2ms cuadro
        ";
        let contextos = [false, true].map(|minimizada| {
            let ctx = egui::Context::default();
            let mut entrada = egui::RawInput::default();
            entrada.viewports.entry(ViewportId::ROOT).or_default().minimized = Some(minimizada);
            ctx.run_ui(entrada, |_| {}).textures_delta.clear();
            ctx
        });
        let mut v = recien_dibujada();
        crate::secuencias::probar(PASOS, ESCRITAS, 100_000, |pasos| {
            let si = |cumple: bool, mal| if cumple { Ok(()) } else { Err(mal) };
            (v.escondida, v.empezado) = (false, None);
            let (mut minimizada, mut ahora, mut antes, mut van) = (false, Duration::ZERO, None::<Duration>, 0u8);
            for paso in pasos {
                match *paso {
                    "cuadro" => {}
                    "esconde" | "vuelve" => v.escondida = *paso == "esconde",
                    "minimiza" | "restaura" => minimizada = *paso == "minimiza",
                    "4999us" => ahora += Duration::from_micros(4_999),
                    "5001us" => ahora += Duration::from_micros(5_001),
                    "1s" => ahora += Duration::from_secs(1),
                    _ => ahora += Duration::from_millis(paso.trim_end_matches("ms").parse().unwrap()),
                }
                if *paso != "cuadro" {
                    continue;
                }
                let (ctx, se_ve) = (&contextos[usize::from(minimizada)], !v.escondida && !minimizada);
                let real = Instant::now();
                v.empezado = antes.map(|a| real.checked_sub(ahora - a).expect("la PC lleva encendida más de un rato"));
                van = if antes.is_some_and(|a| ahora - a < PASO) { van.saturating_add(1) } else { 0 };
                v.seguidos = van;
                let falta = v.falta(ctx).unwrap_or_default();
                let tardo = real.elapsed();
                si(falta <= PASO, "espera más de 5 ms")?;
                si(se_ve || falta.is_zero(), "frena sin verse")?;
                si(van > SIN_FRENO || falta.is_zero(), "frena uno de los primeros")?;
                si(antes.is_none_or(|a| ahora - a < PASO) || falta.is_zero(), "frena desde quieta")?;
                ahora += falta;
                let seguido = antes.is_some_and(|a| ahora - a + tardo < PASO);
                si(!se_ve || !seguido || van <= SIN_FRENO, "dos cuadros a la vista con menos de 5 ms")?;
                // Ya esperado, `frenar` no espera más y apunta que empieza este.
                v.empezado = antes.and_then(|a| real.checked_sub((ahora - a).max(PASO)));
                v.frenar(ctx);
                si(v.empezado.is_some_and(|e| e >= real), "no apunta cuándo empezó el cuadro")?;
                antes = Some(ahora);
            }
            Ok(())
        });
    }

    #[test]
    fn solo_hay_onda_cuando_la_voz_suena() {
        let mut v = Vista { conexion: Conexion::Conectado, mic: Mic::Encendido, cable: true, ..Vista::default() };
        assert_eq!(Momento::de(&v, Modo::Vivo, false), Momento::Hablando);
        assert!(Momento::de(&v, Modo::Prueba, false).vivo());
        assert_eq!(Momento::de(&v, Modo::Silenciado, false).desde(), Desde::Pc);
        assert!(!Momento::de(&v, Modo::Silenciado, false).vivo());
        assert!(!Momento::de(&v, Modo::Vivo, true).vivo());
        v.sin_salida = true;
        assert!(!Momento::de(&v, Modo::Vivo, false).vivo());
        v.sin_salida = false;
        // Sin red por un momento, pero con la voz llegando: se puede silenciar.
        v.sin_red = true;
        assert!(Momento::de(&v, Modo::Vivo, false).manda());
        v.conexion = Conexion::Perdida;
        assert_eq!(Momento::de(&v, Modo::Vivo, false), Momento::SinRed);
        (v.sin_red, v.sin_escucha, v.conexion) = (false, true, Conexion::Esperando);
        assert_eq!(Momento::de(&v, Modo::Vivo, false), Momento::SinEscucha);
        (v.sin_escucha, v.conexion) = (false, Conexion::Conectado);
        v.mic = Mic::Llamada;
        assert_eq!(Momento::de(&v, Modo::Vivo, false), Momento::Llamada);
        v.conexion = Conexion::Perdida;
        let m = Momento::de(&v, Modo::Vivo, false);
        assert!(!m.vivo() && !m.manda() && m.desde() == Desde::Ambos);
    }
}
