//! La ventana de la PC, según las maquetas 6 y 11. Solo lee la `Vista` del motor
//! y le manda órdenes; se redibuja cuando algo cambia o mientras la voz se mueve.

mod actualizar;
mod ajustes;
mod bajada;
mod caras;
mod celulares;
mod configurar;
mod guia;
mod guia_textos;
mod lado;
mod ondas;
mod panel;
mod parlante;
pub(crate) mod piezas;
mod senal;
pub(crate) mod textos;
#[cfg(test)]
mod toques;
mod voz;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand, pos2, vec2,
};
use enlace::estado::{Mic, Modo};
use enlace::identidad::Huella;
use novedad::Version;

use self::ajustes::Ajustes;
use self::celulares::{DESPEDIDA, Tarjeta};
use self::piezas::{Icono, SUAVE, TEXTO, VOZ, letra, texto, velo};
use self::senal::{Desde, Medida, Voz, analizar};
use self::textos::Textos;
use crate::actualizar::{ABIERTO, Actualizador, Busqueda, Cambio};
use crate::motor::{Conexion, Motor, Opciones, Orden, Oyente, Vista};
use crate::{EN_PANTALLA, Mezcla, captura, cerrojo, plataforma};

pub use self::textos::Idioma;
pub use crate::plataforma::avisar_fallo;

const TAMANO: [f32; 2] = [768.0, 496.0];
/// Unos 30 cuadros por segundo mientras algo se mueve.
const CUADRO: Duration = Duration::from_millis(33);
/// Lo que tarda la onda en limpiarse al cortarse la voz.
const LIMPIEZA: f32 = 1.4;

/// De dónde salen los datos: el motor, o uno de mentira para revisar el dibujo.
pub trait Fuente {
    fn vista(&self) -> Vista;
    fn mezcla(&self) -> &Mezcla;
    fn ordenar(&self, orden: Orden);
}

impl Fuente for Motor {
    fn vista(&self) -> Vista {
        Motor::vista(self)
    }

    fn mezcla(&self) -> &Mezcla {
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
            Momento::Perdida | Momento::SinRed | Momento::SinEscucha => Desde::Ambos,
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

/// Lo que ocupa la ventana bajo la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sitio {
    /// «Voz» o «Señal», según la pestaña.
    Voz,
    Celulares,
    Ajustes,
    /// «Actualizaciones», a la que se entra desde «Aspecto» y «Acerca de».
    Actualizar,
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
    /// Lo que dibuja cada onda del parlante, suavizado: la de todo y la de
    /// cada app.
    /// Lo que sonó de la PC y cuándo se anotó por última vez.
    estela_pc: senal::Estela,
    empujada: Instant,
    ondas_apps: BTreeMap<u16, [f32; 3]>,
    /// El icono de cada app; `None` si no tiene y va su letra.
    iconos: BTreeMap<u16, Option<egui::TextureHandle>>,
    onda: Box<[f32; EN_PANTALLA]>,
    frecuencia: u32,
    avanzado: Instant,
    /// Se abrió «Cómo configurarlo».
    ayuda: bool,
    /// Lo elegido allí; sin elegir, manda lo que esté encendido.
    tema: Option<configurar::Tema>,
    /// Allí mismo, «Acerca de RustWaves» en lugar de la cadena.
    acerca: bool,
    /// La guía ya se abrió sola porque faltaba el cable.
    avisado_cable: bool,
    /// Al emparejar, se está mirando qué revisar.
    no_conecta: bool,
    /// Al emparejar, se abrieron los ajustes.
    ajustar_emparejando: bool,
    sitio: Sitio,
    /// Dónde se estaba al abrir «Ajustes»; allí se vuelve.
    antes: Sitio,
    /// El celular tocado en la lista.
    elegido: Option<Huella>,
    tarjeta: Tarjeta,
    /// El que se está olvidando, mientras se limpia su onda.
    olvidando: Option<(Huella, Instant)>,
    /// La pestaña de «Ajustes».
    pest: usize,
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
}

impl Ventana {
    pub fn nueva(cc: &eframe::CreationContext, fuente: Box<dyn Fuente>, carpeta: PathBuf, pestana: Pestana) -> Ventana {
        piezas::letras(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
        let ajustes = Ajustes::cargar(&carpeta);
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
            fuente,
            ajustes,
            carpeta,
            mica,
            pestana,
            zoom: 10,
            voz: Voz::default(),
            estela_pc: senal::Estela::default(),
            empujada: Instant::now(),
            ondas_apps: BTreeMap::new(),
            iconos: BTreeMap::new(),
            onda: Box::new([0.0; EN_PANTALLA]),
            frecuencia: audio::FRECUENCIA,
            avanzado: Instant::now(),
            ayuda: false,
            tema: None,
            acerca: false,
            avisado_cable: false,
            no_conecta: false,
            ajustar_emparejando: false,
            sitio: Sitio::Voz,
            antes: Sitio::Voz,
            elegido: None,
            tarjeta: Tarjeta::Datos,
            olvidando: None,
            pest: 0,
            inicio,
            copiado: None,
            saliendo: None,
            busqueda: None,
            avisar_abierto: None,
            preguntando_actualizar: false,
            ritmo: bajada::Ritmo::default(),
        }
    }

    pub fn con_busqueda(mut self, busqueda: Box<dyn Busqueda>) -> Ventana {
        self.busqueda = Some(busqueda);
        self.ver_como_fue();
        self
    }

    /// Recién actualizado, o devuelto a la versión de antes, se abre contándolo.
    fn ver_como_fue(&mut self) {
        if self.busqueda().is_some_and(|b| matches!(b.cambio, Cambio::Hecho(_) | Cambio::Volvio)) {
            self.sitio = Sitio::Actualizar;
        }
    }

    /// Abre en «Actualizaciones». Es para revisar el dibujo.
    pub fn en_actualizaciones(mut self) -> Ventana {
        self.sitio = Sitio::Actualizar;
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

    /// Abre en una pestaña de «Ajustes» (0 a 3). Es para revisar el dibujo.
    pub fn en_ajustes(mut self, pest: usize) -> Ventana {
        (self.sitio, self.pest) = (Sitio::Ajustes, pest.min(4));
        self
    }

    /// Abre en la ayuda. Es para revisar el dibujo.
    pub fn en_ayuda(mut self) -> Ventana {
        self.ayuda = true;
        self
    }

    fn ir(&mut self, sitio: Sitio) {
        // Los avisos ya leídos se quitan al dejar la lista.
        if self.sitio == Sitio::Celulares && sitio != Sitio::Celulares {
            self.fuente.ordenar(Orden::Entendido);
        }
        let de_ajustes = |s| matches!(s, Sitio::Ajustes | Sitio::Actualizar);
        if de_ajustes(sitio) && !de_ajustes(self.sitio) {
            self.antes = self.sitio;
        }
        (self.sitio, self.tarjeta) = (sitio, Tarjeta::Datos);
        self.preguntando_actualizar = false;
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

    /// Cerrar despacio: el celular se entera ya y la onda se apaga aquí.
    fn cierre(&mut self, ctx: &egui::Context) {
        // Cerrar no puede dejar sin hacer un olvido ya confirmado.
        if ctx.input(|i| i.viewport().close_requested())
            && let Some((huella, _)) = self.olvidando.take()
        {
            self.fuente.ordenar(Orden::Olvidar(huella));
        }
        if let Some(desde) = self.saliendo {
            if desde.elapsed().as_secs_f32() >= LIMPIEZA {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(CUADRO);
            }
        } else if ctx.input(|i| i.viewport().close_requested()) && self.voz.apagado.p < 1.0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.saliendo = Some(Instant::now());
            self.fuente.ordenar(Orden::Salir);
        }
    }

    /// Las pestañas de arriba, con un punto en lo que está encendido.
    fn pestanas(&mut self, ui: &mut Ui, centro: eframe::egui::Pos2, t: &Textos, v: &Vista) {
        let habla = v.conexion == Conexion::Conectado && v.mic == Mic::Encendido;
        let mut sitios = vec![
            (Some(Pestana::Voz), t.microfono, habla.then_some(VOZ)),
            (Some(Pestana::Parlante), t.parlante, parlante::suena(v).then_some(parlante::SONIDO)),
            (Some(Pestana::Senal), t.senal, None),
            (None, t.celulares, None),
        ];
        // Donde aún no se sabe capturar el sonido, no se ofrece.
        if captura::CAPTURAR.is_none() {
            sitios.remove(1);
        }
        let opciones: Vec<piezas::Opcion> = sitios
            .iter()
            .map(|&(_, texto, punto)| piezas::Opcion { texto, icono: punto.map(Icono::Punto) })
            .collect();
        let zona = Rect::from_center_size(centro, vec2(94.0 * sitios.len() as f32, 32.0));
        let elegida = match self.sitio {
            Sitio::Voz => sitios.iter().position(|s| s.0 == Some(self.pestana)),
            Sitio::Celulares => Some(sitios.len() - 1),
            Sitio::Ajustes | Sitio::Actualizar => None,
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

    fn barra(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, guiando: bool, emparejando: bool) {
        let mover = ui.interact(rect, egui::Id::unique("barra"), Sense::drag());
        if mover.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let medio = rect.center().y;
        piezas::hilo_min(ui, pos2(rect.min.x + 22.0, medio), 16.0, VOZ);
        texto(ui, pos2(rect.min.x + 38.0, medio), Align2::LEFT_CENTER, "RustWaves", letra(12.0), TEXTO);
        if !guiando {
            self.pestanas(ui, rect.center(), t, v);
        } else if emparejando && !self.ajustar_emparejando {
            self.momentos(ui, rect.min.x + 200.0, medio, t, v);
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
        let en_ajustes = matches!(self.sitio, Sitio::Ajustes | Sitio::Actualizar);
        let ajustando = en_ajustes && (!guiando || self.ajustar_emparejando);
        let nueva = self.version_nueva().is_some();
        for (id, que, en, puesto) in
            [("tuerca", Icono::Tuerca, tuerca, ajustando), ("como", Icono::Ayuda, tuerca - vec2(30.0, 0.0), self.ayuda)]
        {
            // Al emparejar, los pasos ya están delante: no hay «?».
            if emparejando && id == "como" {
                continue;
            }
            let (tocado, encima) = piezas::zona(ui, id, Rect::from_center_size(en, vec2(28.0, 28.0)));
            if puesto || encima {
                ui.painter().circle_filled(en, 14.0, velo(if puesto { 0.12 } else { 0.08 }));
            }
            piezas::icono(ui, que, en, 17.0, if puesto || encima { TEXTO } else { SUAVE });
            if id == "tuerca" && nueva {
                ui.painter().circle_filled(en + vec2(8.0, -7.0), 3.5, VOZ);
            }
            if !tocado {
                continue;
            }
            if id == "como" {
                (self.ayuda, self.acerca, self.tema) = (true, false, None);
            } else {
                self.ayuda = false;
                self.ajustar_emparejando = emparejando && !ajustando;
                self.ir(if ajustando { self.antes } else { Sitio::Ajustes });
            }
        }
    }
}

impl eframe::App for Ventana {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.dibujar(ui);
    }
}

impl Ventana {
    /// Un cuadro entero. Aparte de `eframe`, así las pruebas lo pueden tocar.
    fn dibujar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let vista = self.fuente.vista();
        let t = self.ajustes.idioma.textos();
        let momento = Momento::de(&vista, self.fuente.mezcla().modo(), self.saliendo.is_some());
        self.avanzar(momento.vivo());
        self.cierre(&ctx);

        let todo = ui.max_rect();
        // Sobre Mica va un velo de la cuarta parte, para suavizarla; sin ella, liso.
        let fondo = Color32::from_rgba_unmultiplied(30, 28, 30, if self.mica { 64 } else { 255 });
        ui.painter().rect(todo, CornerRadius::same(8), fondo, Stroke::new(1.0, velo(0.12)), StrokeKind::Inside);

        let emparejando = (vista.invitacion.is_some() || vista.codigo_fallido.is_some()) && !vista.recien;
        if !emparejando {
            (self.no_conecta, self.ajustar_emparejando) = (false, false);
        }
        // Con el celular dentro y sin cable, la voz no llega a ningún sitio:
        // la guía se abre sola, una vez.
        let sin_cable = vista.conexion == Conexion::Conectado && !vista.cable && !vista.sin_salida;
        if sin_cable && !self.avisado_cable && !emparejando {
            (self.ayuda, self.avisado_cable) = (true, true);
        }
        let guiando = emparejando || vista.recien || self.ayuda;
        let barra = Rect::from_min_size(todo.min, vec2(todo.width(), 48.0));
        self.barra(ui, barra, t, &vista, guiando, emparejando);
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
        if emparejando && !self.ajustar_emparejando {
            self.emparejar(ui, cuerpo, t, &vista);
        } else if guiando && !emparejando {
            self.configurar(ui, cuerpo, t, &vista);
        } else {
            match self.sitio {
                Sitio::Celulares => self.celulares(ui, cuerpo, t, &vista, momento),
                Sitio::Ajustes => self.panel(ui, cuerpo, t, &vista, momento),
                Sitio::Actualizar => self.actualizaciones(ui, cuerpo, t, &vista),
                Sitio::Voz => {
                    let lado = Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max);
                    let escena = Rect::from_min_max(cuerpo.min, pos2(lado.min.x - 8.0, cuerpo.max.y));
                    if self.pestana == Pestana::Parlante {
                        self.escena_parlante(ui, escena, t, &vista, momento);
                        self.lado_parlante(ui, lado, t, &vista, momento);
                    } else {
                        let redes = momento == Momento::Esperando && vista.varias_redes;
                        self.escena(ui, escena, t, momento, if redes { t.redes } else { momento.pista(t) });
                        self.lado(ui, lado, t, &vista, momento);
                    }
                }
            }
        }

        // Sin nada que se mueva no se vuelve a dibujar hasta que pase algo.
        // Las ondas del parlante también se mueven, si se están viendo.
        let se_ve = self.sitio == Sitio::Voz && self.pestana == Pestana::Parlante && vista.conexion == Conexion::Conectado;
        let ondas = se_ve && vista.parlante;
        if (momento.vivo() || self.voz.se_mueve() || ondas) && !ctx.input(|i| i.viewport().minimized == Some(true)) {
            ctx.request_repaint_after(CUADRO);
        }
        // Dibujada la primera vez: el programa abre.
        if let Some(senal) = self.avisar_abierto.take() {
            let _ = std::fs::write(senal, Version::ESTA.to_string());
        }
    }
}

/// Las opciones de la ventana: `--salida NOMBRE` e `--ip DIRECCIÓN`.
pub fn opciones(mut args: impl Iterator<Item = String>) -> Option<Opciones> {
    let mut o = Opciones::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--salida" => o.salida = Some(args.next()?),
            "--ip" => o.ip = Some(args.next()?.parse().ok()?),
            _ => return None,
        }
    }
    Some(o)
}

/// Cómo se abre la ventana. La usa también la que revisa el dibujo.
pub fn como_abrir() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustWaves")
            .with_icon(egui::IconData { rgba: include_bytes!("../../icono.rgba").to_vec(), width: 64, height: 64 })
            .with_inner_size(TAMANO)
            .with_min_inner_size(TAMANO)
            .with_max_inner_size(TAMANO)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true),
        centered: true,
        ..Default::default()
    }
}

pub fn abrir(mut opciones: Opciones) -> Result<(), String> {
    opciones.carpeta = crate::carpeta()?;
    let carpeta = opciones.carpeta.clone();
    eframe::run_native(
        "RustWaves",
        como_abrir(),
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let llego = ctx.clone();
            let oyente = Oyente { cambio: Box::new(move || ctx.request_repaint()), decir: Box::new(|_| {}) };
            let motor = Motor::arrancar(opciones, oyente)?;
            // Ya abrió: lo que dejó una versión que no abrió sobra.
            #[cfg(windows)]
            crate::instalar::limpiar_portable();
            crate::al_apagar(motor.despedida());
            let (en_uso, avisar) = (Box::new(motor.en_uso()), Box::new(move || llego.request_repaint()));
            let busqueda = Actualizador::nuevo(carpeta.clone(), en_uso, avisar);
            let mut ventana = Ventana::nueva(cc, Box::new(motor), carpeta.clone(), Pestana::Voz);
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
