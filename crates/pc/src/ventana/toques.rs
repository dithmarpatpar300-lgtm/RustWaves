//! La ventana tocada de verdad, sin abrirla: cada botón manda lo que dice.

use std::cell::{Cell, RefCell};
use std::net::IpAddr;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use eframe::egui::{
    Context, Event, Id, Key, Modifiers,MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape,
    TouchPhase, ViewportEvent, ViewportId, pos2, vec2,
};
use enlace::aparatos::{Aparato as Unido, Bateria, Estuche, Falta};
use enlace::control::{Control, Medio, Mira};
use enlace::estado::{App, CAP_MI_MUSICA, CAP_MUSICA_A_PC, Clase, Equipo};
use enlace::identidad::Identidad;
use enlace::sesion::Corte;
use enlace::voz::{
    self, Acople, Agudos, Calidad, Captura, Efecto, Graves, Perfil, Respuesta, Voz as AjustesVoz,
};
use novedad::{Archivo, Aviso, Novedad, Version};

mod enviar;
mod numero;
mod recibir;
mod teclas;

use super::pasos::{Cual, Tema};
use super::textos::Idioma;
use super::*;
use crate::actualizar::{Busqueda, Cambio, Copia};
use crate::atajo::{self, Cartel};
use crate::fichas::Ficha;
use crate::Aparato;
use crate::conecta::{Categoria, Cortafuegos, Ocupante, PRIVADO, PUBLICO, Red, Regla, Revision, Sistema, UDP};
use crate::manejada::{Cancion, Mandos, Manejada, Toque, Turno};
use crate::motor::Llegada;
use crate::recepcion::Aviso as Recibido;

/// El sistema de «¿No conecta?», de mentira.
#[derive(Default)]
struct Fingido {
    publica: bool,
    /// Falta la regla del cortafuegos; «Arreglar» la pone.
    sin_regla: AtomicBool,
    /// La persona dice que no al permiso.
    niega: bool,
}

impl Sistema for Fingido {
    fn programa(&self) -> String {
        "rustwaves".into()
    }

    fn red(&self, _: Option<IpAddr>) -> Option<Red> {
        let categoria = if self.publica { Categoria::Publica } else { Categoria::Privada };
        Some(Red { nombre: "Casa".into(), categoria })
    }

    fn cortafuegos(&self) -> Option<Cortafuegos> {
        let programa = self.programa();
        let regla = Regla { programa, activa: true, entrada: true, permite: true, protocolo: UDP, perfiles: PRIVADO };
        let reglas = if self.sin_regla.load(Ordering::Relaxed) { Vec::new() } else { vec![regla] };
        Some(Cortafuegos { encendido: PRIVADO | PUBLICO, cierra_todo: 0, reglas })
    }

    fn permitir(&self) -> bool {
        self.sin_regla.fetch_and(self.niega, Ordering::Relaxed);
        !self.niega
    }

    fn cerrar(&self, _: u32) {}
}

struct Anota {
    vista: Rc<RefCell<Vista>>,
    mezcla: Arc<Mezcla>,
    ordenes: Rc<RefCell<Vec<Orden>>>,
}

impl Fuente for Anota {
    fn vista(&self) -> Vista {
        self.vista.borrow().clone()
    }

    fn mezcla(&self) -> &Arc<Mezcla> {
        &self.mezcla
    }

    fn ordenar(&self, orden: Orden) {
        if let Orden::Ajustar(_, pedida, campos) = orden {
            self.mezcla.ajustar(pedida, campos);
        }
        self.ordenes.borrow_mut().push(orden);
    }
}

/// Una búsqueda de mentira: enseña lo que se le pone y apunta lo que se le pide.
#[derive(Clone, Default)]
struct Buscada {
    vista: Rc<RefCell<crate::actualizar::Vista>>,
    pedidos: Rc<RefCell<Vec<&'static str>>>,
    /// Sin decir nada, la instalada.
    copia: Rc<Cell<Option<Copia>>>,
}

impl Busqueda for Buscada {
    fn vista(&self) -> crate::actualizar::Vista {
        self.vista.borrow().clone()
    }

    fn copia(&self) -> Copia {
        self.copia.get().unwrap_or(Copia::Instalada)
    }

    fn buscar(&self) {
        self.pedidos.borrow_mut().push("buscar");
    }

    fn cancelar(&self) {
        self.pedidos.borrow_mut().push("cancelar");
    }

    fn automatica(&self, sola: bool) {
        self.pedidos.borrow_mut().push(if sola { "cada día" } else { "a mano" });
    }

    fn omitir(&self) {
        self.pedidos.borrow_mut().push("omitir");
    }

    fn actualizar(&self, aunque_corte: bool) {
        self.pedidos.borrow_mut().push(if aunque_corte { "actualizar y cortar" } else { "actualizar" });
    }

    fn entendido(&self) {
        self.pedidos.borrow_mut().push("entendido");
    }
}

/// Una versión por delante de esta, con dos novedades largas.
fn anunciada() -> Aviso {
    let mayor = Version { menor: Version::ESTA.menor + 1, ..Version::ESTA };
    let nota = "Una novedad contada con bastantes palabras para que no quepa en una sola línea de la lista, así.";
    let novedad = Novedad {
        version: mayor,
        fecha: "2027-01-20".into(),
        android: 6,
        notas_es: vec![nota.into(); 5],
        notas_en: vec![nota.into(); 5],
        archivos: Vec::new(),
    };
    Aviso::Hay { novedad, omitida: false }
}

impl Mesa {
    /// Con la búsqueda que se le deje puesta.
    fn buscando(puesta: impl FnOnce(&mut crate::actualizar::Vista), cambiar: impl FnOnce(&mut Vista)) -> (Mesa, Buscada) {
        let (mut mesa, _) = Mesa::con(cambiar);
        let buscada = Buscada::default();
        puesta(&mut buscada.vista.borrow_mut());
        mesa.ventana.busqueda = Some(Box::new(buscada.clone()));
        mesa.cuadro(Vec::new());
        (mesa, buscada)
    }

    fn en_acerca(&mut self) {
        self.ventana.abrir_pagina(Pagina::Acerca);
        self.asentar();
    }

    fn pedido(buscada: &Buscada) -> Vec<&'static str> {
        buscada.pedidos.borrow_mut().drain(..).collect()
    }
}

fn hay_una_nueva(v: &mut crate::actualizar::Vista) {
    let aviso = anunciada();
    if let Aviso::Hay { novedad, .. } = &aviso {
        v.memoria.vista = novedad.version;
    }
    v.aviso = Some(aviso);
}

#[test]
fn la_portada_lleva_a_la_nueva_y_se_puede_omitir() {
    let (mut mesa, buscada) = Mesa::buscando(hay_una_nueva, |_| {});
    let nueva = buscada.vista.borrow().memoria.vista;
    mesa.tocar(TUERCA.0, TUERCA.1);
    assert!(mesa.se_lee(&format!("Versión nueva: {nueva}")));
    mesa.tocar_texto("Acerca de RustWaves");
    assert_eq!(mesa.arriba(), Some(Pagina::Acerca));
    assert!(mesa.se_lee(&format!("Hay una versión nueva: {nueva}")));
    assert!(mesa.se_lee("Esta copia se actualiza desde la página de descarga."));
    assert!(mesa.se_lee("Abrir la página"));
    mesa.tocar_texto("Omitir esta versión");
    assert_eq!(Mesa::pedido(&buscada), ["omitir"]);
    mesa.tocar_texto_de_la_barra("Volver");
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
}

#[test]
fn el_punto_de_la_tuerca_se_va_al_omitirla() {
    let (mut mesa, buscada) = Mesa::buscando(hay_una_nueva, |_| {});
    assert_eq!(mesa.ventana.version_nueva(), Some(buscada.vista.borrow().memoria.vista));
    let nueva = buscada.vista.borrow().memoria.vista;
    buscada.vista.borrow_mut().memoria.omitida = Some(nueva);
    mesa.cuadro(Vec::new());
    assert_eq!(mesa.ventana.version_nueva(), None);
}

#[test]
fn se_busca_se_cancela_y_se_apaga_la_de_cada_dia() {
    let (mut mesa, buscada) = Mesa::buscando(|v| v.aviso = Some(Aviso::AlDia), |_| {});
    mesa.en_acerca();
    assert!(mesa.se_lee("Tienes la última versión"));
    assert!(mesa.se_lee("todavía no"));
    mesa.tocar_texto("Buscar actualizaciones");
    assert_eq!(Mesa::pedido(&buscada), ["buscar"]);
    buscada.vista.borrow_mut().buscando = true;
    mesa.tocar_texto("Cancelar");
    assert_eq!(Mesa::pedido(&buscada), ["cancelar"]);
    // El interruptor está al final de su fila.
    let escrito = mesa.escrito();
    let (_, fila) = escrito.iter().find(|(t, _)| t == "Buscar una vez al día").unwrap();
    mesa.tocar(TAMANO[0] - 38.0, fila.center().y);
    assert_eq!(Mesa::pedido(&buscada), ["a mano"]);
}

#[test]
fn al_entrar_sabiendo_de_una_nueva_sin_tenerla_se_busca() {
    let (mut mesa, buscada) = Mesa::buscando(
        |v| {
            hay_una_nueva(v);
            v.aviso = None;
        },
        |_| {},
    );
    mesa.en_acerca();
    assert_eq!(Mesa::pedido(&buscada), ["buscar"]);
}

#[test]
fn de_acerca_de_se_vuelve_a_donde_se_entro() {
    for (boton, casa) in [(TUERCA, Pagina::Ajustes(Hoja::Portada)), (INTERROGANTE, Pagina::Guia)] {
        let (mut mesa, _) = Mesa::buscando(|_| {}, |_| {});
        mesa.tocar(boton.0, boton.1);
        mesa.tocar_texto("Acerca de RustWaves");
        assert_eq!(mesa.arriba(), Some(Pagina::Acerca));
        assert!(mesa.se_lee("Licencia MIT") && mesa.se_lee("Dithmar Pat Par"));
        mesa.tocar_texto_de_la_barra("Volver");
        assert_eq!(mesa.arriba(), Some(casa));
    }
}

#[test]
fn con_un_celular_mas_viejo_se_dice_que_actualizar() {
    let (mut mesa, _) = Mesa::buscando(|_| {}, |v| v.equipo = Some(None));
    mesa.en_acerca();
    assert!(mesa.se_lee("0.4.0 o anterior"));
    assert!(mesa.se_lee("Actualiza la app del celular para usar lo nuevo."));
    let (mut mesa, _) = Mesa::buscando(|_| {}, |v| {
        v.equipo = Some(Some(enlace::estado::Equipo { version: Version::ESTA, capacidades: 0, android: 0 }));
    });
    mesa.en_acerca();
    assert!(!mesa.se_lee("Actualiza la app del celular"));
}

/// Una nueva que trae su instalador.
fn con_instalador(v: &mut crate::actualizar::Vista) {
    hay_una_nueva(v);
    if let Some(Aviso::Hay { novedad, .. }) = &mut v.aviso {
        let archivo = Archivo { nombre: "setup-rustwaves.exe".into(), tamano: 4_300_000, huella: [0; 32] };
        novedad.archivos = vec![archivo];
    }
}

fn bajando(v: &mut crate::actualizar::Vista) {
    con_instalador(v);
    v.cambio = Cambio::Bajando { van: 2_600_000, total: 4_300_000 };
}

#[test]
fn la_portable_se_actualiza_sin_pedir_permiso_y_dice_si_no_hay_sitio() {
    let zip = |v: &mut crate::actualizar::Vista| {
        con_instalador(v);
        if let Some(Aviso::Hay { novedad, .. }) = &mut v.aviso {
            novedad.archivos[0].nombre = "RustWaves-portable-x64.zip".into();
        }
    };
    let (mut mesa, buscada) = Mesa::buscando(zip, |v| v.mic = Mic::Apagado);
    buscada.copia.set(Some(Copia::Portable));
    mesa.en_acerca();
    mesa.tocar_texto("Actualizar");
    assert_eq!(Mesa::pedido(&buscada), ["actualizar"]);
    buscada.vista.borrow_mut().cambio = Cambio::Instalando;
    assert!(mesa.se_lee("Instalando…"));
    assert!(!mesa.se_lee("Windows pedirá permiso."));
    buscada.vista.borrow_mut().cambio = Cambio::SinSitio;
    assert!(mesa.se_lee("No hay sitio o la carpeta no deja escribir."));
    assert!(mesa.se_lee("Reintentar"));
}

#[test]
fn actualizar_pregunta_solo_si_se_va_a_cortar_algo() {
    let (mut mesa, buscada) = Mesa::buscando(con_instalador, |v| v.mic = Mic::Apagado);
    mesa.en_acerca();
    assert!(mesa.se_lee("4,3 MB · comprobada con nuestra firma"));
    assert!(mesa.se_lee("Ver en la página"));
    mesa.tocar_texto("Actualizar");
    assert_eq!(Mesa::pedido(&buscada), ["actualizar"]);

    for (mic, parlante, dicho) in
        [(Mic::Encendido, false, "El micrófono está encendido."), (Mic::Apagado, true, "El Parlante está encendido.")]
    {
        let (mut mesa, buscada) = Mesa::buscando(con_instalador, |v| (v.mic, v.parlante) = (mic, parlante));
        mesa.en_acerca();
        mesa.tocar_texto("Actualizar");
        assert!(Mesa::pedido(&buscada).is_empty());
        assert!(mesa.se_lee("Se cortará el sonido") && mesa.se_lee(dicho));
        mesa.tocar_texto("Después");
        assert!(!mesa.se_lee("Se cortará el sonido"));
        mesa.tocar_texto("Actualizar");
        mesa.tocar_texto("Actualizar ahora");
        assert_eq!(Mesa::pedido(&buscada), ["actualizar y cortar"]);
    }
}

#[test]
fn si_empezo_a_sonar_mientras_bajaba_se_vuelve_a_preguntar() {
    let (mut mesa, buscada) = Mesa::buscando(con_instalador, |v| v.mic = Mic::Encendido);
    buscada.vista.borrow_mut().cambio = Cambio::Espera;
    mesa.en_acerca();
    assert!(mesa.se_lee("Se cortará el sonido") && mesa.se_lee("El micrófono está encendido."));
    mesa.tocar_texto("Después");
    assert_eq!(Mesa::pedido(&buscada), ["cancelar"]);
    mesa.tocar_texto("Actualizar ahora");
    assert_eq!(Mesa::pedido(&buscada), ["actualizar y cortar"]);
}

#[test]
fn bajando_se_ve_cuanto_va_y_se_puede_cancelar() {
    let (mut mesa, buscada) = Mesa::buscando(bajando, |_| {});
    mesa.en_acerca();
    let nueva = buscada.vista.borrow().memoria.vista;
    assert!(mesa.se_lee(&format!("Descargando la {nueva}")));
    assert!(mesa.se_lee("2,6 de 4,3 MB"));
    mesa.tocar_texto("Cancelar");
    assert_eq!(Mesa::pedido(&buscada), ["cancelar"]);
    // Con el permiso pedido ya no se cancela.
    buscada.vista.borrow_mut().cambio = Cambio::Instalando;
    assert!(mesa.se_lee("Windows pedirá permiso."));
    assert!(!mesa.se_lee("Cancelar"));
}

#[test]
fn al_volver_a_abrir_se_dice_como_fue() {
    let esta = Version::ESTA;
    let (mut mesa, buscada) = Mesa::buscando(|v| v.cambio = Cambio::Hecho(None), |_| {});
    mesa.ventana.ver_como_fue();
    assert_eq!(mesa.arriba(), Some(Pagina::Acerca));
    mesa.asentar();
    assert!(mesa.se_lee(&format!("Actualizado a la {esta}")));
    assert!(mesa.se_lee("Tu celular se conecta solo, como siempre."));
    mesa.tocar_texto("Entendido");
    assert_eq!(Mesa::pedido(&buscada), ["entendido"]);

    let (mut mesa, buscada) = Mesa::buscando(
        |v| {
            con_instalador(v);
            v.cambio = Cambio::Volvio;
        },
        |v| v.mic = Mic::Apagado,
    );
    mesa.ventana.ver_como_fue();
    mesa.asentar();
    assert!(mesa.se_lee("No se pudo actualizar")&& mesa.se_lee(&format!("Volvió la {esta}")));
    assert!(mesa.se_lee("Abrir la página"));
    mesa.tocar_texto("Reintentar");
    assert_eq!(Mesa::pedido(&buscada), ["actualizar"]);

    for (cambio, dicho) in [
        (Cambio::Fallo, format!("La descarga no llegó bien. Sigue la {esta}, sin cambios.")),
        (Cambio::NoInstalo, format!("Sigue la {esta}, sin cambios.")),
    ] {
        let (mut mesa, _) = Mesa::buscando(|v| v.cambio = cambio, |_| {});
        mesa.en_acerca();
        assert!(mesa.escrito().iter().any(|(t, _)| t.replace('\n', " ") == dicho), "{dicho}");
    }
}

#[test]
fn en_acerca_de_nada_se_monta_ni_se_sale() {
    let estados: [fn(&mut crate::actualizar::Vista); 13] = [
        con_instalador,
        bajando,
        |v| {
            con_instalador(v);
            v.cambio = Cambio::Instalando;
        },
        |v| v.cambio = Cambio::Volvio,
        |v| v.cambio = Cambio::Fallo,
        |v| {
            con_instalador(v);
            if let Some(Aviso::Hay { novedad, .. }) = v.aviso.clone() {
                v.cambio = Cambio::Hecho(Some(novedad));
            }
        },
        |v| v.aviso = Some(Aviso::AlDia),
        |v| v.buscando = true,
        hay_una_nueva,
        |v| v.sin_red = true,
        |v| v.aviso = Some(Aviso::NoValida),
        |v| v.aviso = Some(Aviso::VerPagina),
        |_| {},
    ];
    for idioma in [Idioma::Es, Idioma::En] {
        for (n, estado) in estados.iter().enumerate() {
            let (mut mesa, _) = Mesa::buscando(estado, |v| v.equipo = Some(None));
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            mesa.en_acerca();
            sin_montarse(&mut mesa, &format!("acerca {n} {idioma:?}"));
        }
        let (mut mesa, _) = Mesa::buscando(hay_una_nueva, |_| {});
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
        sin_montarse(&mut mesa, &format!("portada {idioma:?}"));
    }
}

/// Ningún texto pisa a otro ni se sale de la ventana.
fn sin_montarse(mesa: &mut Mesa, donde: &str) {
    let fallos = montados(mesa, donde);
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

/// Los textos que se salen de la ventana o quedan encima de otro.
fn montados(mesa: &mut Mesa, donde: &str) -> Vec<String> {
    let mut fallos = Vec::new();
    // Un texto vacío no tiene caja.
    let mut escrito = mesa.escrito();
    escrito.retain(|(texto, _)| !texto.is_empty());
    for (n, (texto, caja)) in escrito.iter().enumerate() {
        let dentro = Rect::from_min_size(Pos2::ZERO, vec2(TAMANO[0], TAMANO[1])).contains_rect(*caja);
        if !dentro {
            fallos.push(format!("{donde}: se sale «{texto}» {caja:?}"));
        }
        for (otro, suya) in &escrito[n + 1..] {
            if caja.shrink(1.0).intersects(*suya) {
                fallos.push(format!("{donde}: «{texto}» sobre «{otro}»"));
            }
        }
    }
    fallos
}

struct Mesa {
    ctx: Context,
    ventana: Ventana,
    /// Lo que cuenta el motor, para cambiarlo a mitad.
    vista: Rc<RefCell<Vista>>,
    /// La misma que usa la ventana, para mirar qué se le dice.
    mezcla: Arc<Mezcla>,
    ordenes: Rc<RefCell<Vec<Orden>>>,
    reloj: f64,
    /// Por dónde pasó el tabulador.
    pasados: Vec<Id>,
    /// Lo que se le pidió a la ventana en el último cuadro.
    ordenado: Vec<ViewportCommand>,
}

impl Mesa {
    fn nueva() -> (Mesa, Huella) {
        Mesa::con(|_| {})
    }

    fn con(cambiar: impl FnOnce(&mut Vista)) -> (Mesa, Huella) {
        let huella = Identidad::nueva().expect("identidad").huella();
        let mut vista = Vista {
            conexion: Conexion::Conectado,
            mic: Mic::Encendido,
            huella: Some(huella),
            conocidos: vec![huella],
            fichas: [(huella, Ficha { nombre: "Uno".into(), ..Ficha::default() })].into(),
            cable: true,
            ..Vista::default()
        };
        cambiar(&mut vista);
        let vista = Rc::new(RefCell::new(vista));
        let ordenes = Rc::new(RefCell::new(Vec::new()));
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let fuente = Anota { vista: vista.clone(), mezcla: mezcla.clone(), ordenes: ordenes.clone() };
        let ctx = Context::default();
        letras::poner(&ctx, Letras::default(), Muestra::Nada);
        let carpeta = std::env::temp_dir().join(format!("rustwaves-toques-{huella}"));
        let mut ventana =
            Ventana::con(Box::new(fuente), carpeta, Pestana::Voz, Ajustes::de_fabrica(Idioma::Es), false, false);
        // Los dos sentidos, en cualquier sistema: el de uno solo se prueba aparte.
        ventana.captura = true;
        // A Windows no se le pregunta nada.
        ventana.revision = Revision::con(Arc::new(Fingido::default()));
        ventana.es_usb = |_| false;
        let mut mesa =
            Mesa { ctx, ventana, vista, mezcla, ordenes, reloj: 0.0, pasados: Vec::new(), ordenado: Vec::new() };
        mesa.cuadro(Vec::new());
        (mesa, huella)
    }

    fn arriba(&self) -> Option<Pagina> {
        self.ventana.pila.arriba()
    }

    /// Abre esas páginas, una sobre otra.
    fn mirar(&mut self, paginas: &[Pagina]) {
        self.ventana.pila = Pila::con(paginas);
        self.asentar();
    }

    /// Lo que tarda en pasar de una página a otra.
    fn asentar(&mut self) {
        for _ in 0..12 {
            self.cuadro(Vec::new());
        }
    }

    fn cuadro(&mut self, events: Vec<Event>) {
        let entrada = self.entrada(events);
        self.dibujar(entrada);
    }

    /// El cuadro en que Windows pide cerrar la ventana.
    fn cerrar(&mut self) {
        let mut entrada = self.entrada(Vec::new());
        entrada.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
        self.dibujar(entrada);
    }

    fn entrada(&mut self, events: Vec<Event>) -> RawInput {
        self.reloj += 0.05;
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(TAMANO[0], TAMANO[1]))),
            time: Some(self.reloj),
            events,
            ..RawInput::default()
        }
    }

    fn dibujar(&mut self, entrada: RawInput) {
        let ventana = &mut self.ventana;
        // Sin pantalla no hay quien suba las letras a la gráfica: se descartan.
        let pase = |ui: &mut Ui| {
            ventana.seguir(ui.ctx());
            ventana.cuadro(ui);
        };
        let mut salida = self.ctx.run_ui(entrada, pase);
        salida.textures_delta.clear();
        self.ordenado = salida.viewport_output.remove(&ViewportId::ROOT).map(|v| v.commands).unwrap_or_default();
    }

    /// Todo lo escrito en un cuadro, cada texto con su caja. Lo que queda fuera
    /// de una lista que se desplaza no cuenta.
    fn escrito(&mut self) -> Vec<(String, Rect)> {
        let entrada = self.entrada(Vec::new());
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        salida
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect(), c.clip_rect)),
                _ => None,
            })
            .filter(|(texto, caja, visible)| texto.is_empty() || visible.intersects(*caja))
            .map(|(texto, caja, _)| (texto, caja))
            .collect()
    }

    fn tocar(&mut self, x: f32, y: f32) {
        self.pulsar(x, y);
        self.asentar();
    }

    /// Un toque, sin esperar a que nada termine de moverse.
    fn pulsar(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        let boton = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(pos)]);
        self.cuadro(vec![boton(true)]);
        self.cuadro(vec![boton(false)]);
        self.cuadro(Vec::new());
    }

    fn tecla(&mut self, key: Key) {
        let tecla = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        self.cuadro(vec![tecla(true), tecla(false)]);
        self.cuadro(Vec::new());
    }

    /// Toca ese control donde se dibujó por última vez.
    #[cfg(windows)]
    fn tocar_caja(&mut self, id: &str) {
        let suya = self.ctx.read_response(Id::unique(id)).unwrap_or_else(|| panic!("no está «{id}»")).rect;
        self.tocar(suya.center().x, suya.center().y);
    }

    #[cfg(windows)]
    fn escribir_en(&mut self, id: &str, que: &str) {
        self.tocar_caja(id);
        self.cuadro(vec![Event::Text(que.into())]);
        self.cuadro(Vec::new());
    }

    fn enfocado(&self, id: &str) -> bool {
        self.ctx.memory(|m| m.has_focus(Id::unique(id)))
    }

    /// Pulsa el tabulador hasta llegar a ese control; apunta los que pasa.
    fn tabular_hasta(&mut self, id: &str) {
        for _ in 0..40 {
            self.tecla(Key::Tab);
            self.pasados.extend(self.ctx.memory(|m| m.focused()));
            if self.enfocado(id) {
                return;
            }
        }
        panic!("no se llega a «{id}»");
    }

    /// El aro de lo elegido con el teclado, si se ve.
    fn aro(&mut self) -> Option<Rect> {
        let entrada = self.entrada(Vec::new());
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        salida.shapes.iter().find_map(|c| match &c.shape {
            Shape::Rect(r) if r.stroke == piezas::ARO => Some(r.rect),
            _ => None,
        })
    }

    /// Cuánto falta para volver a dibujar sin que nadie toque nada, pasadas las
    /// animaciones.
    fn proximo_cuadro(&mut self) -> Duration {
        for _ in 0..30 {
            self.cuadro(Vec::new());
        }
        let entrada = self.entrada(Vec::new());
        let ventana = &mut self.ventana;
        let mut salida = self.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        salida.viewport_output[&ViewportId::ROOT].repaint_delay
    }

    /// Si algo escrito en pantalla contiene esto.
    fn se_lee(&mut self, que: &str) -> bool {
        self.escrito().iter().any(|(t, _)| t.contains(que))
    }

    /// Toca el centro del primer texto igual a `que`, bajo la barra.
    fn tocar_texto(&mut self, que: &str) {
        let escrito = self.escrito();
        let (_, caja) = escrito
            .iter()
            .find(|(t, caja)| t == que && caja.min.y > 48.0)
            .unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}"));
        self.tocar(caja.center().x, caja.center().y);
    }

    fn tocar_texto_de_la_barra(&mut self, que: &str) {
        let escrito = self.escrito();
        let (_, caja) = escrito.iter().find(|(t, caja)| t == que && caja.max.y < 48.0).expect("no está en la barra");
        self.tocar(caja.center().x, caja.center().y);
    }

    fn mandado(&self) -> Vec<Orden> {
        self.ordenes.borrow_mut().drain(..).collect()
    }

    /// La única orden de ajuste que salió.
    fn ajuste(&self) -> (AjustesVoz, u16) {
        match self.mandado().as_slice() {
            [Orden::Ajustar(_, voz, campos)] => (*voz, *campos),
            otras => panic!("se esperaba un ajuste y salió {}", otras.len()),
        }
    }
}

/// Lo escrito igual a `que`, bajo la barra.
fn caja_de(mesa: &mut Mesa, que: &str) -> Rect {
    let escrito = mesa.escrito();
    let bajo_la_barra = |(t, caja): &&(String, Rect)| t == que && caja.min.y > 48.0;
    escrito.iter().find(bajo_la_barra).unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}")).1
}

#[test]
fn la_bateria_del_celular_no_se_pisa_con_su_nombre_ni_mueve_nada() {
    let largo = "Celular de Ana María con un nombre larguísimo 3000";
    let (mut mesa, huella) = Mesa::con(|v| v.bateria = Some((100, false)));
    mesa.vista.borrow_mut().fichas.get_mut(&huella).unwrap().nombre = largo.into();
    // «Micrófono»: a la derecha del nombre, con el dibujo entre los dos.
    let (nombre, cifra) = (caja_de(&mut mesa, largo), caja_de(&mut mesa, "100 %"));
    assert!(nombre.max.x <= cifra.min.x - 28.0, "{nombre:?} {cifra:?}");
    assert!((nombre.center().y - cifra.center().y).abs() < 2.0, "{nombre:?} {cifra:?}");
    assert!(cifra.max.x <= TAMANO[0] - 20.0 + 1.0, "{cifra:?}");
    for carga in [5, 62] {
        mesa.vista.borrow_mut().bateria = Some((carga, false));
        let cifra = caja_de(&mut mesa, &format!("{carga} %"));
        assert_eq!(caja_de(&mut mesa, largo), nombre, "{carga}");
        assert!((cifra.max.x - (TAMANO[0] - 20.0)).abs() < 1.5, "{cifra:?}");
    }
    sin_montarse(&mut mesa, "tarjeta");

    // «Celulares»: detrás de «Conectado», solo en el que está conectado. Allí un
    // nombre así ya se recorta por su cuenta.
    mesa.vista.borrow_mut().fichas.get_mut(&huella).unwrap().nombre = "Uno".into();
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    let (dicho, cifra) = (caja_de(&mut mesa, "Conectado · "), caja_de(&mut mesa, "62 %"));
    assert!(dicho.max.x + 27.0 <= cifra.min.x + 1.0, "{dicho:?} {cifra:?}");
    assert_eq!(mesa.escrito().iter().filter(|(t, _)| t.ends_with(" %")).count(), 1);
    sin_montarse(&mut mesa, "lista");
}

#[test]
fn sin_dato_o_sin_buena_conexion_la_bateria_no_se_ve() {
    for (conexion, bateria) in [(Conexion::Conectado, None), (Conexion::Perdida, Some((62, false)))] {
        for sitio in [Sitio::Voz, Sitio::Celulares] {
            let (mut mesa, _) = Mesa::con(|v| (v.conexion, v.bateria) = (conexion, bateria));
            mesa.ventana.sitio = sitio;
            mesa.asentar();
            assert!(!mesa.se_lee(" %") && !mesa.se_lee("Conectado · "), "{conexion:?} {bateria:?}");
        }
    }
}

#[test]
fn con_poca_bateria_se_avisa_tambien_con_la_ventana_escondida() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| v.bateria = Some((16, false)));
    mesa.cerrar();
    mesa.vista.borrow_mut().bateria = Some((9, false));
    mesa.cuadro(Vec::new());
    mesa.cuadro(Vec::new());
    let de_bateria: Vec<String> = reloj.avisos.borrow().iter().filter(|a| a.contains("batería")).cloned().collect();
    assert_eq!(de_bateria, ["Tu celular tiene 9 % de batería"]);
}

/// Un aparato del celular, a 86 % y sin cargar.
fn unido(aparato: Unido, nombre: &str) -> Bateria {
    Bateria { aparato, nombre: nombre.into(), ..Bateria::propia(86, false) }
}

#[test]
fn si_ademas_los_audifonos_estan_bajos_su_aviso_no_pisa_el_otro() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| {
        v.bateria = Some((9, false));
        v.usado = Some((Clase::Bluetooth, false, "Buds".into()));
        v.aparatos = vec![Bateria { carga: Some(8), ..unido(Unido::Audifonos, "Buds") }];
    });
    for _ in 0..4 {
        mesa.cuadro(Vec::new());
    }
    assert_eq!(*reloj.avisos.borrow(), ["Tu celular tiene 9 % de batería"]);
    // Queda pedido el cuadro en que sale el segundo.
    let entrada = mesa.entrada(Vec::new());
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.seguir(ui.ctx()));
    salida.textures_delta.clear();
    let falta = salida.viewport_output[&ViewportId::ROOT].repaint_delay;
    assert!(falta <= Duration::from_secs(8), "{falta:?}");
}

/// La ventana en «Celulares», con esos aparatos.
fn mesa_con_aparatos(aparatos: Vec<Bateria>) -> (Mesa, Huella) {
    let (mut mesa, huella) = Mesa::con(|v| (v.mic, v.aparatos) = (Mic::Apagado, aparatos));
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    (mesa, huella)
}

#[test]
fn los_aparatos_van_al_pie_en_dos_columnas_y_uno_solo_centrado() {
    let largo = "Audífonos de Ana María con un nombre larguísimo";
    let estuche = Some(Estuche { carga: 100, cargando: true });
    let todos = [
        Bateria { carga: Some(100), estuche, ..unido(Unido::Audifonos, largo) },
        Bateria { cargando: true, ..unido(Unido::Reloj, "Reloj") },
        unido(Unido::Mouse, "Mouse"),
        Bateria { carga: None, ..unido(Unido::Lapiz, "Lapiz") },
    ];
    // La escena: 464 × 432 desde (8, 56), con el eje en 310.
    let (centro, arriba) = (240.0, 376.0);
    let (izq, der) = (centro - 4.0 - 212.0 + 38.0, centro + 4.0 + 38.0);
    let sitios = [(izq, 24.0), (der, 24.0), (izq, 80.0), (der, 80.0)];
    for cuantos in 1..=4 {
        let (mut mesa, _) = mesa_con_aparatos(todos[..cuantos].to_vec());
        for (b, (x, y)) in todos[..cuantos].iter().zip(sitios) {
            let x = if cuantos == 1 { centro - 106.0 + 38.0 } else { x };
            let y = if b.aparato == Unido::Mouse { arriba + y } else { arriba + y - 8.0 };
            let caja = caja_de(&mut mesa, &b.nombre);
            assert!((caja.min.x - x).abs() < 2.0 && (caja.center().y - y).abs() < 2.5, "{cuantos} {caja:?} {x} {y}");
        }
        // El nombre largo se corta 8 antes de la pila, y lo del estuche cabe.
        let (nombre, cifra) = (caja_de(&mut mesa, largo), caja_de(&mut mesa, "100 %"));
        assert!(nombre.max.x + 8.0 + 28.0 <= cifra.min.x + 1.0, "{nombre:?} {cifra:?}");
        assert!(mesa.se_lee("estuche 100 %"));
        sin_montarse(&mut mesa, &format!("{cuantos} aparatos"));
        // Nada de esto se mueve: con la ventana quieta no se redibuja.
        assert!(mesa.proximo_cuadro() > CUADRO);
    }
}

/// La nota de una ficha es un dato: no puede acabar en puntos.
#[test]
fn lo_que_se_dice_de_un_aparato_cabe_entero() {
    let falta = |minutos, estimado| Some(Falta { minutos, estimado });
    let base = Bateria { carga: Some(99), ..unido(Unido::Reloj, "Fit3") };
    let cargando = Bateria { cargando: true, ..base.clone() };
    let largas = [
        Bateria { falta: falta(95, true), ..cargando.clone() },
        Bateria { falta: falta(115, true), ..cargando.clone() },
        Bateria { falta: falta(9 * 60 + 55, true), ..cargando.clone() },
        Bateria { falta: falta(9 * 60 + 59, false), ..cargando },
        Bateria { carga: Some(100), estuche: Some(Estuche { carga: 100, cargando: true }), ..base },
    ];
    for idioma in [Idioma::Es, Idioma::En] {
        for b in &largas {
            let (mut mesa, _) = mesa_con_aparatos(vec![b.clone()]);
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            let entrada = mesa.entrada(Vec::new());
            let ventana = &mut mesa.ventana;
            let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
            salida.textures_delta.clear();
            let cortado = salida.shapes.iter().find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.elided => Some(t.galley.text().to_string()),
                _ => None,
            });
            assert_eq!(cortado, None, "{idioma:?}");
        }
    }
}

#[test]
fn los_aparatos_son_solo_del_que_esta_conectado() {
    let (mut mesa, huella) = mesa_con_aparatos(vec![unido(Unido::Reloj, "Fit3")]);
    assert!(mesa.se_lee("Fit3"));
    // Mirando a otro celular, no son suyos.
    let otro = Identidad::nueva().unwrap().huella();
    mesa.vista.borrow_mut().conocidos.push(otro);
    mesa.ventana.elegido = Some(otro);
    assert!(!mesa.se_lee("Fit3"));
    mesa.ventana.elegido = Some(huella);
    assert!(mesa.se_lee("Fit3"));
    mesa.vista.borrow_mut().conexion = Conexion::Perdida;
    assert!(!mesa.se_lee("Fit3"));
}

#[test]
fn la_fila_del_celular_dice_lo_que_falta_para_llenarse() {
    let (mut mesa, _) = mesa_con_aparatos(Vec::new());
    let falta = |minutos| Some(Falta { minutos, estimado: false });
    for (carga, falta, dice) in [
        (84, falta(140), " · faltan 2 h 20 min"),
        (84, None, " · cargando"),
        // La más larga que puede salir cabe entera.
        (99, falta(1439), " · faltan 23 h 59 min"),
    ] {
        (mesa.vista.borrow_mut().bateria, mesa.vista.borrow_mut().falta) = (Some((carga, true)), falta);
        let (cifra, dicho) = (caja_de(&mut mesa, &format!("{carga} %")), caja_de(&mut mesa, dice));
        assert!((dicho.min.x - cifra.max.x).abs() < 6.0 && dicho.max.x <= TAMANO[0] - 20.0, "{cifra:?} {dicho:?}");
        assert!(!mesa.se_lee("Conectado · "));
        sin_montarse(&mut mesa, dice);
    }
    // Lleno, o sin cargar, como siempre.
    for dato in [(100, true), (84, false)] {
        mesa.vista.borrow_mut().bateria = Some(dato);
        assert!(mesa.se_lee("Conectado · ") && !mesa.se_lee("falta") && !mesa.se_lee("cargando"), "{dato:?}");
    }
}

#[test]
fn la_linea_del_microfono_dice_cual_y_no_se_sale() {
    let largo = "Audífonos con un nombre larguísimo 3000";
    let (mut mesa, _) = Mesa::con(|v| v.usado = Some((Clase::Bluetooth, true, largo.into())));
    let escrito = mesa.escrito();
    // Bajo la barra: arriba hay una pestaña que también dice «Micrófono».
    let caja = |que: &str| {
        let bajo_la_barra = |(t, caja): &&(String, Rect)| t == que && caja.min.y > 48.0;
        escrito.iter().find(bajo_la_barra).unwrap_or_else(|| panic!("no está «{que}»: {escrito:?}")).1
    };
    let (titulo, nombre, respaldo) = (caja("Micrófono"), caja(largo), caja("· de respaldo"));
    assert!(titulo.max.x <= nombre.min.x && nombre.max.x <= respaldo.min.x, "{titulo:?} {nombre:?} {respaldo:?}");
    assert!(respaldo.max.x <= TAMANO[0] - 8.0, "{respaldo:?}");
    // Sin dato no hay línea (la pestaña de arriba se llama igual).
    let (mut mesa, _) = Mesa::nueva();
    assert!(mesa.escrito().iter().all(|(t, caja)| t != "Micrófono" || caja.max.y < 48.0));
}

#[cfg(windows)]
#[test]
fn la_pestana_parlante_manda_encender_y_apagar() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(338.0, 24.0);
    assert_eq!(mesa.ventana.pestana, Pestana::Parlante);
    // El selector de abajo, a 62 del pie de la escena: «Todo» y «Apagado».
    mesa.tocar(184.0, 426.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(true)]));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    let escrito: Vec<String> = mesa.escrito().into_iter().map(|(t, _)| t).collect();
    for que in ["Tu PC suena en el celular", "Todo el sonido", "En vivo"] {
        assert!(escrito.iter().any(|t| t == que), "falta «{que}»: {escrito:?}");
    }
    mesa.tocar(296.0, 426.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(false)]));
}

#[test]
fn se_elige_si_la_pc_sigue_sonando() {
    // Sin mandar nada no hay qué elegir.
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(!mesa.se_lee("Solo el celular"));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(mesa.se_lee("PC y celular") && mesa.se_lee("Tu PC suena en el celular"));
    mesa.tocar(308.0, 380.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SoloCelular(true)]));

    mesa.ventana.fuente.mezcla().fijar_solo_celular(true);
    for que in ["Suena solo en el celular", "La PC está en silencio. Vuelve a sonar al apagar."] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }
    // En la columna de la derecha, además del selector.
    assert_eq!(mesa.escrito().iter().filter(|(t, _)| t == "Solo el celular").count(), 2);
    mesa.tocar(172.0, 380.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SoloCelular(false)]));
}

#[test]
fn por_app_se_enciende_abajo_y_cada_app_dice_donde_suena() {
    // Apagado: «Por app» enciende y cambia de modo a la vez.
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tocar_texto("Por app");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(true), Orden::Parlante(true)]));

    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tocar_texto("Por app");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(true)]));

    mesa.ventana.fuente.mezcla().fijar_por_app(true);
    assert!(mesa.se_lee("Nada está sonando en la PC.") && !mesa.se_lee("PC y celular"));

    let largo = "Un programa con un nombre que no cabe de ninguna manera en su fila";
    let app = |id, nombre: &str| (App { id, elegida: false, nombre: nombre.into() }, 0.5);
    mesa.ventana.fuente.mezcla().publicar_apps(vec![app(1, "foobar2000"), app(2, largo)], Vec::new());
    for que in ["Elige qué mandar al celular", "Todo sigue sonando en la PC.", "Ninguna app"] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }
    // El nombre largo no llega a los botones de su fila.
    let escrito = mesa.escrito();
    let caja = |que: &str| escrito.iter().find(|(t, _)| t.starts_with(que)).unwrap().1;
    assert!(caja("Un programa").max.x <= 322.0, "{:?}", caja("Un programa"));

    mesa.tocar_texto("Celular");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::ElegirApp(1, true)]));
    mesa.ventana.fuente.mezcla().elegir_app(1, true);
    // En la fila, en la línea de arriba y en la columna de la derecha.
    assert_eq!(mesa.escrito().iter().filter(|(t, _)| t == "foobar2000").count(), 3);
    assert!(mesa.se_lee("Suena en el celular") && mesa.se_lee("Al apagar, cada app recupera su volumen."));
    mesa.tocar_texto("PC");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::ElegirApp(1, false)]));

    mesa.ventana.fuente.mezcla().elegir_app(2, true);
    assert!(mesa.se_lee("2 apps"));
    mesa.tocar_texto("Todo");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PorApp(false)]));
    mesa.tocar_texto("Apagado");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(false)]));
}

/// Las salidas de una PC cualquiera, una con el nombre que no cabe.
const SALIDAS: [&str; 3] =
    ["Altavoces", "Monitor de la sala con un nombre que no cabe de ninguna manera (High Definition Audio)", "Buds"];

/// Un celular al día que manda su música.
fn llegando(v: &mut Vista) {
    (v.llegada, v.mic, v.volumen_musica) = (Llegada::Suena, Mic::Apagado, 80);
    v.equipo = Some(Some(Equipo { version: Version::ESTA, capacidades: CAP_MUSICA_A_PC, android: 0 }));
    v.salidas_musica = SALIDAS.map(aparato).into();
    v.salida_musica = Some(aparato(SALIDAS[0]).id);
}

/// Una salida con ese nombre: el sistema la conoce por otro.
fn aparato(nombre: &str) -> Aparato {
    Aparato { id: format!("sink.pci-0000_00_1f.3.{nombre}"), nombre: nombre.into() }
}

fn mesa_del_celular(cambiar: impl FnOnce(&mut Vista)) -> Mesa {
    let (mut mesa, _) = Mesa::con(|v| {
        llegando(v);
        cambiar(v);
    });
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.ventana.del_celular = true;
    mesa.cuadro(Vec::new());
    mesa
}

#[test]
fn el_sentido_cambia_solo_en_el_momento_en_que_algo_empieza() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(mesa.se_lee("El celular no está escuchando"));
    // Se elige qué mirar sin encender ni apagar nada.
    mesa.tocar_texto("Celular → PC");
    assert!(mesa.se_lee("Envía el sonido desde tu celular"));
    mesa.tocar_texto("PC → celular");
    assert!(mesa.se_lee("El celular no está escuchando") && mesa.mandado().is_empty());

    // Empieza a llegar: cambia. Quien vuelve al otro se queda en él.
    llegando(&mut mesa.vista.borrow_mut());
    assert!(mesa.se_lee("Tu celular suena en la PC"));
    mesa.tocar_texto("PC → celular");
    assert!(mesa.se_lee("El celular no está escuchando"));
    mesa.vista.borrow_mut().llegada = Llegada::Negada("Netflix".into());
    assert!(mesa.se_lee("El celular no está escuchando"), "ya llegaba");
    // Un tropiezo de la señal no es volver a empezar.
    for tropiezo in [Conexion::Perdida, Conexion::Mudada] {
        // Al soltarse la conexión, lo que llegaba queda cortado.
        for (conexion, llegada) in [(tropiezo, Llegada::Cortado), (Conexion::Conectado, Llegada::Suena)] {
            let mut v = mesa.vista.borrow_mut();
            (v.conexion, v.llegada) = (conexion, llegada);
            drop(v);
            mesa.cuadro(Vec::new());
        }
        assert!(mesa.se_lee("El celular no está escuchando"), "{tropiezo:?}");
    }

    // Al dejar de llegar no cambia, y al volver a empezar, sí.
    mesa.tocar_texto("Celular → PC");
    mesa.vista.borrow_mut().llegada = Llegada::Cortado;
    assert!(mesa.se_lee("El celular dejó de enviar"));
    mesa.tocar_texto("PC → celular");
    mesa.vista.borrow_mut().llegada = Llegada::Suena;
    assert!(mesa.se_lee("Tu celular suena en la PC"));

    // Al encender el parlante de la PC, al revés.
    {
        let mut v = mesa.vista.borrow_mut();
        (v.llegada, v.parlante, v.oido) = (Llegada::Cortado, true, true);
    }
    assert!(mesa.se_lee("Tu PC suena en el celular"));
    mesa.tocar_texto("Celular → PC");
    mesa.cuadro(Vec::new());
    assert!(mesa.se_lee("El celular dejó de enviar"), "ya estaba encendido");
    assert!(mesa.mandado().is_empty(), "mirar no enciende ni apaga nada");
}

/// Aplica lo que avisaría la recepción y dibuja tras cada aviso, como al abrir.
fn avisar(mesa: &mut Mesa, avisos: impl IntoIterator<Item = Recibido>) {
    for aviso in avisos {
        mesa.vista.borrow_mut().aplicar(&aviso);
        mesa.cuadro(Vec::new());
    }
}

#[test]
fn un_tropiezo_de_la_red_no_cambia_el_sentido() {
    // El parlante de la PC sigue pedido, pero la captura se suelta y se reabre.
    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.fuente.mezcla().fijar_parlante(true);
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tocar_texto("Celular → PC");
    let latido = || Recibido::Celular(Mic::Apagado, String::new());
    avisar(&mut mesa, [Recibido::SinNoticias, Recibido::Parlante(false, false), latido(), Recibido::Parlante(true, true)]);
    assert!(mesa.ventana.del_celular);
    // Apagado y vuelto a encender, sí cambia.
    mesa.ventana.fuente.mezcla().fijar_parlante(false);
    avisar(&mut mesa, [Recibido::Parlante(false, false)]);
    mesa.ventana.fuente.mezcla().fijar_parlante(true);
    avisar(&mut mesa, [Recibido::Parlante(true, true)]);
    assert!(!mesa.ventana.del_celular);
}

#[test]
fn volver_a_conectar_enviando_no_cambia_el_sentido() {
    let envio = |enviando| Recibido::Envio { enviando, fuente: String::new(), negada: None };
    let (mut mesa, huella) = Mesa::nueva();
    avisar(&mut mesa, [envio(true)]);
    assert!(mesa.ventana.del_celular);
    mesa.ventana.del_celular = false;
    let vuelve = |huella| [Recibido::Desconectado(huella, Corte::Otro), Recibido::Conectado(huella, false)];
    avisar(&mut mesa, vuelve(huella));
    avisar(&mut mesa, [envio(true)]);
    assert!(!mesa.ventana.del_celular, "seguía enviando");

    // Si vuelve sin enviar y al rato la persona envía, eso sí es empezar.
    avisar(&mut mesa, vuelve(huella));
    let hace = Instant::now().checked_sub(llegada::VUELTA).unwrap();
    assert!(mesa.ventana.reconectado.replace(hace).is_some());
    avisar(&mut mesa, [envio(true)]);
    assert!(mesa.ventana.del_celular);

    // Y si dejó de enviar con el celular conectado, también.
    mesa.ventana.del_celular = false;
    avisar(&mut mesa, [envio(false), envio(true)]);
    assert!(mesa.ventana.del_celular);

    // Otro celular no es una vuelta del mismo.
    mesa.ventana.del_celular = false;
    let otro = Identidad::nueva().unwrap().huella();
    avisar(&mut mesa, [Recibido::Desconectado(huella, Corte::Otro), Recibido::Conectado(otro, false), envio(true)]);
    assert!(mesa.ventana.del_celular);
}

#[test]
fn lo_que_llega_se_ve_en_la_pestana_en_la_escena_y_a_la_derecha() {
    let mut mesa = mesa_del_celular(|v| v.fuente_musica = "Spotify, Pocket Casts".into());
    for que in ["Tu celular suena en la PC", "Spotify, Pocket Casts.", "80 %", "Altavoces", "Parar", "Del celular"] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }
    // Lo del otro sentido no está.
    for ajeno in ["PC y celular", "Por app", "Apagado", "Algunas apps no permiten"] {
        assert!(!mesa.se_lee(ajeno), "sobra «{ajeno}»");
    }
    assert!(llegada::llega(&mesa.vista.borrow()));
    // Sin llegar no hay nada que ajustar.
    mesa.vista.borrow_mut().llegada = Llegada::Cortado;
    for que in ["80 %", "Altavoces", "Parar", "Del celular"] {
        assert!(!mesa.se_lee(que), "sobra «{que}»");
    }
}

#[test]
fn los_nombres_largos_de_lo_que_llega_se_recortan() {
    let largo = "Un reproductor con un nombre larguísimo que no cabe, Otro igual de largo, Y otro más todavía";
    let mut mesa =
        mesa_del_celular(|v| (v.fuente_musica, v.salida_musica) = (largo.into(), Some(aparato(SALIDAS[1]).id)));
    let escrito = mesa.escrito();
    for que in ["Un reproductor", "Monitor"] {
        let (_, caja) = escrito.iter().find(|(t, _)| t.starts_with(que)).unwrap_or_else(|| panic!("falta «{que}»"));
        assert!(caja.min.x >= 23.0 && caja.max.x <= 457.0, "{que}: {caja:?}");
    }
    sin_montarse(&mut mesa, "nombres largos");
}

#[test]
fn parar_y_el_volumen_mandan_su_orden() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.tocar_texto("Parar");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PararMusica]));

    // La barra va de 137 a 327; un toque en cualquier punto, y solo una orden.
    mesa.tocar(232.0, 376.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::VolumenMusica(50)]));
    assert!(mesa.se_lee("50 %"), "no espera al motor para moverse");
    mesa.tocar(232.0, 376.0);
    assert!(mesa.mandado().is_empty(), "el mismo número no se repite");
    mesa.vista.borrow_mut().volumen_musica = 50;
    mesa.cuadro(Vec::new());

    // Arrastrando manda cada número nuevo, sin repetir ninguno.
    let boton = |x, pressed| Event::PointerButton {
        pos: pos2(x, 376.0),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    mesa.cuadro(vec![Event::PointerMoved(pos2(232.0, 376.0)), boton(232.0, true)]);
    for x in [240.0, 280.0, 280.0, 400.0] {
        mesa.cuadro(vec![Event::PointerMoved(pos2(x, 376.0))]);
    }
    mesa.cuadro(vec![boton(400.0, false)]);
    let mandado: Vec<u8> = mesa
        .mandado()
        .iter()
        .map(|o| if let Orden::VolumenMusica(n) = o { *n } else { panic!("otra orden") })
        .collect();
    assert!(mandado.len() == 3 && mandado.is_sorted() && mandado[2] == 100, "{mandado:?}");
}

#[test]
fn la_barra_sigue_al_volumen_que_cambia_el_celular() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.vista.borrow_mut().volumen_musica = 85;
    assert!(mesa.se_lee("85 %"));
    assert!(mesa.mandado().is_empty(), "moverse sola no es pedirlo");

    // La persona pide 50 y, antes de que se vea, el celular lo deja en 30: la
    // barra no se queda en un 50 que ya no es.
    mesa.tocar(232.0, 376.0);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::VolumenMusica(50)]));
    mesa.vista.borrow_mut().volumen_musica = 30;
    assert!(mesa.se_lee("50 %"));
    std::thread::sleep(crate::ventana::llegada::PEDIDO);
    assert!(mesa.se_lee("30 %"));
    mesa.tecla(Key::ArrowRight);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::VolumenMusica(35)]));
}

#[test]
fn el_volumen_se_mueve_con_el_teclado() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.tocar(232.0, 376.0);
    mesa.mandado();
    mesa.tecla(Key::ArrowRight);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::VolumenMusica(55)]));
    mesa.tecla(Key::ArrowDown);
    mesa.tecla(Key::ArrowLeft);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::VolumenMusica(50), Orden::VolumenMusica(45)]));
}

#[test]
fn la_salida_se_elige_en_su_lista() {
    let mut mesa = mesa_del_celular(|_| {});
    assert!(!mesa.se_lee("Buds"));
    // Se cierra con Escape, tocando fuera y tocando otra vez su píldora.
    let cierres: [fn(&mut Mesa); 3] =
        [|m| m.tecla(Key::Escape), |m| m.tocar(240.0, 200.0), |m| m.tocar(200.0, 428.0)];
    for (n, cerrar) in cierres.into_iter().enumerate() {
        mesa.tocar(200.0, 428.0);
        assert!(mesa.se_lee("Buds"), "{n}: no se abrió");
        cerrar(&mut mesa);
        assert!(!mesa.se_lee("Buds"), "{n}: no se cerró");
    }
    assert!(mesa.mandado().is_empty());

    mesa.tocar(200.0, 428.0);
    // Los nombres no se salen de la lista ni se pisan.
    let escrito = mesa.escrito();
    let filas: Vec<Rect> = SALIDAS
        .iter()
        .map(|s| escrito.iter().find(|(t, caja)| t == s && caja.max.y < 408.0).expect("falta una salida").1)
        .collect();
    assert!(filas.iter().all(|f| f.min.x >= 16.0 && f.max.x <= 464.0), "{filas:?}");
    assert!(filas.windows(2).all(|f| f[0].max.y < f[1].min.y), "{filas:?}");
    mesa.tocar_texto("Buds");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SalidaMusica(s)] if *s == aparato("Buds").id));
    assert!(!mesa.se_lee("Buds"), "al elegir se cierra");

    // Lo que hay debajo de la lista no se toca a través de ella.
    mesa.tocar(200.0, 428.0);
    mesa.tocar(232.0, 376.0);
    assert!(!mesa.mandado().iter().any(|o| matches!(o, Orden::VolumenMusica(_))));
}

#[test]
fn las_salidas_se_ven_por_su_nombre_y_se_eligen_por_su_identidad() {
    let dos = ["{1}", "{2}"].map(|id| Aparato { id: id.into(), nombre: "Monitor".into() });
    let mut mesa = mesa_del_celular(|v| (v.salidas_musica, v.salida_musica) = (dos.into(), Some("{2}".into())));
    assert!(mesa.se_lee("Monitor") && !mesa.se_lee("{"));
    mesa.tocar(200.0, 428.0);
    let filas: Vec<Rect> = mesa.escrito().into_iter().filter(|(t, c)| t == "Monitor" && c.max.y < 402.0).map(|e| e.1).collect();
    assert_eq!(filas.len(), 2);
    // Solo la segunda lleva la marca: un trazo de tres puntos a su izquierda.
    let entrada = mesa.entrada(Vec::new());
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
    salida.textures_delta.clear();
    let marcada = |fila: &Rect| {
        salida.shapes.iter().any(|c| match &c.shape {
            Shape::Path(p) => {
                let en = c.shape.visual_bounding_rect().center();
                p.points.len() == 3 && en.x < fila.min.x && fila.y_range().contains(en.y)
            }
            _ => false,
        })
    };
    assert_eq!(filas.iter().map(marcada).collect::<Vec<_>>(), [false, true]);
    mesa.tocar(filas[0].center().x, filas[0].center().y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SalidaMusica(s)] if s == "{1}"));
}

#[test]
fn muchas_salidas_se_desplazan_y_ninguna_no_abre_nada() {
    let mut mesa = mesa_del_celular(|v| v.salidas_musica = (0..20).map(|n| aparato(&format!("Salida {n}"))).collect());
    mesa.tocar(200.0, 428.0);
    assert!(mesa.se_lee("Salida 0") && !mesa.se_lee("Salida 19"));
    let rueda = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    mesa.cuadro(vec![Event::PointerMoved(pos2(200.0, 330.0)), rueda]);
    for _ in 0..40 {
        mesa.cuadro(Vec::new());
    }
    assert!(mesa.se_lee("Salida 19"));

    let mut mesa = mesa_del_celular(|v| {
        (v.salidas_musica, v.salida_musica, v.sin_salida_musica) = (Vec::new(), None, true);
    });
    assert!(mesa.se_lee("Sin salida") && mesa.se_lee("Parar"));
    assert!(mesa.se_lee("No se puede usar la salida de sonido.") && !mesa.se_lee("Tu celular suena"));
    mesa.tocar(200.0, 428.0);
    assert!(!mesa.ventana.eligiendo_salida);
}

#[test]
fn con_mas_de_cuatro_apps_la_rueda_llega_a_la_ultima_y_se_puede_mandar() {
    let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
    mesa.ventana.pestana = Pestana::Parlante;
    let app = |id| (App { id, elegida: false, nombre: format!("Programa {id}") }, 0.5);
    mesa.ventana.fuente.mezcla().elegir(true, &[]);
    mesa.ventana.fuente.mezcla().publicar_apps((1..=8).map(app).collect(), Vec::new());
    assert!(mesa.se_lee("Programa 1") && !mesa.se_lee("Programa 8"));
    let rueda = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    mesa.cuadro(vec![Event::PointerMoved(pos2(200.0, 250.0)), rueda]);
    for _ in 0..40 {
        mesa.cuadro(Vec::new());
    }
    assert!(mesa.se_lee("Programa 8") && !mesa.se_lee("Programa 1"));
    let ultimo = mesa.escrito().into_iter().filter(|(t, _)| t == "Celular").map(|(_, c)| c).next_back().unwrap();
    mesa.tocar(ultimo.center().x, ultimo.center().y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::ElegirApp(8, true)]));
}

/// Una PC con siete salidas y esa puesta.
fn con_siete(puesta: usize) -> Mesa {
    mesa_del_celular(|v| {
        v.salidas_musica = (1..=7).map(|n| aparato(&format!("Salida {n}"))).collect();
        v.salida_musica = Some(v.salidas_musica[puesta - 1].id.clone());
    })
}

#[test]
fn con_muchas_salidas_se_ve_la_puesta_y_que_hay_mas() {
    let mut mesa = con_siete(7);
    mesa.tocar(200.0, 428.0);
    let en_la_lista = |mesa: &mut Mesa, que: &str| mesa.escrito().iter().any(|(t, c)| t == que && c.min.y < 402.0);
    assert!(en_la_lista(&mut mesa, "Salida 7") && !en_la_lista(&mut mesa, "Salida 1"));
    // La rueda manda: no se vuelve sola a la puesta.
    let rueda = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, 2000.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    mesa.cuadro(vec![Event::PointerMoved(pos2(200.0, 330.0)), rueda]);
    for _ in 0..40 {
        mesa.cuadro(Vec::new());
    }
    assert!(en_la_lista(&mut mesa, "Salida 1") && !en_la_lista(&mut mesa, "Salida 7"));

    // Con la primera puesta, la sexta asoma.
    let mut mesa = con_siete(1);
    mesa.tocar(200.0, 428.0);
    assert!(en_la_lista(&mut mesa, "Salida 1") && en_la_lista(&mut mesa, "Salida 6"));
}

#[test]
fn la_lista_de_salidas_no_deja_una_cifra_a_medias() {
    for volumen in [5, 80, 100] {
        let mut mesa = mesa_del_celular(|v| v.volumen_musica = volumen);
        mesa.tocar(200.0, 428.0);
        let escrito = mesa.escrito();
        let caja = |que: &str| escrito.iter().find(|(t, _)| t == que).unwrap_or_else(|| panic!("falta «{que}»")).1;
        let (fila, cifra) = (caja("Buds"), caja(&format!("{volumen} %")));
        // Los nombres empiezan a 40 del borde de la lista, de 300 de ancho.
        let lista = fila.min.x - 40.0..=fila.min.x + 260.0;
        assert!(lista.contains(&cifra.min.x) && lista.contains(&cifra.max.x), "{lista:?} {cifra:?}");
    }
}

#[test]
fn con_el_teclado_la_salida_se_elige_sin_cortar_la_musica() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.tabular_hasta("salida-celular");
    assert!(mesa.aro().is_some_and(|a| a.contains(pos2(200.0, 428.0))), "se ve dónde está el teclado");
    mesa.tecla(Key::Enter);
    assert!(mesa.ventana.eligiendo_salida && mesa.enfocado("salida-0"), "entra en la puesta");
    mesa.tecla(Key::Tab);
    assert!(mesa.aro().is_some_and(|a| a.max.y < 402.0));
    mesa.tecla(Key::Enter);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::SalidaMusica(s)] if *s == aparato(SALIDAS[1]).id));
    assert!(!mesa.ventana.eligiendo_salida && mesa.enfocado("salida-celular"), "vuelve a su píldora");
    // La segunda vez, ya con el tamaño sabido, tampoco elige sola.
    mesa.tecla(Key::Enter);
    assert!(mesa.ventana.eligiendo_salida && mesa.enfocado("salida-0") && mesa.mandado().is_empty());
    mesa.tecla(Key::Escape);
    assert!(!mesa.ventana.eligiendo_salida && mesa.enfocado("salida-celular") && mesa.mandado().is_empty());

    // La fila a la que se llega se pone a la vista.
    let mut mesa = con_siete(1);
    mesa.tabular_hasta("salida-celular");
    mesa.tecla(Key::Enter);
    mesa.tabular_hasta("salida-6");
    for _ in 0..20 {
        mesa.cuadro(Vec::new());
    }
    assert!(mesa.se_lee("Salida 7"));
}

#[test]
fn el_aro_solo_se_ve_con_el_teclado() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.tocar(232.0, 376.0);
    assert!(mesa.enfocado("volumen-celular") && mesa.aro().is_none());
    mesa.tecla(Key::ArrowRight);
    assert!(mesa.aro().is_some_and(|a| a.contains(pos2(241.0, 376.0))));
    mesa.tocar(200.0, 428.0);
    assert!(mesa.ventana.eligiendo_salida && mesa.aro().is_none());

    let mut mesa = mesa_del_celular(|_| {});
    mesa.tabular_hasta("volumen-celular");
    assert!(mesa.aro().is_some_and(|a| a.width() == 20.0 && a.center().y == 376.0));
}

#[test]
fn el_tabulador_pasa_por_el_sentido_antes_que_por_lo_de_abajo() {
    let mut mesa = mesa_del_celular(|_| {});
    mesa.tabular_hasta("sentido1");
    assert!(!mesa.pasados.contains(&Id::unique("volumen-celular")));
    mesa.tabular_hasta("volumen-celular");

    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.tabular_hasta("sentido1");
    assert!(!mesa.pasados.contains(&Id::unique("parlante0")));
}

#[test]
fn si_una_app_no_se_deja_copiar_se_avisa_a_la_derecha() {
    let mut mesa = mesa_del_celular(|v| v.llegada = Llegada::Negada(String::new()));
    assert!(mesa.escrito().iter().any(|(t, _)| t.starts_with("Algunas apps no permiten copiar su sonido.")));
    mesa.tocar_texto("PC → celular");
    // Quien mira el otro sentido también tiene que saberlo: sigue llegando.
    assert!(mesa.escrito().iter().any(|(t, _)| t.starts_with("Algunas apps no permiten copiar su sonido.")));
}

#[test]
fn solo_se_redibuja_sin_parar_si_llega_y_se_esta_viendo() {
    let cuadro = |mesa: &mut Mesa| mesa.proximo_cuadro() <= CUADRO;
    let mut mesa = mesa_del_celular(|_| {});
    assert!(cuadro(&mut mesa), "llega y se ve");
    mesa.tocar_texto("PC → celular");
    assert!(!cuadro(&mut mesa), "se mira el otro sentido");
    mesa.tocar_texto("Celular → PC");
    mesa.ventana.pestana = Pestana::Voz;
    assert!(!cuadro(&mut mesa), "se mira otra pestaña");
    mesa.ventana.pestana = Pestana::Parlante;
    mesa.mirar(&[Pagina::Guia]);
    assert!(!cuadro(&mut mesa), "la guía lo tapa");
    mesa.mirar(&[]);
    mesa.vista.borrow_mut().sin_salida_musica = true;
    assert!(cuadro(&mut mesa), "la onda se está limpiando");
    (0..4).for_each(|_| mesa.asentar());
    assert!(!cuadro(&mut mesa), "no hay dónde tocarlo");
    for quieta in [Llegada::Espera, Llegada::Cortado] {
        let mut mesa = mesa_del_celular(|v| v.llegada = quieta);
        assert!(!cuadro(&mut mesa), "no llega nada");
    }
}

#[test]
fn la_onda_del_sonido_se_limpia_desde_quien_lo_corto() {
    use super::senal::Desde;
    // El haz empieza donde suena: «Celular» es su principio y «Pc», su final.
    type Corte = fn(&mut Mesa);
    let casos: [(bool, Corte, Desde); 10] = [
        (true, |m| m.vista.borrow_mut().llegada = Llegada::Cortado, Desde::Celular),
        (
            true,
            |m| {
                // El celular tarda en enterarse: mientras, sigue llegando.
                m.ventana.fuente.mezcla().parar_musica();
                m.cuadro(Vec::new());
                m.cuadro(Vec::new());
                m.vista.borrow_mut().llegada = Llegada::Cortado;
            },
            Desde::Pc,
        ),
        (true, |m| m.vista.borrow_mut().conexion = Conexion::Perdida, Desde::Ambos),
        (false, |m| m.vista.borrow_mut().oido = false, Desde::Pc),
        (
            false,
            |m| {
                let mut v = m.vista.borrow_mut();
                (v.parlante, v.oido) = (false, false);
            },
            Desde::Celular,
        ),
        (
            false,
            |m| {
                m.ventana.fuente.mezcla().dejar_de_oir();
                let mut v = m.vista.borrow_mut();
                (v.parlante, v.oido) = (false, false);
            },
            Desde::Pc,
        ),
        (false, |m| m.vista.borrow_mut().conexion = Conexion::Perdida, Desde::Ambos),
        (false, |m| m.vista.borrow_mut().conexion = Conexion::Fuera, Desde::Pc),
        (true, |m| m.vista.borrow_mut().conexion = Conexion::Mudada, Desde::Ambos),
        (false, |m| m.vista.borrow_mut().conexion = Conexion::Mudada, Desde::Ambos),
    ];
    for (n, (del_celular, cortar, espera)) in casos.into_iter().enumerate() {
        let mut mesa = if del_celular {
            mesa_del_celular(|_| {})
        } else {
            let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
            mesa.ventana.pestana = Pestana::Parlante;
            mesa.cuadro(Vec::new());
            mesa
        };
        mesa.asentar();
        assert_eq!(mesa.ventana.sonido.apagado.presente(), 1.0, "{n}: suena");
        cortar(&mut mesa);
        mesa.cuadro(Vec::new());
        mesa.cuadro(Vec::new());
        let sonido = &mesa.ventana.sonido;
        assert!(sonido.apagado.p > 0.0 && sonido.apagado.p < 0.5, "{n}: {}", sonido.apagado.p);
        assert_eq!(sonido.desde, espera, "{n}");
    }
}

/// Donde no se sabe capturar el sonido de la PC, «Parlante» solo recibe.
#[test]
fn sin_captura_solo_hay_celular_a_pc() {
    for idioma in [Idioma::Es, Idioma::En] {
        for (n, estado) in LLEGADAS.into_iter().enumerate() {
            let mut mesa = mesa_del_celular(estado);
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            (mesa.ventana.captura, mesa.ventana.del_celular) = (false, false);
            let t = idioma.textos();
            assert!(mesa.escrito().iter().any(|(texto, caja)| texto == t.parlante && caja.max.y < 48.0));
            // Ni el selector ni nada del otro sentido.
            for ajeno in [t.sentidos[0], t.sentidos[1], t.donde[0], t.por_app, t.todo, t.t_par_no] {
                assert!(mesa.escrito().iter().all(|(texto, _)| texto != ajeno), "{n} {idioma:?}: «{ajeno}»");
            }
            assert!(!mesa.se_lee("Windows"), "{n} {idioma:?}");
            sin_montarse(&mut mesa, &format!("sin captura {n} {idioma:?}"));
        }
    }
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.captura = false;
    mesa.tocar_texto_de_la_barra("Parlante");
    assert!(mesa.ventana.pestana == Pestana::Parlante && mesa.se_lee("Envía el sonido desde tu celular"));
}

/// Todos los estados de «Celular → PC», tras [`llegando`].
const LLEGADAS: [fn(&mut Vista); 9] = [
    |_| {},
    |v| v.fuente_musica = "Spotify, YouTube Music, Pocket Casts, V".into(),
    |v| v.llegada = Llegada::Negada(String::new()),
    |v| v.llegada = Llegada::Negada("Un reproductor de nombre largo, muy largo".into()),
    |v| (v.llegada, v.salida_musica) = (Llegada::Negada("Netflix".into()), Some(aparato(SALIDAS[1]).id)),
    |v| v.llegada = Llegada::Cortado,
    |v| v.llegada = Llegada::Espera,
    |v| (v.llegada, v.equipo) = (Llegada::Espera, Some(None)),
    |v| (v.sin_salida_musica, v.salida_musica, v.volumen_musica) = (true, None, 100),
];

#[test]
fn en_celular_a_pc_ningun_texto_se_monta_ni_se_sale() {
    for idioma in [Idioma::Es, Idioma::En] {
        for por_cable in [false, true] {
            for (n, estado) in LLEGADAS.into_iter().enumerate() {
                let mut mesa = mesa_del_celular(|v| {
                    estado(v);
                    v.por_cable = por_cable;
                });
                mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
                let donde = format!("estado {n}, cable {por_cable}, {idioma:?}");
                sin_montarse(&mut mesa, &donde);
                // El aviso de la derecha acaba antes del botón de emparejar.
                let aviso = idioma.textos().aviso_negada;
                let escrito = mesa.escrito();
                if let Some((_, caja)) = escrito.iter().find(|(t, _)| t == aviso) {
                    assert!(caja.max.y + 8.0 <= 452.0, "{donde}: {caja:?}");
                }
                let negada = matches!(mesa.vista.borrow().llegada, Llegada::Negada(_));
                assert_eq!(escrito.iter().any(|(t, _)| t == aviso), negada, "{donde}");
            }
        }
        // El otro sentido, con el selector encima: todo, por app y sin nada.
        for (por_app, apps) in [(false, 0), (true, 0), (true, 1), (true, 3), (true, 4), (true, 6)] {
            let (mut mesa, _) = Mesa::con(|v| (v.parlante, v.oido) = (true, true));
            mesa.ventana.pestana = Pestana::Parlante;
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            let mezcla = mesa.ventana.fuente.mezcla();
            mezcla.elegir(por_app, &[0]);
            let app = |id| (App { id, elegida: false, nombre: format!("Programa {id}") }, 0.5);
            mezcla.publicar_apps((0..apps).map(app).collect(), Vec::new());
            // Lo que sigue más abajo en la lista no se ve: se recorta.
            let donde = format!("por app {por_app}, {apps}, {idioma:?}");
            if apps < 6 {
                sin_montarse(&mut mesa, &donde);
            }
            let primera = mesa.escrito().into_iter().find(|(t, caja)| t == "Programa 0" && caja.min.x < 200.0);
            assert!(primera.is_none_or(|(_, caja)| caja.min.y > 160.0), "{donde}");
            // Caben cuatro enteras; con más, la quinta asoma por abajo.
            let cuarta = mesa.escrito().into_iter().find(|(t, _)| t == "Programa 3").map(|(_, caja)| caja.max.y);
            assert!(apps < 4 || cuarta.is_some_and(|y| y < 355.0), "{donde}: {cuarta:?}");
        }
    }
}

#[test]
fn si_windows_suena_por_el_cable_se_avisa_en_las_dos_pestanas() {
    let (mut mesa, _) = Mesa::nueva();
    assert!(!mesa.se_lee("Windows suena por"));
    let (mut mesa, _) = Mesa::con(|v| v.por_cable = true);
    for pestana in [Pestana::Voz, Pestana::Parlante] {
        mesa.ventana.pestana = pestana;
        for que in ["Windows suena por «CABLE Input»", "Abrir sonido de Windows", "Emparejar otro"] {
            assert!(mesa.se_lee(que), "falta «{que}»");
        }
    }
}

#[test]
fn la_ayuda_se_abre_y_entendido_la_cierra_sin_mandar_nada() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(INTERROGANTE.0, INTERROGANTE.1);
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
    mesa.tocar_texto("Entendido");
    assert_eq!(mesa.arriba(), None);
    assert!(mesa.mandado().is_empty());
}

fn sin_emparejar(v: &mut Vista) {
    (v.conexion, v.mic, v.huella, v.conocidos) = (Conexion::Esperando, Mic::Apagado, None, Vec::new());
    v.invitacion = Some(("rustwaves1:prueba".into(), std::time::Instant::now() + crate::motor::VIGENCIA_QR));
}

#[test]
fn al_emparejar_se_dice_si_hay_red_y_que_hacer() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    for que in ["Red lista", "La app en tu celular", "Toca «Leer código QR»", "Escribe aquí el número", "Sirve 1:", "Crear otro código"] {
        assert!(mesa.se_lee(que), "falta «{que}»");
    }

    let (mut mesa, _) = Mesa::con(|v| {
        sin_emparejar(v);
        v.sin_red = true;
    });
    assert!(mesa.se_lee("Esta PC no tiene red") && mesa.se_lee("cuando la PC tenga red"));
    // Sin red no se enseña un código que no servirá.
    assert!(!mesa.se_lee("Crear otro código"));
}

#[test]
fn no_conecta_dice_que_revisar_y_se_vuelve() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    mesa.tocar_texto("¿No conecta?");
    let del_firewall = super::textos::aqui("«privada»", "cortafuegos");
    assert!(mesa.se_lee("VPN") && mesa.se_lee(del_firewall) && !mesa.se_lee("La app en tu celular"));
    mesa.tocar_texto("Volver a los pasos");
    assert!(mesa.se_lee("La app en tu celular") && mesa.mandado().is_empty());
}

/// Las pantallas con los textos más largos, en los dos idiomas.
#[test]
fn ningun_texto_se_monta_ni_se_sale() {
    revisar_pantallas(Idioma::Es);
}

#[test]
fn en_ingles_ningun_texto_se_monta_ni_se_sale() {
    revisar_pantallas(Idioma::En);
}

fn revisar_pantallas(idioma: Idioma) {
    let revisar = |mesa: &mut Mesa, donde: &str| {
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        sin_montarse(mesa, &format!("{donde} {idioma:?}"));
    };
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    revisar(&mut mesa, "emparejar");
    mesa.ventana.no_conecta = true;
    revisar(&mut mesa, "no conecta");
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
    let fallos = numero::mirar_estados(&mut mesa, &format!("{idioma:?}"));
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
    for tema in TEMAS {
        for (n, estado) in ESTADOS.into_iter().enumerate() {
            let (mut mesa, _) = Mesa::con(estado);
            mesa.mirar(&[Pagina::Guia]);
            // Cada paso se puede tocar aunque no sea el que toca.
            for cual in [Cual::Celular, Cual::Voz, Cual::Cable, Cual::App, Cual::Sonido, Cual::Volumen, Cual::Dos] {
                mesa.ventana.guia.elegir_tema(tema);
                mesa.ventana.guia.elegir_paso(cual);
                mesa.asentar();
                revisar(&mut mesa, &format!("guía {tema:?} {cual:?} {n}"));
            }
        }
    }
    for (n, estado) in ESTADOS.into_iter().enumerate() {
        for pagina in HOJAS.map(Pagina::Ajustes).into_iter().chain([Pagina::Conecta, Pagina::Cable]) {
            for captura in Captura::TODAS {
                let (mut mesa, _) = Mesa::con(|v| {
                    estado(v);
                    for ficha in v.fichas.values_mut() {
                        ficha.voz.captura = captura;
                    }
                });
                mesa.ventana.fuente.mezcla().ajustar(AjustesVoz { captura, ..Default::default() }, voz::CAPTURA);
                mesa.mirar(&[pagina]);
                revisar(&mut mesa, &format!("{pagina:?} {n} {captura:?}"));
            }
        }
    }
    for pestana in [Pestana::Voz, Pestana::Parlante] {
        let (mut mesa, _) = Mesa::con(|v| v.por_cable = true);
        mesa.ventana.pestana = pestana;
        revisar(&mut mesa, "aviso del cable");
    }
    let (mut mesa, _) = Mesa::con(|v| v.cable = false);
    mesa.asentar();
    revisar(&mut mesa, "guía sin cable");
    mesa.mirar(&[]);
    revisar(&mut mesa, "voz sin cable");
}

#[cfg(windows)]
#[test]
fn en_letras_se_elige_el_estilo_el_tamano_y_cada_parte() {
    use super::letras::{Estilo, Fuente, Parte};
    let (mut mesa, _) = Mesa::nueva();
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
    assert!(mesa.se_lee("Del equipo · 100 %"));
    mesa.tocar_texto("Letras");
    mesa.asentar();
    mesa.tocar_texto("Con serifa");
    assert_eq!(mesa.ventana.ajustes.letras.elegido(), Some(Estilo::Serifa));
    assert!(!mesa.se_lee("Personalizado"));

    mesa.tocar_texto("130 %");
    mesa.asentar();
    assert_eq!((mesa.ventana.ajustes.letras.tamano, mesa.ctx.zoom_factor()), (2, 1.3));
    mesa.tocar_texto("100 %");
    mesa.asentar();
    assert_eq!(mesa.ctx.zoom_factor(), 1.0);

    mesa.tocar_texto("Ajustar por partes");
    mesa.asentar();
    for toque in ["Notas", "Georgia", "+", "Negrita"] {
        mesa.tocar_texto(toque);
    }
    let suyas = mesa.ventana.ajustes.letras;
    assert_eq!((suyas.fuente(Parte::Notas), suyas.puntos(Parte::Notas)), (Fuente::Serifa, 14));
    assert_eq!((suyas.peso(Parte::Notas), suyas.puntos(Parte::Texto)), (700, 14));

    mesa.tocar_texto("Otra…");
    mesa.asentar();
    // Se busca y se toca; vale al momento y la página sigue abierta.
    mesa.escribir_en("busca-fuente", "verd");
    assert!(mesa.se_lee("1 de "));
    mesa.tocar_caja("fuente Verdana");
    assert_eq!(mesa.ventana.ajustes.letras.fuente(Parte::Notas), Fuente::Otra("Verdana"));
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::OtraFuente)));
    mesa.escribir_en("busca-fuente", "zzz");
    assert!(mesa.se_lee("Ninguna se llama así") && mesa.se_lee("0 de "));
    mesa.tocar_caja("borra-fuente");
    assert!(!mesa.se_lee("Ninguna se llama así"));
    mesa.tecla(Key::Escape);
    mesa.asentar();
    // Con otra ya elegida, tocarla vuelve a abrir las demás.
    mesa.tocar_texto("Verdana");
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::OtraFuente)));
    mesa.tecla(Key::Escape);
    mesa.asentar();

    mesa.tocar_texto("Volver a lo de fábrica");
    mesa.asentar();
    assert!(!mesa.ventana.ajustes.letras.cambiada() && !mesa.se_lee("Volver a lo de fábrica"));
    assert_eq!(mesa.ventana.ajustes.letras.elegido(), Some(Estilo::Serifa));
}

/// Una fuente recién instalada sale sin reiniciar, y ningún cuadro más la busca.
#[test]
fn cada_vez_que_se_entra_en_letras_se_mira_que_fuentes_hay() {
    let (mut mesa, _) = Mesa::nueva();
    let camino = [Hoja::Portada, Hoja::Letras, Hoja::Partes, Hoja::OtraFuente].map(Pagina::Ajustes);
    for (hondo, van) in [(1, 0), (2, 1), (3, 1), (1, 1), (2, 2), (4, 3), (3, 4)] {
        mesa.mirar(&camino[..hondo]);
        assert_eq!(letras::MANDADAS.get(), van, "{hondo}");
    }
}

/// La que se instaló con «Por partes» ya abierta sale en «Tus fuentes» sin volver
/// atrás, en cuanto se acaba de mirar.
#[test]
fn una_fuente_instalada_con_letras_abierta_sale_en_tus_fuentes() {
    let (mut mesa, _) = Mesa::nueva();
    let camino = [Hoja::Portada, Hoja::Letras, Hoja::Partes, Hoja::OtraFuente].map(Pagina::Ajustes);
    mesa.mirar(&camino[..3]);
    mesa.ventana.pila = Pila::con(&camino);
    mesa.cuadro(Vec::new());
    // Como si la lista guardada fuera de antes de instalarla.
    let (nueva, _) = mesa.ventana.tus_fuentes.as_mut().unwrap().todas.pop().expect("sin fuentes");
    let desde = Instant::now();
    loop {
        mesa.cuadro(Vec::new());
        if mesa.ventana.tus_fuentes.as_ref().unwrap().todas.iter().any(|(n, _)| *n == nueva) {
            break;
        }
        assert!(desde.elapsed() < Duration::from_secs(20), "no salió «{nueva}»");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
#[test]
fn la_personalizada_dice_su_fuente_y_espera_mientras_se_prueba_otra() {
    use super::letras::{Estilo, Fuente, Parte};
    let (mut mesa, _) = Mesa::nueva();
    let verdana = |l: Letras, p| l.con_fuente(p, Fuente::Otra("Verdana"));
    let tuya = Parte::TODAS[..4].iter().fold(Letras::default(), |l, p| verdana(l, *p)).con_cursiva(Parte::Notas, true);
    mesa.ventana.ajustes.letras = tuya;
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
    assert!(mesa.se_lee("Personalizado · 100 %"));
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada), Pagina::Ajustes(Hoja::Letras)]);
    assert!(mesa.se_lee("Personalizado") && mesa.se_lee("Verdana"));

    // Probar otra no la borra, y se vuelve con un toque.
    for (toque, estilo) in [("Con serifa", Estilo::Serifa), ("Del equipo", Estilo::Equipo)] {
        mesa.tocar_texto(toque);
        mesa.asentar();
        assert_eq!(mesa.ventana.ajustes.letras.elegido(), Some(estilo));
        assert!(!letras::inclinada(&piezas::letra(12.0)) && mesa.se_lee("Personalizado"));
    }
    mesa.tocar_texto("Personalizado");
    mesa.asentar();
    assert_eq!(mesa.ventana.ajustes.letras, tuya);
    assert!(letras::inclinada(&piezas::letra(12.0)));

    // Guardada, «Por partes» la abre; mirarla no la pone y el primer cambio sí.
    mesa.tocar_texto("Con serifa");
    mesa.tocar_texto("Ajustar por partes");
    mesa.asentar();
    assert!(mesa.se_lee("Verdana"));
    assert_eq!(mesa.ventana.ajustes.letras.elegido(), Some(Estilo::Serifa));
    mesa.tocar_texto("Georgia");
    mesa.asentar();
    assert_eq!(mesa.ventana.ajustes.letras, tuya.con_fuente(Parte::Titulos, Fuente::Serifa));
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada), Pagina::Ajustes(Hoja::Letras)]);
    assert!(mesa.se_lee("Georgia y 1 más"));

    // Con las fuentes de siempre, solo dice que se le cambió algo.
    mesa.ventana.ajustes.letras = Letras::default().paso(Parte::Texto, 1).unwrap();
    mesa.asentar();
    assert!(mesa.se_lee("Segoe UI, a tu medida"));
}

/// Lo que cambia solo (niveles, tiempos) o al mover una barra no debe temblar.
#[cfg(windows)]
#[test]
fn todas_las_cifras_miden_lo_mismo() {
    let (mesa, _) = Mesa::nueva();
    for fuente in [piezas::cifra(18.0), piezas::cifra(12.5), piezas::codigo(14.0)] {
        let anchos: Vec<f32> = mesa.ctx.fonts_mut(|f| ('0'..='9').map(|c| f.glyph_width(&fuente, c)).collect());
        assert!(anchos.iter().all(|a| (a - anchos[0]).abs() < 0.01), "{fuente:?}: {anchos:?}");
    }
}

/// Las letras que más ocupan, con su nombre.
fn letras_que_ocupan() -> Vec<(&'static str, Letras)> {
    let de_fabrica = Letras::default();
    let mut casos = vec![("serifa", de_fabrica.con_estilo(letras::Estilo::Serifa))];
    let mas = |l: Letras, p| l.paso(p, 2).expect("de fábrica se puede subir dos");
    casos.push(("todo +2", letras::Parte::TODAS.into_iter().fold(de_fabrica, mas)));
    casos.push(("guardada", casos[1].1.con_estilo(letras::Estilo::Serifa)));
    let anchas = std::env::var("RW_FUENTES").unwrap_or_else(|_| "Verdana,DejaVu Sans".into());
    for ancha in letras::instaladas().into_iter().filter(|n| anchas.split(',').any(|a| a == *n)) {
        let otra = |l: Letras, p| l.con_fuente(p, letras::Fuente::Otra(ancha)).con_peso(p, 700).con_cursiva(p, true);
        casos.push((ancha, letras::Parte::TODAS.into_iter().fold(de_fabrica, otra)));
    }
    assert!(casos.len() > 3, "no hay ninguna ancha con que probar");
    casos
}

/// Cualquier letra que se elija cabe donde estaba la de fábrica.
#[test]
fn con_cualquier_letra_nada_se_monta_ni_se_sale() {
    let casos = letras_que_ocupan();
    let mut fallos = Vec::new();
    for idioma in [Idioma::Es, Idioma::En] {
        for (nombre, letras) in &casos {
            for pagina in HOJAS.map(Pagina::Ajustes).into_iter().chain([Pagina::Guia, Pagina::Conecta, Pagina::Acerca]) {
                let (mut mesa, _) = Mesa::nueva();
                mesa.ventana.ajustes = Ajustes { letras: *letras, ..Ajustes::de_fabrica(idioma) };
                mesa.mirar(&[pagina]);
                fallos.extend(montados(&mut mesa, &format!("{nombre} {pagina:?} {idioma:?}")));
            }
            let (mut mesa, _) = Mesa::nueva();
            mesa.ventana.ajustes = Ajustes { letras: *letras, ..Ajustes::de_fabrica(idioma) };
            fallos.extend(numero::mirar_estados(&mut mesa, &format!("{nombre} {idioma:?}")));
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

/// Un celular que busca solo a la PC, perdido o con la PC en otra dirección.
fn la_busca(conexion: Conexion) -> impl Fn(&mut Vista) {
    move |v| {
        let version = Version { mayor: 0, menor: 6, parche: 4 };
        v.equipo = Some(Some(Equipo { version, capacidades: 0, android: 0 }));
        (v.conexion, v.mic, v.con_nombre) = (conexion, Mic::Apagado, true);
    }
}

#[test]
fn con_un_celular_que_la_busca_se_dice_y_su_ficha_sigue() {
    let casos = [
        (Conexion::Mudada, Idioma::Es, ["Esta PC cambió de dirección", "Tu celular la busca solo.", "Sin conexión"]),
        (Conexion::Mudada, Idioma::En, ["This PC's address changed", "Your phone is looking for it.", "Not connected"]),
        (
            Conexion::Perdida,
            Idioma::Es,
            ["Se perdió la señal", "Se reintenta solo. O toca «Buscar mi PC» en tu celular.", "Sin señal"],
        ),
        (
            Conexion::Perdida,
            Idioma::En,
            ["Signal lost", "It will retry on its own. Or tap “Find my PC” on your phone.", "No signal"],
        ),
    ];
    for (conexion, idioma, dice) in casos {
        let (mut mesa, _) = Mesa::con(la_busca(conexion));
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.asentar();
        for que in dice.into_iter().chain(["Uno"]) {
            caja_de(&mut mesa, que);
        }
        let donde = format!("{conexion:?} {idioma:?}");
        sin_montarse(&mut mesa, &donde);
        // En «Parlante» el título va de explicación; en «Celulares», su fila.
        mesa.ventana.pestana = Pestana::Parlante;
        for que in [dice[0], dice[2], "Uno"] {
            caja_de(&mut mesa, que);
        }
        sin_montarse(&mut mesa, &donde);
        mesa.ventana.sitio = Sitio::Celulares;
        mesa.asentar();
        caja_de(&mut mesa, idioma.textos().sin_conectar);
        // Sin red manda la red.
        mesa.ventana.sitio = Sitio::Voz;
        mesa.ventana.pestana = Pestana::Voz;
        mesa.vista.borrow_mut().sin_red = true;
        caja_de(&mut mesa, idioma.textos().t_sin_red);
    }
    // Con uno de antes, o sin nombre por el que buscarla, el texto de siempre.
    for de_antes in [|v: &mut Vista| v.equipo = Some(None), |v: &mut Vista| v.con_nombre = false] {
        let (mut mesa, _) = Mesa::con(|v| {
            la_busca(Conexion::Perdida)(v);
            de_antes(v);
        });
        caja_de(&mut mesa, "Revisa el wifi. Se reintenta solo.");
    }
}

/// En Linux, o al irse la red en que se escuchaba, una VPN también cambia la
/// dirección, y ahí no la va a encontrar.
#[test]
fn si_cambio_por_una_vpn_se_dice_que_se_apague() {
    let (mut mesa, _) = Mesa::con(|v| {
        la_busca(Conexion::Mudada)(v);
        v.varias_redes = true;
    });
    caja_de(&mut mesa, "Esta PC cambió de dirección");
    caja_de(&mut mesa, "Esta PC tiene varias redes. Si el celular no llega, apaga la VPN.");
}

/// Lo que va bajo los modos cabe en la escena sin tocarlos, con cualquier letra.
#[test]
fn las_pistas_de_la_busqueda_caben_y_no_mueven_nada() {
    // Las de ancho fijo son las que más ocupan.
    let anchas = ["Courier New", "DejaVu Sans Mono", "Verdana"];
    let mas = |ancha| {
        move |l: Letras, p| {
            let l = l.con_fuente(p, letras::Fuente::Otra(ancha)).con_peso(p, 700).con_cursiva(p, true);
            l.paso(p, 2).expect("de fábrica se puede subir dos")
        }
    };
    let mut letras = vec![("de fábrica", Letras::default())];
    for ancha in letras::instaladas().into_iter().filter(|n| anchas.contains(n)) {
        letras.push((ancha, letras::Parte::TODAS.into_iter().fold(Letras::default(), mas(ancha))));
    }
    assert!(letras.len() > 1, "no hay ninguna ancha con que probar");
    let mut fallos = Vec::new();
    for idioma in [Idioma::Es, Idioma::En] {
        let t = idioma.textos();
        for (nombre, letras) in &letras {
            for (conexion, pista, tamano) in [
                (Conexion::Perdida, t.pista_perdida_busca, 1.0),
                (Conexion::Perdida, t.pista_perdida_busca, 1.5),
                (Conexion::Mudada, t.pista_mudada, 1.0),
                (Conexion::Mudada, t.pista_mudada, 1.5),
            ] {
                let (mut mesa, _) = Mesa::con(la_busca(conexion));
                mesa.ctx.set_zoom_factor(tamano);
                mesa.ventana.ajustes = Ajustes { letras: *letras, ..Ajustes::de_fabrica(idioma) };
                mesa.asentar();
                let donde = format!("{nombre} {conexion:?} {idioma:?} {tamano}");
                // La escena va de 8 a 472; los modos acaban 42 por encima de su pie.
                let caja = caja_de(&mut mesa, pista);
                let hueco = Rect::from_min_max(pos2(10.0, TAMANO[1] - 50.0), pos2(470.0, TAMANO[1] - 8.0));
                if !hueco.contains_rect(caja) {
                    fallos.push(format!("{donde}: «{pista}» no cabe: {caja:?}"));
                }
            }
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

/// Todo lo que se puede abrir en Linux, en los dos idiomas.
#[cfg(target_os = "linux")]
#[test]
fn en_linux_ningun_texto_es_de_windows() {
    for idioma in [Idioma::Es, Idioma::En] {
        let revisar = |mesa: &mut Mesa, donde: &str| {
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            mesa.ventana.captura = captura::CAPTURAR.is_some();
            for (texto, _) in mesa.escrito() {
                for ajeno in ["Windows", "VB-C", "VB-Audio", "CABLE", "«privada»", "“private”"] {
                    assert!(!texto.contains(ajeno), "{donde} {idioma:?}: «{texto}»");
                }
            }
        };
        let (mut mesa, _) = Mesa::con(sin_emparejar);
        revisar(&mut mesa, "emparejar");
        mesa.ventana.no_conecta = true;
        revisar(&mut mesa, "no conecta");
        for cable in [true, false] {
            let (mut mesa, _) = Mesa::con(|v| v.cable = cable);
            mesa.mirar(&[]);
            revisar(&mut mesa, &format!("voz, cable {cable}"));
            let demas = [Pagina::Guia, Pagina::Conecta, Pagina::Cable, Pagina::Acerca];
            for pagina in HOJAS.map(Pagina::Ajustes).into_iter().chain(demas) {
                mesa.mirar(&[pagina]);
                revisar(&mut mesa, &format!("{pagina:?}, cable {cable}"));
            }
        }
        for (n, estado) in LLEGADAS.into_iter().enumerate() {
            let mut mesa = mesa_del_celular(estado);
            revisar(&mut mesa, &format!("llegada {n}"));
        }
    }
}

#[test]
fn sin_cable_la_guia_se_abre_sola_una_vez() {
    let (mut mesa, _) = Mesa::con(|v| v.cable = false);
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
    assert!(mesa.se_lee(super::textos::aqui("Instala VB-CABLE", "Falta el micrófono virtual")));
    mesa.tecla(Key::Escape);
    mesa.asentar();
    assert_eq!(mesa.arriba(), None);
}

/// Se busca el cable cada tanto: que falte un instante no cambia la pantalla.
#[test]
fn si_el_cable_ya_estaba_la_guia_solo_se_abre_hablando() {
    let (mut mesa, _) = Mesa::con(|v| (v.cable, v.mic) = (true, Mic::Apagado));
    mesa.asentar();
    mesa.vista.borrow_mut().cable = false;
    mesa.asentar();
    assert_eq!(mesa.arriba(), None);
    mesa.vista.borrow_mut().mic = Mic::Encendido;
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
}

/// En Linux la guía solo habla del micrófono: aún no se captura el sonido.
#[cfg(windows)]
#[test]
fn la_guia_cambia_con_lo_que_se_quiere_hacer() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(INTERROGANTE.0, INTERROGANTE.1);
    assert!(mesa.se_lee("Cómo configurarlo") && mesa.se_lee("En tu app elige «CABLE Output»"));
    mesa.tocar_texto("Los dos");
    assert!(mesa.se_lee("Ponte audífonos y enciende los dos"));
    mesa.tocar_texto("Parlante");
    assert!(mesa.se_lee("Enciende el parlante") && !mesa.se_lee("VB-CABLE"));
    mesa.tocar_texto("Celular → PC");
    assert!(mesa.se_lee("En el celular elige «Enviar»"));
    assert!(mesa.mandado().is_empty(), "mirar la guía no enciende nada");
    // Solo su botón enciende el parlante de la PC.
    mesa.tocar_texto("PC → celular");
    mesa.tocar_texto("Oír en el celular");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Parlante(true)]));
}

const TUERCA: (f32, f32) = (668.0, 24.0);
const INTERROGANTE: (f32, f32) = (638.0, 24.0);
const HOJAS: [Hoja; 11] = [
    Hoja::Portada,
    Hoja::Voz,
    Hoja::Ruido,
    Hoja::Fino,
    Hoja::Efectos,
    Hoja::Conexion,
    Hoja::Ventana,
    Hoja::Atajo,
    Hoja::Letras,
    Hoja::Partes,
    Hoja::OtraFuente,
];
const TEMAS: [Tema; 4] =
    [Tema::Microfono, Tema::Parlante { del_celular: false }, Tema::Parlante { del_celular: true }, Tema::Dos];

/// Cómo puede estar el celular mientras se miran la ayuda y los ajustes.
const ESTADOS: [fn(&mut Vista); 6] = [
    |_| {},
    |v| (v.parlante, v.oido) = (true, true),
    |v| v.cable = false,
    |v| v.usado = Some((Clase::Bluetooth, false, "Audífonos".into())),
    |v| (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado),
    // Lejos y con un nombre que no cabe.
    |v| {
        (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado);
        for ficha in v.fichas.values_mut() {
            ficha.apodo = "El celular de la sala de reuniones".into();
        }
    },
];

/// Cada página, con las que quedan debajo.
fn caminos() -> Vec<Vec<Pagina>> {
    let de = |hojas: &[Hoja]| hojas.iter().map(|&h| Pagina::Ajustes(h)).collect::<Vec<_>>();
    let mut todos = vec![vec![Pagina::Guia], vec![Pagina::Guia, Pagina::Conecta], vec![Pagina::Guia, Pagina::Acerca]];
    todos.push(vec![Pagina::Guia, Pagina::Conecta, Pagina::Cable]);
    todos.extend([de(&[Hoja::Portada]), de(&[Hoja::Portada, Hoja::Ruido, Hoja::Fino])]);
    todos.extend(
        [Hoja::Voz, Hoja::Ruido, Hoja::Efectos, Hoja::Conexion, Hoja::Ventana, Hoja::Atajo]
            .map(|h| de(&[Hoja::Portada, h])),
    );
    let letras = [Hoja::Portada, Hoja::Letras, Hoja::Partes, Hoja::OtraFuente];
    todos.extend((2..=letras.len()).map(|n| de(&letras[..n])));
    todos.push(vec![Pagina::Ajustes(Hoja::Portada), Pagina::Acerca]);
    todos
}

#[test]
fn volver_y_escape_suben_un_nivel_desde_cada_pagina() {
    let maneras: [fn(&mut Mesa); 2] = [|m| m.tocar_texto_de_la_barra("Volver"), |m| m.tecla(Key::Escape)];
    for camino in caminos() {
        for (n, volver) in maneras.iter().enumerate() {
            let (mut mesa, _) = Mesa::nueva();
            mesa.ventana.ir(Sitio::Celulares);
            mesa.mirar(&camino);
            for queda in (0..camino.len()).rev() {
                volver(&mut mesa);
                mesa.asentar();
                let debajo = queda.checked_sub(1).map(|i| camino[i]);
                assert_eq!(mesa.arriba(), debajo, "manera {n}, {camino:?}");
            }
            // Y se queda donde se estaba antes de abrir nada.
            assert!(mesa.ventana.sitio == Sitio::Celulares && mesa.se_lee("Olvidar"));
        }
    }
}

#[test]
fn la_tuerca_y_la_ayuda_cierran_lo_suyo_desde_cualquier_pagina() {
    for camino in caminos() {
        let (mut mesa, _) = Mesa::nueva();
        let suyo = if camino[0] == Pagina::Guia { INTERROGANTE } else { TUERCA };
        mesa.mirar(&camino);
        mesa.tocar(suyo.0, suyo.1);
        assert_eq!(mesa.arriba(), None, "{camino:?}");

        // El otro se abre encima, y al cerrarlo se sigue en la misma página.
        let otro = if suyo == TUERCA { INTERROGANTE } else { TUERCA };
        mesa.mirar(&camino);
        mesa.tocar(otro.0, otro.1);
        assert_ne!(mesa.arriba(), camino.last().copied());
        mesa.tocar(otro.0, otro.1);
        assert_eq!(mesa.arriba(), camino.last().copied(), "{camino:?}");
    }
}

#[test]
fn emparejando_la_tuerca_abre_los_ajustes_y_se_vuelve_al_codigo() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    mesa.tocar(INTERROGANTE.0, INTERROGANTE.1);
    assert_eq!(mesa.arriba(), None, "los pasos ya están delante");
    mesa.tocar(TUERCA.0, TUERCA.1);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
    assert!(!mesa.se_lee("La app en tu celular"));
    mesa.tocar_texto_de_la_barra("Volver");
    assert!(mesa.arriba().is_none() && mesa.se_lee("La app en tu celular"));
    assert!(mesa.mandado().is_empty(), "el código sigue sirviendo");
}

#[test]
fn la_primera_vez_dejar_la_ayuda_la_da_por_leida_una_sola_vez() {
    let maneras: [fn(&mut Mesa); 4] = [
        |m| m.tocar_texto("Entendido"),
        |m| m.tocar_texto_de_la_barra("Volver"),
        |m| m.tecla(Key::Escape),
        |m| m.tocar(INTERROGANTE.0, INTERROGANTE.1),
    ];
    for (n, dejar) in maneras.into_iter().enumerate() {
        let (mut mesa, _) = Mesa::con(|v| v.recien = true);
        mesa.asentar();
        assert_eq!(mesa.arriba(), Some(Pagina::Guia), "se abre sola");
        // Ir a otra página y volver no es dejarla.
        mesa.tocar_texto("Acerca de RustWaves");
        mesa.tocar_texto_de_la_barra("Volver");
        mesa.tocar(TUERCA.0, TUERCA.1);
        mesa.tocar_texto_de_la_barra("Volver");
        assert!(mesa.mandado().is_empty(), "manera {n}");
        dejar(&mut mesa);
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Entendido]), "manera {n}");
        mesa.asentar();
        assert_eq!(mesa.arriba(), None, "no se vuelve a abrir");
        // La segunda vez ya no hay nada que dar por leído.
        mesa.vista.borrow_mut().recien = false;
        mesa.tocar(INTERROGANTE.0, INTERROGANTE.1);
        dejar(&mut mesa);
        assert!(mesa.arriba().is_none() && mesa.mandado().is_empty(), "manera {n}");
    }
}

#[test]
fn si_no_conecta_se_abre_desde_su_paso_y_se_vuelve_a_la_guia() {
    let (mut mesa, _) = Mesa::con(|v| (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado));
    mesa.tocar(INTERROGANTE.0, INTERROGANTE.1);
    mesa.tocar_texto("¿No conecta?");
    assert_eq!(mesa.arriba(), Some(Pagina::Conecta));
    assert!(mesa.se_lee("Buscando tu celular") && !mesa.se_lee("Seguir con la guía"));
    // Al llegar el celular se dice, y se sigue.
    mesa.vista.borrow_mut().conexion = Conexion::Conectado;
    mesa.tocar_texto("Seguir con la guía");
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
}

/// «Conectar por cable», sin celular. Con `usb`, la PC escucha en el internet
/// que comparte el celular.
fn en_el_cable(usb: bool, cambiar: impl FnOnce(&mut Vista)) -> Mesa {
    let (mut mesa, _) = Mesa::con(|v| {
        (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
        v.direccion = "10.0.0.2:47800".parse().ok();
        cambiar(v);
    });
    mesa.ventana.es_usb = if usb { |_| true } else { |_| false };
    mesa.mirar(&[Pagina::Guia, Pagina::Conecta, Pagina::Cable]);
    mesa
}

/// Como si ya hubiera pasado lo que se le da al celular para conectar solo.
fn pasa_la_espera_del_codigo(mesa: &mut Mesa) {
    mesa.ventana.cable.sin_celular = Some(Instant::now() - Duration::from_secs(5));
    mesa.asentar();
}

#[test]
fn el_cable_se_abre_desde_no_conecta_y_se_vuelve() {
    let (mut mesa, _) = Mesa::con(|v| (v.conexion, v.mic) = (Conexion::Fuera, Mic::Apagado));
    mesa.mirar(&[Pagina::Guia, Pagina::Conecta]);
    mesa.tocar_texto("Conectar por cable");
    assert_eq!(mesa.arriba(), Some(Pagina::Cable));
    assert!(mesa.se_lee("Ayuda › Conectar por cable") && mesa.se_lee("Ojo con tus datos móviles"));
    mesa.tocar_texto_de_la_barra("Volver");
    assert_eq!(mesa.arriba(), Some(Pagina::Conecta));
}

#[test]
fn sin_cable_se_espera_y_luego_dice_que_mirar_sin_pedir_codigo() {
    for (idioma, espera, mira, datos) in [
        (Idioma::Es, "Esperando tu celular", "Windows no reconoce el celular", "Ojo con tus datos móviles"),
        (Idioma::En, "Waiting for your phone", "Windows doesn't recognize", "Watch your mobile data"),
    ] {
        let mut mesa = en_el_cable(false, |_| {});
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.asentar();
        // En Linux no se sabe si hay cable.
        if cfg!(windows) {
            assert!(mesa.se_lee(espera) && !mesa.se_lee(mira) && mesa.se_lee(datos));
            sin_montarse(&mut mesa, &format!("cable, esperando {idioma:?}"));
            mesa.ventana.cable.sin_cable = Some(Instant::now() - Duration::from_secs(10));
            mesa.asentar();
            assert!(mesa.se_lee(mira) && mesa.se_lee(datos));
            sin_montarse(&mut mesa, &format!("cable, qué mirar {idioma:?}"));
        }
        assert!(mesa.mandado().is_empty(), "sin cable no se abre ningún código");
    }
}

#[test]
fn con_el_cable_el_codigo_sale_si_no_llega_solo_y_se_anula_al_salir() {
    let mut mesa = en_el_cable(true, |_| {});
    assert!(mesa.mandado().is_empty(), "antes se le da tiempo a conectar solo");
    pasa_la_espera_del_codigo(&mut mesa);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Invitar]));
    mesa.vista.borrow_mut().invitacion = Some(("rustwaves1:prueba".into(), Instant::now() + Duration::from_secs(108)));
    mesa.asentar();
    assert!(mesa.se_lee("Falta el último paso") && mesa.se_lee("Vence en 1:4"));
    assert_eq!(mesa.arriba(), Some(Pagina::Cable));
    sin_montarse(&mut mesa, "cable, código");
    mesa.tecla(Key::Escape);
    mesa.asentar();
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Entendido]), "el código no queda abierto");
}

/// Escondida al icono, el código no se queda abierto sin que se vea.
#[test]
fn al_esconder_la_ventana_el_codigo_del_cable_se_anula() {
    let mut mesa = en_el_cable(true, |_| {});
    pasa_la_espera_del_codigo(&mut mesa);
    mesa.vista.borrow_mut().invitacion = Some(("rustwaves1:prueba".into(), Instant::now() + Duration::from_secs(108)));
    mesa.asentar();
    mesa.mandado();
    // Como lo deja la X: un último cuadro, ya escondida.
    (mesa.ventana.escondida, mesa.ventana.ultimo) = (true, true);
    mesa.cuadro(Vec::new());
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Entendido]));
}

#[test]
fn por_wifi_no_es_por_cable_y_por_cable_se_dice() {
    let mut wifi = en_el_cable(false, |v| v.conexion = Conexion::Conectado);
    assert!(!wifi.se_lee("Conectado por cable"));
    for (idioma, dice, quien) in
        [(Idioma::Es, "Conectado por cable", "Conectado con Uno."), (Idioma::En, "Connected by cable", "Connected to Uno.")]
    {
        let mut mesa = en_el_cable(true, |v| v.conexion = Conexion::Conectado);
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.asentar();
        assert!(mesa.se_lee(dice) && mesa.se_lee(quien));
        sin_montarse(&mut mesa, &format!("cable, conectado {idioma:?}"));
        assert!(mesa.mandado().is_empty());
    }
}

/// Emparejado por el código de la página, no se salta a la guía.
#[test]
fn al_leer_el_codigo_del_cable_se_sigue_en_la_pagina() {
    let mut mesa = en_el_cable(true, |_| {});
    pasa_la_espera_del_codigo(&mut mesa);
    mesa.mandado();
    let mut vista = mesa.vista.borrow_mut();
    (vista.conexion, vista.recien, vista.invitacion) = (Conexion::Conectado, true, None);
    drop(vista);
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Cable));
    assert!(mesa.se_lee("Conectado por cable") && mesa.mandado().is_empty());
}

/// La red pública de la PC se dice, con su botón, y no se saca código.
#[cfg(windows)]
#[test]
fn con_la_red_del_cable_publica_se_ofrece_cambiarla() {
    for (idioma, dice) in [(Idioma::Es, "como red pública"), (Idioma::En, "set as public")] {
        let mut mesa = en_el_cable(true, |_| {});
        mesa.ventana.revision = Revision::con(Arc::new(Fingido { publica: true, ..Fingido::default() }));
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        let mut leido = false;
        for _ in 0..300 {
            mesa.cuadro(Vec::new());
            leido = mesa.escrito().iter().any(|(t, _)| t.contains(dice));
            if leido {
                break;
            }
            sleep(Duration::from_millis(10));
        }
        assert!(leido, "{idioma:?}");
        sin_montarse(&mut mesa, &format!("cable, red pública {idioma:?}"));
        mesa.mandado();
        pasa_la_espera_del_codigo(&mut mesa);
        assert!(mesa.mandado().is_empty());
        // Si el código ya estaba pedido cuando se supo, se anula.
        mesa.ventana.cable.invito = true;
        mesa.cuadro(Vec::new());
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Entendido]));
    }
}

/// Sigue pasando cuadros mientras contesta el hilo que pregunta.
#[cfg(windows)]
fn esperar(mesa: &mut Mesa, que: &str) {
    for _ in 0..300 {
        mesa.cuadro(Vec::new());
        if mesa.se_lee(que) {
            return;
        }
        sleep(Duration::from_millis(10));
    }
    panic!("no se lee «{que}»");
}

/// «¿No conecta?» sin celular, sobre ese sistema de mentira.
fn mirando_por_que(sistema: Fingido, cambiar: impl FnOnce(&mut Vista)) -> Mesa {
    let (mut mesa, _) = Mesa::con(|v| {
        (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
        cambiar(v);
    });
    mesa.ventana.revision = Revision::con(Arc::new(sistema));
    mesa.mirar(&[Pagina::Guia, Pagina::Conecta]);
    mesa
}

#[test]
fn no_conecta_con_todo_mal_no_monta_un_texto_sobre_otro() {
    // En Linux no se sabe si la red es pública.
    let dicen = if cfg!(windows) {
        [(Idioma::Es, "como red pública"), (Idioma::En, "as a public network")]
    } else {
        [(Idioma::Es, "Otra copia"), (Idioma::En, "Another copy")]
    };
    for (idioma, dice) in dicen {
        let sistema = Fingido { publica: true, sin_regla: true.into(), ..Fingido::default() };
        let mut mesa = mirando_por_que(sistema, |v| (v.cable, v.ocupado) = (false, Some(Ocupante::Copia(7))));
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        sleep(Duration::from_millis(200));
        mesa.asentar();
        assert!(mesa.escrito().iter().any(|(texto, _)| texto.contains(dice)), "{idioma:?}");
        sin_montarse(&mut mesa, &format!("todo mal {idioma:?}"));
    }
}

/// Sin tocarlo: escribiría en el portapapeles de verdad.
#[cfg(windows)]
#[test]
fn copiar_informe_dice_copiado_un_momento() {
    for (idioma, antes, despues) in [(Idioma::Es, "Copiar informe", "Copiado"), (Idioma::En, "Copy report", "Copied")] {
        let mut mesa = mirando_por_que(Fingido::default(), |_| {});
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.asentar();
        assert!(mesa.se_lee(antes) && !mesa.se_lee(despues));
        mesa.ventana.revision.copiado = Some(Instant::now() + Duration::from_secs(5));
        mesa.asentar();
        assert!(mesa.se_lee(despues) && !mesa.se_lee(antes));
        sin_montarse(&mut mesa, &format!("copiado {idioma:?}"));
        mesa.ventana.revision.copiado = Some(Instant::now() - Duration::from_secs(2));
        mesa.asentar();
        assert!(mesa.se_lee(antes));
    }
}

/// Cerrar y abrir no sirve si el puerto lo tiene otro: la X solo esconde.
#[test]
fn si_otro_tiene_el_puerto_la_pantalla_principal_dice_que_hacer() {
    let casos = [
        (Some(Ocupante::Copia(7)), "Hay otro RustWaves abierto", "Another RustWaves is open"),
        (Some(Ocupante::Otro), "Otro programa, o un RustWaves", "Another program, or an older"),
        (None, "Cierra RustWaves y ábrelo", "Close RustWaves and open it"),
    ];
    for (ocupado, es, en) in casos {
        for (idioma, dice) in [(Idioma::Es, es), (Idioma::En, en)] {
            let (mut mesa, _) = Mesa::con(|v| {
                (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
                (v.sin_escucha, v.ocupado) = (true, ocupado);
            });
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            mesa.asentar();
            assert!(mesa.escrito().iter().any(|(texto, _)| texto.contains(dice)), "{ocupado:?} {idioma:?}");
            sin_montarse(&mut mesa, &format!("{ocupado:?} {idioma:?}"));
        }
    }
}

#[test]
fn con_todo_bien_y_sin_celular_a_los_diez_segundos_dice_que_mirar() {
    for (idioma, falta) in [(Idioma::Es, "Falta mirar esto"), (Idioma::En, "Still to check")] {
        let mut mesa = mirando_por_que(Fingido::default(), |_| {});
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        sleep(Duration::from_millis(200));
        mesa.asentar();
        assert!(!mesa.se_lee(falta) && mesa.ventana.revision.bien_desde.is_some());
        mesa.ventana.revision.bien_desde = Some(Instant::now() - Duration::from_secs(10));
        mesa.asentar();
        assert!(mesa.se_lee(falta));
        sin_montarse(&mut mesa, &format!("qué mirar {idioma:?}"));
    }
}

#[cfg(windows)]
#[test]
fn arreglar_solo_se_pone_verde_si_la_regla_quedo() {
    for niega in [false, true] {
        let sistema = Fingido { sin_regla: true.into(), niega, ..Fingido::default() };
        let mut mesa = mirando_por_que(sistema, |_| {});
        esperar(&mut mesa, "Windows no deja entrar al celular.");
        mesa.tocar_texto("Arreglar");
        esperar(&mut mesa, if niega { "Windows no deja entrar al celular." } else { "Deja pasar a RustWaves." });
    }
}

#[cfg(windows)]
#[test]
fn instalar_lleva_al_paso_del_cable() {
    let mut mesa = mirando_por_que(Fingido::default(), |v| v.cable = false);
    mesa.tocar_texto("Instalar");
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
    assert!(mesa.se_lee("Instala VB-CABLE"));
}

#[test]
fn el_movimiento_no_estorba_al_toque_siguiente() {
    let (mut mesa, _) = Mesa::nueva();
    // Sin esperar: la portada, «Ruido y pitidos», «Ajuste fino» y de vuelta.
    mesa.pulsar(TUERCA.0, TUERCA.1);
    mesa.pulsar(290.0, 310.0);
    mesa.pulsar(370.0, 235.0);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Fino)));
    mesa.pulsar(235.0, 24.0);
    mesa.pulsar(235.0, 24.0);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
}

/// En «Cómo suena tu voz», con «Mi ajuste» y un volumen propio.
fn mesa_de_voz() -> Mesa {
    let (mut mesa, _) = Mesa::nueva();
    mesa.ventana.fuente.mezcla().ajustar(AjustesVoz { volumen: 70, ..Default::default() }, voz::VOLUMEN);
    mesa.tocar(TUERCA.0, TUERCA.1);
    mesa.tocar_texto("Cómo suena tu voz");
    mesa
}

const CAMBIO: &str = "cambió tus ajustes.";

#[test]
fn deshacer_vuelve_a_mi_ajuste_y_a_un_modo_con_nombre() {
    let mut mesa = mesa_de_voz();
    let suya = mesa.ventana.fuente.mezcla().voz();
    assert!(suya.perfil == Perfil::Propio && !mesa.se_lee(CAMBIO));
    mesa.tocar_texto("Llamada");
    let llamada = mesa.ventana.fuente.mezcla().voz();
    assert!(llamada != suya && mesa.se_lee("«Llamada» cambió tus ajustes."));
    mesa.mandado();
    mesa.tocar_texto("Deshacer");
    assert_eq!(mesa.ventana.fuente.mezcla().voz(), suya);
    let (_, campos) = mesa.ajuste();
    assert_eq!(campos, voz::TODOS & !voz::PERFIL);
    assert!(!mesa.se_lee(CAMBIO), "deshecho, ya no hay nada que deshacer");

    // De un modo con nombre a otro, vuelve al primero.
    mesa.tocar_texto("Llamada");
    mesa.tocar_texto("Grabación");
    assert!(mesa.se_lee("«Grabación» cambió tus ajustes."));
    mesa.mandado();
    mesa.tocar_texto("Deshacer");
    assert_eq!(mesa.ventana.fuente.mezcla().voz(), llamada);
    assert_eq!(mesa.ajuste().1, voz::PERFIL);
}

#[test]
fn deshacer_se_olvida_cuando_toca() {
    let otro = Identidad::nueva().unwrap().huella();
    type Olvido<'a> = (&'static str, &'a dyn Fn(&mut Mesa));
    let olvidos: [Olvido; 5] = [
        ("mover otro control", &|m| m.tocar(120.0, 421.0)),
        ("moverlo en el celular", &|m| {
            m.ventana.fuente.mezcla().ajustar(AjustesVoz { volumen: 12, ..Default::default() }, voz::VOLUMEN);
        }),
        ("cambiar de celular", &|m| {
            let mut v = m.vista.borrow_mut();
            v.conocidos.push(otro);
            v.huella = Some(otro);
        }),
        ("desconectarse", &|m| m.vista.borrow_mut().conexion = Conexion::Fuera),
        ("cerrar los ajustes", &|m| m.tocar(TUERCA.0, TUERCA.1)),
    ];
    for (como, olvidar) in olvidos {
        let mut mesa = mesa_de_voz();
        mesa.tocar_texto("Llamada");
        // Ir a otra página de los ajustes y volver no lo olvida.
        mesa.tocar_texto_de_la_barra("Volver");
        mesa.tocar_texto("Cómo suena tu voz");
        assert!(mesa.se_lee(CAMBIO), "{como}");
        olvidar(&mut mesa);
        mesa.cuadro(Vec::new());
        assert!(mesa.ventana.deshacer.is_none(), "{como}");
    }
}

#[test]
fn sin_cambiar_nada_no_se_ofrece_deshacer() {
    let mut mesa = mesa_de_voz();
    mesa.tocar_texto("Llamada");
    mesa.tocar_texto_de_la_barra("Volver");
    mesa.tocar_texto_de_la_barra("Volver");
    mesa.tocar(TUERCA.0, TUERCA.1);
    mesa.tocar_texto("Cómo suena tu voz");
    mesa.mandado();
    // «Mi ajuste» se queda con lo que hay.
    mesa.tocar_texto("Mi ajuste");
    assert_eq!(mesa.ajuste().1, voz::PERFIL);
    assert!(!mesa.se_lee(CAMBIO));
}

#[test]
fn escucharme_dice_lo_que_queda_y_se_para() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
    mesa.tocar_texto("Escucharme");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Prueba)]));
    mesa.ventana.fuente.mezcla().fijar_modo(Modo::Prueba);
    assert!(mesa.se_lee("Te oyes en esta PC."));
    mesa.tocar_texto("Parar · 8 s");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Vivo)]));
}

#[test]
fn sin_tratar_se_apaga_por_bluetooth() {
    for (clase, puede) in [(Clase::Bluetooth, false), (Clase::Celular, true)] {
        let (mut mesa, _) = Mesa::con(|v| v.usado = Some((clase, false, String::new())));
        mesa.mirar(&[Pagina::Ajustes(Hoja::Ruido)]);
        mesa.tocar_texto("Sin tratar");
        assert_eq!(mesa.mandado().len(), usize::from(puede));
    }
}

#[test]
fn el_idioma_y_la_luz_cambian_al_tocarlos() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(TUERCA.0, TUERCA.1);
    mesa.tocar_texto("Idioma y ventana");
    mesa.tocar(734.0, 290.0);
    assert!(!mesa.ventana.ajustes.luz);
    mesa.tocar_texto("English");
    assert!(mesa.se_lee("Settings › Language and window"));
    let _ = std::fs::remove_dir_all(&mesa.ventana.carpeta);
}

#[test]
fn los_ajustes_piden_justo_lo_que_se_toca() {
    let (mut mesa, _) = Mesa::nueva();
    mesa.tocar(TUERCA.0, TUERCA.1);
    mesa.tocar_texto("Cómo suena tu voz");
    assert!(mesa.mandado().is_empty(), "mirar no cambia nada");

    // «Igualar la voz», y volver a dejarla.
    for (que, nivelar, lejos) in [("Normal", true, false), ("De lejos", true, true), ("No", false, false)] {
        mesa.tocar_texto(que);
        let (voz, campos) = mesa.ajuste();
        assert!((voz.nivelar, voz.lejos) == (nivelar, lejos) && campos == voz::NIVELAR | voz::LEJOS);
    }
    mesa.tocar_texto("Llamada");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.perfil == Perfil::Llamada && campos == voz::PERFIL);

    // Con la captura «Limpia» los pitidos los apaga el celular: aquí no se toca.
    mesa.tocar_texto_de_la_barra("Volver");
    mesa.tocar_texto("Ruido y pitidos");
    // «Llamada» dejó puesta la limpieza.
    mesa.tocar(734.0, 276.0);
    let (voz, campos) = mesa.ajuste();
    assert!(!voz.limpiar && campos == voz::LIMPIAR);
    mesa.tocar(330.0, 355.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.ruido > 80 && campos == voz::RUIDO);
    mesa.tocar_texto("Firme");
    assert!(mesa.mandado().is_empty());

    // Sin tratar, se puede elegir; y el ruido no baja del mínimo.
    mesa.tocar_texto("Sin tratar");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.captura == Captura::SinTratar && campos == voz::CAPTURA);
    mesa.tocar(30.0, 355.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.ruido == voz::RUIDO_MINIMO && campos == voz::RUIDO);
    mesa.tocar(30.0, 355.0);
    assert!(mesa.mandado().is_empty());
    mesa.tocar_texto("Firme");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.acople == Acople::Firme && campos == voz::ACOPLE);

    // «Ajuste fino»: así «No» queda apagado en las dos filas.
    mesa.tocar_texto("Ajuste fino");
    mesa.tocar(464.0, 289.0);
    mesa.tocar(464.0, 370.0);
    assert!(mesa.mandado().is_empty());
    mesa.tocar(704.0, 289.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.graves == Graves::Hz150 && campos == voz::GRAVES);
    // Cuanto más se quita, más bajo es el corte. Sin tratar, ya estaba en «Poco».
    for (x, agudos) in [(624.0, Agudos::K12), (704.0, Agudos::K8), (544.0, Agudos::K16)] {
        mesa.tocar(x, 370.0);
        let (voz, campos) = mesa.ajuste();
        assert!(voz.agudos == agudos && campos == voz::AGUDOS);
    }

    mesa.mirar(&[Pagina::Ajustes(Hoja::Efectos)]);
    mesa.tocar_texto("Eco");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.efecto == Efecto::Eco && campos == voz::EFECTO);
    mesa.mirar(&[Pagina::Ajustes(Hoja::Conexion)]);
    mesa.tocar_texto("Estable");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.respuesta == Respuesta::Estable&& campos == voz::RESPUESTA);
    mesa.tocar_texto("Alta");
    let (voz, campos) = mesa.ajuste();
    assert!(voz.calidad == Calidad::Alta && campos == voz::CALIDAD);
}

#[test]
fn de_lejos_deja_puesta_la_limpieza_y_lo_dice() {
    let (mut mesa, _) = Mesa::nueva();
    let lejos = AjustesVoz { lejos: true, captura: Captura::Natural, ..Default::default() };
    mesa.ventana.fuente.mezcla().ajustar(lejos, voz::LEJOS | voz::CAPTURA);
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
    assert!(mesa.se_lee("Limpia mientras hablas"));
    mesa.mirar(&[Pagina::Ajustes(Hoja::Voz)]);
    assert!(mesa.se_lee("Con «Natural» sube menos, para que no pite."));
    mesa.mirar(&[Pagina::Ajustes(Hoja::Ruido)]);
    assert!(mesa.se_lee("Puesto por «De lejos», en «Cómo suena tu voz».") && mesa.se_lee("puesto"));
    // Aquí no se apaga; al dejar «De lejos» vuelve a como estaba.
    mesa.tocar(734.0, 276.0);
    assert!(mesa.mandado().is_empty());
    mesa.ventana.fuente.mezcla().ajustar(AjustesVoz::default(), voz::NIVELAR | voz::LEJOS);
    mesa.mirar(&[Pagina::Ajustes(Hoja::Ruido)]);
    mesa.tocar(734.0, 276.0);
    let (voz, campos) = mesa.ajuste();
    assert!(voz.limpiar && campos == voz::LIMPIAR);
}

#[test]
fn renombrar_y_olvidar_desde_la_lista() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    assert_eq!(mesa.ventana.sitio, Sitio::Celulares);

    mesa.tocar(553.0, 421.0);
    mesa.cuadro(vec![Event::Text(" mio".into())]);
    mesa.tocar(686.0, 421.0);
    match mesa.mandado().as_slice() {
        [Orden::Renombrar(h, nombre)] => assert!(*h == huella && nombre == "Uno mio", "{nombre}"),
        otras => panic!("se esperaba un nombre y salió {}", otras.len()),
    }

    // Dos toques seguidos no olvidan: hay que dar tiempo a leer.
    mesa.tocar(686.0, 421.0);
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_none());
    sleep(Duration::from_millis(550));
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_some() && mesa.mandado().is_empty());
    sleep(Duration::from_millis(650));
    mesa.cuadro(Vec::new());
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Olvidar(h)] if *h == huella));
}

#[cfg(windows)]
#[test]
fn el_permiso_de_controlar_se_da_y_se_quita_en_celulares() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    // El interruptor, a la derecha de su texto.
    let escrito = mesa.escrito();
    let caja = |que: &str| escrito.iter().find(|(t, _)| t == que).expect("no está").1;
    let (dice, abajo) = (caja("Puede controlar esta PC"), caja("Música y volumen. Nada más."));
    let boton = caja("Cambiar nombre");
    assert!(abajo.max.y < boton.min.y && dice.max.y <= abajo.min.y + 1.0, "{dice:?} {abajo:?} {boton:?}");
    let y = (dice.min.y + abajo.max.y) / 2.0;
    let x = caja("Olvidar").center().x + 58.0;
    mesa.tocar(x, y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Controla(h, true)] if *h == huella));
    mesa.vista.borrow_mut().fichas.get_mut(&huella).unwrap().controla = true;
    mesa.tocar(x, y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Controla(h, false)] if *h == huella));
}

#[test]
fn al_primer_cuadro_dice_que_version_abrio_y_no_lo_repite() {
    let (mut mesa, _) = Mesa::nueva();
    let senal = std::env::temp_dir().join(format!("rustwaves-senal-{}", std::process::id()));
    let _ = std::fs::remove_file(&senal);
    mesa.ventana.avisar_abierto = Some(senal.clone());
    mesa.cuadro(Vec::new());
    assert_eq!(std::fs::read_to_string(&senal).ok(), Some(novedad::Version::ESTA.to_string()));
    std::fs::remove_file(&senal).unwrap();
    mesa.cuadro(Vec::new());
    assert!(!senal.exists());
}

/// Un icono de mentira: hace lo que se le deja puesto y apunta lo que se le dice.
#[derive(Clone, Default)]
struct RelojFalso {
    puesto: Rc<Cell<bool>>,
    pedidos: Rc<RefCell<Vec<Evento>>>,
    contado: Rc<RefCell<Vec<(Estado, String)>>>,
    avisos: Rc<RefCell<Vec<String>>>,
    despedido: Rc<Cell<bool>>,
    /// El atajo: lo que se le pidió a Windows y si las da, lo que se pulsa y lo
    /// que escribe, y los cartelitos y tonos. Las de enviar van aparte.
    pedidas: Rc<RefCell<Vec<Option<Teclas>>>>,
    pedidas_enviar: Rc<RefCell<Vec<Option<Teclas>>>>,
    ocupadas: Rc<Cell<bool>>,
    pulsada: Rc<Cell<Option<Teclas>>>,
    escribe: Rc<Cell<Option<char>>>,
    carteles: Rc<RefCell<Vec<(Cartel, String)>>>,
    tonos: Rc<RefCell<Vec<Cartel>>>,
    /// La llamada: las teclas que siguen abajo, cuántas veces tomó el frente y si hay
    /// algo copiado.
    apretadas: Rc<RefCell<Vec<u16>>>,
    al_frente: Rc<Cell<u32>>,
    copiado: Rc<Cell<bool>>,
    /// Si hay isla, si está escondida y lo que se le contó.
    isla: Rc<Cell<bool>>,
    isla_escondida: Rc<Cell<bool>>,
    a_la_isla: Rc<RefCell<Vec<ParaIsla>>>,
}

impl Reloj for RelojFalso {
    fn puesto(&self) -> bool {
        self.puesto.get()
    }

    fn evento(&self) -> Option<Evento> {
        self.pedidos.borrow_mut().pop()
    }

    fn contar(&mut self, estado: Estado, linea: &str) {
        self.contado.borrow_mut().push((estado, linea.into()));
    }

    fn avisar(&self, titulo: &str, _que: &str) {
        self.avisos.borrow_mut().push(titulo.into());
    }

    fn avisar_ya(&self, titulo: &str, _que: &str) {
        self.avisos.borrow_mut().push(format!("ya: {titulo}"));
    }

    fn retirar_aviso(&self) {
        self.avisos.borrow_mut().push("retirar".into());
    }

    fn despedirse(&self) {
        self.despedido.set(true);
    }

    fn atajo(&self, cual: atajo::Cual, teclas: Option<Teclas>) -> bool {
        let pedidas = [&self.pedidas, &self.pedidas_enviar][cual.lugar()];
        pedidas.borrow_mut().push(teclas);
        teclas.is_none() || !self.ocupadas.get()
    }

    fn apretadas(&self, teclas: &[u16]) -> bool {
        self.apretadas.borrow().iter().any(|t| teclas.contains(t))
    }

    fn al_frente(&self) {
        self.al_frente.set(self.al_frente.get() + 1);
    }

    fn hay_copiado(&self) -> bool {
        self.copiado.get()
    }

    fn pulsada(&self) -> Option<Teclas> {
        self.pulsada.get()
    }

    fn escribe(&self, _teclas: Teclas) -> Option<char> {
        self.escribe.get()
    }

    fn cartel(&self, cartel: Cartel, texto: &str) {
        self.carteles.borrow_mut().push((cartel, texto.into()));
    }

    fn tono(&self, cartel: Cartel) {
        self.tonos.borrow_mut().push(cartel);
    }

    fn isla(&self) -> bool {
        self.isla.get()
    }

    fn isla_a_la_vista(&self) -> bool {
        self.isla.get() && !self.isla_escondida.get()
    }

    fn contar_a_la_isla(&self, estado: &ParaIsla) {
        self.a_la_isla.borrow_mut().push(estado.clone());
    }
}

/// Un pedido de la isla y lo que se le mandó al motor.
fn pide_la_isla(mesa: &mut Mesa, reloj: &RelojFalso, que: Pide) -> Vec<Orden> {
    reloj.pedidos.borrow_mut().push(Evento::Isla(que));
    mesa.cuadro(Vec::new());
    mesa.mandado()
}

#[test]
fn la_isla_no_puede_encender_el_microfono() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    reloj.isla.set(true);
    mesa.ventana.fuente.mezcla().fijar_modo(Modo::Silenciado);
    mesa.cuadro(Vec::new());
    assert_eq!(reloj.a_la_isla.borrow().last().unwrap().mic, MicDicho::Silencio);
    // Se apagó después de contárselo: manda lo de ahora.
    mesa.vista.borrow_mut().mic = Mic::Apagado;
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).is_empty());
    mesa.vista.borrow_mut().mic = Mic::Llamada;
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).is_empty());
    // Con la salida caída tampoco: el silencio se queda puesto.
    (mesa.vista.borrow_mut().mic, mesa.vista.borrow_mut().sin_salida) = (Mic::Encendido, true);
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).is_empty());
    mesa.vista.borrow_mut().sin_salida = false;
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).as_slice(), [Orden::Modo(Modo::Vivo)]));
    // Oírse a uno mismo no es estar en silencio.
    mesa.ventana.fuente.mezcla().fijar_modo(Modo::Prueba);
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).is_empty());
    mesa.ventana.saliendo = Some(Instant::now());
    for que in [Pide::Callar, Pide::Hablar, Pide::Oir, Pide::DejarDeOir, Pide::PararMusica] {
        assert!(pide_la_isla(&mut mesa, &reloj, que).is_empty(), "{que:?} cerrándose");
    }
}

#[test]
fn la_isla_calla_la_voz_aunque_falte_el_cable_o_la_salida() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| v.cable = false);
    // Sin cable la voz suena en los parlantes: se calla, y se puede deshacer.
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Callar).as_slice(), [Orden::Modo(Modo::Silenciado)]));
    mesa.ventana.fuente.mezcla().fijar_modo(Modo::Silenciado);
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).as_slice(), [Orden::Modo(Modo::Vivo)]));
    // La salida vuelve sola, y entonces no puede volver hablando.
    mesa.ventana.fuente.mezcla().fijar_modo(Modo::Vivo);
    mesa.vista.borrow_mut().sin_salida = true;
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Callar).as_slice(), [Orden::Modo(Modo::Silenciado)]));
}

#[test]
fn sin_un_silencio_puesto_la_isla_no_tiene_nada_que_quitar() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::Hablar).is_empty());
}

#[test]
fn la_isla_pide_lo_mismo_que_el_menu() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Callar).as_slice(), [Orden::Modo(Modo::Silenciado)]));
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::Oir).as_slice(), [Orden::Parlante(true)]));
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::DejarDeOir).as_slice(), [Orden::Parlante(false)]));
    assert!(pide_la_isla(&mut mesa, &reloj, Pide::PararMusica).is_empty(), "no suena nada");
    mesa.vista.borrow_mut().llegada = Llegada::Suena;
    assert!(matches!(pide_la_isla(&mut mesa, &reloj, Pide::PararMusica).as_slice(), [Orden::PararMusica]));
    mesa.vista.borrow_mut().conexion = Conexion::Perdida;
    for que in [Pide::Callar, Pide::Hablar, Pide::Oir, Pide::DejarDeOir, Pide::PararMusica] {
        assert!(pide_la_isla(&mut mesa, &reloj, que).is_empty(), "{que:?} sin celular");
    }
}

#[test]
fn a_la_isla_se_le_cuenta_todo_y_al_cerrar_que_no_hay_nadie() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| {
        (v.parlante, v.llegada, v.fuente_musica) = (true, Llegada::Suena, "Spotify".into());
    });
    mesa.ventana.fuente.mezcla().fijar_senal(3);
    mesa.cuadro(Vec::new());
    assert!(reloj.a_la_isla.borrow().is_empty(), "sin isla no se prepara nada");
    reloj.isla.set(true);
    // Escondida también.
    mesa.ventana.escondida = true;
    let ultimo = |mesa: &mut Mesa| {
        mesa.cuadro(Vec::new());
        reloj.a_la_isla.borrow().last().unwrap().clone()
    };
    let todo = ParaIsla {
        celular: "Uno".into(),
        senal: 3,
        mic: MicDicho::Vivo,
        pc_en_celular: true,
        musica: true,
        musica_de: "Spotify".into(),
        idioma: Idioma::Es,
    };
    assert_eq!(ultimo(&mut mesa), todo);
    mesa.vista.borrow_mut().llegada = Llegada::Espera;
    let sin_musica = ParaIsla { musica: false, musica_de: String::new(), ..todo };
    assert_eq!(ultimo(&mut mesa), sin_musica, "la app de antes no se queda puesta");
    // Al cerrar, aunque el celular siga conectado un momento.
    reloj.pedidos.borrow_mut().push(Evento::Cerrar);
    assert_eq!(ultimo(&mut mesa), ParaIsla::nadie(Idioma::Es));
}

#[test]
fn con_la_isla_a_la_vista_no_sale_el_cartelito() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.ventana.ajustes.tono = true;
    // A la vista, escondida y sin ella.
    for (isla, escondida, carteles) in [(true, false, 0), (true, true, 1), (false, false, 2)] {
        reloj.isla.set(isla);
        reloj.isla_escondida.set(escondida);
        reloj.pedidos.borrow_mut().push(Evento::Atajo);
        mesa.cuadro(Vec::new());
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Silenciado)]), "el atajo hace lo suyo");
        assert_eq!(reloj.carteles.borrow().len(), carteles);
    }
    assert_eq!(reloj.tonos.borrow().len(), 3, "el tono sigue sonando");
    // Con el micrófono apagado nada cambia en la isla: hay que decirlo aquí.
    mesa.vista.borrow_mut().mic = Mic::Apagado;
    reloj.isla.set(true);
    reloj.pedidos.borrow_mut().push(Evento::Atajo);
    mesa.cuadro(Vec::new());
    assert_eq!(reloj.carteles.borrow().last().map(|c| c.0), Some(Cartel::Encender));
}

#[test]
fn las_teclas_del_atajo_se_piden_se_cambian_y_dicen_por_que_no_valen() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada), Pagina::Ajustes(Hoja::Atajo)]);
    assert!(reloj.pedidas.borrow().is_empty(), "viene apagado");
    let ultima = |r: &RelojFalso| *r.pedidas.borrow().last().expect("no se pidió nada");
    let dice = |m: &mut Mesa, que: &str| m.escrito().iter().any(|(texto, _)| texto == que);
    let (llave, cambiar) = ((726.0, 286.0), (660.0, 286.0));

    mesa.tocar(llave.0, llave.1);
    assert_eq!(ultima(&reloj), Some(Teclas::DE_FABRICA));
    // Mientras se eligen, se sueltan para que no salte.
    mesa.tocar(cambiar.0, cambiar.1);
    assert_eq!(ultima(&reloj), None);
    assert!(dice(&mut mesa, "Pulsa las teclas que quieras. Esc cancela."));
    // La que escribe un carácter no se guarda.
    reloj.escribe.set(Some('@'));
    reloj.pulsada.set(Some(Teclas { tecla: u16::from(b'Q'), ..Teclas::DE_FABRICA }));
    mesa.asentar();
    assert!(dice(&mut mesa, "Con esas teclas escribes «@». Elige otras."));
    assert_eq!((mesa.ventana.ajustes.teclas, ultima(&reloj)), (Teclas::DE_FABRICA, None));
    // Esc deja las de antes y no sale de la página.
    reloj.pulsada.set(None);
    mesa.tecla(Key::Escape);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Atajo)));
    assert_eq!(ultima(&reloj), Some(Teclas::DE_FABRICA));

    // Unas buenas se guardan, y se piden al soltarlas.
    reloj.escribe.set(None);
    mesa.tocar(cambiar.0, cambiar.1);
    let f13 = Teclas { ctrl: false, alt: false, tecla: 0x7C, ..Teclas::DE_FABRICA };
    reloj.pulsada.set(Some(f13));
    mesa.asentar();
    assert_eq!((mesa.ventana.ajustes.teclas, ultima(&reloj)), (f13, None));
    reloj.pulsada.set(None);
    mesa.asentar();
    assert_eq!(ultima(&reloj), Some(f13));

    // Si las tiene otro programa, se dice y queda apagado.
    mesa.tocar(llave.0, llave.1);
    reloj.ocupadas.set(true);
    mesa.tocar(llave.0, llave.1);
    assert!(dice(&mut mesa, "Otro programa usa esas teclas. Elige otras."));
    reloj.ocupadas.set(false);
    mesa.tocar(llave.0, llave.1);
    assert_eq!(ultima(&reloj), Some(f13), "se vuelve a intentar");
}

#[test]
fn el_atajo_calla_y_devuelve_la_voz_pero_no_enciende_el_microfono() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| v.mic = Mic::Apagado);
    let pulsar = |mesa: &mut Mesa| {
        reloj.pedidos.borrow_mut().push(Evento::Atajo);
        mesa.cuadro(Vec::new());
    };
    // Con la ventana escondida también.
    mesa.ventana.escondida = true;
    pulsar(&mut mesa);
    assert!(mesa.mandado().is_empty());
    let dicho = (Cartel::Encender, "Enciéndelo en tu celular".to_string());
    assert_eq!(*reloj.carteles.borrow(), [dicho]);
    assert!(reloj.tonos.borrow().is_empty(), "el tono viene apagado");

    mesa.vista.borrow_mut().mic = Mic::Encendido;
    (mesa.ventana.ajustes.cartel, mesa.ventana.ajustes.tono) = (false, true);
    pulsar(&mut mesa);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Silenciado)]));
    assert_eq!(*reloj.tonos.borrow(), [Cartel::Silencio]);
    assert_eq!(reloj.carteles.borrow().len(), 1, "sin cartelito si no se quiere");
}

impl Mesa {
    fn con_reloj(cambiar: impl FnOnce(&mut Vista)) -> (Mesa, RelojFalso) {
        let (mut mesa, _) = Mesa::con(cambiar);
        let reloj = RelojFalso::default();
        reloj.puesto.set(true);
        mesa.ventana.reloj = Some(Box::new(reloj.clone()));
        (mesa, reloj)
    }

    fn pidio(&self, orden: &ViewportCommand) -> bool {
        self.ordenado.contains(orden)
    }
}

/// Donde sale el menú en estas pruebas.
const LUGAR: Lugar = Lugar { en: (900, 700), area: [0, 0, 1000, 700], escala: 1.0 };

#[test]
fn la_x_la_deja_junto_al_reloj_y_lo_dice_una_sola_vez() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    for _ in 0..2 {
        mesa.cerrar();
        assert!(mesa.pidio(&ViewportCommand::CancelClose) && mesa.pidio(&ViewportCommand::Visible(false)));
        assert!(mesa.ventana.escondida && mesa.ventana.saliendo.is_none());
        assert_eq!(*reloj.avisos.borrow(), ["RustWaves sigue abierto"]);
        // Escondida, sin cambios, no se pide otro cuadro.
        mesa.cuadro(Vec::new());
        assert!(mesa.ordenado.is_empty());
        reloj.pedidos.borrow_mut().push(Evento::Abrir);
        mesa.cuadro(Vec::new());
        for orden in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] {
            assert!(mesa.pidio(&orden));
        }
        assert!(!mesa.ventana.escondida);
    }
    assert!(mesa.mandado().is_empty(), "el celular ni se entera");
}

#[test]
fn sin_el_icono_puesto_la_x_cierra() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    reloj.puesto.set(false);
    mesa.cerrar();
    // Sin onda que limpiar, Windows la cierra sin más.
    assert!(!mesa.ventana.escondida && !mesa.pidio(&ViewportCommand::CancelClose));
    mesa.ventana.voz.apagado.p = 0.0;
    mesa.cerrar();
    assert!(!mesa.ventana.escondida && mesa.ventana.saliendo.is_some());
    assert!(!mesa.pidio(&ViewportCommand::Visible(false)));
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Salir]));
}

#[test]
fn salir_cierra_tambien_escondida() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.cerrar();
    reloj.pedidos.borrow_mut().push(Evento::Cerrar);
    mesa.cuadro(Vec::new());
    assert!(reloj.despedido.get() && mesa.ventana.escondida);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Salir]));
    // Ya no vuelve, y se cierra enseguida: nadie ve apagarse la onda.
    mesa.ventana.voz.apagado.p = 0.0;
    reloj.pedidos.borrow_mut().push(Evento::Abrir);
    mesa.cuadro(Vec::new());
    assert!(mesa.ventana.escondida && mesa.pidio(&ViewportCommand::Close));
    mesa.cerrar();
    assert!(!mesa.pidio(&ViewportCommand::CancelClose));
}

#[test]
fn a_la_vista_solo_espera_si_hay_onda_que_apagar() {
    for (p, espera) in [(0.0, true), (1.0, false)] {
        let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
        mesa.ventana.voz.apagado.p = p;
        reloj.pedidos.borrow_mut().push(Evento::Cerrar);
        mesa.cuadro(Vec::new());
        mesa.cuadro(Vec::new());
        assert_eq!(!mesa.pidio(&ViewportCommand::Close), espera, "p = {p}");
    }
}

#[test]
fn escondida_sigue_contando_al_icono_y_avisa_que_abrio() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.ventana.escondida = true;
    let senal = std::env::temp_dir().join(format!("rustwaves-escondida-{}", std::process::id()));
    mesa.ventana.avisar_abierto = Some(senal.clone());
    mesa.cuadro(Vec::new());
    assert!(senal.exists());
    std::fs::remove_file(&senal).unwrap();
    assert_eq!(reloj.contado.borrow().last().unwrap().0, Estado::Habla);
    mesa.vista.borrow_mut().conexion = Conexion::Esperando;
    mesa.cuadro(Vec::new());
    assert_eq!(*reloj.contado.borrow().last().unwrap(), (Estado::Nadie, "Abre RustWaves en tu celular".into()));
}

#[test]
fn lo_elegido_en_el_menu_manda_lo_mismo_que_la_ventana() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    let elegir = |mesa: &mut Mesa, texto: &str| {
        if mesa.ventana.menu.is_none() {
            reloj.pedidos.borrow_mut().push(Evento::Menu(LUGAR));
            mesa.cuadro(Vec::new());
        }
        mesa.ventana.elegir_en_el_menu(texto);
        mesa.cuadro(Vec::new());
    };
    elegir(&mut mesa, "Silenciar el micrófono");
    elegir(&mut mesa, "Oír la PC en el celular");
    assert!(mesa.ventana.menu.is_some(), "los interruptores no lo cierran");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Modo(Modo::Silenciado), Orden::Parlante(true)]));
    elegir(&mut mesa, "Ajustes");
    assert!(mesa.ventana.menu.is_none());
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
    assert!(mesa.pidio(&ViewportCommand::Visible(true)));
    // Otra vez «Ajustes» no los cierra.
    elegir(&mut mesa, "Ajustes");
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
    mesa.vista.borrow_mut().llegada = Llegada::Suena;
    elegir(&mut mesa, "Parar la música del celular");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::PararMusica]));
    elegir(&mut mesa, "Cerrar RustWaves");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Salir]));
}

#[test]
fn abrir_escondida_es_una_opcion_mas() {
    let con = |args: &[&str]| opciones(args.iter().map(|a| a.to_string()));
    let abierta = con(&["--ip", "192.168.1.5"]).expect("opciones");
    assert!(!abierta.escondida);
    let escondida = con(&["--escondido", "--salida", "Parlantes"]).expect("opciones");
    assert_eq!((escondida.escondida, escondida.salida.as_deref()), (cfg!(windows), Some("Parlantes")));
    assert!(con(&["--escondida"]).is_none());
}

#[test]
fn cerrar_la_ventana_no_pierde_un_olvido_confirmado() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    mesa.tocar(686.0, 421.0);
    sleep(Duration::from_millis(550));
    mesa.tocar(686.0, 421.0);
    assert!(mesa.ventana.olvidando.is_some() && mesa.mandado().is_empty());
    mesa.cerrar();
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Olvidar(h), ..] if *h == huella));
}

/// La música del celular, sonando y con todo lo que se le puede pedir.
const SONANDO: Mandos = Mandos {
    suena: true,
    pausa: true,
    anterior: true,
    siguiente: true,
    volumen: Some(60),
    pasos: 0,
    ondas: false,
    callo: false,
};
/// La esquina de la ficha de «Parlante», y el centro de la tira de «Micrófono».
const FICHA: Pos2 = pos2(480.0, 248.0);
const TIRA: f32 = 420.0;

/// La ventana en esa pestaña, con la música del celular así y nada sonando aquí.
fn mesa_de_musica(pestana: Pestana, manejada: Manejada) -> Mesa {
    let (mut mesa, _) = Mesa::con(|v| (v.mic, v.manejada) = (Mic::Apagado, manejada));
    mesa.ventana.pestana = pestana;
    mesa.asentar();
    mesa
}

#[test]
fn la_ficha_dice_cada_estado_en_el_sitio_de_la_maqueta() {
    let pausa = Manejada::Hay(Mandos { suena: false, ..SONANDO });
    let callo = Manejada::Hay(Mandos { suena: false, callo: true, ..SONANDO });
    let casos = [
        (
            Manejada::Hay(SONANDO),
            ["Suena música en tu celular", "60 %"],
            ["Your phone is playing music", "60%"],
            [36.0, 146.0],
        ),
        (pausa, ["Música en pausa", "60 %"], ["Music paused", "60%"], [36.0, 146.0]),
        (
            callo,
            ["Tu celular no respondió", "Abre ahí la app de música."],
            ["Your phone didn’t respond", "Open the music app on it."],
            [27.0, 46.0],
        ),
        (
            Manejada::NadaSuena,
            ["Nada suena en tu celular", "Pon una canción y aparecerá aquí."],
            ["Nothing playing on your phone", "Play a song and it shows up here."],
            [27.0, 46.0],
        ),
        (
            Manejada::Apagada,
            ["Abre RustWaves en el celular:", "Ajustes › Desde la PC."],
            ["Open RustWaves on the phone:", "Settings › From the PC."],
            [39.0, 55.0],
        ),
        (
            Manejada::DeAntes,
            ["Maneja la música del celular", "Antes, actualiza la app del celular."],
            ["Control the phone’s music", "First, update the app on the phone."],
            [27.0, 46.0],
        ),
    ];
    for (manejada, es, en, alturas) in casos {
        for (idioma, dice) in [(Idioma::Es, es), (Idioma::En, en)] {
            let mut mesa = mesa_de_musica(Pestana::Parlante, manejada);
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            for (que, y) in dice.into_iter().zip(alturas) {
                let caja = caja_de(&mut mesa, que);
                let en_su_lado = if que.starts_with("60") { caja.max.x - 748.0 } else { caja.min.x - 552.0 };
                let alto = caja.center().y - FICHA.y - y;
                // La caja es la de la tinta: las letras que bajan la corren un poco.
                assert!(en_su_lado.abs() < 2.0 && alto.abs() < 3.5, "«{que}» {caja:?}");
            }
            sin_montarse(&mut mesa, &format!("{manejada:?} {idioma:?}"));
            assert!(mesa.proximo_cuadro() > CUADRO, "quieta no se redibuja");
        }
    }
    // Sin nada que contar, o sin conexión, no hay ficha.
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
    let vacia = mesa.escrito().len();
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(SONANDO));
    assert_eq!(mesa.escrito().len(), vacia + 2);
    mesa.vista.borrow_mut().conexion = Conexion::Perdida;
    mesa.asentar();
    assert!(!mesa.se_lee("Suena música"));
    // Con su sonido en la PC no hay volumen: ya está el de la izquierda.
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(Mandos { volumen: None, ..SONANDO }));
    assert!(mesa.se_lee("Suena música en tu celular") && !mesa.se_lee("60 %"));
}

/// La Vista con esa canción del celular, y con la música así.
fn con_cancion(v: &mut Vista, m: Mandos, [titulo, artista, programa]: [&str; 3], dura: u32) {
    let (programa, titulo, artista) = (programa.into(), titulo.into(), artista.into());
    let medio = Medio { id: 1, suena: m.suena, va: dura / 4, dura, programa, titulo, artista, ..Medio::default() };
    (v.manejada, v.cancion) = (Manejada::Hay(m), Some(Arc::new(Cancion::nueva(medio))));
}

const MAREA: [&str; 3] = ["Marea alta", "Los Faros", "Spotify"];

#[test]
fn la_ficha_dice_que_cancion_es_y_por_donde_va() {
    let pausa = Mandos { suena: false, ..SONANDO };
    // Lo que se sabe, lo que dice y a qué altura.
    let casos = [
        (SONANDO, MAREA, vec![("Marea alta", 27.0), ("Los Faros · Spotify", 46.0)]),
        (SONANDO, ["Marea alta", "", "Spotify"], vec![("Marea alta", 27.0), ("Spotify", 46.0)]),
        (SONANDO, ["Marea alta", "Los Faros", ""], vec![("Marea alta", 27.0), ("Los Faros", 46.0)]),
        (SONANDO, ["Marea alta", "", ""], vec![("Marea alta", 36.0)]),
        (SONANDO, ["", "", "YouTube"], vec![("YouTube", 27.0), ("Suena en tu celular", 46.0)]),
        (pausa, MAREA, vec![("Marea alta", 27.0), ("Los Faros · Spotify", 46.0)]),
        (pausa, ["", "", "YouTube"], vec![("Música en pausa", 36.0)]),
        (Mandos { callo: true, ..pausa }, MAREA, vec![("Tu celular no respondió", 27.0)]),
    ];
    for (mandos, sabe, dice) in casos {
        let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
        con_cancion(&mut mesa.vista.borrow_mut(), mandos, sabe, 200_000);
        mesa.asentar();
        for (que, y) in dice.into_iter().chain([("0:50", 96.0), ("3:20", 96.0), ("60 %", 174.0)]) {
            let caja = caja_de(&mut mesa, que);
            assert!((caja.center().y - FICHA.y - y).abs() < 3.5, "«{que}» {caja:?}");
        }
        sin_montarse(&mut mesa, &format!("{sabe:?}"));
        assert!(mesa.proximo_cuadro() > CUADRO, "sin ondas, solo al cambiar el tiempo");
        // Los botones bajan con el tiempo.
        mesa.tocar(FICHA.x + 88.0, FICHA.y + 124.0);
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Tocar(Toque::Anterior)]));
        // El tiempo no se toca.
        mesa.tocar(FICHA.x + 200.0, FICHA.y + 76.0);
        assert!(mesa.mandado().is_empty());
    }
    // Una hora larga, y lo que no cabe acaba en puntos dentro de su sitio.
    let larga = "Un nombre muy largo que no cabe de ninguna manera en la ficha";
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, [larga; 3], 5_054_000);
    mesa.asentar();
    assert!(mesa.se_lee("1:24:14") && mesa.se_lee("21:03"));
    let suyos: Vec<_> = mesa.escrito().into_iter().filter(|(t, c)| t.starts_with("Un nombre") && c.min.x > 480.0).collect();
    assert!(suyos.len() == 2 && suyos.iter().all(|(_, c)| c.max.x <= 748.5), "{suyos:?}");
}

/// La ficha más alta cabe entera antes del botón del pie; con un aviso no está.
#[test]
fn la_ficha_mas_alta_no_llega_al_boton_del_pie() {
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
    con_cancion(&mut mesa.vista.borrow_mut(), Mandos { ondas: true, ..SONANDO }, MAREA, 200_000);
    mesa.asentar();
    // El botón mide 36, con su texto en medio, y se le dejan 8: la caja del texto
    // es la de su tinta, que baja un poco más.
    let pie = caja_de(&mut mesa, "Emparejar otro").center().y - 18.0;
    assert!((pie - (FICHA.y + 196.0) - 8.0).abs() < 3.5, "{pie}");
    for avisar in AVISOS {
        let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
        con_cancion(&mut mesa.vista.borrow_mut(), Mandos { ondas: true, ..SONANDO }, MAREA, 200_000);
        avisar(&mut mesa.vista.borrow_mut());
        mesa.asentar();
        assert!(!mesa.se_lee("Marea alta"));
    }
}

#[test]
fn las_ondas_se_piden_y_se_mueven_solo_mientras_se_ven() {
    let (mut mesa, _) = Mesa::con(|v| v.mic = Mic::Apagado);
    let turno = que_se_deja(&mesa);
    turno.oir(&Control::Permiso { puede: true, visto: 0, caso: enlace::control::Caso::Espera });
    let pide = |mesa: &mut Mesa| {
        mesa.cuadro(Vec::new());
        matches!(turno.latido(), Some(Control::Mirar { baile: true, .. }))
    };
    let anima = plataforma::animaciones();
    let ondas = Mandos { ondas: true, ..SONANDO };
    for dura in [200_000, 0] {
        con_cancion(&mut mesa.vista.borrow_mut(), ondas, MAREA, dura);
        mesa.ventana.pestana = Pestana::Voz;
        assert!(!pide(&mut mesa), "la tira no las enseña");
        mesa.ventana.pestana = Pestana::Parlante;
        assert_eq!(pide(&mut mesa), anima);
        assert_eq!(mesa.proximo_cuadro() <= CUADRO, anima);
        // Con su sonido en la PC, las mide ella.
        mesa.mezcla.fijar_llega_musica(true);
        assert!(!pide(&mut mesa));
        mesa.mezcla.fijar_llega_musica(false);
        // En pausa ni se piden ni se repinta.
        con_cancion(&mut mesa.vista.borrow_mut(), Mandos { suena: false, ..ondas }, MAREA, dura);
        mesa.asentar();
        assert!(!pide(&mut mesa) && mesa.proximo_cuadro() > CUADRO);
        // Ni si el celular no puede medirlas.
        con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, MAREA, dura);
        mesa.asentar();
        assert!(!pide(&mut mesa) && mesa.proximo_cuadro() > CUADRO);
    }
    con_cancion(&mut mesa.vista.borrow_mut(), ondas, MAREA, 0);
    mesa.cuadro(Vec::new());
    mesa.ventana.esconder(&mesa.ctx.clone());
    assert!(!pide(&mut mesa) && !pide(&mut mesa), "escondida");
}

#[test]
fn al_cambiar_de_cancion_el_titulo_se_cruza() {
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Nada);
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, MAREA, 200_000);
    mesa.asentar();
    // La misma, que saltó: nada que cruzar.
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, MAREA, 100_000);
    mesa.cuadro(Vec::new());
    let veces = |mesa: &mut Mesa, que: &str| mesa.escrito().iter().filter(|(t, _)| t == que).count();
    assert_eq!(veces(&mut mesa, "Marea alta"), 1);
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, ["Otra", "Los Faros", "Spotify"], 100_000);
    mesa.cuadro(Vec::new());
    let cruza = usize::from(plataforma::animaciones());
    assert_eq!((veces(&mut mesa, "Marea alta"), veces(&mut mesa, "Otra")), (cruza, 1));
    assert_eq!(veces(&mut mesa, "Los Faros · Spotify"), 1, "lo que no cambia no parpadea");
    mesa.asentar();
    assert_eq!((veces(&mut mesa, "Marea alta"), veces(&mut mesa, "Otra")), (0, 1));
}

#[test]
fn el_volumen_del_celular_va_a_sus_pasos_y_no_se_repite() {
    let manda = |mesa: &mut Mesa| -> Vec<u8> {
        let suyo = |o: Orden| if let Orden::Tocar(Toque::Volumen(n)) = o { Some(n) } else { None };
        mesa.mandado().into_iter().filter_map(suyo).collect()
    };
    let y = FICHA.y + 146.0;
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(Mandos { pasos: 15, ..SONANDO }));
    mesa.tocar(FICHA.x + 128.0, y);
    assert_eq!(manda(&mut mesa), [53], "ocho de quince");
    mesa.tecla(Key::ArrowRight);
    assert_eq!(manda(&mut mesa), [60]);
    // Otro redondeo del mismo paso no lo manda otra vez.
    mesa.vista.borrow_mut().manejada = Manejada::Hay(Mandos { pasos: 15, volumen: Some(54), ..SONANDO });
    mesa.ventana.pedido_en_ficha = None;
    mesa.tocar(FICHA.x + 128.0, y);
    assert!(manda(&mut mesa).is_empty());

    // Con el ratón quieto y un celular que no hace caso, una sola vez.
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(SONANDO));
    let en = pos2(FICHA.x + 128.0, y);
    mesa.cuadro(vec![Event::PointerMoved(en)]);
    let boton = |pressed| Event::PointerButton {
        pos: en,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    mesa.cuadro(vec![boton(true)]);
    for _ in 0..3 {
        mesa.ventana.pedido_en_ficha = None;
        mesa.cuadro(Vec::new());
    }
    mesa.cuadro(vec![boton(false)]);
    assert_eq!(manda(&mut mesa), [50]);
}

/// Con las letras que se pueden elegir, y con las más anchas que haya, ninguno
/// de sus textos se corta, se monta ni se sale de su sitio.
#[test]
fn lo_de_la_musica_cabe_entero_con_cualquier_letra() {
    let mas = |l: Letras, p| l.paso(p, 2).expect("de fábrica se puede subir dos");
    let grandes = letras::Parte::TODAS.into_iter().fold(Letras::default(), mas);
    let mut casos = vec![
        ("fábrica", Letras::default()),
        ("serifa", Letras::default().con_estilo(letras::Estilo::Serifa)),
        ("todo +2", grandes),
    ];
    let anchas = ["Verdana", "Courier New", "DejaVu Sans", "DejaVu Sans Mono"];
    for ancha in letras::instaladas().into_iter().filter(|n| anchas.contains(n)) {
        let otra = |l: Letras, p| l.con_fuente(p, letras::Fuente::Otra(ancha)).con_peso(p, 700).con_cursiva(p, true);
        casos.push((ancha, letras::Parte::TODAS.into_iter().fold(grandes, otra)));
    }
    assert!(casos.len() > 3, "no hay ninguna ancha con que probar");
    let lleno = Mandos { volumen: Some(100), ..SONANDO };
    let pausa = Mandos { suena: false, ..lleno };
    let estados = [
        Manejada::Hay(lleno),
        Manejada::Hay(pausa),
        Manejada::Hay(Mandos { callo: true, ..pausa }),
        Manejada::NadaSuena,
        Manejada::Apagada,
        Manejada::DeAntes,
    ];
    let mut fallos = Vec::new();
    for (nombre, letras) in casos {
        for idioma in [Idioma::Es, Idioma::En] {
            let t = idioma.textos().musica;
            let cien = format!("100{}", idioma.textos().por_ciento);
            let sueltos = [t.tira, t.suena, t.en_pausa, &cien];
            let suyos = [&sueltos[..], &t.nada, &t.callo, &t.sin_permiso, &t.de_antes].concat();
            for (pestana, manejada) in
                estados.map(|m| (Pestana::Parlante, m)).into_iter().chain([(Pestana::Voz, estados[0])])
            {
                let mut mesa = mesa_de_musica(pestana, manejada);
                mesa.ventana.ajustes = Ajustes { letras, ..Ajustes::de_fabrica(idioma) };
                mesa.asentar();
                // Lo que hay entre la carátula y el borde, o el botón de pausa.
                let sitio = match pestana {
                    Pestana::Voz => Rect::from_min_max(pos2(529.0, 397.0), pos2(684.0, 443.0)),
                    _ => Rect::from_min_max(pos2(551.0, 249.0), pos2(759.0, 415.0)),
                };
                let escrito = mesa.escrito();
                let de_la_musica: Vec<_> =
                    escrito.iter().filter(|(t, caja)| suyos.contains(&t.as_str()) && caja.min.x > 480.0).collect();
                let espera = match manejada {
                    _ if pestana == Pestana::Voz => 1,
                    Manejada::Apagada => 3,
                    Manejada::Hay(m) if m.callo => 3,
                    _ => 2,
                };
                let donde = format!("{nombre} {idioma:?} {manejada:?}");
                if de_la_musica.len() != espera {
                    fallos.push(format!("{donde}: se leen {de_la_musica:?}"));
                }
                for (i, (que, caja)) in de_la_musica.iter().enumerate() {
                    if !sitio.contains_rect(*caja) {
                        fallos.push(format!("{donde}: «{que}» se sale {caja:?}"));
                    }
                    if de_la_musica[i + 1..].iter().any(|(_, otra)| caja.shrink(1.0).intersects(*otra)) {
                        fallos.push(format!("{donde}: «{que}» pisa a otro"));
                    }
                }
            }
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

#[test]
fn los_botones_y_el_volumen_de_la_ficha_mandan_lo_suyo() {
    let en_la_ficha = |mesa: &mut Mesa, x: f32, y: f32| {
        mesa.tocar(FICHA.x + x, FICHA.y + y);
        mesa.mandado()
    };
    let botones = [(88.0, Toque::Anterior), (140.0, Toque::Pausar), (192.0, Toque::Siguiente)];
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(SONANDO));
    for (x, espera) in botones {
        let mandado = en_la_ficha(&mut mesa, x, 94.0);
        assert!(matches!(mandado.as_slice(), [Orden::Tocar(t)] if *t == espera), "{espera:?}");
    }
    // Con la barra a la mitad, y luego con las flechas.
    let mandado = en_la_ficha(&mut mesa, 128.0, 146.0);
    assert!(matches!(mandado.as_slice(), [Orden::Tocar(Toque::Volumen(50))]));
    assert!(mesa.se_lee("50"), "no espera al celular para moverse");
    mesa.tecla(Key::ArrowRight);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Tocar(Toque::Volumen(55))]));

    mesa.vista.borrow_mut().manejada = Manejada::Hay(Mandos { suena: false, ..SONANDO });
    assert!(matches!(en_la_ficha(&mut mesa, 140.0, 94.0).as_slice(), [Orden::Tocar(Toque::Seguir)]));
    // Uno apagado no manda nada.
    let apagados = Mandos { pausa: false, anterior: false, siguiente: false, ..SONANDO };
    mesa.vista.borrow_mut().manejada = Manejada::Hay(apagados);
    for (x, _) in botones {
        assert!(en_la_ficha(&mut mesa, x, 94.0).is_empty());
    }
}

#[test]
fn la_tira_va_solo_en_microfono_y_solo_con_algo_que_manejar() {
    let mut mesa = mesa_de_musica(Pestana::Voz, Manejada::Hay(SONANDO));
    let caja = caja_de(&mut mesa, "Música del celular");
    assert!((caja.min.x - 530.0).abs() < 2.0 && (caja.center().y - TIRA).abs() < 2.5, "{caja:?}");
    for (x, espera) in [(700.0, Toque::Pausar), (736.0, Toque::Siguiente)] {
        mesa.tocar(x, TIRA);
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Tocar(t)] if *t == espera), "{espera:?}");
    }
    // Con canción, el título y el artista; sin ella, la app.
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, MAREA, 200_000);
    mesa.asentar();
    for (que, y) in [("Marea alta", 412.0), ("Los Faros", 429.0)] {
        let caja = caja_de(&mut mesa, que);
        assert!((caja.min.x - 530.0).abs() < 2.0 && (caja.center().y - y).abs() < 3.0, "«{que}» {caja:?}");
    }
    con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, ["", "", "YouTube"], 0);
    mesa.asentar();
    assert!((caja_de(&mut mesa, "YouTube").center().y - TIRA).abs() < 3.0);
    assert!(!mesa.se_lee("Música del celular"));
    mesa.vista.borrow_mut().cancion = None;
    mesa.asentar();
    mesa.ventana.pestana = Pestana::Senal;
    assert!(!mesa.se_lee("Música del celular"), "«Señal» no cambia");
    for otra in [Manejada::Nada, Manejada::DeAntes, Manejada::Apagada, Manejada::NadaSuena] {
        let mut mesa = mesa_de_musica(Pestana::Voz, otra);
        assert!(!mesa.se_lee("Música del celular"), "{otra:?}");
    }
}

#[test]
fn lo_de_la_musica_se_maneja_con_el_teclado() {
    for (pestana, id, espera, en) in [
        (Pestana::Parlante, "musica-anterior", Toque::Anterior, pos2(568.0, 342.0)),
        (Pestana::Parlante, "musica-pausa", Toque::Pausar, pos2(620.0, 342.0)),
        (Pestana::Parlante, "musica-siguiente", Toque::Siguiente, pos2(672.0, 342.0)),
        (Pestana::Voz, "tira-pausa", Toque::Pausar, pos2(700.0, TIRA)),
        (Pestana::Voz, "tira-siguiente", Toque::Siguiente, pos2(736.0, TIRA)),
    ] {
        let mut mesa = mesa_de_musica(pestana, Manejada::Hay(SONANDO));
        mesa.tabular_hasta(id);
        assert!(mesa.aro().is_some_and(|a| a.center() == en), "{id}: {:?}", mesa.aro());
        mesa.tecla(Key::Enter);
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Tocar(t)] if *t == espera), "{id}");
    }
    let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(SONANDO));
    mesa.tabular_hasta("musica-volumen");
}

/// Los tres avisos que caen en el sitio de la ficha.
const AVISOS: [fn(&mut Vista); 3] = [
    |v| v.por_cable = true,
    |v| (v.llegada, v.volumen_musica) = (Llegada::Negada(String::new()), 80),
    |v| (v.mic, v.parlante, v.oido) = (Mic::Encendido, true, true),
];

#[test]
fn si_un_aviso_ocupa_el_sitio_manda_y_la_ficha_vuelve() {
    for (n, avisar) in AVISOS.into_iter().enumerate() {
        let mut mesa = mesa_de_musica(Pestana::Parlante, Manejada::Hay(SONANDO));
        let antes = mesa.vista.borrow().clone();
        avisar(&mut mesa.vista.borrow_mut());
        // Al instante: a medio irse quedaría debajo del aviso.
        assert!(!mesa.se_lee("Suena música en tu celular"), "{n}");
        sin_montarse(&mut mesa, &format!("aviso {n}"));
        *mesa.vista.borrow_mut() = antes;
        mesa.asentar();
        assert!(mesa.se_lee("Suena música en tu celular"), "{n}");
    }
    // El del cable en «Micrófono» acaba antes de la tira.
    let (mut mesa, _) = Mesa::con(|v| (v.por_cable, v.manejada) = (true, Manejada::Hay(SONANDO)));
    assert!(mesa.se_lee("Windows suena por") && mesa.se_lee("Música del celular"));
    sin_montarse(&mut mesa, "aviso y tira");
}

#[test]
fn la_ficha_y_la_tira_asoman_y_se_van_sin_mover_lo_demas() {
    // Cuánto se ve de ese texto, de 0 a 1.
    let se_ve = |mesa: &mut Mesa, que: &str| {
        let entrada = mesa.entrada(Vec::new());
        let ventana = &mut mesa.ventana;
        let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        let suyo = salida.shapes.iter().find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.text() == que => {
                let tinta = t.galley.rows.iter().flat_map(|f| &f.visuals.mesh.vertices);
                tinta.map(|v| f32::from(v.color.a()) / 255.0).reduce(f32::max)
            }
            _ => None,
        });
        suyo.unwrap_or(0.0)
    };
    for (pestana, que) in [(Pestana::Parlante, "Suena música en tu celular"), (Pestana::Voz, "Música del celular")] {
        let mut mesa = mesa_de_musica(pestana, Manejada::Nada);
        // Los vacíos no tienen caja que comparar.
        let con_letras = |mesa: &mut Mesa| {
            let mut escrito = mesa.escrito();
            escrito.retain(|(texto, _)| !texto.is_empty());
            escrito
        };
        let antes = con_letras(&mut mesa);
        for (manejada, queda) in [(Manejada::Hay(SONANDO), 1.0), (Manejada::Nada, 0.0)] {
            mesa.vista.borrow_mut().manejada = manejada;
            // Cuadros de 0,05 s: a los tres sigue de camino y a los cinco ya está.
            let pasos: Vec<f32> = (0..6).map(|_| se_ve(&mut mesa, que)).collect();
            if plataforma::animaciones() {
                assert!(pasos[..3].iter().all(|p| *p > 0.0 && *p < 1.0), "{que}: {pasos:?}");
            } else {
                assert_eq!(pasos[0], queda, "de golpe");
            }
            assert_eq!(pasos[5], queda, "{que}: {pasos:?}");
            let ahora = con_letras(&mut mesa);
            assert!(antes.iter().all(|texto| ahora.contains(texto)), "algo se movió");
        }
        assert_eq!(con_letras(&mut mesa).len(), antes.len());
        // Al llegar a la pestaña ya está puesta: no asoma otra vez.
        mesa.ventana.pestana = Pestana::Senal;
        mesa.cuadro(Vec::new());
        mesa.vista.borrow_mut().manejada = Manejada::Hay(SONANDO);
        mesa.cuadro(Vec::new());
        mesa.ventana.pestana = pestana;
        assert_eq!(se_ve(&mut mesa, que), 1.0);
        // Y lo que ya se fue no se ve irse.
        mesa.ventana.pestana = Pestana::Senal;
        mesa.cuadro(Vec::new());
        mesa.vista.borrow_mut().manejada = Manejada::Nada;
        mesa.cuadro(Vec::new());
        mesa.ventana.pestana = pestana;
        assert_eq!(se_ve(&mut mesa, que), 0.0);
    }
}

/// Sin que se mire, el celular no cuenta nada: se dice que se mira aunque aún no
/// haya ficha, y se deja de decir en cuanto su sitio no se ve.
#[test]
fn se_dice_al_celular_solo_mientras_se_ve_el_sitio() {
    let (mut mesa, _) = Mesa::nueva();
    let turno = Turno::nuevo(mesa.mezcla.clone());
    let version = Version { mayor: 0, menor: 6, parche: 5 };
    turno.equipo(Some(Equipo { version, capacidades: CAP_MI_MUSICA, android: 0 }));
    let mira = |mesa: &mut Mesa| {
        mesa.cuadro(Vec::new());
        matches!(turno.latido(), Some(Control::Mirar { que: Mira::Hoja, .. }))
    };
    assert!(mira(&mut mesa), "en «Micrófono», sin nada aún");
    mesa.ventana.pestana = Pestana::Senal;
    assert!(!mira(&mut mesa), "en «Señal»");
    mesa.ventana.pestana = Pestana::Parlante;
    assert!(mira(&mut mesa), "en «Parlante», sin nada aún");
    mesa.vista.borrow_mut().por_cable = true;
    assert!(!mira(&mut mesa), "la tapa el aviso");
    mesa.vista.borrow_mut().por_cable = false;
    mesa.ventana.sitio = Sitio::Celulares;
    assert!(!mira(&mut mesa), "en «Celulares»");
    mesa.ventana.sitio = Sitio::Voz;
    mesa.mirar(&[Pagina::Guia]);
    assert!(!mira(&mut mesa), "bajo la ayuda");
    mesa.mirar(&[]);
    assert!(mira(&mut mesa));

    // Escondida, también en el último cuadro que se dibuja.
    mesa.ventana.esconder(&mesa.ctx.clone());
    assert!(!mira(&mut mesa) && !mira(&mut mesa), "escondida");
    mesa.ventana.escondida = false;
    assert!(mira(&mut mesa));

    // Minimizada no se dibuja: solo corre lo que se atiende en cada pase.
    let mut entrada = mesa.entrada(Vec::new());
    entrada.viewports.entry(ViewportId::ROOT).or_default().minimized = Some(true);
    let ventana = &mut mesa.ventana;
    mesa.ctx.run_ui(entrada, |ui| ventana.seguir(ui.ctx())).textures_delta.clear();
    assert!(matches!(turno.latido(), Some(Control::Mirar { que: Mira::Nada, .. })), "minimizada");
}

/// Un celular de verdad conectado a esa mesa, que se deja manejar.
fn que_se_deja(mesa: &Mesa) -> Turno {
    let turno = Turno::nuevo(mesa.mezcla.clone());
    let version = Version { mayor: 0, menor: 6, parche: 5 };
    turno.equipo(Some(Equipo { version, capacidades: CAP_MI_MUSICA, android: 0 }));
    turno
}

/// Si a ese celular se le dice que se le está mirando.
fn le_miran(turno: &Turno) -> bool {
    matches!(turno.latido(), Some(Control::Mirar { que: Mira::Hoja, .. }))
}

#[test]
fn con_el_menu_abierto_el_celular_cuenta_aunque_no_haya_ventana() {
    let (mut mesa, reloj) = Mesa::con_reloj(|v| (v.mic, v.manejada) = (Mic::Apagado, Manejada::Hay(SONANDO)));
    mesa.ventana.escondida = true;
    let turno = que_se_deja(&mesa);
    mesa.cuadro(Vec::new());
    assert!(!le_miran(&turno));
    reloj.pedidos.borrow_mut().push(Evento::Menu(LUGAR));
    mesa.cuadro(Vec::new());
    assert!(le_miran(&turno), "abierto");
    // Abrirlo otra vez en otro sitio no lo deja sin mirar.
    reloj.pedidos.borrow_mut().push(Evento::Menu(LUGAR));
    mesa.cuadro(Vec::new());
    assert!(le_miran(&turno));
    mesa.ventana.elegir_en_el_menu("Abrir RustWaves");
    mesa.cuadro(Vec::new());
    mesa.ventana.escondida = true;
    mesa.cuadro(Vec::new());
    assert!(mesa.ventana.menu.is_none() && !le_miran(&turno), "cerrado");
}

/// Unos controles de mentira: apuntan lo que se les pone y piden lo que se deje.
#[derive(Clone, Default)]
struct ControlesFalsos {
    puestos: Rc<RefCell<Vec<Option<Puestos>>>>,
    pedidos: Rc<RefCell<Vec<Toque>>>,
}

impl Controles for ControlesFalsos {
    fn poner(&self, que: Option<Puestos>) {
        self.puestos.borrow_mut().push(que);
    }

    fn toque(&self) -> Option<Toque> {
        self.pedidos.borrow_mut().pop()
    }
}

/// Una mesa escondida con sus controles, y con la música del celular así.
fn mesa_con_controles(manejada: Manejada) -> (Mesa, ControlesFalsos) {
    let (mut mesa, _) = Mesa::con_reloj(|v| (v.mic, v.manejada) = (Mic::Apagado, manejada));
    let controles = ControlesFalsos::default();
    mesa.ventana.escondida = true;
    mesa.ventana = mesa.ventana.con_controles(Box::new(controles.clone()));
    mesa.cuadro(Vec::new());
    (mesa, controles)
}

#[test]
fn los_controles_van_solo_mientras_haya_algo_que_manejar() {
    let ultimo = |c: &ControlesFalsos| c.puestos.borrow().last().cloned().flatten();
    let mandos = Mandos { volumen: None, ..SONANDO };
    let puestos = Puestos { titulo: "Música del celular".into(), artista: "Uno".into(), mandos };
    let (mut mesa, controles) = mesa_con_controles(Manejada::Nada);
    let poner = |mesa: &mut Mesa, manejada| {
        mesa.vista.borrow_mut().manejada = manejada;
        mesa.cuadro(Vec::new());
    };
    for sin in [Manejada::DeAntes, Manejada::Apagada, Manejada::NadaSuena] {
        poner(&mut mesa, sin);
        assert!(controles.puestos.borrow().is_empty(), "{sin:?}: ni ponerlos ni quitarlos");
    }
    poner(&mut mesa, Manejada::Hay(SONANDO));
    assert_eq!(*controles.puestos.borrow(), [Some(puestos.clone())]);
    // Que cambie el volumen, que ahí no sale, no los toca.
    poner(&mut mesa, Manejada::Hay(Mandos { volumen: Some(10), ..SONANDO }));
    assert_eq!(controles.puestos.borrow().len(), 1);
    let pausa = Mandos { suena: false, ..mandos };
    poner(&mut mesa, Manejada::Hay(pausa));
    assert_eq!(ultimo(&controles).map(|p| p.mandos), Some(pausa), "en pausa siguen");
    mesa.ventana.ajustes.idioma = Idioma::En;
    mesa.cuadro(Vec::new());
    assert_eq!(ultimo(&controles).map(|p| p.titulo).as_deref(), Some("Phone music"));

    // Con canción, su título y su artista; lo que no se sabe, con el celular. Que
    // avance, que calle o que sus pasos sean otros no es nada nuevo.
    for (sabe, dice) in [
        (MAREA, ["Marea alta", "Los Faros"]),
        (["Marea alta", "", "Spotify"], ["Marea alta", "Uno"]),
        (["", "", "Spotify"], ["Spotify", "Uno"]),
    ] {
        con_cancion(&mut mesa.vista.borrow_mut(), SONANDO, sabe, 200_000);
        mesa.cuadro(Vec::new());
        let puesto = ultimo(&controles).unwrap();
        assert_eq!([&puesto.titulo, &puesto.artista], dice);
        let van = controles.puestos.borrow().len();
        con_cancion(&mut mesa.vista.borrow_mut(), Mandos { ondas: true, pasos: 15, ..SONANDO }, sabe, 100_000);
        mesa.cuadro(Vec::new());
        assert_eq!(controles.puestos.borrow().len(), van);
    }
    mesa.vista.borrow_mut().cancion = None;

    // Se quitan sin permiso, sin ningún botón que valga y sin conexión.
    let nada_vale = Mandos { pausa: false, anterior: false, siguiente: false, ..SONANDO };
    for sin in [Manejada::Apagada, Manejada::Hay(nada_vale)] {
        poner(&mut mesa, sin);
        assert_eq!(ultimo(&controles), None, "{sin:?}");
        poner(&mut mesa, Manejada::Hay(SONANDO));
        assert!(ultimo(&controles).is_some());
    }
    mesa.vista.borrow_mut().conexion = Conexion::Perdida;
    mesa.cuadro(Vec::new());
    assert_eq!(ultimo(&controles), None, "sin conexión");
    mesa.vista.borrow_mut().conexion = Conexion::Conectado;
    mesa.cuadro(Vec::new());
    assert!(ultimo(&controles).is_some());
    mesa.ventana.cierre(&mesa.ctx.clone(), true);
    mesa.cuadro(Vec::new());
    assert_eq!(ultimo(&controles), None, "al cerrar");
}

#[test]
fn los_botones_de_los_controles_mandan_lo_suyo() {
    let (mut mesa, controles) = mesa_con_controles(Manejada::Hay(SONANDO));
    for toque in [Toque::Pausar, Toque::Seguir, Toque::Anterior, Toque::Siguiente] {
        controles.pedidos.borrow_mut().push(toque);
        mesa.cuadro(Vec::new());
        assert!(matches!(mesa.mandado().as_slice(), [Orden::Tocar(t)] if *t == toque), "{toque:?}");
    }
}

#[test]
fn con_controles_el_celular_cuenta_aunque_nadie_abra_la_ventana() {
    let (mut mesa, _) = mesa_con_controles(Manejada::Nada);
    let turno = que_se_deja(&mesa);
    let mira = |mesa: &mut Mesa, turno: &Turno| {
        mesa.cuadro(Vec::new());
        le_miran(turno)
    };
    // Como al iniciar con Windows: aún no se supo nada de su música.
    assert!(mira(&mut mesa, &turno), "recién abierto");
    drop(turno);
    let turno = que_se_deja(&mesa);
    assert!(mira(&mut mesa, &turno), "tras un corte");
    mesa.ventana.cierre(&mesa.ctx.clone(), true);
    assert!(!mira(&mut mesa, &turno), "al cerrar");
}

/// El botón de la lista vacía se lee como lo que tiene encima: a 12 y en negrita se
/// empastaba, sobre todo con otra fuente.
#[test]
fn el_boton_de_la_lista_vacia_lleva_letra_grande() {
    let (mut mesa, _) = Mesa::con(|v| (v.conocidos, v.huella, v.conexion) = (Vec::new(), None, Conexion::Esperando));
    mesa.tocar_texto("Celulares");
    let (titulo, boton) = (caja_de(&mut mesa, "No hay celulares emparejados"), caja_de(&mut mesa, "Emparejar un celular"));
    assert_eq!(boton.height(), titulo.height());
}
