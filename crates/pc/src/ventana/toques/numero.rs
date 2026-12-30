//! El número al emparejar, tocado en la ventana entera.

use enlace::envios::Fase;
use enlace::sesion::{INTENTOS, NoEntro, PLAZO_NUMERO, Quiere};

use super::enviar::{envio, pegar};
use super::*;
use crate::motor::FalloCodigo;
use crate::plataforma::Copiado;

fn quien(n: u32, nombre: &str) -> Quiere {
    Quiere { n, nombre: nombre.into(), vence: Instant::now() + PLAZO_NUMERO, quedan: INTENTOS }
}

/// Lo que se ve cuando alguien lee el código.
fn leido(v: &mut Vista) {
    sin_emparejar(v);
    (v.invitacion, v.pregunta) = (None, Some(quien(1, "Galaxy S26 Ultra")));
}

/// El código nuevo, con por qué no entró el de antes.
fn no_entro(por: NoEntro) -> impl Fn(&mut Vista) {
    move |v| {
        sin_emparejar(v);
        v.no_entro = Some(por);
    }
}

fn preguntando() -> Mesa {
    let (mut mesa, _) = Mesa::con(leido);
    mesa.asentar();
    mesa
}

fn escribir(mesa: &mut Mesa, que: &str) {
    for c in que.chars() {
        mesa.cuadro(vec![Event::Text(c.into())]);
    }
}

/// Lo que hay en las casillas, de izquierda a derecha.
fn puestas(mesa: &mut Mesa) -> String {
    mesa.escrito().into_iter().filter(|(que, caja)| que.len() == 1 && caja.height() > 18.0).map(|(que, _)| que).collect()
}

/// Los números que salieron, y nada más.
fn numeros(mesa: &Mesa) -> Vec<(u32, String)> {
    let uno = |orden| match orden {
        Orden::Numero(n, cifras) => (n, String::from_utf8(cifras.to_vec()).unwrap()),
        _ => panic!("salió otra cosa"),
    };
    mesa.mandado().into_iter().map(uno).collect()
}

fn solo(mesa: &Mesa, cual: fn(&Orden) -> bool) -> bool {
    matches!(mesa.mandado().as_slice(), [orden] if cual(orden))
}

fn no_es_mio(orden: &Orden) -> bool {
    matches!(orden, Orden::NoEsMio(1))
}

fn falla(mesa: &mut Mesa, quedan: u8) {
    mesa.vista.borrow_mut().pregunta.as_mut().expect("hay pregunta").quedan = quedan;
    mesa.cuadro(Vec::new());
}

/// Los textos de la maqueta, letra por letra.
#[test]
fn cada_estado_dice_lo_de_la_maqueta_en_los_dos_idiomas() {
    let dicen = |cambiar: &dyn Fn(&mut Vista), quedan: Option<u8>, es: &[&str], en: &[&str]| {
        for (idioma, dice) in [(Idioma::Es, es), (Idioma::En, en)] {
            let (mut mesa, _) = Mesa::con(|v| cambiar(v));
            mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
            mesa.asentar();
            if let Some(quedan) = quedan {
                falla(&mut mesa, quedan);
            }
            // Con la PC ocupada, dibujar todo esto puede tardar más de un segundo.
            let sin_prisa = |t: &str| {
                let reloj = |p| if ("0:50"..="0:59").contains(&p) { "0:59" } else { p };
                t.split(' ').map(reloj).collect::<Vec<_>>().join(" ")
            };
            let escrito: Vec<String> = mesa.escrito().iter().map(|(t, _)| sin_prisa(t)).collect();
            for que in dice {
                assert!(escrito.iter().any(|t| t == que), "falta «{que}»: {escrito:?}");
            }
        }
    };
    dicen(
        &sin_emparejar,
        None,
        &["Se hace una sola vez.", "Escribe aquí el número", "Lo verás en el celular al leer el código."],
        &["You only do this once.", "Type the number here", "You'll see it on the phone when it scans the code."],
    );
    dicen(
        &leido,
        None,
        &[
            "Galaxy S26 Ultra",
            "quiere unirse a esta PC",
            "Quedan 0:59",
            "Escribe el número",
            "Está ahora en la pantalla de ese celular.",
            "¿Tu celular no muestra ningún número?",
            "Entonces otra persona leyó el código. Pulsa «No es mi celular» y no entrará.",
            "No es mi celular",
        ],
        &[
            "Galaxy S26 Ultra",
            "wants to join this PC",
            "0:59 left",
            "Type the number",
            "It's on that phone's screen right now.",
            "Your phone isn't showing a number?",
            "Then someone else scanned the code. Press “Not my phone” and it won't get in.",
            "Not my phone",
        ],
    );
    let [dos, uno] = [
        ["Ese número no es. Te quedan 2 intentos.", "That's not the number. 2 tries left."],
        ["Ese número no es. Te queda 1 intento.", "That's not the number. 1 try left."],
    ];
    dicen(&leido, Some(2), &dos[..1], &dos[1..]);
    dicen(&leido, Some(1), &uno[..1], &uno[1..]);
    for (por, dice) in [
        (NoEntro::NoEsMio, ["No entró nadie. Este código es nuevo.", "Nobody got in. This is a new code."]),
        (NoEntro::SeFue, ["No entró nadie. Este código es nuevo.", "Nobody got in. This is a new code."]),
        (NoEntro::Tres, [
            "Tres números equivocados: no entró. Este código es nuevo.",
            "Three wrong numbers, so that phone wasn't paired. This is a new code.",
        ]),
        (NoEntro::Tiempo, [
            "Se acabó el tiempo y no entró. Este código es nuevo.",
            "Time ran out, so that phone wasn't paired. This is a new code.",
        ]),
        (NoEntro::Anterior, [
            "Ese celular tiene un RustWaves anterior. Actualízalo y lee este código nuevo.",
            "That phone has an older RustWaves. Update it and scan this new code.",
        ]),
    ] {
        dicen(&no_entro(por), None, &dice[..1], &dice[1..]);
    }
}

/// Pasa por cada estado del número con la letra y el idioma que ya tenga la mesa, a
/// tamaño normal y a 150 %, y devuelve lo que se monte o se salga.
pub(super) fn mirar_estados(mesa: &mut Mesa, donde: &str) -> Vec<String> {
    let mut fallos = Vec::new();
    for zoom in [1.0, 1.5] {
        mesa.ctx.set_zoom_factor(zoom);
        for nombre in ["Pixel 8", "Celular de Ana María con nombre largo WW"] {
            for (escrito, quedan) in [("", INTENTOS), ("48", INTENTOS), ("", 2), ("", 1)] {
                let mut v = mesa.vista.borrow_mut();
                leido(&mut v);
                (v.no_entro, v.pregunta) = (None, Some(quien(1, nombre)));
                drop(v);
                mesa.asentar();
                escribir(mesa, escrito);
                falla(mesa, quedan);
                fallos.extend(montados(mesa, &format!("{donde}, x{zoom} número «{escrito}» {quedan}")));
            }
        }
        for por in [NoEntro::NoEsMio, NoEntro::Tres, NoEntro::Tiempo, NoEntro::Anterior] {
            for otros in [Vec::new(), vec![Huella([1; 32])]] {
                let mut v = mesa.vista.borrow_mut();
                no_entro(por)(&mut v);
                (v.pregunta, v.conocidos) = (None, otros);
                drop(v);
                mesa.asentar();
                fallos.extend(montados(mesa, &format!("{donde}, x{zoom} {por:?}")));
            }
        }
    }
    fallos
}

/// Los sitios de la maqueta, desde la esquina de la ventana.
#[test]
fn la_pagina_va_donde_la_maqueta() {
    let mut mesa = preguntando();
    escribir(&mut mesa, "4");
    let entrada = mesa.entrada(Vec::new());
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
    salida.textures_delta.clear();
    let cajas: Vec<Rect> =
        salida.shapes.iter().filter_map(|c| if let Shape::Rect(r) = &c.shape { Some(r.rect) } else { None }).collect();
    let casilla = |i: f32| Rect::from_min_size(pos2(336.0 + 26.0 + 76.0 * i, 56.0 + 80.0), vec2(64.0, 80.0));
    let cuadro = Rect::from_min_size(pos2(8.0 + 120.0, 56.0 + 88.0), vec2(80.0, 80.0));
    let boton = Rect::from_min_size(pos2(336.0 + 26.0, 56.0 + 391.0), vec2(148.0, 34.0));
    for caja in [casilla(0.0), casilla(1.0), casilla(2.0), casilla(3.0), cuadro, boton] {
        assert!(cajas.iter().any(|c| (c.min - caja.min).length() < 0.1 && (c.max - caja.max).length() < 0.1), "{caja:?}");
    }
    // Con el aviso de dos renglones, los pasos bajan 16; con el de uno, nada.
    let alto = |cambiar: &dyn Fn(&mut Vista)| {
        let (mut mesa, _) = Mesa::con(|v| cambiar(v));
        mesa.asentar();
        caja_de(&mut mesa, "Red lista").center().y
    };
    let hoy = alto(&sin_emparejar);
    assert!((alto(&no_entro(NoEntro::NoEsMio)) - hoy).abs() < 0.1);
    assert!((alto(&no_entro(NoEntro::Anterior)) - hoy - 16.0).abs() < 0.1);
}

#[test]
fn con_la_cuarta_cifra_se_manda_y_no_se_admiten_mas_hasta_que_falla() {
    let mut mesa = preguntando();
    // Una letra no cuenta.
    escribir(&mut mesa, "4x8 2");
    assert_eq!(puestas(&mut mesa), "482");
    assert!(mesa.mandado().is_empty());
    mesa.tecla(Key::Backspace);
    escribir(&mut mesa, "0");
    assert_eq!(puestas(&mut mesa), "480");
    escribir(&mut mesa, "1");
    assert_eq!(numeros(&mesa), [(1, "4801".into())]);
    // Con las cuatro, ni una quinta, ni Borrar, ni pegar.
    escribir(&mut mesa, "9");
    mesa.tecla(Key::Backspace);
    mesa.cuadro(vec![Event::Paste("1234".into())]);
    assert_eq!(puestas(&mut mesa), "4801");
    assert!(mesa.mandado().is_empty());
    // No era: se vacían y se dice, hasta que se empieza otro.
    falla(&mut mesa, 2);
    assert!(puestas(&mut mesa).is_empty() && mesa.se_lee("Te quedan 2 intentos"));
    escribir(&mut mesa, "0");
    assert!(!mesa.se_lee("Te quedan 2 intentos"));
    // De un golpe, las que caben.
    mesa.cuadro(vec![Event::Text("42179".into())]);
    assert_eq!(numeros(&mesa), [(1, "0421".into())], "con el cero delante");
}

#[test]
fn pegar_pone_cuatro_cifras_justas() {
    fn texto(que: &str) -> Copiado {
        Copiado::Texto { texto: que.into(), privado: false }
    }
    let leer: [fn() -> Copiado; 5] =
        [|| texto(" 48 21\r\n"), || texto("48213"), || texto("482"), || texto("48a1"), || Copiado::Nada];
    for (leer, sale) in leer.into_iter().zip([Some("4821"), None, None, None, None]) {
        let mut mesa = preguntando();
        // Lo que ya hubiera se cambia por lo pegado.
        escribir(&mut mesa, "7");
        pegar(&mut mesa, leer);
        let espera: Vec<(u32, String)> = sale.map(|s| (1, s.into())).into_iter().collect();
        assert_eq!(numeros(&mesa), espera);
        assert_eq!(puestas(&mut mesa), sale.unwrap_or("7"));
    }
}

/// Con una página o una caja encima, pegar y teclear no van a las casillas.
#[test]
fn con_ajustes_o_una_caja_encima_las_casillas_no_toman_nada() {
    let toma = |mesa: &mut Mesa| {
        escribir(mesa, "4");
        pegar(mesa, || panic!("aquí no se lee"));
        !puestas(mesa).is_empty()
    };
    let mut mesa = preguntando();
    mesa.tocar(TUERCA.0, TUERCA.1);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
    assert!(!toma(&mut mesa));
    // Escape sube, y no contesta en ese mismo cuadro.
    mesa.tecla(Key::Escape);
    mesa.asentar();
    assert!(mesa.arriba().is_none() && mesa.se_lee("Escribe el número"));
    assert!(mesa.mandado().is_empty(), "la pregunta sigue");

    let (mut mesa, huella) = Mesa::con(leido);
    let mut llega = envio(huella, false, Fase::Preguntando);
    llega.para_contestar = Some(Duration::from_secs(40));
    mesa.vista.borrow_mut().envio.envio = Some(llega);
    mesa.asentar();
    assert!(!toma(&mut mesa));
    mesa.tecla(Key::Escape);
    assert!(!mesa.mandado().iter().any(no_es_mio), "ese Escape es de la caja");
    // Cerrada, se escribe.
    mesa.vista.borrow_mut().envio.envio = None;
    mesa.asentar();
    escribir(&mut mesa, "4");
    assert_eq!(puestas(&mut mesa), "4");
}

#[test]
fn no_es_mi_celular_y_escape_dicen_que_no_y_ni_intro_ni_espacio_contestan() {
    for (idioma, boton) in [(Idioma::Es, "No es mi celular"), (Idioma::En, "Not my phone")] {
        let mut mesa = preguntando();
        mesa.ventana.ajustes = Ajustes::de_fabrica(idioma);
        mesa.tocar_texto(boton);
        assert!(solo(&mesa, no_es_mio), "{idioma:?}");
    }
    let mut mesa = preguntando();
    mesa.tecla(Key::Escape);
    assert!(solo(&mesa, no_es_mio));

    // Con el teclado puesto antes en otro botón, tampoco.
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    mesa.tabular_hasta("cerrar");
    leido(&mut mesa.vista.borrow_mut());
    mesa.cuadro(Vec::new());
    mesa.tecla(Key::Enter);
    mesa.cuadro(vec![Event::Text(" ".into())]);
    mesa.tecla(Key::Space);
    assert!(mesa.mandado().is_empty() && !mesa.pidio(&ViewportCommand::Close));
    assert!(mesa.ctx.memory(|m| m.focused()).is_none());
}

/// La pregunta llega con la persona en otra página: el Escape que iba a cerrarla, o un
/// toque donde ahora está el botón, no rechazan al celular. Las cifras sí entran.
#[test]
fn lo_que_iba_para_la_pagina_de_antes_no_dice_que_no() {
    let en_ajustes = || {
        let (mut mesa, _) = Mesa::con(sin_emparejar);
        mesa.tocar(TUERCA.0, TUERCA.1);
        assert!(mesa.arriba().is_some());
        leido(&mut mesa.vista.borrow_mut());
        mesa
    };
    let mut mesa = en_ajustes();
    mesa.tecla(Key::Escape);
    assert!(mesa.arriba().is_none() && mesa.mandado().is_empty(), "Escape");
    escribir(&mut mesa, "4");
    assert_eq!(puestas(&mut mesa), "4");
    let boton = {
        let mut otra = preguntando();
        caja_de(&mut otra, "No es mi celular").center()
    };
    let mut mesa = en_ajustes();
    mesa.tocar(boton.x, boton.y);
    assert!(mesa.arriba().is_none() && mesa.mandado().is_empty(), "un toque");
    // Pasado un momento ya valen.
    mesa.asentar();
    mesa.tecla(Key::Escape);
    assert!(solo(&mesa, no_es_mio));
}

/// Está en otra página cuando alguien lee el código: se va a la suya una vez.
#[test]
fn la_pregunta_trae_a_su_pagina_una_sola_vez() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    mesa.tocar_texto("¿No conecta?");
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada), Pagina::Ajustes(Hoja::Atajo)]);
    mesa.ventana.eligiendo = Some((atajo::Cual::Silencio, hoja_atajo::Eligiendo::Esperando { libre: true }));
    leido(&mut mesa.vista.borrow_mut());
    mesa.asentar();
    assert!(mesa.arriba().is_none() && mesa.ventana.eligiendo.is_none() && !mesa.ventana.no_conecta);
    assert!(mesa.se_lee("Escribe el número") && mesa.se_lee("2 Emparejar"), "con su barra de momentos");
    // Desde ahí se va y se vuelve, y lo escrito sigue.
    escribir(&mut mesa, "48");
    mesa.tocar(TUERCA.0, TUERCA.1);
    falla(&mut mesa, INTENTOS);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
    mesa.tocar_texto_de_la_barra("Volver");
    assert_eq!(puestas(&mut mesa), "48");
    assert!(mesa.mandado().is_empty(), "nada la anula");
    // Otra pregunta trae otra vez, y empieza vacía; también si se cuenta desde uno.
    for otra in [quien(2, "Otro"), quien(2, "De otra red")] {
        mesa.mirar(&[Pagina::Guia]);
        mesa.vista.borrow_mut().pregunta = Some(otra);
        mesa.asentar();
        assert!(mesa.arriba().is_none() && puestas(&mut mesa).is_empty());
        escribir(&mut mesa, "4");
    }
}

/// Con una app anterior no hay pregunta, pero hay que decirlo.
#[test]
fn una_app_anterior_se_dice_tambien_desde_el_cable() {
    let mut mesa = en_el_cable(true, |_| {});
    pasa_la_espera_del_codigo(&mut mesa);
    assert!(solo(&mesa, |o| matches!(o, Orden::Invitar)));
    no_entro(NoEntro::Anterior)(&mut mesa.vista.borrow_mut());
    mesa.asentar();
    assert!(mesa.arriba().is_none() && mesa.se_lee("Ese celular tiene un RustWaves anterior."));
    assert!(mesa.mandado().is_empty(), "el código nuevo sigue sirviendo");
    // Una vez: de ahí se puede ir a otra página.
    mesa.tocar(TUERCA.0, TUERCA.1);
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
}

#[test]
fn desde_el_cable_se_pregunta_y_al_acertar_se_vuelve_ahi() {
    let del_cable = || {
        let mut mesa = en_el_cable(true, |_| {});
        pasa_la_espera_del_codigo(&mut mesa);
        mesa.vista.borrow_mut().pregunta = Some(quien(1, "Uno"));
        mesa.asentar();
        assert!(mesa.arriba().is_none() && mesa.se_lee("Escribe el número"));
        assert!(solo(&mesa, |o| matches!(o, Orden::Invitar)), "ir a la pregunta no la anula");
        mesa
    };
    let mut mesa = del_cable();
    let mut v = mesa.vista.borrow_mut();
    (v.pregunta, v.recien, v.conexion) = (None, true, Conexion::Conectado);
    drop(v);
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Cable));
    assert!(mesa.se_lee("Conectado por cable") && mesa.mandado().is_empty());
    mesa.tocar_texto_de_la_barra("Volver");
    assert_eq!(mesa.arriba(), Some(Pagina::Conecta), "con las de debajo");

    // Con otro final se queda con su aviso, y emparejar después abre la guía.
    let mut mesa = del_cable();
    let mut v = mesa.vista.borrow_mut();
    (v.pregunta, v.no_entro) = (None, Some(NoEntro::Tiempo));
    v.invitacion = Some(("rustwaves1:prueba".into(), Instant::now() + crate::motor::VIGENCIA_QR));
    drop(v);
    mesa.asentar();
    assert!(mesa.arriba().is_none() && mesa.se_lee("Se acabó el tiempo y no entró."));
    let mut v = mesa.vista.borrow_mut();
    (v.no_entro, v.invitacion, v.recien, v.conexion) = (None, None, true, Conexion::Conectado);
    drop(v);
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Guia));
}

#[test]
fn el_aviso_de_no_entro_dura_lo_que_el_codigo_nuevo() {
    let (mut mesa, _) = Mesa::con(no_entro(NoEntro::NoEsMio));
    assert!(mesa.se_lee("No entró nadie.") && !mesa.se_lee("Se hace una sola vez."));
    mesa.vista.borrow_mut().invitacion = Some(("rustwaves1:prueba".into(), Instant::now()));
    assert!(!mesa.se_lee("No entró nadie.") && mesa.se_lee("Se hace una sola vez."));
    // Mientras se crea el nuevo, sigue siendo la misma página.
    mesa.vista.borrow_mut().invitacion = None;
    assert!(!mesa.se_lee("No entró nadie.") && mesa.se_lee("Empareja tu celular"));
    mesa.vista.borrow_mut().codigo_fallido = Some(FalloCodigo::Crear);
    assert!(!mesa.se_lee("No entró nadie."), "no hay ninguno nuevo");
}

#[test]
fn esconder_anula_y_al_volver_sale_un_codigo_nuevo() {
    let abrir = |mesa: &mut Mesa, reloj: &RelojFalso| {
        reloj.pedidos.borrow_mut().push(Evento::Abrir);
        mesa.cuadro(Vec::new());
    };
    // El último, mientras se crea el código que sigue a uno que no entró.
    let creando = |v: &mut Vista| {
        no_entro(NoEntro::Tiempo)(v);
        v.invitacion = None;
    };
    for estado in [sin_emparejar as fn(&mut Vista), leido, creando] {
        let (mut mesa, reloj) = Mesa::con_reloj(estado);
        mesa.cerrar();
        assert!(mesa.ventana.escondida && solo(&mesa, |o| matches!(o, Orden::Entendido)));
        let mut v = mesa.vista.borrow_mut();
        (v.pregunta, v.invitacion, v.no_entro) = (None, None, None);
        drop(v);
        abrir(&mut mesa, &reloj);
        assert!(solo(&mesa, |o| matches!(o, Orden::Invitar)));
        // Enseñarla otra vez, ya a la vista, no crea otro.
        abrir(&mut mesa, &reloj);
        assert!(mesa.mandado().is_empty());
    }
    // Acertó justo antes: ya está emparejado.
    let (mut mesa, reloj) = Mesa::con_reloj(leido);
    mesa.cerrar();
    mesa.mandado();
    (mesa.vista.borrow_mut().pregunta, mesa.vista.borrow_mut().recien) = (None, true);
    abrir(&mut mesa, &reloj);
    assert!(mesa.mandado().is_empty());
}

/// El código que pidió «Conectar por cable» vuelve a su página, y al dejarla se anula.
#[test]
fn al_volver_a_la_pagina_del_cable_el_codigo_sigue_siendo_suyo() {
    let mut mesa = en_el_cable(true, |_| {});
    let reloj = RelojFalso::default();
    reloj.puesto.set(true);
    mesa.ventana.reloj = Some(Box::new(reloj.clone()));
    pasa_la_espera_del_codigo(&mut mesa);
    let codigo = || Some(("rustwaves1:prueba".into(), Instant::now() + crate::motor::VIGENCIA_QR));
    mesa.vista.borrow_mut().invitacion = codigo();
    mesa.asentar();
    mesa.mandado();
    mesa.cerrar();
    assert!(solo(&mesa, |o| matches!(o, Orden::Entendido)), "una sola vez");
    mesa.vista.borrow_mut().invitacion = None;
    reloj.pedidos.borrow_mut().push(Evento::Abrir);
    mesa.cuadro(Vec::new());
    assert!(solo(&mesa, |o| matches!(o, Orden::Invitar)));
    mesa.vista.borrow_mut().invitacion = codigo();
    mesa.asentar();
    assert_eq!(mesa.arriba(), Some(Pagina::Cable));
    mesa.tecla(Key::Escape);
    mesa.asentar();
    assert!(solo(&mesa, |o| matches!(o, Orden::Entendido)));
}

/// Un cuadro por segundo, el del reloj; con dos cifras puestas, igual.
#[test]
fn mientras_se_espera_solo_se_mueve_el_reloj() {
    let mut mesa = preguntando();
    for que in ["", "48"] {
        escribir(&mut mesa, que);
        let falta = mesa.proximo_cuadro();
        assert!(falta >= Duration::from_millis(990) && falta <= Duration::from_secs(1), "{falta:?}");
    }
    // Vencido y sin noticias del motor, ninguno.
    mesa.vista.borrow_mut().pregunta.as_mut().unwrap().vence = Instant::now();
    assert!(mesa.proximo_cuadro() > Duration::from_secs(60));
}

/// Del código a las casillas, 0,2 s; con las animaciones apagadas, nada.
#[test]
fn las_casillas_aparecen_en_dos_decimas() {
    let (mut mesa, _) = Mesa::con(sin_emparejar);
    leido(&mut mesa.vista.borrow_mut());
    let mut mueve = Vec::new();
    for _ in 0..6 {
        let entrada = mesa.entrada(Vec::new());
        let ventana = &mut mesa.ventana;
        let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
        salida.textures_delta.clear();
        mueve.push(salida.viewport_output[&ViewportId::ROOT].repaint_delay.is_zero());
    }
    // A 0,05 s por cuadro.
    let espera = if crate::plataforma::animaciones() { [true, true, true, true] } else { [false; 4] };
    assert_eq!(mueve[..4], espera, "{mueve:?}");
    assert!(!mueve[5], "{mueve:?}");
}

/// Dónde está el cursor, si se ve.
fn cursor(mesa: &mut Mesa) -> Option<f32> {
    let entrada = mesa.entrada(Vec::new());
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(entrada, |ui| ventana.dibujar(ui));
    salida.textures_delta.clear();
    salida.shapes.iter().find_map(|c| match &c.shape {
        Shape::Rect(r) if (r.rect.size() - vec2(2.0, 32.0)).length() < 0.1 => Some(r.rect.center().x),
        _ => None,
    })
}

/// Con la pregunta recién llegada el cursor ya está, y va delante de lo escrito.
#[test]
fn el_cursor_se_ve_desde_el_principio() {
    let (mut mesa, _) = Mesa::con(leido);
    let primero = cursor(&mut mesa).expect("no se ve el cursor");
    escribir(&mut mesa, "4");
    let segundo = cursor(&mut mesa).expect("no se ve el cursor");
    assert!((segundo - primero - 76.0).abs() < 0.1, "{primero} {segundo}");
}
