//! «Conectar por cable»: a la izquierda, los tres pasos y el aviso de los datos
//! móviles; a la derecha, qué falta, el código o que ya va por el cable.
//!
//! Lo único que se le pregunta al sistema es si la dirección por la que escucha
//! RustWaves es la del internet que comparte un celular por USB, y la red que
//! es. Solo con la página a la vista, y sin cambiar nada.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use eframe::egui::{Align, Align2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::conecta::{AJUSTE_RED, dos_lineas, sello};
use super::configurar::derecha;
use super::guia::{abrir_web, codigo, sin_codigo};
use super::piezas::{self, BUENA, Icono, SUAVE, TEXTO, VOZ, ancho_de, boton_chico, letra, negrita, texto, velo};
use super::textos::Textos;
use super::Ventana;
use crate::conecta::{self, Categoria, Sello};
use crate::motor::{Conexion, FalloCodigo, Orden, Vista};

/// Sin que aparezca el cable, lo que se espera antes de decir qué más mirar.
const ESPERA: Duration = Duration::from_secs(10);
/// Lo que se le da al celular para conectar solo antes de sacar el código.
const SOLO: Duration = Duration::from_secs(5);
/// Lo que mide cada paso.
const FILA: f32 = 80.0;

/// Lo que la página recuerda mientras está abierta.
#[derive(Debug, Default)]
pub(super) struct Cable {
    /// Lo último que contestó el sistema, de qué dirección y cuándo.
    visto: Option<(Instant, IpAddr, bool)>,
    /// Desde cuándo no se ve el cable.
    pub(super) sin_cable: Option<Instant>,
    /// Desde cuándo está el cable y falta el celular.
    pub(super) sin_celular: Option<Instant>,
    /// El código en pantalla lo pidió esta página, y al salir se anula.
    pub(super) invito: bool,
}

impl Ventana {
    pub(super) fn por_cable_usb(&mut self, ui: &Ui, cuerpo: Rect, t: &Textos, v: &Vista) {
        let c = t.cable;
        let ip = v.direccion.map(|d| d.ip()).filter(|_| !v.sin_red);
        let en_cable = ip.is_some_and(|ip| self.mirar_cable(ui, ip));
        let red = self.revision.visto().red.flatten();
        let publica = en_cable && red.is_some_and(|r| r.categoria == Categoria::Publica);
        let conectado = en_cable && v.conexion == Conexion::Conectado;

        let izq = Rect::from_min_size(cuerpo.min, vec2(464.0, cuerpo.height()));
        piezas::tarjeta(ui, izq);
        let x = izq.min.x + 16.0;
        texto(ui, pos2(x, izq.min.y + 30.0), Align2::LEFT_CENTER, c.titulo, negrita(20.0), TEXTO);
        texto(ui, pos2(x, izq.min.y + 53.0), Align2::LEFT_CENTER, c.para, letra(12.5), SUAVE);
        for n in 0..3 {
            let arriba = izq.min.y + 80.0 + FILA * n as f32;
            piezas::raya(ui, izq.min.x..=izq.max.x, arriba);
            let medio = arriba + FILA / 2.0;
            let en = pos2(x + 12.0, medio);
            let mut ancho = izq.max.x - 16.0 - x - 36.0;
            let (hecho, nombre, dice) = if conectado {
                let (nombre, dice) = c.hecho[n];
                let quien = if n == 2 { format!("{}.", super::lado::nombre(v, t)) } else { String::new() };
                (true, nombre, format!("{dice}{quien}"))
            } else {
                let (nombre, dice) = c.pasos[n];
                let dice = if n == 2 && !cfg!(windows) { c.tercero_linux } else { dice };
                (en_cable && n < 2, nombre, dice.to_string())
            };
            if publica && n == 2 {
                sello(ui, en, Sello::Mal);
                let que = t.conecta.cambiar;
                let largo = ancho_de(ui, que, negrita(13.0)) + 32.0;
                let zona = Rect::from_min_size(pos2(izq.max.x - 16.0 - largo, medio - 16.0), vec2(largo, 32.0));
                if boton_chico(ui, "cable-red", zona, que, true, None, 8) {
                    abrir_web(AJUSTE_RED);
                }
                ancho -= largo + 12.0;
                dos_lineas(ui, pos2(x + 36.0, medio), ancho, c.publica.0, c.publica.1);
                continue;
            }
            if hecho {
                sello(ui, en, Sello::Bien);
            } else {
                ui.painter().circle_filled(en, 12.0, velo(0.07));
                texto(ui, en, Align2::CENTER_CENTER, &(n + 1).to_string(), negrita(13.0), SUAVE);
            }
            dos_lineas(ui, pos2(x + 36.0, medio), ancho, nombre, &dice);
        }
        let aviso = Rect::from_min_size(pos2(x, izq.min.y + 352.0), vec2(432.0, 64.0));
        ui.painter().rect_filled(aviso, CornerRadius::same(8), piezas::con_alfa(piezas::MEDIA, 0.08));
        sello(ui, pos2(aviso.min.x + 24.0, aviso.center().y), Sello::Ojo);
        dos_lineas(ui, pos2(aviso.min.x + 48.0, aviso.center().y), aviso.width() - 60.0, c.datos.0, c.datos.1);

        let der = derecha(cuerpo);
        piezas::tarjeta(ui, der);
        self.sacar_codigo(ui, v, en_cable && !publica && !conectado);
        let perdido = (!en_cable && cfg!(windows)).then(|| *self.cable.sin_cable.get_or_insert_with(Instant::now));
        self.cable.sin_cable = perdido;
        if conectado {
            ya_por_cable(ui, der, t, super::lado::nombre(v, t));
        } else if en_cable && !publica && (v.invitacion.is_some() || v.codigo_fallido.is_some()) {
            self.ultimo_paso(ui, der, t, v);
        } else if perdido.is_some_and(|d| d.elapsed() >= ESPERA) {
            si_no_aparece(ui, der, t);
        } else {
            // En Linux no se sabe si hay cable: se dice lo de siempre.
            let (titulo, dice) = if cfg!(windows) { c.esperando } else { t.guia.pasos.buscando };
            esperando(ui, der, titulo, dice);
        }
    }

    /// Si `ip` es la del internet compartido por USB. Se pregunta cada tanto.
    fn mirar_cable(&mut self, ui: &Ui, ip: IpAddr) -> bool {
        // Minimizada no se le pregunta nada a Windows.
        if ui.input(|i| i.viewport().minimized) == Some(true) {
            return self.cable.visto.is_some_and(|(_, de, si)| de == ip && si);
        }
        let ctx = ui.ctx().clone();
        self.revision.mirar(Some(ip), move || ctx.request_repaint());
        ui.ctx().request_repaint_after(conecta::CADA);
        match self.cable.visto {
            Some((cuando, de, si)) if de == ip && cuando.elapsed() < conecta::CADA => si,
            _ => {
                let si = (self.es_usb)(ip);
                self.cable.visto = Some((Instant::now(), ip, si));
                si
            }
        }
    }

    /// Con el cable puesto y sin celular, se pide el código si no llega solo.
    fn sacar_codigo(&mut self, ui: &Ui, v: &Vista, falta: bool) {
        // Con el celular ya dentro, sin cable o en una red pública, el que se pidió sobra.
        if self.cable.invito && !falta {
            self.anular_codigo_del_cable(v);
        }
        self.cable.sin_celular = falta.then(|| *self.cable.sin_celular.get_or_insert_with(Instant::now));
        let Some(desde) = self.cable.sin_celular else { return };
        if self.cable.invito || v.invitacion.is_some() || v.codigo_fallido.is_some() || v.recien {
            return;
        }
        if desde.elapsed() >= SOLO {
            self.cable.invito = true;
            self.fuente.ordenar(Orden::Invitar);
        } else {
            ui.ctx().request_repaint_after(SOLO.saturating_sub(desde.elapsed()));
        }
    }

    /// El código que pidió la página no se queda abierto fuera de ella.
    pub(super) fn anular_codigo_del_cable(&mut self, v: &Vista) {
        if std::mem::take(&mut self.cable.invito) && !v.recien {
            self.fuente.ordenar(Orden::Entendido);
        }
    }

    /// El código, con lo que le queda; o por qué no hay.
    fn ultimo_paso(&mut self, ui: &Ui, der: Rect, t: &Textos, v: &Vista) {
        let c = t.cable;
        let centro = der.center().x;
        let caja = Rect::from_min_size(pos2(centro - 100.0, der.min.y + 40.0), vec2(200.0, 200.0));
        let queda = v.invitacion.as_ref().map(|(_, vence)| vence.saturating_duration_since(Instant::now()));
        match (&v.invitacion, queda) {
            (Some((contenido, _)), Some(queda)) if !queda.is_zero() => {
                codigo(ui, caja, contenido);
                // El reloj avanza de segundo en segundo.
                ui.ctx().request_repaint_after(Duration::from_secs(1));
                let s = queda.as_secs();
                linea(ui, pos2(centro, der.min.y + 276.0), c.ultimo, negrita(16.0), TEXTO);
                linea(ui, pos2(centro, der.min.y + 301.0), c.lee, letra(12.5), SUAVE);
                let vence = format!("{} {}:{:02}.", c.vence, s / 60, s % 60);
                linea(ui, pos2(centro, der.min.y + 319.0), &vence, letra(12.5), SUAVE);
            }
            _ => {
                let que = match v.codigo_fallido {
                    Some(FalloCodigo::Guardar) => t.fallo_guardar,
                    Some(FalloCodigo::Crear) => t.fallo_crear,
                    None => t.vencido,
                };
                sin_codigo(ui, caja, que);
                if piezas::enlace(ui, "cable-otro", pos2(centro, der.min.y + 276.0), Align2::CENTER_CENTER, t.crear) {
                    self.cable.invito = true;
                    self.fuente.ordenar(Orden::Invitar);
                }
            }
        }
    }
}

fn linea(ui: &Ui, en: Pos2, que: &str, fuente: eframe::egui::FontId, color: Color32) {
    texto(ui, en, Align2::CENTER_CENTER, que, fuente, color);
}

/// Un icono en su recuadro de 64.
fn recuadro(ui: &Ui, centro: Pos2, que: Icono, color: Color32) {
    let marco = Rect::from_center_size(centro, vec2(64.0, 64.0));
    ui.painter().rect(marco, CornerRadius::same(16), velo(0.05), Stroke::new(1.0, velo(0.14)), StrokeKind::Inside);
    piezas::icono(ui, que, centro, 28.0, color);
}

fn esperando(ui: &Ui, der: Rect, titulo: &str, dice: &str) {
    let centro = der.center().x;
    recuadro(ui, pos2(centro, der.min.y + 168.0), Icono::Celular, Color32::from_rgb(0x8a, 0x8a, 0x8a));
    linea(ui, pos2(centro, der.min.y + 236.0), titulo, negrita(16.0), TEXTO);
    piezas::equilibrado(ui, pos2(centro, der.min.y + 252.0), 248.0, dice, (letra(12.5), 18.0), SUAVE);
}

/// Lo que desde aquí no se puede saber: ayuda fija.
fn si_no_aparece(ui: &Ui, der: Rect, t: &Textos) {
    let c = t.cable;
    let x = der.min.x + 16.0;
    texto(ui, pos2(x, der.min.y + 34.0), Align2::LEFT_CENTER, c.ayuda, negrita(16.0), TEXTO);
    let ancho = der.width() - 68.0;
    let mut y = der.min.y + 64.0;
    for (i, (nombre, dice)) in c.ayudas.into_iter().enumerate() {
        let filas = ui.painter().layout(dice.to_string(), letra(12.5), SUAVE, ancho).rows.len();
        let nombres = ui.painter().layout(nombre.to_string(), negrita(13.5), TEXTO, ancho).rows.len();
        let alto = 20.0 * nombres as f32 + 18.0 * filas as f32;
        let en = pos2(x + 12.0, y + alto / 2.0);
        ui.painter().circle_filled(en, 12.0, velo(0.07));
        texto(ui, en, Align2::CENTER_CENTER, &(i + 1).to_string(), negrita(13.0), SUAVE);
        // El nombre puede pedir dos renglones en una columna tan angosta.
        let medida = (negrita(13.5), 20.0);
        let bajo = y + piezas::lineas(ui, pos2(x + 36.0, y), ancho, nombre, medida, TEXTO, Align::Min);
        piezas::lineas(ui, pos2(x + 36.0, bajo), ancho, dice, (letra(12.5), 18.0), SUAVE, Align::Min);
        y += alto + 20.0;
    }
}

/// Conectado, y por dónde va.
fn ya_por_cable(ui: &Ui, der: Rect, t: &Textos, quien: &str) {
    let c = t.cable;
    let (centro, arriba) = (der.center().x, der.min.y);
    linea(ui, pos2(centro, arriba + 102.0), c.conectado, negrita(20.0), TEXTO);
    linea(ui, pos2(centro, arriba + 134.0), c.por_cable, letra(12.5), SUAVE);
    let medio = arriba + 216.0;
    ui.painter().hline(centro - 56.0..=centro + 56.0, medio, Stroke::new(2.0, VOZ));
    for (lado, que) in [(-88.0, Icono::Celular), (88.0, Icono::Pantalla)] {
        recuadro(ui, pos2(centro + lado, medio), que, VOZ);
    }
    ui.painter().circle(pos2(centro, medio), 20.0, Color32::from_rgb(0x1c, 0x1c, 0x1c), Stroke::new(1.0, BUENA));
    piezas::icono(ui, Icono::Usb, pos2(centro, medio), 24.0, TEXTO);
    let galera = piezas::recortado(ui, quien, letra(12.5), SUAVE, 100.0);
    ui.painter().galley(pos2(centro - 88.0, arriba + 266.0) - galera.size() / 2.0, galera, SUAVE);
    linea(ui, pos2(centro + 88.0, arriba + 266.0), c.tu_pc, letra(12.5), SUAVE);
    piezas::equilibrado(ui, pos2(centro, arriba + 320.0), 232.0, c.si_sacas, (letra(12.5), 18.0), SUAVE);
}

/// Los controladores con los que Windows ve el internet que comparte un celular.
#[cfg(windows)]
const DE_CELULAR: [&str; 4] = ["usbrndis6", "usbrndis", "usb_rndisx", "UsbNcm"];

/// Si el adaptador que tiene esa dirección es el de un celular por USB. Solo lee
/// el registro.
#[cfg(windows)]
pub(super) fn es_usb(ip: IpAddr) -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR, w};

    const TCPIP: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces");
    const RED: &str = r"SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}";

    let leer = |clave: &str, nombre: PCWSTR| {
        let clave = HSTRING::from(clave);
        let mut valor = [0u16; 512];
        let mut bytes = size_of_val(&valor) as u32;
        let destino = Some(valor.as_mut_ptr().cast());
        // SAFETY: `valor` tiene los `bytes` que se declaran.
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &clave, nombre, RRF_RT_REG_SZ, None, destino, Some(&mut bytes)) }
            .ok()
            .ok()?;
        let largo = valor.iter().position(|&c| c == 0).unwrap_or(valor.len());
        Some(String::from_utf16_lossy(&valor[..largo]))
    };
    let de_celular = |id: &str| {
        let conexion = format!(r"{RED}\{id}\Connection");
        leer(&conexion, w!("PnPInstanceId"))
            .and_then(|equipo| leer(&format!(r"SYSTEM\CurrentControlSet\Enum\{equipo}"), w!("Service")))
            .is_some_and(|s| DE_CELULAR.iter().any(|d| d.eq_ignore_ascii_case(&s)))
    };

    let mut clave = HKEY::default();
    // SAFETY: la clave que se abre se cierra abajo.
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, TCPIP, None, KEY_READ, &mut clave) }.is_err() {
        return false;
    }
    let buscada = ip.to_string();
    let mut suya = false;
    for n in 0.. {
        let mut nombre = [0u16; 256];
        let mut largo = nombre.len() as u32;
        let destino = Some(PWSTR(nombre.as_mut_ptr()));
        // SAFETY: `nombre` tiene los `largo` que se declaran.
        if unsafe { RegEnumKeyExW(clave, n, destino, &mut largo, None, None, None, None) }.is_err() {
            break;
        }
        let id = String::from_utf16_lossy(&nombre[..largo as usize]);
        let tcpip = format!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{id}");
        // La dirección guardada puede ser vieja: cuenta que sea la de ahora.
        if leer(&tcpip, w!("DhcpIPAddress")).is_some_and(|d| d == buscada) && de_celular(&id) {
            suya = true;
            break;
        }
    }
    // SAFETY: abierta arriba.
    let _ = unsafe { RegCloseKey(clave) };
    suya
}

/// En Linux no se averigua.
#[cfg(not(windows))]
pub(super) fn es_usb(_: IpAddr) -> bool {
    false
}
