//! «Enviar» de punta a punta: la PC con su recepción de verdad y sus carpetas, y un
//! celular hecho con la misma pieza, por una conexión en 127.0.0.1.

use std::sync::mpsc;

use enlace::confianza::Confianza;
use enlace::estado::{CAP_ENVIAR, Equipo, Mensaje};
use enlace::identidad::Identidad;
use enlace::sesion::{Corte, Servidor, Sesion, conectar};
use novedad::Version;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use super::*;
use crate::carpeta_de_prueba::Carpeta;
use crate::emparejar_de_prueba;
use crate::fichas::{self, Ficha, Fichas};
use crate::recepcion::{Aviso, atender};
use crate::{Mezcla, prioridad};

mod espera;

const PLAZO: Duration = Duration::from_secs(10);

/// Una PC con su carpeta en `c/llega`, que se crea sola.
struct Pc {
    traspaso: Arc<Traspaso>,
    servidor: Arc<Servidor>,
    tarea: JoinHandle<()>,
    c: Carpeta,
    /// De quién llegó algo.
    llegado: Arc<Mutex<Vec<Huella>>>,
}

impl Drop for Pc {
    fn drop(&mut self) {
        self.tarea.abort();
    }
}

fn sistema(c: &Path) -> Sistema {
    let carpeta = c.join("llega");
    Sistema {
        se_ve: true,
        carpeta: Box::new(move || Some(carpeta.clone())),
        bloqueada: Box::new(|| false),
        falta: Box::new(|_, _| 0),
        // Las reglas de esta PC no quieren discos.
        permitido: Box::new(|ruta| ruta.extension().is_none_or(|e| e != "iso")),
        // Ninguna prueba pisa el portapapeles.
        copiar: Box::new(|_| true),
    }
}

impl Pc {
    fn nueva(nombre: &str, cambiar: impl FnOnce(&mut Sistema)) -> Pc {
        let c = Carpeta::nueva(&format!("envio-{nombre}"));
        let mut suyo = sistema(&c);
        cambiar(&mut suyo);
        let mut mezcla = Mezcla::nueva(Duration::ZERO);
        mezcla.traspaso = Traspaso::con(suyo);
        let traspaso = mezcla.traspaso.clone();
        let llegado: Arc<Mutex<Vec<Huella>>> = Arc::default();
        traspaso.escuchar({
            let llegado = llegado.clone();
            move |quien| cerrojo(&llegado).extend(quien)
        });
        let confianza = Confianza::cargar(&c.join("confianza.txt")).unwrap();
        let direccion = "127.0.0.1:0".parse().unwrap();
        let servidor = Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, direccion).unwrap());
        // Lo mismo que hace el motor al conectarse uno: mirar su ficha.
        let (carpeta, pieza) = (c.to_path_buf(), traspaso.clone());
        let avisar = move |aviso| {
            if let Aviso::Conectado(h, _) = aviso {
                let ficha = fichas::cargar(&carpeta).remove(&h).unwrap_or_default();
                pieza.envios.permitir(h, !ficha.no_recibe);
            }
        };
        let tarea = tokio::spawn(atender(servidor.clone(), Arc::new(mezcla), None, avisar));
        Pc { traspaso, servidor, tarea, c, llegado }
    }

    async fn hasta(&self, que: &str, vale: impl Fn(&Vista) -> bool) -> Vista {
        let espera = async {
            loop {
                let v = self.traspaso.ver();
                if vale(&v) {
                    return v;
                }
                sleep(Duration::from_millis(2)).await;
            }
        };
        match timeout(PLAZO, espera).await {
            Ok(v) => v,
            Err(_) => panic!("{que}: se quedó en {:?}", self.traspaso.ver()),
        }
    }

    async fn en(&self, fase: Fase) -> EnMarcha {
        let v = self.hasta(&format!("{fase:?}"), |v| v.envio.as_ref().is_some_and(|e| e.envio.fase == fase)).await;
        v.envio.unwrap()
    }

    async fn acaba(&self) -> (Final, EnMarcha) {
        let acabo = |v: &Vista| v.envio.as_ref().is_some_and(|e| matches!(e.envio.fase, Fase::Fin(_)));
        let e = self.hasta("el final", acabo).await.envio.unwrap();
        let Fase::Fin(fin) = e.envio.fase else { unreachable!() };
        (fin, e)
    }

    /// Lo que hay guardado, con sus parciales.
    fn hay(&self) -> Vec<String> {
        nombres(&self.c.join("llega"))
    }

    async fn sin_hilos(&self) {
        self.hasta("sin hilos", |_| cerrojo(&self.traspaso.datos).hilos == 0).await;
    }

    /// Un archivo en el disco de la PC, para mandarlo.
    fn archivo(&self, nombre: &str, bytes: &[u8]) -> PathBuf {
        let ruta = self.c.join(nombre);
        fs::write(&ruta, bytes).unwrap();
        ruta
    }
}

fn nombres(en: &Path) -> Vec<String> {
    let hay = fs::read_dir(en).into_iter().flatten();
    let mut nombres: Vec<_> = hay.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    nombres.sort();
    nombres
}

/// Lo que da unos bytes y se queda esperando: un archivo a medias.
struct AMedias {
    da: usize,
    sigue: mpsc::Receiver<()>,
}

impl Read for AMedias {
    fn read(&mut self, en: &mut [u8]) -> std::io::Result<usize> {
        if self.da == 0 {
            let _ = self.sigue.recv();
            return Err(std::io::ErrorKind::Other.into());
        }
        let n = en.len().min(self.da);
        self.da -= n;
        Ok(n)
    }
}

/// Lo que dice de sí un celular que sabe hacer eso.
fn soy(capacidades: u32) -> bytes::Bytes {
    Mensaje::Equipo(Equipo { version: Version::ESTA, capacidades, android: 36 }).codificar().into()
}

struct Celular {
    envios: Arc<Envios>,
    sesion: Arc<Sesion>,
    tareas: [JoinHandle<()>; 2],
    /// Lo que le llegó, por su lugar en la lista.
    tiene: Arc<Mutex<BTreeMap<usize, Vec<u8>>>>,
}

impl Drop for Celular {
    fn drop(&mut self) {
        self.tareas.iter().for_each(JoinHandle::abort);
    }
}

impl Celular {
    async fn nuevo(pc: &Pc) -> Celular {
        Celular::con(pc, &Identidad::nueva().unwrap(), true).await
    }

    async fn con(pc: &Pc, yo: &Identidad, por_codigo: bool) -> Celular {
        let c = Celular::entrar(pc, yo, por_codigo, Some(CAP_ENVIAR)).await;
        // La PC dice que sabe, y él también.
        let listos = || c.envios.puede_enviar().is_ok() && pc.traspaso.ver().no_se_puede.is_none();
        timeout(PLAZO, async {
            while !listos() {
                // La PC repite lo suyo con cada latido.
                let latido = Mensaje::Celular { mic: Default::default(), pedido: None, nombre: "Pixel 8".into() };
                let _ = c.sesion.enviar(latido.codificar().into());
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("no se dijeron que saben enviar");
        c
    }

    /// Conecta y, con `sabe`, dice lo que sabe hacer. No espera a que la PC pueda enviar.
    async fn entrar(pc: &Pc, yo: &Identidad, por_codigo: bool, sabe: Option<u32>) -> Celular {
        let i = pc.servidor.invitar().unwrap();
        let sesion = Arc::new(if por_codigo {
            emparejar_de_prueba::con(&pc.servidor, yo, &i).await.unwrap()
        } else {
            conectar(yo, i.huella, i.direccion).await.unwrap()
        });
        let envios = Arc::new(Envios::nuevo(|| {}));
        let lleva = tokio::spawn({
            let (envios, sesion) = (envios.clone(), sesion.clone());
            async move { envios.llevar(&sesion).await }
        });
        let oye = tokio::spawn({
            let (envios, sesion) = (envios.clone(), sesion.clone());
            async move {
                let dice = || {
                    if let Some(sabe) = sabe {
                        let _ = sesion.enviar(soy(sabe));
                    }
                };
                dice();
                while let Ok(datos) = sesion.recibir().await {
                    if let Some(Mensaje::Equipo(de_la_pc)) = Mensaje::leer(&datos) {
                        envios.equipo(de_la_pc);
                        dice();
                    }
                }
            }
        });
        Celular { envios, sesion, tareas: [lleva, oye], tiene: Arc::default() }
    }

    fn se_va(self) {
        self.sesion.cerrar();
    }

    /// Ofrece esos archivos y los va dando. El que no trae bytes se queda a medias
    /// hasta soltar lo que devuelve.
    fn manda(&self, archivos: &[(&str, Option<&[u8]>)]) -> (u32, mpsc::Sender<()>) {
        const MEDIO: usize = 100_000;
        let de = |(nombre, b): &(&str, Option<&[u8]>)| Archivo {
            nombre: (*nombre).into(),
            tamano: b.map_or(MEDIO * 2, <[u8]>::len) as u64,
        };
        let n = self.envios.ofrecer(Oferta::Archivos(archivos.iter().map(de).collect())).unwrap();
        let (suelta, sigue) = mpsc::channel();
        let mut sigue = Some(sigue);
        let bytes: Vec<Option<Vec<u8>>> = archivos.iter().map(|(_, b)| b.map(<[u8]>::to_vec)).collect();
        let envios = self.envios.clone();
        thread::spawn(move || {
            loop {
                match envios.siguiente(n, VUELTA) {
                    Pieza::Leer(i) => match &bytes[i] {
                        Some(bytes) => _ = envios.leer_de(n, i, &mut &bytes[..]),
                        None => _ = envios.leer_de(n, i, &mut AMedias { da: MEDIO, sigue: sigue.take().unwrap() }),
                    },
                    Pieza::Fin => break,
                    _ => {}
                }
            }
        });
        (n, suelta)
    }

    async fn hasta(&self, que: &str, vale: impl Fn(&envios::Vista) -> bool) -> envios::Vista {
        let espera = async {
            loop {
                if let Some(v) = self.envios.ver().filter(&vale) {
                    return v;
                }
                sleep(Duration::from_millis(2)).await;
            }
        };
        match timeout(PLAZO, espera).await {
            Ok(v) => v,
            Err(_) => panic!("{que}: se quedó en {:?}", self.envios.ver().map(|v| v.fase)),
        }
    }

    async fn acaba(&self) -> envios::Vista {
        self.hasta("el final", |v| matches!(v.fase, Fase::Fin(_))).await
    }

    /// La oferta que llega de la PC, ya preguntada.
    async fn pregunta(&self) -> envios::Vista {
        self.pregunta_con(None).await;
        self.envios.ver().unwrap()
    }

    /// Lo mismo, o contesta `no` sin preguntar. Devuelve su número.
    async fn pregunta_con(&self, no: Option<Respuesta>) -> u32 {
        let n = self.hasta("una oferta", |v| !v.sale && v.fase == Fase::Mirando).await.n;
        self.envios.presentar(n, no, 0);
        n
    }

    /// Acepta esos y los guarda en memoria. El `medio` no acaba nunca de guardarse.
    fn acepta(&self, n: u32, cuales: u128, medio: Option<usize>) {
        self.envios.contestar(n, Some(cuales));
        let (envios, tiene) = (self.envios.clone(), self.tiene.clone());
        thread::spawn(move || {
            loop {
                match envios.siguiente(n, VUELTA) {
                    Pieza::Escribir(a) if medio == Some(a.indice()) => {
                        while !matches!(envios.siguiente(n, VUELTA), Pieza::Fin) {}
                    }
                    Pieza::Escribir(a) => {
                        let mut bytes = Vec::new();
                        let como = envios.escribir_en(&a, &mut bytes).err().unwrap_or(Resultado::Guardado);
                        cerrojo(&tiene).insert(a.indice(), bytes);
                        envios.guardado(a, como);
                    }
                    Pieza::Fin => break,
                    _ => {}
                }
            }
        });
    }
}

fn correr(prueba: impl Future<Output = ()>) {
    prioridad::entorno().unwrap().block_on(prueba);
}

const PIDE_TODO: Option<u128> = Some(u128::MAX);

#[test]
fn llegan_varios_con_uno_prohibido_y_uno_repetido() {
    correr(async {
        let pc = Pc::nueva("varios", |_| {});
        let celular = Celular::nuevo(&pc).await;
        let (n, _suelta) = celular.manda(&[
            ("Playa.jpg", Some(b"una")),
            ("disco.iso", Some(b"no")),
            ("Playa.jpg", Some(b"otra")),
            ("vacio.txt", Some(b"")),
        ]);
        let e = pc.en(Fase::Preguntando).await;
        assert!(!e.envio.sale);
        assert_eq!(e.envio.prohibidos, 0b10, "lo que no deja esta PC, dicho antes de aceptar");
        assert!(e.para_contestar.is_some_and(|q| q <= MINUTO && q > MINUTO - PLAZO), "{:?}", e.para_contestar);
        assert!(pc.hay().is_empty() && !pc.c.join("llega").exists(), "sin aceptar no se toca nada");
        assert!(cerrojo(&pc.llegado).is_empty());

        pc.traspaso.hacer(Pide::Contestar(e.envio.n, PIDE_TODO));
        let (fin, e) = pc.acaba().await;
        assert_eq!(fin, Final::Listo);
        assert_eq!(e.llegaron(), (3, 4));
        assert_eq!(e.nombres, BTreeMap::from([(2, "Playa (2).jpg".to_string())]));
        assert_eq!(pc.hay(), ["Playa (2).jpg", "Playa.jpg", "vacio.txt"]);
        assert_eq!(fs::read(pc.c.join("llega").join("Playa (2).jpg")).unwrap(), b"otra");
        assert_eq!(cerrojo(&pc.llegado).first(), Some(&e.envio.par));

        let v = celular.acaba().await;
        let (si, no) = (Some(Resultado::Guardado), Some(Resultado::NoPermitido));
        assert_eq!((v.n, v.fase), (n, Fase::Fin(Final::Listo)));
        assert!(v.resultados == [si, no, si, si] || v.resultados == [si, Some(Resultado::NoAceptado), si, si]);
        pc.sin_hilos().await;
        // Al cerrarlo no queda nada que enseñar.
        pc.traspaso.hacer(Pide::Visto(e.envio.n));
        assert!(pc.traspaso.ver().envio.is_none());
    });
}

#[test]
#[cfg(windows)]
fn copiar_deja_lo_que_llego_con_su_nombre_final() {
    correr(async {
        let copiadas: Arc<Mutex<Vec<Vec<PathBuf>>>> = Arc::default();
        let suyas = copiadas.clone();
        let pc = Pc::nueva("copiar", |s| {
            s.copiar = Box::new(move |rutas| {
                cerrojo(&suyas).push(rutas.to_vec());
                true
            });
        });
        let celular = Celular::nuevo(&pc).await;
        celular.manda(&[("Playa.jpg", Some(b"una")), ("disco.iso", Some(b"no")), ("Playa.jpg", Some(b"otra"))]);
        let n = pc.en(Fase::Preguntando).await.envio.n;
        // Sin acabar no hay nada que copiar.
        pc.traspaso.hacer(Pide::Copiar(n));
        pc.traspaso.hacer(Pide::Contestar(n, PIDE_TODO));
        pc.acaba().await;
        // Ni lo de otro envío.
        pc.traspaso.hacer(Pide::Copiar(n + 1));
        pc.sin_hilos().await;
        assert!(cerrojo(&copiadas).is_empty() && pc.traspaso.ver().copiado.is_none());
        pc.traspaso.hacer(Pide::Copiar(n));
        pc.hasta("copiado", |v| v.copiado == Some(true)).await;
        let llega = pc.c.join("llega");
        assert_eq!(*cerrojo(&copiadas), [[llega.join("Playa.jpg"), llega.join("Playa (2).jpg")]]);
    });
}

#[test]
#[cfg(windows)]
fn si_no_se_pudo_copiar_lo_dice_y_se_puede_repetir() {
    correr(async {
        let veces: Arc<Mutex<usize>> = Arc::default();
        let suyas = veces.clone();
        let pc = Pc::nueva("copiar-otra-vez", |s| {
            s.copiar = Box::new(move |_| {
                *cerrojo(&suyas) += 1;
                *cerrojo(&suyas) > 1
            });
        });
        let celular = Celular::nuevo(&pc).await;
        let recibe = async || {
            celular.manda(&[("Playa.jpg", Some(b"una"))]);
            let n = pc.en(Fase::Preguntando).await.envio.n;
            pc.traspaso.hacer(Pide::Contestar(n, PIDE_TODO));
            pc.acaba().await;
            celular.acaba().await;
            n
        };
        let n = recibe().await;
        for bien in [false, true] {
            pc.traspaso.hacer(Pide::Copiar(n));
            pc.hasta("lo que pasó", |v| v.copiado == Some(bien)).await;
        }
        // Ya no están: ni se intenta.
        fs::remove_file(pc.c.join("llega").join("Playa.jpg")).unwrap();
        pc.traspaso.hacer(Pide::Copiar(n));
        pc.hasta("no están", |v| v.copiado == Some(false)).await;
        assert_eq!(*cerrojo(&veces), 2);
        // El siguiente empieza de nuevo.
        pc.traspaso.hacer(Pide::Visto(n));
        assert_eq!(pc.traspaso.ver().copiado, None);
        recibe().await;
        assert_eq!(pc.traspaso.ver().copiado, None);
    });
}

#[test]
fn sin_espacio_y_con_la_sesion_bloqueada_se_contesta_enseguida() {
    correr(async {
        // Lo que se pregunta es si caben los que se pueden guardar.
        let pedido: Arc<Mutex<u64>> = Arc::default();
        let suyo = pedido.clone();
        let pc = Pc::nueva("lleno", |s| {
            s.falta = Box::new(move |_, total| {
                *cerrojo(&suyo) = total;
                7
            });
        });
        let celular = Celular::nuevo(&pc).await;
        celular.manda(&[("a.jpg", Some(b"123")), ("b.iso", Some(b"4567"))]);
        assert_eq!(celular.acaba().await.fase, Fase::Fin(Final::Contesto(Respuesta::SinEspacio(7))));
        assert_eq!(*cerrojo(&pedido), 3);
        assert!(!pc.c.join("llega").exists());
        assert!(matches!(pc.acaba().await.0, Final::Contesto(Respuesta::SinEspacio(7))));

        let pc = Pc::nueva("bloqueada", |s| s.bloqueada = Box::new(|| true));
        let celular = Celular::nuevo(&pc).await;
        celular.manda(&[("a.jpg", Some(b"1")), ("b.jpg", Some(b"2"))]);
        let nadie = Final::Contesto(Respuesta::NadieContesto);
        assert_eq!(celular.acaba().await.fase, Fase::Fin(nadie));
        // Queda el recuerdo, hasta cerrarlo.
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, cosas(&e.envio.oferta, AQUI, Idioma::Es)), (nadie, "2 fotos".into()));
    });
}

#[test]
fn un_celular_con_la_ficha_en_no_recibo_ni_pregunta() {
    correr(async {
        let pc = Pc::nueva("no-recibo", |_| {});
        let yo = Identidad::nueva().unwrap();
        let ficha = |no_recibe| {
            let suya = Ficha { no_recibe, ..Ficha::default() };
            fichas::guardar(&pc.c, &Fichas::from([(yo.huella(), suya)])).unwrap();
        };
        ficha(true);
        let celular = Celular::con(&pc, &yo, true).await;
        celular.manda(&[("a.jpg", Some(b"1"))]);
        assert_eq!(celular.acaba().await.fase, Fase::Fin(Final::Contesto(Respuesta::NoRecibo)));
        assert!(pc.traspaso.ver().envio.is_none(), "la PC no enseña nada");
        // Encendido otra vez, en el momento.
        pc.traspaso.envios.permitir(yo.huella(), true);
        celular.manda(&[("a.jpg", Some(b"1"))]);
        pc.en(Fase::Preguntando).await;
    });
}

#[test]
fn cancelar_o_cortar_a_mitad_no_deja_parciales() {
    correr(async {
        let pc = Pc::nueva("a-medias", |_| {});
        for corta in [false, true] {
            let celular = Celular::nuevo(&pc).await;
            let (_, _suelta) = celular.manda(&[("Playa.jpg", Some(b"una")), ("video.mp4", None)]);
            let n = pc.en(Fase::Preguntando).await.envio.n;
            assert!(!pc.traspaso.ver().a_medias(), "todavía no aceptó nada");
            pc.traspaso.hacer(Pide::Contestar(n, PIDE_TODO));
            // El segundo va por la mitad y está en el disco.
            pc.hasta("a mitad", |v| v.a_medias() && v.envio.as_ref().is_some_and(|e| e.envio.van > 50_000)).await;
            pc.hasta("el parcial", |_| pc.hay().iter().any(|n| n.ends_with(".parte"))).await;
            if corta { celular.sesion.cerrar() } else { pc.traspaso.cortar() }
            let (fin, e) = pc.acaba().await;
            if corta {
                assert!(matches!(fin, Final::Corte(_)), "{fin:?}");
            } else {
                assert_eq!(fin, Final::Cancelado { por_mi: true });
                assert_eq!(celular.acaba().await.fase, Fase::Fin(Final::Cancelado { por_mi: false }));
            }
            // Lo que hace el motor al cerrar: esperar a que el disco acabe.
            pc.traspaso.esperar(PLAZO);
            assert_eq!(cerrojo(&pc.traspaso.datos).hilos, 0);
            assert!(pc.hay().iter().all(|n| !n.ends_with(".parte") && !n.starts_with("video")), "{:?}", pc.hay());
            assert_eq!(e.llegaron(), (1, 2));
            assert_eq!(e.por_repetir, 0, "lo que llega no lo repite la PC");
        }
        assert_eq!(pc.hay(), ["Playa (2).jpg", "Playa.jpg"], "lo que ya estaba entero se queda");
    });
}

#[test]
fn la_actualizacion_no_corta_un_envio() {
    correr(async {
        let pc = Pc::nueva("actualizar", |_| {});
        // Sin ningún sonido: lo que mira el actualizador antes de cerrar la app.
        let callada = Mutex::default();
        let en_uso = || crate::motor::en_uso(&callada, &pc.traspaso);
        let celular = Celular::nuevo(&pc).await;
        assert!(!en_uso());
        let (_, _suelta) = celular.manda(&[("video.mp4", None)]);
        let n = pc.en(Fase::Preguntando).await.envio.n;
        assert!(!en_uso(), "todavía no aceptó nada");
        pc.traspaso.hacer(Pide::Contestar(n, PIDE_TODO));
        pc.hasta("a mitad", |v| v.a_medias()).await;
        assert!(en_uso(), "la actualización lo cortaría");
        assert!(!cerrojo(&callada).suena(), "la batería y lo demás no lo ven como sonido");
        pc.traspaso.cortar();
        pc.acaba().await;
        assert!(!en_uso());
    });
}

#[test]
fn un_enlace_se_ve_sin_tocar_el_disco() {
    correr(async {
        let pc = Pc::nueva("enlace", |s| s.carpeta = Box::new(|| None));
        let celular = Celular::nuevo(&pc).await;
        celular.envios.ofrecer(Oferta::Enlace("https://ejemplo.pe/a".into())).unwrap();
        let e = pc.en(Fase::ALaVista).await;
        assert_eq!(*e.envio.oferta, Oferta::Enlace("https://ejemplo.pe/a".into()));
        assert_eq!(cerrojo(&pc.llegado).last(), Some(&e.envio.par));
        assert_eq!(pc.traspaso.ver().no_se_puede, Some(NoSale::Ocupado));
        pc.traspaso.hacer(Pide::Visto(e.envio.n));
        assert_eq!(pc.traspaso.ver().no_se_puede, None);
        // Un archivo sin carpeta donde ir no llega a preguntarse.
        celular.hasta("recibido", |v| matches!(v.fase, Fase::Fin(_))).await;
        celular.manda(&[("a.jpg", Some(b"1"))]);
        let contesta = celular.hasta("sin carpeta", |v| v.fase == Fase::Fin(Final::Contesto(Respuesta::NoValida)));
        contesta.await;
    });
}

#[test]
fn un_texto_solo_se_escribe_al_pedirlo_y_sin_pisar_nada() {
    correr(async {
        let pc = Pc::nueva("guardar-texto", |_| {});
        fs::create_dir(pc.c.join("llega")).unwrap();
        fs::write(pc.c.join("llega").join("Texto.txt"), "otro").unwrap();
        let celular = Celular::nuevo(&pc).await;
        let texto = |que: &str, privado| Oferta::Texto { texto: que.into(), privado };
        celular.envios.ofrecer(texto("Av. Los Álamos 123", false)).unwrap();
        let n = pc.en(Fase::ALaVista).await.envio.n;
        assert_eq!(pc.hay(), ["Texto.txt"]);
        pc.traspaso.hacer(Pide::GuardarTexto(n + 1));
        // Dos toques, un archivo.
        pc.traspaso.hacer(Pide::GuardarTexto(n));
        pc.traspaso.hacer(Pide::GuardarTexto(n));
        pc.hasta("guardado", |v| v.envio.is_none()).await;
        pc.sin_hilos().await;
        assert_eq!(pc.hay(), ["Texto (2).txt", "Texto.txt"]);
        assert_eq!(fs::read_to_string(pc.c.join("llega").join("Texto (2).txt")).unwrap(), "Av. Los Álamos 123");
        // Una clave solo se ve.
        celular.hasta("recibido", |v| matches!(v.fase, Fase::Fin(_))).await;
        celular.envios.ofrecer(texto("clave", true)).unwrap();
        let n = pc.en(Fase::ALaVista).await.envio.n;
        pc.traspaso.hacer(Pide::GuardarTexto(n));
        pc.sin_hilos().await;
        assert!(pc.traspaso.ver().envio.is_some());
        assert_eq!(pc.hay().len(), 2);
    });
}

#[test]
fn un_texto_que_no_se_pudo_guardar_sigue_a_la_vista_y_lo_dice() {
    correr(async {
        let pc = Pc::nueva("texto-sin-carpeta", |s| s.carpeta = Box::new(|| None));
        let celular = Celular::nuevo(&pc).await;
        celular.envios.ofrecer(Oferta::Texto { texto: "hola".into(), privado: false }).unwrap();
        let n = pc.en(Fase::ALaVista).await.envio.n;
        assert!(!pc.traspaso.ver().texto_sin_guardar);
        pc.traspaso.hacer(Pide::GuardarTexto(n));
        let v = pc.hasta("sin guardar", |v| v.texto_sin_guardar).await;
        assert_eq!(v.envio.unwrap().envio.fase, Fase::ALaVista);
        pc.traspaso.hacer(Pide::Visto(n));
        assert!(!pc.traspaso.ver().texto_sin_guardar);
    });
}

/// Como la consola: no lo anuncia y, si el celular insiste, no lo da por recibido.
#[test]
fn sin_donde_ensenarlo_ni_se_anuncia_ni_se_recibe() {
    correr(async {
        let pc = Pc::nueva("sin-ventana", |s| s.se_ve = false);
        let i = pc.servidor.invitar().unwrap();
        let yo = Identidad::nueva().unwrap();
        let sesion = emparejar_de_prueba::con(&pc.servidor, &yo, &i).await.unwrap();
        let dicho = async {
            loop {
                if let Some(Mensaje::Equipo(de_la_pc)) = Mensaje::leer(&sesion.recibir().await.unwrap()) {
                    return de_la_pc;
                }
            }
        };
        let de_la_pc = timeout(PLAZO, dicho).await.expect("no dijo qué es");
        assert_eq!(de_la_pc.capacidades & CAP_ENVIAR, 0);

        let envios = Envios::nuevo(|| {});
        let lleva = envios.llevar(&sesion);
        envios.equipo(Equipo { capacidades: CAP_ENVIAR, ..de_la_pc });
        let insiste = async {
            for oferta in [
                Oferta::Enlace("https://ejemplo.pe/".into()),
                Oferta::Archivos(vec![Archivo { nombre: "a.jpg".into(), tamano: 1 }]),
            ] {
                let n = envios.ofrecer(oferta).unwrap();
                while envios.ver().is_some_and(|v| v.n == n && v.fase == Fase::Esperando) {
                    sleep(Duration::from_millis(2)).await;
                }
                assert_eq!(envios.ver().unwrap().fase, Fase::Fin(Final::Contesto(Respuesta::NoALaVista)));
                // Entre una oferta y otra, lo que pide el protocolo.
                sleep(Duration::from_millis(600)).await;
            }
        };
        tokio::select! {
            _ = lleva => panic!("se cortó"),
            hecho = timeout(PLAZO, insiste) => hecho.expect("no contestó"),
        }
        assert!(!pc.c.join("llega").exists());
    });
}

#[test]
fn la_pc_manda_lo_suyo_y_lo_que_no_pasa_se_dice_antes() {
    correr(async {
        let pc = Pc::nueva("manda", |_| {});
        // Sin celular no sale, y se dice por qué.
        let fotos = vec![pc.archivo("a.jpg", b"uno"), pc.archivo("b.jpg", &[7; 100_000])];
        pc.traspaso.hacer(Pide::Archivos(fotos.clone()));
        let v = pc.hasta("sin conexión", |v| v.no_salio.is_some()).await;
        assert_eq!(v.no_salio, Some(NoSale::SinConexion));
        assert!(v.lista.is_some_and(|l| l.oferta.is_some()) && !v.preparando, "la lista sigue ahí");

        let celular = Celular::nuevo(&pc).await;
        // Dos fotos salen sin confirmar; la lista de antes se deja.
        pc.traspaso.hacer(Pide::Archivos(fotos));
        let pregunta = celular.pregunta().await;
        let v = pc.traspaso.ver();
        assert!(v.lista.is_none() && v.no_salio.is_none() && v.a_medias());
        celular.acepta(pregunta.n, 0b11, None);
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, e.llegaron(), e.por_repetir), (Final::Listo, (2, 2), 0));
        assert_eq!(cerrojo(&celular.tiene)[&0], b"uno");
        assert_eq!(cerrojo(&celular.tiene)[&1], [7; 100_000]);

        // Con algo que no pasa, primero se enseña.
        fs::create_dir(pc.c.join("viaje")).unwrap();
        let todo = vec![
            pc.archivo("c.jpg", b"tres"),
            pc.c.join("viaje"),
            pc.archivo("Juego.lnk", b"x"),
            pc.archivo("pagina.url", b"[InternetShortcut]\r\nURL=https://ejemplo.pe/\r\n"),
            pc.archivo("x.theme", b"x"),
            pc.c.join("ya no está.jpg"),
        ];
        pc.traspaso.hacer(Pide::Archivos(todo));
        let v = pc.hasta("la lista", |v| v.lista.is_some()).await;
        let lista = v.lista.unwrap();
        let fuera: Vec<PorQue> = lista.fuera.iter().map(|f| f.por).collect();
        assert_eq!(fuera, [PorQue::Carpeta, PorQue::AccesoDirecto, PorQue::EsEnlace, PorQue::EsteTipo, PorQue::NoSeLeyo]);
        assert_eq!(lista.fuera[0].nombre, "viaje");
        assert_eq!(cosas(lista.oferta.as_ref().unwrap(), Donde::Android, Idioma::En), "a photo");
        assert_eq!(v.envio.unwrap().envio.n, e.envio.n, "todavía no salió");
        // Entre la lista y el envío, el archivo desaparece: se dice y no se cuelga.
        fs::remove_file(pc.c.join("c.jpg")).unwrap();
        pc.traspaso.hacer(Pide::Ofrecer);
        pc.traspaso.hacer(Pide::Ofrecer);
        let pregunta = celular.pregunta().await;
        celular.acepta(pregunta.n, 1, None);
        let (_, e) = pc.acaba().await;
        assert_eq!(e.envio.resultados, [Some(Resultado::NoSeLeyo)]);
        assert_eq!(e.por_repetir, 1);
        // Un texto, tal cual.
        pc.traspaso.preparar(true, || Copiado::Texto { texto: "hola".into(), privado: true });
        pc.hasta("el texto", |v| v.lista.is_some()).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = celular.pregunta().await;
        assert_eq!((v.fase, &*v.oferta), (Fase::ALaVista, &Oferta::Texto { texto: "hola".into(), privado: true }));
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, e.por_repetir), (Final::Listo, 0), "llegó: no hay nada que repetir");
        assert_eq!(avisado(e, Idioma::Es).as_deref(), Some("Llegó a tu celular"));
    });
}

/// Lo que se está confirmando es para el celular de entonces.
#[test]
fn lo_que_se_confirma_no_sale_hacia_otro_celular() {
    correr(async {
        let pc = Pc::nueva("confirmando", |_| {});
        let (yo, otro) = (Identidad::nueva().unwrap(), Identidad::nueva().unwrap());
        let suyo = Celular::con(&pc, &yo, true).await;
        pc.traspaso.preparar(true, || Copiado::Texto { texto: "hola".into(), privado: false });
        let v = pc.hasta("la lista", |v| v.lista.is_some()).await;
        assert_eq!(v.lista.unwrap().para, Some(yo.huella()));
        drop(suyo);
        let ajeno = Celular::con(&pc, &otro, true).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert_eq!((v.no_salio, v.lista.is_some()), (Some(NoSale::SinConexion), true));
        assert!(ajeno.envios.ver().is_none());
        drop(ajeno);
        // De vuelta el suyo, sí.
        let suyo = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        assert_eq!(suyo.pregunta().await.fase, Fase::ALaVista);
    });
}

/// Los que no quiso siguen contando después de «Enviar el resto».
#[test]
fn lo_no_aceptado_se_cuenta_y_no_se_repite() {
    correr(async {
        let pc = Pc::nueva("no-aceptado", |_| {});
        let yo = Identidad::nueva().unwrap();
        let celular = Celular::con(&pc, &yo, true).await;
        let cosas = vec![pc.archivo("1.jpg", b"uno"), pc.archivo("2.jpg", b"dos"), pc.archivo("3.jpg", b"tres")];
        pc.traspaso.hacer(Pide::Archivos(cosas));
        let n = celular.pregunta().await.n;
        celular.acepta(n, 0b110, Some(2));
        pc.hasta("el tercero", |v| v.envio.as_ref().is_some_and(|e| e.envio.fase == Fase::Guardando(2))).await;
        celular.sesion.cerrar();
        let (_, e) = pc.acaba().await;
        assert_eq!((e.llegaron(), e.por_repetir), ((1, 3), 1));
        drop(celular);
        let celular = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Repetir);
        let n = celular.pregunta().await.n;
        celular.acepta(n, 1, None);
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, e.llegaron(), e.por_repetir), (Final::Listo, (2, 3), 0));
        assert_eq!(avisado(e, Idioma::Es).as_deref(), Some("Llegaron 2 de 3"));
    });
}

#[test]
fn si_se_corta_se_puede_enviar_el_resto() {
    correr(async {
        let pc = Pc::nueva("resto", |_| {});
        let yo = Identidad::nueva().unwrap();
        let celular = Celular::con(&pc, &yo, true).await;
        let fotos = vec![pc.archivo("1.jpg", b"uno"), pc.archivo("2.jpg", b"dos"), pc.archivo("3.jpg", b"tres")];
        pc.traspaso.hacer(Pide::Archivos(fotos));
        let n = celular.pregunta().await.n;
        celular.acepta(n, 0b111, Some(1));
        pc.hasta("el segundo", |v| v.envio.as_ref().is_some_and(|e| e.envio.fase == Fase::Guardando(1))).await;
        // Mientras va no hay nada que repetir.
        assert_eq!(pc.traspaso.ver().envio.unwrap().por_repetir, 0);
        pc.traspaso.hacer(Pide::Repetir);
        celular.sesion.cerrar();
        let (fin, e) = pc.acaba().await;
        assert!(matches!(fin, Final::Corte(_)));
        assert_eq!((e.llegaron(), e.por_repetir), ((1, 3), 2));
        pc.hasta("sin él", |v| v.no_se_puede == Some(NoSale::SinConexion)).await;
        pc.traspaso.hacer(Pide::Repetir);
        let v = pc.hasta("no sale", |v| v.no_salio.is_some()).await;
        assert_eq!(v.no_salio, Some(NoSale::SinConexion));
        assert_eq!(v.envio.unwrap().por_repetir, 2, "y se conserva");
        drop(celular);

        let celular = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Repetir);
        let n = celular.pregunta().await.n;
        celular.acepta(n, 0b11, None);
        let (fin, e) = pc.acaba().await;
        assert_eq!((fin, e.llegaron(), e.por_repetir), (Final::Listo, (3, 3), 0));
        assert_eq!(*cerrojo(&celular.tiene), BTreeMap::from([(0, b"dos".to_vec()), (1, b"tres".to_vec())]));
        // Cerrado, ya no se puede.
        pc.traspaso.hacer(Pide::Visto(e.envio.n));
        assert!(cerrojo(&pc.traspaso.datos).salida.is_none());
    });
}

/// Lo que quedó pendiente es para el celular de antes: otro que entre ni se entera.
#[test]
fn otra_vez_solo_va_al_celular_de_antes() {
    correr(async {
        let pc = Pc::nueva("otro-celular", |_| {});
        let (yo, otro) = (Identidad::nueva().unwrap(), Identidad::nueva().unwrap());
        let suyo = Celular::con(&pc, &yo, true).await;
        let fotos = vec![pc.archivo("1.jpg", b"uno"), pc.archivo("2.jpg", b"dos"), pc.archivo("3.jpg", b"tres")];
        pc.traspaso.hacer(Pide::Archivos(fotos));
        let n = suyo.pregunta().await.n;
        suyo.acepta(n, 0b111, Some(1));
        pc.hasta("el segundo", |v| v.envio.as_ref().is_some_and(|e| e.envio.fase == Fase::Guardando(1))).await;
        // Entra otro y ocupa su sitio.
        let ajeno = Celular::con(&pc, &otro, true).await;
        assert!(matches!(pc.acaba().await.0, Final::Corte(_)));
        pc.traspaso.hacer(Pide::Repetir);
        let v = pc.hasta("no sale", |v| v.no_salio.is_some()).await;
        assert_eq!((v.no_salio, v.no_se_puede), (Some(NoSale::SinConexion), None));
        assert_eq!(v.envio.unwrap().por_repetir, 2, "y se conserva");
        assert!(ajeno.envios.ver().is_none());
        drop((suyo, ajeno));

        let suyo = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Repetir);
        let n = suyo.pregunta().await.n;
        suyo.acepta(n, 0b11, None);
        assert_eq!(pc.acaba().await.1.llegaron(), (3, 3));

        // Una clave se vería sin preguntar.
        pc.traspaso.preparar(true, || Copiado::Texto { texto: "clave".into(), privado: true });
        pc.hasta("la clave", |v| v.lista.is_some()).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let n = suyo.hasta("la clave", |v| !v.sale && v.fase == Fase::Mirando).await.n;
        suyo.envios.presentar(n, Some(Respuesta::NoALaVista), 0);
        assert_eq!(pc.acaba().await.1.por_repetir, 1);
        let ajeno = Celular::con(&pc, &otro, false).await;
        pc.traspaso.hacer(Pide::Repetir);
        pc.hasta("la clave no sale", |v| v.no_salio == Some(NoSale::SinConexion)).await;
        assert!(ajeno.envios.ver().is_none());
    });
}

#[test]
fn otra_vez_manda_el_archivo_como_esta_ahora() {
    correr(async {
        let pc = Pc::nueva("cambiado", |_| {});
        let celular = Celular::nuevo(&pc).await;
        pc.traspaso.hacer(Pide::Archivos(vec![pc.archivo("a.pdf", b"uno"), pc.archivo("b.pdf", b"dos")]));
        let n = celular.pregunta().await.n;
        // La persona los guarda de nuevo antes de que se lean.
        pc.archivo("a.pdf", b"mucho mejor");
        pc.archivo("b.pdf", b"");
        celular.acepta(n, 0b11, None);
        let (_, e) = pc.acaba().await;
        assert_eq!((e.envio.resultados, e.por_repetir), (vec![Some(Resultado::NoSeLeyo); 2], 2));
        pc.traspaso.hacer(Pide::Repetir);
        // El segundo toque no manda nada más.
        pc.traspaso.hacer(Pide::Repetir);
        let n = celular.pregunta().await.n;
        // Y otra vez, mientras el celular pregunta.
        pc.archivo("b.pdf", b"otra vez");
        celular.acepta(n, 0b11, None);
        let (_, e) = pc.acaba().await;
        assert_eq!((e.llegaron(), e.por_repetir), ((1, 2), 1));
        assert_eq!(cerrojo(&celular.tiene)[&0], b"mucho mejor");
    });
}

/// Se dice antes, como al elegirlo, y el celular no pregunta por algo que no llegará.
#[test]
fn otra_vez_deja_fuera_lo_que_ya_no_esta() {
    correr(async {
        let pc = Pc::nueva("ya-no-esta", |_| {});
        let (yo, otro) = (Identidad::nueva().unwrap(), Identidad::nueva().unwrap());
        let celular = Celular::con(&pc, &yo, true).await;
        pc.traspaso.hacer(Pide::Archivos(vec![pc.archivo("c.pdf", b"tres"), pc.archivo("d.pdf", b"cuatro")]));
        let n = celular.pregunta().await.n;
        celular.envios.contestar(n, Some(0b11));
        celular.sesion.cerrar();
        assert_eq!(pc.acaba().await.1.por_repetir, 2);
        drop(celular);

        fs::remove_file(pc.c.join("c.pdf")).unwrap();
        let ajeno = Celular::con(&pc, &otro, true).await;
        pc.traspaso.hacer(Pide::Repetir);
        let v = pc.hasta("la lista", |v| v.lista.is_some()).await;
        let lista = v.lista.unwrap();
        assert_eq!(lista.oferta.map(|o| cosas(&o, Donde::Android, Idioma::Es)).as_deref(), Some("un archivo"));
        assert!(*lista.fuera == [Fuera { nombre: "c.pdf".into(), por: PorQue::NoSeLeyo }]);
        // Confirmada, sigue siendo para el mismo celular.
        pc.traspaso.hacer(Pide::Ofrecer);
        let v = pc.traspaso.ver();
        assert!(v.no_salio == Some(NoSale::SinConexion) && v.lista.is_some());
        assert!(ajeno.envios.ver().is_none());
        drop(ajeno);
        let celular = Celular::con(&pc, &yo, false).await;
        pc.traspaso.hacer(Pide::Ofrecer);
        let n = celular.pregunta().await.n;
        celular.acepta(n, 1, None);
        assert_eq!(pc.acaba().await.1.llegaron(), (1, 1));
        assert_eq!(cerrojo(&celular.tiene)[&0], b"cuatro");
    });
}

#[test]
fn lo_copiado_sale_como_lo_que_es() {
    let texto = |t: &str, privado| Armado::nuevo(Copiado::Texto { texto: t.into(), privado });
    let motivo = |a: Armado| (a.oferta.is_none(), a.fuera[0].por);
    assert_eq!(texto(" https://Ejemplo.pe/a\n", false).oferta, Some(Oferta::Enlace("https://ejemplo.pe/a".into())));
    // Una clave es una clave, aunque parezca otra cosa.
    let clave = "https://ejemplo.pe/a".to_string();
    assert_eq!(texto(&clave, true).oferta, Some(Oferta::Texto { texto: clave, privado: true }));
    let justo = "ñ".repeat(1000);
    assert_eq!(texto(&justo, false).oferta, Some(Oferta::Texto { texto: justo.clone(), privado: false }));
    // Largo: un archivo que solo está en la memoria.
    let largo = texto(&(justo.clone() + "."), false);
    assert_eq!(largo.oferta, Some(Oferta::Archivos(vec![Archivo { nombre: "Texto.txt".into(), tamano: 2001 }])));
    let mut leido = String::new();
    largo.cosas[0].abrir().unwrap().read_to_string(&mut leido).unwrap();
    assert_eq!(leido, justo.clone() + ".");
    assert_eq!(motivo(texto(&(justo + "."), true)), (true, PorQue::ClaveLarga));
    assert_eq!(motivo(texto(" \n", false)), (true, PorQue::NadaCopiado));
    assert_eq!(motivo(Armado::nuevo(Copiado::Nada)), (true, PorQue::NadaCopiado));
    assert_eq!(motivo(Armado::nuevo(Copiado::Ocupado)), (true, PorQue::PortapapelesOcupado));
    let captura = Armado::nuevo(Copiado::Imagen(vec![1, 2]));
    assert_eq!(captura.oferta, Some(Oferta::Archivos(vec![Archivo { nombre: "Captura.png".into(), tamano: 2 }])));
}

#[test]
fn que_se_confirma_y_que_no_sale() {
    let c = Carpeta::nueva("envio-lista");
    let poner = |nombre: &str, bytes: &[u8]| {
        let ruta = c.join(nombre);
        fs::write(&ruta, bytes).unwrap();
        ruta
    };
    let url = |de: &str| format!("[InternetShortcut]\r\nURL={de}\r\n").into_bytes();
    // Un .url solo sale como su página, y se enseña antes.
    let pagina = Armado::de_rutas(&[poner("Vídeo.url", &url("https://ejemplo.pe/v"))]);
    assert_eq!(pagina.oferta, Some(Oferta::Enlace("https://ejemplo.pe/v".into())));
    assert!(pagina.confirmar());
    assert!(pagina.en_lista(None).0.de_url, "y se dice que el archivo no pasa");
    let copiado = Copiado::Texto { texto: "https://ejemplo.pe/v".into(), privado: false };
    assert!(!Armado::nuevo(copiado).en_lista(None).0.de_url);
    let juego = Armado::de_rutas(&[poner("Juego.url", &url("steam://rungameid/1"))]);
    assert_eq!((juego.oferta.is_none(), juego.fuera[0].por), (true, PorQue::EsteTipo));

    let fotos: Vec<PathBuf> = (0..101).map(|i| poner(&format!("{i}.jpg"), b"x")).collect();
    assert!(!Armado::de_rutas(&fotos[..3]).confirmar());
    assert!(Armado::de_rutas(&fotos[..4]).confirmar());
    assert_eq!(Armado::de_rutas(&fotos[..100]).cosas.len(), 100);
    assert_eq!(Armado::de_rutas(&fotos).fuera[0].por, PorQue::Demasiados);
    for programa in ["a.exe", "a.sh", "a.apk"] {
        assert!(Armado::de_rutas(&[poner(programa, b"x")]).confirmar(), "{programa}");
    }
    // Grandes sin ocupar disco.
    let grande = |nombre: &str, tamano| {
        let ruta = c.join(nombre);
        let archivo = File::create(&ruta).unwrap();
        archivo.set_len(tamano).unwrap();
        ruta
    };
    let [a, b, d] = ["a.mp4", "b.mp4", "d.mp4"].map(|n| grande(n, MAX_ARCHIVO));
    assert_eq!(Armado::de_rutas(&[a.clone(), b.clone()]).cosas.len(), 2);
    assert_eq!(Armado::de_rutas(&[a, b, d]).fuera[0].por, PorQue::PesanMucho);
    assert_eq!(Armado::de_rutas(&[grande("e.mp4", MAX_ARCHIVO + 1)]).fuera[0].por, PorQue::MuyGrande);
}

/// Un envío inventado, para los avisos.
fn vista(n: u32, sale: bool, nombres: &[&str], fase: Fase, resultados: &[Option<Resultado>]) -> motor::Vista {
    let archivos: Vec<_> = nombres.iter().map(|n| Archivo { nombre: (*n).into(), tamano: 1 }).collect();
    let par = Huella([7; 32]);
    let envio = envios::Vista {
        n,
        par,
        sale,
        oferta: Arc::new(Oferta::Archivos(archivos)),
        prohibidos: 0,
        aceptados: 0,
        fase,
        resultados: resultados.to_vec(),
        van: 0,
        total: 0,
        por_segundo: 0,
        lento: false,
        queda: None,
    };
    let e = EnMarcha { envio, para_contestar: None, nombres: BTreeMap::new(), antes: (0, 0), por_repetir: 0 };
    let ficha = Ficha { nombre: "Pixel 8".into(), ..Ficha::default() };
    let envio = Vista { envio: Some(e), ..Vista::default() };
    motor::Vista { fichas: Fichas::from([(par, ficha)]), envio, ..motor::Vista::default() }
}

#[test]
fn un_programa_guardado_quita_copiar_a_todo_el_envio() {
    let (si, no) = (Some(Resultado::Guardado), Some(Resultado::NoAceptado));
    let fin = Fase::Fin(Final::Listo);
    let copia = |sale, nombres: &[&str], resultados: &[Option<Resultado>]| {
        vista(1, sale, nombres, fin, resultados).envio.envio.unwrap().se_copia()
    };
    let con_programa = ["a.jpg", "b.exe"];
    // En Linux no se copia nada.
    assert_eq!(copia(false, &["a.jpg", "b.pdf"], &[si, si]), cfg!(windows));
    assert_eq!(copia(false, &con_programa, &[si, no]), cfg!(windows), "el programa no se guardó");
    assert!(!copia(false, &con_programa, &[si, si]));
    assert!(!copia(false, &["a.jpg", "b.pdf"], &[no, None]), "nada guardado");
    assert!(!copia(true, &["a.jpg", "b.pdf"], &[si, si]), "sale de la PC");
    // Manda el nombre con el que quedó.
    let mut e = vista(1, false, &["a.jpg"], fin, &[si]).envio.envio.unwrap();
    e.nombres.insert(0, "a.exe".into());
    assert!(!e.se_copia());
}

/// El título del aviso de ese envío, sin la ventana delante.
fn avisado(e: EnMarcha, idioma: Idioma) -> Option<String> {
    let v = motor::Vista { envio: Vista { envio: Some(e), ..Vista::default() }, ..motor::Vista::default() };
    titulo(&v, idioma)
}

fn titulo(v: &motor::Vista, idioma: Idioma) -> Option<String> {
    match Avisado::default().toca(v, idioma, false) {
        Toca::Avisar(titulo, _) => Some(titulo),
        Toca::Nada => None,
        otra => panic!("{otra:?}"),
    }
}

#[test]
fn el_aviso_sale_una_vez_y_solo_si_no_se_ve_la_ventana() {
    let mut a = Avisado::default();
    let fotos = ["a.jpg", "b.jpg", "c.jpg"];
    let v = vista(1, false, &fotos, Fase::Preguntando, &[None; 3]);
    let pregunta =
        Toca::AvisarYa("Pixel 8 quiere enviarte 3 fotos".into(), "Haz clic para responder. Tienes 1 minuto.");
    assert_eq!(a.toca(&motor::Vista::default(), Idioma::Es, false), Toca::Nada);
    assert_eq!(a.toca(&v, Idioma::Es, false), pregunta);
    assert_eq!(a.toca(&v, Idioma::Es, false), Toca::Nada, "una vez");
    // Abrió la ventana: ya la ve.
    assert_eq!(a.toca(&v, Idioma::Es, true), Toca::Retirar);
    assert_eq!(a.toca(&v, Idioma::Es, true), Toca::Nada);
    assert_eq!(a.toca(&v, Idioma::Es, false), Toca::Nada, "si la esconde, ya lo sabe");
    // La siguiente se contesta en otro sitio o vence.
    let v = vista(2, false, &["a.exe"], Fase::Preguntando, &[None]);
    assert!(matches!(a.toca(&v, Idioma::En, false), Toca::AvisarYa(t, _) if t == "Pixel 8 wants to send you a program"));
    let v = vista(2, false, &["a.exe"], Fase::Pasando(0), &[None]);
    assert_eq!(a.toca(&v, Idioma::En, false), Toca::Retirar);
    // Con la ventana delante no se avisa nunca.
    let v = vista(3, false, &["a.jpg"], Fase::Fin(Final::Listo), &[Some(Resultado::Guardado)]);
    assert_eq!(a.toca(&v, Idioma::Es, true), Toca::Nada);
}

#[test]
fn cada_final_avisa_lo_suyo_sin_nombres_de_archivo() {
    let (si, no) = (Some(Resultado::Guardado), Some(Resultado::Fallo));
    let contesto = |r| Final::Contesto(r);
    let corte = Final::Corte(None);
    for (sale, fin, resultados, es, en) in [
        (false, Final::Listo, [si, si], Some("Guardado en Descargas"), "Saved to Downloads"),
        (false, Final::Listo, [si, no], Some("Llegó 1 de 2"), "1 of 2 arrived"),
        // Lo que la persona no quiso también se cuenta.
        (false, Final::Listo, [si, Some(Resultado::NoAceptado)], Some("Llegó 1 de 2"), "1 of 2 arrived"),
        (true, Final::Listo, [si, Some(Resultado::NoAceptado)], Some("Llegó 1 de 2"), "1 of 2 arrived"),
        // Ninguno: la causa, como en la ventana.
        (false, Final::Listo, [Some(Resultado::Antivirus); 2], Some("Tu antivirus lo quitó"), "Your antivirus removed it"),
        (false, Final::Listo, [Some(Resultado::SinProteger); 2], Some("No se pudo proteger. Se borró"), "Couldn't protect it. Deleted"),
        (false, Final::Listo, [Some(Resultado::NoLoDejo); 2], Some("Windows no dejó guardarlo"), "Windows didn't let it be saved"),
        (true, Final::Listo, [Some(Resultado::NoSeLeyo); 2], Some("No se pudo leer"), "It couldn't be read"),
        (true, Final::Corte(Some(Corte::Reemplazado)), [None, None], Some("Otro celular tomó el lugar"), "Another phone took its place"),
        (false, contesto(Respuesta::NadieContesto), [None, None], Some("Pixel 8 quiso enviarte 2 archivos"), "Pixel 8 wanted to send you 2 files"),
        (false, contesto(Respuesta::Rechazado), [None, None], None, ""),
        (false, corte, [None, None], Some("Se cortó la conexión"), "The connection was lost"),
        (false, Final::Cancelado { por_mi: true }, [None, None], None, ""),
        (false, Final::Cancelado { por_mi: false }, [None, None], Some("Lo cancelaron en tu celular"), "It was cancelled on your phone"),
        (true, Final::Listo, [si, si], Some("Llegó a tu celular"), "It reached your phone"),
        (true, corte, [si, None], Some("Llegó 1 de 2"), "1 of 2 arrived"),
        (true, contesto(Respuesta::Rechazado), [None, None], Some("Tu celular no lo aceptó"), "Your phone didn't accept it"),
        (true, contesto(Respuesta::NadieContesto), [None, None], Some("Nadie contestó en tu celular"), "Nobody answered on your phone"),
        (true, contesto(Respuesta::SinEspacio(1)), [None, None], Some("No hay espacio en tu celular"), "Your phone is out of space"),
        (true, contesto(Respuesta::NoRecibo), [None, None], Some("Tu celular no recibe de esta PC"), "Your phone doesn't receive from this PC"),
        (true, contesto(Respuesta::NoValida), [None, None], Some("No se envió"), "It wasn't sent"),
    ] {
        let v = vista(1, sale, &["secreto.jpg", "secreto.pdf"], Fase::Fin(fin), &resultados);
        for (idioma, esperado) in [(Idioma::Es, es), (Idioma::En, es.map(|_| en))] {
            assert_eq!(titulo(&v, idioma).as_deref(), esperado, "{sale} {fin:?}");
        }
        assert!(!format!("{:?}", v.envio).contains("secreto"));
    }
    // El nombre con que quedó tampoco se dice.
    let mut v = vista(1, false, &["secreto.jpg"], Fase::Fin(Final::Listo), &[si]);
    v.envio.envio.as_mut().unwrap().nombres.insert(0, "secreto (2).jpg".into());
    assert_eq!(titulo(&v, Idioma::Es).as_deref(), Some("Guardado en Descargas"));
}
