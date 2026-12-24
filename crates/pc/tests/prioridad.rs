#[test]
fn en_esta_pc_se_puede_subir_la_prioridad_del_sonido() {
    assert!(std::thread::spawn(pc::prioridad::subir).join().unwrap());
}
