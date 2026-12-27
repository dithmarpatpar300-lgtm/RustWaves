#[test]
fn en_esta_pc_se_puede_subir_la_prioridad_del_sonido() {
    assert!(std::thread::spawn(pc::prioridad::subir).join().unwrap());
}

// Cada hilo que nace pide prioridad y no la devuelve: Windows guarda un identificador por cada uno.
#[test]
fn el_mismo_hilo_sirve_para_dos_lecturas_seguidas() {
    pc::prioridad::entorno().unwrap().block_on(async {
        let leer = || tokio::task::spawn_blocking(|| std::thread::current().id());
        let primera = leer().await.unwrap();
        // Algo más que el plazo entre lecturas de la batería (10 s).
        tokio::time::sleep(std::time::Duration::from_secs(11)).await;
        assert_eq!(leer().await.unwrap(), primera);
    });
}
