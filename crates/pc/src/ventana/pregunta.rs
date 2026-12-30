//! Lo que llega del celular: la pregunta antes de guardar, un enlace, un texto, y
//! «Hay un envío a medias». Nada se acepta sin querer y nada se abre solo.
//!
//! Los nombres y los textos son de la persona: aquí se pintan y a ningún otro
//! sitio van.

use std::time::Duration;

use eframe::egui::{Key, Modifiers, Rect, Ui};
use enlace::archivos::{Archivo, Oferta};
use enlace::direccion::{Dicho, Direccion, leer_texto};
use enlace::envios::Fase;
use enlace::nombre::final_de;
use enlace::tipo::{Tipo, tipo};

use super::caja::{APARTE, AQUI, Caja, DENTRO, Fila, Parte, Toque, en_dos, peso, resumen};
use super::menu::Reloj;
use super::piezas::{Icono, ancho_de, fuerte, letra};
use super::pregunta_textos::{self, TextosPregunta};
use super::textos::Idioma;
use crate::envio::{Avisado, EnMarcha, Pide, Toca, cosas};
use crate::motor::{Orden, Vista};
use crate::plataforma;

/// Lo que se tarda en hacer caso a los toques: lo que acaba de salir pudo caer
/// justo bajo el dedo.
pub(super) const ESPERA: f64 = 0.5;
/// Con algo que puede dañar la PC. Los botones se ven apagados.
const ESPERA_FUERTE: f64 = 1.0;
/// Con más, se enseña cuántos hay de cada tipo.
const A_LA_VISTA: usize = 3;
pub(super) const TAPADA: &str = "••••••••••••";

/// La caja de lo que llega, y sus avisos.
pub(super) struct Pregunta {
    guarda: Guarda,
    /// «Ver la lista», abierta.
    lista: bool,
    /// Guardar también lo que puede dañar la PC.
    tambien: bool,
    /// Se pidió ver la clave.
    destapada: bool,
    sin_copiar: bool,
    /// Lo que falta pedir, detrás de lo que se acaba de devolver.
    luego: Option<Orden>,
    avisado: Avisado,
    /// Las pruebas ponen lo suyo: no tocan el portapapeles ni el navegador.
    copiar: fn(&str, bool) -> bool,
    abrir: fn(&str),
}

impl Default for Pregunta {
    fn default() -> Pregunta {
        Pregunta {
            guarda: Guarda::default(),
            lista: false,
            tambien: false,
            destapada: false,
            sin_copiar: false,
            luego: None,
            avisado: Avisado::default(),
            copiar: plataforma::portapapeles::copiar_con,
            abrir: plataforma::abrir_enlace,
        }
    }
}

/// Hasta cuándo no se hace caso a lo que se está viendo.
#[derive(Default)]
pub(super) struct Guarda {
    /// El número del envío; 0, «Hay un envío a medias» o lo que se confirma.
    que: u32,
    hasta: f64,
    visto: Option<u64>,
}

impl Guarda {
    /// `true` si es otra cosa que en el cuadro anterior, o si no se estaba viendo.
    pub(super) fn llega(&mut self, ui: &Ui, que: u32) -> bool {
        let pase = ui.ctx().cumulative_pass_nr();
        let sigue = self.que == que && self.visto.is_some_and(|v| v + 2 >= pase);
        (self.que, self.visto) = (que, Some(pase));
        !sigue
    }

    pub(super) fn esperar(&mut self, ui: &Ui, cuanto: f64) {
        self.hasta = ui.input(|i| i.time) + cuanto;
    }

    pub(super) fn quieta(&self, ui: &Ui) -> bool {
        let falta = self.hasta - ui.input(|i| i.time);
        if falta > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(falta));
        }
        falta > 0.0
    }
}

/// Lo que ofrece, por su lugar en la lista.
struct Reparto {
    /// Lo que se guarda con «Aceptar».
    normales: Vec<usize>,
    /// Programas y lo que no se sabe qué es.
    fuertes: Vec<usize>,
    /// Lo que las reglas de esta PC no dejan guardar.
    prohibidos: Vec<usize>,
}

fn bits(cuales: &[usize]) -> u128 {
    cuales.iter().fold(0, |b, i| b | 1 << i)
}

impl Reparto {
    fn nuevo(archivos: &[Archivo], prohibidos: u128) -> Reparto {
        let mut r = Reparto { normales: Vec::new(), fuertes: Vec::new(), prohibidos: Vec::new() };
        for (i, a) in archivos.iter().enumerate() {
            let suyo = tipo(&a.nombre, AQUI);
            let donde = if prohibidos & 1 << i != 0 || !suyo.pasa() {
                &mut r.prohibidos
            } else if suyo.fuerte() {
                &mut r.fuertes
            } else {
                &mut r.normales
            };
            donde.push(i);
        }
        r
    }

    /// Todo lo que se puede guardar puede dañar la PC: la pregunta entera es la
    /// fuerte.
    fn fuerte(&self) -> bool {
        self.normales.is_empty() && !self.fuertes.is_empty()
    }

    fn aceptados(&self, tambien: bool) -> u128 {
        let fuertes = if tambien || self.fuerte() { bits(&self.fuertes) } else { 0 };
        bits(&self.normales) | fuertes
    }
}

/// Un programa que se hace pasar por otra cosa, como «foto.jpg.exe», lleva su
/// final más claro.
fn fila_de(a: &Archivo, idioma: Idioma) -> Fila {
    let mut fila = Fila::de(a, idioma);
    if tipo(&a.nombre, AQUI) == Tipo::Programa
        && let Some(tras) = final_de(&a.nombre)
    {
        let (base, tras) = a.nombre.split_at(a.nombre.len() - tras.len() - 1);
        if !matches!(tipo(base, AQUI), Tipo::Programa | Tipo::Desconocido) {
            fila.trozos = vec![(base.into(), false), (tras.into(), true)];
        }
    }
    fila
}

/// El dominio, más claro que lo demás. Una dirección sin cifrar lo dice.
pub(super) fn fila_de_enlace(icono: Icono, d: &Direccion) -> Fila {
    let (esquema, resto) = d.entera().split_once("://").unwrap_or(("", d.entera()));
    let ruta = resto.strip_prefix(d.dominio()).filter(|r| *r != "/").unwrap_or_default();
    let mut fila = Fila::nueva(icono, if esquema == "http" { "http://" } else { "" }, "");
    fila.trozos.push((d.dominio().into(), true));
    fila.trozos.push((ruta.into(), false));
    fila.trozos.retain(|(que, _)| !que.is_empty());
    fila
}

/// Lo que dice la pregunta de unos archivos.
struct Dice {
    titulo: String,
    tipo: Option<&'static str>,
    aparte: Option<(String, String)>,
    /// La nota con la carpeta entera, y sin ella por si no cabe.
    nota: [String; 2],
    no_permite: Option<String>,
    hay_lista: bool,
}

fn dice(archivos: &[Archivo], oferta: &Oferta, r: &Reparto, (de, primera): (&str, bool), idioma: Idioma) -> Dice {
    let t = pregunta_textos::de(idioma);
    // De cada par: uno solo o varios.
    let cual = |cuantos: usize| usize::from(cuantos != 1);
    let raros = r.fuertes.iter().filter(|i| tipo(&archivos[**i].nombre, AQUI) == Tipo::Desconocido).count();
    let programas = r.fuertes.len() - raros;
    let varios = cual(r.fuertes.len());
    let que_hace = if programas == 0 { t.no_sabe } else { t.danar }[varios];

    let aparte = (!r.fuerte() && !r.fuertes.is_empty()).then(|| {
        let parte = |n: usize, como: [&str; 2]| (n > 0).then(|| format!("{n} {}", como[cual(n)]));
        let partes = [parte(programas, t.programas), parte(raros, t.poco_comunes)];
        let mut que = partes.into_iter().flatten().collect::<Vec<_>>().join(&format!(" {} ", t.y));
        if let [uno] = r.fuertes[..] {
            que = format!("{que}: {}", archivos[uno].nombre);
        }
        (que, format!("{que_hace} {}", t.tambien[varios]))
    });
    let total = peso(r.normales.iter().map(|i| archivos[*i].tamano).sum(), idioma);
    let nota = [0, 1].map(|corta| {
        let mut nota: Vec<String> = Vec::new();
        if primera {
            nota.push(format!("{} {de} {}", t.primera.0, t.primera.1));
        }
        match r.normales[..] {
            _ if r.fuerte() => nota.push(format!("{que_hace} {}", t.si_lo_enviaste[varios])),
            // Lo de la fila aparte ya lo dice ella.
            _ if aparte.is_some() => {}
            [] => {}
            [uno] => {
                match tipo(&archivos[uno].nombre, AQUI) {
                    Tipo::Comprimido => nota.push(t.comprimido.into()),
                    Tipo::Macros => nota.push(t.macros.into()),
                    _ => {}
                }
                nota.push(t.se_guarda[0][corta].into());
            }
            _ if primera => nota.push(format!("{total} {}", t.total_a[corta])),
            _ => nota.push(format!("{total} {} {}", t.en_total, t.se_guarda[1][corta])),
        }
        nota.join(" ")
    });
    let no_permite = match r.prohibidos[..] {
        [] => None,
        _ if r.prohibidos.len() == archivos.len() => Some(format!("{}.", t.no_permite)),
        [uno] => Some(format!("{}: {}", t.no_permite, archivos[uno].nombre)),
        _ => Some(format!("{}: {} {}", t.no_permite, r.prohibidos.len(), t.archivos)),
    };
    Dice {
        titulo: format!("{de} {} {}", t.quiere, cosas(oferta, AQUI, idioma)),
        tipo: r.fuerte().then(|| match (programas, raros) {
            (0, _) => t.desconocido[varios],
            (_, 0) => t.programa[varios],
            _ => t.de_todo,
        }),
        nota,
        no_permite,
        // De varios que van aparte no se dicen los nombres: hay que poder verlos.
        hay_lista: r.normales.len() > A_LA_VISTA || r.fuertes.len() > if aparte.is_some() { 1 } else { A_LA_VISTA },
        aparte,
    }
}

/// Lo que hay que saber de lo que llegó.
struct Llego<'a> {
    e: &'a EnMarcha,
    de: &'a str,
    /// Aún no se le recibió nada a ese celular.
    primera: bool,
    /// Acaba de salir en este cuadro.
    nueva: bool,
    sin_guardar: bool,
    idioma: Idioma,
    t: &'static TextosPregunta,
}

impl Pregunta {
    /// Si hay una pregunta, un enlace o un texto a la vista: lo de debajo no
    /// recibe toques ni teclas.
    pub(super) fn abierta(&self, v: &Vista) -> bool {
        a_la_vista(v).is_some()
    }

    /// Lo que toca con el aviso de Windows. `delante`: la persona ve la ventana.
    pub(super) fn avisar(&mut self, reloj: &dyn Reloj, v: &Vista, idioma: Idioma, delante: bool) {
        match self.avisado.toca(v, idioma, delante) {
            Toca::Nada => {}
            Toca::Avisar(titulo, que) => reloj.avisar(&titulo, que),
            Toca::AvisarYa(titulo, que) => reloj.avisar_ya(&titulo, que),
            Toca::Retirar => reloj.retirar_aviso(),
        }
    }

    /// La dibuja sobre `sitio`, todo lo que hay bajo la barra. Devuelve lo que la
    /// persona pidió.
    pub(super) fn dibujar(&mut self, ui: &mut Ui, sitio: Rect, v: &Vista, idioma: Idioma) -> Option<Orden> {
        if let Some(orden) = self.luego.take() {
            return Some(orden);
        }
        let e = a_la_vista(v)?;
        let nueva = self.guarda.llega(ui, e.envio.n);
        if nueva {
            (self.lista, self.tambien, self.destapada, self.sin_copiar) = (false, false, false, false);
        }
        let ll = Llego {
            e,
            de: v.nombre_de(&e.envio.par),
            primera: v.fichas.get(&e.envio.par).is_some_and(|f| !f.ya_recibio),
            nueva,
            sin_guardar: v.envio.texto_sin_guardar,
            idioma,
            t: pregunta_textos::de(idioma),
        };
        match &*e.envio.oferta {
            Oferta::Archivos(archivos) => self.archivos(ui, sitio, &ll, archivos),
            Oferta::Enlace(que) => self.escrito(ui, sitio, &ll, que, false),
            Oferta::Texto { texto, privado } => self.escrito(ui, sitio, &ll, texto, *privado),
        }
    }

    fn archivos(&mut self, ui: &mut Ui, sitio: Rect, ll: &Llego, archivos: &[Archivo]) -> Option<Orden> {
        let (t, e, idioma) = (ll.t, ll.e, ll.idioma);
        let n = e.envio.n;
        let r = Reparto::nuevo(archivos, e.envio.prohibidos);
        if ll.nueva {
            self.guarda.esperar(ui, if r.fuerte() { ESPERA_FUERTE } else { ESPERA });
        }
        let quieta = self.guarda.quieta(ui);
        let d = dice(archivos, &e.envio.oferta, &r, (ll.de, ll.primera), idioma);
        // Con algo que puede dañar la PC, el principal es «Rechazar».
        let cuidado = r.fuerte() || self.tambien;

        let cuales: Vec<&Archivo> = if self.lista {
            r.normales.iter().chain(&r.fuertes).map(|i| &archivos[*i]).collect()
        } else {
            let suyos = [&r.normales, &r.fuertes, &r.prohibidos].into_iter().find(|c| !c.is_empty());
            suyos.into_iter().flatten().map(|i| &archivos[*i]).collect()
        };
        let filas = if self.lista || cuales.len() <= A_LA_VISTA {
            cuales.iter().map(|a| fila_de(a, idioma)).collect()
        } else {
            resumen(cuales.iter().copied(), idioma)
        };
        let mut partes = vec![Parte::Lista(filas)];
        // Un nombre larguísimo se llevaría la caja: entero, en la lista.
        let aparte = d.aparte.as_ref().map(|(que, nota)| (en_dos(ui, que, &fuerte(13.0), APARTE), nota, que));
        if d.hay_lista || aparte.as_ref().is_some_and(|(corto, _, que)| corto != *que) {
            partes.push(Parte::Ver(if self.lista { t.ver_resumen } else { t.ver_lista }));
        }
        partes.extend(d.tipo.map(Parte::Tipo));
        if let Some((que, nota, _)) = &aparte {
            partes.push(Parte::Aparte { que, nota, puesto: self.tambien });
        }
        let cabe = ancho_de(ui, &d.nota[0], letra(13.0)) <= DENTRO;
        let nota = &d.nota[usize::from(!cabe)];
        // Con la lista abierta la caja es para ella, salvo lo que avisa de algo.
        if !nota.is_empty() && (!self.lista || r.fuerte()) {
            partes.push(Parte::Nota(nota));
        }
        let no_permite = d.no_permite.map(|que| en_dos(ui, &que, &letra(13.0), DENTRO));
        partes.extend(no_permite.as_deref().map(Parte::Nota));

        let aceptados = r.aceptados(self.tambien);
        let acepta = match (r.fuerte(), self.tambien) {
            // «Todo», solo si de verdad se guarda todo.
            (_, true) if r.prohibidos.is_empty() => t.todo_igual,
            (false, false) => t.aceptar,
            _ => t.igual,
        };
        let (gris, claro) = match aceptados {
            0 => (None, t.rechazar),
            _ if cuidado => (Some(acepta), t.rechazar),
            _ => (Some(t.rechazar), acepta),
        };
        let falta = e.para_contestar.unwrap_or_default();
        // El próximo cuadro, cuando cambie el segundo.
        ui.ctx().request_repaint_after(Duration::from_nanos(falta.subsec_nanos().into()) + Duration::from_millis(5));
        let id = format!("pregunta-{n}");
        let caja = Caja {
            id: &id,
            titulo: &d.titulo,
            fuerte: r.fuerte(),
            quedan: Some(falta.as_secs() + u64::from(falta.subsec_nanos() > 0)),
            partes,
            gris,
            claro: Some(claro),
            baja: ll.primera.then_some(t.no_recibir),
            quieta,
            apagada: quieta && cuidado,
            ..Caja::default()
        };
        let toque = caja.dibujar(ui, sitio);
        let no = Some(Orden::Envio(Pide::Contestar(n, None)));
        if !quieta && escape(ui) {
            return no;
        }
        match toque? {
            // Enter nunca acepta lo que puede dañar la PC.
            Toque::Gris if cuidado && ui.input(|i| i.key_pressed(Key::Enter)) => None,
            Toque::Gris if cuidado => Some(Orden::Envio(Pide::Contestar(n, Some(aceptados)))),
            Toque::Claro if !cuidado && aceptados != 0 => Some(Orden::Envio(Pide::Contestar(n, Some(aceptados)))),
            Toque::Gris | Toque::Claro => no,
            Toque::Baja => {
                // Cerrarle la puerta no contesta lo que ya preguntó.
                self.luego = no;
                ui.ctx().request_repaint();
                Some(Orden::Recibe(e.envio.par, false))
            }
            Toque::Ver => {
                self.lista = !self.lista;
                ui.ctx().request_repaint();
                None
            }
            Toque::Aparte => {
                self.tambien = !self.tambien;
                // Los botones cambian de sitio.
                self.guarda.esperar(ui, if self.tambien { ESPERA_FUERTE } else { ESPERA });
                ui.ctx().request_repaint();
                None
            }
            _ => None,
        }
    }

    fn escrito(&mut self, ui: &mut Ui, sitio: Rect, ll: &Llego, que: &str, privado: bool) -> Option<Orden> {
        let (t, n) = (ll.t, ll.e.envio.n);
        if ll.nueva {
            self.guarda.esperar(ui, ESPERA);
        }
        let quieta = self.guarda.quieta(ui);
        // Una clave se queda en texto aunque parezca un enlace: va tapada.
        let dicho = if privado { Dicho::Texto(que.into()) } else { leer_texto(que) };
        let copiar = cfg!(windows).then_some(t.copiar);
        let (titulo, fila, nota, gris, claro) = match &dicho {
            Dicho::Enlace(d) => (t.un_enlace, fila_de_enlace(Icono::Enlace, d), t.no_se_abre, copiar, Some(t.abrir)),
            Dicho::Raro(d) => (t.un_enlace, fila_de_enlace(Icono::Alerta, d), t.raro, None, copiar),
            Dicho::Texto(_) if privado => {
                let mut fila = Fila::nueva(Icono::Clave, if self.destapada { que } else { TAPADA }, "");
                fila.ver = (!self.destapada).then_some(t.ver);
                (t.un_texto, fila, t.clave, None, copiar)
            }
            Dicho::Texto(que) => {
                let guardar = copiar.is_none().then_some(t.guardar);
                (t.un_texto, Fila::nueva(Icono::Escrito, que, ""), t.no_se_guarda, None, copiar.or(guardar))
            }
        };
        let nota = match (self.sin_copiar, ll.sin_guardar) {
            (true, _) => t.sin_copiar,
            (_, true) => t.sin_guardar,
            _ => nota,
        };
        let id = format!("pregunta-{n}");
        let caja = Caja {
            id: &id,
            titulo: &format!("{} {titulo}", ll.de),
            cerrar: true,
            partes: vec![Parte::Lista(vec![fila]), Parte::Nota(nota)],
            gris,
            claro,
            quieta,
            ..Caja::default()
        };
        let toque = caja.dibujar(ui, sitio);
        let visto = Some(Orden::Envio(Pide::Visto(n)));
        if !quieta && escape(ui) {
            return visto;
        }
        match (toque?, &dicho) {
            (Toque::Cerrar, _) => visto,
            (Toque::Destapar, _) => {
                self.destapada = true;
                ui.ctx().request_repaint();
                None
            }
            (Toque::Claro, Dicho::Enlace(d)) => {
                (self.abrir)(d.entera());
                visto
            }
            (Toque::Claro, _) if copiar.is_none() => Some(Orden::Envio(Pide::GuardarTexto(n))),
            (Toque::Gris | Toque::Claro, _) => {
                let que = match &dicho {
                    Dicho::Enlace(d) | Dicho::Raro(d) => d.entera(),
                    Dicho::Texto(que) => que,
                };
                self.sin_copiar = !(self.copiar)(que, privado);
                ui.ctx().request_repaint();
                if self.sin_copiar { None } else { visto }
            }
            _ => None,
        }
    }

    /// «Hay un envío a medias», o con `espera`, esperando: `Some(true)`, cerrar igual;
    /// `Some(false)`, seguir.
    pub(super) fn cerrando(&mut self, ui: &mut Ui, sitio: Rect, espera: bool, idioma: Idioma) -> Option<bool> {
        let t = pregunta_textos::de(idioma);
        let (titulo, nota) = if espera { (t.espera, t.se_olvida) } else { (t.a_medias, t.se_corta) };
        if self.guarda.llega(ui, 0) {
            self.guarda.esperar(ui, ESPERA);
        }
        let quieta = self.guarda.quieta(ui);
        let caja = Caja {
            id: "envio-a-medias",
            titulo,
            partes: vec![Parte::Nota(nota)],
            gris: Some(t.cerrar_igual),
            claro: Some(t.seguir),
            quieta,
            ..Caja::default()
        };
        let toque = caja.dibujar(ui, sitio);
        if !quieta && escape(ui) {
            return Some(false);
        }
        match toque? {
            Toque::Gris => Some(true),
            Toque::Claro => Some(false),
            _ => None,
        }
    }
}

pub(super) fn escape(ui: &Ui) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// Lo que llegó y espera a la persona.
fn a_la_vista(v: &Vista) -> Option<&EnMarcha> {
    let suyo = |e: &&EnMarcha| !e.envio.sale && matches!(e.envio.fase, Fase::Preguntando | Fase::ALaVista);
    v.envio.envio.as_ref().filter(suyo)
}

#[cfg(test)]
mod pruebas;
