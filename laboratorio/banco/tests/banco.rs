use banco::{Informe, Opciones, correr};

fn mudo(segundos: u64, carga: bool) -> Informe {
    let opciones = Opciones { perdida: 5, deriva: 200, segundos, mudo: true, carga };
    let r = pc::prioridad::entorno().unwrap().block_on(correr(opciones, |_| {})).unwrap();
    println!("{r:?}");
    r
}

#[test]
fn el_sonido_cruza_el_enlace_aunque_se_pierdan_paquetes() {
    let r = mudo(8, false);
    // Cifras holgadas: aquí no se miden tiempos.
    assert!(r.sonadas > 100, "{r:?}");
    assert!(r.perdidas > 5, "{r:?}");
}

/// Mide tiempos y ocupa todos los núcleos un minuto.
#[test]
#[ignore = "a pedido: cargo test -p banco -- --ignored"]
fn un_minuto_con_la_pc_ocupada_sin_cortes() {
    let r = mudo(60, true);
    assert_eq!(r.vacios, 0, "{r:?}");
    assert!(r.p95_ms < 80.0, "{r:?}");
}
