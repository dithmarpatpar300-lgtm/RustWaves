//! «No lo pierdas»: lo que se suelta sin conexión y espera a su celular.

use super::*;
use crate::plataforma::relojes;

const SEGUNDO: Duration = Duration::from_secs(1);

fn ahora() -> Duration {
    relojes().0
}

/// Un celular emparejado que ya se fue.
async fn ido(pc: &Pc) -> Identidad {
    let yo = Identidad::nueva().unwrap();
    Celular::con(pc, &yo, true).await.se_va();
    sin_nadie(pc).await;
    yo
}

async fn sin_nadie(pc: &Pc) {
    pc.hasta("sin nadie", |_| pc.traspaso.envios.conectado().is_none()).await;
}

/// Suelta esos sin conexión y espera a que quede esperando.
async fn suelta(pc: &Pc, yo: &Identidad, rutas: Vec<PathBuf>) {
    pc.traspaso.hacer_para(Some(yo.huella()), Pide::Archivos(rutas));
    pc.hasta("que espere", Vista::esperando).await;
}

async fn vuelve(pc: &Pc, yo: &Identidad) -> Celular {
    Celular::entrar(pc, yo, false, Some(CAP_ENVIAR)).await
}

/// Con el celular dentro y sin nada en marcha.
async fn espera_otra_vez(pc: &Pc) {
    pc.hasta("vuelve a esperar", |v| v.esperando() && v.envio.is_none() && como(pc) == Some(Como::Espera)).await;
}

fn como(pc: &Pc) -> Option<Como> {
    cerrojo(&pc.traspaso.datos).espera.as_ref().map(|e| e.como)
}

fn hasta(pc: &Pc) -> Duration {
    cerrojo(&pc.traspaso.datos).espera.as_ref().expect("algo espera").hasta
}

fn tanda(pc: &Pc) -> u64 {
    cerrojo(&pc.traspaso.datos).espera.as_ref().expect("algo espera").tanda
}

/// Los archivos de esa oferta: nombre y tamaño.
fn suyos(v: &envios::Vista) -> Vec<(String, u64)> {
    let Oferta::Archivos(archivos) = &*v.oferta else { panic!("no son archivos") };
    archivos.iter().map(|a| (a.nombre.clone(), a.tamano)).collect()
}

/// Un rato, para que lo que no debe pasar tenga tiempo de pasar.
async fn nada_llega(pc: &Pc, celular: &Celular, que: &str) {
    sleep(Duration::from_millis(150)).await;
    pc.sin_hilos().await;
    assert!(celular.envios.ver().is_none(), "{que}");
}

#[test]
fn lo_soltado_sin_conexion_sale_al_entrar_su_celular() {
    correr(async {
        let pc = Pc::nueva("espera", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let v = pc.traspaso.ver();
        assert_eq!(v.espera, Some(EnEspera { par: yo.huella(), vencido: false, conectado: false }));
        assert_eq!((v.no_salio, v.no_se_puede, v.lista.is_none()), (None, Some(NoSale::Ocupado), true));
        let celular = vuelve(&pc, &yo).await;
        let n = celular.pregunta().await.n;
        assert!(pc.traspaso.ver().a_medias());
        celular.acepta(n, 1, None);
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, e.llegaron(), e.por_repetir), (Final::Listo, (1, 1), 0));
        assert_eq!(cerrojo(&celular.tiene)[&0], b"uno");
        assert!(pc.traspaso.ver().espera.is_none(), "no se manda dos veces");
    });
}

#[test]
fn espera_al_equipo_y_no_a_la_conexion() {
    correr(async {
        let pc = Pc::nueva("espera-equipo", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let celular = Celular::entrar(&pc, &yo, false, None).await;
        pc.hasta("conectado", |_| pc.traspaso.envios.conectado() == Some(yo.huella())).await;
        pc.traspaso.mirar_espera(ahora());
        nada_llega(&pc, &celular, "aún no dijo qué es").await;
        let v = pc.traspaso.ver();
        assert!(v.esperando() && v.no_salio.is_none(), "{v:?}");
        // Lo dice, y sale sin el reloj.
        celular.sesion.enviar(soy(CAP_ENVIAR)).unwrap();
        celular.pregunta().await;
    });
}

#[test]
fn lo_que_espera_no_sale_hacia_otro_celular() {
    correr(async {
        let pc = Pc::nueva("espera-otro", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let ajeno = Celular::entrar(&pc, &Identidad::nueva().unwrap(), true, Some(CAP_ENVIAR)).await;
        pc.hasta("el otro", |_| pc.traspaso.envios.puede_enviar().is_ok()).await;
        pc.traspaso.mirar_espera(ahora() + SEGUNDO);
        nada_llega(&pc, &ajeno, "era de otro").await;
        assert!(pc.traspaso.ver().esperando());
        // Ni él puede recibir nada hasta quitarlo.
        pc.traspaso.hacer(Pide::Archivos(vec![pc.archivo("b.pdf", b"dos")]));
        pc.hasta("uno a la vez", |v| v.no_salio == Some(NoSale::Ocupado)).await;
        nada_llega(&pc, &ajeno, "hay uno esperando").await;
        pc.traspaso.hacer(Pide::Descartar);
        ajeno.se_va();
        sin_nadie(&pc).await;
        let celular = vuelve(&pc, &yo).await;
        assert_eq!(suyos(&celular.pregunta().await), [("a.pdf".into(), 3)]);
    });
}

/// Lo que ya acabó no tapa lo que espera; un enlace sin cerrar, ni se pierde ni se pisa.
#[test]
fn lo_que_habia_antes_deja_sitio_a_lo_que_espera() {
    correr(async {
        let pc = Pc::nueva("espera-antes", |_| {});
        let yo = Identidad::nueva().unwrap();
        let celular = Celular::con(&pc, &yo, true).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        pc.traspaso.hacer(Pide::Archivos(vec![ruta.clone()]));
        celular.pregunta_con(Some(Respuesta::Rechazado)).await;
        pc.acaba().await;
        celular.se_va();
        sin_nadie(&pc).await;
        suelta(&pc, &yo, vec![ruta.clone()]).await;
        assert!(pc.traspaso.ver().envio.is_none());
        pc.traspaso.hacer(Pide::OlvidarEspera);

        let celular = Celular::con(&pc, &yo, false).await;
        celular.envios.ofrecer(Oferta::Enlace("https://ejemplo.pe/".into())).unwrap();
        let n = pc.en(Fase::ALaVista).await.envio.n;
        celular.se_va();
        sin_nadie(&pc).await;
        suelta(&pc, &yo, vec![ruta]).await;
        let celular = vuelve(&pc, &yo).await;
        pc.hasta("dentro", |_| pc.traspaso.envios.conectado().is_some()).await;
        nada_llega(&pc, &celular, "hay un enlace a la vista").await;
        assert_eq!(pc.en(Fase::ALaVista).await.envio.n, n);
        // Cerrado, sale con el reloj.
        pc.traspaso.hacer(Pide::Visto(n));
        pc.traspaso.mirar_espera(ahora());
        celular.pregunta().await;
    });
}

/// El selector tarda lo que quiera, y se puede confirmar después.
#[test]
fn lo_elegido_despues_no_reemplaza_lo_que_espera() {
    correr(async {
        let pc = Pc::nueva("espera-elegido", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let otro = pc.archivo("b.pdf", b"dos");
        pc.traspaso.preparar_para(Some(yo.huella()), false, move || Copiado::Archivos(vec![otro]));
        let v = pc.hasta("uno a la vez", |v| v.no_salio.is_some()).await;
        assert_eq!((v.no_salio, v.esperando()), (Some(NoSale::Ocupado), true));
        assert!(v.lista.is_some_and(|l| l.oferta.is_some()), "se conserva");
        let celular = vuelve(&pc, &yo).await;
        assert_eq!(suyos(&celular.pregunta().await), [("a.pdf".into(), 3)]);
        // Y con «Otra vez» de uno que acabó.
        let pc = Pc::nueva("espera-repetir", |_| {});
        let yo = Identidad::nueva().unwrap();
        let celular = Celular::con(&pc, &yo, true).await;
        pc.traspaso.hacer(Pide::Archivos(vec![pc.archivo("c.pdf", b"tres")]));
        celular.pregunta_con(Some(Respuesta::NadieContesto)).await;
        assert_eq!(pc.acaba().await.1.por_repetir, 1);
        let ajeno = Huella([9; 32]);
        cerrojo(&pc.traspaso.datos).espera = Some(Espera {
            tanda: 1,
            par: ajeno,
            oferta: Oferta::Enlace("https://ejemplo.pe/".into()),
            cosas: Vec::new(),
            hasta: ahora() + ESPERA,
            no_antes: Duration::ZERO,
            conectado: false,
            como: Como::Espera,
        });
        pc.traspaso.hacer(Pide::Repetir);
        pc.hasta("uno a la vez", |v| v.no_salio == Some(NoSale::Ocupado) && !v.preparando).await;
        pc.sin_hilos().await;
        assert!(pc.traspaso.ver().espera.is_some_and(|e| e.par == ajeno) && !pc.traspaso.ver().a_medias());
    });
}

#[test]
fn si_no_pudo_ensenarla_se_intenta_otra_vez() {
    correr(async {
        let pc = Pc::nueva("espera-reintenta", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let plazo = hasta(&pc);
        let celular = vuelve(&pc, &yo).await;
        for no in [Respuesta::NoALaVista, Respuesta::Ocupado] {
            let n = celular.pregunta_con(Some(no)).await;
            espera_otra_vez(&pc).await;
            assert_eq!(hasta(&pc), plazo, "los mismos 10 minutos");
            pc.traspaso.mirar_espera(ahora() + 9 * SEGUNDO);
            sleep(Duration::from_millis(600)).await;
            assert_eq!(celular.envios.ver().map(|v| v.n), Some(n), "{no:?}: antes de 10 s, no");
            assert!(pc.traspaso.ver().envio.is_none());
            pc.traspaso.mirar_espera(ahora() + 11 * SEGUNDO);
        }
        // Se corta con la pregunta puesta: vuelve a esperar, y al volver sale en el momento.
        celular.pregunta().await;
        celular.se_va();
        espera_otra_vez(&pc).await;
        assert_eq!(hasta(&pc), plazo);
        let celular = vuelve(&pc, &yo).await;
        // También si acababa de decir que no a la vista.
        celular.pregunta_con(Some(Respuesta::NoALaVista)).await;
        espera_otra_vez(&pc).await;
        celular.se_va();
        sin_nadie(&pc).await;
        let celular = vuelve(&pc, &yo).await;
        let n = celular.pregunta().await.n;
        celular.acepta(n, 1, None);
        assert_eq!(pc.acaba().await.1.llegaron(), (1, 1));
    });
}

#[test]
fn si_dice_que_no_no_se_insiste() {
    correr(async {
        let pc = Pc::nueva("espera-no", |_| {});
        let yo = ido(&pc).await;
        for no in [
            Respuesta::Rechazado,
            Respuesta::NadieContesto,
            Respuesta::NoRecibo,
            Respuesta::EnPausa(60),
            Respuesta::SinEspacio(5),
        ] {
            suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
            let celular = vuelve(&pc, &yo).await;
            let n = celular.pregunta_con(Some(no)).await;
            let (fin, e) = pc.acaba().await;
            assert_eq!(fin, Final::Contesto(no));
            assert!(pc.traspaso.ver().espera.is_none(), "{no:?}");
            pc.traspaso.mirar_espera(ahora() + 20 * SEGUNDO);
            sleep(Duration::from_millis(150)).await;
            assert_eq!(celular.envios.ver().map(|v| v.n), Some(n), "{no:?}: no se insiste");
            pc.traspaso.hacer(Pide::Visto(e.envio.n));
            celular.se_va();
            sin_nadie(&pc).await;
        }
    });
}

/// Solo espera lo que se soltó sin conexión.
#[test]
fn lo_soltado_con_el_celular_dentro_acaba_como_hoy() {
    correr(async {
        let pc = Pc::nueva("espera-dentro", |_| {});
        let yo = Identidad::nueva().unwrap();
        let celular = Celular::con(&pc, &yo, true).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        for no in [Respuesta::NoALaVista, Respuesta::Ocupado] {
            pc.traspaso.hacer_para(Some(yo.huella()), Pide::Archivos(vec![ruta.clone()]));
            celular.pregunta_con(Some(no)).await;
            let (fin, e) = pc.acaba().await;
            assert_eq!((fin, e.por_repetir), (Final::Contesto(no), 1));
            assert!(pc.traspaso.ver().espera.is_none());
            sleep(Duration::from_millis(600)).await;
        }
        pc.traspaso.hacer_para(Some(yo.huella()), Pide::Archivos(vec![ruta]));
        celular.pregunta().await;
        celular.se_va();
        assert!(matches!(pc.acaba().await.0, Final::Corte(_)));
        assert!(pc.traspaso.ver().espera.is_none());
    });
}

#[test]
fn a_los_diez_minutos_vence_y_otra_vez_empieza_otros_diez() {
    correr(async {
        let pc = Pc::nueva("espera-vence", |_| {});
        let callada = Mutex::default();
        let en_uso = || crate::motor::en_uso(&callada, &pc.traspaso);
        let yo = ido(&pc).await;
        let antes = ahora();
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        assert!(hasta(&pc) >= antes + ESPERA && hasta(&pc) <= ahora() + ESPERA);
        pc.traspaso.mirar_espera(hasta(&pc) - SEGUNDO);
        assert!(pc.traspaso.ver().esperando() && en_uso());
        pc.traspaso.mirar_espera(hasta(&pc));
        assert_eq!(pc.traspaso.ver().espera, Some(EnEspera { par: yo.huella(), vencido: true, conectado: false }));
        assert!(!en_uso() && pc.traspaso.ver().no_se_puede == Some(NoSale::SinConexion));
        // Otros diez, enteros.
        let antes = ahora();
        pc.traspaso.hacer(Pide::OtraEspera);
        assert!(pc.traspaso.ver().esperando() && hasta(&pc) >= antes + ESPERA);
        pc.traspaso.mirar_espera(hasta(&pc));
        // Vencido no sale solo, aunque entre.
        let celular = vuelve(&pc, &yo).await;
        pc.hasta("dentro", |_| pc.traspaso.envios.puede_enviar().is_ok()).await;
        pc.traspaso.mirar_espera(ahora());
        nada_llega(&pc, &celular, "venció").await;
        pc.traspaso.hacer(Pide::OtraEspera);
        celular.pregunta().await;
    });
}

#[test]
fn si_la_pc_durmio_de_mas_no_envia_al_despertar() {
    correr(async {
        let pc = Pc::nueva("espera-durmio", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        cerrojo(&pc.traspaso.datos).espera.as_mut().unwrap().hasta = ahora();
        // El celular llega antes que el reloj.
        let celular = vuelve(&pc, &yo).await;
        pc.hasta("vencido", |v| v.espera.is_some_and(|e| e.vencido)).await;
        nada_llega(&pc, &celular, "venció dormida").await;
        // Y si durmió mientras medía.
        pc.traspaso.hacer(Pide::OtraEspera);
        celular.pregunta_con(Some(Respuesta::NoALaVista)).await;
        espera_otra_vez(&pc).await;
        {
            let mut d = cerrojo(&pc.traspaso.datos);
            let e = d.espera.as_mut().unwrap();
            (e.como, e.hasta) = (Como::Ofrece, ahora());
        }
        pc.traspaso.sacar_lo_que_espera(tanda(&pc), Armado::de_rutas(&[pc.c.join("a.pdf")]));
        assert!(pc.traspaso.ver().espera.is_some_and(|e| e.vencido) && pc.traspaso.ver().envio.is_none());
    });
}

#[test]
fn con_la_pregunta_puesta_los_diez_minutos_no_la_cortan() {
    correr(async {
        let pc = Pc::nueva("espera-puesta", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let plazo = hasta(&pc);
        let celular = vuelve(&pc, &yo).await;
        let n = celular.pregunta().await.n;
        pc.traspaso.mirar_espera(plazo + 60 * SEGUNDO);
        let v = pc.traspaso.ver();
        assert!(v.a_medias() && v.espera.is_none_or(|e| !e.vencido));
        celular.acepta(n, 1, None);
        assert_eq!(pc.acaba().await.1.llegaron(), (1, 1));
        assert!(pc.traspaso.ver().espera.is_none());
    });
}

#[test]
fn se_mira_otra_vez_antes_de_enviarlo() {
    correr(async {
        let pc = Pc::nueva("espera-mira", |_| {});
        let yo = ido(&pc).await;
        // Ya no está: se dice cuál y no llega nada.
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        fs::remove_file(pc.c.join("a.pdf")).unwrap();
        let celular = vuelve(&pc, &yo).await;
        let v = pc.hasta("no está", |v| v.lista.is_some()).await;
        let lista = v.lista.unwrap();
        assert!(lista.oferta.is_none() && *lista.fuera == [Fuera { nombre: "a.pdf".into(), por: PorQue::NoSeLeyo }]);
        assert!(v.espera.is_none() && v.no_salio.is_none());
        nada_llega(&pc, &celular, "no está").await;
        pc.traspaso.hacer(Pide::Descartar);
        celular.se_va();
        sin_nadie(&pc).await;

        // De tres falta uno, y otro cambió: van dos, como están ahora.
        let tres = [("1.pdf", "uno"), ("2.pdf", "dos"), ("3.pdf", "tres")].map(|(n, b)| pc.archivo(n, b.as_bytes()));
        suelta(&pc, &yo, tres.to_vec()).await;
        fs::remove_file(&tres[1]).unwrap();
        pc.archivo("3.pdf", b"mucho mejor");
        let celular = vuelve(&pc, &yo).await;
        let v = celular.pregunta().await;
        assert_eq!(suyos(&v), [("1.pdf".into(), 3), ("3.pdf".into(), 11)]);
        celular.acepta(v.n, 0b11, None);
        assert_eq!(pc.acaba().await.1.llegaron(), (2, 3));
        assert_eq!(cerrojo(&celular.tiene)[&1], b"mucho mejor");
    });
}

#[test]
fn lo_copiado_no_espera_aunque_sean_archivos() {
    correr(async {
        let pc = Pc::nueva("espera-copiado", |_| {});
        let yo = ido(&pc).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        pc.traspaso.preparar_para(Some(yo.huella()), true, move || Copiado::Archivos(vec![ruta]));
        pc.hasta("la lista", |v| v.lista.is_some()).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert_eq!((v.no_salio, v.espera), (Some(NoSale::SinConexion), None));
        assert!(v.lista.is_some());
    });
}

#[test]
fn lo_que_se_confirma_espera_despues_de_confirmarlo() {
    correr(async {
        let pc = Pc::nueva("espera-confirma", |_| {});
        let yo = ido(&pc).await;
        let cuatro = ["1.jpg", "2.jpg", "3.jpg", "4.jpg"].map(|n| pc.archivo(n, b"x"));
        pc.traspaso.hacer_para(Some(yo.huella()), Pide::Archivos(cuatro.to_vec()));
        let v = pc.hasta("la lista", |v| v.lista.is_some()).await;
        assert_eq!((v.lista.unwrap().para, v.espera), (Some(yo.huella()), None));
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert!(v.esperando() && v.lista.is_none() && v.no_salio.is_none());
        let celular = vuelve(&pc, &yo).await;
        assert_eq!(suyos(&celular.pregunta().await).len(), 4);
        celular.se_va();

        // La página de un `.url`, también, y sin leerlo otra vez.
        let pc = Pc::nueva("espera-url", |_| {});
        let yo = ido(&pc).await;
        let url = pc.archivo("pagina.url", b"[InternetShortcut]\r\nURL=https://ejemplo.pe/\r\n");
        pc.traspaso.hacer_para(Some(yo.huella()), Pide::Archivos(vec![url.clone()]));
        pc.hasta("la lista", |v| v.lista.is_some()).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        fs::remove_file(url).unwrap();
        let celular = vuelve(&pc, &yo).await;
        assert_eq!(*celular.pregunta().await.oferta, Oferta::Enlace("https://ejemplo.pe/".into()));
    });
}

#[test]
fn quitarlo_olvidar_el_celular_o_salir_lo_borra() {
    correr(async {
        let pc = Pc::nueva("espera-quitar", |_| {});
        let yo = ido(&pc).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        type Quita = fn(&Arc<Traspaso>, &Huella);
        let quitar: [Quita; 3] =
            [|t, _| t.hacer(Pide::OlvidarEspera), |t, h| t.olvidar(h), |t, _| t.cortar()];
        for (i, quita) in quitar.into_iter().enumerate() {
            suelta(&pc, &yo, vec![ruta.clone()]).await;
            pc.traspaso.olvidar(&Huella([9; 32]));
            assert!(pc.traspaso.ver().esperando(), "se olvidó a otro");
            quita(&pc.traspaso, &yo.huella());
            assert!(pc.traspaso.ver().espera.is_none(), "{i}");
            let celular = vuelve(&pc, &yo).await;
            pc.hasta("dentro", |v| v.no_se_puede.is_none()).await;
            pc.traspaso.mirar_espera(ahora());
            nada_llega(&pc, &celular, "se quitó").await;
            celular.se_va();
            sin_nadie(&pc).await;
        }
    });
}

/// Olvidar un celular borra también lo que aún se mide o se confirma para él, y solo eso.
#[test]
fn olvidar_el_celular_borra_lo_que_se_prepara_para_el() {
    correr(async {
        let pc = Pc::nueva("espera-olvida", |_| {});
        let yo = ido(&pc).await;
        let (suyo, ajeno) = (yo.huella(), Huella([9; 32]));
        let ruta = pc.archivo("a.pdf", b"uno");
        for olvidado in [ajeno, suyo] {
            let (suelta, sigue) = mpsc::channel::<()>();
            let rutas = vec![ruta.clone()];
            pc.traspaso.preparar_para(Some(suyo), false, move || {
                _ = sigue.recv();
                Copiado::Archivos(rutas)
            });
            pc.traspaso.olvidar(&olvidado);
            assert_eq!(pc.traspaso.ver().preparando, olvidado == ajeno);
            drop(suelta);
            pc.sin_hilos().await;
            assert_eq!(pc.traspaso.ver().esperando(), olvidado == ajeno);
            pc.traspaso.hacer(Pide::OlvidarEspera);
        }
        // Con la lista a la vista, sin confirmar.
        let cuatro = ["1.jpg", "2.jpg", "3.jpg", "4.jpg"].map(|n| pc.archivo(n, b"x"));
        pc.traspaso.hacer_para(Some(suyo), Pide::Archivos(cuatro.to_vec()));
        pc.hasta("la lista", |v| v.lista.is_some()).await;
        pc.traspaso.olvidar(&ajeno);
        assert!(pc.traspaso.ver().lista.is_some(), "se olvidó a otro");
        pc.traspaso.olvidar(&suyo);
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert!(v.lista.is_none() && v.espera.is_none(), "{v:?}");
    });
}

/// Lo que espera no tapa lo que acaba de llegar: «Guardado» y «Copiar» se quedan su rato.
#[test]
fn lo_recien_llegado_se_puede_leer_antes_de_que_salga_lo_que_espera() {
    correr(async {
        let pc = Pc::nueva("espera-llego", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let celular = vuelve(&pc, &yo).await;
        celular.pregunta_con(Some(Respuesta::Ocupado)).await;
        espera_otra_vez(&pc).await;
        // Tenía otra hoja abierta: manda su foto.
        celular.manda(&[("Playa.jpg", Some(b"una"))]);
        let n = pc.en(Fase::Preguntando).await.envio.n;
        pc.traspaso.hacer(Pide::Contestar(n, PIDE_TODO));
        assert_eq!(pc.acaba().await.0, Final::Listo);
        celular.acaba().await;
        pc.traspaso.mirar_espera(ahora() + 11 * SEGUNDO);
        pc.sin_hilos().await;
        let v = pc.traspaso.ver();
        assert_eq!((v.envio.map(|e| e.envio.n), v.espera.is_some()), (Some(n), true), "se tapó lo que llegó");
        // Pasado su rato, sale con el reloj.
        cerrojo(&pc.traspaso.datos).fase.as_mut().unwrap().2 -= PARA_LEERLO;
        pc.traspaso.mirar_espera(ahora() + 11 * SEGUNDO);
        assert_eq!(suyos(&celular.pregunta().await), [("a.pdf".into(), 3)]);
    });
}

/// Lo que venció se olvida al enviar otra cosa: no vuelve a salir cuando esa llega.
#[test]
fn enviar_otra_cosa_olvida_lo_que_vencio() {
    correr(async {
        let pc = Pc::nueva("espera-vencio", |_| {});
        let yo = ido(&pc).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        suelta(&pc, &yo, vec![ruta.clone()]).await;
        pc.traspaso.mirar_espera(hasta(&pc));
        assert!(como(&pc) == Some(Como::Vencio));
        let celular = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Archivos(vec![ruta]));
        let n = celular.pregunta().await.n;
        celular.acepta(n, 1, None);
        let (fin, e) = pc.acaba().await;
        assert_eq!(fin, Final::Listo);
        pc.traspaso.hacer(Pide::Visto(e.envio.n));
        assert!(pc.traspaso.ver().espera.is_none(), "«no se conectó», y ya llegó");
    });
}

/// La vista se suelta antes de mirar el envío: nadie espera uno con el otro tomado.
#[test]
fn mirar_si_esta_en_uso_no_toma_los_dos_cerrojos() {
    let (vista, traspaso) = (Mutex::default(), Traspaso::sin_ventana());
    let datos = cerrojo(&traspaso.datos);
    thread::scope(|s| {
        let mira = s.spawn(|| motor::en_uso(&vista, &traspaso));
        thread::sleep(Duration::from_millis(200));
        let libre = vista.try_lock().is_ok();
        drop(datos);
        assert!(!mira.join().unwrap() && libre);
    });
}

/// La × mientras el disco mide, y «Otra vez» con el hilo de antes aún midiendo.
#[test]
fn lo_quitado_mientras_se_mide_no_sale() {
    correr(async {
        let pc = Pc::nueva("espera-mide", |_| {});
        let yo = ido(&pc).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        suelta(&pc, &yo, vec![ruta.clone()]).await;
        let celular = vuelve(&pc, &yo).await;
        celular.pregunta_con(Some(Respuesta::NoALaVista)).await;
        espera_otra_vez(&pc).await;
        let n = celular.envios.ver().map(|v| v.n);
        let ofrece = |que| {
            let mut d = cerrojo(&pc.traspaso.datos);
            let e = d.espera.as_mut().unwrap();
            e.como = que;
            e.tanda
        };
        let vieja = ofrece(Como::Vencio);
        pc.traspaso.hacer(Pide::OtraEspera);
        celular.hasta("otra", |v| Some(v.n) != n && v.fase == Fase::Mirando).await;
        celular.pregunta_con(Some(Respuesta::NoALaVista)).await;
        espera_otra_vez(&pc).await;
        let n = celular.envios.ver().map(|v| v.n);
        // El hilo viejo acaba de medir cuando ya se mide la nueva.
        ofrece(Como::Ofrece);
        pc.traspaso.sacar_lo_que_espera(vieja, Armado::de_rutas(std::slice::from_ref(&ruta)));
        assert!(pc.traspaso.ver().envio.is_none(), "lo mismo dos veces");
        let suya = tanda(&pc);
        pc.traspaso.hacer(Pide::OlvidarEspera);
        pc.traspaso.sacar_lo_que_espera(suya, Armado::de_rutas(&[ruta]));
        sleep(Duration::from_millis(600)).await;
        assert!(pc.traspaso.ver().envio.is_none(), "se quitó");
        assert_eq!(celular.envios.ver().map(|v| v.n), n);
    });
}

/// Se cortó mientras medía: sigue esperando y sale al volver.
#[test]
fn si_se_corta_mientras_se_mide_sigue_esperando() {
    correr(async {
        let pc = Pc::nueva("espera-corta", |_| {});
        let yo = ido(&pc).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        suelta(&pc, &yo, vec![ruta.clone()]).await;
        cerrojo(&pc.traspaso.datos).espera.as_mut().unwrap().como = Como::Ofrece;
        pc.traspaso.sacar_lo_que_espera(tanda(&pc), Armado::de_rutas(&[ruta]));
        assert!(como(&pc) == Some(Como::Espera) && pc.traspaso.ver().no_salio.is_none());
        vuelve(&pc, &yo).await.pregunta().await;
    });
}

#[test]
fn una_app_que_no_sabe_recibir_lo_dice() {
    correr(async {
        for sabe in [Some(0), None] {
            let pc = Pc::nueva("espera-no-sabe", |_| {});
            let yo = ido(&pc).await;
            suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
            let _celular = Celular::entrar(&pc, &yo, false, sabe).await;
            pc.hasta("conectado", |_| pc.traspaso.envios.conectado().is_some()).await;
            if sabe.is_none() {
                // Como la red, al rato de no saber nada de él.
                pc.traspaso.equipo(None);
            }
            pc.hasta("no sabe", |v| v.no_salio == Some(NoSale::NoSabe) && v.espera.is_none()).await;
        }
    });
}

#[test]
fn la_actualizacion_no_olvida_lo_que_espera() {
    correr(async {
        let pc = Pc::nueva("espera-actualiza", |_| {});
        let callada = Mutex::default();
        let en_uso = || crate::motor::en_uso(&callada, &pc.traspaso);
        let yo = ido(&pc).await;
        assert!(!en_uso());
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        assert!(en_uso(), "la actualización lo olvidaría");
        pc.traspaso.hacer(Pide::OlvidarEspera);
        assert!(!en_uso());
    });
}

/// Entre que se conecta y dice qué es, lo soltado se queda: todavía no se sabe si sabe.
#[test]
fn lo_soltado_recien_conectado_espera_a_que_diga_que_es() {
    correr(async {
        for sabe in [Some(CAP_ENVIAR), Some(0), None] {
            let pc = Pc::nueva("espera-recien", |_| {});
            let yo = Identidad::nueva().unwrap();
            let celular = Celular::entrar(&pc, &yo, true, None).await;
            pc.hasta("conectado", |_| pc.traspaso.envios.conectado().is_some()).await;
            let ruta = pc.archivo("a.pdf", b"uno");
            pc.traspaso.hacer(Pide::Archivos(vec![ruta.clone()]));
            let v = pc.hasta("que espere", |v| v.esperando() || v.no_salio.is_some()).await;
            assert_eq!((v.esperando(), v.no_salio), (true, None), "{sabe:?}: aún no lo dijo");
            pc.traspaso.mirar_espera(ahora());
            nada_llega(&pc, &celular, "aún no dijo qué es").await;
            match sabe {
                Some(sabe) => celular.sesion.enviar(soy(sabe)).unwrap(),
                // Como la red, al rato de no saber nada de él.
                None => pc.traspaso.equipo(None),
            }
            if sabe == Some(CAP_ENVIAR) {
                assert_eq!(suyos(&celular.pregunta().await), [("a.pdf".into(), 3)]);
                continue;
            }
            let no_sabe = |v: &Vista| v.no_salio == Some(NoSale::NoSabe) && v.espera.is_none();
            pc.hasta("no sabe", no_sabe).await;
            // Ya lo dijo: lo que venga después no espera ni un momento.
            pc.traspaso.hacer(Pide::Archivos(vec![ruta]));
            pc.sin_hilos().await;
            assert!(no_sabe(&pc.traspaso.ver()), "{:?}", pc.traspaso.ver());
            // Lo dijo justo cuando algo se quedaba esperándolo: lo ve el reloj.
            pc.traspaso.que_espere(yo.huella(), Oferta::Enlace("https://ejemplo.pe/".into()), Vec::new());
            pc.traspaso.mirar_espera(ahora());
            assert!(no_sabe(&pc.traspaso.ver()), "diez minutos para nada");
        }
    });
}

/// Lo copiado no espera: sigue diciendo lo de siempre.
#[test]
fn lo_copiado_recien_conectado_no_espera() {
    correr(async {
        let pc = Pc::nueva("espera-recien-copiado", |_| {});
        let _celular = Celular::entrar(&pc, &Identidad::nueva().unwrap(), true, None).await;
        pc.hasta("conectado", |_| pc.traspaso.envios.conectado().is_some()).await;
        let ruta = pc.archivo("a.pdf", b"uno");
        pc.traspaso.preparar(true, move || Copiado::Archivos(vec![ruta]));
        pc.hasta("la lista", |v| v.lista.is_some()).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert_eq!((v.no_salio, v.espera), (Some(NoSale::NoSabe), None));
    });
}

/// «No se conectó» solo se dice si es verdad.
#[test]
fn al_vencer_se_sabe_si_el_celular_estuvo() {
    correr(async {
        let pc = Pc::nueva("espera-estuvo", |_| {});
        let yo = ido(&pc).await;
        let vencio = || {
            pc.traspaso.mirar_espera(hasta(&pc));
            let e = pc.traspaso.ver().espera.expect("algo venció");
            assert!(e.vencido);
            e.conectado
        };
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        assert!(!vencio(), "nunca entró");
        // Se le ofreció, aunque al vencer ya no esté.
        pc.traspaso.hacer(Pide::OtraEspera);
        let celular = vuelve(&pc, &yo).await;
        celular.pregunta_con(Some(Respuesta::NoALaVista)).await;
        espera_otra_vez(&pc).await;
        celular.se_va();
        sin_nadie(&pc).await;
        assert!(vencio(), "contestó que no estaba a la vista");
        // «Otra vez» son otros diez minutos, y en esos no vino.
        pc.traspaso.hacer(Pide::OtraEspera);
        assert!(!vencio(), "eso fue antes");
        // Dentro al vencer, sin que se le llegara a ofrecer.
        pc.traspaso.hacer(Pide::OtraEspera);
        let _celular = Celular::entrar(&pc, &yo, false, None).await;
        pc.hasta("conectado", |_| pc.traspaso.envios.conectado().is_some()).await;
        assert!(vencio(), "está conectado");
        // Otro que esté no cuenta.
        let pc = Pc::nueva("espera-estuvo-otro", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("a.pdf", b"uno")]).await;
        let _ajeno = Celular::entrar(&pc, &Identidad::nueva().unwrap(), true, Some(CAP_ENVIAR)).await;
        pc.hasta("el otro", |_| pc.traspaso.envios.conectado().is_some()).await;
        pc.traspaso.mirar_espera(hasta(&pc));
        assert_eq!(pc.traspaso.ver().espera, Some(EnEspera { par: yo.huella(), vencido: true, conectado: false }));
    });
}

#[test]
fn el_aviso_del_vencido_sale_una_vez() {
    let con = |vencido, conectado| {
        let espera = Some(EnEspera { par: Huella([7; 32]), vencido, conectado });
        motor::Vista { envio: Vista { espera, ..Vista::default() }, ..motor::Vista::default() }
    };
    for (conectado, idioma, titulo, que) in [
        (false, Idioma::Es, "Tu celular no se conectó", "Haz clic para verlo."),
        (false, Idioma::En, "Your phone didn't connect", "Click to see it."),
        (true, Idioma::Es, "RustWaves no está a la vista en tu celular", "Haz clic para verlo."),
        (true, Idioma::En, "RustWaves isn't on screen on your phone", "Click to see it."),
    ] {
        let (espera, vencio) = (con(false, conectado), con(true, conectado));
        let mut a = Avisado::default();
        let sale = Toca::Avisar(titulo.into(), que);
        assert_eq!(a.toca(&espera, idioma, false), Toca::Nada, "esperar no se avisa");
        assert_eq!(a.toca(&vencio, idioma, false), sale);
        assert_eq!(a.toca(&vencio, idioma, false), Toca::Nada, "una vez");
        assert_eq!(a.toca(&vencio, idioma, true), Toca::Retirar);
        assert_eq!(a.toca(&vencio, idioma, false), Toca::Nada);
        // «Otra vez», y vuelve a vencer.
        assert_eq!(a.toca(&espera, idioma, false), Toca::Nada);
        assert_eq!(a.toca(&vencio, idioma, false), sale);
        // Con la ventana delante, no.
        assert_eq!(Avisado::default().toca(&vencio, idioma, true), Toca::Nada);
    }
}

/// Ni la vista ni lo que la acompaña dicen qué espera.
#[test]
fn lo_que_espera_no_se_escribe_en_ningun_registro() {
    correr(async {
        let pc = Pc::nueva("espera-callada", |_| {});
        let yo = ido(&pc).await;
        suelta(&pc, &yo, vec![pc.archivo("secreto.pdf", b"uno")]).await;
        assert!(!format!("{:?}", pc.traspaso.ver()).contains("secreto"));
    });
}
