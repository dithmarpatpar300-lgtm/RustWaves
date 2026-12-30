//! «Atajo de teclado» y sus dos combinaciones, tocadas en la ventana entera.

use enlace::archivos::{Oferta, Respuesta as Contesto, Resultado};
use enlace::envios::{Fase, Final, NoSale};

use super::enviar::{FOTOS, archivos, envio, fuera, lista, pedido, pegar, pie, soltar, texto};
use super::*;
use crate::atajo::{Cual, Dibujo};
use crate::envio::{EnEspera, EnMarcha, Lista, Pide as PideEnvio, PorQue};

/// El interruptor y el botón de cada fila: la del silencio y la de enviar.
const LLAVE: [(f32, f32); 2] = [(726.0, 286.0), (726.0, 354.0)];
const CAMBIAR: [(f32, f32); 2] = [(660.0, 286.0), (660.0, 354.0)];

/// Ctrl + Alt + esa letra.
fn con(letra: u8) -> Teclas {
    Teclas { tecla: u16::from(letra), ..Teclas::DE_FABRICA }
}

fn solo_ctrl(letra: u8) -> Teclas {
    Teclas { alt: false, ..con(letra) }
}

fn en_la_pagina(idioma: Idioma, cambiar: impl FnOnce(&mut Ajustes)) -> (Mesa, RelojFalso) {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.ventana.ajustes.idioma = idioma;
    cambiar(&mut mesa.ventana.ajustes);
    mesa.mirar(&[Pagina::Ajustes(Hoja::Portada), Pagina::Ajustes(Hoja::Atajo)]);
    (mesa, reloj)
}

/// Toca el botón de esa fila y pulsa unas teclas.
fn elegir(mesa: &mut Mesa, reloj: &RelojFalso, cual: Cual, teclas: Teclas) {
    let (x, y) = CAMBIAR[cual.lugar()];
    mesa.tocar(x, y);
    reloj.pulsada.set(Some(teclas));
    mesa.asentar();
    reloj.pulsada.set(None);
    mesa.asentar();
}

fn tocar_llave(mesa: &mut Mesa, cual: Cual) {
    let (x, y) = LLAVE[cual.lugar()];
    mesa.tocar(x, y);
}

/// Lo último que se le pidió a Windows para esa fila.
fn ultimas(reloj: &RelojFalso, cual: Cual) -> Option<Teclas> {
    [&reloj.pedidas, &reloj.pedidas_enviar][cual.lugar()].borrow().last().copied().flatten()
}

/// Si se lee en esa fila: hay textos que valen para las dos.
fn dice(mesa: &mut Mesa, cual: Cual, que: &str) -> bool {
    let y = LLAVE[cual.lugar()].1;
    mesa.escrito().iter().any(|(texto, caja)| texto == que && (caja.center().y - y).abs() < 30.0)
}

#[test]
fn las_de_enviar_vienen_sin_teclas_y_se_encienden_al_elegirlas() {
    let textos = [
        (Idioma::Es, "Antes de salir, te lo enseña.", "Sin teclas", "Elegir", "Cambiar"),
        (Idioma::En, "You see it before it goes out.", "No keys", "Choose", "Change"),
    ];
    for (idioma, nota, sin, elige, cambia) in textos {
        let (mut mesa, reloj) = en_la_pagina(idioma, |_| {});
        for que in [nota, sin, elige] {
            assert!(dice(&mut mesa, Cual::Enviar, que), "{que}");
        }
        elegir(&mut mesa, &reloj, Cual::Enviar, con(b'C'));
        assert_eq!(mesa.ventana.ajustes.de(Cual::Enviar), (true, Some(con(b'C'))));
        assert_eq!(ultimas(&reloj, Cual::Enviar), Some(con(b'C')));
        assert!(dice(&mut mesa, Cual::Enviar, nota) && dice(&mut mesa, Cual::Enviar, cambia));
        // Las del silencio, como estaban: guardadas y sin pedir.
        assert_eq!(mesa.ventana.ajustes.de(Cual::Silencio), (false, Some(Teclas::DE_FABRICA)));
        assert_eq!(ultimas(&reloj, Cual::Silencio), None);
        // Apagarlo las guarda para después.
        tocar_llave(&mut mesa, Cual::Enviar);
        assert_eq!(mesa.ventana.ajustes.de(Cual::Enviar), (false, Some(con(b'C'))));
        assert_eq!(ultimas(&reloj, Cual::Enviar), None);
    }
}

#[test]
fn el_interruptor_sin_teclas_empieza_por_elegirlas() {
    let (mut mesa, reloj) = en_la_pagina(Idioma::Es, |a| a.atajo = true);
    assert_eq!(ultimas(&reloj, Cual::Silencio), Some(Teclas::DE_FABRICA));
    tocar_llave(&mut mesa, Cual::Enviar);
    assert!(dice(&mut mesa, Cual::Enviar, "Pulsa las teclas que quieras. Esc cancela."));
    assert!(dice(&mut mesa, Cual::Enviar, "Esperando…") && dice(&mut mesa, Cual::Enviar, "Cancelar"));
    // La otra fila no cambia, pero mientras tanto sus teclas no saltan.
    assert!(dice(&mut mesa, Cual::Silencio, "Funciona en cualquier programa."));
    assert_eq!(ultimas(&reloj, Cual::Silencio), None);
    mesa.tecla(Key::Escape);
    mesa.asentar();
    assert!(dice(&mut mesa, Cual::Enviar, "Sin teclas"));
    assert_eq!(mesa.ventana.ajustes.de(Cual::Enviar), (false, None));
    assert_eq!(ultimas(&reloj, Cual::Silencio), Some(Teclas::DE_FABRICA));
}

#[test]
fn unas_teclas_no_valen_para_las_dos_filas() {
    let textos = [
        (Idioma::Es, "Esas ya te silencian. Elige otras.", "Esas ya envían lo copiado. Elige otras."),
        (
            Idioma::En,
            "Those already mute you. Choose others.",
            "Those already send what you copied. Choose others.",
        ),
    ];
    for (idioma, silencian, envian) in textos {
        for (cual, aviso) in [(Cual::Enviar, silencian), (Cual::Silencio, envian)] {
            let (mut mesa, reloj) = en_la_pagina(idioma, |a| {
                *a = a.con(Cual::Silencio, true, con(b'M')).con(Cual::Enviar, true, con(b'C'));
            });
            let (suyas, otras) = (mesa.ventana.ajustes.de(cual), mesa.ventana.ajustes.de(cual.otra()));
            elegir(&mut mesa, &reloj, cual, otras.1.unwrap());
            assert!(dice(&mut mesa, cual, aviso), "{aviso}");
            assert_eq!(mesa.ventana.ajustes.de(cual), suyas, "se guardan las de antes");
            mesa.tecla(Key::Escape);
            mesa.asentar();
            assert!(!dice(&mut mesa, cual, aviso));
            assert_eq!((ultimas(&reloj, cual), ultimas(&reloj, cual.otra())), (suyas.1, otras.1));

            // Con la otra apagada no chocan; al encenderla después, sí.
            tocar_llave(&mut mesa, cual.otra());
            elegir(&mut mesa, &reloj, cual, otras.1.unwrap());
            assert_eq!(mesa.ventana.ajustes.de(cual), (true, otras.1));
            tocar_llave(&mut mesa, cual.otra());
            let aviso = if cual == Cual::Enviar { envian } else { silencian };
            assert!(dice(&mut mesa, cual.otra(), aviso), "{aviso}");
            assert_eq!(mesa.ventana.ajustes.de(cual.otra()), (false, otras.1), "no se enciende");
        }
    }
}

#[test]
fn con_las_de_copiar_y_pegar_no_se_puede() {
    let dicho = "Otro programa usa esas teclas. Elige otras.";
    for cual in Cual::TODAS {
        for letra in *b"CVX" {
            let (mut mesa, reloj) = en_la_pagina(Idioma::Es, |_| {});
            let antes = mesa.ventana.ajustes;
            elegir(&mut mesa, &reloj, cual, solo_ctrl(letra));
            assert!(dice(&mut mesa, cual, dicho), "{cual:?} {}", char::from(letra));
            assert!(mesa.ventana.ajustes == antes && ultimas(&reloj, cual).is_none());
        }
        // Con otra tecla, o con algo más, no son las de todos.
        for teclas in [solo_ctrl(b'B'), con(b'C'), Teclas { shift: true, ..solo_ctrl(b'V') }] {
            let (mut mesa, reloj) = en_la_pagina(Idioma::Es, |_| {});
            elegir(&mut mesa, &reloj, cual, teclas);
            assert_eq!(mesa.ventana.ajustes.de(cual).1, Some(teclas));
        }
    }
    // Unas guardadas por una versión de antes siguen, pero no se vuelven a encender.
    let (mut mesa, reloj) = en_la_pagina(Idioma::Es, |a| *a = a.con(Cual::Silencio, true, solo_ctrl(b'C')));
    assert_eq!(ultimas(&reloj, Cual::Silencio), Some(solo_ctrl(b'C')));
    tocar_llave(&mut mesa, Cual::Silencio);
    tocar_llave(&mut mesa, Cual::Silencio);
    assert!(dice(&mut mesa, Cual::Silencio, dicho) && ultimas(&reloj, Cual::Silencio).is_none());
}

#[test]
fn si_otro_programa_tiene_unas_las_otras_siguen() {
    let (mut mesa, reloj) = en_la_pagina(Idioma::Es, |a| {
        *a = a.con(Cual::Silencio, true, con(b'M')).con(Cual::Enviar, false, con(b'C'));
    });
    reloj.ocupadas.set(true);
    tocar_llave(&mut mesa, Cual::Enviar);
    let dicho = "Otro programa usa esas teclas. Elige otras.";
    assert!(dice(&mut mesa, Cual::Enviar, dicho));
    assert!(!dice(&mut mesa, Cual::Silencio, dicho));
    assert_eq!(ultimas(&reloj, Cual::Silencio), Some(con(b'M')), "las otras no se sueltan");
    reloj.ocupadas.set(false);
    tocar_llave(&mut mesa, Cual::Enviar);
    assert_eq!(ultimas(&reloj, Cual::Enviar), Some(con(b'C')), "se vuelve a intentar");
}

/// Solo en Windows está su ficha.
#[cfg(windows)]
#[test]
fn la_portada_dice_las_teclas_que_estan_encendidas() {
    for (silencio, envia, se_lee) in
        [(true, true, "Ctrl + Alt + M"), (false, true, "Ctrl + Alt + C"), (false, false, "Apagado")]
    {
        let (mut mesa, _reloj) = Mesa::con_reloj(|_| {});
        let a = mesa.ventana.ajustes;
        mesa.ventana.ajustes = a.con(Cual::Silencio, silencio, con(b'M')).con(Cual::Enviar, envia, con(b'C'));
        mesa.mirar(&[Pagina::Ajustes(Hoja::Portada)]);
        assert!(mesa.se_lee(se_lee), "{se_lee}");
    }
}

/// Las medidas de la maqueta, y que nada se monte en ningún estado ni idioma.
#[test]
fn las_dos_filas_y_las_tarjetas_de_abajo_van_en_su_sitio() {
    let (mut mesa, _reloj) = en_la_pagina(Idioma::Es, |_| {});
    let centros = [
        ("Sin buscar la ventana", 235.0),
        ("Silenciar y volver a hablar", 277.0),
        ("Enviar lo copiado al celular", 345.0),
        ("Sin teclas", 354.0),
        ("Avisarme en pantalla", 433.0),
        ("Un cartelito al silenciarte y al volver.", 453.0),
    ];
    for (que, y) in centros {
        let caja = caja_de(&mut mesa, que);
        assert!((caja.center().y - y).abs() < 2.0, "{que}: {caja:?}");
    }
    for (id, y) in [("atajo", 286.0), ("atajo-enviar", 354.0), ("en-pantalla", 442.0), ("con-tono", 442.0)] {
        let caja = mesa.ctx.read_response(Id::unique(id)).expect(id).rect;
        assert!((caja.center().y - y).abs() < 1.0, "{id}: {caja:?}");
    }

    let cuatro = Teclas { shift: true, win: true, ..con(b'C') };
    for idioma in [Idioma::Es, Idioma::En] {
        for (n, teclas) in [None, Some(con(b'M')), Some(solo_ctrl(b'C')), Some(cuatro)].into_iter().enumerate() {
            let (mut mesa, reloj) = en_la_pagina(idioma, |a| a.atajo = true);
            sin_montarse(&mut mesa, "sin teclas");
            mesa.tocar(CAMBIAR[1].0, CAMBIAR[1].1);
            sin_montarse(&mut mesa, "eligiendo");
            reloj.pulsada.set(teclas);
            mesa.asentar();
            sin_montarse(&mut mesa, &format!("{n}"));
        }
    }
}

/// Con cuatro modificadores y el aviso más largo, en las dos filas. Se mira el
/// borde de la primera tecla, no su letra.
#[test]
fn con_cualquier_letra_el_aviso_no_pisa_las_teclas() {
    let cuatro = Teclas { shift: true, win: true, ..con(b'C') };
    let mut casos = letras_que_ocupan();
    casos.push(("de fábrica", Letras::default()));
    let mut fallos = Vec::new();
    for idioma in [Idioma::Es, Idioma::En] {
        let h = idioma.textos().hojas;
        for &(letra, letras) in &casos {
            for (cual, nombre, ya) in
                [(Cual::Silencio, h.silenciar.0, h.ya_envian), (Cual::Enviar, h.enviar.0, h.ya_silencian)]
            {
                // Las tiene la otra fila, o las tiene otro programa.
                for (aviso, repetida) in [(ya, true), (h.choca, false)] {
                    let (mut mesa, reloj) = en_la_pagina(idioma, |a| {
                        *a = a.con(cual, true, con(b'M')).con(cual.otra(), repetida, cuatro);
                        a.letras = letras;
                    });
                    reloj.ocupadas.set(!repetida);
                    elegir(&mut mesa, &reloj, cual, cuatro);
                    let y = LLAVE[cual.lugar()].1;
                    let mut fila = mesa.escrito();
                    fila.retain(|(_, caja)| (caja.center().y - y).abs() < 30.0);
                    let caja = |que: &str| fila.iter().find(|(texto, _)| texto == que).expect(que).1;
                    let borde = caja("Ctrl").min.x - 8.0;
                    for que in [nombre, aviso] {
                        let sobra = borde - caja(que).max.x;
                        if sobra < 7.5 {
                            fallos.push(format!("{letra} {idioma:?} {cual:?}: «{que}» queda a {sobra:.1}"));
                        }
                    }
                    // Con la de fábrica cabe entero: no se corta. En Windows, que es donde se
                    // llega a esta página: en Linux esa letra es otra.
                    if cfg!(windows) && letra == "de fábrica" {
                        let fuente = piezas::letra(12.0);
                        let entero = mesa.ctx.fonts_mut(|f| f.layout_no_wrap(aviso.into(), fuente, TEXTO).size().x);
                        assert!((caja(aviso).width() - entero).abs() < 1.5, "«{aviso}» se corta");
                    }
                }
            }
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

// ---- La llamada ----

/// Intro, con el número de Windows.
const INTRO: u16 = 0x0D;

/// Con Ctrl + Alt + C puestas, algo copiado y la ventana solo junto al reloj.
fn con_teclas(cambiar: impl FnOnce(&mut Vista)) -> (Mesa, RelojFalso) {
    let (mut mesa, reloj) = Mesa::con_reloj(cambiar);
    mesa.ventana.ajustes = mesa.ventana.ajustes.con(Cual::Enviar, true, con(b'C'));
    mesa.ventana.escondida = true;
    reloj.copiado.set(true);
    mesa.cuadro(Vec::new());
    (mesa, reloj)
}

/// Pasa esos cuadros y junta lo que se le pide a la ventana.
fn pasan(mesa: &mut Mesa, cuantos: usize) -> Vec<ViewportCommand> {
    con_eventos(mesa, vec![Vec::new(); cuantos])
}

fn con_eventos(mesa: &mut Mesa, cuadros: Vec<Vec<Event>>) -> Vec<ViewportCommand> {
    let mut pide = Vec::new();
    for eventos in cuadros {
        mesa.cuadro(eventos);
        pide.append(&mut mesa.ordenado);
    }
    pide
}

fn llamar(mesa: &mut Mesa, reloj: &RelojFalso) -> Vec<ViewportCommand> {
    reloj.pedidos.borrow_mut().push(Evento::LoCopiado);
    pasan(mesa, 1)
}

/// Se pulsan las teclas y sale la caja con eso.
fn con_la_caja(mesa: &mut Mesa, reloj: &RelojFalso, oferta: Oferta) {
    llamar(mesa, reloj);
    mesa.vista.borrow_mut().envio.lista = Some(lista(oferta));
    mesa.asentar();
    assert_eq!(pedido(mesa), ["copiado"]);
}

fn tecla(key: Key) -> Vec<Event> {
    let suya = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    vec![suya(true), suya(false)]
}

fn teclear(mesa: &mut Mesa, key: Key) -> Vec<ViewportCommand> {
    con_eventos(mesa, vec![tecla(key), Vec::new(), Vec::new(), Vec::new()])
}

fn clic(mesa: &mut Mesa, que: &str) -> Vec<ViewportCommand> {
    let pos = caja_de(mesa, que).center();
    let boton =
        |pressed| vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }];
    con_eventos(mesa, vec![vec![Event::PointerMoved(pos)], boton(true), boton(false), Vec::new(), Vec::new()])
}

/// El motor ya lo ofreció con el número 8.
fn sale(mesa: &Mesa, oferta: Oferta, fase: Fase) -> EnMarcha {
    let mut suyo = envio(mesa.vista.borrow().conocidos[0], true, fase);
    (suyo.envio.n, suyo.envio.oferta) = (8, Arc::new(oferta));
    let mut v = mesa.vista.borrow_mut();
    (v.envio.lista, v.envio.envio) = (None, Some(suyo.clone()));
    suyo
}

fn cambia(mesa: &Mesa, fase: Fase) {
    mesa.vista.borrow_mut().envio.envio.as_mut().expect("un envío").envio.fase = fase;
}

fn direccion() -> Oferta {
    texto("Av. Marginal 245, tercer piso.", false)
}

fn cartelito(dibujo: Dibujo, mal: bool, que: &str) -> (Cartel, String) {
    (Cartel::Envio { dibujo, mal }, que.into())
}

fn dichos(reloj: &RelojFalso) -> Vec<(Cartel, String)> {
    reloj.carteles.borrow_mut().drain(..).collect()
}

const SE_VA: ViewportCommand = ViewportCommand::Visible(false);
const VUELVE: ViewportCommand = ViewportCommand::Visible(true);

#[test]
fn las_teclas_piden_lo_copiado_y_traen_la_ventana() {
    // También desde otra página, y con la caja «Enviar a…» abierta.
    for abierta in [false, true] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        mesa.ventana.pila = Pila::con(&[Pagina::Ajustes(Hoja::Portada)]);
        if abierta {
            mesa.ventana.abrir_enviar();
        }
        let pide = llamar(&mut mesa, &reloj);
        assert!(pide.contains(&VUELVE) && pide.contains(&ViewportCommand::Focus));
        assert_eq!((reloj.al_frente.get(), mesa.ventana.escondida, mesa.arriba()), (1, false, None));
        pasan(&mut mesa, 20);
        assert_eq!(pedido(&mesa), ["copiado"], "nada sale sin la caja");
        assert!(!mesa.se_lee("Enviar a Uno") && dichos(&reloj).is_empty());
    }
    // Cerrándose, nada.
    let (mut mesa, reloj) = con_teclas(|_| {});
    mesa.ventana.saliendo = Some(Instant::now());
    llamar(&mut mesa, &reloj);
    assert!(pedido(&mesa).is_empty() && reloj.al_frente.get() == 0 && dichos(&reloj).is_empty());
}

/// Con la ventana delante, el frente ya es suyo: tomarlo se lo quitaría.
#[test]
fn con_el_teclado_ya_en_la_ventana_no_se_toma_el_frente() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    mesa.ventana.escondida = false;
    reloj.pedidos.borrow_mut().push(Evento::LoCopiado);
    let mut entrada = mesa.entrada(Vec::new());
    entrada.viewports.entry(ViewportId::ROOT).or_default().focused = Some(true);
    mesa.dibujar(entrada);
    assert_eq!((pedido(&mesa), reloj.al_frente.get()), (vec!["copiado".to_string()], 0));
}

#[test]
fn sin_celular_sin_nada_o_con_un_envio_la_ventana_ni_se_abre() {
    use Dibujo::*;
    // Por qué no se puede, si hay algo copiado y si lo que ocupa es uno que espera.
    let casos = [
        (Some(NoSale::SinConexion), true, false, Celular, "Tu celular no está conectado", "Your phone isn't connected"),
        (None, false, false, Copiar, "No hay nada copiado", "Nothing is copied"),
        (Some(NoSale::Ocupado), true, false, Subir, "Espera a que termine este envío", "Wait for this transfer to finish"),
        (Some(NoSale::Ocupado), true, true, Alerta, "Ya hay un envío esperando", "A transfer is already waiting"),
    ];
    for (no, copiado, espera, dibujo, es, en) in casos {
        for (idioma, que) in [(Idioma::Es, es), (Idioma::En, en)] {
            let (mut mesa, reloj) = con_teclas(|v| {
                v.envio.no_se_puede = no;
                v.envio.espera = espera.then_some(EnEspera { par: v.conocidos[0], vencido: false, conectado: false });
            });
            // Salen siempre, y sin tono.
            let a = &mut mesa.ventana.ajustes;
            (a.idioma, a.cartel, a.tono) = (idioma, false, true);
            reloj.isla.set(true);
            reloj.copiado.set(copiado);
            let mut pide = llamar(&mut mesa, &reloj);
            pide.extend(pasan(&mut mesa, 5));
            assert_eq!(dichos(&reloj), [cartelito(dibujo, true, que)]);
            assert!(pide.is_empty() && mesa.ventana.escondida && reloj.al_frente.get() == 0, "{que}");
            assert!(pedido(&mesa).is_empty() && reloj.tonos.borrow().is_empty(), "{que}");
        }
    }
}

#[test]
fn con_una_pregunta_abierta_solo_la_traen_al_frente() {
    for que in ["pregunta el celular", "se confirma otra cosa", "se está cerrando", "ya se está leyendo"] {
        let (mut mesa, reloj) = con_teclas(|v| {
            let par = v.conocidos[0];
            match que {
                "pregunta el celular" => v.envio.envio = Some(envio(par, false, Fase::Preguntando)),
                "se confirma otra cosa" => v.envio.lista = Some(lista(archivos(&FOTOS))),
                "se está cerrando" => v.envio.envio = Some(envio(par, true, Fase::Pasando(0))),
                _ => v.envio.preparando = true,
            }
            // Aunque además no se pueda enviar.
            v.envio.no_se_puede = v.envio.envio.is_some().then_some(NoSale::Ocupado);
        });
        assert_eq!(mesa.ventana.pregunta_al_cerrar(), que == "se está cerrando");
        let pide = llamar(&mut mesa, &reloj);
        assert!(pide.contains(&VUELVE) && reloj.al_frente.get() == 1, "{que}");
        assert!(pedido(&mesa).is_empty() && dichos(&reloj).is_empty(), "{que}");
    }
    // También con la pregunta del celular sobre su propia caja.
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, direccion());
    let pregunta = envio(mesa.vista.borrow().conocidos[0], false, Fase::Preguntando);
    mesa.vista.borrow_mut().envio.envio = Some(pregunta);
    llamar(&mut mesa, &reloj);
    assert!(pedido(&mesa).is_empty() && reloj.al_frente.get() == 2);
    // Y con lo que se confirma tras «Otra vez», aunque antes se enviara lo copiado.
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, archivos(&FOTOS));
    let mut cortado = sale(&mesa, archivos(&FOTOS), Fase::Fin(Final::Corte(None)));
    cortado.por_repetir = 3;
    mesa.vista.borrow_mut().envio.envio = Some(cortado);
    mesa.asentar();
    // Por su sitio, nunca por su texto.
    let suya = mesa.ctx.read_response(Id::unique("pie-enlace0")).expect("«Otra vez»").rect.center();
    mesa.tocar(suya.x, suya.y);
    assert_eq!(pedido(&mesa), ["repetir"]);
    mesa.vista.borrow_mut().envio.lista = Some(lista(archivos(&FOTOS)));
    mesa.asentar();
    llamar(&mut mesa, &reloj);
    assert!(pedido(&mesa).is_empty());
}

/// Pudo copiar otra cosa desde que salió la caja.
#[test]
fn con_la_caja_de_lo_copiado_abierta_leen_lo_de_ahora() {
    // Cómo salió la primera, si se cerró con la X y si al enviar se esconde.
    for (como, equis, se_va) in [
        ("escondida", false, true),
        ("escondida", true, true),
        ("a la vista", false, false),
        ("a la vista", true, true),
        ("con Ctrl + V", false, false),
        ("con Ctrl + V", true, true),
    ] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        mesa.ventana.escondida = como == "escondida";
        if como == "con Ctrl + V" {
            pegar(&mut mesa, || panic!("fuera de un campo no se lee"));
            mesa.vista.borrow_mut().envio.lista = Some(lista(texto("Lo de antes", false)));
            mesa.asentar();
            assert_eq!(pedido(&mesa), ["copiado"]);
        } else {
            con_la_caja(&mut mesa, &reloj, texto("Lo de antes", false));
        }
        if equis {
            mesa.cerrar();
            assert!(mesa.ventana.escondida);
        }
        let mut pide = llamar(&mut mesa, &reloj);
        assert!(pide.contains(&VUELVE));
        // Hasta que el motor lo lee se ve la de antes, y un Intro no la envía.
        pide = teclear(&mut mesa, Key::Enter);
        assert_eq!(pedido(&mesa), ["copiado"], "{como} {equis}");
        assert!(!pide.contains(&SE_VA));
        mesa.vista.borrow_mut().envio.lista = Some(lista(direccion()));
        mesa.asentar();
        assert_eq!(teclear(&mut mesa, Key::Enter).contains(&SE_VA), se_va, "{como} {equis}");
        assert_eq!(pedido(&mesa), ["ofrecer"], "{como} {equis}");
    }
}

/// Tocar en el pie lo que llegó no cambia lo que se confirma.
#[test]
fn con_copiar_o_mostrar_en_el_pie_la_caja_sigue_siendo_de_lo_copiado() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, texto("Lo de antes", false));
    let mut llego = envio(mesa.vista.borrow().conocidos[0], false, Fase::Fin(Final::Listo));
    llego.envio.resultados = vec![Some(Resultado::Guardado); llego.envio.resultados.len()];
    mesa.vista.borrow_mut().envio.envio = Some(llego);
    mesa.asentar();
    // «Copiar», o «Mostrar» donde no se copia. Por su sitio: hay otro «Copiar» que copia de verdad.
    let toca = mesa.ctx.read_response(Id::unique("pie-enlace0")).expect("su enlace").rect.center();
    mesa.tocar(toca.x, toca.y);
    assert_eq!(pedido(&mesa)[0], if cfg!(windows) { "copiar 7" } else { "descargas" });
    llamar(&mut mesa, &reloj);
    assert!(pedido(&mesa).contains(&"copiado".into()), "Intro enviaría lo de antes");
}

fn carpeta() -> Lista {
    Lista { fuera: Arc::new(vec![fuera("Fotos", PorQue::Carpeta)]), ..Lista::default() }
}

#[test]
fn si_la_abre_o_la_usa_la_persona_ya_no_se_esconde_sola() {
    for como in ["carpeta y la abre", "la caja y la abre", "carpeta y sigue", "carpeta, ya leída"] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        if como == "la caja y la abre" {
            con_la_caja(&mut mesa, &reloj, direccion());
        } else {
            llamar(&mut mesa, &reloj);
            mesa.vista.borrow_mut().envio.lista = Some(carpeta());
            mesa.asentar();
            assert_eq!(pedido(&mesa), ["copiado"]);
        }
        if como.ends_with("la abre") {
            mesa.cerrar();
            assert!(mesa.ventana.escondida);
            reloj.pedidos.borrow_mut().push(Evento::Abrir);
            mesa.asentar();
        }
        if como == "carpeta, ya leída" {
            pasan(&mut mesa, 110);
            assert_eq!(pedido(&mesa).last().map(String::as_str), Some("descartar"));
            mesa.vista.borrow_mut().envio.lista = None;
            mesa.asentar();
        }
        if como != "la caja y la abre" {
            llamar(&mut mesa, &reloj);
            mesa.vista.borrow_mut().envio.lista = Some(lista(direccion()));
            mesa.asentar();
        }
        let pide = clic(&mut mesa, "Cancelar");
        assert_eq!(pedido(&mesa).last().map(String::as_str), Some("descartar"));
        assert!(!pide.contains(&SE_VA) && !mesa.ventana.escondida, "{como}");
    }
}

/// Al soltar Ctrl, Windows repite Intro solo, y a la ventana le llega como nuevo.
#[test]
fn con_intro_entre_las_teclas_la_caja_que_ya_habia_no_se_envia_sola() {
    for (de, equis) in [("las teclas", false), ("las teclas", true), ("soltar", false), ("soltar", true)] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        mesa.ventana.ajustes.teclas_enviar = Some(Teclas { tecla: INTRO, ..solo_ctrl(b'C') });
        mesa.ventana.escondida = de == "las teclas";
        if de == "las teclas" {
            con_la_caja(&mut mesa, &reloj, direccion());
        } else {
            soltar(&mut mesa, &["C:/Playa.jpg"]);
            mesa.vista.borrow_mut().envio.lista = Some(lista(archivos(&FOTOS)));
            mesa.asentar();
        }
        if equis {
            mesa.cerrar();
        }
        *reloj.apretadas.borrow_mut() = vec![0x11, INTRO];
        llamar(&mut mesa, &reloj);
        *reloj.apretadas.borrow_mut() = vec![INTRO];
        mesa.asentar();
        mesa.mandado();
        teclear(&mut mesa, Key::Enter);
        assert!(pedido(&mesa).is_empty(), "{de} {equis}");
        // Al soltarlo, un Intro de verdad sí.
        reloj.apretadas.borrow_mut().clear();
        mesa.asentar();
        teclear(&mut mesa, Key::Enter);
        assert_eq!(pedido(&mesa), ["ofrecer"], "{de} {equis}");
    }
}

/// Lo dio antes de que saliera la caja, y lo mantiene.
#[test]
fn un_intro_que_ya_estaba_abajo_al_salir_la_caja_no_la_envia() {
    for abajo in [INTRO, 0x20] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        llamar(&mut mesa, &reloj);
        pasan(&mut mesa, 3);
        reloj.apretadas.borrow_mut().push(abajo);
        mesa.vista.borrow_mut().envio.lista = Some(lista(direccion()));
        pasan(&mut mesa, 14);
        teclear(&mut mesa, if abajo == INTRO { Key::Enter } else { Key::Space });
        assert_eq!(pedido(&mesa), ["copiado"], "{abajo:#x}");
        reloj.apretadas.borrow_mut().clear();
        pasan(&mut mesa, 3);
        teclear(&mut mesa, Key::Enter);
        assert_eq!(pedido(&mesa), ["ofrecer"], "{abajo:#x}");
    }
}

/// Junto a la caja nueva, «Llegó a tu celular» parecería hablar de ella.
#[test]
fn el_final_que_ya_se_dijo_no_queda_junto_a_la_caja_nueva() {
    for fin in [Final::Listo, Final::Corte(None)] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        con_la_caja(&mut mesa, &reloj, direccion());
        teclear(&mut mesa, Key::Enter);
        sale(&mesa, direccion(), Fase::Fin(fin));
        pasan(&mut mesa, 3);
        assert_eq!((dichos(&reloj).len(), pedido(&mesa)), (1, vec!["ofrecer".to_string()]));
        llamar(&mut mesa, &reloj);
        assert_eq!(pedido(&mesa), ["visto 8", "copiado"]);
        pasan(&mut mesa, 3);
        assert!(dichos(&reloj).is_empty() && reloj.avisos.borrow().is_empty(), "no se dice otra vez");
    }
}

/// A la ventana no le llegó ninguna tecla: las recibió Windows.
#[test]
fn con_una_clave_se_ve_que_intro_cancela() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    // Lo último que se usó fue el ratón.
    mesa.pulsar(500.0, 20.0);
    con_la_caja(&mut mesa, &reloj, texto("Zorro.42", true));
    let gris = mesa.ctx.read_response(Id::unique("caja-gris")).expect("«Cancelar»").rect;
    assert_eq!(mesa.aro(), Some(gris));
}

#[test]
fn intro_no_envia_hasta_soltar_las_teclas() {
    // Sin la onda de la voz, que ya pide cuadros.
    let (mut mesa, reloj) = con_teclas(|v| v.mic = Mic::Apagado);
    // Con una basta, la que sea.
    reloj.apretadas.borrow_mut().push(0x12);
    con_la_caja(&mut mesa, &reloj, direccion());
    assert!(proximo(&mut mesa) <= CUADRO, "se sigue mirando si las soltó");
    for tecla in [Key::Enter, Key::Escape] {
        teclear(&mut mesa, tecla);
        assert!(pedido(&mesa).is_empty(), "{tecla:?}");
    }
    reloj.apretadas.borrow_mut().clear();
    pasan(&mut mesa, 3);
    // Sueltas ya, no se vuelve a preguntar por ellas.
    reloj.apretadas.borrow_mut().push(0x12);
    assert!(proximo(&mut mesa) > CUADRO);
    teclear(&mut mesa, Key::Enter);
    assert_eq!(pedido(&mesa), ["ofrecer"]);
}

#[test]
fn se_esconde_al_soltar_intro_y_no_antes() {
    let (mut mesa, reloj) = con_teclas(|v| v.mic = Mic::Apagado);
    con_la_caja(&mut mesa, &reloj, direccion());
    for abajo in [INTRO, 0x1B, 0x20] {
        *reloj.apretadas.borrow_mut() = vec![abajo];
        let pide = if abajo == INTRO { teclear(&mut mesa, Key::Enter) } else { pasan(&mut mesa, 10) };
        assert!(!pide.contains(&SE_VA) && !mesa.ventana.escondida, "{abajo:#x}");
        assert!(proximo(&mut mesa) <= CUADRO);
    }
    reloj.apretadas.borrow_mut().clear();
    assert!(pasan(&mut mesa, 2).contains(&SE_VA) && mesa.ventana.escondida);
    assert_eq!(pedido(&mesa), ["ofrecer"]);
    assert!(!mesa.ventana.ajustes.avisado && reloj.avisos.borrow().is_empty(), "ni «RustWaves sigue abierto»");
}

#[test]
fn cancelar_o_esc_la_dejan_como_estaba() {
    let achica = ViewportCommand::Minimized(true);
    for (estaba, se_va) in [("escondida", vec![SE_VA]), ("minimizada", vec![achica]), ("a la vista", vec![])] {
        for como in ["Cancelar", "Esc", "una clave"] {
            let (mut mesa, reloj) = con_teclas(|_| {});
            mesa.ventana.escondida = estaba == "escondida";
            reloj.pedidos.borrow_mut().push(Evento::LoCopiado);
            let mut entrada = mesa.entrada(Vec::new());
            entrada.viewports.entry(ViewportId::ROOT).or_default().minimized = Some(estaba == "minimizada");
            mesa.dibujar(entrada);
            assert!(mesa.pidio(&VUELVE) && mesa.pidio(&ViewportCommand::Minimized(false)));
            mesa.vista.borrow_mut().envio.lista = Some(lista(texto("Zorro.42", como == "una clave")));
            mesa.asentar();
            let pide = match como {
                "Cancelar" => clic(&mut mesa, "Cancelar"),
                "Esc" => teclear(&mut mesa, Key::Escape),
                _ => teclear(&mut mesa, Key::Enter),
            };
            assert_eq!(pedido(&mesa), ["copiado", "descartar"], "{estaba} {como}");
            assert_eq!(pide, se_va, "{estaba} {como}");
            assert!(dichos(&reloj).is_empty());
        }
    }
}

#[test]
fn una_pregunta_que_llega_a_ultima_hora_no_deja_esconderla() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, direccion());
    reloj.apretadas.borrow_mut().push(INTRO);
    teclear(&mut mesa, Key::Enter);
    let pregunta = envio(mesa.vista.borrow().conocidos[0], false, Fase::Preguntando);
    mesa.vista.borrow_mut().envio.envio = Some(pregunta);
    reloj.apretadas.borrow_mut().clear();
    assert!(!pasan(&mut mesa, 10).contains(&SE_VA) && !mesa.ventana.escondida);

    // Sin su icono, tampoco: no habría cómo volver a ella.
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, direccion());
    reloj.puesto.set(false);
    assert!(!teclear(&mut mesa, Key::Enter).contains(&SE_VA) && !mesa.ventana.escondida);
}

/// Un motor que cambia justo después de que se le mire.
struct Carrera {
    de: Anota,
    /// Cuántas miradas faltan para que acabe el envío; `None`, no acaba solo.
    faltan: Rc<Cell<Option<usize>>>,
    /// Con esto queda. También al pedirle que lo envíe, si aún no había nada.
    luego: EnMarcha,
}

impl Fuente for Carrera {
    fn vista(&self) -> Vista {
        let v = self.de.vista();
        if self.faltan.get() == Some(0) {
            self.de.vista.borrow_mut().envio.envio = Some(self.luego.clone());
        }
        self.faltan.set(self.faltan.get().and_then(|n| n.checked_sub(1)));
        v
    }

    fn mezcla(&self) -> &Arc<Mezcla> {
        self.de.mezcla()
    }

    fn ordenar(&self, orden: Orden) {
        if matches!(orden, Orden::Envio(PideEnvio::Ofrecer)) {
            let mut v = self.de.vista.borrow_mut();
            (v.envio.lista, v.envio.envio) = (None, Some(self.luego.clone()));
        }
        self.de.ordenar(orden);
    }
}

/// Cambia el motor por uno así.
fn a_la_carrera(mesa: &mut Mesa, luego: EnMarcha) -> Rc<Cell<Option<usize>>> {
    let faltan = Rc::new(Cell::new(None));
    let de = Anota { vista: mesa.vista.clone(), mezcla: mesa.mezcla.clone(), ordenes: mesa.ordenes.clone() };
    mesa.ventana.fuente = Box::new(Carrera { de, faltan: faltan.clone(), luego });
    faltan
}

#[test]
fn un_texto_dice_como_acabo_una_sola_vez() {
    use Dibujo::*;
    for (fin, dibujo, mal, es, en) in [
        (Final::Listo, Bien, false, "Llegó a tu celular", "It reached your phone"),
        (Final::Corte(None), Alerta, true, "Se cortó la conexión", "The connection was lost"),
        (Final::Contesto(Contesto::Rechazado), Alerta, true, "Tu celular no lo aceptó", "Your phone didn't accept it"),
    ] {
        // Acaba tras cada una de las miradas de un pase: entre la del cartelito y la del
        // aviso, también.
        for (idioma, que, tras) in [(Idioma::Es, es, 0), (Idioma::Es, es, 1), (Idioma::En, en, 2), (Idioma::En, en, 3)] {
            let (mut mesa, reloj) = con_teclas(|v| {
                // Otro de antes, del que ya no hay nada que decir.
                v.envio.envio = Some(envio(v.conocidos[0], true, Fase::Fin(Final::Fallo)));
            });
            mesa.ventana.ajustes.idioma = idioma;
            con_la_caja(&mut mesa, &reloj, direccion());
            teclear(&mut mesa, Key::Enter);
            reloj.avisos.borrow_mut().clear();
            pasan(&mut mesa, 3);
            assert!(dichos(&reloj).is_empty(), "el de antes no es suyo");
            let mut suyo = sale(&mesa, direccion(), Fase::Esperando);
            pasan(&mut mesa, 3);
            assert!(dichos(&reloj).is_empty(), "un texto no se acepta");
            suyo.envio.fase = Fase::Fin(fin);
            a_la_carrera(&mut mesa, suyo).set(Some(tras));
            pasan(&mut mesa, 6);
            assert_eq!(dichos(&reloj), [cartelito(dibujo, mal, que)], "tras {tras}");
            assert!(reloj.avisos.borrow().is_empty(), "{que}, tras {tras}: {:?}", reloj.avisos.borrow());
        }
    }
}

/// Acaba antes de soltar Intro, o en cuanto se pide; y con la ventana a la vista
/// también se dice.
#[test]
fn si_acaba_enseguida_tambien_se_dice_una_vez() {
    for escondida in [true, false] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        mesa.ventana.escondida = escondida;
        con_la_caja(&mut mesa, &reloj, direccion());
        let acabado = sale(&mesa, direccion(), Fase::Fin(Final::Listo));
        {
            let mut v = mesa.vista.borrow_mut();
            (v.envio.lista, v.envio.envio) = (Some(lista(direccion())), None);
        }
        mesa.asentar();
        a_la_carrera(&mut mesa, acabado);
        reloj.apretadas.borrow_mut().push(INTRO);
        mesa.cuadro(tecla(Key::Enter));
        // Con Intro abajo se fue a otro programa: el aviso de Windows tampoco lo dice.
        for _ in 0..5 {
            let mut entrada = mesa.entrada(Vec::new());
            entrada.viewports.entry(ViewportId::ROOT).or_default().focused = Some(false);
            mesa.dibujar(entrada);
        }
        assert!(dichos(&reloj).is_empty(), "primero suelta Intro");
        reloj.apretadas.borrow_mut().clear();
        // En el pase en que se esconde, el cartelito aún no.
        let pide = pasan(&mut mesa, 1);
        assert_eq!(pide.contains(&SE_VA), escondida);
        assert!(dichos(&reloj).is_empty());
        pasan(&mut mesa, 5);
        assert_eq!(dichos(&reloj), [cartelito(Dibujo::Bien, false, "Llegó a tu celular")]);
        assert!(reloj.avisos.borrow().is_empty());
    }
}

#[test]
fn con_archivos_dice_acepta_y_el_final_lo_da_windows() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, archivos(&FOTOS));
    teclear(&mut mesa, Key::Enter);
    sale(&mesa, archivos(&FOTOS), Fase::Esperando);
    pasan(&mut mesa, 5);
    assert_eq!(dichos(&reloj), [cartelito(Dibujo::Celular, false, "Acepta en tu celular")]);
    cambia(&mesa, Fase::Fin(Final::Corte(None)));
    pasan(&mut mesa, 5);
    assert!(dichos(&reloj).is_empty());
    assert_eq!(*reloj.avisos.borrow(), ["Se cortó la conexión"]);

    // Contestó antes de que se viera esperando: lo dice el cartelito, y nadie más.
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, archivos(&FOTOS));
    teclear(&mut mesa, Key::Enter);
    sale(&mesa, archivos(&FOTOS), Fase::Fin(Final::Contesto(Contesto::NoALaVista)));
    pasan(&mut mesa, 5);
    assert_eq!(dichos(&reloj), [cartelito(Dibujo::Celular, true, "RustWaves no está a la vista en tu celular")]);
    assert!(reloj.avisos.borrow().is_empty());
}

#[test]
fn si_no_salio_se_dice_y_no_queda_la_caja() {
    for (otro, que) in [(false, "Tu celular no está conectado"), (true, "Otro celular tomó el lugar")] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        con_la_caja(&mut mesa, &reloj, direccion());
        teclear(&mut mesa, Key::Enter);
        assert_eq!(pedido(&mesa), ["ofrecer"]);
        {
            // La lista se conserva: sin descartarla, su caja volvería.
            let mut v = mesa.vista.borrow_mut();
            v.envio.no_salio = Some(NoSale::SinConexion);
            v.envio.lista.as_mut().expect("su lista").para = otro.then_some(Huella([9; 32]));
        }
        pasan(&mut mesa, 5);
        assert_eq!(dichos(&reloj), [cartelito(Dibujo::Celular, true, que)]);
        assert_eq!(pedido(&mesa), ["descartar"]);
    }
}

#[test]
fn lo_que_se_arrastra_despues_no_esconde_la_ventana() {
    for (como, pide) in [("soltar", "archivos 1"), ("pegar", "copiado"), ("tocar el pie", "repetir")] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        llamar(&mut mesa, &reloj);
        // Una carpeta copiada: se dice en el pie y la ventana se queda.
        let carpeta = Lista { fuera: Arc::new(vec![fuera("Fotos", PorQue::Carpeta)]), ..Lista::default() };
        mesa.vista.borrow_mut().envio.lista = Some(carpeta);
        mesa.asentar();
        assert_eq!(pie(&mut mesa), ["Las carpetas no: envía un .zip"]);
        assert!(!mesa.ventana.escondida);
        match como {
            "soltar" => soltar(&mut mesa, &["C:/Playa.jpg"]),
            "pegar" => pegar(&mut mesa, || panic!("fuera de un campo no se lee")),
            _ => {
                let mut cortado = sale(&mesa, archivos(&FOTOS), Fase::Fin(Final::Corte(None)));
                cortado.por_repetir = 3;
                mesa.vista.borrow_mut().envio.envio = Some(cortado);
                mesa.asentar();
                // Por su sitio, nunca por su texto.
                let suya = mesa.ctx.read_response(Id::unique("pie-enlace0")).expect("«Otra vez»").rect.center();
                mesa.tocar(suya.x, suya.y);
            }
        }
        assert_eq!(pedido(&mesa).last().map(String::as_str), Some(pide));
        mesa.vista.borrow_mut().envio.lista = Some(lista(archivos(&FOTOS)));
        mesa.asentar();
        let pide = teclear(&mut mesa, Key::Enter);
        assert_eq!(pedido(&mesa), ["ofrecer"], "{como}");
        sale(&mesa, archivos(&FOTOS), Fase::Esperando);
        assert!(!pide.contains(&SE_VA) && !pasan(&mut mesa, 5).contains(&SE_VA), "{como}");
        assert!(dichos(&reloj).is_empty(), "{como}");
    }
}

/// El motor atiende la orden cuando puede, y mientras tanto no enseña nada.
#[test]
fn la_orden_tarda_y_la_llamada_sigue() {
    for veces in [1, 2] {
        let (mut mesa, reloj) = con_teclas(|_| {});
        // La segunda ya encuentra la ventana a la vista, pero la trajo la primera.
        for _ in 0..veces {
            llamar(&mut mesa, &reloj);
        }
        pasan(&mut mesa, 2);
        mesa.vista.borrow_mut().envio.preparando = true;
        pasan(&mut mesa, 2);
        {
            let mut v = mesa.vista.borrow_mut();
            (v.envio.preparando, v.envio.lista) = (false, Some(lista(direccion())));
        }
        mesa.asentar();
        assert!(teclear(&mut mesa, Key::Enter).contains(&SE_VA), "{veces}");
        assert_eq!(pedido(&mesa).last().unwrap(), "ofrecer");
    }
}

/// Cuánto falta para el próximo cuadro si nadie toca nada.
fn proximo(mesa: &mut Mesa) -> Duration {
    pasan(mesa, 30);
    let entrada = mesa.entrada(Vec::new());
    let ventana = &mut mesa.ventana;
    let mut salida = mesa.ctx.run_ui(entrada, |ui| {
        ventana.seguir(ui.ctx());
        ventana.cuadro(ui);
    });
    salida.textures_delta.clear();
    salida.viewport_output[&ViewportId::ROOT].repaint_delay
}

#[test]
fn esperando_al_celular_no_se_pide_ningun_cuadro() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, direccion());
    teclear(&mut mesa, Key::Enter);
    sale(&mesa, direccion(), Fase::Esperando);
    assert_eq!(proximo(&mut mesa), Duration::MAX);
    // Y sigue pendiente de cómo acaba.
    cambia(&mesa, Fase::Fin(Final::Listo));
    pasan(&mut mesa, 1);
    assert_eq!(dichos(&reloj).len(), 1);
}

/// Al cerrar RustWaves se corta lo que hubiera: ya no viene al caso decirlo.
#[test]
fn cerrandose_no_dice_como_acabo() {
    let (mut mesa, reloj) = con_teclas(|_| {});
    con_la_caja(&mut mesa, &reloj, direccion());
    teclear(&mut mesa, Key::Enter);
    sale(&mesa, direccion(), Fase::Esperando);
    pasan(&mut mesa, 3);
    mesa.ventana.saliendo = Some(Instant::now());
    cambia(&mesa, Fase::Fin(Final::Corte(None)));
    pasan(&mut mesa, 3);
    assert!(dichos(&reloj).is_empty());
}

/// La lista de salidas quedaría encima de la caja, y Escape cerraría las dos.
#[test]
fn las_teclas_cierran_la_lista_de_salidas() {
    let (mut mesa, reloj) = con_teclas(|v| {
        (v.llegada, v.salidas_musica) = (Llegada::Suena, vec![aparato("Altavoces"), aparato("Monitor")]);
    });
    (mesa.ventana.pestana, mesa.ventana.del_celular) = (Pestana::Parlante, true);
    mesa.ventana.escondida = false;
    mesa.asentar();
    mesa.ventana.eligiendo_salida = true;
    mesa.asentar();
    assert!(mesa.ventana.eligiendo_salida);
    llamar(&mut mesa, &reloj);
    assert!(!mesa.ventana.eligiendo_salida);
}
