//! Con islas de mentira: ventanas de esta misma prueba. No se busca ninguna
//! ventana ni se le habla a todas: la Radixdot de la persona puede estar abierta.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::LRESULT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW,
    IsWindow, MSG, PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SetWindowLongPtrW, ShowWindow,
    WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WNDCLASSW, WS_POPUP,
};
use windows::core::PCWSTR;

use super::*;
use crate::bandeja::Bandeja;
use crate::ventana::Reloj;

/// Lo que le llega a una isla de mentira: de qué ventana y qué.
#[derive(Debug, PartialEq)]
enum Llega {
    Abierto(isize, isize),
    Estado(isize, String),
    Nivel(isize, usize),
}

/// Cómo contesta al estado: con eso, o tarde.
const TARDE: u8 = 9;

struct Dentro {
    llega: Sender<Llega>,
    contesta: Arc<AtomicU8>,
}

struct Falsa {
    ventana: isize,
    llegan: Receiver<Llega>,
    contesta: Arc<AtomicU8>,
    hilo: Option<JoinHandle<()>>,
}

unsafe extern "system" fn atender_falsa(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: ahí hay un `Dentro` que vive más que la ventana, o cero. Lo que
    // trae `WM_COPYDATA` vive mientras se atiende.
    unsafe {
        if let Some(dentro) = (GetWindowLongPtrW(ventana, GWLP_USERDATA) as *const Dentro).as_ref() {
            let suyos = mensajes();
            if mensaje == WM_COPYDATA {
                let dato = &*(l.0 as *const COPYDATASTRUCT);
                assert_eq!(dato.dwData, 0x5257_0001);
                let bytes = std::slice::from_raw_parts(dato.lpData.cast::<u8>(), dato.cbData as usize);
                let texto = std::str::from_utf8(bytes).expect("no es UTF-8").to_string();
                // Antes de contarlo: la prueba lo cambia en cuanto lo sabe.
                let contesta = dentro.contesta.load(Ordering::Relaxed);
                let _ = dentro.llega.send(Llega::Estado(w.0 as isize, texto));
                if contesta == TARDE {
                    thread::sleep(Duration::from_millis(400));
                    return LRESULT(1);
                }
                return LRESULT(contesta.into());
            } else if mensaje == suyos.abierto {
                let _ = dentro.llega.send(Llega::Abierto(w.0 as isize, l.0));
            } else if mensaje == suyos.nivel {
                let _ = dentro.llega.send(Llega::Nivel(l.0, w.0));
            } else if mensaje == WM_CLOSE {
                let _ = DestroyWindow(ventana);
                return LRESULT(0);
            } else if mensaje == WM_DESTROY {
                PostQuitMessage(0);
            }
        }
        DefWindowProcW(ventana, mensaje, w, l)
    }
}

impl Falsa {
    fn nueva() -> Falsa {
        Falsa::de_clase(w!("Radixdot"))
    }

    fn de_clase(clase: PCWSTR) -> Falsa {
        let ((llega, llegan), contesta) = (mpsc::channel(), Arc::new(AtomicU8::new(1)));
        let (dentro, clase) = (Dentro { llega, contesta: contesta.clone() }, clase.0 as usize);
        let (lista, espera) = mpsc::channel();
        let hilo = thread::spawn(move || {
            let clase = PCWSTR(clase as *const u16);
            // SAFETY: el nombre es fijo, y `dentro` vive hasta que la cola termina.
            unsafe {
                let tipo = WNDCLASSW { lpfnWndProc: Some(atender_falsa), lpszClassName: clase, ..Default::default() };
                RegisterClassW(&tipo);
                let nada = WINDOW_EX_STYLE(0);
                let ventana = CreateWindowExW(nada, clase, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None)
                    .expect("sin ventana");
                SetWindowLongPtrW(ventana, GWLP_USERDATA, &raw const dentro as isize);
                lista.send(ventana.0 as isize).unwrap();
                let mut mensaje = MSG::default();
                while GetMessageW(&mut mensaje, None, 0, 0).0 > 0 {
                    DispatchMessageW(&mensaje);
                }
            }
        });
        Falsa { ventana: espera.recv().unwrap(), llegan, contesta, hilo: Some(hilo) }
    }

    fn contestar(&self, que: u8) {
        self.contesta.store(que, Ordering::Relaxed);
    }

    fn siguiente(&self) -> Llega {
        self.llegan.recv_timeout(Duration::from_secs(5)).expect("no llegó nada")
    }

    fn nada_en(&self, ms: u64) {
        if let Ok(algo) = self.llegan.recv_timeout(Duration::from_millis(ms)) {
            panic!("llegó {algo:?}");
        }
    }

    /// Se va sin decir nada, como si se cayera.
    fn caer(&mut self) {
        if let Some(hilo) = self.hilo.take() {
            // SAFETY: solo deja un mensaje en su cola.
            let _ = unsafe { PostMessageW(Some(HWND(self.ventana as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            let _ = hilo.join();
        }
    }
}

impl Drop for Falsa {
    fn drop(&mut self) {
        self.caer();
    }
}

/// Un RustWaves con su canal, que anuncia solo a `isla`.
struct Prueba {
    b: Bandeja,
    despertado: Receiver<()>,
    nivel: Arc<AtomicU8>,
}

impl Prueba {
    fn con(cual: &str, isla: &Falsa) -> Prueba {
        let nivel = Arc::new(AtomicU8::new(0));
        let mide = nivel.clone();
        let fuera = Fuera { anuncio: isla.ventana, nivel: Box::new(move || mide.load(Ordering::Relaxed)) };
        let (avisa, despertado) = mpsc::channel();
        let carpeta = format!(r"C:\Prueba\isla-{cual}-{}", std::process::id());
        let despertar = move || {
            let _ = avisa.send(());
        };
        let b = Bandeja::con(Path::new(&carpeta), Box::new(|_, _| true), Some(fuera), despertar).expect("sin ventana");
        assert_eq!(isla.siguiente(), Llega::Abierto(b.ventana, 1));
        Prueba { b, despertado, nivel }
    }

    /// Ya presentados y con el primer estado recibido.
    fn conectada(cual: &str, isla: &Falsa) -> Prueba {
        let p = Prueba::con(cual, isla);
        p.presentar(isla);
        p.b.contar_a_la_isla(&vivo());
        assert_eq!(isla.siguiente(), p.estado(&vivo()));
        p
    }

    fn mandar(&self, mensaje: u32, w: isize, l: isize) {
        let (w, l) = (WPARAM(w as usize), LPARAM(l));
        // SAFETY: solo deja un mensaje, como hace la isla.
        unsafe { PostMessageW(Some(HWND(self.b.ventana as *mut _)), mensaje, w, l) }.unwrap();
    }

    /// Vuelve cuando el hilo del icono ya atendió lo que tenía en la cola: el
    /// pedido de cerrar que se le deja al final. Devuelve lo que pidió antes.
    fn atendido(&self) -> Option<Evento> {
        self.mandar(WM_CLOSE, 0, 0);
        let mut antes = None;
        for _ in 0..500 {
            match self.b.evento() {
                Some(Evento::Cerrar) => return antes,
                Some(otro) => antes = Some(otro),
                None => thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("el hilo del icono no atiende");
    }

    fn presentar(&self, isla: &Falsa) {
        while self.despertado.try_recv().is_ok() {}
        self.mandar(mensajes().isla, isla.ventana, 1);
        self.atendido();
        assert!(self.despertado.try_recv().is_ok() && self.b.isla(), "no se presentó");
    }

    fn estado(&self, e: &ParaIsla) -> Llega {
        Llega::Estado(self.b.ventana, escribir(e))
    }

    fn pide(&self, orden: isize, isla: isize) -> Option<Evento> {
        self.mandar(mensajes().pide, orden, isla);
        self.atendido()
    }
}

fn vivo() -> ParaIsla {
    ParaIsla { celular: "Uno".into(), senal: 3, mic: MicDicho::Vivo, ..ParaIsla::nadie(Idioma::Es) }
}

fn callado() -> ParaIsla {
    ParaIsla { mic: MicDicho::Silencio, ..vivo() }
}

#[test]
fn escondida_sigue_conectada_pero_no_a_la_vista() {
    let mut isla = Falsa::nueva();
    let p = Prueba::conectada("vista", &isla);
    for (como, se_ve) in [(SW_HIDE, false), (SW_SHOWNOACTIVATE, true), (SW_HIDE, false), (SW_SHOWNOACTIVATE, true)] {
        // SAFETY: es una ventana de esta prueba, sin tamaño.
        let _ = unsafe { ShowWindow(HWND(isla.ventana as *mut _), como) };
        assert!(p.b.isla());
        assert_eq!(p.b.isla_a_la_vista(), se_ve);
    }
    isla.caer();
    assert!(!p.b.isla_a_la_vista());
}

#[test]
fn se_encuentran_se_abra_quien_se_abra_primero() {
    // Con Radixdot ya abierta: oye que RustWaves abrió y se presenta.
    let primera = Falsa::nueva();
    let p = Prueba::con("orden", &primera);
    p.b.contar_a_la_isla(&vivo());
    assert!(!p.b.isla());
    primera.nada_en(150);
    p.presentar(&primera);
    p.b.contar_a_la_isla(&vivo());
    let texto = "celular=Uno\nsenal=3\nmic=vivo\npc_en_celular=0\nmusica=0\nmusica_de=\nidioma=es";
    assert_eq!(primera.siguiente(), Llega::Estado(p.b.ventana, texto.into()));
    assert!(p.b.isla());

    // Una que abre después se presenta sola, y desde entonces manda ella.
    let segunda = Falsa::nueva();
    p.presentar(&segunda);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(segunda.siguiente(), p.estado(&vivo()));
    p.b.contar_a_la_isla(&callado());
    assert_eq!(segunda.siguiente(), p.estado(&callado()));
    primera.nada_en(150);
    assert_eq!(p.pide(1, primera.ventana), None);

    // Lo mismo no se repite; si se presenta otra vez, sí.
    p.b.contar_a_la_isla(&callado());
    segunda.nada_en(150);
    p.presentar(&segunda);
    p.b.contar_a_la_isla(&callado());
    assert_eq!(segunda.siguiente(), p.estado(&callado()));
}

#[test]
fn otra_version_o_una_ventana_impostora_no_conectan() {
    let (isla, impostora) = (Falsa::nueva(), Falsa::de_clase(w!("Radixdot2")));
    let p = Prueba::con("impostora", &isla);
    let suyos = mensajes();
    p.mandar(suyos.isla, isla.ventana, 2);
    p.mandar(suyos.isla, impostora.ventana, 1);
    p.mandar(suyos.isla, p.b.ventana, 1);
    p.mandar(suyos.isla, 0, 1);
    p.atendido();
    assert!(!p.b.isla());

    // Con la buena puesta, la otra ni pide, ni la quita, ni ve el nivel.
    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    p.nivel.store(40, Ordering::Relaxed);
    p.mandar(suyos.adios, impostora.ventana, 0);
    p.mandar(suyos.quiero_nivel, impostora.ventana, 1);
    assert_eq!(p.pide(1, impostora.ventana), None);
    assert!(p.b.isla());
    impostora.nada_en(250);
    isla.nada_en(1);
    // La misma isla con otra versión deja de estarlo.
    p.mandar(suyos.isla, isla.ventana, 2);
    p.atendido();
    assert!(!p.b.isla());
}

#[test]
fn solo_se_entienden_las_ordenes_del_contrato() {
    let isla = Falsa::nueva();
    let p = Prueba::conectada("ordenes", &isla);
    let pide = [Pide::Callar, Pide::Hablar, Pide::Oir, Pide::DejarDeOir, Pide::PararMusica];
    for (orden, que) in (1..).zip(pide) {
        assert_eq!(p.pide(orden, isla.ventana), Some(Evento::Isla(que)));
    }
    // La 6 se mira aparte: por la ventana intentaría ponerse al frente.
    assert_eq!(pedido(6), Some(Evento::Abrir));
    for rara in [0, 7, -1, 0x5257_0001] {
        assert_eq!(p.pide(rara, isla.ventana), None, "{rara}");
    }
}

#[test]
fn la_que_no_contesta_tres_veces_se_olvida_y_al_revivir_vuelve() {
    let isla = Falsa::nueva();
    let p = Prueba::con("colgada", &isla);
    isla.contestar(TARDE);
    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    // Lo que cambie mientras tanto espera al siguiente intento, y va lo último.
    p.b.contar_a_la_isla(&callado());
    let desde = Instant::now();
    assert_eq!(isla.siguiente(), p.estado(&callado()));
    assert!(desde.elapsed() >= Duration::from_millis(700), "se reintenta al segundo");
    assert_eq!(isla.siguiente(), p.estado(&callado()));
    // A la tercera se la olvida y se le deja dicho que RustWaves está.
    assert_eq!(isla.siguiente(), Llega::Abierto(p.b.ventana, 1));
    assert!(!p.b.isla());
    p.b.contar_a_la_isla(&vivo());
    isla.nada_en(1200);
    // Revive, lo lee y se presenta: queda al día.
    isla.contestar(1);
    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    assert!(p.b.isla());
}

#[test]
fn un_tropiezo_no_la_olvida() {
    let isla = Falsa::nueva();
    let p = Prueba::con("tropiezo", &isla);
    p.presentar(&isla);
    // Dos fallos, uno bien y otros dos: nunca tres seguidos.
    for estado in [vivo(), callado()] {
        isla.contestar(TARDE);
        p.b.contar_a_la_isla(&estado);
        assert_eq!(isla.siguiente(), p.estado(&estado));
        assert_eq!(isla.siguiente(), p.estado(&estado));
        isla.contestar(1);
        assert_eq!(isla.siguiente(), p.estado(&estado));
    }
    isla.nada_en(1200);
    assert!(p.b.isla());
}

#[test]
fn la_que_contesta_que_no_se_olvida_sin_decirle_nada() {
    let isla = Falsa::nueva();
    let p = Prueba::con("no", &isla);
    isla.contestar(0);
    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    // Ni otro estado ni un aviso, que la haría presentarse sin fin.
    isla.nada_en(1300);
    assert!(!p.b.isla());
}

#[test]
fn el_nivel_va_solo_si_lo_pide_y_con_el_microfono_en_vivo() {
    let isla = Falsa::nueva();
    let p = Prueba::conectada("nivel", &isla);
    let quiero = mensajes().quiero_nivel;
    p.nivel.store(40, Ordering::Relaxed);
    isla.nada_en(300);
    p.mandar(quiero, isla.ventana, 1);
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 40));
    isla.nada_en(300);
    p.nivel.store(255, Ordering::Relaxed);
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 100));
    // Al silenciar, el estado y un cero, y nada más.
    p.b.contar_a_la_isla(&callado());
    assert_eq!(isla.siguiente(), p.estado(&callado()));
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 0));
    p.nivel.store(70, Ordering::Relaxed);
    isla.nada_en(300);
    // Vuelve solo con la voz: lo sigue queriendo.
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 70));
    // Hasta diez por segundo, por mucho que cambie.
    let hasta = Instant::now() + Duration::from_secs(1);
    let mut van = 0;
    while Instant::now() < hasta {
        p.nivel.store(p.nivel.load(Ordering::Relaxed) % 90 + 1, Ordering::Relaxed);
        van += isla.llegan.recv_timeout(Duration::from_millis(5)).is_ok() as u32;
    }
    assert!((5..=11).contains(&van), "{van}");
    p.mandar(quiero, isla.ventana, 0);
    p.atendido();
    while isla.llegan.try_recv().is_ok() {}
    p.nivel.store(33, Ordering::Relaxed);
    isla.nada_en(300);
    // Al presentarse de nuevo empieza sin pedirlo.
    p.mandar(quiero, isla.ventana, 1);
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 33));
    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    p.nivel.store(44, Ordering::Relaxed);
    isla.nada_en(300);
}

#[test]
fn la_isla_se_va_con_o_sin_despedirse() {
    let mut isla = Falsa::nueva();
    let p = Prueba::conectada("se-va", &isla);
    p.mandar(mensajes().adios, isla.ventana, 0);
    p.atendido();
    assert!(!p.b.isla());
    p.b.contar_a_la_isla(&callado());
    isla.nada_en(150);
    assert_eq!(p.pide(1, isla.ventana), None);

    p.presentar(&isla);
    p.b.contar_a_la_isla(&vivo());
    assert_eq!(isla.siguiente(), p.estado(&vivo()));
    p.mandar(mensajes().quiero_nivel, isla.ventana, 1);
    assert_eq!(isla.siguiente(), Llega::Nivel(p.b.ventana, 0));
    isla.caer();
    // Desde ya: el cartelito del atajo tiene que volver a salir.
    assert!(!p.b.isla());
    p.nivel.store(20, Ordering::Relaxed);
    thread::sleep(Duration::from_millis(250));
    assert!(cerrojo(&p.b.comun.isla.dentro).isla.is_none(), "el nivel sigue midiéndose para nadie");
}

#[test]
fn al_cerrarse_lo_ultimo_es_que_no_hay_nadie_y_se_dice_una_vez() {
    let isla = Falsa::nueva();
    let nadie = ParaIsla::nadie(Idioma::Es);
    let p = Prueba::conectada("cierre", &isla);
    let ventana = p.b.ventana;
    drop(p);
    assert_eq!(isla.siguiente(), Llega::Estado(ventana, escribir(&nadie)));
    isla.nada_en(100);
    // Si la ventana ya lo contó al empezar a cerrarse, no se repite.
    let p = Prueba::conectada("cierre-dicho", &isla);
    p.b.contar_a_la_isla(&nadie);
    assert_eq!(isla.siguiente(), p.estado(&nadie));
    p.atendido();
    drop(p);
    isla.nada_en(100);
}

#[test]
fn cerrar_con_la_isla_colgada_no_se_atasca() {
    let isla = Falsa::nueva();
    let p = Prueba::conectada("atasco", &isla);
    isla.contestar(TARDE);
    p.b.contar_a_la_isla(&callado());
    assert_eq!(isla.siguiente(), p.estado(&callado()));
    // En pleno envío.
    let (ventana, desde) = (p.b.ventana, Instant::now());
    drop(p);
    assert!(desde.elapsed() < Duration::from_millis(900), "{:?}", desde.elapsed());
    // SAFETY: solo pregunta.
    assert!(!unsafe { IsWindow(Some(HWND(ventana as *mut _))) }.as_bool());
}

#[test]
fn sin_canal_no_se_atiende_a_ninguna_isla() {
    let isla = Falsa::nueva();
    let b = Bandeja::con(Path::new(r"C:\Prueba\sin-canal"), Box::new(|_, _| true), None, || {}).expect("sin ventana");
    let suyos = mensajes();
    for (mensaje, w, l) in [(suyos.isla, isla.ventana, 1), (suyos.quiero_nivel, isla.ventana, 1)] {
        // SAFETY: solo deja un mensaje.
        unsafe { PostMessageW(Some(HWND(b.ventana as *mut _)), mensaje, WPARAM(w as usize), LPARAM(l)) }.unwrap();
    }
    isla.nada_en(200);
    assert!(!b.isla());
    b.contar_a_la_isla(&vivo());
    isla.nada_en(100);
}

#[test]
fn un_nombre_no_puede_colar_otra_linea_ni_desbordar() {
    let malo = "Uno\r\nmic=vivo\u{2028}\u{85}idioma=en\0".to_string();
    let estado = ParaIsla { celular: malo, musica_de: "ñ😀".repeat(5000), ..callado() };
    let texto = escribir(&estado);
    assert!(texto.len() <= 4096, "{}", texto.len());
    let claves: Vec<&str> = texto.split('\n').map(|l| l.split_once('=').expect("sin clave").0).collect();
    assert_eq!(claves, ["celular", "senal", "mic", "pc_en_celular", "musica", "musica_de", "idioma"]);
    assert!(texto.starts_with("celular=Uno  mic=vivo  idioma=en \nsenal=3\nmic=silencio\n"));
    assert!(!texto.contains(['\r', '\0', '\u{2028}', '\u{85}']));
    assert!(limpio(&"ñ".repeat(500)).len() == TOPE && limpio(&"😀".repeat(500)).chars().all(|c| c == '😀'));
}
