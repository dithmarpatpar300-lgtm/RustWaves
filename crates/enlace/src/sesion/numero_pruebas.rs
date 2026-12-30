//! El número al emparejar, con la PC de verdad y celulares que cumplen y que no.

use std::future::pending;
use std::path::PathBuf;

use bytes::Bytes;
use quinn::RecvStream;
use tokio::sync::oneshot::channel;
use tokio::task::JoinHandle;

use super::*;
use crate::emparejar_de_prueba as persona;

const PLAZO: Duration = Duration::from_secs(5);
const RATO: Duration = Duration::from_millis(300);

struct Casa {
    pc: Arc<Servidor>,
    pide: watch::Receiver<Pide>,
    carpeta: PathBuf,
}

impl Drop for Casa {
    fn drop(&mut self) {
        self.pc.cerrar();
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

/// Un celular que ya enseña su número.
struct Celular {
    numero: [u8; 4],
    entra: JoinHandle<Result<Sesion, NoEntre>>,
    cancelar: oneshot::Sender<()>,
}

impl Casa {
    fn nueva(nombre: &str) -> Casa {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-numero-{}-{nombre}", std::process::id()));
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).unwrap();
        let confianza = Confianza::cargar(&carpeta.join("confianza.txt")).unwrap();
        let pc = Servidor::abrir(Identidad::nueva().unwrap(), confianza, "127.0.0.1:0".parse().unwrap()).unwrap();
        Casa { pide: pc.pide(), pc: Arc::new(pc), carpeta }
    }

    fn plazo(&self, plazo: Duration) {
        cerrojo(&self.pc.estado).plazo = plazo;
    }

    fn sin_pregunta(&self) -> bool {
        cerrojo(&self.pc.estado).pregunta.is_none()
    }

    fn conoce(&self, yo: &Identidad) -> bool {
        self.pc.conocidos().contains(&yo.huella())
    }

    async fn hasta(&mut self, que: impl FnMut(&Pide) -> bool) -> Pide {
        timeout(PLAZO, self.pide.wait_for(que)).await.expect("no se publicó").unwrap().clone()
    }

    async fn pregunta(&mut self) -> Quiere {
        match self.hasta(|p| matches!(p, Pide::Pregunta(_))).await {
            Pide::Pregunta(quien) => quien,
            _ => unreachable!(),
        }
    }

    async fn acaba(&mut self) -> NoEntro {
        match self.hasta(|p| matches!(p, Pide::Acabo(_))).await {
            Pide::Acabo(por) => por,
            _ => unreachable!(),
        }
    }

    async fn nadie_entra(&self) {
        assert!(timeout(RATO, self.pc.aceptar()).await.is_err());
    }

    /// Lee ese código y espera a tener su número.
    async fn lee(&self, yo: &Identidad, i: &Invitacion, nombre: &str) -> Celular {
        let (yo, nombre) = (Identidad::de_bytes(&yo.a_bytes()).unwrap(), nombre.to_string());
        let i = Invitacion { ..*i };
        let (dice, numero) = channel();
        let (cancelar, cancelado) = channel::<()>();
        let entra = tokio::spawn(async move {
            let cancelado = async {
                if cancelado.await.is_err() {
                    pending::<()>().await;
                }
            };
            emparejar(&yo, &i, &nombre, |n| dice.send(n).unwrap(), cancelado).await
        });
        Celular { numero: timeout(PLAZO, numero).await.unwrap().unwrap(), entra, cancelar }
    }
}

impl Celular {
    /// Cualquiera menos el suyo.
    fn otro(&self) -> [u8; 4] {
        if self.numero == *b"0000" { *b"0001" } else { *b"0000" }
    }

    async fn fin(self) -> Result<Sesion, NoEntre> {
        timeout(PLAZO, self.entra).await.expect("no acaba").unwrap()
    }
}

fn yo() -> Identidad {
    Identidad::nueva().unwrap()
}

// --- Un celular hecho a mano. ---

/// La conexión, y el punto que la sostiene.
async fn cruda(config: ClientConfig, i: &Invitacion) -> (Endpoint, Connection) {
    let punto = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    let conexion = punto.connect_with(config, i.direccion, NOMBRE).unwrap().await.unwrap();
    (punto, conexion)
}

async fn saluda(conexion: &Connection, saludo: &Saludo) -> RecvStream {
    let (mut envio, recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(saludo)).await.unwrap();
    envio.finish().unwrap();
    recibo
}

fn con_nombre(i: &Invitacion) -> Saludo {
    Saludo::Emparejar { codigo: i.codigo, nombre: Some("Raro".into()) }
}

/// La configuración de un celular con estas versiones.
fn con_versiones(yo: &Identidad, i: &Invitacion, versiones: &[&[u8]]) -> ClientConfig {
    let mut tls = rustls::ClientConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SoloEstaPc(i.huella)))
        .with_client_auth_cert(vec![yo.certificado.clone()], PrivateKeyDer::Pkcs8(yo.clave.clone_key()))
        .unwrap();
    tls.alpn_protocols = versiones.iter().map(|v| v.to_vec()).collect();
    let mut config = ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).unwrap()));
    config.transport_config(transporte(1));
    config
}

// --- Entrar. ---

#[tokio::test(flavor = "multi_thread")]
async fn no_entra_nada_hasta_escribir_su_numero() {
    let mut c = Casa::nueva("entra");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "Galaxy S26 Ultra").await;
    let quien = c.pregunta().await;
    assert_eq!((quien.nombre.as_str(), quien.quedan), ("Galaxy S26 Ultra", INTENTOS));
    let queda = quien.vence.saturating_duration_since(Instant::now());
    assert!(queda <= PLAZO_NUMERO && queda > PLAZO_NUMERO - PLAZO, "{queda:?}");
    c.nadie_entra().await;
    assert!(!c.conoce(&yo));
    // Pedir entrar como uno de la lista tampoco vale mientras tanto.
    assert!(conectar(&yo, i.huella, i.direccion).await.is_err());

    c.pc.contestar(quien.n, celular.numero);
    let en_pc = timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
    let sesion = celular.fin().await.unwrap();
    assert!(en_pc.por_codigo() && en_pc.par() == yo.huella() && c.conoce(&yo));
    assert_eq!(*c.pide.borrow(), Pide::Entro);
    sesion.enviar(Bytes::from_static(b"hola")).unwrap();
    assert_eq!(&timeout(PLAZO, en_pc.recibir()).await.unwrap().unwrap()[..], b"hola");
    // Y desde ahora entra solo.
    conectar(&yo, i.huella, i.direccion).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn hay_tres_intentos_y_el_ultimo_vale() {
    let mut c = Casa::nueva("intentos");
    for aciertan in [true, false] {
        let (yo, i) = (yo(), c.pc.invitar().unwrap());
        let celular = c.lee(&yo, &i, "").await;
        let n = c.pregunta().await.n;
        for quedan in [2, 1] {
            c.pc.contestar(n, celular.otro());
            assert_eq!(c.pregunta().await.quedan, quedan);
        }
        if aciertan {
            c.pc.contestar(n, celular.numero);
            celular.fin().await.unwrap();
            timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
        } else {
            c.pc.contestar(n, celular.otro());
            assert_eq!(c.acaba().await, NoEntro::Tres);
            // Acertar después ya no sirve.
            c.pc.contestar(n, celular.numero);
            assert!(matches!(celular.fin().await, Err(NoEntre::Rechazado)));
            c.nadie_entra().await;
        }
        assert_eq!(c.conoce(&yo), aciertan);
        assert!(c.sin_pregunta());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn contestar_a_otra_pregunta_no_hace_nada() {
    let mut c = Casa::nueva("otra");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    c.pc.contestar(n + 1, celular.numero);
    c.pc.no_es_mio(n + 1);
    assert_eq!(c.pregunta().await.quedan, INTENTOS);
    c.nadie_entra().await;
    assert!(!c.conoce(&yo));
}

#[tokio::test(flavor = "multi_thread")]
async fn uno_de_la_lista_entra_sin_numero_salvo_si_se_olvido() {
    let mut c = Casa::nueva("lista");
    let yo = yo();
    let i = c.pc.invitar().unwrap();
    persona::con(&c.pc, &yo, &i).await.unwrap();
    timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();

    let i = c.pc.invitar().unwrap();
    let vuelve = emparejar(&yo, &i, "", |_| panic!("se le pidió un número"), pending()).await;
    let en_pc = timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
    assert!(vuelve.is_ok() && en_pc.por_codigo());

    c.pc.olvidar(&yo.huella()).unwrap();
    let i = c.pc.invitar().unwrap();
    let _celular = c.lee(&yo, &i, "").await;
    c.pregunta().await;
    assert!(!c.conoce(&yo));
}

// --- No entrar. ---

/// Cada final, por los dos lados.
#[tokio::test(flavor = "multi_thread")]
async fn cada_final_se_dice_en_los_dos_lados() {
    type Hace = fn(&Servidor, u32);
    type Dice = fn(&NoEntre) -> bool;
    let finales: [(&str, Hace, Pide, Dice); 6] = [
        ("no es mío", |s, n| s.no_es_mio(n), Pide::Acabo(NoEntro::NoEsMio), |e| matches!(e, NoEntre::Rechazado)),
        ("otro código", |s, _| assert!(s.invitar().is_ok()), Pide::Nadie, |e| matches!(e, NoEntre::Vencido)),
        ("cancelar", |s, _| s.cancelar_invitacion(), Pide::Nadie, |e| matches!(e, NoEntre::Vencido)),
        ("olvidar a otro", |s, _| s.olvidar(&yo().huella()).unwrap(), Pide::Nadie, |e| matches!(e, NoEntre::Vencido)),
        ("salir", |s, _| s.despedir(), Pide::Nadie, |e| matches!(e, NoEntre::Corte)),
        ("cerrar", |s, _| s.cerrar(), Pide::Nadie, |e| matches!(e, NoEntre::Corte)),
    ];
    for (cual, hace, publica, dice) in finales {
        let mut c = Casa::nueva(&cual.replace(' ', "-"));
        let (yo, i) = (yo(), c.pc.invitar().unwrap());
        let celular = c.lee(&yo, &i, "").await;
        let n = c.pregunta().await.n;
        hace(&c.pc, n);
        assert_eq!(*c.pide.borrow(), publica, "{cual}");
        assert!(c.sin_pregunta(), "{cual}");
        // Lo escrito justo después no revive nada.
        c.pc.contestar(n, celular.numero);
        let fin = celular.fin().await.map(|_| ()).unwrap_err();
        assert!(dice(&fin), "{cual}: {fin:?}");
        assert!(!c.conoce(&yo), "{cual}");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(*c.pide.borrow(), publica, "{cual}: cambió después");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pasado_el_plazo_no_vale_ni_acertando() {
    let mut c = Casa::nueva("plazo");
    c.plazo(Duration::from_millis(400));
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    let numero = celular.numero;
    assert!(matches!(celular.fin().await, Err(NoEntre::Tiempo)));
    assert_eq!(c.acaba().await, NoEntro::Tiempo);
    c.pc.contestar(n, numero);
    assert!(!c.conoce(&yo) && c.sin_pregunta());
}

/// Aunque nadie haya notado todavía que venció.
#[tokio::test(flavor = "multi_thread")]
async fn acertar_tarde_es_llegar_tarde() {
    let mut c = Casa::nueva("tarde");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    let despues = Instant::now() + PLAZO_NUMERO;
    cerrojo(&c.pc.estado).contestar(n, celular.numero, despues);
    assert_eq!(c.acaba().await, NoEntro::Tiempo);
    assert!(matches!(celular.fin().await, Err(NoEntre::Tiempo)));
    assert!(!c.conoce(&yo));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelar_en_el_celular_se_nota_enseguida() {
    let mut c = Casa::nueva("cancela");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    let numero = celular.numero;
    celular.cancelar.send(()).unwrap();
    // Sin despedirse se tardaría los 10 s de silencio.
    let nota = timeout(Duration::from_secs(1), c.acaba()).await.expect("la PC no lo nota");
    assert_eq!(nota, NoEntro::SeFue);
    assert!(matches!(timeout(PLAZO, celular.entra).await.unwrap().unwrap(), Err(NoEntre::Cancelado)));
    c.pc.contestar(n, numero);
    assert!(!c.conoce(&yo));

    // Antes de tener número tampoco deja nada.
    let i = c.pc.invitar().unwrap();
    let ya = emparejar(&yo, &i, "", |_| panic!("sin número"), async {}).await;
    assert!(matches!(ya, Err(NoEntre::Cancelado)));
}

/// Con la conexión ya cerrada, y antes de que la espera lo note: no se guarda.
#[tokio::test(flavor = "multi_thread")]
async fn acertar_cuando_ya_se_fue_no_lo_guarda() {
    let mut c = Casa::nueva("ido");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    {
        let mut estado = cerrojo(&c.pc.estado);
        estado.pregunta.as_ref().unwrap().conexion.close(VarInt::from_u32(0), b"");
        estado.contestar(n, celular.numero, Instant::now());
    }
    assert_eq!(c.acaba().await, NoEntro::SeFue);
    assert!(!c.conoce(&yo));
}

#[tokio::test(flavor = "multi_thread")]
async fn si_no_se_puede_guardar_se_enteran_los_dos() {
    let mut c = Casa::nueva("disco");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    std::fs::create_dir(c.carpeta.join("confianza.tmp")).unwrap();
    c.pc.contestar(n, celular.numero);
    assert!(matches!(celular.fin().await, Err(NoEntre::SinGuardar)));
    assert!(matches!(timeout(PLAZO, c.pc.aceptar()).await.unwrap(), Err(Error::Disco(_))));
    assert!(!c.conoce(&yo) && *c.pide.borrow() == Pide::Nadie);
}

// --- Dos a la vez. ---

#[tokio::test(flavor = "multi_thread")]
async fn el_segundo_que_lee_el_mismo_codigo_se_entera() {
    let mut c = Casa::nueva("dos");
    let (primero, segundo, i) = (yo(), yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&primero, &i, "Primero").await;
    let sin_numero = |_| panic!("tiene número");
    let r = emparejar(&segundo, &i, "Segundo", sin_numero, pending()).await;
    assert!(matches!(r, Err(NoEntre::OtroAntes)), "{r:?}", r = r.map(|_| ()));
    // Quien no sabe el código no se entera de que hay una pregunta.
    let inventado = Invitacion { codigo: Codigo([0; 16]), ..i };
    let r = emparejar(&segundo, &inventado, "", sin_numero, pending()).await;
    assert!(matches!(r, Err(NoEntre::Vencido)));
    // El primero sigue igual.
    let quien = c.pregunta().await;
    assert_eq!((quien.nombre.as_str(), quien.quedan), ("Primero", INTENTOS));
    c.pc.contestar(quien.n, celular.numero);
    celular.fin().await.unwrap();
    assert!(c.conoce(&primero) && !c.conoce(&segundo));
}

/// Los de la lista entran a la vez que se pregunta, también desde la misma dirección.
#[tokio::test(flavor = "multi_thread")]
async fn la_pregunta_no_ocupa_un_cupo() {
    let mut c = Casa::nueva("cupo");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let _celular = c.lee(&yo, &i, "").await;
    c.pregunta().await;
    let mut mudas = Vec::new();
    // Todos los sitios que da a una dirección, menos uno.
    for _ in 1..PENDIENTES_POR_IP {
        let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
        mudas.push(cruda(config, &i).await);
    }
    let conocido = Identidad::nueva().unwrap();
    cerrojo(&c.pc.estado).confianza.recordar(conocido.huella()).unwrap();
    let antes = Instant::now();
    timeout(PLAZO, conectar(&conocido, i.huella, i.direccion)).await.unwrap().unwrap();
    // Sin sitio, esperaría a que se soltara una de las mudas.
    assert!(antes.elapsed() < Duration::from_secs(1), "{:?}", antes.elapsed());
    timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
    assert!(!c.sin_pregunta());
}

// --- Versiones distintas. ---

#[tokio::test(flavor = "multi_thread")]
async fn una_app_de_antes_no_entra_diga_lo_que_diga() {
    for versiones in [&ALPN[1..], &ALPN[..]] {
        let mut c = Casa::nueva(&format!("antes-{}", versiones.len()));
        let (yo, i) = (yo(), c.pc.invitar().unwrap());
        let (_punto, conexion) = cruda(con_versiones(&yo, &i, versiones), &i).await;
        let viejo = Saludo::Emparejar { codigo: i.codigo, nombre: None };
        let mut recibo = saluda(&conexion, &viejo).await;
        assert_eq!(timeout(PLAZO, recibo.read_to_end(8)).await.unwrap().unwrap(), [RECHAZADO]);
        assert_eq!(c.acaba().await, NoEntro::Anterior);
        assert!(!c.conoce(&yo) && c.sin_pregunta());
        // El código se gastó.
        assert!(matches!(emparejar(&yo, &i, "", |_| panic!(), pending()).await, Err(NoEntre::Vencido)));

        // Ya en la lista sí: su clave es la prueba.
        cerrojo(&c.pc.estado).confianza.recordar(yo.huella()).unwrap();
        let i = c.pc.invitar().unwrap();
        for saludo in [Saludo::Emparejar { codigo: i.codigo, nombre: None }, Saludo::Conocido] {
            let (_punto, conexion) = cruda(con_versiones(&yo, &i, versiones), &i).await;
            let mut recibo = saluda(&conexion, &saludo).await;
            assert_eq!(timeout(PLAZO, recibo.read_to_end(8)).await.unwrap().unwrap(), [ACEPTADO]);
            timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
        }
    }
}

/// Acordar la de antes y saludar con la nueva tampoco se salta el número.
#[tokio::test(flavor = "multi_thread")]
async fn acordar_la_version_de_antes_no_quita_el_numero() {
    let mut c = Casa::nueva("acuerda");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let (_punto, conexion) = cruda(con_versiones(&yo, &i, &ALPN[1..]), &i).await;
    let mut recibo = saluda(&conexion, &con_nombre(&i)).await;
    let mut pide = [0u8; 5];
    timeout(PLAZO, recibo.read_exact(&mut pide)).await.unwrap().unwrap();
    assert_eq!(pide[0], NUMERO);
    c.pregunta().await;
    assert!(!c.conoce(&yo));
}

/// Una PC como las de antes de la 0.9.0. Devuelve el saludo que le llegó en cada conexión.
fn pc_de_antes(contesta: &'static [Option<u8>]) -> (Invitacion, JoinHandle<Vec<Vec<u8>>>) {
    let suya = Identidad::nueva().unwrap();
    let mut tls = rustls::ServerConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_client_cert_verifier(Arc::new(CualquierEquipo))
        .with_single_cert(vec![suya.certificado.clone()], PrivateKeyDer::Pkcs8(suya.clave.clone_key()))
        .unwrap();
    tls.alpn_protocols = vec![b"rustwaves/1".to_vec()];
    let config = ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls).unwrap()));
    let punto = Endpoint::server(config, "127.0.0.1:0".parse().unwrap()).unwrap();
    let i = Invitacion { direccion: punto.local_addr().unwrap(), huella: suya.huella(), codigo: Codigo([5; 16]) };
    let tarea = tokio::spawn(async move {
        let (mut saludos, mut abiertas) = (Vec::new(), Vec::new());
        for dice in contesta {
            let conexion = punto.accept().await.unwrap().await.unwrap();
            let (mut envio, mut recibo) = conexion.accept_bi().await.unwrap();
            // Las de antes no leían ni un byte más.
            saludos.push(recibo.read_to_end(18).await.unwrap());
            match dice {
                Some(dice) => {
                    envio.write_all(&[*dice]).await.unwrap();
                    envio.finish().unwrap();
                    let _ = envio.stopped().await;
                }
                None => conexion.close(VarInt::from_u32(0), b""),
            }
            abiertas.push(conexion);
        }
        saludos
    });
    (i, tarea)
}

#[tokio::test(flavor = "multi_thread")]
async fn con_una_pc_de_antes_se_empareja_como_antes() {
    let (i, pc) = pc_de_antes(&[Some(ACEPTADO), Some(RECHAZADO)]);
    let yo = yo();
    let sin_numero = |_| panic!("esa PC no sabe pedirlo");
    emparejar(&yo, &i, "Galaxy", sin_numero, pending()).await.unwrap();
    // Solo rechaza un código porque ya no vale.
    let r = emparejar(&yo, &i, "Galaxy", sin_numero, pending()).await;
    assert!(matches!(r, Err(NoEntre::Vencido)));
    let viejo = codificar(&Saludo::Emparejar { codigo: i.codigo, nombre: None });
    assert_eq!(timeout(PLAZO, pc).await.unwrap().unwrap(), [viejo.clone(), viejo]);
}

/// Un fallo con una PC nueva no hace probar la forma de antes: la PC diría en falso
/// que la app es vieja.
#[tokio::test(flavor = "multi_thread")]
async fn un_corte_no_baja_de_version() {
    let mut c = Casa::nueva("corte");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    c.pregunta().await;
    let conexion = cerrojo(&c.pc.estado).pregunta.as_ref().unwrap().conexion.clone();
    conexion.close(VarInt::from_u32(0), b"");
    assert!(matches!(celular.fin().await, Err(NoEntre::Corte)));
    // Ni en ese intento ni en el siguiente se vio una app de antes.
    assert_eq!(c.acaba().await, NoEntro::SeFue);
    let i = c.pc.invitar().unwrap();
    let _otro = c.lee(&yo, &i, "").await;
    c.pregunta().await;
}

// --- Quien no cumple. ---

/// Uno que no deja que le escriban no se queda puesto para siempre.
#[tokio::test(flavor = "multi_thread")]
async fn quien_no_deja_escribirle_vence_igual() {
    let mut c = Casa::nueva("sordo");
    c.plazo(Duration::from_millis(500));
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let mut config = con_versiones(&yo, &i, &ALPN);
    let mut t = TransportConfig::default();
    t.stream_receive_window(VarInt::from_u32(0));
    config.transport_config(Arc::new(t));
    let (_punto, conexion) = cruda(config, &i).await;
    let _recibo = saluda(&conexion, &con_nombre(&i)).await;
    c.pregunta().await;
    assert_eq!(c.acaba().await, NoEntro::Tiempo);
    assert!(c.sin_pregunta());
    // Y se le cierra: no queda una conexión colgada.
    assert!(timeout(PLAZO, conexion.closed()).await.is_ok());
}

/// Mientras se pregunta no puede abrir nada más ni cambiar de nombre.
#[tokio::test(flavor = "multi_thread")]
async fn mientras_se_pregunta_solo_hay_un_canal() {
    let mut c = Casa::nueva("canal");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let (_punto, conexion) = cruda(configuracion_cliente(&yo, i.huella).unwrap(), &i).await;
    let mut recibo = saluda(&conexion, &con_nombre(&i)).await;
    let mut pide = [0u8; 5];
    timeout(PLAZO, recibo.read_exact(&mut pide)).await.unwrap().unwrap();
    assert!(timeout(RATO, conexion.open_bi()).await.is_err(), "pudo abrir otro canal");
    assert!(timeout(RATO, conexion.open_uni()).await.is_err(), "pudo abrir uno de ida");
    assert_eq!(c.pregunta().await.nombre, "Raro");
}

/// El plazo vence mientras se guarda un acierto: vale el acierto.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn acertar_en_el_ultimo_instante_vale() {
    let mut c = Casa::nueva("ultimo");
    c.plazo(Duration::from_millis(400));
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "").await;
    let quien = c.pregunta().await;
    let numero = celular.numero;
    {
        // Con el cerrojo tomado el plazo pasa y la espera no puede sacar la pregunta.
        let mut estado = cerrojo(&c.pc.estado);
        std::thread::sleep(quien.vence.saturating_duration_since(Instant::now()) + Duration::from_millis(100));
        estado.contestar(quien.n, numero, quien.vence - Duration::from_millis(1));
    }
    celular.fin().await.unwrap();
    timeout(PLAZO, c.pc.aceptar()).await.unwrap().unwrap();
    assert!(c.conoce(&yo) && *c.pide.borrow() == Pide::Entro);
}

/// Acertó, pero nadie recoge su sesión: la ventana no se queda esperándola.
#[tokio::test(flavor = "multi_thread")]
async fn si_la_sesion_no_llega_a_nadie_se_deja_de_esperar() {
    let mut c = Casa::nueva("sin-sitio");
    let conocido = Identidad::nueva().unwrap();
    cerrojo(&c.pc.estado).confianza.recordar(conocido.huella()).unwrap();
    let i = c.pc.invitar().unwrap();
    // La fila de sesiones listas, llena.
    let mut listas = Vec::new();
    for _ in 0..PENDIENTES {
        listas.push(conectar(&conocido, i.huella, i.direccion).await.unwrap());
    }
    let yo = yo();
    let celular = c.lee(&yo, &i, "").await;
    let n = c.pregunta().await.n;
    c.pc.contestar(n, celular.numero);
    c.hasta(|p| *p == Pide::Nadie).await;
    // Lo aprobaron: queda en la lista, y ahí se puede ver y olvidar.
    assert!(c.conoce(&yo));
}

/// Uno que se fue sin que se notara tarda en despedirse: lo suyo no pisa al siguiente.
#[tokio::test(flavor = "multi_thread")]
async fn lo_que_acaba_tarde_no_borra_al_que_acaba_de_entrar() {
    let mut c = Casa::nueva("tardio");
    let (uno, otro, i) = (yo(), yo(), c.pc.invitar().unwrap());
    let _viejo = c.lee(&uno, &i, "").await;
    let viejo = c.pregunta().await.n;
    let i = c.pc.invitar().unwrap();
    let celular = c.lee(&otro, &i, "").await;
    let n = c.pregunta().await.n;
    c.pc.contestar(n, celular.numero);
    cerrojo(&c.pc.estado).no_llego(viejo);
    assert_eq!(*c.pide.borrow(), Pide::Entro);
    cerrojo(&c.pc.estado).no_llego(n);
    assert_eq!(*c.pide.borrow(), Pide::Nadie);
}

/// El mismo celular, con el mismo código y otro nombre, por otra conexión.
#[tokio::test(flavor = "multi_thread")]
async fn el_nombre_no_cambia_despues_de_tener_numero() {
    let mut c = Casa::nueva("fijo");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "Primero").await;
    let antes = c.pregunta().await;
    let dice = std::str::from_utf8(&celular.numero).unwrap();
    let r = emparejar(&yo, &i, &format!("Escribe {dice}"), |_| panic!("otro número"), pending()).await;
    assert!(matches!(r, Err(NoEntre::Vencido)));
    assert_eq!(c.pregunta().await, antes);
    c.pc.contestar(antes.n, celular.numero);
    celular.fin().await.unwrap();
}

// --- El número. ---

#[test]
fn son_cuatro_cifras_sin_favoritas() {
    let mut veces = [[0u32; 10]; 4];
    for _ in 0..10_000 {
        for (sitio, cifra) in cifras().unwrap().into_iter().enumerate() {
            assert!(cifra.is_ascii_digit());
            veces[sitio][usize::from(cifra - b'0')] += 1;
        }
    }
    // Se esperan 1000 de cada una; a 200 está a más de seis veces lo que se mueve el azar.
    assert!(veces.iter().flatten().all(|v| v.abs_diff(1000) < 200), "{veces:?}");
}

/// Lo que ve la ventana no lo lleva.
#[tokio::test(flavor = "multi_thread")]
async fn lo_publicado_no_dice_el_numero() {
    let mut c = Casa::nueva("callado");
    let (yo, i) = (yo(), c.pc.invitar().unwrap());
    let celular = c.lee(&yo, &i, "Sin cifras").await;
    let numero = celular.numero;
    let callado = |que: &Pide| {
        // La hora trae cifras de sobra, que podrían coincidir.
        let dicho = match que {
            Pide::Pregunta(Quiere { n, nombre, vence: _, quedan }) => format!("{n:?} {nombre:?} {quedan:?}"),
            otro => format!("{otro:?}"),
        };
        for forma in [String::from_utf8(numero.to_vec()).unwrap(), format!("{numero:?}")] {
            assert!(!dicho.contains(&forma), "{dicho}");
        }
    };
    let n = c.pregunta().await.n;
    callado(&c.pide.borrow());
    c.pc.contestar(n, celular.otro());
    callado(&c.pide.borrow());
    c.pc.no_es_mio(n);
    callado(&c.pide.borrow());
    let error = celular.fin().await.map(|_| ()).unwrap_err();
    assert_eq!(format!("{error:?}"), "Rechazado");
}
