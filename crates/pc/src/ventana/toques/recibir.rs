//! Lo que llega del celular, tocado en la ventana entera.

use enlace::archivos::{Archivo as Suyo, Oferta};
use enlace::envios::{self, Fase};

use super::*;
use crate::envio::{EnMarcha, Lista, Pide as PideEnvio};

/// Una pregunta por dos fotos.
fn pregunta(par: Huella) -> EnMarcha {
    let foto = |nombre: &str| Suyo { nombre: nombre.into(), tamano: 1_000_000 };
    let envio = envios::Vista {
        n: 7,
        par,
        sale: false,
        oferta: Arc::new(Oferta::Archivos(vec![foto("Playa.jpg"), foto("Recibo.jpg")])),
        prohibidos: 0,
        aceptados: 0,
        fase: Fase::Preguntando,
        resultados: vec![None; 2],
        van: 0,
        total: 0,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    let para_contestar = Some(Duration::from_secs(47));
    EnMarcha { envio, para_contestar, nombres: Default::default(), antes: (0, 0), por_repetir: 0 }
}

fn pide(mesa: &Mesa) {
    let mut v = mesa.vista.borrow_mut();
    let par = v.huella.expect("sin celular");
    v.envio.envio = Some(pregunta(par));
}

#[test]
fn escondida_avisa_una_vez_y_al_abrirla_se_contesta() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.cerrar();
    mesa.cuadro(Vec::new());
    reloj.avisos.borrow_mut().clear();
    pide(&mesa);
    mesa.cuadro(Vec::new());
    mesa.cuadro(Vec::new());
    assert_eq!(*reloj.avisos.borrow(), ["ya: Uno quiere enviarte 2 fotos"]);
    reloj.pedidos.borrow_mut().push(Evento::Abrir);
    mesa.asentar();
    assert_eq!(*reloj.avisos.borrow(), ["ya: Uno quiere enviarte 2 fotos", "retirar"]);
    mesa.tocar_texto("Aceptar");
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Envio(PideEnvio::Contestar(7, Some(0b11)))]));
}

#[test]
fn a_la_vista_no_se_avisa_y_escape_rechaza_sin_salir_de_la_pagina() {
    let (mut mesa, reloj) = Mesa::con_reloj(|_| {});
    mesa.tocar(TUERCA.0, TUERCA.1);
    mesa.mandado();
    pide(&mesa);
    mesa.asentar();
    assert!(reloj.avisos.borrow().is_empty());
    mesa.tecla(Key::Escape);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Envio(PideEnvio::Contestar(7, None))]));
    assert_eq!(mesa.arriba(), Some(Pagina::Ajustes(Hoja::Portada)));
}

/// Escape deja de cambiar el nombre; lo que haya encima espera al siguiente.
#[test]
fn escape_en_el_nombre_no_contesta_lo_que_hay_encima() {
    for con_lista in [false, true] {
        let (mut mesa, _) = Mesa::nueva();
        mesa.ventana.sitio = Sitio::Celulares;
        mesa.asentar();
        mesa.tocar_texto("Cambiar nombre");
        if con_lista {
            let oferta = Some(Arc::new(Oferta::Texto { texto: "hola".into(), privado: false }));
            mesa.vista.borrow_mut().envio.lista = Some(Lista { oferta, ..Lista::default() });
        } else {
            pide(&mesa);
        }
        mesa.asentar();
        mesa.mandado();
        mesa.tecla(Key::Escape);
        assert!(mesa.mandado().is_empty(), "con lista: {con_lista}");
        assert!(!matches!(mesa.ventana.tarjeta, Tarjeta::Nombre(_)));
        mesa.tecla(Key::Escape);
        let no = |o: &Orden| matches!(o, Orden::Envio(PideEnvio::Contestar(7, None) | PideEnvio::Descartar));
        assert!(matches!(mesa.mandado().as_slice(), [uno] if no(uno)));
    }
}

#[test]
fn recibir_de_un_celular_se_quita_y_se_pone_en_celulares() {
    let (mut mesa, huella) = Mesa::nueva();
    mesa.tocar(523.0, 24.0);
    let dice = caja_de(&mut mesa, "Recibir archivos y enlaces");
    let abajo = caja_de(&mut mesa, "Los archivos siempre preguntan.");
    let x = caja_de(&mut mesa, "Olvidar").center().x + 58.0;
    let y = (dice.min.y + abajo.max.y) / 2.0;
    mesa.tocar(x, y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Recibe(h, false)] if *h == huella));
    mesa.vista.borrow_mut().fichas.get_mut(&huella).unwrap().no_recibe = true;
    mesa.tocar(x, y);
    assert!(matches!(mesa.mandado().as_slice(), [Orden::Recibe(h, true)] if *h == huella));
}
