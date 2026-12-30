//! Lo que Kotlin llama, probado sin Kotlin.

use enlace::sesion::NoEntre;
use rustwaves::puerta;

#[test]
fn un_identificador_inventado_o_cerrado_no_tumba_nada() {
    assert_eq!(puerta::estado(99), puerta::SIN_CLIENTE);
    assert!(!puerta::enviar(99, &[0; 480]));
    puerta::cerrar(99);

    let pc = format!("{} 127.0.0.1:9", enlace::identidad::Identidad::nueva().unwrap().huella());
    let id = puerta::reconectar(&puerta::identidad_nueva().unwrap(), &pc).unwrap();
    assert_eq!(puerta::estado(id), 0);
    // Sin que la PC diga nada de sí, ni sí ni no.
    assert_eq!((puerta::sabe_parlante(id), puerta::sabe_parlante(99)), (-1, -1));
    assert_eq!((puerta::version_pc(id), puerta::version_pc(99)), (String::new(), String::new()));
    assert_eq!((puerta::sabe_recibir(id), puerta::sabe_recibir(99)), (-1, -1));
    assert_eq!((puerta::recibe(id), puerta::recibe(99)), (0, 0));
    puerta::avisar_envio(id, true, "Spotify", None);
    puerta::avisar_envio(99, true, "", Some(""));
    assert!(puerta::enviar_musica(id, &[0; 960]));
    // Ni un número inventado ni una trama que no mide 10 ms.
    assert!(!puerta::enviar_musica(99, &[0; 960]));
    assert!(!puerta::enviar_musica(id, &[0; 480]));
    assert_eq!((puerta::de_pc(id), puerta::de_pc(99)), (String::new(), String::new()));
    assert_eq!(puerta::callada(99), 0);
    for n in [99, id] {
        puerta::obedece_cancion(n, "Spotify".into(), "x".into(), String::new(), -1, i64::MAX);
        puerta::obedece_aparato(n, -1, true);
        puerta::obedece_onda(n, &[], -1);
        assert!(!puerta::obedece_mide(n));
    }
    puerta::volvio_la_red(id);
    puerta::volvio_la_red(99);
    // Sin nombre no se pregunta a la red, pero el toque se cuenta igual.
    for n in [99, id] {
        assert_eq!((puerta::busqueda(n), puerta::nombre_pc(n)), (0, String::new()));
        puerta::parar_busqueda(n);
        assert_eq!(puerta::busqueda(n), 0);
        puerta::buscar(n);
        assert_eq!(puerta::busqueda(n), i32::from(n == id));
    }
    puerta::parar_busqueda(id);
    assert_eq!(puerta::busqueda(id), 0);
    puerta::buscar(id);
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while puerta::busqueda(id) != 2 {
        assert!(std::time::Instant::now() < limite, "no termina");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    puerta::parar_busqueda(id);
    assert_eq!(puerta::busqueda(id), 2, "ya había terminado");
    puerta::cerrar(id);
    assert_eq!(puerta::estado(id), puerta::SIN_CLIENTE);
    assert!(!puerta::enviar(id, &[0; 480]));
}

/// Un segundo de un tono, en tramas de 10 ms con `canales` lados iguales: la
/// última medida: las alturas de cada banda (0 a 255) y sus ritmos, en sextos
/// de vaivén por segundo.
fn medida(hz: f32, canales: usize, medir: fn(&[i16]) -> i64) -> [i64; 6] {
    let mut ultima = 0;
    for trama in 0..100 {
        let pcm: Vec<i16> = (trama * 480..(trama + 1) * 480)
            .flat_map(|i| {
                let v = (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
                std::iter::repeat_n((v * 10_000.0) as i16, canales)
            })
            .collect();
        ultima = medir(&pcm);
    }
    std::array::from_fn(|i| ultima >> (8 * i) & 255)
}

#[test]
fn la_voz_y_la_musica_dicen_en_que_banda_suenan() {
    let [graves, medios, agudos, grave, ..] = medida(100.0, 1, puerta::onda_voz);
    assert!(graves > 180 && medios < 40 && agudos < 40, "{graves} {medios} {agudos}");
    let [graves, medios, agudos, .., agudo] = medida(8_000.0, 1, puerta::onda_voz);
    assert!(agudos > 180 && graves < 40 && medios < 40, "{graves} {medios} {agudos}");
    // El agudo vibra mucho más rápido que el grave al dibujarlo.
    assert!(grave > 6 && agudo > grave * 8, "{grave} {agudo}");
    // La música viene en dos lados: leídos como uno, 800 Hz sonarían a 400 y
    // asomarían en graves.
    let [graves, medios, ..] = medida(800.0, 2, puerta::onda_pc);
    assert!(medios > 180 && graves < 40, "{graves} {medios}");
    // Sin muestras no hay altura; el ritmo se recuerda, pero la cuerda queda plana.
    assert_eq!(puerta::onda_voz(&[]) & 0x00ff_ffff, 0);
}

#[test]
fn lo_mal_formado_se_rechaza() {
    let identidad = puerta::identidad_nueva().unwrap();
    assert!(puerta::reconectar(b"basura", "nada").is_err());
    assert!(puerta::reconectar(&identidad, "nada").is_err());
    let intento = puerta::intento();
    assert_eq!(puerta::numero(intento), -1);
    let mal = puerta::emparejar(intento, &identidad, "https://ejemplo.invalid", "", "Prueba");
    assert!(matches!(mal, Err(NoEntre::Fallo(_))));
    // Un intento vale una vez, y cancelado antes de empezar no llega a la PC.
    assert!(matches!(puerta::emparejar(intento, &identidad, "", "", ""), Err(NoEntre::Cancelado)));
    let intento = puerta::intento();
    puerta::cancelar(intento);
    let huella = enlace::identidad::Identidad::nueva().unwrap().huella();
    let qr = format!("rustwaves1|127.0.0.1:9|{huella}|{}", "07".repeat(16));
    assert!(matches!(puerta::emparejar(intento, &identidad, &qr, "", ""), Err(NoEntre::Cancelado)));

    let pc = format!("{} 127.0.0.1:9", enlace::identidad::Identidad::nueva().unwrap().huella());
    let id = puerta::reconectar(&identidad, &pc).unwrap();
    assert!(!puerta::enviar(id, &[0; 100]), "una trama son 480 muestras");
    puerta::cerrar(id);
}
