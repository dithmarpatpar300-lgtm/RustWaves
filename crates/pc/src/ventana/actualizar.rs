//! Las versiones, a la derecha de «Acerca de RustWaves»: si hay una nueva, lo
//! que trae, cómo va y la búsqueda de cada día.

use std::time::Duration;

use eframe::egui::{Align, Align2, Color32, CornerRadius, Id, Rect, Ui, UiBuilder, pos2, vec2};
use enlace::estado::{Equipo, Mic};
use novedad::{Aviso, Novedad, Version};

use super::Ventana;
use super::actualizar_textos::TextosActualizar;
use super::bajada::{self, Ritmo};
use super::celulares::cuando;
use super::guia::{DESCARGAS, abrir_web};
use super::piezas::{self, Icono, MEDIA, SUAVE, TEXTO, codigo, fuerte, letra, negrita, raya, texto};
use super::pregunta_textos;
use super::textos::{Idioma, Textos};
use crate::actualizar::{Cambio, Copia, Vista as Busqueda, ahora};
use crate::fichas::Fecha;
use crate::motor::{Conexion, Vista};
use crate::plataforma::animaciones;

pub(super) const WEB: &str = "https://github.com/dithmarpatpar300-lgtm/RustWaves";

/// Cada cuánto se mira si ya llegó la respuesta.
const ESPERANDO: Duration = Duration::from_millis(200);
/// Con la barra a la vista, cada cuánto se redibujan sus hilos.
const CUADRO: Duration = Duration::from_millis(33);
/// Lo que mide lo de abajo: la búsqueda de cada día y cada dato.
const DIARIA: f32 = 61.0;
const DATO: f32 = 26.0;
/// Lo que tarda en verse un aviso que cambia.
const CAMBIA: f64 = 0.15;

/// Un botón: lo que dice, si es el que se espera que se toque y qué hace.
type Boton<'a> = (&'a str, bool, Pulsado);

/// Lo que se cuenta arriba.
struct Escena<'a> {
    titulo: String,
    explica: String,
    sello: (Icono, Color32),
    novedad: Option<&'a Novedad>,
    /// Lo bajado, de 0 a 1.
    barra: Option<f32>,
    botones: Vec<Boton<'a>>,
    /// Sin nada que decidir va centrada; si no, con el dibujo al lado.
    centrada: bool,
    /// Con el enlace a la página debajo.
    con_pagina: bool,
}

impl<'a> Escena<'a> {
    fn nueva(
        titulo: impl Into<String>,
        explica: impl Into<String>,
        sello: (Icono, Color32),
        botones: Vec<Boton<'a>>,
    ) -> Escena<'a> {
        let (titulo, explica) = (titulo.into(), explica.into());
        Escena { titulo, explica, sello, novedad: None, barra: None, botones, centrada: false, con_pagina: false }
    }

    fn centrada(self) -> Escena<'a> {
        Escena { centrada: true, ..self }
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

/// Lo que se cortaría al actualizar, dicho para preguntarlo: dibujo, título y
/// explicación. El envío va primero, porque no vuelve solo.
fn lo_que_se_corta(v: &Vista, idioma: Idioma, t: &TextosActualizar) -> Option<(Icono, &'static str, &'static str)> {
    let suyos = pregunta_textos::de(idioma);
    if v.envio.a_medias() {
        return Some((Icono::Subir, suyos.a_medias, suyos.se_corta));
    }
    if v.envio.esperando() {
        return Some((Icono::Subir, suyos.espera, suyos.se_olvida));
    }
    let suena = match v.mic {
        Mic::Apagado => (Icono::Altavoz, t.corta, t.corta_parlante),
        _ => (Icono::Microfono, t.corta, t.corta_mic),
    };
    v.suena().then_some(suena)
}

fn en_megas(bytes: u64, idioma: Idioma) -> String {
    let megas = format!("{:.1}", bytes as f64 / 1e6);
    if idioma == Idioma::Es { megas.replace('.', ",") } else { megas }
}

/// Cómo va, o cómo fue, la actualización.
fn escena_del_cambio<'a>(b: &'a Busqueda, t: &'a TextosActualizar, idioma: Idioma, copia: Copia) -> Option<Escena<'a>> {
    let esta = Version::ESTA.to_string();
    let publicada = match &b.aviso {
        Some(Aviso::Hay { novedad, .. }) => Some(novedad.version),
        _ => None,
    };
    let bajar = (Icono::Bajar, TEXTO);
    let mal = (Icono::Alerta, MEDIA);
    // Sin la versión anunciada a mano no hay qué reintentar.
    let salidas = || {
        let abrir = (t.abrir, publicada.is_none(), Pulsado::Abrir);
        let otra = publicada.map(|_| (t.reintentar, true, Pulsado::Actualizar));
        [otra, Some(abrir)].into_iter().flatten().collect()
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
            let titulo = format!("{} {}", t.descargando, publicada.map_or_else(String::new, |v| v.to_string()));
            let cancelar = vec![(t.cancelar, false, Pulsado::Cancelar)];
            let barra = Some(van as f32 / total.max(1) as f32);
            Escena { barra, ..Escena::nueva(titulo, explica, bajar, cancelar) }
        }
        Cambio::Instalando => {
            // La portable no pide permiso a Windows.
            let permiso = if copia == Copia::Portable { "" } else { t.permiso };
            Escena { barra: Some(1.0), ..Escena::nueva(t.instalando, permiso, bajar, Vec::new()) }
        }
        Cambio::Fallo => no(t.no_llego),
        Cambio::NoInstalo => no(t.sigue),
        Cambio::SinSitio => no(t.sin_sitio),
        Cambio::Volvio => no(t.volvio),
        Cambio::Hecho(novedad) => {
            let entendido = vec![(t.entendido, true, Pulsado::Entendido)];
            let titulo = format!("{} {esta}", t.hecho);
            let escena = Escena::nueva(titulo, t.solo, (Icono::Bien, piezas::BUENA), entendido);
            // Con lo que trae, la lista pide el dibujo al lado.
            let trae = novedad.as_ref().filter(|n| !notas(n, idioma).is_empty());
            Escena { novedad: trae, centrada: trae.is_none(), ..escena }
        }
    })
}

fn escena<'a>(b: &'a Busqueda, t: &'a TextosActualizar, idioma: Idioma, copia: Copia) -> Escena<'a> {
    if let Some(escena) = escena_del_cambio(b, t, idioma, copia) {
        return escena;
    }
    let simple = |titulo: &str, explica: &str, sello, botones| Escena::nueva(titulo, explica, sello, botones);
    let buscar = vec![(t.buscar, false, Pulsado::Buscar)];
    let mal = (Icono::Alerta, MEDIA);
    let tienes = format!("{} {}", t.tienes, Version::ESTA);
    if b.buscando {
        let cancelar = vec![(t.cancelar, false, Pulsado::Cancelar)];
        return simple(t.buscando, t.nada_tuyo, (Icono::Lupa, TEXTO), cancelar).centrada();
    }
    if b.sin_red {
        return simple(t.no_buscar, "", mal, buscar).centrada();
    }
    match &b.aviso {
        Some(Aviso::AlDia) => {
            let esta = format!("RustWaves {}", Version::ESTA);
            simple(t.al_dia, &esta, (Icono::Bien, piezas::BUENA), buscar).centrada()
        }
        Some(Aviso::NoValida) => simple(t.no_comprobar, "", mal, buscar).centrada(),
        Some(Aviso::VerPagina) => {
            let abrir = vec![(t.abrir, true, Pulsado::Abrir)];
            simple(t.hay_algo.0, t.hay_algo.1, (Icono::Web, TEXTO), abrir)
        }
        Some(Aviso::Hay { novedad, omitida }) => {
            // Se actualiza sola solo la copia que tiene su archivo publicado.
            let suyo = copia.archivo().and_then(|nombre| novedad.archivos.iter().find(|a| a.nombre == nombre));
            let (explica, sello, principal) = match suyo {
                Some(archivo) => (
                    format!("{tienes} · {} MB · {}", en_megas(archivo.tamano, idioma), t.comprobada),
                    (Icono::Bajar, TEXTO),
                    (t.actualizar, true, Pulsado::Actualizar),
                ),
                None => (t.en_pagina.into(), (Icono::Web, TEXTO), (t.abrir, true, Pulsado::Abrir)),
            };
            let omitir = (!omitida).then_some((t.omitir, false, Pulsado::Omitir));
            let botones = [Some(principal), omitir].into_iter().flatten().collect();
            let titulo = format!("{} {}", t.hay, novedad.version);
            let escena = Escena::nueva(titulo, explica, sello, botones);
            Escena { novedad: Some(novedad), con_pagina: suyo.is_some(), ..escena }
        }
        None => simple(&tienes, "", (Icono::Lupa, TEXTO), buscar).centrada(),
    }
}

/// Lo que trae una versión, en el idioma puesto.
fn notas(novedad: &Novedad, idioma: Idioma) -> &[String] {
    if idioma == Idioma::Es { &novedad.notas_es } else { &novedad.notas_en }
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

    /// Si se sabe que hay una nueva pero no cuál es, se busca.
    pub(super) fn buscar_cual_es(&self) {
        let Some(b) = &self.busqueda else { return };
        let vista = b.vista();
        if vista.aviso.is_none() && !vista.buscando && vista.nueva(Version::ESTA).is_some() {
            b.buscar();
        }
    }

    /// La columna derecha de «Acerca de RustWaves».
    pub(super) fn versiones(&mut self, ui: &mut Ui, caja: Rect, t: &Textos, v: &Vista) {
        piezas::tarjeta(ui, caja);
        let busqueda = self.busqueda();
        let copia = self.busqueda.as_ref().map(|b| b.copia());
        let arriba = self.datos(ui, caja, t, v, busqueda.as_ref());
        let sitio = Rect::from_min_max(caja.min, pos2(caja.max.x, arriba));
        let (Some(busqueda), Some(copia)) = (busqueda, copia) else {
            // Esta copia no busca versiones: se dice cuál es, y nada más.
            let tienes = format!("{} {}", t.novedad.tienes, Version::ESTA);
            let escena = Escena::nueva(tienes, "", (Icono::Info, TEXTO), Vec::new()).centrada();
            dibujar_escena(ui, sitio, &escena, t.novedad, self.ajustes.idioma, &self.ritmo);
            return;
        };

        let corte = lo_que_se_corta(v, self.ajustes.idioma, t.novedad);
        let espera = busqueda.cambio == Cambio::Espera;
        let escena = match corte.filter(|_| self.preguntando_actualizar || espera) {
            Some((icono, titulo, explica)) => {
                let botones =
                    vec![(t.novedad.ahora, true, Pulsado::Ahora), (t.novedad.despues, false, Pulsado::Despues)];
                Escena::nueva(titulo, explica, (icono, MEDIA), botones)
            }
            None => escena(&busqueda, t.novedad, self.ajustes.idioma, copia),
        };
        let hay_barra = escena.barra.is_some();
        if hay_barra {
            let van = match busqueda.cambio {
                Cambio::Bajando { van, .. } => Some(van),
                _ => None,
            };
            self.ritmo.avanzar(van, ui.input(|i| i.time), animaciones());
        }
        let pulsado = dibujar_escena(ui, sitio, &escena, t.novedad, self.ajustes.idioma, &self.ritmo);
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

    /// Lo de abajo: la búsqueda de cada día y las versiones de cada lado.
    /// Devuelve dónde empieza.
    fn datos(&self, ui: &Ui, caja: Rect, t: &Textos, v: &Vista, busqueda: Option<&Busqueda>) -> f32 {
        let n = t.novedad;
        let (izq, der) = (caja.min.x + 16.0, caja.max.x - 16.0);
        // El celular solo cuenta si está conectado y ya dijo qué trae.
        let equipo = v.equipo.filter(|_| v.conexion == Conexion::Conectado);
        let vieja = equipo.is_some_and(|e| e.is_none_or(|e: Equipo| e.version < Version::ESTA));
        let del_celular = match equipo {
            Some(equipo) => equipo.map_or_else(|| n.o_anterior.to_string(), |e| e.version.to_string()),
            None if v.conexion == Conexion::Conectado => "—".into(),
            None => t.sin_conexion.into(),
        };
        let clase = self.busqueda.as_ref().map(|b| match b.copia() {
            Copia::Instalada => n.instalada,
            Copia::Portable => n.portable,
            Copia::Msi => ".msi",
            Copia::Suelta => n.suelta,
        });
        let filas = [
            Some((n.esta_pc, Version::ESTA.to_string())),
            Some((n.celular, del_celular)),
            clase.map(|clase| (n.tipo, clase.to_string())),
        ];
        let cuantas = filas.iter().flatten().count() as f32;
        let nota = vieja.then(|| piezas::galera_en(ui, n.actualiza_app, letra(11.5), MEDIA, der - izq));

        let mut y = caja.max.y - 9.0 - DATO * cuantas;
        for (nombre, valor) in filas.into_iter().flatten() {
            let medio = y + DATO / 2.0;
            texto(ui, pos2(izq, medio), Align2::LEFT_CENTER, nombre, letra(12.5), TEXTO);
            // Una versión va como código; «Instalada», no.
            let version = valor.starts_with(|c: char| c.is_ascii_digit());
            let fuente = if version { codigo(13.0) } else { letra(12.5) };
            texto(ui, pos2(der, medio), Align2::RIGHT_CENTER, &valor, fuente, SUAVE);
            y += DATO;
        }
        let mut arriba = caja.max.y - 17.0 - DATO * cuantas;
        if let Some(galera) = nota {
            arriba -= galera.size().y + 4.0;
            ui.painter().galley(pos2(izq, arriba + 8.0), galera, MEDIA);
        }
        if let (Some(busqueda), Some(b)) = (busqueda, &self.busqueda) {
            raya(ui, izq..=der, arriba);
            arriba -= DIARIA;
            texto(ui, pos2(izq, arriba + 23.5), Align2::LEFT_CENTER, n.diaria, letra(13.5), TEXTO);
            let ultima = match busqueda.memoria.ultima {
                0 => n.todavia_no.to_string(),
                cuando_fue => {
                    let hoy = Fecha::ahora();
                    cuando(Some(hoy.menos(ahora().saturating_sub(cuando_fue))), hoy, t, true)
                }
            };
            let dicho = format!("{} {ultima}", n.ultima);
            texto(ui, pos2(izq, arriba + 39.0), Align2::LEFT_CENTER, &dicho, letra(11.5), SUAVE);
            let fila = Rect::from_min_size(pos2(izq, arriba + 17.0), vec2(der - izq, 28.0));
            let sola = busqueda.memoria.buscar_sola;
            if piezas::interruptor(ui, "diaria", fila, sola) {
                b.automatica(!sola);
            }
        }
        raya(ui, caja.min.x + 1.0..=caja.max.x - 1.0, arriba);
        arriba
    }
}

/// Lo visible de un aviso que acaba de cambiar.
fn aparece(ui: &Ui, titulo: &str) -> f32 {
    let (id, ahora) = (Id::unique("aviso-visto"), ui.input(|i| i.time));
    // Lo que se descarga cambia de cifra, no de aviso.
    let visto: Option<(String, f64)> = ui.data(|d| d.get_temp(id));
    let desde = match visto {
        Some((era, desde)) if era == titulo => desde,
        otro => {
            let desde = if otro.is_some() && animaciones() { ahora } else { ahora - CAMBIA };
            ui.data_mut(|d| d.insert_temp(id, (titulo.to_string(), desde)));
            desde
        }
    };
    let u = ((ahora - desde) / CAMBIA).min(1.0) as f32;
    if u < 1.0 {
        ui.ctx().request_repaint();
    }
    0.2 + 0.8 * u
}

/// El aviso, de arriba abajo. Devuelve el botón tocado.
fn dibujar_escena(
    ui: &mut Ui,
    sitio: Rect,
    escena: &Escena,
    t: &TextosActualizar,
    idioma: Idioma,
    ritmo: &Ritmo,
) -> Option<Pulsado> {
    let mut ui = ui.new_child(UiBuilder::new().max_rect(sitio));
    ui.multiply_opacity(aparece(&ui, &escena.titulo));
    let ui = &mut ui;
    let (izq, ancho) = (sitio.min.x + 16.0, sitio.width() - 32.0);
    let (que, color) = escena.sello;
    let filas = |que: &str, tam: f32, ancho: f32| {
        if que.is_empty() { 0.0 } else { piezas::galera_en(ui, que, letra(tam), TEXTO, ancho).rows.len() as f32 }
    };

    let mut y;
    if escena.centrada {
        let x = sitio.center().x;
        let de_la_nota = filas(&escena.explica, 12.0, ancho) * 17.0;
        let alto = 54.0 + 13.0 + 22.0 + de_la_nota + if escena.botones.is_empty() { 0.0 } else { 48.0 };
        y = (sitio.center().y + 3.0 - alto / 2.0).max(sitio.min.y + 12.0);
        let caja = Rect::from_min_size(pos2(x - 27.0, y), vec2(54.0, 54.0));
        ui.painter().rect_filled(caja, CornerRadius::same(16), Color32::from_rgb(0x0e, 0x0e, 0x0e));
        piezas::icono(ui, que, caja.center(), 24.0, color);
        y = caja.max.y + 13.0;
        texto(ui, pos2(x, y + 11.0), Align2::CENTER_CENTER, &escena.titulo, negrita(14.0), TEXTO);
        y += 22.0;
        piezas::lineas(ui, pos2(x, y), ancho, &escena.explica, (letra(12.0), 17.0), SUAVE, Align::Center);
        y += de_la_nota + 16.0;
    } else {
        y = sitio.min.y + 18.0;
        piezas::icono(ui, que, pos2(izq + 12.0, y + 12.0), 24.0, color);
        let (x, ancho) = (izq + 36.0, ancho - 36.0);
        y += piezas::lineas(ui, pos2(x, y), ancho, &escena.titulo, (negrita(14.0), 22.0), TEXTO, Align::Min) + 2.0;
        if !escena.explica.is_empty() {
            y += piezas::lineas(ui, pos2(x, y), ancho, &escena.explica, (letra(12.0), 17.0), SUAVE, Align::Min);
        }
        y += 12.0;
    }

    if let Some(va) = escena.barra {
        bajada::barra(ui, Rect::from_min_size(pos2(izq, y), vec2(ancho, 40.0)), va, ritmo);
        y += 52.0;
    }
    let anchos: Vec<f32> = escena
        .botones
        .iter()
        .map(|(que, claro, _)| piezas::ancho_de(ui, que, if *claro { fuerte(13.0) } else { letra(13.0) }) + 26.0)
        .collect();
    let todo = anchos.iter().sum::<f32>() + 8.0 * anchos.len().saturating_sub(1) as f32;
    // Si no caben juntos, uno bajo otro.
    let juntos = todo <= ancho;
    if let Some(novedad) = escena.novedad {
        // Solo las que caben enteras; el resto está en la página.
        let de_los_botones = if juntos { 32.0 } else { 40.0 * anchos.len() as f32 - 8.0 };
        let tope = sitio.max.y - 16.0 - de_los_botones - if escena.con_pagina { 28.0 } else { 0.0 };
        let mut hasta = y;
        for nota in notas(novedad, idioma) {
            if hasta + 17.0 * filas(nota, 12.0, ancho - 48.0) > tope {
                break;
            }
            let color = Color32::from_rgb(0xd0, 0xd0, 0xd0);
            ui.painter().circle_filled(pos2(izq + 35.0, hasta + 8.5), 2.0, color);
            let en = pos2(izq + 48.0, hasta);
            hasta += piezas::lineas(ui, en, ancho - 48.0, nota, (letra(12.0), 17.0), color, Align::Min);
        }
        if hasta > y {
            y = hasta + 12.0;
        }
    }

    let mut pulsado = None;
    let mut x = if escena.centrada { sitio.center().x - todo / 2.0 } else { izq };
    for (&(que, claro, hace), mide) in escena.botones.iter().zip(&anchos) {
        let zona = Rect::from_min_size(pos2(x, y), vec2(*mide, 32.0));
        if piezas::boton_chico(ui, que, zona, que, claro, None, 6) {
            pulsado = Some(hace);
        }
        if juntos {
            x += mide + 8.0;
        } else {
            y += 40.0;
        }
    }
    if escena.con_pagina {
        let en = pos2(izq, y + if juntos { 54.0 } else { 14.0 });
        if piezas::enlace(ui, "ver-pagina", en, Align2::LEFT_CENTER, t.ver) {
            pulsado = Some(Pulsado::Abrir);
        }
    }
    pulsado
}
