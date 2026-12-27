//! Lo que el envío del celular decide sin Android: huecos, cola, volumen y la
//! app que no se deja copiar.

use std::time::Duration;

use bytes::Bytes;
use rustwaves::envio::{Cola, LIBRE, TOPE, seq_tras, tecla, vigilar, volumen, volumen_pedido};

#[test]
fn un_hueco_salta_la_cuenta() {
    let tras = |ms| seq_tras(10, Duration::from_millis(ms));
    // Un frenazo que cabe en el búfer de la grabadora no perdió nada.
    assert_eq!((tras(10), tras(250)), (10, 10));
    assert_eq!(tras(260), 35);
    assert_eq!(tras(800), 89);
    // La cuenta da la vuelta, como en las tramas.
    assert_eq!(seq_tras(u32::MAX, Duration::from_millis(300)), 28);
}

#[test]
fn la_cola_no_tapa_la_voz() {
    let mut cola = Cola::default();
    for n in 0..TOPE as u8 + 10 {
        cola.meter(Bytes::from(vec![n]));
    }
    assert_eq!(LIBRE, 6 * 1024);
    assert_eq!(cola.sacar(LIBRE - 1), None);
    // Cayeron las diez más viejas; el resto sale en orden.
    for n in 10..TOPE as u8 + 10 {
        assert_eq!(cola.sacar(LIBRE), Some(Bytes::from(vec![n])));
    }
    assert_eq!(cola.sacar(LIBRE), None);
    cola.meter(Bytes::from_static(b"a"));
    cola.vaciar();
    assert_eq!(cola.sacar(LIBRE), None);
}

/// (anotado, salida anotada, actual, salida, quiero) y lo que hay que hacer si
/// las teclas son del celular y si mueven la PC.
#[test]
fn el_volumen_solo_se_toca_donde_se_silencio() {
    let casos = [
        // Sin nota: se silencia; si ya estaba en 0, no se toca más. Con las
        // teclas para la PC se anota también el 0: una puede subirlo.
        ((-1, 0, 5, 1, true), 1, 1),
        ((-1, 0, 0, 1, true), 3, 1),
        // La persona lo subió en la misma salida: es suyo, o es una tecla.
        ((5, 1, 3, 1, true), 3, 4),
        ((5, 1, 3, 1, false), 3, 2),
        // En el 1 en que quedó, al volver unos audífonos sin silencio.
        ((5, 1, 1, 1, true), 3, 4),
        ((5, 1, 1, 1, false), 2, 2),
        // Sigue en silencio donde se dejó.
        ((5, 1, 0, 1, true), 0, 0),
        ((0, 1, 0, 1, true), 0, 0),
        // Otra salida que sigue en silencio (se quitaron los audífonos): se queda
        // así y sus teclas pasan a ser de la PC. Si suena, nada.
        ((5, 1, 0, 2, true), 0, 6),
        ((5, 1, 7, 2, true), 0, 0),
        ((5, 1, 0, 2, false), 0, 0),
        // Al parar, se devuelve.
        ((5, 1, 0, 1, false), 2, 2),
        ((0, 1, 0, 1, false), 2, 2),
        // «No tocar más», y parar sin nada anotado.
        ((-2, 1, 5, 1, true), 0, 0),
        ((-2, 1, 0, 1, false), 0, 0),
        ((-1, 0, 5, 1, false), 0, 0),
    ];
    for (caso @ (anotado, salida_anotada, actual, salida, quiero), suyas, de_la_pc) in casos {
        for (teclas, hacer) in [(false, suyas), (true, de_la_pc)] {
            let hace = volumen(anotado, salida_anotada, actual, salida, quiero, teclas, false);
            assert_eq!(hace, hacer, "{caso:?}, teclas: {teclas}");
        }
    }
}

/// La persona ya lo tenía en silencio, y Android no dice con qué volumen: ni se
/// anota ni se toca, solo se espera a la primera tecla.
#[test]
fn el_silencio_de_la_persona_no_se_toca() {
    assert_eq!(volumen(-1, 0, 0, ALTAVOZ, true, true, true), 5);
    // Con las teclas del celular o sin silenciar, como siempre.
    assert_eq!(volumen(-1, 0, 0, ALTAVOZ, true, false, true), 3);
    assert_eq!(volumen(-1, 0, 0, ALTAVOZ, false, true, true), 0);
    for (actual, salida, quiero, teclas, hacer) in [
        (0, ALTAVOZ, true, true, 0),
        // Al parar o al desmarcar la casilla queda como estaba.
        (0, ALTAVOZ, false, true, 0),
        (7, ALTAVOZ, false, true, 0),
        (7, ALTAVOZ, true, false, 0),
        // Suena sin que se atendiera el aviso: se calla otra vez.
        (7, ALTAVOZ, true, true, 4),
        (7, BUDS, true, true, 0),
        (0, BUDS, true, true, 6),
        (0, BUDS, false, true, 0),
        (0, BUDS, true, false, 0),
    ] {
        let hace = volumen(-3, ALTAVOZ, actual, salida, quiero, teclas, actual == 0);
        assert_eq!(hace, hacer, "actual: {actual}, salida: {salida}, quiero: {quiero}, teclas: {teclas}");
    }
}

/// Con el reposo sin saber (-1): 3 es anotar el volumen que dice el aviso.
#[test]
fn la_primera_tecla_dice_el_volumen_que_tenia() {
    let sin_aviso = (-1, -1);
    assert_eq!(atiende(-1, 8, (7, 8), ALTAVOZ, HACE_RATO), (3, 1));
    // El aviso del silencio llegó antes y ya se calló.
    assert_eq!(atiende(-1, 0, (7, 8), ALTAVOZ, HACE_RATO), (3, 1));
    assert_eq!(atiende(-1, 0, (7, 6), ALTAVOZ, HACE_RATO), (3, -1));
    // Mantenida: cuenta hasta donde subió.
    assert_eq!(atiende(-1, 10, (7, 8), ALTAVOZ, HACE_RATO), (3, 3));
    // Quitar el silencio desde el panel no es una tecla: solo se calla.
    assert_eq!(atiende(-1, 7, sin_aviso, ALTAVOZ, HACE_RATO), (1, 0));
    assert_eq!(atiende(-1, 0, sin_aviso, ALTAVOZ, HACE_RATO), (0, 0));
    assert_eq!(atiende(-1, 8, (7, 8), BUDS, HACE_RATO), (0, 0));
    // Una salida recién vuelta trae su volumen, que no es una tecla.
    assert_eq!(atiende(-1, 8, (7, 8), ALTAVOZ, 999), (1, 0));
    assert_eq!(atiende(-1, 0, (7, 8), ALTAVOZ, 999), (0, 0));
}

const ALTAVOZ: i32 = 2;
const BUDS: i32 = 8;
const HACE_RATO: i64 = 60_000;

/// Lo que se hace (0 nada, 1 callar y bajar esos pasos, 2 volver a poner el
/// reposo, 3 anotar) y los pasos para la PC.
fn atiende(reposo: i32, actual: i32, aviso: (i32, i32), salida: i32, desde_ms: i64) -> (i32, i32) {
    let dicho = tecla(reposo, actual, aviso.0, aviso.1, salida, ALTAVOZ, desde_ms);
    (dicho & 3, dicho >> 2)
}

#[test]
fn que_es_una_tecla_y_que_no() {
    let sin_aviso = (-1, -1);
    // Subir quita el silencio; varias de golpe se cuentan todas.
    assert_eq!(atiende(1, 2, (1, 2), ALTAVOZ, HACE_RATO), (1, 1));
    assert_eq!(atiende(1, 9, sin_aviso, ALTAVOZ, HACE_RATO), (1, 8));
    // Bajar deja el silencio: solo se ve en el aviso.
    assert_eq!(atiende(1, 0, (1, 0), ALTAVOZ, HACE_RATO), (2, -1));
    // Quitar el silencio desde el panel no es subir: se vuelve a callar.
    assert_eq!(atiende(1, 1, sin_aviso, ALTAVOZ, HACE_RATO), (1, 0));
    // Lo que se hizo aquí para callar y volver al reposo.
    for propio in [(6, 5), (2, 1), (0, 1), sin_aviso] {
        assert_eq!(atiende(1, 0, propio, ALTAVOZ, HACE_RATO), (0, 0), "{propio:?}");
    }
    // Un 0 que no viene del reposo no es una tecla, pero hay que volver a él.
    assert_eq!(atiende(1, 0, (6, 0), ALTAVOZ, HACE_RATO), (2, 0));
    // Lo de otra salida es suyo.
    for (actual, aviso) in [(7, (6, 7)), (0, (1, 0)), (1, sin_aviso)] {
        assert_eq!(atiende(1, actual, aviso, BUDS, HACE_RATO), (0, 0));
    }
    // Al volver una salida trae su volumen: se calla, y nada más.
    assert_eq!(atiende(1, 7, (1, 7), ALTAVOZ, 999), (1, 0));
    assert_eq!(atiende(1, 0, (1, 0), ALTAVOZ, 999), (2, 0));
    assert_eq!(atiende(1, 7, (1, 7), ALTAVOZ, 1_000), (1, 6));
    // Donde no se puede callar en 1, el reposo es 0: subir cuenta, bajar no se ve.
    assert_eq!(atiende(0, 1, (0, 1), ALTAVOZ, HACE_RATO), (1, 1));
    assert_eq!(atiende(0, 0, (1, 0), ALTAVOZ, HACE_RATO), (0, 0));
}

/// Un celular con sus reglas: cada salida con su volumen, un silencio para
/// todas, y un aviso por cada cambio.
struct Celular {
    altavoz: i32,
    mudo: bool,
    avisos: Vec<(i32, i32)>,
}

impl Celular {
    fn poner(&mut self, volumen: i32) {
        if volumen != self.altavoz {
            self.avisos.push((self.altavoz, volumen));
        }
        (self.altavoz, self.mudo) = (volumen, volumen == 0);
    }

    fn subir(&mut self) {
        self.poner((self.altavoz + 1).min(15));
    }

    /// Bajar no quita el silencio.
    fn bajar(&mut self) {
        let mudo = self.mudo;
        self.poner((self.altavoz - 1).max(0));
        self.mudo |= mudo;
    }

    /// Atiende los avisos como `Envio.kt`; devuelve los pasos para la PC.
    fn atender(&mut self) -> i32 {
        let mut pasos = 0;
        while !self.avisos.is_empty() {
            let (antes, ahora) = self.avisos.remove(0);
            let actual = if self.mudo { 0 } else { self.altavoz };
            let dicho = tecla(1, actual, antes, ahora, ALTAVOZ, ALTAVOZ, HACE_RATO);
            pasos += dicho >> 2;
            match dicho & 3 {
                1 => {
                    self.mudo = true;
                    (1..actual).for_each(|_| self.bajar());
                }
                2 => {
                    self.poner(1);
                    self.mudo = true;
                }
                _ => {}
            }
        }
        assert_eq!((self.altavoz, self.mudo), (1, true), "no volvió al reposo");
        pasos
    }
}

#[test]
fn cada_tecla_cuenta_una_vez_y_el_celular_vuelve_al_reposo() {
    let mut celular = Celular { altavoz: 1, mudo: true, avisos: Vec::new() };
    for _ in 0..40 {
        celular.subir();
        assert_eq!(celular.atender(), 1);
        celular.bajar();
        assert_eq!(celular.atender(), -1);
    }
    // Mantenida, con los avisos atrasados.
    for juntas in 1..=14 {
        (0..juntas).for_each(|_| celular.subir());
        assert_eq!(celular.atender(), juntas);
    }
}

/// El celular se congela un momento y las teclas llegan juntas: Android 14 o
/// más entrega solo el último aviso. Cuenta lo que quedó, en cualquier orden, y
/// también si el reloj del envío mira antes que el aviso.
#[test]
fn las_teclas_de_un_celular_congelado_cuentan_lo_que_quedo() {
    for n in 0..2u32.pow(8) {
        for mira_antes in [false, true] {
            let mut celular = Celular { altavoz: 1, mudo: true, avisos: Vec::new() };
            (0..8).for_each(|i| if n >> i & 1 == 1 { celular.subir() } else { celular.bajar() });
            let quedo = celular.altavoz - 1;
            celular.avisos.drain(..celular.avisos.len() - 1);
            if mira_antes && !celular.mudo {
                celular.avisos.insert(0, (-1, -1));
            }
            assert_eq!(celular.atender(), quedo, "{n:08b}, mira antes: {mira_antes}");
        }
    }
}

#[test]
fn cinco_puntos_por_paso_entre_0_y_100() {
    assert_eq!((volumen_pedido(80, 1), volumen_pedido(80, -1), volumen_pedido(80, 3)), (85, 75, 95));
    // La barra de la PC deja números sueltos.
    assert_eq!((volumen_pedido(98, 1), volumen_pedido(3, -1)), (100, 0));
    assert_eq!((volumen_pedido(100, 1), volumen_pedido(0, -1)), (100, 0));
    assert_eq!((volumen_pedido(50, i32::MAX), volumen_pedido(50, i32::MIN)), (100, 0));
}

const QUE_SUENE: i32 = 1 << 9;
const NO_DEJA: i32 = 1 << 10;

/// Lo que se copia en cada vuelta.
const NADA: i32 = 0;
const CEROS: i32 = 1;
const SONIDO: i32 = 3;

/// Unas vueltas iguales, enviando todo; devuelve cómo queda y en cuáles está
/// `bit`.
fn vueltas(mut estado: i32, cuantas: u32, oido: i32, hay_medios: bool, callado: bool, bit: i32) -> (i32, Vec<u32>) {
    let mut en = Vec::new();
    for v in 1..=cuantas {
        estado = vigilar(estado, oido, hay_medios, callado, true);
        if estado & bit != 0 {
            en.push(v);
        }
    }
    (estado, en)
}

#[test]
fn sin_silenciar_se_avisa_a_los_tres_segundos_y_sin_medios_nunca() {
    let (estado, en) = vueltas(0, 14, CEROS, true, false, NO_DEJA);
    assert_eq!(en, [12, 13, 14]);
    assert_eq!(estado & QUE_SUENE, 0);
    // Una cuenta larga no se desborda ni se apaga sola.
    let (estado, en) = vueltas(estado, 600, CEROS, true, false, NO_DEJA);
    assert_eq!(en.len(), 600);
    // Vuelve el sonido y el aviso se apaga.
    assert_eq!(vigilar(estado, SONIDO, true, false, true) & NO_DEJA, 0);
    // Ceros sin nada sonando (pausa): nunca, y sin muestras tampoco.
    for oido in [CEROS, NADA] {
        let (_, en) = vueltas(0, 600, oido, oido == NADA, true, NO_DEJA | QUE_SUENE);
        assert_eq!(en, []);
    }
}

/// Lo que se leyó justo al silenciar pudo sonar antes: no comprueba la copia.
#[test]
fn lo_oido_justo_tras_silenciar_no_comprueba_nada() {
    for (en_silencio, devuelve) in [(2, true), (3, false)] {
        let (estado, _) = vueltas(0, en_silencio, SONIDO, true, true, QUE_SUENE);
        let (estado, en) = vueltas(estado, 8, CEROS, true, true, QUE_SUENE);
        assert_eq!(en, if devuelve { vec![8] } else { vec![] });
        // Devuelto el volumen, tres segundos más de ceros: la app no deja copiar.
        let (_, en) = vueltas(estado, 12, CEROS, true, false, NO_DEJA);
        assert_eq!(en.first(), Some(if devuelve { &12 } else { &4 }));
        // Si la persona pide silenciar otra vez, no se le lleva la contraria.
        let (_, en) = vueltas(estado & !QUE_SUENE, 20, CEROS, true, true, QUE_SUENE);
        assert_eq!(en, []);
    }
}

/// Un envío entero, con las vueltas de `Envio.kt` y el volumen de verdad.
/// `guion`: un carácter por segundo; `S`, sonido; `0`, una app sonando en
/// ceros; `-`, nada. `depende`: con el volumen en 0 la copia sale muda, y lo
/// último de antes aún llega en las dos vueltas siguientes. Devuelve si el
/// celular acaba callado: lo mismo si las teclas mueven la PC que si no.
fn acaba_callado(guion: &str, depende: bool, todo: bool) -> bool {
    let callado = con_teclas(guion, depende, todo, false);
    assert_eq!(con_teclas(guion, depende, todo, true), callado, "{guion}");
    callado
}

fn con_teclas(guion: &str, depende: bool, todo: bool, teclas: bool) -> bool {
    let (mut estado, mut anotado, mut real, mut desde_que_calla) = (0, -1, 6, 0);
    let ajustar = |estado: i32, anotado: &mut i32, real: &mut i32| match volumen(
        *anotado,
        2,
        *real,
        2,
        estado & QUE_SUENE == 0,
        teclas,
        false,
    ) {
        1 => (*anotado, *real) = (*real, 0),
        2 => (*real, *anotado) = (*anotado, -1),
        3 => *anotado = -2,
        _ => {}
    };
    ajustar(estado, &mut anotado, &mut real);
    for momento in guion.chars().flat_map(|c| [c; 4]) {
        desde_que_calla = if real == 0 { desde_que_calla + 1 } else { 0 };
        let llega = momento == 'S' && !(depende && desde_que_calla > 2);
        let oido = if llega { SONIDO } else { CEROS };
        estado = vigilar(estado, oido, momento != '-', anotado >= 0 && real == 0, todo);
        ajustar(estado, &mut anotado, &mut real);
    }
    real == 0
}

/// Lo que empieza en ceros devuelve el volumen, pero al llegar el sonido el
/// celular calla y ya no vuelve a sonar.
#[test]
fn un_segundo_silencio_no_deja_sonando_el_celular() {
    for guion in ["--000SSSSSSSS", "--000S000SSSSSSSS", "--000SS000SSSSSSSS"] {
        assert!(acaba_callado(guion, false, true), "{guion}");
    }
    // Y con cualquier orden de ocho segundos que acabe sonando.
    for n in 0..3u32.pow(8) {
        let guion: String = (0..8).map(|i| ['-', '0', 'S'][(n / 3u32.pow(i) % 3) as usize]).collect();
        assert!(acaba_callado(&format!("{guion}SS"), false, true), "{guion}");
    }
}

/// Si la copia sale muda con el volumen en 0, el celular acaba sonando: si no,
/// no se oiría en ningún lado.
#[test]
fn si_la_copia_depende_del_volumen_se_devuelve() {
    for n in 0..3u32.pow(6) {
        let guion: String = (0..6).map(|i| ['-', '0', 'S'][(n / 3u32.pow(i) % 3) as usize]).collect();
        assert!(!acaba_callado(&format!("{guion}SSSSSSSS"), true, true), "{guion}");
    }
    // Con apps elegidas el volumen no es sospechoso: lo que suena puede ser otra.
    assert!(acaba_callado("SSSSSSSS", true, false));
}
