//! «Actualizaciones»: qué versión hay, lo que trae y la búsqueda de cada día.

use std::time::Duration;

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use enlace::estado::{Equipo, Mic};
use novedad::{Aviso, Novedad, Version};

use super::bajada::{self, Ritmo};
use super::celulares::{bloque, cuando};
use super::guia::{DESCARGAS, abrir_web};
use super::piezas::{self, Icono, MEDIA, SUAVE, TEXTO, Tono, VOZ, con_alfa, letra, negrita, raya, texto, velo};
use super::textos::{Idioma, Textos};
use super::{Sitio, Ventana};
use crate::actualizar::{Cambio, Copia, Vista as Busqueda, ahora};
use crate::fichas::Fecha;
use crate::motor::{Conexion, Vista};
use crate::plataforma::animaciones;

pub struct TextosActualizar {
    pub titulo: &'static str,
    al_dia: &'static str,
    buscando: &'static str,
    nada_tuyo: &'static str,
    buscar: &'static str,
    cancelar: &'static str,
    en_pagina: &'static str,
    omitir: &'static str,
    abrir: &'static str,
    no_buscar: &'static str,
    no_comprobar: &'static str,
    /// Delante de la versión, en la fila de «Aspecto».
    pub hay: &'static str,
    /// El aviso partido en título y explicación.
    hay_algo: (&'static str, &'static str),
    esta_pc: &'static str,
    celular: &'static str,
    o_anterior: &'static str,
    tipo: &'static str,
    instalada: &'static str,
    portable: &'static str,
    suelta: &'static str,
    actualiza_app: &'static str,
    diaria: &'static str,
    ultima: &'static str,
    todavia_no: &'static str,
    publicada: &'static str,
    ver: &'static str,
    actualizar: &'static str,
    comprobada: &'static str,
    corta: &'static str,
    corta_mic: &'static str,
    corta_parlante: &'static str,
    despues: &'static str,
    ahora: &'static str,
    /// Delante de la versión, mientras se baja.
    descargando: &'static str,
    de: &'static str,
    pasos: [&'static str; 3],
    /// El tercero en la portable.
    paso_portable: &'static str,
    sin_sitio: &'static str,
    /// Delante de la versión nueva, al volver a abrirse.
    hecho: &'static str,
    solo: &'static str,
    entendido: &'static str,
    no_actualizo: &'static str,
    /// «{}» es la versión que se quedó.
    volvio: &'static str,
    no_llego: &'static str,
    sigue: &'static str,
    reintentar: &'static str,
}

pub const ES: TextosActualizar = TextosActualizar {
    titulo: "Actualizaciones",
    al_dia: "Tienes la última versión",
    buscando: "Buscando…",
    nada_tuyo: "Se lee un archivo de GitHub. No se manda nada tuyo.",
    buscar: "Buscar actualizaciones",
    cancelar: "Cancelar",
    en_pagina: "Esta copia se actualiza desde la página de descarga.",
    omitir: "Omitir esta versión",
    abrir: "Abrir la página",
    no_buscar: "No se pudo buscar",
    no_comprobar: "No se pudo comprobar",
    hay: "Hay una versión nueva:",
    hay_algo: ("Hay una versión nueva", "Ábrela en la página."),
    esta_pc: "Esta PC",
    celular: "Celular",
    o_anterior: "0.4.0 o anterior",
    tipo: "Tipo de copia",
    instalada: "Instalada",
    portable: "Portable",
    suelta: super::textos::aqui("Suelta", "Linux"),
    actualiza_app: "Actualiza la app del celular para usar lo nuevo. El micrófono sigue funcionando.",
    diaria: "Buscar una vez al día",
    ultima: "Última búsqueda",
    todavia_no: "todavía no",
    publicada: "Publicada",
    ver: "Ver en la página",
    actualizar: "Actualizar",
    comprobada: "comprobada con nuestra firma",
    corta: "Se cortará el sonido",
    corta_mic: "El micrófono está encendido. RustWaves se cierra unos segundos y vuelve a conectar solo.",
    corta_parlante: "El Parlante está encendido. RustWaves se cierra unos segundos y vuelve a conectar solo.",
    despues: "Después",
    ahora: "Actualizar ahora",
    descargando: "Descargando la",
    de: "de",
    pasos: ["Descargar", "Comprobar la firma y la huella", "Instalar (Windows pedirá permiso)"],
    paso_portable: "Instalar",
    sin_sitio: "No hay sitio o la carpeta no deja escribir.",
    hecho: "Actualizado a la",
    solo: "Tu celular se conecta solo, como siempre.",
    entendido: "Entendido",
    no_actualizo: "No se pudo actualizar",
    volvio: "La versión nueva no abrió. Volvió la {}, sin cambios en tus ajustes ni en tu emparejamiento.",
    no_llego: "La descarga no llegó bien. Sigue la {}, sin cambios.",
    sigue: "Sigue la {}, sin cambios.",
    reintentar: "Reintentar",
};

pub const EN: TextosActualizar = TextosActualizar {
    titulo: "Updates",
    al_dia: "You have the latest version",
    buscando: "Checking…",
    nada_tuyo: "One file is read from GitHub. Nothing of yours is sent.",
    buscar: "Check for updates",
    cancelar: "Cancel",
    en_pagina: "This copy is updated from the download page.",
    omitir: "Skip this version",
    abrir: "Open the page",
    no_buscar: "Could not check",
    no_comprobar: "Could not verify",
    hay: "There is a new version:",
    hay_algo: ("There is a new version", "Open it on the page."),
    esta_pc: "This PC",
    celular: "Phone",
    o_anterior: "0.4.0 or earlier",
    tipo: "Type of copy",
    instalada: "Installed",
    portable: "Portable",
    suelta: super::textos::aqui("Loose", "Linux"),
    actualiza_app: "Update the phone app to use what is new. The microphone keeps working.",
    diaria: "Check once a day",
    ultima: "Last check",
    todavia_no: "not yet",
    publicada: "Published",
    ver: "See on the page",
    actualizar: "Update",
    comprobada: "verified with our signature",
    corta: "The sound will stop",
    corta_mic: "The microphone is on. RustWaves closes for a few seconds and reconnects by itself.",
    corta_parlante: "Speaker is on. RustWaves closes for a few seconds and reconnects by itself.",
    despues: "Later",
    ahora: "Update now",
    descargando: "Downloading",
    de: "of",
    pasos: ["Download", "Check the signature and the fingerprint", "Install (Windows will ask permission)"],
    paso_portable: "Install",
    sin_sitio: "There is no room, or the folder cannot be written to.",
    hecho: "Updated to",
    solo: "Your phone connects by itself, as always.",
    entendido: "Got it",
    no_actualizo: "Could not update",
    volvio: "The new version did not open. {} is back, with your settings and pairing unchanged.",
    no_llego: "The download did not arrive well. {} stays, unchanged.",
    sigue: "{} stays, unchanged.",
    reintentar: "Try again",
};

/// Cada cuánto se mira si ya llegó la respuesta.
const ESPERANDO: Duration = Duration::from_millis(200);
/// Con la barra a la vista, cada cuánto se redibujan sus hilos.
const CUADRO: Duration = Duration::from_millis(33);

/// Lo que se enseña en el escenario.
struct Escena<'a> {
    titulo: String,
    explica: String,
    sello: (Icono, Color32),
    novedad: Option<&'a Novedad>,
    /// Lo bajado, de 0 a 1.
    barra: Option<f32>,
    /// El paso en que se va, de los tres.
    paso: Option<usize>,
    /// Los botones de abajo, con lo que hace cada uno.
    botones: Vec<(&'a str, Tono, Pulsado)>,
}

impl<'a> Escena<'a> {
    fn nueva(
        titulo: impl Into<String>,
        explica: impl Into<String>,
        sello: (Icono, Color32),
        botones: Vec<(&'a str, Tono, Pulsado)>,
    ) -> Escena<'a> {
        let (titulo, explica) = (titulo.into(), explica.into());
        Escena { titulo, explica, sello, novedad: None, barra: None, paso: None, botones }
    }
}

#[derive(Debug, Clone, Copy)]
enum Pulsado {
    Buscar,
    Cancelar,
    Omitir,
    Abrir,
    Actualizar,
    Despues,
    /// Actualizar aunque se corte el sonido.
    Ahora,
    Entendido,
}

/// Lo que se cortaría al actualizar, dicho para preguntarlo.
fn lo_que_se_corta(v: &Vista, t: &TextosActualizar) -> Option<&'static str> {
    v.suena().then(|| if v.mic == Mic::Apagado { t.corta_parlante } else { t.corta_mic })
}

fn en_megas(bytes: u64, idioma: Idioma) -> String {
    let megas = format!("{:.1}", bytes as f64 / 1e6);
    if idioma == Idioma::Es { megas.replace('.', ",") } else { megas }
}

/// Cómo va, o cómo fue, la actualización.
fn escena_del_cambio<'a>(b: &'a Busqueda, t: &'a TextosActualizar, idioma: Idioma) -> Option<Escena<'a>> {
    let esta = Version::ESTA.to_string();
    let publicada = match &b.aviso {
        Some(Aviso::Hay { novedad, .. }) => Some(novedad.version),
        _ => None,
    };
    let descargando = || format!("{} {}", t.descargando, publicada.map_or_else(String::new, |v| v.to_string()));
    let bajar = (Icono::Bajar, VOZ);
    let mal = (Icono::Alerta, MEDIA);
    // Sin la versión anunciada a mano no hay qué reintentar.
    let salidas = || {
        let abrir = (t.abrir, Tono::Normal, Pulsado::Abrir);
        let otra = publicada.map(|_| (t.reintentar, Tono::Principal, Pulsado::Actualizar));
        [Some(abrir), otra].into_iter().flatten().collect()
    };
    let no = |explica: &str| Escena::nueva(t.no_actualizo, explica.replace("{}", &esta), mal, salidas());
    Some(match &b.cambio {
        // En espera se ve la pregunta; y si ya no suena nada, la oferta.
        Cambio::Ninguno | Cambio::Espera => return None,
        &Cambio::Bajando { van, total } => {
            let explica = if total == 0 {
                String::new()
            } else {
                format!("{} {} {} MB", en_megas(van, idioma), t.de, en_megas(total, idioma))
            };
            let cancelar = vec![(t.cancelar, Tono::Normal, Pulsado::Cancelar)];
            let barra = Some(van as f32 / total.max(1) as f32);
            Escena { barra, paso: Some(0), ..Escena::nueva(descargando(), explica, bajar, cancelar) }
        }
        Cambio::Instalando => {
            Escena { barra: Some(1.0), paso: Some(2), ..Escena::nueva(descargando(), "", bajar, Vec::new()) }
        }
        Cambio::Fallo => no(t.no_llego),
        Cambio::NoInstalo => no(t.sigue),
        Cambio::SinSitio => no(t.sin_sitio),
        Cambio::Volvio => no(t.volvio),
        Cambio::Hecho(novedad) => {
            let entendido = vec![(t.entendido, Tono::Principal, Pulsado::Entendido)];
            let titulo = format!("{} {esta}", t.hecho);
            let escena = Escena::nueva(titulo, t.solo, (Icono::Bien, piezas::BUENA), entendido);
            Escena { novedad: novedad.as_ref(), ..escena }
        }
    })
}

fn escena<'a>(b: &'a Busqueda, t: &'a TextosActualizar, idioma: Idioma, copia: Copia) -> Escena<'a> {
    if let Some(escena) = escena_del_cambio(b, t, idioma) {
        return escena;
    }
    let simple = |titulo: &str, explica: &str, sello, botones| Escena::nueva(titulo, explica, sello, botones);
    let buscar = vec![(t.buscar, Tono::Normal, Pulsado::Buscar)];
    let mal = (Icono::Alerta, MEDIA);
    if b.buscando {
        let cancelar = vec![(t.cancelar, Tono::Normal, Pulsado::Cancelar)];
        return simple(t.buscando, t.nada_tuyo, (Icono::Lupa, TEXTO), cancelar);
    }
    if b.sin_red {
        return simple(t.no_buscar, "", mal, buscar);
    }
    match &b.aviso {
        Some(Aviso::AlDia) => simple(t.al_dia, "", (Icono::Bien, piezas::BUENA), buscar),
        Some(Aviso::NoValida) => simple(t.no_comprobar, "", mal, buscar),
        Some(Aviso::VerPagina) => {
            let abrir = vec![(t.abrir, Tono::Principal, Pulsado::Abrir)];
            simple(t.hay_algo.0, t.hay_algo.1, (Icono::Web, VOZ), abrir)
        }
        Some(Aviso::Hay { novedad, omitida }) => {
            let omitir = (!omitida).then_some((t.omitir, Tono::Normal, Pulsado::Omitir));
            // Se actualiza sola solo la copia que tiene su archivo publicado.
            let suyo = copia.archivo().and_then(|nombre| novedad.archivos.iter().find(|a| a.nombre == nombre));
            let (explica, sello, finales) = match suyo {
                Some(archivo) => (
                    format!("{} MB · {}", en_megas(archivo.tamano, idioma), t.comprobada),
                    (Icono::Bajar, VOZ),
                    vec![
                        (t.ver, Tono::Normal, Pulsado::Abrir),
                        (t.actualizar, Tono::Principal, Pulsado::Actualizar),
                    ],
                ),
                None => (t.en_pagina.into(), (Icono::Web, VOZ), vec![(t.abrir, Tono::Principal, Pulsado::Abrir)]),
            };
            let botones = omitir.into_iter().chain(finales).collect();
            let titulo = format!("RustWaves {}", novedad.version);
            Escena { novedad: Some(novedad), ..Escena::nueva(titulo, explica, sello, botones) }
        }
        None => simple(&format!("RustWaves {}", Version::ESTA), "", (Icono::Lupa, TEXTO), buscar),
    }
}

impl Ventana {
    /// Lo que se sabe de versiones nuevas, si este programa las busca.
    pub(super) fn busqueda(&self) -> Option<Busqueda> {
        self.busqueda.as_ref().map(|b| b.vista())
    }

    /// La versión por la que hay que poner el punto.
    pub(super) fn version_nueva(&self) -> Option<Version> {
        self.busqueda().and_then(|b| b.nueva(Version::ESTA))
    }

    /// Entra en la vista. Si se sabe que hay una nueva pero no cuál es, se
    /// busca.
    pub(super) fn ir_a_actualizaciones(&mut self) {
        if let Some(b) = &self.busqueda {
            let vista = b.vista();
            if vista.aviso.is_none() && !vista.buscando && vista.nueva(Version::ESTA).is_some() {
                b.buscar();
            }
            self.ir(Sitio::Actualizar);
        }
    }

    pub(super) fn actualizaciones(&mut self, ui: &mut Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let Some(busqueda) = self.busqueda() else { return };
        let lado = Rect::from_min_max(pos2(cuerpo.max.x - 280.0, cuerpo.min.y), cuerpo.max);
        let caja = Rect::from_min_max(cuerpo.min, pos2(lado.min.x - 8.0, cuerpo.max.y));
        let idioma = self.ajustes.idioma;
        let Some(copia) = self.busqueda.as_ref().map(|b| b.copia()) else { return };
        let corte = lo_que_se_corta(v, t.novedad);
        let espera = busqueda.cambio == Cambio::Espera;
        let escena = match corte.filter(|_| self.preguntando_actualizar || espera) {
            Some(explica) => {
                let icono = if v.mic == Mic::Apagado { Icono::Altavoz } else { Icono::Microfono };
                let botones = vec![
                    (t.novedad.despues, Tono::Normal, Pulsado::Despues),
                    (t.novedad.ahora, Tono::Principal, Pulsado::Ahora),
                ];
                Escena::nueva(t.novedad.corta, explica, (icono, MEDIA), botones)
            }
            None => escena(&busqueda, t.novedad, idioma, copia),
        };
        let [bajar, comprobar, instalar] = t.novedad.pasos;
        // La portable no pide permiso a Windows.
        let instalar = if copia == Copia::Portable { t.novedad.paso_portable } else { instalar };
        let hay_barra = escena.barra.is_some();
        if hay_barra {
            let van = match busqueda.cambio {
                Cambio::Bajando { van, .. } => Some(van),
                _ => None,
            };
            self.ritmo.avanzar(van, ui.input(|i| i.time), animaciones());
        }
        let pulsado = dibujar_escena(ui, caja, &escena, [bajar, comprobar, instalar], idioma, &self.ritmo);
        self.ficha_de_versiones(ui, lado, t, v, &busqueda);
        let Some(b) = &self.busqueda else { return };
        match pulsado {
            Some(Pulsado::Buscar) => b.buscar(),
            Some(Pulsado::Cancelar) => b.cancelar(),
            Some(Pulsado::Omitir) => b.omitir(),
            Some(Pulsado::Abrir) => {
                // Ya se vio cómo fue.
                if busqueda.cambio != Cambio::Ninguno {
                    b.entendido();
                }
                abrir_web(DESCARGAS);
            }
            Some(Pulsado::Actualizar) if corte.is_some() => self.preguntando_actualizar = true,
            Some(como @ (Pulsado::Actualizar | Pulsado::Ahora)) => {
                self.preguntando_actualizar = false;
                b.actualizar(matches!(como, Pulsado::Ahora));
            }
            Some(Pulsado::Despues) => {
                self.preguntando_actualizar = false;
                if espera {
                    b.cancelar();
                }
            }
            Some(Pulsado::Entendido) => b.entendido(),
            None => {}
        }
        let en_marcha = matches!(busqueda.cambio, Cambio::Bajando { .. } | Cambio::Instalando);
        if busqueda.buscando || en_marcha {
            let se_ven = hay_barra && !ui.input(|i| i.viewport().minimized == Some(true));
            ui.ctx().request_repaint_after(if se_ven { CUADRO } else { ESPERANDO });
        }
    }

    /// La columna derecha: las versiones de cada lado y la búsqueda diaria.
    fn ficha_de_versiones(&mut self, ui: &mut Ui, rect: Rect, t: &Textos, v: &Vista, busqueda: &Busqueda) {
        let n = t.novedad;
        let (izq, der) = (rect.min.x + 12.0, rect.max.x - 12.0);
        let Some(b) = &self.busqueda else { return };

        // El celular solo cuenta si está conectado y ya dijo qué trae.
        let equipo = v.equipo.filter(|_| v.conexion == Conexion::Conectado);
        let vieja = equipo.is_some_and(|e| e.is_none_or(|e: Equipo| e.version < Version::ESTA));
        let mut filas = vec![(n.esta_pc.to_string(), Version::ESTA.to_string())];
        if let Some(equipo) = equipo {
            let nombre = format!("{} · {}", n.celular, super::lado::nombre(v, t));
            filas.push((nombre, equipo.map_or_else(|| n.o_anterior.into(), |e| e.version.to_string())));
        }
        let clase = match b.copia() {
            Copia::Instalada => n.instalada,
            Copia::Portable => n.portable,
            Copia::Msi => ".msi",
            Copia::Suelta => n.suelta,
        };
        filas.push((n.tipo.into(), clase.into()));

        let nota = vieja.then(|| ui.painter().layout(n.actualiza_app.into(), letra(12.0), MEDIA, der - izq));
        let alto = 40.0 * filas.len() as f32 + nota.as_ref().map_or(0.0, |g| g.size().y + 16.0);
        let caja = Rect::from_min_size(rect.min, vec2(rect.width(), alto));
        piezas::tarjeta(ui, caja);
        let mut y = caja.min.y;
        for (i, (nombre, valor)) in filas.iter().enumerate() {
            if i > 0 {
                raya(ui, izq..=der, y);
            }
            let escrito = texto(ui, pos2(der, y + 20.0), Align2::RIGHT_CENTER, valor, letra(12.5), SUAVE);
            // Un nombre largo se corta antes de tocar el valor.
            let hueco = Rect::from_min_max(pos2(izq, y), pos2(escrito.min.x - 8.0, y + 40.0));
            ui.painter().with_clip_rect(hueco).text(
                pos2(izq, y + 20.0),
                Align2::LEFT_CENTER,
                nombre,
                letra(13.0),
                TEXTO,
            );
            y += 40.0;
        }
        if let Some(galera) = nota {
            raya(ui, izq..=der, y);
            ui.painter().galley(pos2(izq, y + 8.0), galera, MEDIA);
        }

        let publicada = match &busqueda.aviso {
            Some(Aviso::Hay { novedad, .. }) => Some(novedad.version),
            _ => None,
        };
        let alto = if publicada.is_some() { 124.0 } else { 84.0 };
        let caja = Rect::from_min_size(pos2(rect.min.x, caja.max.y + 8.0), vec2(rect.width(), alto));
        piezas::tarjeta(ui, caja);
        let fila = Rect::from_min_size(pos2(izq, caja.min.y), vec2(der - izq, 44.0));
        texto(ui, fila.left_center(), Align2::LEFT_CENTER, n.diaria, letra(13.0), TEXTO);
        let sola = busqueda.memoria.buscar_sola;
        if piezas::interruptor(ui, "diaria", fila, sola) {
            b.automatica(!sola);
        }
        let ultima = match busqueda.memoria.ultima {
            0 => n.todavia_no.to_string(),
            cuando_fue => {
                let hoy = Fecha::ahora();
                cuando(Some(hoy.menos(ahora().saturating_sub(cuando_fue))), hoy, t, true)
            }
        };
        let filas = [Some((n.ultima, ultima)), publicada.map(|p| (n.publicada, p.to_string()))];
        for (i, (nombre, valor)) in filas.into_iter().flatten().enumerate() {
            let y = caja.min.y + 44.0 + 40.0 * i as f32;
            raya(ui, izq..=der, y);
            texto(ui, pos2(izq, y + 20.0), Align2::LEFT_CENTER, nombre, letra(13.0), TEXTO);
            texto(ui, pos2(der, y + 20.0), Align2::RIGHT_CENTER, &valor, letra(12.5), SUAVE);
        }

        let zona = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 36.0), rect.max);
        if piezas::boton(ui, "volver-novedad", zona, t.volver, Tono::Normal) {
            self.ir(Sitio::Ajustes);
        }
    }
}

/// Los tres pasos, con el que va marcado.
fn dibujar_pasos(ui: &Ui, arriba: f32, centro: f32, nombres: [&str; 3], va: usize) {
    let ancho = nombres
        .map(|n| ui.painter().layout_no_wrap(n.into(), letra(13.0), TEXTO).size().x)
        .into_iter()
        .fold(0.0, f32::max);
    let izq = centro - (ancho + 20.0) / 2.0;
    for (i, nombre) in nombres.into_iter().enumerate() {
        let y = arriba + 24.0 * i as f32;
        let marca = pos2(izq + 6.0, y);
        if i < va {
            piezas::icono(ui, Icono::Bien, marca, 14.0, piezas::BUENA);
        } else if i == va {
            ui.painter().circle_filled(marca, 4.0, VOZ);
        } else {
            ui.painter().circle_stroke(marca, 4.0, Stroke::new(1.0, SUAVE));
        }
        let color = if i <= va { TEXTO } else { SUAVE };
        texto(ui, pos2(izq + 20.0, y), Align2::LEFT_CENTER, nombre, letra(13.0), color);
    }
}

/// El escenario: título, sello, lo que trae y los botones. Devuelve el tocado.
fn dibujar_escena(
    ui: &Ui,
    caja: Rect,
    escena: &Escena,
    pasos: [&str; 3],
    idioma: Idioma,
    ritmo: &Ritmo,
) -> Option<Pulsado> {
    bloque(ui, caja);
    let x = caja.center().x;
    let ancho = caja.width() - 40.0;
    texto(ui, pos2(x, caja.min.y + 34.0), Align2::CENTER_CENTER, &escena.titulo, negrita(19.0), TEXTO);
    let mut explica = eframe::egui::text::LayoutJob::simple(escena.explica.clone(), letra(12.5), SUAVE, ancho);
    explica.halign = eframe::egui::Align::Center;
    let explica = ui.painter().layout_job(explica);
    ui.painter().galley(pos2(x, caja.min.y + 52.0), explica, SUAVE);

    let sello = Rect::from_center_size(pos2(x, caja.min.y + 130.0), vec2(72.0, 72.0));
    let (que, color) = escena.sello;
    let borde = if color == TEXTO { velo(0.16) } else { con_alfa(color, 0.5) };
    let fondo = Color32::from_rgb(0x0e, 0x0e, 0x0e);
    ui.painter().rect(sello, CornerRadius::same(20), fondo, Stroke::new(1.0, borde), StrokeKind::Inside);
    piezas::icono(ui, que, sello.center(), 34.0, color);

    if let Some(va) = escena.barra {
        // Cabe entre el sello y los pasos, con la onda más alta.
        let entera = Rect::from_center_size(pos2(x, caja.min.y + 187.0), vec2(caja.width() - 48.0, 40.0));
        bajada::barra(ui, entera, va, ritmo);
    }
    if let Some(va) = escena.paso {
        dibujar_pasos(ui, caja.min.y + 216.0, x, pasos, va);
    }

    if let Some(novedad) = escena.novedad {
        let notas = if idioma == Idioma::Es { &novedad.notas_es } else { &novedad.notas_en };
        if !notas.is_empty() {
            let lista = Rect::from_min_max(
                pos2(caja.min.x + 20.0, caja.min.y + 180.0),
                pos2(caja.max.x - 20.0, caja.max.y - 56.0),
            );
            let galeras: Vec<_> = notas
                .iter()
                .map(|nota| ui.painter().layout(nota.clone(), letra(12.5), TEXTO, lista.width() - 40.0))
                .collect();
            let alto = galeras.iter().map(|g| g.size().y + 2.0).sum::<f32>() + 18.0;
            let fondo_lista = Rect::from_min_size(lista.min, vec2(lista.width(), alto.min(lista.height())));
            piezas::tarjeta(ui, fondo_lista);
            let pintor = ui.painter().with_clip_rect(fondo_lista);
            let mut y = lista.min.y + 10.0;
            for galera in galeras {
                pintor.circle_filled(pos2(lista.min.x + 16.0, y + 8.0), 2.5, SUAVE);
                let alto = galera.size().y;
                pintor.galley(pos2(lista.min.x + 28.0, y), galera, TEXTO);
                y += alto + 2.0;
            }
        }
    }

    // Tres botones caben ajustados.
    let (margen, minimo) = if escena.botones.len() > 2 { (28.0, 100.0) } else { (36.0, 140.0) };
    let anchos: Vec<f32> = escena
        .botones
        .iter()
        .map(|(que, ..)| {
            let galera = ui.painter().layout_no_wrap(que.to_string(), negrita(14.0), TEXTO);
            (galera.size().x + margen).max(minimo)
        })
        .collect();
    let todo = anchos.iter().sum::<f32>() + 8.0 * anchos.len().saturating_sub(1) as f32;
    let mut izq = x - todo / 2.0;
    let mut pulsado = None;
    for (&(que, tono, hace), ancho) in escena.botones.iter().zip(anchos) {
        let zona = Rect::from_min_size(pos2(izq, caja.max.y - 46.0), vec2(ancho, 36.0));
        if piezas::boton(ui, que, zona, que, tono) {
            pulsado = Some(hace);
        }
        izq += ancho + 8.0;
    }
    pulsado
}
