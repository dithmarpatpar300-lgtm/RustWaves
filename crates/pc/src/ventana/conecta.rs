//! «¿Por qué no conecta?»: a la izquierda, lo que esta PC puede comprobar sola; a
//! la derecha, si el celular ya llegó o qué falta mirar.

use std::time::{Duration, Instant};

use eframe::egui::{Align, Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Ventana;
use super::configurar::derecha;
use super::informe::Informe;
use super::guia::{RECORRIDO, abrir_web};
use super::pasos::{Cual, Tema};
use super::sitios::Pagina;
use super::piezas::{self, BUENA, Icono, MEDIA, SUAVE, TEXTO, ancho_de, boton_chico, letra, negrita, texto, velo};
use super::textos::Textos;
use crate::conecta::{self, Boton, Datos, Dice, Fila, Punto, Sello};
use crate::fichas::Fecha;
use crate::motor::{Conexion, Vista};
use crate::plataforma;

/// Con todo bien en la PC y sin celular, lo que se espera antes de decir qué
/// más mirar.
const ESPERA: Duration = Duration::from_secs(10);
/// El ajuste de Windows donde la red se pone privada.
pub(super) const AJUSTE_RED: &str = "ms-settings:network-status";
/// Lo que «Copiar informe» se queda diciendo «Copiado».
const COPIADO: Duration = Duration::from_millis(1500);
const MAL: Color32 = Color32::from_rgb(0xff, 0x6b, 0x5e);
/// Lo que mide cada punto de la lista.
const FILA: f32 = 80.0;

impl Ventana {
    pub(super) fn si_no_conecta(&mut self, ui: &Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let c = t.conecta;
        // Minimizada no se le pregunta nada a Windows.
        if ui.input(|i| i.viewport().minimized) != Some(true) {
            let ctx = ui.ctx().clone();
            self.revision.mirar(v.direccion.map(|d| d.ip()), move || ctx.request_repaint());
            ui.ctx().request_repaint_after(conecta::CADA);
        }
        let visto = self.revision.visto();
        let filas = conecta::filas(&Datos {
            windows: cfg!(windows),
            sin_red: v.sin_red,
            sin_escucha: v.sin_escucha,
            ocupado: v.ocupado,
            cable: v.cable,
            red: &visto.red,
            cortafuegos: &visto.cortafuegos,
            arreglando: visto.arreglando,
            programa: &self.revision.programa,
        });

        let izq = Rect::from_min_size(cuerpo.min, vec2(464.0, cuerpo.height()));
        piezas::tarjeta(ui, izq);
        let x = izq.min.x + 16.0;
        texto(ui, pos2(x, izq.min.y + 30.0), Align2::LEFT_CENTER, c.revisando, negrita(20.0), TEXTO);
        texto(ui, pos2(x, izq.min.y + 53.0), Align2::LEFT_CENTER, c.sola, letra(12.5), SUAVE);
        if plataforma::COPIA {
            self.copiar_informe(ui, izq, t, v, &filas);
        }
        let mut tocado = None;
        for (i, fila) in filas.iter().enumerate() {
            let arriba = izq.min.y + 74.0 + FILA * i as f32;
            piezas::raya(ui, izq.min.x..=izq.max.x, arriba);
            let medio = arriba + FILA / 2.0;
            sello(ui, pos2(x + 12.0, medio), fila.sello);
            let mut hasta = izq.max.x - 16.0;
            if let Some(boton) = fila.boton {
                let (que, claro) = match boton {
                    Boton::Arreglar => (c.arreglar, true),
                    Boton::Cambiar => (c.cambiar, true),
                    Boton::Cerrar(_) => (c.cerrar, true),
                    Boton::Instalar => (c.instalar, false),
                };
                let ancho = ancho_de(ui, que, negrita(13.0)) + 32.0;
                let zona = Rect::from_min_size(pos2(hasta - ancho, medio - 16.0), vec2(ancho, 32.0));
                if boton_chico(ui, &format!("arreglo-{:?}", fila.punto), zona, que, claro, None, 8) {
                    tocado = Some(boton);
                }
                hasta = zona.min.x - 12.0;
            }
            let nombre = match fila.punto {
                Punto::Red => c.la_red,
                Punto::Cortafuegos => c.el_cortafuegos,
                Punto::RustWaves => "RustWaves",
                Punto::Cable => c.el_cable,
            };
            dos_lineas(ui, pos2(x + 36.0, medio), hasta - x - 36.0, nombre, &dice(fila, t));
        }

        let conectado = v.conexion == Conexion::Conectado;
        // El cable no cuenta: sin él también conecta.
        let todo_bien = filas.iter().filter(|f| f.punto != Punto::Cable).all(|f| f.sello == Sello::Bien);
        let desde = (todo_bien && !conectado).then(|| *self.revision.bien_desde.get_or_insert_with(Instant::now));
        self.revision.bien_desde = desde;

        let der = derecha(cuerpo);
        piezas::tarjeta(ui, der);
        if desde.is_some_and(|d| d.elapsed() >= ESPERA) {
            falta_mirar(ui, der, t, visto.red.flatten().map(|r| r.nombre));
        } else {
            self.lado_del_celular(ui, der, t, v, conectado);
        }
        let pie = pos2(der.center().x, der.max.y - 28.0);
        if piezas::enlace(ui, "por-cable", pie - vec2(0.0, 40.0), Align2::CENTER_CENTER, t.cable.titulo) {
            self.abrir_pagina(Pagina::Cable);
        }
        if piezas::enlace(ui, "recorrido-guia", pie, Align2::CENTER_CENTER, t.guia.recorrido) {
            abrir_web(RECORRIDO);
        }

        match tocado {
            Some(Boton::Arreglar) => {
                let ctx = ui.ctx().clone();
                self.revision.arreglar(move || ctx.request_repaint());
            }
            Some(Boton::Cambiar) => abrir_web(AJUSTE_RED),
            Some(Boton::Cerrar(proceso)) => self.revision.cerrar(proceso),
            // El paso del cable de la guía, que es desde donde se llega aquí.
            Some(Boton::Instalar) => {
                self.subir();
                self.guia.elegir_tema(Tema::Microfono);
                self.guia.elegir_paso(Cual::Cable);
            }
            None => {}
        }
    }

    /// El botón de arriba: deja el informe en el portapapeles y no lo manda a
    /// ningún sitio.
    fn copiar_informe(&mut self, ui: &Ui, izq: Rect, t: &Textos, v: &Vista, filas: &[Fila]) {
        let ya = self.revision.copiado.is_some_and(|c| c.elapsed() < COPIADO);
        let (que, dibujo) = (t.conecta.informe[usize::from(ya)], if ya { Icono::Bien } else { Icono::Copiar });
        let ancho = ancho_de(ui, que, letra(13.0)) + 24.0 + 32.0;
        let zona = Rect::from_min_size(pos2(izq.max.x - 16.0 - ancho, izq.min.y + 20.0), vec2(ancho, 32.0));
        if boton_chico(ui, "informe", zona, que, false, Some(dibujo), 8) {
            let informe = Informe {
                idioma: self.ajustes.idioma,
                sistema: &plataforma::sistema(),
                copia: plataforma::copia(),
                filas,
                vista: v,
                ahora: Fecha::ahora(),
            };
            if plataforma::copiar(&informe.texto()) {
                self.revision.copiado = Some(Instant::now());
            }
        }
        if ya || self.revision.copiado.is_some_and(|c| c.elapsed() < COPIADO) {
            ui.ctx().request_repaint_after(COPIADO);
        }
    }

    /// Buscando el celular, o ya conectado.
    fn lado_del_celular(&mut self, ui: &Ui, der: Rect, t: &Textos, v: &Vista, conectado: bool) {
        let p = t.guia.pasos;
        let centro = der.center().x;
        let color = if conectado { BUENA } else { Color32::from_rgb(0x8a, 0x8a, 0x8a) };
        let arriba = der.min.y + if conectado { 123.0 } else { 149.0 };
        let marco = Rect::from_min_size(pos2(centro - 36.0, arriba), vec2(72.0, 72.0));
        let fondo = Color32::from_rgb(0x0e, 0x0e, 0x0e);
        ui.painter().rect(marco, CornerRadius::same(20), fondo, Stroke::new(1.0, color), StrokeKind::Inside);
        piezas::icono(ui, Icono::Celular, marco.center(), 34.0, color);
        let (titulo, dice) =
            if conectado { (p.esta_conectado, super::lado::nombre(v, t)) } else { (p.buscando.0, p.buscando.1) };
        texto(ui, pos2(centro, marco.max.y + 26.0), Align2::CENTER_CENTER, titulo, negrita(16.0), TEXTO);
        let galera = piezas::recortado(ui, dice, letra(12.5), SUAVE, der.width() - 24.0);
        ui.painter().galley(pos2(centro, marco.max.y + 53.0) - galera.size() / 2.0, galera, SUAVE);
        if conectado {
            let ancho = ancho_de(ui, p.seguir, negrita(13.0)) + 32.0;
            let zona = Rect::from_center_size(pos2(centro, marco.max.y + 98.0), vec2(ancho, 32.0));
            if boton_chico(ui, "seguir-guia", zona, p.seguir, false, None, 8) {
                self.subir();
            }
        }
    }
}

/// Lo que dice cada fila, con el nombre de la red donde va.
fn dice(fila: &Fila, t: &Textos) -> String {
    let c = t.conecta;
    let con = |(antes, despues): (&str, &str), nombre: &str| format!("{antes}{nombre}{despues}");
    match &fila.dice {
        Dice::RedPublica(nombre) => con(c.red_publica, nombre),
        Dice::RedPrivada(nombre) => con(c.red_privada, nombre),
        Dice::RedDominio(nombre) => con(c.red_dominio, nombre),
        Dice::Nada => c.mirando.into(),
        Dice::NoSePudo => c.no_se_pudo.into(),
        Dice::SinRed => c.sin_red.into(),
        Dice::RedLista => c.red_lista.into(),
        Dice::Bloquea => c.bloquea.into(),
        Dice::Deja => c.deja.into(),
        Dice::Permiso => c.permiso.into(),
        Dice::Listo => c.listo.into(),
        Dice::ListoPuerto => c.listo_puerto.into(),
        Dice::OtraCopia => c.otra_copia.into(),
        Dice::OtroPrograma => c.otro_programa.into(),
        Dice::SinEscucha => c.sin_escucha.into(),
        Dice::CableInstalado => c.cable_instalado.into(),
        Dice::CableFalta => c.cable_falta.into(),
    }
}

/// El círculo de color con su dibujo.
pub(super) fn sello(ui: &Ui, en: eframe::egui::Pos2, que: Sello) {
    let (color, fondo) = match que {
        Sello::Bien => (BUENA, piezas::con_alfa(BUENA, 0.15)),
        Sello::Mal => (MAL, piezas::con_alfa(MAL, 0.17)),
        Sello::Ojo => (MEDIA, piezas::con_alfa(MEDIA, 0.15)),
        Sello::Nada => (SUAVE, velo(0.07)),
    };
    ui.painter().circle_filled(en, 12.0, fondo);
    let trazo = Stroke::new(1.5, color);
    let raya = |de: (f32, f32), a: (f32, f32)| {
        ui.painter().line_segment([en + vec2(de.0, de.1), en + vec2(a.0, a.1)], trazo);
    };
    match que {
        Sello::Bien => piezas::icono(ui, Icono::Bien, en, 14.0, color),
        Sello::Ojo => piezas::icono(ui, Icono::Alerta, en, 14.0, color),
        Sello::Mal => {
            raya((-3.5, -3.5), (3.5, 3.5));
            raya((-3.5, 3.5), (3.5, -3.5));
        }
        Sello::Nada => raya((-4.0, 0.0), (4.0, 0.0)),
    }
}

/// Un nombre en negrita y debajo lo que se dice de él, centrados en `medio`.
/// Devuelve su alto.
pub(super) fn dos_lineas(ui: &Ui, medio: eframe::egui::Pos2, ancho: f32, nombre: &str, dice: &str) -> f32 {
    let alto = 20.0 + alto_de(ui, dice, ancho);
    let arriba = medio.y - alto / 2.0;
    texto(ui, pos2(medio.x, arriba + 10.0), Align2::LEFT_CENTER, nombre, negrita(13.5), TEXTO);
    piezas::lineas(ui, pos2(medio.x, arriba + 20.0), ancho, dice, (letra(12.5), 18.0), SUAVE, Align::Min);
    alto
}

fn alto_de(ui: &Ui, que: &str, ancho: f32) -> f32 {
    18.0 * ui.painter().layout(que.to_string(), letra(12.5), SUAVE, ancho).rows.len() as f32
}

/// «Falta mirar esto»: lo que la PC no puede comprobar.
fn falta_mirar(ui: &Ui, der: Rect, t: &Textos, red: Option<String>) {
    let c = t.conecta;
    let x = der.min.x + 16.0;
    texto(ui, pos2(x, der.min.y + 34.0), Align2::LEFT_CENTER, c.falta, negrita(16.0), TEXTO);
    piezas::lineas(ui, pos2(x, der.min.y + 44.0), der.width() - 32.0, c.falta_dice, (letra(12.5), 18.0), SUAVE, Align::Min);
    let wifi = match red {
        Some(nombre) => format!("{}{nombre}{}", c.wifi_dice.0, c.wifi_dice.1),
        None => c.wifi_sin_nombre.into(),
    };
    let ancho = der.width() - 68.0;
    let mut y = der.min.y + 78.0;
    let puntos = std::iter::once((c.wifi, wifi.as_str())).chain(c.demas);
    for (i, (nombre, dice)) in puntos.enumerate() {
        let alto = 20.0 + alto_de(ui, dice, ancho);
        let en = pos2(x + 12.0, y + alto / 2.0);
        ui.painter().circle_filled(en, 12.0, velo(0.07));
        texto(ui, en, Align2::CENTER_CENTER, &(i + 1).to_string(), negrita(13.0), SUAVE);
        dos_lineas(ui, pos2(x + 36.0, en.y), ancho, nombre, dice);
        y += alto + 12.0;
    }
}
