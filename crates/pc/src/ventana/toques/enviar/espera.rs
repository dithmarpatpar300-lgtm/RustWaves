//! «No lo pierdas» en la ventana: soltar sin conexión, el pie y el cierre.

use super::*;
use crate::envio::EnEspera;
use crate::fichas::Fecha;

/// Desconectada, con «Uno» emparejado.
fn sin_conexion(v: &mut Vista) {
    (v.conexion, v.mic) = (Conexion::Esperando, Mic::Apagado);
    v.envio.no_se_puede = Some(NoSale::SinConexion);
}

/// Con algo que espera a «Uno».
fn que_espera(idioma: Idioma, vencido: bool) -> Mesa {
    let (mut mesa, _) = Mesa::con(|v| {
        sin_conexion(v);
        espera(v, vencido);
    });
    mesa.ventana.ajustes.idioma = idioma;
    mesa.asentar();
    mesa.mandado();
    mesa
}

fn espera(v: &mut Vista, vencido: bool) {
    let par = v.conocidos[0];
    v.envio.espera = Some(EnEspera { par, vencido, conectado: false });
    v.envio.no_se_puede = Some(if vencido { NoSale::SinConexion } else { NoSale::Ocupado });
}

/// Venció con el celular dentro, que no pudo enseñar la pregunta.
fn vencio_dentro(v: &mut Vista) {
    let par = v.conocidos[0];
    v.envio.espera = Some(EnEspera { par, vencido: true, conectado: true });
}

/// Los renglones de esperar, para `con_cualquier_letra_el_pie_cabe`.
pub(super) const CASOS: [fn(&mut Vista); 6] = [
    vencio_dentro,
    |v| espera(v, false),
    // Con otro conectado se dice el nombre: uno larguísimo, y uno sin dónde partirlo.
    |v| esperando_a(v, "Celular de la oficina del segundo piso 1"),
    |v| esperando_a(v, "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"),
    |v| espera(v, true),
    |v| {
        espera(v, false);
        v.envio.no_salio = Some(NoSale::Ocupado);
    },
];

fn esperando_a(v: &mut Vista, nombre: &str) {
    espera(v, false);
    let suya = v.fichas.get_mut(&v.conocidos[0]).expect("su ficha");
    suya.nombre = nombre.into();
    v.huella = Some(Huella([9; 32]));
}

/// Otro celular se conecta.
fn entra_otro(mesa: &Mesa) -> Huella {
    let otro = Huella([9; 32]);
    let mut v = mesa.vista.borrow_mut();
    v.conocidos.push(otro);
    v.fichas.insert(otro, Ficha { nombre: "Dos".into(), ..Ficha::default() });
    (v.huella, v.conexion) = (Some(otro), Conexion::Conectado);
    otro
}

/// Lo que se lee con eso cogido encima de la ventana.
fn arrastrando(mesa: &mut Mesa) -> Vec<String> {
    let mut encima = || {
        let mut entrada = mesa.entrada(Vec::new());
        entrada.hovered_files = vec![HoveredFile { path: Some("C:/no-esta/Informe.pdf".into()), ..Default::default() }];
        entrada
    };
    // El primer cuadro de algo que va encima solo lo mide.
    let (primero, segundo) = (encima(), encima());
    mesa.dibujar(primero);
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(segundo, |ui| ventana.dibujar(ui));
    salida.textures_delta.clear();
    let textos = salida.shapes.iter();
    textos.filter_map(|c| if let Shape::Text(t) = &c.shape { Some(t.galley.text().to_string()) } else { None }).collect()
}

/// Con la tecla de la ×, por su sitio.
fn quitar(mesa: &mut Mesa) {
    let suya = mesa.ctx.read_response(Id::unique("pie-cancelar")).expect("tiene su ×").rect.center();
    mesa.tocar(suya.x, suya.y);
}

#[test]
fn sin_conexion_se_suelta_y_se_eligen_archivos() {
    for (idioma, dice) in [
        (Idioma::Es, ["Suelta para enviar a Uno", "Informe.pdf", "No está conectado: le llegará cuando abras RustWaves en él."]),
        (Idioma::En, ["Drop to send to Uno", "Informe.pdf", "It isn't connected: it will arrive when you open RustWaves on it."]),
    ] {
        let (mut mesa, _) = Mesa::con(sin_conexion);
        mesa.ventana.ajustes.idioma = idioma;
        let escrito = arrastrando(&mut mesa);
        assert!(escrito.ends_with(&dice.map(String::from)), "{escrito:?}");
        soltar(&mut mesa, &["C:/Informe.pdf"]);
        assert_eq!(pedido(&mesa), ["archivos 1"]);
    }
    // Lo copiado no espera: dice lo de hoy.
    let (mut mesa, _) = Mesa::con(sin_conexion);
    pegar(&mut mesa, || panic!("fuera de un campo no se lee"));
    assert!(pedido(&mesa).is_empty());
    assert_eq!(pie(&mut mesa), ["Tu celular no está conectado"]);
    // Sin ninguno emparejado no hay a quién esperar.
    let (mut mesa, _) = Mesa::con(|v| {
        sin_conexion(v);
        (v.huella, v.conocidos) = (None, Vec::new());
    });
    assert!(!arrastrando(&mut mesa).iter().any(|t| t.contains("Suelta")));
    soltar(&mut mesa, &["C:/Informe.pdf"]);
    assert!(pedido(&mesa).is_empty());
    assert_eq!(pie(&mut mesa), ["Tu celular no está conectado"]);
}

/// Hasta que dice qué es, «Actualiza RustWaves» no se sabe si es verdad.
#[test]
fn recien_conectado_se_sueltan_archivos() {
    let (mut mesa, _) = Mesa::con(|v| (v.envio.no_se_puede, v.equipo) = (Some(NoSale::NoSabe), None));
    let escrito = arrastrando(&mut mesa);
    assert!(escrito.ends_with(&["Suelta para enviar a Uno", "Informe.pdf"].map(String::from)), "{escrito:?}");
    soltar(&mut mesa, &["C:/Informe.pdf"]);
    assert_eq!(pedido(&mesa), ["archivos 1"]);
    // Lo copiado no espera: dice lo de hoy.
    pegar(&mut mesa, || panic!("fuera de un campo no se lee"));
    assert!(pedido(&mesa).is_empty());
    assert_eq!(pie(&mut mesa), ["Actualiza RustWaves en tu celular"]);
}

#[test]
fn si_estuvo_conectado_no_se_dice_que_no_se_conecto() {
    for (idioma, dice) in [
        (Idioma::Es, ["RustWaves no está a la vista en tu celular", "Otra vez"]),
        (Idioma::En, ["RustWaves isn't on screen on your phone", "Try again"]),
    ] {
        let (mut mesa, _) = Mesa::con(vencio_dentro);
        mesa.ventana.ajustes.idioma = idioma;
        mesa.asentar();
        assert_eq!(pie(&mut mesa), dice);
        mesa.mandado();
        mesa.tocar_texto(dice[1]);
        assert_eq!(pedido(&mesa), ["otra espera"]);
    }
}

#[test]
#[cfg(windows)]
fn la_caja_sin_conexion_apaga_lo_copiado() {
    for (idioma, enviar, titulo, nota, archivos, copiado) in [
        (
            Idioma::Es,
            "Enviar al celular",
            "Enviar a Uno",
            "No está conectado: los archivos le llegarán cuando abras RustWaves en él.",
            "Archivos y fotos",
            "Lo copiado",
        ),
        (
            Idioma::En,
            "Send to phone",
            "Send to Uno",
            "It isn't connected: files will arrive when you open RustWaves on it.",
            "Files and photos",
            "What I copied",
        ),
    ] {
        let (mut mesa, _) = Mesa::con(sin_conexion);
        mesa.ventana.ajustes.idioma = idioma;
        mesa.tocar_texto(enviar);
        assert!(mesa.se_lee(titulo) && mesa.se_lee(nota) && !mesa.se_lee("Ctrl + V"));
        mesa.tocar_texto(copiado);
        assert!(pedido(&mesa).is_empty() && mesa.se_lee(titulo), "ni pide ni la cierra");
        for _ in 0..12 {
            mesa.tecla(Key::Tab);
            assert!(!mesa.enfocado("caja-escoge1"));
        }
        mesa.tocar_texto(archivos);
        assert_eq!(pedido(&mesa), ["elegir"]);
    }
    // Conectado, los dos.
    let (mut mesa, _) = Mesa::con(sin_conexion);
    mesa.tocar_texto("Enviar al celular");
    mesa.vista.borrow_mut().envio.no_se_puede = None;
    mesa.asentar();
    assert!(mesa.se_lee("También puedes arrastrar aquí"));
    mesa.tocar_texto("Lo copiado");
    assert_eq!(pedido(&mesa), ["copiado"]);
}

#[test]
#[cfg(not(windows))]
fn en_linux_la_caja_sin_conexion_dice_como_y_cuando() {
    let (mut mesa, _) = Mesa::con(sin_conexion);
    mesa.tocar_texto("Enviar al celular");
    assert!(mesa.se_lee("Arrastra a esta ventana lo que quieras enviar."));
    assert!(mesa.se_lee("No está conectado: los archivos le llegarán cuando abras RustWaves en él."));
    assert!(!mesa.se_lee("Archivos y fotos") && !mesa.se_lee("Lo copiado"));
}

#[test]
fn el_pie_dice_lo_que_espera_y_se_puede_quitar() {
    for (idioma, abre, a_uno, no, otra) in [
        (Idioma::Es, "Abre RustWaves en tu celular", "Esperando a Uno", "Tu celular no se conectó", "Otra vez"),
        (Idioma::En, "Open RustWaves on your phone", "Waiting for Uno", "Your phone didn't connect", "Try again"),
    ] {
        let mut mesa = que_espera(idioma, false);
        assert_eq!(pie(&mut mesa), [abre]);
        // Se queda, por mucho que se mire.
        pasan(&mut mesa, 60.0, true);
        assert_eq!(pie(&mut mesa), [abre]);
        assert!(pedido(&mesa).is_empty());
        quitar(&mut mesa);
        assert_eq!(pedido(&mesa), ["olvidar espera"]);
        entra_otro(&mesa);
        assert_eq!(pie(&mut mesa), [a_uno]);
        quitar(&mut mesa);
        assert_eq!(pedido(&mesa), ["olvidar espera"]);

        let mut mesa = que_espera(idioma, true);
        assert_eq!(pie(&mut mesa), [no, otra]);
        mesa.tocar_texto(otra);
        assert_eq!(pedido(&mesa), ["otra espera"]);
        // El tiempo solo corre con la ventana delante.
        pasan(&mut mesa, 40.0, false);
        assert!(pedido(&mesa).is_empty());
        pasan(&mut mesa, 19.0, true);
        assert!(pedido(&mesa).is_empty());
        pasan(&mut mesa, 1.5, true);
        assert_eq!(pedido(&mesa).first().map(String::as_str), Some("olvidar espera"));
    }
}

#[test]
fn mientras_espera_se_puede_emparejar_en_celulares() {
    let mut mesa = que_espera(Idioma::Es, false);
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    assert_eq!(pie(&mut mesa), ["Enviar al celular", "Emparejar otro"]);
    mesa.tocar_texto("Emparejar otro");
    assert_eq!(pedido(&mesa), ["invitar"]);
    mesa.tocar_texto("Enviar al celular");
    assert_eq!(pie(&mut mesa), ["Ya hay un envío esperando"]);
    assert!(pedido(&mesa).is_empty());
    // El vencido sí sale ahí.
    let mut mesa = que_espera(Idioma::Es, true);
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    assert_eq!(pie(&mut mesa), ["Tu celular no se conectó", "Otra vez"]);
}

#[test]
fn con_uno_esperando_no_se_suelta_otro() {
    type Intenta = fn(&mut Mesa);
    let intentos: [Intenta; 3] = [
        |m| soltar(m, &["C:/Playa.jpg"]),
        |m| pegar(m, || panic!("fuera de un campo no se lee")),
        // Lo que hace el menú de junto al reloj.
        |m| m.ventana.abrir_enviar(),
    ];
    for (idioma, dice, abre) in [
        (Idioma::Es, "Ya hay un envío esperando", "Abre RustWaves en tu celular"),
        (Idioma::En, "A transfer is already waiting", "Open RustWaves on your phone"),
    ] {
        for intenta in intentos {
            let mut mesa = que_espera(idioma, false);
            assert!(!arrastrando(&mut mesa).iter().any(|t| t.contains("Uno") && t.contains(' ')), "ni se ofrece soltar");
            intenta(&mut mesa);
            assert_eq!(pie(&mut mesa), [dice]);
            assert!(pedido(&mesa).is_empty());
            pasan(&mut mesa, 5.5, true);
            assert_eq!(pie(&mut mesa), [abre]);
        }
    }
    // Lo mismo si lo dice el motor.
    let mut mesa = que_espera(Idioma::Es, false);
    mesa.vista.borrow_mut().envio.no_salio = Some(NoSale::Ocupado);
    assert_eq!(pie(&mut mesa), ["Ya hay un envío esperando"]);
    // Con otro ya en marcha, lo ocupado es eso.
    let huella = mesa.vista.borrow().conocidos[0];
    mesa.vista.borrow_mut().envio.envio = Some(envio(huella, true, Fase::Pasando(0)));
    assert_eq!(pie(&mut mesa), ["Espera a que termine este envío"]);
}

#[test]
fn lo_que_llega_se_ve_encima_de_lo_que_espera() {
    let mut mesa = que_espera(Idioma::Es, false);
    let otro = entra_otro(&mesa);
    mesa.vista.borrow_mut().envio.envio = Some(envio(otro, false, Fase::Pasando(0)));
    assert_eq!(pie(&mut mesa), ["Recibiendo 1 de 3", "42 %"]);
    // De uno que acabó sin nada que decir, se olvida aunque detrás haya algo.
    mesa.vista.borrow_mut().envio.envio = Some(envio(otro, false, Fase::Fin(Final::Cancelado { por_mi: true })));
    mesa.mandado();
    assert_eq!(pie(&mut mesa), ["Esperando a Uno"]);
    assert_eq!(pedido(&mesa), ["visto 7"]);
    mesa.vista.borrow_mut().envio.envio = None;
    assert_eq!(pie(&mut mesa), ["Esperando a Uno"]);
}

#[test]
fn cerrar_o_actualizar_con_uno_esperando_se_pregunta() {
    for (idioma, hay, olvida, seguir, igual, ahora) in [
        (Idioma::Es, "Hay un envío esperando", "Si cierras RustWaves, se olvida.", "Seguir", "Cerrar igual", "Actualizar ahora"),
        (Idioma::En, "A transfer is waiting", "If you quit RustWaves, it's forgotten.", "Keep going", "Quit anyway", "Update now"),
    ] {
        // La X sin icono.
        let mut mesa = que_espera(idioma, false);
        mesa.cerrar();
        assert!(mesa.pidio(&ViewportCommand::CancelClose) && mesa.ventana.saliendo.is_none());
        mesa.asentar();
        assert!(mesa.se_lee(hay) && mesa.se_lee(olvida));
        mesa.tocar_texto(seguir);
        assert!(!mesa.se_lee(hay) && mesa.ventana.saliendo.is_none());
        mesa.cerrar();
        mesa.asentar();
        mesa.tocar_texto(igual);
        assert!(mesa.ventana.saliendo.is_some() || mesa.pidio(&ViewportCommand::Close));

        let (mut mesa, buscada) = Mesa::buscando(con_instalador, |v| {
            sin_conexion(v);
            espera(v, false);
        });
        mesa.ventana.ajustes.idioma = idioma;
        buscada.vista.borrow_mut().cambio = Cambio::Espera;
        mesa.en_acerca();
        assert!(mesa.se_lee(hay) && mesa.se_lee(olvida));
        mesa.tocar_texto(ahora);
        assert_eq!(Mesa::pedido(&buscada), ["actualizar y cortar"]);
        espera(&mut mesa.vista.borrow_mut(), true);
        assert!(!mesa.se_lee(hay), "vencido ya no se pregunta");
    }
    const HAY: &str = "Hay un envío esperando";
    let con_icono = |vencido| {
        let (mesa, reloj) = Mesa::con_reloj(|v| {
            sin_conexion(v);
            espera(v, vencido);
        });
        (mesa, reloj)
    };
    // El menú de junto al reloj, sí; la X con icono, el instalador y Windows, no.
    let (mut mesa, reloj) = con_icono(false);
    reloj.pedidos.borrow_mut().push(Evento::Menu(LUGAR));
    mesa.cuadro(Vec::new());
    mesa.ventana.elegir_en_el_menu("Cerrar RustWaves");
    mesa.asentar();
    assert!(mesa.se_lee(HAY) && mesa.ventana.saliendo.is_none());
    // Vence con la caja abierta: se cierra sola.
    espera(&mut mesa.vista.borrow_mut(), true);
    mesa.asentar();
    assert!(!mesa.se_lee(HAY) && mesa.ventana.saliendo.is_none());
    let (mut mesa, _) = con_icono(false);
    mesa.cerrar();
    assert!(mesa.ventana.escondida && !mesa.se_lee(HAY));
    let (mut mesa, reloj) = con_icono(false);
    reloj.pedidos.borrow_mut().push(Evento::Cerrar);
    mesa.cuadro(Vec::new());
    assert!(!mesa.se_lee(HAY));
    assert!(mesa.ventana.saliendo.is_some() || mesa.pidio(&ViewportCommand::Close));
    // Vencido no pregunta.
    let mut mesa = que_espera(Idioma::Es, true);
    mesa.cerrar();
    assert!(!mesa.pidio(&ViewportCommand::CancelClose) || mesa.ventana.saliendo.is_some());
    assert!(!mesa.se_lee(HAY));
}

/// Empezó mientras se preguntaba: la caja dice lo que se cortaría ahora.
#[test]
fn si_empieza_con_la_caja_abierta_cambia_lo_que_dice() {
    let mut mesa = que_espera(Idioma::Es, false);
    mesa.cerrar();
    mesa.asentar();
    let huella = mesa.vista.borrow().conocidos[0];
    mesa.vista.borrow_mut().envio.envio = Some(envio(huella, true, Fase::Esperando));
    mesa.asentar();
    assert!(mesa.se_lee("Hay un envío a medias") && mesa.se_lee("Si cierras RustWaves, se corta."));
}

#[test]
fn esperando_no_se_redibuja() {
    let (mut quieta, _) = Mesa::con(sin_conexion);
    let quieta = quieta.proximo_cuadro();
    assert!(quieta >= Duration::from_secs(1), "{quieta:?}");
    assert_eq!(que_espera(Idioma::Es, false).proximo_cuadro(), quieta);
}

/// La tarjeta, «Celulares» y a quién se le envía.
#[test]
fn la_tarjeta_y_el_envio_dicen_el_mismo_celular() {
    let el = |dia| Some(Fecha { anio: 2026, mes: 12, dia, hora: 9, minuto: 0 });
    let (mut mesa, _) = Mesa::con(|v| {
        sin_conexion(v);
        let (uno, dos) = (v.conocidos[0], Huella([9; 32]));
        v.huella = None;
        v.conocidos.push(dos);
        v.fichas.entry(uno).or_default().visto = el(27);
        v.fichas.insert(dos, Ficha { nombre: "Dos".into(), visto: el(28), ..Ficha::default() });
    });
    assert!(mesa.se_lee("Dos") && !mesa.se_lee("Uno"));
    assert!(mesa.se_lee(&Huella([9; 32]).to_string()[..9]));
    assert!(arrastrando(&mut mesa).contains(&"Suelta para enviar a Dos".to_string()));
    mesa.mandado();
    mesa.ventana.sitio = Sitio::Celulares;
    mesa.asentar();
    assert_eq!(mesa.ventana.elegido(&mesa.vista.borrow()), Some(Huella([9; 32])));
}
