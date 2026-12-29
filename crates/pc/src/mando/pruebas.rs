//! Lo que se decide, con un celular, un Windows y un reloj de mentira.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use enlace::control::Fuente;

use super::*;

mod secuencias;

/// Apunta lo que sale. Lo que «Windows» ve lo pone cada prueba en la foto.
#[derive(Clone, Default)]
struct Falso {
    salio: Rc<RefCell<Vec<Control>>>,
    caratulas: Rc<RefCell<Vec<u16>>>,
    viajando: Rc<Cell<bool>>,
    cortes: Rc<Cell<u32>>,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
    foto: Rc<RefCell<Arc<Mutex<Foto>>>>,
    abiertos: Rc<Cell<u32>>,
    baila: Rc<Cell<bool>>,
    /// Cuántas capturas se han abierto.
    capturas: Rc<Cell<u32>>,
    sin_sonido: Rc<Cell<Duration>>,
    oyo: Rc<Cell<bool>>,
    /// Lo que se cierra tarda en acabar: se queda aquí.
    lento: Rc<Cell<bool>>,
    acabando: Rc<RefCell<Vec<Arc<()>>>>,
}

impl Fuera for Falso {
    fn enviar(&self, aviso: &Control) {
        self.salio.borrow_mut().push(aviso.clone());
    }

    fn caratula(&mut self, numero: u16, _imagen: Arc<[u8]>) {
        self.caratulas.borrow_mut().push(numero);
        self.viajando.set(true);
    }

    fn cortar(&mut self) -> bool {
        let iba = self.viajando.replace(false);
        self.cortes.set(self.cortes.get() + u32::from(iba));
        iba
    }

    fn abrir(&self, encargo: Encargo, vivo: Arc<()>) -> Pedir {
        self.abiertos.set(self.abiertos.get() + 1);
        *self.foto.borrow_mut() = encargo.foto;
        self.tarda(vivo);
        let pedidos = self.pedidos.clone();
        Box::new(move |p| cerrojo(&pedidos).push(p))
    }

    fn bailar(&mut self, vivo: Arc<()>) {
        self.capturas.set(self.capturas.get() + 1);
        self.baila.set(true);
        self.tarda(vivo);
    }

    fn parar_baile(&mut self) {
        self.baila.set(false);
    }

    fn sin_sonido(&self) -> Duration {
        self.sin_sonido.get()
    }

    fn oyo(&self) -> bool {
        self.oyo.get()
    }
}

impl Falso {
    fn tarda(&self, vivo: Arc<()>) {
        if self.lento.get() {
            self.acabando.borrow_mut().push(vivo);
        }
    }

    fn sale(&self) -> Vec<Control> {
        self.salio.take()
    }

    fn pide(&self) -> Vec<Pedido> {
        std::mem::take(&mut *cerrojo(&self.pedidos))
    }

    fn ve(&self, cambiar: impl FnOnce(&mut Foto)) {
        cambiar(&mut cerrojo(&self.foto.borrow()));
    }

    fn cerrado(&self) -> bool {
        self.pide().last() == Some(&Pedido::Cerrar)
    }
}

const UNO: Huella = Huella([1; 32]);
const MS: fn(u64) -> Duration = Duration::from_millis;

struct Mesa {
    mando: Mando<Falso>,
    fuera: Falso,
    mezcla: Arc<Mezcla>,
    ahora: Instant,
}

impl Mesa {
    /// Un celular con permiso que mira eso, y una canción en la PC.
    fn mirando(que: Mira) -> Mesa {
        let mut mesa = Mesa::nueva();
        mesa.mezcla.permitir(Some(UNO));
        mesa.mira(que);
        mesa.fuera.ve(cancion);
        mesa
    }

    fn nueva() -> Mesa {
        let (fuera, mezcla) = (Falso::default(), Arc::new(Mezcla::nueva(Duration::ZERO)));
        let mando = Mando::nuevo(fuera.clone(), mezcla.clone(), UNO);
        Mesa { mando, fuera, mezcla, ahora: Instant::now() }
    }

    fn llega(&mut self, control: Control) -> Vec<Control> {
        self.mando.recibir(control, self.ahora);
        self.fuera.sale()
    }

    fn mira(&mut self, que: Mira) -> Vec<Control> {
        self.llega(Control::Mirar { que, baile: false, programa: 0 })
    }

    fn manda(&mut self, n: u16) -> Vec<Control> {
        self.llega(Control::Mandar { n, programa: 7, orden: Orden::Pausar })
    }

    fn pasan(&mut self, cuanto: Duration) -> Vec<Control> {
        self.ahora += cuanto;
        self.mando.revisar(self.ahora);
        self.fuera.sale()
    }
}

fn cancion(foto: &mut Foto) {
    let medio = Medio { id: 7, suena: true, titulo: "Una".into(), programa: "Spotify".into(), ..Medio::default() };
    foto.sonando = Some(Sonando { medio, marca: None });
    foto.medios = vec![Fuente { id: 7, suena: true, programa: "Spotify".into(), titulo: "Una".into() }];
    foto.caratula = Some((3, Arc::from([1u8].as_slice())));
    (foto.movido, foto.lista) = (Some(0), true);
}

fn permiso(puede: bool, visto: u16, caso: Caso) -> Control {
    Control::Permiso { puede, visto, caso }
}

fn ordenes(pedidos: &[Pedido]) -> usize {
    pedidos.iter().filter(|p| matches!(p, Pedido::Mandar { .. })).count()
}

#[test]
fn sin_permiso_solo_sale_que_no_puede_y_no_se_obedece_nada() {
    let mut mesa = Mesa::nueva();
    let no = [permiso(false, 0, Caso::Espera)];
    for que in [Mira::Hoja, Mira::Barra, Mira::Nada] {
        assert_eq!(mesa.llega(Control::Mirar { que, baile: true, programa: 0 }), no);
    }
    assert_eq!(mesa.manda(1), no);
    assert!(mesa.llega(Control::Mover { n: 1, programa: 0, valor: 9 }).is_empty());
    assert!(mesa.pasan(MS(1500)).is_empty());
    assert!(mesa.fuera.abiertos.get() == 0 && mesa.fuera.pide().is_empty() && !mesa.fuera.baila.get());
    // El de otro celular no le vale a este.
    mesa.mezcla.permitir(Some(Huella([2; 32])));
    assert_eq!(mesa.mira(Mira::Hoja), [permiso(false, 0, Caso::Espera)]);
    assert_eq!(mesa.fuera.abiertos.get(), 0);
}

#[test]
fn quitarlo_a_mitad_corta_todo_en_el_momento() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    assert!(mesa.pasan(MS(100)).iter().any(|c| matches!(c, Control::Medio(Some(_)))));
    assert!(mesa.fuera.viajando.get());
    mesa.mezcla.permitir(None);
    assert_eq!(mesa.pasan(Duration::ZERO), [permiso(false, 0, Caso::Espera)]);
    assert!(mesa.fuera.cortes.get() == 1 && mesa.fuera.cerrado());
    assert_eq!(mesa.manda(1), [permiso(false, 0, Caso::Espera)]);
    assert!(mesa.pasan(MS(1500)).is_empty() && mesa.fuera.pide().is_empty());
    // Devuelto, sigue donde estaba en cuanto vuelve a mirar.
    mesa.mezcla.permitir(Some(UNO));
    assert!(mesa.mira(Mira::Hoja).contains(&permiso(true, 0, Caso::Espera)));
    assert_eq!(mesa.fuera.abiertos.get(), 2);
}

/// Se quita justo entre mirarlo y mandar: la última puerta es la de envío.
#[test]
fn el_permiso_se_mira_tambien_al_enviar() {
    let mesa = Mesa::mirando(Mira::Barra);
    mesa.fuera.sale();
    mesa.mezcla.permitir(None);
    mesa.mando.enviar(&Control::Baile([1; 6]));
    assert!(mesa.fuera.sale().is_empty());
}

#[test]
fn al_irse_la_sesion_se_van_el_hilo_y_el_permiso() {
    let mesa = Mesa::mirando(Mira::Barra);
    let (fuera, mezcla) = (mesa.fuera.clone(), mesa.mezcla.clone());
    drop(mesa);
    assert!(fuera.cerrado() && !mezcla.puede(&UNO));
}

#[test]
fn el_hilo_solo_existe_mientras_mira() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    assert_eq!(mesa.fuera.abiertos.get(), 1);
    mesa.mira(Mira::Nada);
    assert!(mesa.fuera.cerrado());
    assert!(mesa.pasan(MS(1500)).is_empty());
    // Sin noticias suyas también se acaba.
    mesa.mira(Mira::Barra);
    mesa.pasan(SILENCIO - MS(1));
    assert!(!mesa.fuera.cerrado());
    mesa.pasan(MS(1));
    assert!(mesa.fuera.cerrado());
    assert_eq!(mesa.fuera.abiertos.get(), 2);
}

#[test]
fn cada_orden_se_hace_una_vez_y_se_contesta_siempre() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    assert!(mesa.manda(5).contains(&permiso(true, 5, Caso::Espera)));
    assert!(mesa.manda(5).contains(&permiso(true, 5, Caso::Espera)));
    // Una atrasada no se hace.
    assert!(mesa.manda(4).contains(&permiso(true, 5, Caso::Espera)));
    assert_eq!(ordenes(&mesa.fuera.pide()), 1);
    mesa.fuera.ve(|f| f.orden = Some((5, true)));
    assert!(mesa.pasan(MS(10)).contains(&permiso(true, 5, Caso::Hecho)));
    assert!(mesa.manda(5).contains(&permiso(true, 5, Caso::Hecho)));
    // La respuesta de la anterior no vale para la siguiente.
    assert!(mesa.manda(6).contains(&permiso(true, 6, Caso::Espera)));
    mesa.fuera.ve(|f| f.orden = Some((6, false)));
    assert!(mesa.pasan(MS(10)).contains(&permiso(true, 6, Caso::SinRespuesta)));
    // Y si nadie contesta, dos segundos.
    mesa.manda(7);
    assert!(!mesa.pasan(MS(1990)).iter().any(|c| matches!(c, Control::Permiso { .. })));
    assert!(mesa.pasan(MS(10)).contains(&permiso(true, 7, Caso::SinRespuesta)));
    mesa.fuera.ve(|f| f.orden = Some((7, true)));
    assert!(!mesa.pasan(MS(10)).contains(&permiso(true, 7, Caso::Hecho)));
}

/// Con la PC cargada, el programa tarda en hacer caso y lo hace igual.
#[test]
fn una_orden_que_se_hace_tarde_no_se_da_por_perdida() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    mesa.manda(1);
    // Mientras, el hilo de Windows también la puede empezar.
    let limite = mesa.fuera.pide().iter().find_map(|p| match p {
        Pedido::Mandar { limite, .. } => Some(*limite),
        _ => None,
    });
    assert_eq!(limite, Some(mesa.ahora + MS(2000)));
    assert!(!mesa.pasan(MS(1500)).iter().any(|c| matches!(c, Control::Permiso { .. })));
    mesa.fuera.ve(|f| f.orden = Some((1, true)));
    assert!(mesa.pasan(MS(10)).contains(&permiso(true, 1, Caso::Hecho)));
}

/// Con la PC llena, el hilo de Windows encuentra en la cola el primer «Siguiente»
/// y el que el celular ya deja tocar pasado un segundo: se salta una sola canción.
#[test]
fn dos_siguientes_en_la_cola_saltan_una_sola() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let siguiente = |n| Control::Mandar { n, programa: 7, orden: Orden::Siguiente };
    let mut cola = Vec::new();
    let mut se_hacen = |mesa: &Mesa| {
        cola.extend(mesa.fuera.pide());
        let empieza = |p: &Pedido| match *p {
            Pedido::Mandar { n, limite, .. } => {
                se_empieza(&mesa.mando.memoria, n, limite, mesa.ahora).then_some(n)
            }
            _ => None,
        };
        cola.iter().filter_map(empieza).collect::<Vec<_>>()
    };
    mesa.llega(siguiente(1));
    mesa.pasan(MS(1200));
    assert_eq!(se_hacen(&mesa), [1], "sola, aunque sea tarde");
    mesa.llega(siguiente(2));
    assert_eq!(se_hacen(&mesa), [2]);
    // La repetida mientras no se confirma no quita a la que espera.
    mesa.llega(siguiente(1));
    mesa.llega(siguiente(2));
    assert_eq!(se_hacen(&mesa), [2]);
    mesa.pasan(MS(2000));
    assert_eq!(se_hacen(&mesa), [], "ya es tarde");
}

#[test]
fn las_ordenes_de_mas_se_ignoran_sin_confirmarse() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    for n in 1..=10 {
        assert!(mesa.manda(n).contains(&permiso(true, n, Caso::Espera)));
    }
    assert!(mesa.manda(11).contains(&permiso(true, 10, Caso::Espera)));
    assert_eq!(ordenes(&mesa.fuera.pide()), 10);
    mesa.ahora += MS(1000);
    assert!(mesa.manda(11).contains(&permiso(true, 11, Caso::Espera)));
    assert_eq!(ordenes(&mesa.fuera.pide()), 1);
}

#[test]
fn una_barra_se_mueve_a_su_ritmo_y_siempre_llega_a_la_ultima() {
    let mut mesa = Mesa::mirando(Mira::Hoja);
    mesa.fuera.pide();
    let mover = |n, valor| Control::Mover { n, programa: 2, valor };
    let mut movidas = Vec::new();
    for n in 1..=8 {
        mesa.llega(mover(n, n as u8));
        movidas.extend(mesa.fuera.pide());
        mesa.ahora += MS(50);
    }
    mesa.pasan(MS(100));
    movidas.extend(mesa.fuera.pide());
    assert!(movidas.len() <= 5, "{}", movidas.len());
    assert!(movidas.last() == Some(&Pedido::Mover { n: 8, programa: 2, valor: 8 }));
    // Repetida o atrasada no se vuelve a mover, pero se contesta.
    let otra_vez = mesa.llega(mover(8, 1));
    assert!(otra_vez.iter().any(|c| matches!(c, Control::Volumenes { .. })));
    mesa.llega(mover(3, 1));
    mesa.pasan(MS(500));
    assert!(mesa.fuera.pide().is_empty());
    // Sin la hoja abierta no hay barras.
    mesa.mira(Mira::Barra);
    mesa.fuera.pide();
    mesa.llega(mover(9, 1));
    mesa.pasan(MS(500));
    assert!(mesa.fuera.pide().is_empty());
}

#[test]
fn solo_sale_lo_que_mira_si_cambio_y_cada_segundo() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let medio = |c: &Control| matches!(c, Control::Medio(_));
    let primero = mesa.pasan(MS(1));
    assert!(primero.len() == 1 && medio(&primero[0]), "la barra no cuenta los demás ni los volúmenes");
    assert!(mesa.pasan(MS(300)).is_empty());
    mesa.fuera.ve(|f| f.sonando.as_mut().unwrap().medio.suena = false);
    assert!(mesa.pasan(MS(10)).iter().all(medio));
    assert_eq!(mesa.mira(Mira::Barra), [permiso(true, 0, Caso::Espera)]);
    assert_eq!(mesa.pasan(MS(700)).len(), 1);
    assert_eq!(mesa.mira(Mira::Hoja).len(), 3);
    mesa.fuera.ve(|f| f.sonando = None);
    assert_eq!(mesa.pasan(MS(10)), [Control::Medio(None)]);
}

#[test]
fn mientras_no_se_ha_mirado_no_se_dice_que_no_hay_nada() {
    let mut mesa = Mesa::nueva();
    mesa.mezcla.permitir(Some(UNO));
    mesa.mira(Mira::Hoja);
    assert!(mesa.pasan(MS(200)).is_empty());
}

#[test]
fn la_posicion_se_calcula_al_mandar() {
    let ahora = Instant::now();
    let medio = Medio { suena: true, va: 1_000, dura: 5_000, ..Medio::default() };
    let suena = Sonando { medio: medio.clone(), marca: Some(ahora) };
    assert_eq!(suena.ahora(ahora + MS(1_500)).va, 2_500);
    assert_eq!(suena.ahora(ahora + MS(60_000)).va, 5_000);
    let pausada = Sonando { medio: Medio { suena: false, ..medio.clone() }, marca: Some(ahora) };
    assert_eq!(pausada.ahora(ahora + MS(1_500)).va, 1_000);
    let sin_dura = Sonando { medio: Medio { dura: 0, ..medio }, marca: Some(ahora) };
    assert_eq!(sin_dura.ahora(ahora + MS(60_000)).va, 61_000);
}

#[test]
fn la_caratula_viaja_una_vez_y_otra_si_vuelve_a_mirar() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let van = mesa.fuera.caratulas.clone();
    for _ in 0..4 {
        mesa.pasan(MS(500));
        mesa.mira(Mira::Barra);
    }
    assert_eq!(*van.borrow(), [3]);
    // Cambia la canción a medias: se corta, y la misma imagen se manda entera.
    mesa.fuera.ve(|f| f.caratula = None);
    mesa.pasan(MS(10));
    assert_eq!(mesa.fuera.cortes.get(), 1);
    mesa.fuera.ve(cancion);
    mesa.pasan(MS(10));
    assert_eq!(*van.borrow(), [3, 3]);
    // La que ya llegó entera no se repite.
    mesa.fuera.viajando.set(false);
    mesa.fuera.ve(|f| f.caratula = None);
    mesa.pasan(MS(10));
    mesa.fuera.ve(cancion);
    mesa.pasan(MS(10));
    assert_eq!(*van.borrow(), [3, 3]);
    mesa.mira(Mira::Nada);
    mesa.ahora += ENTRE_APERTURAS;
    mesa.mira(Mira::Barra);
    mesa.fuera.ve(cancion);
    mesa.pasan(MS(10));
    assert_eq!(*van.borrow(), [3, 3, 3]);
}

#[test]
fn el_numero_de_la_caratula_cambia_solo_con_la_imagen_y_nunca_es_cero() {
    let mut memoria = Memoria::default();
    assert_eq!([b"a", b"a", b"b"].map(|i| memoria.numero_de(i)), [1, 1, 2]);
    memoria.caratula.0 = u16::MAX;
    assert_eq!(memoria.numero_de(b"c"), 1);
}

#[test]
fn baila_solo_si_lo_pide_y_no_oye_ya_la_pc() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    let baila = |mesa: &mut Mesa| {
        mesa.ahora += ENTRE_APERTURAS;
        mesa.llega(Control::Mirar { que: Mira::Barra, baile: true, programa: 0 });
        mesa.fuera.baila.get()
    };
    mesa.fuera.oyo.set(true);
    mesa.fuera.ve(|f| f.suena = true);
    mesa.pasan(MS(10));
    assert!(!mesa.fuera.baila.get(), "no lo pidió");
    assert!(baila(&mut mesa));
    // Dos segundos sin sonido lo cierran; vuelve cuando algo suena.
    mesa.fuera.ve(|f| f.suena = false);
    mesa.fuera.sin_sonido.set(MS(1_999));
    assert!(baila(&mut mesa));
    mesa.fuera.sin_sonido.set(MS(2_000));
    assert!(!baila(&mut mesa));
    mesa.fuera.sin_sonido.set(Duration::ZERO);
    assert!(!baila(&mut mesa));
    mesa.fuera.ve(|f| f.suena = true);
    assert!(baila(&mut mesa));
    // Con el sonido de la PC en el celular, lo mide él.
    mesa.mezcla.fijar_parlante(true);
    assert!(!baila(&mut mesa));
    mesa.mezcla.fijar_parlante(false);
    assert!(baila(&mut mesa));
    // Lo que toca el celular en la PC tampoco es de la PC: ni se mide ni se mira.
    mesa.mezcla.fijar_llega_musica(true);
    mesa.fuera.pide();
    assert!(!baila(&mut mesa));
    assert!(mesa.fuera.pide().iter().all(|p| matches!(p, Pedido::Mirar { medir: false, .. })));
    mesa.mezcla.fijar_llega_musica(false);
    assert!(baila(&mut mesa));
    mesa.mezcla.permitir(None);
    assert!(!baila(&mut mesa));
}

#[test]
fn una_captura_que_no_oyo_nada_espera_antes_de_volver() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    mesa.llega(Control::Mirar { que: Mira::Barra, baile: true, programa: 0 });
    mesa.fuera.ve(|f| f.suena = true);
    // Diez segundos con algo sonando que la captura no oye.
    let mut abierta = mesa.ahora;
    for _ in 0..100 {
        let antes = mesa.fuera.capturas.get();
        mesa.ahora += MS(100);
        mesa.llega(Control::Mirar { que: Mira::Barra, baile: true, programa: 0 });
        if mesa.fuera.capturas.get() != antes {
            abierta = mesa.ahora;
        }
        mesa.fuera.sin_sonido.set(mesa.ahora - abierta);
    }
    assert_eq!(mesa.fuera.capturas.get(), 2);
}

/// Un celular que alterna sin parar no abre uno cada vez, y no se pierde lo
/// último que pidió.
#[test]
fn alternar_lo_que_mira_no_abre_un_hilo_cada_vez() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    for _ in 0..100 {
        mesa.mira(Mira::Nada);
        mesa.mira(Mira::Barra);
    }
    assert_eq!(mesa.fuera.abiertos.get(), 1);
    // Lo último, a los 500 ms y sin que vuelva a pedirlo.
    mesa.llega(Control::Mirar { que: Mira::Hoja, baile: false, programa: 4 });
    mesa.fuera.pide();
    mesa.pasan(ENTRE_APERTURAS - MS(1));
    assert_eq!(mesa.fuera.abiertos.get(), 1);
    // Una orden de mientras no se confirma: el celular la repite y entonces sale.
    assert!(mesa.manda(1).contains(&permiso(true, 0, Caso::Espera)));
    mesa.pasan(MS(1));
    assert_eq!(mesa.fuera.abiertos.get(), 2);
    assert!(mesa.fuera.pide() == [Pedido::Mirar { hoja: true, programa: 4, medir: false }]);
    assert!(mesa.manda(1).contains(&permiso(true, 1, Caso::Espera)));
    assert_eq!(ordenes(&mesa.fuera.pide()), 1);
}

#[test]
fn alternar_el_baile_no_abre_una_captura_cada_vez() {
    let mut mesa = Mesa::mirando(Mira::Barra);
    mesa.fuera.oyo.set(true);
    mesa.fuera.ve(|f| f.suena = true);
    let baile = |mesa: &mut Mesa, baile| mesa.llega(Control::Mirar { que: Mira::Barra, baile, programa: 0 });
    for _ in 0..100 {
        baile(&mut mesa, false);
        baile(&mut mesa, true);
    }
    assert_eq!(mesa.fuera.capturas.get(), 1);
    mesa.pasan(ENTRE_APERTURAS);
    assert!(mesa.fuera.capturas.get() == 2 && mesa.fuera.baila.get());
}

/// Si Windows no los deja acabar, como mucho uno viejo y uno nuevo, también
/// contando los de la sesión anterior.
#[test]
fn lo_que_no_acaba_no_se_acumula() {
    let mut mesa = Mesa::mirando(Mira::Nada);
    mesa.fuera.lento.set(true);
    let alternar = |mesa: &mut Mesa| {
        for _ in 0..20 {
            mesa.ahora += ENTRE_APERTURAS;
            mesa.mira(Mira::Nada);
            mesa.llega(Control::Mirar { que: Mira::Barra, baile: true, programa: 0 });
            mesa.fuera.ve(|f| f.suena = true);
            mesa.pasan(MS(1));
        }
    };
    alternar(&mut mesa);
    assert_eq!((mesa.fuera.abiertos.get(), mesa.fuera.capturas.get()), (2, 2));
    mesa.mando = Mando::nuevo(mesa.fuera.clone(), mesa.mezcla.clone(), UNO);
    mesa.mezcla.permitir(Some(UNO));
    alternar(&mut mesa);
    assert_eq!((mesa.fuera.abiertos.get(), mesa.fuera.capturas.get()), (2, 2));
    // En cuanto acaban, vuelve a abrirse.
    mesa.fuera.acabando.borrow_mut().clear();
    mesa.pasan(ENTRE_APERTURAS);
    assert_eq!(mesa.fuera.abiertos.get(), 3);
}

#[test]
fn se_controla_el_elegido_y_si_se_cierra_el_de_windows() {
    assert_eq!(escoger(&[1, 2], Some(1), 0), Some(1));
    assert_eq!(escoger(&[1, 2], Some(1), 2), Some(2));
    assert_eq!(escoger(&[1], Some(1), 2), Some(1));
    assert_eq!(escoger(&[1], None, 2), None);
}

#[test]
fn el_nombre_se_lee_y_nunca_es_una_ruta_ni_un_numero() {
    for (id, nombre) in [
        ("Spotify.exe", Some("Spotify")),
        ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", Some("Spotify")),
        ("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", Some("ZuneMusic")),
        ("Autor.Reproductor_abc123!App", Some("Reproductor")),
        ("C:\\Program Files\\foobar2000\\foobar2000.exe", Some("foobar2000")),
        ("Chrome", Some("Chrome")),
        ("308046B0AF4A39CB", None),
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", None),
        ("", None),
    ] {
        assert_eq!(legible(id).as_deref(), nombre, "{id}");
    }
}

fn sesion(id: &str, clave: &str, volumen: f32) -> Sesion {
    Sesion {
        id: id.into(),
        clave: clave.into(),
        guarda: clave.into(),
        nombre: clave.to_uppercase(),
        raiz: 1,
        sonando: true,
        volumen,
        mudo: false,
        nivel: 0.0,
    }
}

#[test]
fn las_barras_ensenan_lo_que_suena_y_no_lo_que_bajo_rustwaves() {
    let (mut barras, mut memoria, ahora) = (Barras::default(), Memoria::default(), Instant::now());
    let nadie = BTreeSet::new();
    let mut sesiones = vec![sesion("1", "juego", 0.5), sesion("2", "chat", 0.8), sesion("3", "chat", 0.2)];
    let lista = barras.leer(&sesiones, &nadie, &mut memoria, ahora);
    let vistas: Vec<_> = lista.iter().map(|p| (p.nombre.as_str(), p.volumen.valor, p.en_celular)).collect();
    assert_eq!(vistas, [("CHAT", 80, false), ("JUEGO", 50, false)]);
    let juego = lista[1].id;
    assert_eq!(memoria.clave_de_barra(juego).as_deref(), Some("juego"));
    // Bajado por RustWaves: enseña lo que tenía y no se mueve.
    sesiones[0].volumen = crate::porapp::BAJO;
    let lista = barras.leer(&sesiones, &nadie, &mut memoria, ahora);
    assert!(lista[1].en_celular && lista[1].volumen.valor == 50 && lista[1].id == juego);
    // A cero por la persona sigue ahí, para volver a subirlo.
    sesiones[0].volumen = 0.0;
    let lista = barras.leer(&sesiones, &nadie, &mut memoria, ahora);
    assert!(!lista[1].en_celular && lista[1].volumen.valor == 0);
    sesiones[0].sonando = false;
    assert_eq!(barras.leer(&sesiones, &nadie, &mut memoria, ahora + RECIENTE).len(), 2);
    assert_eq!(barras.leer(&sesiones, &nadie, &mut memoria, ahora + RECIENTE + MS(1)).len(), 1);
}

#[test]
fn no_se_mueve_un_programa_que_se_oye_en_el_celular() {
    let nadie = BTreeSet::new();
    let mut sesiones = vec![sesion("1", "chat", 0.8), sesion("2", "chat", 0.2), sesion("3", "juego", 0.5)];
    assert_eq!(movibles(&sesiones, &nadie, "chat"), ["1", "2"]);
    assert!(movibles(&sesiones, &nadie, "otro").is_empty());
    // Elegido en «Por app», aunque aún no se haya bajado.
    assert!(movibles(&sesiones, &BTreeSet::from(["chat".to_string()]), "chat").is_empty());
    sesiones[1].volumen = crate::porapp::BAJO;
    assert!(movibles(&sesiones, &nadie, "chat").is_empty());
    assert_eq!(movibles(&sesiones, &nadie, "juego"), ["3"]);
}

/// Un mezclador que tarda en dar la lista, como el de Windows con muchos
/// programas. Avisa al empezar a darla y al mover cada una.
struct Lento {
    sesiones: Mutex<Vec<Sesion>>,
    tarda: Duration,
    empieza: std::sync::mpsc::Sender<()>,
    al_mover: Box<dyn Fn() + Send + Sync>,
}

impl Mezclador for Lento {
    fn sesiones(&self) -> Vec<Sesion> {
        self.empieza.send(()).unwrap();
        std::thread::sleep(self.tarda);
        cerrojo(&self.sesiones).clone()
    }

    fn poner_volumen(&self, id: &str, volumen: f32) -> bool {
        cerrojo(&self.sesiones).iter_mut().filter(|s| s.id == id).for_each(|s| s.volumen = volumen);
        (self.al_mover)();
        true
    }

    fn quitar_silencio(&self, id: &str) {
        cerrojo(&self.sesiones).iter_mut().filter(|s| s.id == id).for_each(|s| s.mudo = false);
    }

    fn nivel(&self, _id: &str) -> f32 {
        0.0
    }
}

impl Lento {
    /// Con dos sesiones de un programa y una de otro, todas en silencio.
    fn nuevo(tarda: Duration, al_mover: impl Fn() + Send + Sync + 'static) -> (Lento, std::sync::mpsc::Receiver<()>) {
        let (empieza, empezo) = std::sync::mpsc::channel();
        let mut todas = vec![sesion("1", "chat", 0.8), sesion("2", "chat", 0.2), sesion("3", "juego", 0.5)];
        todas.iter_mut().for_each(|s| s.mudo = true);
        (Lento { sesiones: Mutex::new(todas), tarda, empieza, al_mover: Box::new(al_mover) }, empezo)
    }

    fn quedan(&self) -> Vec<(f32, bool)> {
        cerrojo(&self.sesiones).iter().map(|s| (s.volumen, s.mudo)).collect()
    }
}

#[test]
fn mover_un_programa_no_hace_esperar_a_nadie() {
    let mezcla = Mezcla::nueva(Duration::ZERO);
    mezcla.permitir(Some(UNO));
    let (lento, empezo) = Lento::nuevo(MS(300), || ());
    let espera = std::thread::scope(|s| {
        s.spawn(|| mover_programa(&lento, &mezcla, &UNO, "chat", 50));
        empezo.recv().unwrap();
        // Lo que hace la tarea que recibe la voz con cada paquete, y la ventana.
        let desde = Instant::now();
        assert!(mezcla.puede(&UNO));
        mezcla.permitir(Some(UNO));
        desde.elapsed()
    });
    assert!(espera < MS(100), "{espera:?}");
    assert_eq!(lento.quedan(), [(0.5, false), (0.5, false), (0.5, true)]);
}

#[test]
fn al_quitar_el_permiso_a_mitad_ya_no_se_mueve_nada_mas() {
    let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
    mezcla.permitir(Some(UNO));
    // Mientras busca.
    let (lento, empezo) = Lento::nuevo(MS(100), || ());
    let antes = lento.quedan();
    std::thread::scope(|s| {
        s.spawn(|| mover_programa(&lento, &mezcla, &UNO, "chat", 50));
        empezo.recv().unwrap();
        mezcla.permitir(None);
    });
    assert_eq!(lento.quedan(), antes);
    // Entre una sesión y la siguiente: quitarlo espera a la que se está moviendo.
    mezcla.permitir(Some(UNO));
    let (a, quitar) = std::sync::mpsc::channel();
    let (lento, _empezo) = Lento::nuevo(Duration::ZERO, move || {
        let _ = a.send(());
        std::thread::sleep(MS(50));
    });
    let al_volver = std::thread::scope(|s| {
        s.spawn(|| mover_programa(&lento, &mezcla, &UNO, "chat", 50));
        quitar.recv().unwrap();
        mezcla.permitir(None);
        lento.quedan()
    });
    assert_eq!(al_volver, lento.quedan(), "se movió después de quitarlo");
}

/// Una ventana ajena que no acaba, ni al leerla ni al tocarla, hasta que otro
/// pueda mirar el permiso: es lo que hace la tarea que recibe la voz.
#[test]
fn saltar_en_una_ventana_lenta_no_hace_esperar_a_nadie() {
    let mezcla = Mezcla::nueva(Duration::ZERO);
    mezcla.permitir(Some(UNO));
    let (al_leer, al_tocar) = (Cell::new(false), Cell::new(false));
    let toco = std::thread::scope(|s| {
        let otro_mira = |pudo: &Cell<bool>| {
            let (a, miro) = std::sync::mpsc::channel();
            let mezcla = &mezcla;
            s.spawn(move || a.send(mezcla.puede(&UNO)));
            // Solo se agota si el permiso está retenido.
            pudo.set(miro.recv_timeout(MS(500)) == Ok(true));
            true
        };
        saltar_en_su_ventana(&mezcla, &UNO, || otro_mira(&al_leer), |_| otro_mira(&al_tocar))
    });
    assert_eq!((toco, al_leer.get(), al_tocar.get()), (Some(true), true, true));
}

#[test]
fn sin_permiso_no_se_toca_la_ventana_aunque_se_quite_mientras_se_lee() {
    let mezcla = Mezcla::nueva(Duration::ZERO);
    mezcla.permitir(Some(UNO));
    let toques = Cell::new(0);
    let tocar = |puede: &dyn Fn() -> bool| {
        let toca = puede();
        toques.set(toques.get() + u32::from(toca));
        toca
    };
    // Si no se maneja por su ventana, no se toca: se le pide a Windows.
    assert_eq!(saltar_en_su_ventana(&mezcla, &UNO, || false, tocar), None);
    // Lo quita la ventana de RustWaves, desde su hilo.
    let toco = std::thread::scope(|s| {
        let quitarlo = || {
            let (a, quitado) = std::sync::mpsc::channel();
            let mezcla = &mezcla;
            s.spawn(move || {
                mezcla.permitir(None);
                a.send(())
            });
            // Solo se agota si el permiso está retenido.
            let _ = quitado.recv_timeout(MS(500));
            true
        };
        saltar_en_su_ventana(&mezcla, &UNO, quitarlo, tocar)
    });
    assert_eq!((toco, toques.get()), (Some(false), 0));
    mezcla.permitir(Some(UNO));
    assert_eq!(saltar_en_su_ventana(&mezcla, &UNO, || true, tocar), Some(true));
    assert_eq!(toques.get(), 1);
}

#[test]
fn mover_una_barra_quita_el_silencio_menos_a_cero() {
    let mezcla = Mezcla::nueva(Duration::ZERO);
    mezcla.permitir(Some(UNO));
    let (lento, _empezo) = Lento::nuevo(Duration::ZERO, || ());
    mover_programa(&lento, &mezcla, &UNO, "chat", 0);
    assert_eq!(lento.quedan(), [(0.0, true), (0.0, true), (0.5, true)]);
    mover_programa(&lento, &mezcla, &UNO, "chat", 30);
    assert_eq!(lento.quedan(), [(0.3, false), (0.3, false), (0.5, true)]);
}

#[test]
fn va_al_celular_lo_elegido_solo_si_se_oye_alli() {
    let mezcla = Mezcla::nueva(Duration::ZERO);
    mezcla.publicar_rutas([(4, "juego".to_string())].into());
    mezcla.elegir(true, &[4]);
    assert!(al_celular(&mezcla).is_empty());
    mezcla.fijar_parlante(true);
    assert_eq!(al_celular(&mezcla), BTreeSet::from(["juego".to_string()]));
    mezcla.fijar_por_app(false);
    assert!(al_celular(&mezcla).is_empty());
}
