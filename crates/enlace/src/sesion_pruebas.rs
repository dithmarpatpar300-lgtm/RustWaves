//! Pruebas que necesitan mirar por dentro de la sesión.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::crypto::ring::sign::any_supported_type;
use rustls::pki_types::PrivateKeyDer;
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use tokio::time::timeout;

use super::*;
use crate::emparejar_de_prueba;

const PLAZO: Duration = Duration::from_secs(5);

fn archivo(nombre: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rustwaves-unit-{}-{nombre}.txt", std::process::id()))
}

fn limpiar(nombre: &str) {
    let _ = std::fs::remove_file(archivo(nombre));
    let _ = std::fs::remove_file(archivo(nombre).with_extension("lock"));
}

fn servidor(nombre: &str, identidad: Identidad) -> Servidor {
    let _ = std::fs::remove_file(archivo(nombre));
    let confianza = Confianza::cargar(&archivo(nombre)).unwrap();
    Servidor::abrir(identidad, confianza, "127.0.0.1:0".parse().unwrap()).unwrap()
}

/// El certificado de la víctima con una clave que no es la suya.
fn copia_sin_clave(victima: &Identidad) -> Arc<SingleCertAndKey> {
    let ajena = Identidad::nueva().unwrap();
    let firma = any_supported_type(&PrivateKeyDer::Pkcs8(ajena.clave.clone_key())).unwrap();
    Arc::new(SingleCertAndKey::from(CertifiedKey::new(vec![victima.certificado.clone()], firma)))
}

async fn intentar(config: ClientConfig, direccion: SocketAddr) -> Option<(Endpoint, Connection)> {
    let punto = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    let conexion = timeout(PLAZO, punto.connect_with(config, direccion, NOMBRE).unwrap()).await.ok()?.ok()?;
    Some((punto, conexion))
}

#[test]
fn el_cupo_tiene_tope_total_y_por_direccion() {
    let ip = |n: u8| IpAddr::from([192, 168, 1, n]);
    assert!(hay_cupo(&[ip(1)], ip(1)));
    assert!(!hay_cupo(&[ip(1), ip(1)], ip(1)), "una dirección no ocupa todo");
    assert!(hay_cupo(&[ip(1), ip(1)], ip(2)));
    assert!(!hay_cupo(&[ip(1), ip(2), ip(3), ip(4)], ip(5)));
}

#[test]
fn el_permiso_se_junta_en_silencio_pero_con_tope() {
    let inicio = Instant::now();
    let a_la_vez = |r: &mut Ritmo, ahora| (0..100_000).filter(|_| r.admite(ahora)).count();
    let mut r = Ritmo::nuevo(inicio);
    assert_eq!(a_la_vez(&mut r, inicio), 400);
    // Tras 3 s de atasco entran los 600 retenidos, y sobra para lo nuevo.
    assert_eq!(a_la_vez(&mut r, inicio + Duration::from_secs(3)), 1200);
    let mucho = inicio + Duration::from_secs(3600);
    assert_eq!(a_la_vez(&mut r, mucho), 2000);
    assert_eq!(a_la_vez(&mut r, mucho + Duration::from_secs(1)), 400, "el ritmo sostenido no sube");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
// Sostener el cerrojo a través de las esperas es justo lo que se prueba.
#[expect(clippy::await_holding_lock)]
async fn lo_que_llega_mientras_se_autoriza_se_descarta() {
    // La PC se arma a mano para ver, desde su lado, qué le ha llegado.
    let identidad = Identidad::nueva().unwrap();
    let punto = Endpoint::server(config_servidor(&identidad).unwrap(), "127.0.0.1:0".parse().unwrap()).unwrap();
    limpiar("carrera");
    let confianza = Confianza::cargar(&archivo("carrera")).unwrap();
    let (pendiente, codigo) = Pendiente::nueva(Instant::now()).unwrap();
    // Uno de la lista: entra sin número, así que se autoriza al leer su saludo.
    let mut estado = Estado::nuevo(confianza);
    estado.pendiente = Some(pendiente);
    let yo = Identidad::nueva().unwrap();
    estado.confianza.recordar(yo.huella()).unwrap();
    let estado = Arc::new(Mutex::new(estado));
    let config = configuracion_cliente(&yo, identidad.huella()).unwrap();
    let (celular, en_pc) = tokio::join!(intentar(config, punto.local_addr().unwrap()), async {
        punto.accept().await.unwrap().await.unwrap()
    });
    let (_punto, conexion) = celular.unwrap();

    // Con el cerrojo tomado, la autorización tarda lo que tarde un disco lento.
    let freno = cerrojo(&estado);
    let (mut envio, mut recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(&Saludo::Emparejar { codigo, nombre: Some(String::new()) })).await.unwrap();
    envio.finish().unwrap();
    // Con el saludo entero ya en la PC, atenderlo va derecho hasta el cerrojo.
    assert_eq!(timeout(PLAZO, envio.stopped()).await.unwrap().unwrap(), None);
    let (empieza, empezo) = tokio::sync::oneshot::channel();
    // En un hilo aparte: parado en el cerrojo no puede frenar a la red.
    let atiende = tokio::task::spawn_blocking({
        let (en_pc, estado) = (en_pc.clone(), estado.clone());
        move || {
            empieza.send(()).unwrap();
            tokio::runtime::Handle::current().block_on(saludar(en_pc, &estado))
        }
    });
    timeout(PLAZO, empezo).await.unwrap().unwrap();
    // Esta pausa no puede hacerla fallar: solo da tiempo a parar en el cerrojo,
    // para notar si algún día se tirara lo de antes sin haber autorizado aún.
    tokio::time::sleep(Duration::from_millis(200)).await;
    conexion.send_datagram(Bytes::from_static(b"antes")).unwrap();
    let llego = async {
        while en_pc.stats().frame_rx.datagram == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    timeout(PLAZO, llego).await.expect("«antes» no llegó a la PC");
    drop(freno);

    assert_eq!(timeout(PLAZO, recibo.read_to_end(1)).await.unwrap().unwrap(), [ACEPTADO]);
    let Atendida::Entra(pc) = timeout(PLAZO, atiende).await.unwrap().unwrap().unwrap() else { panic!("pregunta") };
    conexion.send_datagram(Bytes::from_static(b"despues")).unwrap();
    assert_eq!(&timeout(PLAZO, pc.recibir()).await.unwrap().unwrap()[..], b"despues");
    limpiar("carrera");
}

// Con un solo hilo nada sale mientras se llena la cola: es un atasco.
#[tokio::test(flavor = "current_thread")]
async fn un_atasco_no_acumula_sonido_viejo() {
    let s = servidor("atasco", Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let yo = Identidad::nueva().unwrap();
    let cliente = emparejar_de_prueba::con(&s, &yo, &i).await.unwrap();
    let pc = timeout(PLAZO, s.aceptar()).await.unwrap().unwrap();
    for n in 0..200u8 {
        pc.enviar(Bytes::from(vec![n; 200])).unwrap();
    }
    let primero = timeout(PLAZO, cliente.recibir()).await.unwrap().unwrap()[0];
    assert!(primero >= 150, "llegó el {primero}: se guardó de más");
    limpiar("atasco");
}

#[tokio::test(flavor = "multi_thread")]
async fn m5_la_sesion_no_cambia_de_direccion() {
    let s = servidor("migrar", Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let config = configuracion_cliente(&Identidad::nueva().unwrap(), i.huella).unwrap();
    let (punto, conexion) = intentar(config, i.direccion).await.unwrap();
    let (mut envio, mut recibo) = conexion.open_bi().await.unwrap();
    envio.write_all(&codificar(&Saludo::Emparejar { codigo: i.codigo, nombre: Some(String::new()) })).await.unwrap();
    envio.finish().unwrap();
    let mut pide = [0u8; 5];
    recibo.read_exact(&mut pide).await.unwrap();
    emparejar_de_prueba::escribir(&s, pide[1..].try_into().unwrap());
    assert_eq!(recibo.read_to_end(1).await.unwrap(), [ACEPTADO]);
    let pc = timeout(PLAZO, s.aceptar()).await.unwrap().unwrap();

    punto.rebind(std::net::UdpSocket::bind("127.0.0.2:0").unwrap()).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    conexion.send_datagram(Bytes::from_static(b"desde otra")).unwrap();
    assert!(timeout(Duration::from_secs(1), pc.recibir()).await.is_err());
    limpiar("migrar");
}

#[tokio::test(flavor = "multi_thread")]
async fn una_pc_con_el_certificado_copiado_no_engana() {
    let pc = Identidad::nueva().unwrap();
    let mut tls = rustls::ServerConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_client_cert_verifier(Arc::new(CualquierEquipo))
        .with_cert_resolver(copia_sin_clave(&pc));
    tls.alpn_protocols = ALPN.map(<[u8]>::to_vec).to_vec();
    let config = ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls).unwrap()));
    let falsa = Endpoint::server(config, "127.0.0.1:0".parse().unwrap()).unwrap();
    let direccion = falsa.local_addr().unwrap();
    let atiende = tokio::spawn(async move {
        if let Some(e) = falsa.accept().await {
            let _sostenida = e.await;
            tokio::time::sleep(PLAZO).await;
        }
    });

    let yo = Identidad::nueva().unwrap();
    let config = configuracion_cliente(&yo, pc.huella()).unwrap();
    assert!(intentar(config, direccion).await.is_none());
    atiende.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn un_celular_con_el_certificado_copiado_no_entra() {
    let s = servidor("copiado", Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let celular = Identidad::nueva().unwrap();
    cerrojo(&s.estado).confianza.recordar(celular.huella()).unwrap();

    let mut tls = rustls::ClientConfig::builder_with_provider(proveedor())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SoloEstaPc(i.huella)))
        .with_client_cert_resolver(copia_sin_clave(&celular));
    tls.alpn_protocols = ALPN.map(<[u8]>::to_vec).to_vec();
    let config = ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).unwrap()));

    // El saludo puede llegar a escribirse, pero la PC nunca entrega la sesión.
    let entro = async {
        let (_punto, conexion) = intentar(config, i.direccion).await?;
        let (mut envio, mut recibo) = conexion.open_bi().await.ok()?;
        envio.write_all(&codificar(&Saludo::Conocido)).await.ok()?;
        envio.finish().ok()?;
        recibo.read_to_end(1).await.ok()
    };
    assert_ne!(entro.await, Some(vec![ACEPTADO]));
    assert!(timeout(Duration::from_secs(1), s.aceptar()).await.is_err());
    limpiar("copiado");
}

/// El archivo tiene su freno de verdad en la conexión, y se va con él.
#[tokio::test(flavor = "multi_thread")]
async fn el_archivo_abre_su_sitio_y_lo_devuelve() {
    let s = servidor("frenado", Identidad::nueva().unwrap());
    let i = s.invitar().unwrap();
    let yo = Identidad::nueva().unwrap();
    let celular = emparejar_de_prueba::con(&s, &yo, &i).await.unwrap();
    let pc = timeout(PLAZO, s.aceptar()).await.unwrap().unwrap();
    // Con la red callada la ventana es otra: se mira justo tras una respuesta.
    let ventana = async || {
        let (mut envio, mut recibo) = pc.conexion.open_bi().await.unwrap();
        envio.write_all(b"a").await.unwrap();
        envio.finish().unwrap();
        let (mut de_vuelta, _) = celular.conexion.accept_bi().await.unwrap();
        de_vuelta.finish().unwrap();
        recibo.read_to_end(1).await.unwrap();
        pc.conexion.congestion_state().window()
    };
    let sin = ventana().await;

    pc.enviar(Bytes::from_static(&[2, 0])).unwrap();
    assert!(!pc.hay_sonido(), "un aviso no es sonido");
    let frenado = pc.con_archivo();
    assert!(!frenado.ajustar());
    assert!(ventana().await > sin);
    pc.enviar(Bytes::from_static(&[3, 0])).unwrap();
    assert!(frenado.ajustar());
    // En el otro equipo cuenta al llegar.
    while timeout(PLAZO, celular.recibir()).await.unwrap().unwrap()[0] != 3 {}
    assert!(celular.hay_sonido());
    drop(frenado);
    assert_eq!(ventana().await, sin);
    limpiar("frenado");
}
