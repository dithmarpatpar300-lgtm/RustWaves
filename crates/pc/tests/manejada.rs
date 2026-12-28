//! La PC maneja la música de un celular de mentira, con la conexión de verdad.

use std::sync::Arc;
use std::time::{Duration, Instant};

use enlace::confianza::Confianza;
use enlace::control::{Caso, Control, Medio, Mira, Orden, Volumen};
use enlace::estado::{CAP_MI_MUSICA, Equipo, Mensaje, Mic};
use enlace::identidad::Identidad;
use enlace::protocolo::Saludo;
use enlace::sesion::{Servidor, Sesion, conectar};
use novedad::Version;
use pc::Mezcla;
use pc::manejada::{Lugar, Mandos, Manejada, Toque};

const HOJA: Control = Control::Mirar { que: Mira::Hoja, baile: false, programa: 0 };
const NADA: Control = Control::Mirar { que: Mira::Nada, baile: false, programa: 0 };

/// Una PC a la espera de celulares.
fn con_la_pc(nombre: &str, prueba: impl AsyncFnOnce(Arc<Servidor>, Arc<Mezcla>)) {
    let carpeta = std::env::temp_dir().join(format!("rustwaves-manejada-{nombre}-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    pc::prioridad::entorno().unwrap().block_on(async {
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let servidor =
            Arc::new(Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap());
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        tokio::spawn(pc::recepcion::atender(servidor.clone(), mezcla.clone(), None, |_| ()));
        prueba(servidor, mezcla).await;
    });
    let _ = std::fs::remove_dir_all(&carpeta);
}

/// Un celular que obedece: contesta los avisos y apunta lo que le piden.
struct Celular {
    sesion: Sesion,
    capacidades: u32,
    puede: bool,
    medio: Medio,
    volumen: u8,
    /// Las veces que hace como si una orden o un volumen no le hubiera llegado.
    pierde: usize,
    visto: u16,
    movido: u16,
    /// Lo que le pidió la PC, tal como llegó.
    pedidos: Vec<Control>,
}

impl Celular {
    async fn emparejar(servidor: &Servidor, capacidades: u32) -> Celular {
        let i = servidor.invitar().unwrap();
        let suya = Identidad::nueva().unwrap();
        let sesion = conectar(&suya, i.huella, i.direccion, Saludo::Emparejar(i.codigo)).await.unwrap();
        let medio = Medio { id: 1, suena: true, pausa: true, siguiente: true, ..Medio::default() };
        let (visto, movido, pedidos) = (0, 0, Vec::new());
        Celular { sesion, capacidades, puede: true, medio, volumen: 60, pierde: 0, visto, movido, pedidos }
    }

    fn decir(&self, aviso: Mensaje) {
        self.sesion.enviar(aviso.codificar().into()).unwrap();
    }

    fn latir(&self) {
        let version = Version { mayor: 0, menor: 6, parche: 5 };
        self.decir(Mensaje::Equipo(Equipo { version, capacidades: self.capacidades, android: 36 }));
        self.decir(Mensaje::Celular { mic: Mic::Apagado, pedido: None, nombre: "Prueba".into() });
    }

    fn contar(&self, mira: bool) {
        self.decir(Mensaje::Control(Control::Permiso { puede: self.puede, visto: self.visto, caso: Caso::Hecho }));
        if self.puede && mira {
            self.decir(Mensaje::Control(Control::Medio(Some(self.medio.clone()))));
            let pc = Some(Volumen { valor: self.volumen, mudo: false });
            let volumenes = Control::Volumenes { visto: self.movido, pc, solo_celular: false, programas: Vec::new() };
            self.decir(Mensaje::Control(volumenes));
        }
    }

    fn obedecer(&mut self, control: Control) {
        self.pedidos.push(control.clone());
        let perdida = !matches!(control, Control::Mirar { .. }) && self.pierde > 0;
        if perdida {
            self.pierde -= 1;
            return;
        }
        match control {
            Control::Mandar { n, orden, .. } => {
                self.visto = n;
                match orden {
                    Orden::Pausar => self.medio.suena = false,
                    Orden::Seguir => self.medio.suena = true,
                    _ => {}
                }
            }
            Control::Mover { n, valor, .. } => (self.movido, self.volumen) = (n, valor),
            _ => {}
        }
        self.contar(control != NADA);
    }

    /// Vive hasta que la PC enseñe esto, latiendo cada 300 ms.
    async fn hasta(&mut self, mezcla: &Mezcla, espera: Manejada) {
        let desde = Instant::now();
        while mezcla.manejada() != espera {
            let ahora = mezcla.manejada();
            assert!(desde.elapsed() < Duration::from_secs(5), "se quedó en {ahora:?}, no en {espera:?}");
            self.vivir(Duration::from_millis(60)).await;
        }
    }

    async fn vivir(&mut self, dura: Duration) {
        self.latir();
        let fin = tokio::time::Instant::now() + dura;
        while let Ok(datos) = tokio::time::timeout_at(fin, self.sesion.recibir()).await {
            if let Some(Mensaje::Control(control)) = Mensaje::leer(&datos.unwrap()) {
                self.obedecer(control);
            }
        }
    }

    /// Lo que la PC pide sin que el celular diga nada.
    async fn oir(&mut self, dura: Duration) -> Vec<Control> {
        let (fin, mut dichos) = (tokio::time::Instant::now() + dura, Vec::new());
        while let Ok(datos) = tokio::time::timeout_at(fin, self.sesion.recibir()).await {
            if let Some(Mensaje::Control(control)) = Mensaje::leer(&datos.unwrap()) {
                dichos.push(control);
            }
        }
        dichos
    }
}

fn hay(suena: bool, volumen: u8) -> Manejada {
    let (volumen, pasos, ondas, callo) = (Some(volumen), 0, false, false);
    Manejada::Hay(Mandos { suena, pausa: true, anterior: false, siguiente: true, volumen, pasos, ondas, callo })
}

#[test]
fn dice_que_mira_con_cada_latido_y_solo_a_quien_se_deja() {
    con_la_pc("mira", async |servidor, mezcla| {
        let mut otro = Celular::emparejar(&servidor, 0).await;
        mezcla.mirar_manejada(Lugar::Ventana, true);
        otro.vivir(Duration::from_millis(400)).await;
        assert!(otro.pedidos.is_empty(), "{:?}", otro.pedidos);
        mezcla.mirar_manejada(Lugar::Ventana, false);

        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        for _ in 0..3 {
            celular.vivir(Duration::from_millis(150)).await;
        }
        assert_eq!(celular.pedidos, [NADA, NADA, NADA]);
        // Al verse no espera al latido, y después va con cada uno.
        mezcla.mirar_manejada(Lugar::Ventana, true);
        assert_eq!(celular.oir(Duration::from_millis(300)).await, [HOJA]);
        celular.pedidos.clear();
        for _ in 0..2 {
            celular.vivir(Duration::from_millis(150)).await;
        }
        assert_eq!(celular.pedidos, [HOJA, HOJA]);
        mezcla.mirar_manejada(Lugar::Ventana, false);
        assert_eq!(celular.oir(Duration::from_millis(300)).await, [NADA]);
        // Quieta y conectada, sin latido no sale nada.
        assert!(celular.oir(Duration::from_millis(500)).await.is_empty());
    });
}

#[test]
fn las_ordenes_llegan_aunque_se_pierda_alguna() {
    con_la_pc("ordenes", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Ventana, true);
        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        celular.hasta(&mezcla, hay(true, 60)).await;

        celular.pierde = 2;
        mezcla.tocar(Toque::Pausar);
        celular.hasta(&mezcla, hay(false, 60)).await;
        let pausar = Control::Mandar { n: 1, programa: 1, orden: Orden::Pausar };
        assert_eq!(celular.pedidos.iter().filter(|p| **p == pausar).count(), 3, "se repite hasta que contesta");
        mezcla.tocar(Toque::Seguir);
        celular.hasta(&mezcla, hay(true, 60)).await;

        // El botón apagado no sale; el otro, sí.
        celular.pedidos.clear();
        mezcla.tocar(Toque::Anterior);
        mezcla.tocar(Toque::Siguiente);
        celular.vivir(Duration::from_millis(300)).await;
        let mandadas: Vec<_> = celular.pedidos.iter().filter(|p| matches!(p, Control::Mandar { .. })).collect();
        assert_eq!(mandadas, [&Control::Mandar { n: 3, programa: 1, orden: Orden::Siguiente }]);

        // La barra se queda donde la deja el dedo, y el celular la confirma.
        mezcla.tocar(Toque::Volumen(0));
        assert_eq!(mezcla.manejada(), hay(true, 0));
        celular.vivir(Duration::from_millis(300)).await;
        assert_eq!((celular.volumen, mezcla.manejada()), (0, hay(true, 0)));
        mezcla.tocar(Toque::Volumen(35));
        celular.vivir(Duration::from_millis(300)).await;
        assert_eq!((celular.volumen, mezcla.manejada()), (35, hay(true, 35)));
        // Si nunca contesta, vuelve a donde estaba de verdad.
        celular.pierde = usize::MAX;
        mezcla.tocar(Toque::Volumen(90));
        assert_eq!(mezcla.manejada(), hay(true, 90));
        celular.vivir(Duration::from_millis(1_200)).await;
        assert_eq!(mezcla.manejada(), hay(true, 35));
    });
}

#[test]
fn quitar_el_permiso_borra_lo_que_se_veia_y_no_sale_ninguna_orden() {
    con_la_pc("permiso", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Menu, true);
        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        celular.puede = false;
        celular.hasta(&mezcla, Manejada::Apagada).await;
        celular.puede = true;
        celular.hasta(&mezcla, hay(true, 60)).await;
        celular.puede = false;
        celular.hasta(&mezcla, Manejada::Apagada).await;
        celular.pedidos.clear();
        mezcla.tocar(Toque::Pausar);
        mezcla.tocar(Toque::Volumen(5));
        celular.vivir(Duration::from_millis(400)).await;
        assert!(celular.pedidos.iter().all(|p| *p == HOJA), "{:?}", celular.pedidos);
    });
}

/// La tarea del primero se corta a medias, con una orden suya en camino.
#[test]
fn de_un_celular_a_otro_no_pasa_nada() {
    con_la_pc("relevo", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Ventana, true);
        let mut primero = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        primero.hasta(&mezcla, hay(true, 60)).await;

        let segundo = Celular::emparejar(&servidor, CAP_MI_MUSICA);
        let tocando = async {
            // Mientras entra el otro se sigue tocando.
            loop {
                mezcla.tocar(Toque::Pausar);
                mezcla.tocar(Toque::Volumen(5));
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let mut segundo = tokio::select! {
            segundo = segundo => segundo,
            () = tocando => unreachable!(),
        };
        segundo.puede = false;
        // El primero ya no está cuando se le corta.
        while primero.sesion.recibir().await.is_ok() {}
        segundo.hasta(&mezcla, Manejada::Apagada).await;
        segundo.vivir(Duration::from_millis(500)).await;
        assert!(segundo.pedidos.iter().all(|p| *p == HOJA), "{:?}", segundo.pedidos);

        // Y al irse el último no queda nada.
        segundo.sesion.cerrar();
        let vacia = async {
            while mezcla.manejada() != Manejada::Nada {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(3), vacia).await.expect("quedó algo");
    });
}

#[test]
fn callado_no_se_ensena_y_al_volver_si() {
    con_la_pc("callado", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Ventana, true);
        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        celular.hasta(&mezcla, hay(true, 60)).await;
        celular.oir(Duration::from_millis(2_800)).await;
        assert_eq!(mezcla.manejada(), Manejada::Nada);
        mezcla.tocar(Toque::Pausar);
        assert!(celular.oir(Duration::from_millis(400)).await.is_empty(), "sin conexión no se manda");
        celular.hasta(&mezcla, hay(true, 60)).await;
    });
}

/// Qué suena y cómo es su volumen llegan por la red; las ondas, solo si se ven.
#[test]
fn la_cancion_llega_y_las_ondas_se_piden_solo_si_se_ven() {
    con_la_pc("cancion", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Ventana, true);
        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        celular.hasta(&mezcla, hay(true, 60)).await;
        celular.pedidos.clear();
        mezcla.mirar_ondas(Lugar::Ventana, true);
        let pedidas = celular.oir(Duration::from_millis(300)).await;
        assert!(matches!(pedidas[..], [Control::Mirar { que: Mira::Hoja, baile: true, .. }]), "{pedidas:?}");

        let medio = Medio {
            id: 1,
            suena: true,
            va: 65_000,
            dura: 200_000,
            programa: "Spotify".into(),
            titulo: "Marea alta".into(),
            artista: "Los Faros".into(),
            ..Medio::default()
        };
        celular.decir(Mensaje::Control(Control::Medio(Some(medio))));
        celular.decir(Mensaje::Control(Control::Aparato { pasos: 15, ondas: true }));
        celular.decir(Mensaje::Control(Control::Baile([255, 0, 0, 6, 0, 0])));
        // Las ondas valen poco rato: no se espera a que se callen.
        celular.oir(Duration::from_millis(100)).await;
        let (como, cancion) = mezcla.que_suena();
        assert!(matches!(como, Manejada::Hay(Mandos { pasos: 15, ondas: true, .. })), "{como:?}");
        let cancion = cancion.expect("se sabe cuál es");
        assert_eq!([cancion.titulo, cancion.artista, cancion.programa], ["Marea alta", "Los Faros", "Spotify"]);
        assert_eq!(mezcla.onda_del_celular(), Some(([1.0, 0.0, 0.0], [1.0, 0.0, 0.0])));
        mezcla.mirar_ondas(Lugar::Ventana, false);
        assert_eq!(celular.oir(Duration::from_millis(300)).await, [HOJA]);
    });
}

/// Cada uno maneja al otro a la vez y los avisos no se cruzan.
#[test]
fn manejar_y_que_la_manejen_no_se_mezclan() {
    con_la_pc("los-dos", async |servidor, mezcla| {
        mezcla.mirar_manejada(Lugar::Ventana, true);
        let mut celular = Celular::emparejar(&servidor, CAP_MI_MUSICA).await;
        celular.hasta(&mezcla, hay(true, 60)).await;
        // Él pide lo de la PC, sin permiso: se le contesta que no, y lo suyo sigue.
        celular.oir(Duration::from_millis(200)).await;
        celular.decir(Mensaje::Control(HOJA));
        celular.decir(Mensaje::Control(Control::Mandar { n: 1, programa: 0, orden: Orden::Pausar }));
        let dichos = celular.oir(Duration::from_millis(300)).await;
        let no = Control::Permiso { puede: false, visto: 0, caso: Caso::Espera };
        assert_eq!(dichos, [no.clone(), no]);
        assert_eq!(mezcla.manejada(), hay(true, 60));
        // Y lo que él cuenta de lo suyo no tiene respuesta.
        celular.contar(true);
        assert!(celular.oir(Duration::from_millis(300)).await.is_empty());
    });
}
