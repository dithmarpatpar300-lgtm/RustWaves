#[test]
fn en_esta_pc_se_puede_subir_la_prioridad_del_sonido() {
    assert!(std::thread::spawn(pc::prioridad::subir).join().unwrap());
}

#[cfg(windows)]
#[test]
fn todo_el_programa_sube_un_paso() {
    use windows::Win32::System::Threading::{ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass};
    assert!(pc::prioridad::subir_el_programa());
    // SAFETY: el identificador es el del propio programa y no se cierra.
    assert_eq!(unsafe { GetPriorityClass(GetCurrentProcess()) }, ABOVE_NORMAL_PRIORITY_CLASS.0);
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
