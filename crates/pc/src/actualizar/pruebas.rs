use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use novedad::{Aviso, VERSION_TXT, Version};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

use super::*;

const DIA: u64 = 24 * 60 * 60;
const AHORA: u64 = 1_800_000_000;

/// Contesta lo que se le deja puesto y apunta lo que se le pide.
struct Falsa {
    contesta: RefCell<Result<Vec<u8>, SinRed>>,
    pedidas: RefCell<Vec<String>>,
    /// La persona pulsa «Cancelar» mientras se baja.
    cancela: Option<Arc<Comun>>,
    /// Y vuelve a pulsar «Buscar».
    repide: bool,
}

impl Falsa {
    fn con(contesta: Result<Vec<u8>, SinRed>) -> Falsa {
        Falsa { contesta: RefCell::new(contesta), pedidas: RefCell::default(), cancela: None, repide: false }
    }
}

impl Red for Falsa {
    fn bajar(&self, url: &str, _: u64) -> Result<Vec<u8>, SinRed> {
        self.pedidas.borrow_mut().push(url.into());
        if let Some(comun) = &self.cancela {
            comun.cancelar();
            if self.repide {
                comun.pedir();
            }
        }
        self.contesta.borrow().clone()
    }

    fn bajar_a(&self, url: &str, destino: &Path, _: u64, avance: &mut dyn FnMut(u64) -> bool) -> Result<(), SinRed> {
        self.pedidas.borrow_mut().push(url.into());
        // Aun cuando falla puede dejar algo a medias, como con el disco lleno.
        let llegado = self.contesta.borrow().clone();
        std::fs::write(destino, llegado.as_deref().unwrap_or(&INSTALADOR[..3])).unwrap();
        let llegado = llegado?;
        if let Some(comun) = &self.cancela {
            comun.cancelar();
            if self.repide {
                comun.pedir_cambio(false);
            }
        }
        if avance(llegado.len() as u64) { Ok(()) } else { Err(SinRed) }
    }
}

const INSTALADOR: &[u8] = b"instalador de mentira";

/// Un núcleo que ya sabe de la 0.4.2 con su instalador, y lo que le llegará.
fn con_oferta(nombre: &str, llega: Result<Vec<u8>, SinRed>) -> (Nucleo<Falsa>, PathBuf) {
    let firmante = Firmante::nuevo();
    let huella: String = ring::digest::digest(&ring::digest::SHA256, INSTALADOR)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let texto = firmante.anuncia_con("0.4.2", &format!("archivo {SETUP} {} {huella}\n", INSTALADOR.len()));
    let donde = carpeta(nombre);
    let mut n = nucleo(Falsa::con(Ok(texto)), firmante.claves(), &donde);
    n.paciencia = Duration::ZERO;
    n.a_mano(AHORA, n.comun.pedir());
    *n.red.contesta.borrow_mut() = llega;
    n.red.pedidas.borrow_mut().clear();
    // Como la ventana: la descarga queda a la vista antes de empezar.
    n.comun.pedir_cambio(false);
    (n, donde)
}

#[test]
fn si_empezo_a_sonar_mientras_bajaba_se_pregunta_antes_de_instalar() {
    let (mut n, donde) = con_oferta("suena", Ok(INSTALADOR.to_vec()));
    n.en_uso = Box::new(|| true);
    n.actualizar(&mut |_| panic!("no se toca nada sin preguntar"));
    assert_eq!(vista(&n).cambio, Cambio::Espera);
    assert!(!donde.join(INTENTO).exists());
    // Con su sí se instala lo que ya bajó, sin volver a la red.
    n.red.pedidas.borrow_mut().clear();
    n.comun.pedir_cambio(true);
    let mut lanzado = false;
    n.actualizar(&mut |_| {
        lanzado = true;
        Err(Cambio::Ninguno)
    });
    assert!(lanzado && n.red.pedidas.borrow().is_empty());
    // Y «Después» la deja como estaba.
    n.comun.pedir_cambio(false);
    n.actualizar(&mut |_| panic!("no se toca nada"));
    n.comun.cancelar();
    assert_eq!(vista(&n).cambio, Cambio::Ninguno);
}

#[test]
fn cancelar_en_el_ultimo_instante_tambien_cancela() {
    let (mut n, donde) = con_oferta("ultimo", Ok(INSTALADOR.to_vec()));
    // Con el archivo ya comprobado, justo antes de instalar.
    let comun = n.comun.clone();
    n.en_uso = Box::new(move || {
        comun.cancelar();
        false
    });
    n.actualizar(&mut |_| panic!("se había cancelado"));
    assert_eq!(vista(&n).cambio, Cambio::Ninguno);
    assert!(!donde.join(INTENTO).exists());
}

#[test]
fn volver_a_pedir_justo_tras_cancelar_no_se_pierde() {
    let (mut n, _) = con_oferta("repide", Ok(INSTALADOR.to_vec()));
    n.red.cancela = Some(n.comun.clone());
    n.red.repide = true;
    n.actualizar(&mut |_| panic!("ese pedido se canceló"));
    assert!(matches!(vista(&n).cambio, Cambio::Bajando { .. }), "sigue el pedido nuevo");
}

#[test]
fn mientras_el_cambio_sigue_en_marcha_no_se_dice_que_no_se_instalo() {
    let (mut n, donde) = con_oferta("lento", Ok(INSTALADOR.to_vec()));
    let miradas = Arc::new(AtomicUsize::new(0));
    let (cuenta, comun, intento) = (miradas.clone(), n.comun.clone(), donde.join(INTENTO));
    n.en_marcha = Box::new(move || {
        assert_eq!(comun.vista().cambio, Cambio::Instalando);
        assert!(intento.exists());
        cuenta.fetch_add(1, Ordering::SeqCst) < 3
    });
    n.actualizar(&mut |_| Ok(()));
    assert!(miradas.load(Ordering::SeqCst) >= 4);
    assert_eq!(vista(&n).cambio, Cambio::NoInstalo);
}

#[test]
fn no_se_borra_el_intento_de_otra_ventana_que_si_esta_actualizando() {
    let (mut n, donde) = con_oferta("otra", Ok(INSTALADOR.to_vec()));
    n.en_marcha = Box::new(|| true);
    n.actualizar(&mut |_| Err(Cambio::Ninguno));
    assert!(donde.join(INTENTO).exists());
}

#[test]
fn solo_se_dice_que_no_hay_sitio_si_es_eso() {
    use std::io::ErrorKind::*;
    for clase in [StorageFull, PermissionDenied, ReadOnlyFilesystem] {
        assert_eq!(queda_de(&clase.into()), Cambio::SinSitio, "{clase:?}");
    }
    for clase in [InvalidData, NotFound, Other] {
        assert_eq!(queda_de(&clase.into()), Cambio::NoInstalo, "{clase:?}");
    }
}

#[test]
fn la_prueba_de_la_nueva_solo_se_apunta_sobre_un_intento() {
    let donde = carpeta("apunta");
    anotar_prueba(&donde);
    assert!(!donde.join(INTENTO).exists());
    std::fs::write(donde.join(INTENTO), "0.4.2").unwrap();
    anotar_prueba(&donde);
    anotar_prueba(&donde);
    assert_eq!(std::fs::read_to_string(donde.join(INTENTO)).unwrap(), "0.4.2\nprobada");
}

fn restos(donde: &Path) -> Vec<String> {
    let mut hay: Vec<String> = std::fs::read_dir(donde.join(DESCARGAS))
        .map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    hay.sort();
    hay
}

#[test]
fn baja_comprueba_anota_el_intento_y_pide_permiso() {
    let (n, donde) = con_oferta("baja", Ok(INSTALADOR.to_vec()));
    let mut visto = None;
    n.actualizar(&mut |_| {
        let anotado = std::fs::read_to_string(donde.join(INTENTO)).unwrap_or_default();
        visto = Some((anotado, vista(&n).cambio));
        Ok(())
    });
    assert_eq!(visto, Some(("0.4.2".into(), Cambio::Instalando)));
    assert_eq!(
        *n.red.pedidas.borrow(),
        ["https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/download/v0.4.2/setup-rustwaves.exe"]
    );
    assert_eq!(restos(&donde), [SETUP]);
    // Pasado el plazo y sin haberse cerrado: no se instaló.
    assert_eq!(vista(&n).cambio, Cambio::NoInstalo);
    assert!(!donde.join(INTENTO).exists());
}

#[test]
fn lo_que_no_llega_entero_no_se_instala_ni_se_queda() {
    for (n_caso, llega) in [Ok(b"instalador de mentirA".to_vec()), Ok(INSTALADOR[..5].to_vec()), Err(SinRed)]
        .into_iter()
        .enumerate()
    {
        let (n, donde) = con_oferta(&format!("mala{n_caso}"), llega);
        n.actualizar(&mut |_| panic!("no se pide permiso"));
        assert_eq!(vista(&n).cambio, Cambio::Fallo, "caso {n_caso}");
        assert!(restos(&donde).is_empty(), "caso {n_caso}");
        assert!(!donde.join(INTENTO).exists());
    }
}

#[test]
fn sin_permiso_o_cancelado_todo_sigue_igual() {
    let (n, donde) = con_oferta("sin-permiso", Ok(INSTALADOR.to_vec()));
    n.actualizar(&mut |_| Err(Cambio::Ninguno));
    assert_eq!(vista(&n).cambio, Cambio::Ninguno);
    assert!(!donde.join(INTENTO).exists());

    let (mut n, donde) = con_oferta("cancelada", Ok(INSTALADOR.to_vec()));
    n.red.cancela = Some(n.comun.clone());
    n.actualizar(&mut |_| panic!("no se pide permiso"));
    assert_eq!(vista(&n).cambio, Cambio::Ninguno);
    assert!(restos(&donde).is_empty());
    n.red.cancela = None;

    // Cancelada antes de que el hilo la tomara: ni siquiera sale a la red.
    let (n, _) = con_oferta("cancelada-antes", Ok(INSTALADOR.to_vec()));
    n.comun.cancelar();
    n.actualizar(&mut |_| panic!("no se pide permiso"));
    assert!(n.red.pedidas.borrow().is_empty());
}

#[test]
fn la_portable_baja_su_zip_y_dice_si_no_hay_donde_ponerlo() {
    let firmante = Firmante::nuevo();
    let huella: String = ring::digest::digest(&ring::digest::SHA256, INSTALADOR)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let zip = Copia::Portable.archivo().unwrap();
    let texto = firmante.anuncia_con("0.4.2", &format!("archivo {zip} {} {huella}\n", INSTALADOR.len()));
    let donde = carpeta("portable");
    let mut n = nucleo(Falsa::con(Ok(texto)), firmante.claves(), &donde);
    n.archivo = zip;
    n.a_mano(AHORA, n.comun.pedir());
    *n.red.contesta.borrow_mut() = Ok(INSTALADOR.to_vec());
    n.comun.pedir_cambio(false);
    let mut entregado = None;
    n.actualizar(&mut |archivo| {
        entregado = Some(archivo.to_path_buf());
        Err(Cambio::SinSitio)
    });
    assert_eq!(entregado, Some(donde.join(DESCARGAS).join(zip)));
    assert!(n.red.pedidas.borrow().last().unwrap().ends_with("/v0.4.2/RustWaves-portable-x64.zip"));
    assert_eq!(vista(&n).cambio, Cambio::SinSitio);
    assert!(!donde.join(INTENTO).exists());
}

#[test]
fn al_volver_a_abrir_se_sabe_como_fue_hasta_que_se_da_por_visto() {
    // Solo si se llegó a probar la nueva se dice que no abrió.
    for (caso, intento, fue) in [
        (0, "0.4.1", "hecho"),
        (1, "0.4.1\nprobada", "hecho"),
        (2, "0.4.2\nprobada", "volvió"),
        (3, "0.4.2", "sin cambios"),
    ] {
        let donde = carpeta(&format!("fue{caso}"));
        std::fs::write(donde.join(INTENTO), intento).unwrap();
        let n = nucleo(Falsa::con(Err(SinRed)), [[1; 32]; 2], &donde);
        let dicho = match vista(&n).cambio {
            Cambio::Hecho(_) => "hecho",
            Cambio::Volvio => "volvió",
            Cambio::NoInstalo => "sin cambios",
            otro => panic!("{otro:?}"),
        };
        assert_eq!(dicho, fue, "{intento:?}");
        // La versión nueva puede caerse antes de enseñarlo: aún está anotado.
        assert!(donde.join(INTENTO).exists());
        n.comun.entendido();
        assert_eq!(vista(&n).cambio, Cambio::Ninguno);
        assert!(!donde.join(INTENTO).exists());
    }
}

#[test]
fn lo_recordado_sin_su_archivo_firmado_no_se_anuncia() {
    let donde = carpeta("sin-firma");
    let firmante = Firmante::nuevo();
    std::fs::write(donde.join(MEMORIA), "vista 200.0.0\n").unwrap();
    let n = nucleo(Falsa::con(Ok(firmante.anuncia("0.5.0"))), firmante.claves(), &donde);
    assert_eq!(vista(&n).nueva(n.instalada), None);
    // Y no atasca: la firmada de verdad se ofrece.
    n.sola(AHORA);
    assert!(matches!(vista(&n).aviso, Some(Aviso::Hay { .. })));
}

#[test]
fn si_no_se_puede_escribir_entera_queda_la_memoria_de_antes() {
    let donde = carpeta("a-medias");
    std::fs::write(donde.join(MEMORIA), "buscar_sola no\n").unwrap();
    // No se puede escribir aparte: en ese sitio hay una carpeta.
    std::fs::create_dir(donde.join("novedades.tmp")).unwrap();
    let n = nucleo(Falsa::con(Err(SinRed)), [[1; 32]; 2], &donde);
    n.comun.automatica(true);
    assert_eq!(std::fs::read_to_string(donde.join(MEMORIA)).unwrap(), "buscar_sola no\n");
}

#[test]
fn una_respuesta_mala_de_la_diaria_no_tapa_la_oferta_buena() {
    let donde = carpeta("tapa");
    let firmante = Firmante::nuevo();
    let n = nucleo(Falsa::con(Ok(firmante.anuncia("0.5.0"))), firmante.claves(), &donde);
    n.sola(AHORA);
    *n.red.contesta.borrow_mut() = Ok(b"<html>portal</html>".to_vec());
    n.sola(AHORA + DIA);
    let v = vista(&n);
    assert!(matches!(v.aviso, Some(Aviso::Hay { .. })), "{:?}", v.aviso);
    assert_eq!((v.memoria.ultima, v.memoria.intento), (AHORA, AHORA + DIA));
}

pub(crate) struct Firmante(Ed25519KeyPair);

impl Firmante {
    pub(crate) fn nuevo() -> Firmante {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Firmante(Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap())
    }

    pub(crate) fn claves(&self) -> [[u8; 32]; 2] {
        [self.0.public_key().as_ref().try_into().unwrap(), [1; 32]]
    }

    pub(crate) fn anuncia(&self, version: &str) -> Vec<u8> {
        self.anuncia_con(version, "")
    }

    /// Con más líneas al final: los archivos.
    pub(crate) fn anuncia_con(&self, version: &str, lineas: &str) -> Vec<u8> {
        let cuerpo = format!("rustwaves-version 1\nversion {version}\nfecha 2027-01-20\nandroid 6\n{lineas}");
        let firma = self.0.sign(format!("RustWaves version.txt\n{cuerpo}").as_bytes());
        let hex: String = firma.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        format!("rustwaves-firma 1 1 {hex}\n{cuerpo}").into_bytes()
    }
}

fn carpeta(nombre: &str) -> PathBuf {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-actualizar-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&carpeta);
    std::fs::create_dir_all(&carpeta).unwrap();
    carpeta
}

fn nucleo(red: Falsa, claves: [[u8; 32]; 2], carpeta: &Path) -> Nucleo<Falsa> {
    Nucleo::nuevo(red, claves, Version { mayor: 0, menor: 4, parche: 1 }, carpeta.into())
}

fn vista(n: &Nucleo<Falsa>) -> Vista {
    n.comun.vista().clone()
}

#[test]
fn sola_busca_una_vez_al_dia_y_en_la_direccion_fija() {
    let carpeta = carpeta("al-dia");
    let n = nucleo(Falsa::con(Err(SinRed)), [[1; 32], [2; 32]], &carpeta);
    n.sola(AHORA);
    n.sola(AHORA + DIA - 1);
    assert_eq!(n.red.pedidas.borrow().len(), 1);
    n.sola(AHORA + DIA);
    assert_eq!(*n.red.pedidas.borrow(), [VERSION_TXT, VERSION_TXT]);
    // Sin red, sola calla.
    assert!(!vista(&n).sin_red);
    // Y lo intentado se recuerda al volver a abrir.
    let otra = nucleo(Falsa::con(Err(SinRed)), [[1; 32], [2; 32]], &carpeta);
    otra.sola(AHORA + DIA + 1);
    assert!(otra.red.pedidas.borrow().is_empty());
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn a_mano_sin_red_se_dice_y_no_cuenta_como_buscada() {
    let carpeta = carpeta("sin-red");
    let n = nucleo(Falsa::con(Err(SinRed)), [[1; 32], [2; 32]], &carpeta);
    n.a_mano(AHORA, n.comun.pedir());
    let v = vista(&n);
    assert!(v.sin_red && !v.buscando);
    assert_eq!((v.memoria.ultima, v.memoria.intento), (0, AHORA));
    assert_eq!(v.aviso, None);
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn la_pagina_de_un_portal_de_wifi_no_ofrece_nada() {
    let carpeta = carpeta("portal");
    let pagina = b"<html><body>Acepta las condiciones</body></html>\n".to_vec();
    let n = nucleo(Falsa::con(Ok(pagina)), [[1; 32], [2; 32]], &carpeta);
    n.a_mano(AHORA, n.comun.pedir());
    let v = vista(&n);
    assert_eq!(v.aviso, Some(Aviso::NoValida));
    assert_eq!(v.nueva(n.instalada), None);
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn una_nueva_se_recuerda_al_volver_a_abrir_y_se_puede_omitir() {
    let carpeta = carpeta("nueva");
    let firmante = Firmante::nuevo();
    let n = nucleo(Falsa::con(Ok(firmante.anuncia("0.5.0"))), firmante.claves(), &carpeta);
    n.sola(AHORA);
    let nueva = Version { mayor: 0, menor: 5, parche: 0 };
    assert_eq!(vista(&n).nueva(n.instalada), Some(nueva));
    // Al volver a abrir, sin red, sigue estando, con sus novedades.
    let otra = nucleo(Falsa::con(Err(SinRed)), firmante.claves(), &carpeta);
    assert!(matches!(vista(&otra).aviso, Some(Aviso::Hay { omitida: false, .. })));
    otra.comun.omitir();
    assert_eq!(vista(&otra).nueva(otra.instalada), None);
    assert!(matches!(vista(&otra).aviso, Some(Aviso::Hay { omitida: true, .. })));
    let tercera = nucleo(Falsa::con(Err(SinRed)), firmante.claves(), &carpeta);
    assert_eq!(vista(&tercera).nueva(tercera.instalada), None);
    // Lo guardado se vuelve a comprobar: con otras claves no se cree.
    let ajena = nucleo(Falsa::con(Err(SinRed)), Firmante::nuevo().claves(), &carpeta);
    assert_eq!(vista(&ajena).aviso, None);
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn lo_que_llega_despues_de_cancelar_no_se_ensena() {
    let carpeta = carpeta("cancelar");
    let firmante = Firmante::nuevo();
    let mut n = nucleo(Falsa::con(Ok(firmante.anuncia("0.5.0"))), firmante.claves(), &carpeta);
    n.red.cancela = Some(n.comun.clone());
    n.a_mano(AHORA, n.comun.pedir());
    assert_eq!(vista(&n).aviso, None);
    // Cancelar y volver a buscar mientras llegaba: la de antes no responde.
    n.red.repide = true;
    n.a_mano(AHORA, n.comun.pedir());
    assert_eq!(vista(&n).aviso, None);
    assert!(vista(&n).buscando, "se sigue esperando la nueva");
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn la_diaria_no_se_lleva_la_respuesta_que_espera_la_persona() {
    let donde = carpeta("cruce");
    let firmante = Firmante::nuevo();
    let n = nucleo(Falsa::con(Err(SinRed)), firmante.claves(), &donde);
    let turno = n.comun.pedir();
    n.sola(AHORA);
    assert!(vista(&n).buscando && !vista(&n).sin_red);
    *n.red.contesta.borrow_mut() = Ok(firmante.anuncia("0.5.0"));
    n.a_mano(AHORA, turno);
    assert!(matches!(vista(&n).aviso, Some(Aviso::Hay { .. })));
    std::fs::remove_dir_all(&donde).unwrap();
}

#[test]
fn un_pedido_cancelado_o_repetido_no_sale_a_la_red() {
    let donde = carpeta("repetido");
    let n = nucleo(Falsa::con(Err(SinRed)), [[1; 32]; 2], &donde);
    let primero = n.comun.pedir();
    n.comun.cancelar();
    let segundo = n.comun.pedir();
    n.a_mano(AHORA, primero);
    assert!(n.red.pedidas.borrow().is_empty() && vista(&n).buscando);
    n.a_mano(AHORA, segundo);
    assert_eq!(n.red.pedidas.borrow().len(), 1);
    std::fs::remove_dir_all(&donde).unwrap();
}
