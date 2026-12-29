//! Los avisos de cada versión publicada, byte a byte y escritos a mano: un
//! programa nuevo tiene que seguir leyendo y escribiendo exactamente esto. Si
//! una de estas pruebas falla, lo que está mal es el cambio, no la prueba.

use enlace::aparatos::{Aparato, Bateria, DeEstaPc, Estuche, Falta, Suspension};
use enlace::archivos::{Archivo, Oferta, Respuesta};
use enlace::estado::{
    App, CAP_BATERIAS, CAP_ENVIAR, CAP_MEJORAS, CAP_MI_MUSICA, CAP_VOLUMEN, Clase, Escucha, Mensaje, Mic, Modo, Pedido,
};
use enlace::voz::Voz;

/// La voz de fábrica, igual desde la 0.1.0.
const FABRICA: [u8; 4] = [0x02, 0x81, 0x32, 0xCA];

fn comprobar(bytes: &[u8], esperado: Mensaje) {
    assert_eq!(Mensaje::leer(bytes).as_ref(), Some(&esperado), "no se lee {bytes:?}");
    assert_eq!(esperado.codificar(), bytes, "no se escribe igual: {esperado:?}");
}

#[test]
fn los_avisos_de_la_0_1_0() {
    let callado = [&[2, 0, 0, 0, 0, 0, 0][..], &FABRICA, b"Pixel"].concat();
    comprobar(&callado, Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Pixel".into() });

    let pide = [&[2, 0, 1, 0, 7, 0, 2][..], &FABRICA].concat();
    let pedido = Pedido { n: 7, campos: 2, voz: Voz::default() };
    comprobar(&pide, Mensaje::Celular { mic: Mic::Encendido, pedido: Some(pedido), nombre: String::new() });

    let pc = [&[2, 1, 1, 3, 1, 1, 0][..], &FABRICA].concat();
    let voz = Some(Voz::default());
    let esperado = Mensaje::Pc { modo: Modo::Silenciado, senal: 3, escucha: Escucha::Apps, visto: 256, voz };
    comprobar(&pc, esperado);
}

/// La 0.2.0 y la 0.3.0 solo suman con qué micrófono se escucha.
#[test]
fn los_avisos_de_la_0_2_0_y_la_0_3_0() {
    let bytes = [&[2, 2, 2, 1][..], b"Buds"].concat();
    comprobar(&bytes, Mensaje::Microfono { clase: Clase::Bluetooth, respaldo: true, nombre: "Buds".into() });
}

#[test]
fn los_avisos_de_la_0_4_0() {
    comprobar(&[2, 3, 0, 5, 1], Mensaje::Oir { n: 5, quiere: true });
    comprobar(&[2, 4, 1, 0, 5], Mensaje::Parlante { suena: true, visto: 5 });
    comprobar(&[2, 5, 0, 6, 0], Mensaje::Callar { n: 6, quiere: false });
    comprobar(&[2, 6, 1, 0, 6], Mensaje::Altavoces { solo_celular: true, visto: 6 });
    let apps = [&[2, 7, 0, 8, 1, 1, 0, 9, 1, 5][..], b"Opera"].concat();
    let lista = vec![App { id: 9, elegida: true, nombre: "Opera".into() }];
    comprobar(&apps, Mensaje::Apps { visto: 8, por_app: true, apps: lista });
    comprobar(&[2, 8, 0, 10, 1, 2, 0, 9, 1, 0], Mensaje::Elegir { n: 10, por_app: true, ids: vec![9, 256] });
}

/// Celular → PC: el «Recibe» de antes de las teclas de volumen, y el de ahora,
/// que empieza igual.
#[test]
fn el_recibe_sin_volumen_y_con_el() {
    comprobar(&[2, 10, 1, 0, 7], Mensaje::Recibe { sonando: true, parar: 7, volumen: None });
    comprobar(&[2, 10, 1, 0, 7, 85, 0, 9], Mensaje::Recibe { sonando: true, parar: 7, volumen: Some((85, 9)) });
    comprobar(&[2, 12, 0, 9, 85], Mensaje::Volumen { n: 9, valor: 85 });
    assert_eq!(CAP_VOLUMEN, 8);
}

/// La 0.6.1: limpiar la voz y acercarla. Sin nada puesto, el aviso de la PC es
/// el de la 0.1.0; con algo, gana un byte al final.
#[test]
fn los_avisos_de_la_0_6_1() {
    let voz = Voz { limpiar: true, lejos: true, ..Voz::default() };
    let pide = [&[2, 21, 0, 7, 0x18, 0][..], &FABRICA, &[3]].concat();
    comprobar(&pide, Mensaje::Mejorar(Pedido { n: 7, campos: 0x1800, voz }));
    let pc = [&[2, 1, 0, 3, 1, 0, 7][..], &FABRICA, &[3]].concat();
    comprobar(&pc, Mensaje::Pc { modo: Modo::Vivo, senal: 3, escucha: Escucha::Apps, visto: 7, voz: Some(voz) });
    assert_eq!(CAP_MEJORAS, 32);
}

/// La 0.6.4: las baterías, en los dos sentidos, y lo que la PC cuenta de sí.
#[test]
fn los_avisos_de_la_0_6_4() {
    comprobar(&[2, 22, 0], Mensaje::Baterias(Vec::new()));
    // El celular, que lleno estará en 258 min; unos audífonos con su estuche
    // cargando; un reloj de hace 3 h, con el tiempo estimado; y uno que no dice su carga.
    let bytes = [
        &[2, 22, 4][..],
        &[0, 81, 1, 1, 2, 255, 0, 0, 0],
        &[1, 9, 4, 0, 0, 100, 0, 0, 4],
        b"Buds",
        &[6, 86, 3, 0, 15, 255, 0, 180, 4],
        b"Fit3",
        &[2, 255, 0, 0, 0, 255, 0, 0, 0],
    ]
    .concat();
    let propia = Bateria {
        aparato: Aparato::Equipo,
        carga: Some(81),
        cargando: true,
        falta: Some(Falta { minutos: 258, estimado: false }),
        estuche: None,
        hace: 0,
        nombre: String::new(),
    };
    let buds = Bateria {
        aparato: Aparato::Audifonos,
        carga: Some(9),
        cargando: false,
        falta: None,
        estuche: Some(Estuche { carga: 100, cargando: true }),
        hace: 0,
        nombre: "Buds".into(),
    };
    let reloj = Bateria {
        aparato: Aparato::Reloj,
        carga: Some(86),
        cargando: true,
        falta: Some(Falta { minutos: 15, estimado: true }),
        estuche: None,
        hace: 180,
        nombre: "Fit3".into(),
    };
    let mouse = Bateria { aparato: Aparato::Mouse, carga: None, ..Bateria::propia(0, false) };
    comprobar(&bytes, Mensaje::Baterias(vec![propia, buds, reloj, mouse]));

    let bytes = [&[2, 23, 0, 0, 1, 2, 0, 0, 3, 72, 0, 0, 0, 7, 5][..], b"SALA1", &[1, 192, 168, 0, 240]].concat();
    let suspension = Some(Suspension { duro: 840, hace: 7 });
    let direcciones = vec![[192, 168, 0, 240].into()];
    comprobar(&bytes, Mensaje::DeEstaPc(DeEstaPc { encendida: 258, suspension, nombre: "SALA1".into(), direcciones }));
    // Ni se suspendió ni se puede preguntar por su nombre.
    let bytes = [&[2, 23, 0, 0, 0, 9][..], &[0; 4], &[255; 4], &[0, 0]].concat();
    let sola = DeEstaPc { encendida: 9, suspension: None, nombre: String::new(), direcciones: Vec::new() };
    comprobar(&bytes, Mensaje::DeEstaPc(sola));
    assert_eq!((CAP_MI_MUSICA, CAP_BATERIAS), (64, 128));
}

/// La 0.7.0: lo que se ofrece por el canal de un envío y lo que se contesta.
#[test]
fn las_ofertas_y_las_respuestas_de_la_0_7_0() {
    let archivo = |nombre: &str, tamano| Archivo { nombre: nombre.into(), tamano };
    let lista = [&[2][..], &[0, 0, 0, 0, 0, 0, 1, 2, 9], b"Playa.jpg", &[0, 0, 0, 0, 0, 0, 0, 0, 5], b"a.txt"].concat();
    for (clase, cuerpo, oferta) in [
        (1, &lista[..], Oferta::Archivos(vec![archivo("Playa.jpg", 258), archivo("a.txt", 0)])),
        (2, &[1, 0xC3, 0xB1, b'u'], Oferta::Texto { texto: "ñu".into(), privado: true }),
        (3, b"\0https://a.pe/", Oferta::Enlace("https://a.pe/".into())),
    ] {
        let bytes = [&[clase, 0, 0, 0, cuerpo.len() as u8][..], cuerpo].concat();
        assert_eq!(oferta.codificar(), Some(bytes), "{oferta:?}");
        assert!(Oferta::leer(clase, cuerpo) == Some(oferta));
    }

    // El código, el dato (8) y un bit por archivo aceptado (16).
    let mut acepta = [0; 25];
    (acepta[21], acepta[24]) = (8, 5);
    let mut pausa = [0; 25];
    (pausa[0], pausa[7], pausa[8]) = (6, 2, 88);
    for (bytes, respuesta) in [(acepta, Respuesta::Acepta(1 << 27 | 0b101)), (pausa, Respuesta::EnPausa(600))] {
        assert_eq!(respuesta.codificar(), bytes);
        assert_eq!(Respuesta::leer(&bytes), Some(respuesta));
    }
    for (codigo, respuesta) in [
        (1, Respuesta::Recibido),
        (2, Respuesta::Rechazado),
        (3, Respuesta::NadieContesto),
        (4, Respuesta::Ocupado),
        (5, Respuesta::NoRecibo),
        (7, Respuesta::SinEspacio(0)),
        (8, Respuesta::NoALaVista),
        (9, Respuesta::NoValida),
        (10, Respuesta::NoEntiendo),
    ] {
        assert_eq!(respuesta.codificar()[0], codigo);
    }
    assert_eq!(CAP_ENVIAR, 256);
}
