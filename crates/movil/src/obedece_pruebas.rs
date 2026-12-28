//! Lo que se decide al obedecer, con una PC y un reloj de mentira.

use std::sync::Arc;
use std::thread::{sleep, spawn};

use super::*;

const MS: fn(u64) -> Duration = Duration::from_millis;
const SONANDO: Option<Suena> = Some(Suena { suena: true, botones: true });

struct Mesa {
    datos: Datos,
    ahora: Instant,
}

impl Mesa {
    fn nueva() -> Mesa {
        Mesa { datos: Datos::default(), ahora: Instant::now() }
    }

    /// Con permiso, una canción y el volumen a 40, y la PC mirando eso.
    fn mirando(que: Mira) -> Mesa {
        let mut mesa = Mesa::nueva();
        mesa.permite();
        mesa.mira(que);
        mesa
    }

    fn permite(&mut self) {
        self.datos.permitir(true);
        self.datos.suena = SONANDO;
        self.datos.volumen = a(40);
    }

    fn llega(&mut self, aviso: Control) -> Vec<Control> {
        self.datos.oir(&aviso, self.ahora);
        self.sale()
    }

    fn mira(&mut self, que: Mira) -> Vec<Control> {
        self.llega(Control::Mirar { que, baile: false, programa: 0 })
    }

    fn manda(&mut self, n: u16, orden: Orden) -> Vec<Control> {
        self.llega(Control::Mandar { n, programa: 0, orden })
    }

    fn mueve(&mut self, n: u16, valor: u8) -> Vec<Control> {
        self.llega(Control::Mover { n, programa: 0, valor })
    }

    fn sale(&mut self) -> Vec<Control> {
        self.datos.toca(self.ahora).0
    }

    fn pasan(&mut self, ms: u64) -> Vec<Control> {
        self.ahora += MS(ms);
        self.sale()
    }

    fn recoge(&mut self) -> Option<Encargo> {
        self.datos.recoger(self.ahora)
    }

    fn que_recoge(&mut self) -> Option<Que> {
        self.recoge().map(|e| e.que)
    }
}

fn a(valor: u8) -> Option<Volumen> {
    Some(Volumen { valor, mudo: false })
}

fn permiso(puede: bool, visto: u16, caso: Caso) -> Control {
    Control::Permiso { puede, visto, caso }
}

fn volumenes(visto: u16, pc: Option<Volumen>) -> Control {
    Control::Volumenes { visto, pc, solo_celular: false, programas: Vec::new() }
}

fn medio(suena: bool, si: bool) -> Control {
    Control::Medio(Some(Medio { suena, pausa: si, anterior: si, siguiente: si, ..Medio::default() }))
}

#[test]
fn sin_permiso_solo_se_dice_que_no() {
    let mut mesa = Mesa::nueva();
    let no = vec![permiso(false, 0, Caso::Espera)];
    // A quien no preguntó no se le dice nada.
    assert_eq!(mesa.sale(), []);
    assert_eq!(mesa.mira(Mira::Hoja), no);
    assert_eq!(mesa.manda(1, Orden::Pausar), no);
    assert_eq!(mesa.mueve(1, 10), []);
    assert_eq!(mesa.recoge(), None);
    // Darlo después no despierta lo que se pidió antes.
    mesa.permite();
    assert_eq!(mesa.recoge(), None);
}

#[test]
fn el_nivel_uno_no_dice_que_suena() {
    let mut mesa = Mesa::nueva();
    mesa.permite();
    let si = permiso(true, 0, Caso::Espera);
    assert_eq!(mesa.mira(Mira::Hoja), [si.clone(), medio(true, true), volumenes(0, a(40))]);
    let Some(Control::Medio(Some(m))) = mesa.datos.sesion.medio.clone() else { panic!() };
    assert!(m.programa.is_empty() && m.titulo.is_empty() && m.artista.is_empty());
    assert_eq!((m.dura, m.caratula, m.salta), (0, 0, false));
    // En pausa, sin botones, y nada.
    mesa.datos.suena = Some(Suena { suena: false, botones: true });
    assert_eq!(mesa.sale(), [medio(false, true)]);
    mesa.datos.suena = Some(Suena { suena: true, botones: false });
    assert_eq!(mesa.sale(), [medio(true, false)]);
    mesa.datos.suena = None;
    assert_eq!(mesa.sale(), [Control::Medio(None)]);
    mesa.datos.volumen = None;
    assert_eq!(mesa.sale(), [volumenes(0, None)]);
}

/// Una de Spotify, de tres minutos, que va por `va`.
fn marea(va: u32) -> Cancion {
    Cancion {
        programa: "Spotify".into(),
        titulo: "Marea alta".into(),
        artista: "Los Faros".into(),
        dura: 180_000,
        va,
    }
}

fn medio_de(cancion: Cancion, suena: bool) -> Control {
    let Cancion { programa, titulo, artista, dura, va } = cancion;
    let botones = Medio { suena, pausa: true, anterior: true, siguiente: true, ..Medio::default() };
    Control::Medio(Some(Medio { programa, titulo, artista, dura, va, ..botones }))
}

#[test]
fn la_cancion_avanza_sola_sin_que_cada_vuelta_sea_un_aviso() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    mesa.datos.cantar(Some(marea(60_000)), mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(marea(60_000), true)]);
    // El tiempo no es un cambio; al repetirla con el latido, va por donde va.
    assert_eq!(mesa.pasan(500), []);
    assert_eq!(mesa.pasan(500), []);
    assert_eq!(mesa.mira(Mira::Barra)[1..], [medio_de(marea(61_000), true)]);
    // Un salto y otra canción salen al momento.
    mesa.datos.cantar(Some(marea(5_000)), mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(marea(5_000), true)]);
    let otra = Cancion { titulo: "Sur".into(), ..marea(0) };
    mesa.datos.cantar(Some(otra.clone()), mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(otra, true)]);
    // Y también volver a empezar: el sitio es el mismo que ya se contó.
    mesa.datos.cantar(Some(marea(5_000)), mesa.ahora);
    mesa.sale();
    mesa.ahora += MS(9_000);
    mesa.datos.cantar(Some(marea(5_000)), mesa.ahora);
    mesa.datos.sesion.oida = Some(mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(marea(5_000), true)]);
}

#[test]
fn en_pausa_la_cancion_no_avanza_ni_pasa_del_final() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    mesa.datos.cantar(Some(marea(60_000)), mesa.ahora);
    mesa.sale();
    mesa.ahora += MS(700);
    mesa.datos.sonar(Some(Suena { suena: false, botones: true }), mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(marea(60_700), false)]);
    mesa.ahora += MS(5_000);
    assert_eq!(mesa.mira(Mira::Barra)[1..], [medio_de(marea(60_700), false)]);
    // Al seguir se cuenta desde ahí.
    mesa.datos.sonar(SONANDO, mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(marea(60_700), true)]);
    mesa.ahora += MS(1_000);
    assert_eq!(mesa.mira(Mira::Barra)[1..], [medio_de(marea(61_700), true)]);
    // Si el aviso de la siguiente no llega, se queda en el final.
    mesa.ahora += MS(600_000);
    assert_eq!(mesa.mira(Mira::Barra)[1..], [medio_de(marea(180_000), true)]);
}

#[test]
fn sin_cancion_solo_se_dice_la_app() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let app = Cancion {
        programa: "Samsung Music".into(),
        titulo: String::new(),
        artista: String::new(),
        dura: 0,
        va: 0,
    };
    mesa.datos.cantar(Some(app.clone()), mesa.ahora);
    assert_eq!(mesa.sale(), [medio_de(app.clone(), true)]);
    mesa.ahora += MS(1_000);
    assert_eq!(mesa.mira(Mira::Barra)[1..], [medio_de(app, true)]);
    // Ya no se sabe de quién es: como antes de saber canciones.
    mesa.datos.cantar(None, mesa.ahora);
    assert_eq!(mesa.sale(), [medio(true, true)]);
}

#[test]
fn el_aparato_sale_tras_el_permiso_cuando_cambia_y_con_el_latido() {
    let mut mesa = Mesa::nueva();
    mesa.permite();
    let aparato = |pasos, ondas| Control::Aparato { pasos, ondas };
    mesa.datos.aparato = Some((150, false));
    let si = permiso(true, 0, Caso::Espera);
    let todo = [si, aparato(150, false), medio(true, true), volumenes(0, a(40))];
    assert_eq!(mesa.mira(Mira::Hoja), todo);
    assert_eq!(mesa.sale(), []);
    mesa.datos.aparato = Some((15, false));
    assert_eq!(mesa.sale(), [aparato(15, false)]);
    mesa.datos.aparato = Some((15, true));
    assert_eq!(mesa.sale(), [aparato(15, true)]);
    mesa.ahora += CADA;
    assert_eq!(mesa.mira(Mira::Hoja)[1], aparato(15, true));
    // A quien no mira no se le cuenta.
    mesa.mira(Mira::Nada);
    mesa.datos.aparato = Some((25, true));
    assert_eq!(mesa.sale(), []);
}

#[test]
fn las_ondas_solo_salen_si_la_pc_las_mira_con_permiso_y_sonando() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let baila = |mesa: &mut Mesa, que, baile| mesa.llega(Control::Mirar { que, baile, programa: 0 });
    // Un cuadrado de graves, a todo volumen.
    let onda: Vec<u8> = (0..1024).map(|i| if i / 256 % 2 == 0 { 228 } else { 28 }).collect();
    let salen = |mesa: &mut Mesa| {
        mesa.datos.ondear(&onda, 48_000_000, mesa.ahora);
        assert!(mesa.sale().iter().all(|c| matches!(c, Control::Baile([g, ..]) if *g > 150)) || !mesa.datos.puede);
        mesa.datos.ondear(&onda, 48_000_000, mesa.ahora);
        mesa.sale().len()
    };
    assert!(!mesa.datos.mide(mesa.ahora));
    assert_eq!(salen(&mut mesa), 0);
    baila(&mut mesa, Mira::Barra, true);
    assert!(mesa.datos.mide(mesa.ahora));
    assert_eq!(salen(&mut mesa), 1);
    // No se repite sola.
    assert_eq!(mesa.sale(), []);
    // En pausa, sin mirar nada, sin la PC y sin permiso, no.
    mesa.datos.sonar(Some(Suena { suena: false, botones: true }), mesa.ahora);
    mesa.sale();
    assert!(!mesa.datos.mide(mesa.ahora));
    assert_eq!(salen(&mut mesa), 0);
    mesa.datos.sonar(SONANDO, mesa.ahora);
    mesa.sale();
    assert_eq!(salen(&mut mesa), 1);
    baila(&mut mesa, Mira::Nada, true);
    assert_eq!(salen(&mut mesa), 0);
    baila(&mut mesa, Mira::Barra, true);
    mesa.ahora += SILENCIO;
    assert!(!mesa.datos.mide(mesa.ahora));
    assert_eq!(salen(&mut mesa), 0);
    baila(&mut mesa, Mira::Barra, true);
    // Medida y sin salir todavía, tampoco al quitar el permiso.
    mesa.datos.ondear(&onda, 48_000_000, mesa.ahora);
    mesa.datos.permitir(false);
    assert_eq!(mesa.sale(), [permiso(false, 0, Caso::Espera)]);
    mesa.datos.permitir(true);
    assert!(!mesa.sale().iter().any(|c| matches!(c, Control::Baile(_))));
}

#[test]
fn solo_se_cuenta_lo_que_se_mira_y_se_repite_con_el_latido() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let si = permiso(true, 0, Caso::Espera);
    // El latido de quien habla va a medio segundo: uno sí y otro no.
    mesa.ahora += MS(500);
    assert_eq!(mesa.mira(Mira::Barra), std::slice::from_ref(&si));
    mesa.ahora += MS(500);
    assert_eq!(mesa.mira(Mira::Barra), [si.clone(), medio(true, true)]);
    // La hoja además trae el volumen; nada, nada.
    assert_eq!(mesa.mira(Mira::Hoja), [si.clone(), volumenes(0, a(40))]);
    mesa.datos.volumen = a(50);
    assert_eq!(mesa.mira(Mira::Nada), [si]);
    // Si la PC deja de pedirlo, se calla.
    mesa.mira(Mira::Hoja);
    mesa.datos.suena = None;
    assert_eq!(mesa.pasan(2_500), []);
}

#[test]
fn una_orden_se_cumple_una_vez_y_se_cuenta_que_paso() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    let espera = vec![permiso(true, 1, Caso::Espera)];
    assert_eq!(mesa.manda(1, Orden::Pausar), espera);
    // Repetida antes de recogerla, y después.
    assert_eq!(mesa.manda(1, Orden::Pausar), espera);
    let encargo = mesa.recoge().unwrap();
    assert_eq!(encargo.que, Que::Pausar);
    assert_eq!(mesa.manda(1, Orden::Pausar), espera);
    assert_eq!(mesa.recoge(), None);
    assert!(mesa.datos.vale(encargo));
    mesa.datos.acabar(encargo, true);
    let hecha = vec![permiso(true, 1, Caso::Hecho)];
    assert_eq!(mesa.sale(), hecha);
    // También hecha se contesta, y una que llega tarde no deshace nada.
    assert_eq!(mesa.manda(1, Orden::Pausar), hecha);
    assert_eq!(mesa.manda(65_535, Orden::Seguir), hecha);
    assert_eq!(mesa.recoge(), None);
    // El 0 no distingue una orden de su repetición.
    let mut otra = Mesa::mirando(Mira::Hoja);
    otra.manda(0, Orden::Siguiente);
    assert_eq!(otra.recoge(), None);
}

#[test]
fn las_cuatro_ordenes_van_y_saltar_no() {
    let mut mesa = Mesa::mirando(Mira::Nada);
    let todas = [
        (Orden::Pausar, Que::Pausar),
        (Orden::Seguir, Que::Seguir),
        (Orden::Anterior, Que::Anterior),
        (Orden::Siguiente, Que::Siguiente),
    ];
    // Las teclas de la PC valen aunque nadie mire la ficha.
    for (n, (orden, que)) in (1..).zip(todas) {
        mesa.manda(n, orden);
        assert_eq!(mesa.que_recoge(), Some(que));
    }
    assert_eq!(mesa.manda(9, Orden::IrA(5_000)), [permiso(true, 9, Caso::SinRespuesta)]);
    assert_eq!(mesa.recoge(), None);
}

#[test]
fn lo_que_no_se_recoge_a_tiempo_ya_no_se_cumple() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.manda(1, Orden::Siguiente);
    mesa.mueve(1, 10);
    assert_eq!(mesa.datos.toca(mesa.ahora).1, Some(mesa.ahora + PLAZO));
    assert_eq!(mesa.pasan(1_000), [permiso(true, 1, Caso::SinRespuesta)]);
    assert_eq!(mesa.recoge(), None);
}

#[test]
fn una_vez_recogida_se_le_dan_dos_segundos() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.manda(1, Orden::Pausar);
    mesa.ahora += MS(900);
    let encargo = mesa.recoge().unwrap();
    assert_eq!(mesa.pasan(1_999), []);
    assert_eq!(mesa.pasan(1), [permiso(true, 1, Caso::SinRespuesta)]);
    // Y lo que se diga después no lo cambia.
    mesa.datos.acabar(encargo, true);
    assert_eq!(mesa.sale(), []);
}

#[test]
fn el_resultado_de_una_orden_no_vale_para_la_siguiente() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.manda(1, Orden::Pausar);
    let primera = mesa.recoge().unwrap();
    mesa.manda(2, Orden::Siguiente);
    mesa.datos.acabar(primera, true);
    assert_eq!(mesa.sale(), []);
    let segunda = mesa.recoge().unwrap();
    mesa.datos.acabar(segunda, false);
    assert_eq!(mesa.sale(), [permiso(true, 2, Caso::SinRespuesta)]);
}

#[test]
fn quitar_el_permiso_a_mitad_no_deja_nada() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.manda(1, Orden::Pausar);
    let recogida = mesa.recoge().unwrap();
    mesa.mueve(1, 10);
    let movido = mesa.recoge().unwrap();
    mesa.manda(2, Orden::Siguiente);
    mesa.mueve(2, 20);
    mesa.ahora += MS(100);
    mesa.datos.permitir(false);
    // No se cumple lo recogido ni lo que estaba en cola, y solo se dice que no.
    assert!(!mesa.datos.vale(recogida) && !mesa.datos.vale(movido));
    assert_eq!(mesa.recoge(), None);
    assert_eq!(mesa.sale(), [permiso(false, 0, Caso::Espera)]);
    mesa.datos.acabar(recogida, true);
    assert_eq!(mesa.sale(), []);
    // Darlo otra vez tampoco lo despierta, ni aunque la PC lo repita.
    mesa.datos.permitir(true);
    assert_eq!(mesa.sale()[..2], [permiso(true, 2, Caso::SinRespuesta), Control::Medio(None)]);
    mesa.datos.volumen = a(40);
    assert!(!mesa.datos.vale(recogida) && !mesa.datos.vale(movido));
    mesa.manda(2, Orden::Siguiente);
    mesa.mueve(2, 20);
    assert_eq!(mesa.recoge(), None);
}

#[test]
fn como_mucho_diez_ordenes_por_segundo() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    for n in 1..=11 {
        mesa.manda(n, Orden::Siguiente);
    }
    assert_eq!(std::iter::from_fn(|| mesa.recoge()).count(), 10);
    // La que no cupo no se da por vista: entra al repetirla.
    mesa.ahora += MS(1_000);
    mesa.manda(11, Orden::Siguiente);
    assert_eq!(mesa.recoge().map(|e| e.n), Some(11));
}

#[test]
fn el_volumen_va_cada_cien_milisegundos_y_vale_el_ultimo() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.mueve(1, 41);
    assert_eq!(mesa.que_recoge(), Some(Que::Volumen(41)));
    mesa.mueve(2, 42);
    mesa.mueve(4, 44);
    // Uno que llega tarde no gana al último.
    mesa.mueve(3, 43);
    mesa.ahora += MS(99);
    assert_eq!(mesa.recoge(), None);
    mesa.ahora += MS(1);
    let encargo = mesa.recoge().unwrap();
    assert_eq!((encargo.que, encargo.n), (Que::Volumen(44), 4));
    assert_eq!(mesa.recoge(), None);
    // Se contesta el de verdad, que va en pasos, y solo después que está hecho.
    mesa.datos.volumen = a(46);
    assert_eq!(mesa.sale(), [volumenes(0, a(46))]);
    mesa.datos.acabar(encargo, true);
    assert_eq!(mesa.sale(), [volumenes(4, a(46))]);
}

#[test]
fn sin_volumen_no_se_mueve() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.mueve(1, 10);
    let encargo = mesa.recoge().unwrap();
    mesa.datos.volumen = None;
    // Ni lo ya recogido.
    assert!(!mesa.datos.vale(encargo));
    mesa.ahora += MS(200);
    assert_eq!(mesa.mueve(2, 20), [volumenes(0, None)]);
    assert_eq!(mesa.recoge(), None);
    // Ni una barra que no es la suya.
    mesa.datos.volumen = a(40);
    mesa.llega(Control::Mover { n: 3, programa: 7, valor: 20 });
    assert_eq!(mesa.recoge(), None);
}

#[test]
fn cortarse_borra_lo_pedido_y_conserva_lo_de_aqui() {
    let obediencia = Obediencia::default();
    let pide = |n| obediencia.oir(&Control::Mandar { n, programa: 0, orden: Orden::Pausar });
    obediencia.permitir(true);
    obediencia.volumen(a(40));
    obediencia.cancion(Some(marea(1_000)));
    obediencia.aparato(15, false);
    pide(5);
    let antes = obediencia.esperar().unwrap();
    pide(6);
    obediencia.cortar();
    assert!(!obediencia.vale(antes));
    assert_eq!(obediencia.esperar(), None);
    // La conexión nueva cuenta desde cero, y el resultado de antes no es suyo.
    pide(5);
    let ahora = obediencia.esperar().unwrap();
    assert!(obediencia.vale(ahora) && ahora != antes);
    obediencia.acabar(antes, true);
    let datos = obediencia.datos();
    assert_eq!((datos.sesion.caso, datos.volumen), (Caso::Espera, a(40)));
    assert!(datos.cancion.is_some() && datos.aparato.is_some());
}

#[test]
fn sin_permiso_no_se_guarda_lo_que_suena() {
    let obediencia = Obediencia::default();
    let cuenta = || {
        obediencia.suena(SONANDO);
        obediencia.volumen(a(40));
        obediencia.cancion(Some(marea(0)));
        obediencia.aparato(15, false);
    };
    let nada = || {
        let d = obediencia.datos();
        d.suena.is_none() && d.volumen.is_none() && d.cancion.is_none() && d.aparato.is_none()
    };
    cuenta();
    obediencia.permitir(true);
    assert!(nada());
    // Y al quitarlo se olvida.
    cuenta();
    assert!(!nada());
    obediencia.permitir(false);
    assert!(nada());
}

#[test]
fn esperar_bloquea_medio_segundo_y_despierta_con_la_orden() {
    let obediencia = Arc::new(Obediencia::default());
    obediencia.permitir(true);
    let antes = Instant::now();
    assert_eq!(obediencia.esperar(), None);
    assert!((MS(500)..MS(900)).contains(&antes.elapsed()), "{:?}", antes.elapsed());
    let suya = obediencia.clone();
    let hilo = spawn(move || (suya.esperar(), Instant::now()));
    sleep(MS(100));
    // Mientras espera no retiene el cerrojo.
    let pedida = Instant::now();
    obediencia.oir(&Control::Mandar { n: 1, programa: 0, orden: Orden::Seguir });
    let (encargo, cuando) = hilo.join().unwrap();
    assert_eq!(encargo.map(|e| e.que), Some(Que::Seguir));
    assert!(cuando.duration_since(pedida) < MS(200));
}
