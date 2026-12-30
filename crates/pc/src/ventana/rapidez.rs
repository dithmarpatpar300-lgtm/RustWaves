//! Cuánto tarda cada página, sin abrir la ventana. No es una prueba de sí o no:
//! mide armarla y convertirla en triángulos, y cuenta los textos que se vuelven
//! a medir y los cuadros que pide quieta. No sube nada a la gráfica ni enseña
//! nada. Se corre con `laboratorio\medir\paginas.ps1`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::net::IpAddr;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::epaint::Primitive;
use eframe::egui::{
    Context, DeferredViewportUiCallback, Event, Id, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, Shape, TextureId, TouchPhase, Vec2, ViewportId, pos2, vec2,
};
use enlace::aparatos::{Aparato as Unido, Bateria};
use enlace::archivos::{Archivo as Suyo, Oferta, Resultado};
use enlace::control::Medio;
use enlace::envios::{self, Fase, Final};
use enlace::estado::{App, CAP_MUSICA_A_PC, Clase, Equipo};
use novedad::{Archivo, Aviso, Novedad};

use super::pasos::Tema;
use super::textos::Idioma;
use super::*;
use crate::Aparato;
use crate::actualizar::Copia;
use crate::conecta::{Categoria, Cortafuegos, PRIVADO, PUBLICO, Red, Regla, Revision, Sistema, UDP};
use crate::envio::{EnEspera, EnMarcha, Lista};
use crate::fichas::Ficha;
use crate::manejada::{Cancion, Mandos, Manejada};
use crate::motor::Llegada;

/// El celular inventado de todas las páginas.
const PAR: Huella = Huella([7; 32]);
const IDIOMAS: [Idioma; 2] = [Idioma::Es, Idioma::En];
/// La escala de la pantalla en Windows.
const ESCALAS: [f32; 2] = [1.0, 1.5];
/// Lo que se simula para contar los cuadros que pide una página quieta.
const QUIETA: f64 = 5.0;
/// Los cuadros con algo cambiando que se dan antes de medir.
const ANTES: usize = 90;
/// Un cuadro de pantalla de 60 Hz, y el de lo que se mueve solo.
const PANTALLA: f64 = 1.0 / 60.0;
const SUENA: f64 = 0.033;

// ---- Lo inventado ----

struct DeMentira {
    vista: Rc<RefCell<Vista>>,
    mezcla: Arc<Mezcla>,
}

impl Fuente for DeMentira {
    fn vista(&self) -> Vista {
        self.vista.borrow().clone()
    }

    fn mezcla(&self) -> &Arc<Mezcla> {
        &self.mezcla
    }

    /// No hace nada: aquí no se manda nada a nadie.
    fn ordenar(&self, _: Orden) {}
}

/// El sistema de «¿No conecta?»: a Windows no se le pregunta.
struct SistemaDeMentira {
    mal: bool,
}

impl Sistema for SistemaDeMentira {
    fn programa(&self) -> String {
        "rustwaves".into()
    }

    fn red(&self, _: Option<IpAddr>) -> Option<Red> {
        Some(Red { nombre: "Casa".into(), categoria: if self.mal { Categoria::Publica } else { Categoria::Privada } })
    }

    fn cortafuegos(&self) -> Option<Cortafuegos> {
        let programa = self.programa();
        let regla = Regla { programa, activa: true, entrada: true, permite: true, protocolo: UDP, perfiles: PRIVADO };
        let reglas = if self.mal { Vec::new() } else { vec![regla] };
        Some(Cortafuegos { encendido: PRIVADO | PUBLICO, cierra_todo: 0, reglas })
    }

    fn permitir(&self) -> bool {
        false
    }

    fn cerrar(&self, _: u32) {}
}

#[derive(Clone, Default)]
struct BusquedaDeMentira(Rc<RefCell<crate::actualizar::Vista>>);

impl Busqueda for BusquedaDeMentira {
    fn vista(&self) -> crate::actualizar::Vista {
        self.0.borrow().clone()
    }

    fn copia(&self) -> Copia {
        Copia::Instalada
    }

    fn buscar(&self) {}
    fn cancelar(&self) {}
    fn automatica(&self, _: bool) {}
    fn omitir(&self) {}
    fn actualizar(&self, _: bool) {}
    fn entendido(&self) {}
}

fn una_nueva(v: &mut crate::actualizar::Vista) {
    let version = Version { menor: Version::ESTA.menor + 1, ..Version::ESTA };
    let nota = "Una novedad contada con bastantes palabras para que no quepa en una sola línea de la lista, así.";
    let archivo = Archivo { nombre: "setup-rustwaves.exe".into(), tamano: 4_300_000, huella: [0; 32] };
    let novedad = Novedad {
        version,
        fecha: "2027-01-20".into(),
        android: 6,
        notas_es: vec![nota.into(); 5],
        notas_en: vec![nota.into(); 5],
        archivos: vec![archivo],
    };
    v.memoria.vista = version;
    v.aviso = Some(Aviso::Hay { novedad, omitida: false });
}

fn fotos(cuantas: usize) -> Oferta {
    let foto = |n| Suyo { nombre: format!("Foto inventada {n}.jpg"), tamano: 1_000_000 + n as u64 * 37_000 };
    Oferta::Archivos((1..=cuantas).map(foto).collect())
}

fn envio(sale: bool, fase: Fase, oferta: Oferta) -> EnMarcha {
    let cuantos = if let Oferta::Archivos(a) = &oferta { a.len() } else { 0 };
    let ya = matches!(fase, Fase::Fin(_)).then_some(Resultado::Guardado);
    let envio = envios::Vista {
        n: 7,
        par: PAR,
        sale,
        oferta: Arc::new(oferta),
        prohibidos: 0,
        aceptados: if cuantos == 0 { 0 } else { u128::MAX >> (128 - cuantos) },
        fase,
        resultados: vec![ya; cuantos],
        van: 42,
        total: 100,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    let para_contestar = (fase == Fase::Preguntando).then_some(Duration::from_millis(47_300));
    EnMarcha { envio, para_contestar, nombres: Default::default(), antes: (0, 0), por_repetir: 0 }
}

/// Con eso en marcha y el micrófono apagado: así nada más pide cuadros.
fn con_envio(sale: bool, fase: Fase, oferta: Oferta) -> impl Fn(&mut Vista) {
    move |v| (v.mic, v.envio.envio) = (Mic::Apagado, Some(envio(sale, fase, oferta.clone())))
}

/// Con eso por confirmar antes de mandarlo.
fn con_lista(oferta: Oferta) -> impl Fn(&mut Vista) {
    let oferta = Some(Arc::new(oferta));
    move |v| (v.mic, v.envio.lista) = (Mic::Apagado, Some(Lista { oferta: oferta.clone(), ..Lista::default() }))
}

fn cancion(v: &mut Vista, ondas: bool, va: u32) {
    let m = Mandos {
        suena: true,
        pausa: true,
        anterior: true,
        siguiente: true,
        volumen: Some(60),
        pasos: 0,
        ondas,
        callo: false,
    };
    let (programa, titulo, artista) = ("Spotify".into(), "Marea alta".into(), "Los Faros".into());
    let medio = Medio { id: 1, suena: true, va, dura: 200_000, programa, titulo, artista, ..Medio::default() };
    (v.mic, v.manejada, v.cancion) = (Mic::Apagado, Manejada::Hay(m), Some(Arc::new(Cancion::nueva(medio))));
}

/// El celular manda su música.
fn llegando(v: &mut Vista) {
    (v.llegada, v.mic, v.volumen_musica) = (Llegada::Suena, Mic::Apagado, 80);
    v.fuente_musica = "Spotify".into();
    v.equipo = Some(Some(Equipo { version: Version::ESTA, capacidades: CAP_MUSICA_A_PC, android: 0 }));
    let salida = |n| Aparato { id: format!("salida-{n}"), nombre: format!("Altavoces inventados {n}") };
    v.salidas_musica = (1..=7).map(salida).collect();
    v.salida_musica = Some("salida-1".into());
}

fn sin_nadie(v: &mut Vista) {
    (v.conexion, v.mic, v.huella) = (Conexion::Esperando, Mic::Apagado, None);
    (v.conocidos, v.fichas) = (Vec::new(), Default::default());
}

fn con_codigo(v: &mut Vista) {
    sin_nadie(v);
    v.invitacion = Some(("rustwaves1:prueba".into(), Instant::now() + crate::motor::VIGENCIA_QR));
}

fn varios(v: &mut Vista, cuantos: u8) {
    for n in 1..cuantos {
        let otra = Huella([100 + n; 32]);
        v.conocidos.push(otra);
        v.fichas.insert(otra, Ficha { nombre: format!("Celular inventado {n}"), ..Ficha::default() });
    }
}

// ---- La ventana, sin abrirla ----

/// Los ciclos que gasta este hilo: no cuentan lo que espera su turno, pero con
/// los hilos llenos suben, porque cada núcleo se comparte entre dos. Solo se
/// comparan corridas con la misma carga.
#[cfg(windows)]
fn latidos() -> u64 {
    use windows::Win32::System::Threading::GetCurrentThread;
    use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;
    let mut van = 0;
    // SAFETY: es este mismo hilo y la salida es propia.
    let leido = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut van) };
    if leido.is_ok() { van } else { 0 }
}

#[cfg(not(windows))]
fn latidos() -> u64 {
    0
}

/// Los textos medidos que egui guarda ahora para lo que se está dibujando.
fn guardados(ctx: &Context) -> usize {
    ctx.fonts(|f| f.num_galleys_in_cache())
}

/// Lo que costó un cuadro.
#[derive(Clone, Copy)]
struct Toma {
    armar: f64,
    triangulos: f64,
    /// Lo mismo, en miles de ciclos.
    kc_armar: f64,
    kc_triangulos: f64,
    /// Imágenes nuevas para la gráfica, sin contar la hoja de las letras: en «Tus
    /// fuentes», los nombres que se dibujan en este cuadro.
    dibujos: usize,
    /// Textos medidos en este cuadro que no estaban guardados.
    nuevos: usize,
    /// Los que se usan en él, contando los que quedan del anterior.
    textos: usize,
    puntos: usize,
    /// Lo que habría que subir a la gráfica.
    kb: f64,
}

/// El menú del reloj: se dibuja en su propia ventana.
struct Menu {
    id: ViewportId,
    dibuja: Arc<DeferredViewportUiCallback>,
    mide: Vec2,
}

struct Mesa {
    ctx: Context,
    ventana: Ventana,
    vista: Rc<RefCell<Vista>>,
    mezcla: Arc<Mezcla>,
    busqueda: BusquedaDeMentira,
    menu: Option<Menu>,
    escala: f32,
    reloj: f64,
    /// Lo que entra en el cuadro siguiente.
    eventos: Vec<Event>,
    /// Lo que falta para el cuadro que pidió el último.
    falta: Duration,
}

impl Mesa {
    /// Devuelve también lo que tardaron en ponerse las letras. Sin dibujar nada.
    fn nueva(idioma: Idioma, escala: f32, cambiar: &dyn Fn(&mut Vista)) -> (Mesa, f64) {
        let mut vista = Vista {
            conexion: Conexion::Conectado,
            mic: Mic::Encendido,
            huella: Some(PAR),
            conocidos: vec![PAR],
            fichas: [(PAR, Ficha { nombre: "Celular inventado".into(), ya_recibio: true, ..Ficha::default() })].into(),
            cable: true,
            ..Vista::default()
        };
        cambiar(&mut vista);
        let vista = Rc::new(RefCell::new(vista));
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let ctx = Context::default();
        let t = Instant::now();
        letras::poner(&ctx, Letras::default(), Muestra::Nada);
        let letras = ms(t);
        let fuente = DeMentira { vista: vista.clone(), mezcla: mezcla.clone() };
        // No se escribe nada: solo se guarda cuando la persona cambia algo.
        let carpeta = std::env::temp_dir().join("rustwaves-rapidez");
        let ajustes = Ajustes::de_fabrica(idioma);
        let mut ventana = Ventana::con(Box::new(fuente), carpeta, Pestana::Voz, ajustes, true, false);
        ventana.captura = true;
        ventana.revision = Revision::con(Arc::new(SistemaDeMentira { mal: false }));
        ventana.es_usb = |_| false;
        let busqueda = BusquedaDeMentira::default();
        ventana.busqueda = Some(Box::new(busqueda.clone()));
        let (menu, eventos) = (None, Vec::new());
        let falta = Duration::MAX;
        (Mesa { ctx, ventana, vista, mezcla, busqueda, menu, escala, reloj: 0.0, eventos, falta }, letras)
    }

    fn entrada(&mut self, pasa: f64) -> RawInput {
        self.reloj += pasa;
        let (id, mide) = self.menu.as_ref().map_or((ViewportId::ROOT, vec2(TAMANO[0], TAMANO[1])), |m| (m.id, m.mide));
        let mut entrada = RawInput {
            viewport_id: id,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, mide)),
            time: Some(self.reloj),
            events: std::mem::take(&mut self.eventos),
            ..RawInput::default()
        };
        entrada.viewports.entry(id).or_default().native_pixels_per_point = Some(self.escala);
        entrada
    }

    /// Un cuadro entero, `pasa` segundos después del anterior.
    fn cuadro(&mut self, pasa: f64) -> Toma {
        let entrada = self.entrada(pasa);
        let (ventana, menu) = (&mut self.ventana, &self.menu);
        let (mut nuevos, mut textos) = (0, 0);
        let (t, van) = (Instant::now(), latidos());
        let salida = self.ctx.run_ui(entrada, |ui| {
            let habia = guardados(ui.ctx());
            match menu {
                Some(m) => (m.dibuja)(ui),
                None => {
                    ventana.seguir(ui.ctx());
                    ventana.cuadro(ui);
                }
            }
            textos = guardados(ui.ctx());
            nuevos += textos.saturating_sub(habia);
        });
        let (armar, kc_armar) = (ms(t), kilociclos(van));
        let id = self.menu.as_ref().map_or(ViewportId::ROOT, |m| m.id);
        self.falta = salida.viewport_output.get(&id).map_or(Duration::MAX, |v| v.repaint_delay);
        let bytes: usize = salida
            .textures_delta
            .set
            .values()
            .flatten()
            .map(|d| d.image.width() * d.image.height() * d.image.bytes_per_pixel())
            .sum();
        let dibujos = salida.textures_delta.set.keys().filter(|id| **id != TextureId::default()).count();
        // Sin pantalla no hay quien suba nada a la gráfica: se descarta.
        let mut delta = salida.textures_delta;
        delta.clear();
        let (t, van) = (Instant::now(), latidos());
        let hechos = self.ctx.tessellate(salida.shapes, salida.pixels_per_point);
        let (triangulos, kc_triangulos) = (ms(t), kilociclos(van));
        let puntos = hechos.iter().map(|p| if let Primitive::Mesh(m) = &p.primitive { m.vertices.len() } else { 0 });
        let (puntos, kb) = (puntos.sum(), bytes as f64 / 1024.0);
        Toma { armar, triangulos, kc_armar, kc_triangulos, dibujos, nuevos, textos, puntos, kb }
    }

    /// Un cuadro sin nada: en el siguiente ya no queda ningún texto medido. Las
    /// letras ya dibujadas se quedan.
    fn olvidar_textos(&mut self) {
        let entrada = self.entrada(PANTALLA);
        let mut salida = self.ctx.run_ui(entrada, |_| {});
        salida.textures_delta.clear();
    }

    /// Hasta que termina lo que se mueve al entrar.
    fn asentar(&mut self) {
        for _ in 0..16 {
            self.cuadro(0.05);
        }
    }

    /// Toca el centro de ese texto, bajo la barra.
    fn tocar(&mut self, que: &str) {
        let entrada = self.entrada(PANTALLA);
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.cuadro(ui));
        salida.textures_delta.clear();
        let caja = salida.shapes.iter().find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.text() == que && t.pos.y > 48.0 => Some(t.visual_bounding_rect()),
            _ => None,
        });
        let pos = caja.unwrap_or_else(|| panic!("no está «{que}»")).center();
        let boton =
            |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for evento in [Event::PointerMoved(pos), boton(true), boton(false), Event::PointerGone] {
            self.eventos.push(evento);
            self.cuadro(PANTALLA);
        }
    }

    /// «Ver la lista», en la caja de enviar o en la pregunta: dicen lo mismo.
    fn abrir_la_lista(&mut self) {
        self.tocar(if self.ventana.ajustes.idioma == Idioma::Es { "Ver la lista" } else { "See the list" });
    }

    /// Escribe en ese campo.
    fn escribir(&mut self, id: &str, que: &str) {
        self.ctx.memory_mut(|m| m.request_focus(Id::unique(id)));
        self.cuadro(PANTALLA);
        self.eventos.push(Event::Text(que.into()));
        self.cuadro(PANTALLA);
    }

    fn mirar(&mut self, hojas: &[Hoja]) {
        self.ventana.pila = Pila::con(&hojas.iter().map(|&h| Pagina::Ajustes(h)).collect::<Vec<_>>());
    }

    /// Abre el menú del reloj sin que llegue a verse: solo se dibuja si halla su
    /// ventana, así que se le deja una escondida, y se quita antes de que la
    /// destape y le dé el teclado.
    fn con_menu(&mut self) {
        self.ctx.set_embed_viewports(false);
        let lugar = Lugar { en: (900, 700), area: [0, 0, 1000, 700], escala: self.escala };
        self.ventana.abrir_menu(&self.ctx.clone(), lugar);
        let entrada = self.entrada(PANTALLA);
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.mostrar_menu(ui.ctx()));
        salida.textures_delta.clear();
        let (id, suya) =
            salida.viewport_output.into_iter().find(|(id, _)| *id != ViewportId::ROOT).expect("sin menú");
        let mide = suya.builder.inner_size.expect("sin tamaño");
        self.menu = Some(Menu { id, dibuja: suya.viewport_ui_cb.expect("sin dibujo"), mide });
        #[cfg(windows)]
        {
            use windows::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_DISABLED, WS_POPUP,
            };
            use windows::core::{HSTRING, w};
            let titulo = HSTRING::from(suya.builder.title.expect("sin título"));
            // SAFETY: una ventana vacía de este hilo, sin `WS_VISIBLE`: nunca se
            // ve ni toma el teclado, y se destruye tres líneas después.
            let falsa = unsafe {
                let (clase, estilo) = (w!("STATIC"), WS_POPUP | WS_DISABLED);
                CreateWindowExW(WINDOW_EX_STYLE(0), clase, &titulo, estilo, 0, 0, 1, 1, None, None, None, None)
            }
            .expect("sin ventana escondida");
            self.cuadro(PANTALLA);
            // SAFETY: es la de arriba.
            unsafe { DestroyWindow(falsa) }.expect("no se quitó la ventana escondida");
        }
        self.asentar();
    }
}

fn ms(desde: Instant) -> f64 {
    desde.elapsed().as_secs_f64() * 1000.0
}

/// Los de este hilo desde esa cuenta, en miles.
fn kilociclos(desde: u64) -> f64 {
    (latidos() - desde) as f64 / 1000.0
}

// ---- Lo que cambia ----

/// Cómo se llama lo que cambia, cada cuánto se dibuja y qué hace.
type Mueve = (&'static str, f64, fn(&mut Mesa, usize));

/// Habla: una onda de tres tonos que sube y baja.
const VOZ_SUENA: Mueve = ("la onda", SUENA, |m, k| {
    let trama: Vec<f32> = (0..1584)
        .map(|i| {
            let t = (k * 1584 + i) as f32 / 48_000.0;
            let fuerza = 0.25 + 0.2 * (t * 9.0).sin();
            fuerza * ((t * 1100.0).sin() + 0.5 * (t * 4300.0).sin() + 0.2 * (t * 19_000.0).sin())
        })
        .collect();
    cerrojo(&m.mezcla.muestras).anotar(&trama, 48_000);
    m.ventana.avanzado = Instant::now().checked_sub(CUADRO).expect("recién encendida");
});

/// Suena la música, la que sale o la que llega.
const MUSICA_SUENA: Mueve = ("la onda", SUENA, |m, k| {
    let onda = |n: usize| [0.0, 1.0, 2.0].map(|b: f32| 0.5 + 0.4 * (k as f32 * 0.7 + b + n as f32).sin());
    let apps: Vec<_> = (0..8).map(|n| (n, onda(n.into()))).collect();
    m.mezcla.anotar_ondas(onda(0), [0.3, 0.5, 0.7], &apps);
    let niveles: Vec<_> = apps.iter().map(|(n, o)| (*n, o[0])).collect();
    m.mezcla.publicar_niveles(&niveles);
});

/// Se vuelve a entrar en la página: aparece poco a poco, con su título.
const ENTRA: Mueve = ("al entrar", PANTALLA, |m, k| {
    if k.is_multiple_of(14) {
        m.ventana.transito = Transito::default();
    }
});

/// El ratón cruza la ventana: lo que pisa se aclara.
const RATON: Mueve = ("el raton", PANTALLA, |m, k| {
    let (ancho, alto) = m.menu.as_ref().map_or((TAMANO[0], TAMANO[1]), |m| (m.mide.x, m.mide.y));
    let en = pos2((k * 83 % 97) as f32 / 97.0 * ancho, (k * 37 % 89) as f32 / 89.0 * alto);
    m.eventos.push(Event::PointerMoved(en));
});

/// Tantas muescas de la rueda, hacia abajo las negativas.
fn girar(m: &mut Mesa, muescas: f32) {
    m.eventos.push(Event::PointerMoved(pos2(200.0, 300.0)));
    m.eventos.push(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, muescas),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
}

/// El caso extremo: 180 muescas por segundo, que ninguna mano da.
const RUEDA: Mueve = ("rueda a fondo", PANTALLA, |m, k| girar(m, if k % 48 < 24 { -3.0 } else { 3.0 }));

/// Los cuadros entre muesca y muesca con la rueda normal.
const ENTRE_MUESCAS: usize = 8;

/// Una mano: 7,5 muescas por segundo, siempre hacia abajo.
const RUEDA_NORMAL: Mueve = ("rueda normal", PANTALLA, |m, k| {
    if k.is_multiple_of(ENTRE_MUESCAS) {
        girar(m, -1.0);
    }
});

/// Los que hacen falta para que esa mano llegue al final de «Tus fuentes», sin los
/// que ya se dieron antes de medir. Dos fuentes por fila, de 52 puntos; una
/// muesca son 40.
fn hasta_la_ultima(veces: usize) -> usize {
    let alto = letras::instaladas().len().div_ceil(2) * 52;
    let muescas = alto.saturating_sub(224 + 8).div_ceil(40);
    (muescas * ENTRE_MUESCAS).saturating_sub(ANTES).max(veces)
}

/// La rueda sobre la lista de celulares, a la derecha.
const RUEDA_AL_LADO: Mueve = ("rueda a fondo", PANTALLA, |m, k| {
    (RUEDA.2)(m, k);
    let ultimo = m.eventos.len() - 2;
    m.eventos[ultimo] = Event::PointerMoved(pos2(600.0, 120.0));
});

/// Los segundos para contestar.
const CUENTA: Mueve = ("el contador", PANTALLA, |m, k| {
    if let Some(e) = &mut m.vista.borrow_mut().envio.envio {
        e.para_contestar = Some(Duration::from_millis(59_300 - (k as u64 % 59) * 1000));
    }
});

const AVANZA: Mueve = ("el contador", PANTALLA, |m, k| {
    if let Some(e) = &mut m.vista.borrow_mut().envio.envio {
        e.envio.van = k as u64 % 100;
    }
});

const BAJA: Mueve = ("el contador", PANTALLA, |m, k| {
    m.busqueda.0.borrow_mut().cambio = Cambio::Bajando { van: k as u64 % 43 * 100_000, total: 4_300_000 };
});

const VENCE: Mueve = ("el contador", PANTALLA, |m, k| {
    if let Some((_, vence)) = &mut m.vista.borrow_mut().invitacion {
        *vence = Instant::now() + Duration::from_millis(59_500 - (k as u64 % 59) * 1000);
    }
});

const TIEMPO: Mueve = ("el contador", PANTALLA, |m, k| cancion(&mut m.vista.borrow_mut(), false, k as u32 % 190 * 1000));

// ---- Las páginas ----

struct Caso {
    parte: &'static str,
    nombre: &'static str,
    cambia: Mueve,
    vista: Box<dyn Fn(&mut Vista)>,
    /// Antes del primer cuadro, y ya asentada.
    antes: Box<dyn Fn(&mut Mesa)>,
    luego: Box<dyn Fn(&mut Mesa)>,
    /// Los cuadros que se miden mientras cambia, según las veces pedidas.
    cuantos: fn(usize) -> usize,
}

#[derive(Default)]
struct Casos(Vec<Caso>);

impl Casos {
    fn mas(
        &mut self,
        parte: &'static str,
        nombre: &'static str,
        cambia: Mueve,
        vista: impl Fn(&mut Vista) + 'static,
        antes: impl Fn(&mut Mesa) + 'static,
    ) -> &mut Caso {
        let (vista, antes) = (Box::new(vista), Box::new(antes));
        self.0.push(Caso { parte, nombre, cambia, vista, antes, luego: Box::new(|_| {}), cuantos: |veces| veces });
        self.0.last_mut().expect("recién puesto")
    }
}

/// Una pestaña de las de arriba.
fn en(pestana: Pestana) -> impl Fn(&mut Mesa) {
    move |m| m.ventana.pestana = pestana
}

fn apps(m: &mut Mesa, cuantas: u16) {
    m.ventana.pestana = Pestana::Parlante;
    m.mezcla.elegir(true, &[0]);
    let app = |id| (App { id, elegida: id == 0, nombre: format!("Programa inventado {id}") }, 0.5);
    m.mezcla.publicar_apps((0..cuantas).map(app).collect(), Vec::new());
}

fn del_celular(m: &mut Mesa) {
    (m.ventana.pestana, m.ventana.del_celular) = (Pestana::Parlante, true);
    m.mezcla.fijar_llega_musica(true);
}

fn microfono(c: &mut Casos) {
    let p = "microfono";
    c.mas(p, "sin celular", RATON, sin_nadie, |_| {});
    c.mas(p, "celular perdido", RATON, |v| (v.conexion, v.mic) = (Conexion::Perdida, Mic::Apagado), |_| {});
    c.mas(p, "conectado, apagado", RATON, |v| v.mic = Mic::Apagado, |_| {});
    c.mas(p, "hablando", VOZ_SUENA, |_| {}, |_| {});
    c.mas(p, "escucharme", VOZ_SUENA, |_| {}, |m| m.mezcla.fijar_modo(Modo::Prueba));
    c.mas(p, "en silencio", RATON, |_| {}, |m| m.mezcla.fijar_modo(Modo::Silenciado));
    c.mas(p, "en una llamada", RATON, |v| v.mic = Mic::Llamada, |_| {});
    c.mas(p, "sin red", RATON, |v| (sin_nadie(v), v.sin_red = true).1, |_| {});
    c.mas(p, "sin el cable", RATON, |v| v.cable = false, |m| m.ventana.avisado_cable = true);
    c.mas(p, "con la tira de la musica", TIEMPO, |v| cancion(v, false, 50_000), |_| {});
    let enviando = |v: &mut Vista| v.envio.envio = Some(envio(true, Fase::Pasando(0), fotos(3)));
    c.mas(p, "hablando y enviando", VOZ_SUENA, enviando, |_| {});
}

fn parlante(c: &mut Casos) {
    let p = "parlante";
    let suena = |v: &mut Vista| (v.mic, v.parlante, v.oido) = (Mic::Apagado, true, true);
    c.mas(p, "sin celular", RATON, sin_nadie, en(Pestana::Parlante));
    c.mas(p, "conectado, apagado", RATON, |v| v.mic = Mic::Apagado, en(Pestana::Parlante));
    c.mas(p, "suena la PC", MUSICA_SUENA, suena, en(Pestana::Parlante));
    c.mas(p, "por app, 1", MUSICA_SUENA, suena, |m| apps(m, 1));
    c.mas(p, "por app, 8", MUSICA_SUENA, suena, |m| apps(m, 8));
    c.mas(p, "por app, 8 con la rueda", RUEDA, suena, |m| apps(m, 8));
    // Los iconos salen de programas de Windows: se leen, no se abren.
    #[cfg(windows)]
    c.mas(p, "por app, 4 con su icono", MUSICA_SUENA, suena, |m| {
        apps(m, 4);
        let suyos = ["explorer.exe", "notepad.exe", "regedit.exe", "write.exe"];
        let rutas = suyos.iter().zip(0..).map(|(que, n)| (n, format!("C:\\Windows\\{que}")));
        m.mezcla.publicar_rutas(rutas.collect());
    });
    c.mas(p, "suena el celular", MUSICA_SUENA, llegando, del_celular);
    c.mas(p, "suena el celular, 7 salidas", MUSICA_SUENA, llegando, |m| {
        del_celular(m);
        (m.ventana.eligiendo_salida, m.ventana.lista_nueva) = (true, true);
    });
    let negada = |v: &mut Vista| (llegando(v), v.llegada = Llegada::Negada("Netflix".into())).1;
    c.mas(p, "una app no se deja", MUSICA_SUENA, negada, del_celular);
    c.mas(p, "ficha de la cancion", TIEMPO, |v| cancion(v, false, 50_000), en(Pestana::Parlante));
    c.mas(p, "ficha con ondas", MUSICA_SUENA, |v| cancion(v, true, 50_000), |m| {
        m.ventana.pestana = Pestana::Parlante;
        m.mezcla.fijar_llega_musica(true);
    });
}

fn senal(c: &mut Casos) {
    let p = "senal";
    c.mas(p, "sin celular", RATON, sin_nadie, en(Pestana::Senal));
    c.mas(p, "conectado, apagado", RATON, |v| v.mic = Mic::Apagado, en(Pestana::Senal));
    c.mas(p, "hablando", VOZ_SUENA, |_| {}, en(Pestana::Senal));
}

fn celulares(c: &mut Casos) {
    let p = "celulares";
    let ahi = |m: &mut Mesa| m.ventana.sitio = Sitio::Celulares;
    c.mas(p, "ninguno", RATON, sin_nadie, ahi);
    c.mas(p, "1, apagado", RATON, |v| v.mic = Mic::Apagado, ahi);
    c.mas(p, "1, hablando", VOZ_SUENA, |_| {}, ahi);
    c.mas(p, "20, apagado", RATON, |v| (varios(v, 20), v.mic = Mic::Apagado).1, ahi);
    c.mas(p, "20, hablando", VOZ_SUENA, |v| varios(v, 20), ahi);
    c.mas(p, "20, con la rueda", RUEDA_AL_LADO, |v| (varios(v, 20), v.mic = Mic::Apagado).1, ahi);
    let con_aparatos = |v: &mut Vista| {
        let uno = |aparato, que: &str| Bateria { aparato, nombre: que.into(), ..Bateria::propia(86, false) };
        v.aparatos = vec![uno(Unido::Audifonos, "Audifonos"), uno(Unido::Reloj, "Reloj")];
        v.aparatos.extend([uno(Unido::Mouse, "Mouse"), uno(Unido::Lapiz, "Lapiz")]);
        (v.mic, v.bateria) = (Mic::Apagado, Some((64, true)));
        v.usado = Some((Clase::Bluetooth, false, "Audifonos".into()));
    };
    c.mas(p, "1 con cuatro aparatos", RATON, con_aparatos, ahi);
    c.mas(p, "cambiar el nombre", RATON, |v| v.mic = Mic::Apagado, |m| {
        (m.ventana.sitio, m.ventana.tarjeta) = (Sitio::Celulares, Tarjeta::Nombre("Otro nombre".into()));
    });
    c.mas(p, "olvidar", RATON, |v| v.mic = Mic::Apagado, |m| {
        (m.ventana.sitio, m.ventana.tarjeta) = (Sitio::Celulares, Tarjeta::Olvidar(Instant::now()));
    });
}

fn enviar_y_recibir(c: &mut Casos) {
    let p = "enviar";
    let apagado = |v: &mut Vista| v.mic = Mic::Apagado;
    c.mas(p, "caja de enviar", RATON, apagado, |_| {}).luego = Box::new(|m| m.ventana.abrir_enviar());
    c.mas(p, "confirmar 3", RATON, con_lista(fotos(3)), |_| {});
    c.mas(p, "confirmar 100", RATON, con_lista(fotos(100)), |_| {});
    c.mas(p, "confirmar 100, la lista", RUEDA, con_lista(fotos(100)), |_| {}).luego = Box::new(Mesa::abrir_la_lista);
    let clave = Oferta::Texto { texto: "muestra-sin-valor".into(), privado: true };
    c.mas(p, "confirmar una clave", RATON, con_lista(clave), |_| {});
    for (nombre, sale, fase, cambia) in [
        ("esperando que acepten", true, Fase::Esperando, RATON),
        ("enviando", true, Fase::Pasando(0), AVANZA),
        ("recibiendo", false, Fase::Pasando(2), AVANZA),
        ("ya llego", false, Fase::Fin(Final::Listo), RATON),
    ] {
        c.mas(p, nombre, cambia, con_envio(sale, fase, fotos(3)), |_| {});
    }
    let espera = |v: &mut Vista| {
        (v.mic, v.conexion) = (Mic::Apagado, Conexion::Esperando);
        v.envio.espera = Some(EnEspera { par: PAR, vencido: false, conectado: false });
    };
    c.mas(p, "esperando al celular", RATON, espera, |_| {});
    c.mas(p, "cerrar a medias", RATON, con_envio(true, Fase::Pasando(0), fotos(3)), |_| {}).luego =
        Box::new(|m| assert!(m.ventana.pregunta_al_cerrar()));
}

fn pregunta(c: &mut Casos) {
    let p = "pregunta";
    let llegan = |cuantas| con_envio(false, Fase::Preguntando, fotos(cuantas));
    c.mas(p, "3 archivos", CUENTA, llegan(3), |_| {});
    c.mas(p, "100 archivos", CUENTA, llegan(100), |_| {});
    // Con la voz sonando se redibuja 30 veces por segundo, y la caja entera con ella.
    let hablando = move |v: &mut Vista| (llegan(100)(v), v.mic = Mic::Encendido).1;
    c.mas(p, "100 archivos, hablando", VOZ_SUENA, hablando, |_| {});
    for (nombre, cambia) in [("100 archivos, la lista", CUENTA), ("100 archivos, la rueda", RUEDA)] {
        c.mas(p, nombre, cambia, llegan(100), |_| {}).luego = Box::new(|m| {
            // Recién salida no hace caso.
            m.asentar();
            m.asentar();
            m.abrir_la_lista();
        });
    }
    let programa = Oferta::Archivos(vec![Suyo { nombre: "ajustes.exe".into(), tamano: 1_000_000 }]);
    c.mas(p, "un programa", CUENTA, con_envio(false, Fase::Preguntando, programa), |_| {});
    let enlace = Oferta::Enlace("https://ejemplo.pe/una/pagina?inventada=1".into());
    c.mas(p, "un enlace", RATON, con_envio(false, Fase::ALaVista, enlace), |_| {});
    let texto = Oferta::Texto { texto: "Un texto inventado de varias palabras. ".repeat(40), privado: false };
    c.mas(p, "un texto largo", RATON, con_envio(false, Fase::ALaVista, texto), |_| {});
}

fn ajustes(c: &mut Casos) {
    let p = "ajustes";
    for (nombre, hoja) in [
        ("portada", Hoja::Portada),
        ("voz", Hoja::Voz),
        ("ruido", Hoja::Ruido),
        ("ajuste fino", Hoja::Fino),
        ("efectos", Hoja::Efectos),
        ("conexion", Hoja::Conexion),
        ("ventana", Hoja::Ventana),
        ("atajo", Hoja::Atajo),
    ] {
        let camino = if hoja == Hoja::Portada { vec![hoja] } else { vec![Hoja::Portada, hoja] };
        c.mas(p, nombre, ENTRA, |v| v.mic = Mic::Apagado, move |m| m.mirar(&camino));
    }
    c.mas(p, "portada, hablando", VOZ_SUENA, |_| {}, |m| m.mirar(&[Hoja::Portada]));
    c.mas(p, "voz, hablando", VOZ_SUENA, |_| {}, |m| m.mirar(&[Hoja::Portada, Hoja::Voz]));
    c.mas(p, "ruido, hablando", VOZ_SUENA, |_| {}, |m| m.mirar(&[Hoja::Portada, Hoja::Ruido]));
    c.mas(p, "portada, el raton", RATON, |v| v.mic = Mic::Apagado, |m| m.mirar(&[Hoja::Portada]));
}

fn hojas_de_letras(c: &mut Casos) {
    let p = "letras";
    let apagado = |v: &mut Vista| v.mic = Mic::Apagado;
    const OTRA: [Hoja; 4] = [Hoja::Portada, Hoja::Letras, Hoja::Partes, Hoja::OtraFuente];
    c.mas(p, "letras", ENTRA, apagado, |m| m.mirar(&OTRA[..2]));
    c.mas(p, "por partes", ENTRA, apagado, |m| m.mirar(&OTRA[..3]));
    c.mas(p, "tus fuentes, todas", ENTRA, apagado, |m| m.mirar(&OTRA));
    c.mas(p, "tus fuentes, rueda a fondo", RUEDA, apagado, |m| m.mirar(&OTRA));
    let normal = c.mas(p, "tus fuentes, rueda normal", RUEDA_NORMAL, apagado, |m| m.mirar(&OTRA));
    normal.cuantos = hasta_la_ultima;
    // Se abre por la elegida, que va casi al final: antes, a la primera.
    normal.luego = Box::new(|m| {
        girar(m, 1000.0);
        m.asentar();
        m.asentar();
    });
    c.mas(p, "tus fuentes, queda 1", ENTRA, apagado, |m| m.mirar(&OTRA)).luego = Box::new(|m| {
        let todas: Vec<String> = letras::instaladas().iter().map(|n| n.to_lowercase()).collect();
        let sola = todas.iter().find(|n| n.len() < 40 && todas.iter().filter(|o| o.contains(n.as_str())).count() == 1);
        m.escribir("busca-fuente", sola.expect("ninguna fuente"));
    });
}

fn ayuda(c: &mut Casos) {
    let p = "ayuda";
    for (nombre, tema) in [
        ("guia, microfono", Tema::Microfono),
        ("guia, oir la PC", Tema::Parlante { del_celular: false }),
        ("guia, oir el celular", Tema::Parlante { del_celular: true }),
        ("guia, los dos", Tema::Dos),
    ] {
        c.mas(p, nombre, ENTRA, |v| v.mic = Mic::Apagado, move |m| {
            m.ventana.pila = Pila::con(&[Pagina::Guia]);
            m.ventana.guia.elegir_tema(tema);
        });
    }
    c.mas(p, "guia, hablando", VOZ_SUENA, |_| {}, |m| m.ventana.pila = Pila::con(&[Pagina::Guia]));
    c.mas(p, "emparejar", VENCE, con_codigo, |_| {});
    c.mas(p, "emparejar, no conecta", RATON, con_codigo, |m| m.ventana.no_conecta = true);
    let conecta = |mal| {
        move |m: &mut Mesa| {
            m.ventana.revision = Revision::con(Arc::new(SistemaDeMentira { mal }));
            m.ventana.pila = Pila::con(&[Pagina::Guia, Pagina::Conecta]);
        }
    };
    let lejos = |v: &mut Vista| (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
    c.mas(p, "no conecta, todo bien", ENTRA, lejos, conecta(false));
    let ocupado = |v: &mut Vista| {
        (v.conexion, v.mic, v.cable, v.ocupado) = (Conexion::Esperando, Mic::Apagado, false, Some(Ocupante::Copia(7)));
    };
    c.mas(p, "no conecta, todo mal", ENTRA, ocupado, conecta(true));
    let cable = |usb: fn(IpAddr) -> bool| {
        move |m: &mut Mesa| {
            m.ventana.es_usb = usb;
            m.ventana.pila = Pila::con(&[Pagina::Guia, Pagina::Conecta, Pagina::Cable]);
        }
    };
    let en_red = |v: &mut Vista| {
        (v.conexion, v.mic, v.direccion) = (Conexion::Esperando, Mic::Apagado, "10.0.0.2:47800".parse().ok());
    };
    c.mas(p, "por cable, sin el", ENTRA, en_red, cable(|_| false));
    let codigo = |v: &mut Vista| (con_codigo(v), v.direccion = "10.0.0.2:47800".parse().ok()).1;
    c.mas(p, "por cable, con codigo", VENCE, codigo, cable(|_| true));
    let acerca = |m: &mut Mesa| m.ventana.pila = Pila::con(&[Pagina::Guia, Pagina::Acerca]);
    c.mas(p, "acerca, al dia", ENTRA, |v| v.mic = Mic::Apagado, move |m| {
        m.busqueda.0.borrow_mut().aviso = Some(Aviso::AlDia);
        acerca(m);
    });
    c.mas(p, "acerca, hay una nueva", ENTRA, |v| v.mic = Mic::Apagado, move |m| {
        una_nueva(&mut m.busqueda.0.borrow_mut());
        acerca(m);
    });
    c.mas(p, "acerca, bajando", BAJA, |v| v.mic = Mic::Apagado, move |m| {
        una_nueva(&mut m.busqueda.0.borrow_mut());
        (BAJA.2)(m, 26);
        acerca(m);
    });
}

fn menu_del_reloj(c: &mut Casos) {
    let p = "menu";
    c.mas(p, "sin celular", RATON, sin_nadie, |_| {});
    c.mas(p, "hablando", RATON, |_| {}, |_| {});
    c.mas(p, "con la cancion", RATON, |v| cancion(v, false, 50_000), |_| {});
    c.mas(p, "con la cancion y ondas", MUSICA_SUENA, |v| cancion(v, true, 50_000), |m| {
        m.mezcla.fijar_llega_musica(true);
    });
    for caso in c.0.iter_mut().filter(|c| c.parte == p) {
        caso.luego = Box::new(Mesa::con_menu);
    }
}

fn casos() -> Vec<Caso> {
    let mut c = Casos::default();
    for poner in
        [microfono, parlante, senal, celulares, enviar_y_recibir, pregunta, ajustes, hojas_de_letras, ayuda, menu_del_reloj]
    {
        poner(&mut c);
    }
    c.0
}

// ---- La medida ----

/// La mitad de las veces, el 95 % y el peor.
fn tres(v: impl Iterator<Item = f64>) -> [f64; 3] {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 { [f64::NAN; 3] } else { [v[(n - 1) / 2], v[(n * 95).div_ceil(100) - 1], v[n - 1]] }
}

/// Las fases de cada página, en el orden de las columnas.
const FASES: [&str; 4] = ["estreno", "primera", "siguiente", "cambia"];

/// Los cuadros por segundo que pide la página si nadie la toca y nada cambia, y
/// quién los pide. El tiempo se simula: no se espera de verdad.
fn quieta(m: &mut Mesa, quien: &mut BTreeMap<String, usize>) -> f64 {
    // Lo que se está buscando en otro hilo ya contestó.
    std::thread::sleep(Duration::from_millis(60));
    // La onda que quedaba se termina de limpiar.
    for _ in 0..60 {
        m.ventana.avanzado = Instant::now().checked_sub(CUADRO).expect("recién encendida");
        m.cuadro(0.05);
    }
    let (empieza, mut cuadros) = (m.reloj, 0);
    let contesta = m.vista.borrow().envio.envio.as_ref().and_then(|e| e.para_contestar);
    while m.reloj - empieza < QUIETA {
        let pasa = m.falta.as_secs_f64().max(PANTALLA);
        if m.reloj - empieza + pasa > QUIETA {
            break;
        }
        // El plazo corre como en el motor.
        if let (Some(queda), Some(e)) = (contesta, &mut m.vista.borrow_mut().envio.envio) {
            e.para_contestar = Some(queda.saturating_sub(Duration::from_secs_f64(m.reloj - empieza + pasa)));
        }
        m.cuadro(pasa);
        cuadros += 1;
        for causa in m.ctx.repaint_causes() {
            let archivo = causa.file.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
            *quien.entry(format!("{archivo}:{}", causa.line)).or_default() += 1;
        }
    }
    f64::from(cuadros) / QUIETA
}

#[test]
#[ignore = "mide: se corre sola y en la versión final, con laboratorio\\medir\\paginas.ps1"]
fn paginas() {
    let de = |que: &str| std::env::var(que).ok();
    let parte = de("RW_PARTE").unwrap_or_default();
    let veces: usize = de("RW_VECES").and_then(|v| v.parse().ok()).unwrap_or(24);
    // Con carga los ms cuentan también la espera del turno: se enseñan los ciclos.
    let en_ciclos = de("RW_CICLOS").is_some();
    // Cuál de los dos medidores es, y en qué vuelta.
    let quien_mide = de("RW_QUIEN").unwrap_or_else(|| "unico;1".into());
    let mut crudo = String::new();
    let mut resumen = String::new();
    let suyos: Vec<Caso> = casos().into_iter().filter(|c| parte.is_empty() || c.parte == parte).collect();
    assert!(!suyos.is_empty(), "no hay parte «{parte}»");
    // La primera vez que se leen las fuentes es del arranque, no de una página.
    let t = Instant::now();
    let fuentes = letras::instaladas().len();
    let primera = ms(t);
    let t = Instant::now();
    letras::instaladas();
    println!(
        "RustWaves {} · {parte} · {} paginas x 2 idiomas x 2 escalas x {veces} veces · fuentes instaladas: {fuentes} \
         (listarlas: {primera:.1} ms, y otra vez {:.1}) · animaciones de Windows: {}",
        Version::ESTA,
        suyos.len(),
        ms(t),
        if plataforma::animaciones() { "si" } else { "no" },
    );
    let mut poner = Vec::new();
    println!(
        "{:<27}|{:^20}|{:^20}|{:^20}|{:^20}|{:^20}|{:^15}|{:>6}",
        if en_ciclos { "Mciclos: mitad, 95 %, peor" } else { "ms: mitad, 95 % y peor" }, "estreno", "primera", "siguiente", "cambia", "triangulos", "textos nuevos", "quieta"
    );
    for caso in &suyos {
        let mut tomas: Vec<(usize, Toma)> = Vec::new();
        let (mut por_segundo, mut quien) = (0.0, BTreeMap::new());
        for idioma in IDIOMAS {
            for escala in ESCALAS {
                let (mut m, letras) = Mesa::nueva(idioma, escala, &*caso.vista);
                poner.push(letras);
                (caso.antes)(&mut m);
                let mut suyas = Vec::new();
                // Con algo que abrir (`luego`: el menú, las listas) es el de lo que hay
                // debajo.
                suyas.push((0, m.cuadro(PANTALLA)));
                m.asentar();
                (caso.luego)(&mut m);
                let (_, cada, mover) = caso.cambia;
                // Con la onda ya llena, y el dibujo como si llevara un rato.
                for k in 0..ANTES {
                    mover(&mut m, k);
                    m.cuadro(cada);
                }
                for _ in 0..veces {
                    m.olvidar_textos();
                    suyas.push((1, m.cuadro(PANTALLA)));
                }
                m.asentar();
                for _ in 0..veces {
                    suyas.push((2, m.cuadro(PANTALLA)));
                }
                for k in 0..(caso.cuantos)(veces) {
                    mover(&mut m, ANTES + k);
                    suyas.push((3, m.cuadro(cada)));
                }
                for (n, (fase, t)) in suyas.iter().enumerate() {
                    let _ = writeln!(
                        crudo,
                        "{quien_mide};{};{};{idioma:?};{:.0};{};{n};{:.4};{:.4};{:.1};{:.1};{};{};{};{};{:.1}",
                        caso.parte,
                        caso.nombre,
                        escala * 100.0,
                        FASES[*fase],
                        t.armar,
                        t.triangulos,
                        t.kc_armar,
                        t.kc_triangulos,
                        t.dibujos,
                        t.nuevos,
                        t.textos,
                        t.puntos,
                        t.kb
                    );
                }
                tomas.extend(suyas);
                if idioma == Idioma::Es && escala == 1.0 {
                    por_segundo = quieta(&mut m, &mut quien);
                }
            }
        }
        let de_fase = |f: usize| tomas.iter().filter(move |(g, _)| *g == f).map(|(_, t)| *t);
        // Las cuatro fases y los triángulos, en ms o en miles de ciclos.
        let columnas = |armar: fn(&Toma) -> f64, triangulos: fn(&Toma) -> f64| -> Vec<[f64; 3]> {
            let fases = (0..4).map(|f| tres(de_fase(f).map(|t| armar(&t))));
            fases.chain([tres(de_fase(2).chain(de_fase(3)).map(|t| triangulos(&t)))]).collect()
        };
        let en_ms = columnas(|t| t.armar, |t| t.triangulos);
        let en_kc = columnas(|t| t.kc_armar, |t| t.kc_triangulos);
        // Los que tuvieron que dibujar algo nuevo, aparte.
        let con = || de_fase(3).filter(|t| t.dibujos > 0);
        let (dibujan, cambian) = (con().count(), de_fase(3).count());
        let (con_ms, con_kc) = (tres(con().map(|t| t.armar)), tres(con().map(|t| t.kc_armar)));
        let fila = |ms: [f64; 3], kc: [f64; 3]| {
            let v = if en_ciclos { kc.map(|n| n / 1000.0) } else { ms };
            format!("{:>5.2} {:>6.2} {:>6.2} ", v[0], v[1], v[2])
        };
        let nuevos: Vec<[f64; 3]> = (1..4).map(|f| tres(de_fase(f).map(|t| t.nuevos as f64))).collect();
        println!(
            "{:<27}|{}|{:>4} {:>4} {:>4} |{por_segundo:>6.1}",
            caso.nombre,
            en_ms.iter().zip(&en_kc).map(|(ms, kc)| fila(*ms, *kc)).collect::<Vec<_>>().join("|"),
            nuevos[0][0],
            nuevos[1][0],
            nuevos[2][0],
        );
        if dibujan > 0 {
            let sin = || de_fase(3).filter(|t| t.dibujos == 0);
            let cuantos: usize = con().map(|t| t.dibujos).sum();
            println!(
                "    de esos «cambia», {dibujan} de {cambian} cuadros dibujan algo nuevo ({cuantos} en total): {}\
                 · los demas: {}",
                fila(con_ms, con_kc),
                if dibujan == cambian {
                    "ninguno".into()
                } else {
                    fila(tres(sin().map(|t| t.armar)), tres(sin().map(|t| t.kc_armar)))
                },
            );
        }
        let mut suyos: Vec<_> = quien.into_iter().collect();
        suyos.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let causas = suyos.iter().take(3).map(|(q, n)| format!("{q} x{n}")).collect::<Vec<_>>().join(", ");
        let puntos = tres(de_fase(3).map(|t| t.puntos as f64))[0];
        let kb = tres(de_fase(3).map(|t| t.kb))[2];
        // Lo que no hubo se deja en blanco.
        let numero = |n: &f64| if n.is_nan() { String::new() } else { format!("{n:.4}") };
        let numeros = |v: &[[f64; 3]]| v.iter().flatten().map(numero).collect::<Vec<_>>().join(";");
        let _ = writeln!(
            resumen,
            "{quien_mide};{};{};{};{};{};{cambian};{dibujan};{};{};{};{};{puntos:.0};{kb:.1};{por_segundo:.1};{causas}",
            caso.parte,
            caso.nombre,
            caso.cambia.0,
            numeros(&en_ms),
            numeros(&en_kc),
            numeros(&[con_ms, con_kc]),
            nuevos[0][0],
            nuevos[1][0],
            nuevos[2][0],
        );
    }
    let [mitad, casi, peor] = tres(poner.into_iter());
    println!("Leer y preparar las letras, una vez por arranque: {mitad:.1} · {casi:.1} · {peor:.1} ms");
    if let Some(donde) = de("RW_SALE") {
        for (que, texto) in [("crudo", crudo), ("resumen", resumen)] {
            let ruta = format!("{donde}-{que}.csv");
            let mut archivo = std::fs::OpenOptions::new().append(true).create(true).open(&ruta).expect("no se abre");
            archivo.write_all(texto.as_bytes()).expect("no se escribe");
        }
    }
}

/// La carga, en un proceso aparte: `RW_CARGA` hilos que solo calculan. Muere sola
/// a los `RW_SEGUNDOS`, nunca más de 60, aunque se corte quien la pidió.
#[test]
#[ignore = "llena el procesador: solo desde laboratorio\\medir\\paginas.ps1 -Carga"]
fn carga() {
    let de = |que: &str| std::env::var(que).ok().and_then(|v| v.parse::<u64>().ok());
    let (Some(hilos), Some(segundos)) = (de("RW_CARGA"), de("RW_SEGUNDOS")) else { return };
    let hasta = Instant::now() + Duration::from_secs(segundos.min(60));
    let calcula = move || {
        let mut x = 1u64;
        while Instant::now() < hasta {
            for _ in 0..100_000 {
                x = std::hint::black_box(x.wrapping_mul(0x5DEE_CE66D).wrapping_add(11));
            }
        }
    };
    let todos: Vec<_> = (0..hilos.min(64)).map(|_| std::thread::spawn(calcula)).collect();
    todos.into_iter().for_each(|h| drop(h.join()));
}
