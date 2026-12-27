//! La mitad de Linux. Lo que aún no está se dice como «no»: sin fondo
//! translúcido y sin «Copiar».

use std::ffi::{CStr, OsString};
use std::fs::{DirBuilder, File, OpenOptions, Permissions};
use std::io::{ErrorKind, Read};
use std::net::{IpAddr, Ipv4Addr};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use cpal::traits::DeviceTrait;

use crate::fichas::Fecha;

mod fuentes;
pub use self::fuentes::*;

/// La salida muda donde suena el celular: es la que el programa abre.
pub const CABLE: &str = "rustwaves_interno";

/// El micrófono que las demás aplicaciones eligen.
pub const CABLE_SALIDA: &str = "RustWaves";

/// Si el idioma de la sesión es español.
pub fn en_espanol() -> bool {
    es_espanol(["LC_ALL", "LC_MESSAGES", "LANG"].map(std::env::var_os))
}

/// Manda la primera variable con algo, como en el resto del sistema.
fn es_espanol(variables: [Option<OsString>; 3]) -> bool {
    let manda = variables.into_iter().flatten().find(|v| !v.is_empty());
    manda.is_some_and(|v| v.to_string_lossy().starts_with("es"))
}

/// En Linux no hay paquete publicado: ninguna copia se actualiza sola.
pub fn copia() -> crate::actualizar::Copia {
    crate::actualizar::Copia::Suelta
}

/// El `curl` del sistema; si no está, no se puede buscar.
pub fn curl() -> Option<Command> {
    Some(Command::new("curl"))
}

/// Donde viven la clave, la lista de confianza y los ajustes.
pub fn carpeta() -> Result<PathBuf, &'static str> {
    carpeta_de(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn carpeta_de(datos: Option<OsString>, casa: Option<OsString>) -> Result<PathBuf, &'static str> {
    Ok(base(datos, casa, ".local/share").ok_or("falta HOME")?.join("rustwaves"))
}

/// Una carpeta del usuario: la de la variable, que solo cuenta si es una ruta
/// completa, como pide la norma; si no, `resto` dentro de su casa.
fn base(variable: Option<OsString>, casa: Option<OsString>, resto: &str) -> Option<PathBuf> {
    match variable.map(PathBuf::from).filter(|v| v.is_absolute()) {
        Some(carpeta) => Some(carpeta),
        None => casa.filter(|c| !c.is_empty()).map(|c| PathBuf::from(c).join(resto)),
    }
}

/// La hora del reloj de la PC.
pub fn ahora() -> Fecha {
    // SAFETY: `tm` son enteros y un puntero, válidos a cero; `time` admite un
    // puntero nulo y `localtime_r` solo escribe en `t`.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&libc::time(std::ptr::null_mut()), &mut t);
        t
    };
    let corto = |n: i32| u8::try_from(n).unwrap_or_default();
    let anio = u16::try_from(t.tm_year + 1900).unwrap_or_default();
    Fecha { anio, mes: corto(t.tm_mon + 1), dia: corto(t.tm_mday), hora: corto(t.tm_hour), minuto: corto(t.tm_min) }
}

/// Cuánto lleva encendida esta PC y cuánto de eso ha estado despierta.
pub fn relojes() -> (Duration, Duration) {
    let leer = |cual| {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: escribe en `t`, que vive durante la llamada.
        unsafe { libc::clock_gettime(cual, &mut t) };
        Duration::new(t.tv_sec.try_into().unwrap_or(0), t.tv_nsec.try_into().unwrap_or(0))
    };
    let despierta = leer(libc::CLOCK_MONOTONIC);
    (leer(libc::CLOCK_BOOTTIME), despierta)
}

/// La batería de esta PC: de 0 a 100 y si se está cargando. `None` si no tiene
/// o no se sabe.
pub fn bateria() -> Option<(u8, bool)> {
    std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|fuente| {
        let dato = |que| std::fs::read_to_string(fuente.path().join(que)).unwrap_or_default();
        de_la_fuente(&dato("type"), &dato("scope"), &dato("capacity"), &dato("status"))
    })
}

/// Los mouse y los mandos salen en el mismo sitio, con `scope` «Device».
fn de_la_fuente(tipo: &str, alcance: &str, carga: &str, estado: &str) -> Option<(u8, bool)> {
    let carga = carga.trim().parse().ok().filter(|c| *c <= 100)?;
    (tipo.trim() == "Battery" && alcance.trim() != "Device").then_some((carga, estado.trim() == "Charging"))
}

/// El nombre por el que esta PC contesta en la red; vacío si no se sabe.
pub fn nombre_en_la_red() -> String {
    let entero = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    entero.trim().split('.').next().unwrap_or_default().to_owned()
}

/// Las direcciones IPv4 de las interfaces con puerta de salida. Las internas
/// (bucle, Docker, máquinas virtuales) no la tienen y no cuentan.
pub fn direcciones() -> Vec<IpAddr> {
    let rutas = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    con_salida(&rutas, interfaces())
}

fn con_salida(rutas: &str, interfaces: Vec<(String, Ipv4Addr)>) -> Vec<IpAddr> {
    // Cada línea: interfaz, destino y más. El destino cero es «cualquier sitio».
    let salidas: Vec<&str> = rutas
        .lines()
        .filter_map(|linea| {
            let mut campos = linea.split_whitespace();
            let (nombre, destino) = (campos.next()?, campos.next()?);
            (destino == "00000000").then_some(nombre)
        })
        .collect();
    interfaces.into_iter().filter(|(n, _)| salidas.contains(&n.as_str())).map(|(_, ip)| ip.into()).collect()
}

/// Cada dirección IPv4 de la PC, con el nombre de su interfaz.
fn interfaces() -> Vec<(String, Ipv4Addr)> {
    let mut lista = Vec::new();
    let mut primera = std::ptr::null_mut();
    // SAFETY: `getifaddrs` deja en `primera` una lista que vive hasta
    // `freeifaddrs`; cada nombre termina en cero y una dirección `AF_INET` es un
    // `sockaddr_in`.
    unsafe {
        if libc::getifaddrs(&mut primera) != 0 {
            return lista;
        }
        let mut actual = primera;
        while let Some(interfaz) = actual.as_ref() {
            actual = interfaz.ifa_next;
            let direccion = interfaz.ifa_addr;
            if direccion.is_null() || i32::from((*direccion).sa_family) != libc::AF_INET {
                continue;
            }
            let ip = (*direccion.cast::<libc::sockaddr_in>()).sin_addr.s_addr;
            let nombre = CStr::from_ptr(interfaz.ifa_name).to_string_lossy();
            // `eth0:1` es otra dirección de `eth0`.
            let nombre = nombre.split(':').next().unwrap_or_default().to_string();
            lista.push((nombre, Ipv4Addr::from(ip.to_ne_bytes())));
        }
        libc::freeifaddrs(primera);
    }
    lista
}

/// La carpeta de datos, cerrada a los demás usuarios.
pub fn crear_carpeta(carpeta: &Path) -> std::io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(carpeta)?;
    // La que ya estaba conserva los permisos que tenía.
    std::fs::set_permissions(carpeta, Permissions::from_mode(0o700))
}

/// Lee el archivo de la clave. El de otro usuario no se usa; el que esté
/// abierto de más, se cierra.
pub fn leer_clave(ruta: &Path) -> std::io::Result<Vec<u8>> {
    // SAFETY: no recibe nada.
    leer_como(ruta, unsafe { libc::geteuid() })
}

fn leer_como(ruta: &Path, yo: u32) -> std::io::Result<Vec<u8>> {
    let mut archivo = File::open(ruta)?;
    // Se pregunta por el archivo ya abierto, no otra vez por su nombre.
    let datos = archivo.metadata()?;
    if datos.uid() != yo {
        let que = format!("{} es de otro usuario", ruta.display());
        return Err(std::io::Error::new(ErrorKind::PermissionDenied, que));
    }
    if datos.mode() & 0o077 != 0 {
        archivo.set_permissions(Permissions::from_mode(0o600))?;
    }
    let mut bytes = Vec::new();
    archivo.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Aún no se sabe leer: en la lista va la letra.
pub fn icono_de(_ruta: &str) -> Option<(usize, Vec<u8>)> {
    None
}

/// PulseAudio o PipeWire. Se pide por su nombre: sin servidor, el que la
/// biblioteca elige sola caería a ALSA sin avisar.
pub fn anfitrion() -> Result<cpal::Host, cpal::Error> {
    cpal::host_from_id(cpal::HostId::PulseAudio)
}

/// La salida se reconoce por su nombre en el sistema, no por el que se ve.
pub fn nombre(salida: &cpal::Device) -> String {
    salida.id().map(|id| id.id().to_string()).unwrap_or_default()
}

/// Si sirve para oírse: la salida muda del micrófono no suena en ninguna parte.
pub fn se_oye(salida: &cpal::Device) -> bool {
    nombre(salida) != CABLE
}

/// Lo que se le pide a la salida: el servidor convierte lo que haga falta, y
/// una trama por bloque (sin pedirlo, guardaría unos 2 segundos).
pub fn formato(_salida: &cpal::Device) -> Result<(cpal::StreamConfig, cpal::SampleFormat), cpal::Error> {
    let config = cpal::StreamConfig {
        channels: 1,
        sample_rate: audio::FRECUENCIA,
        buffer_size: cpal::BufferSize::Fixed(audio::MUESTRAS as u32),
    };
    Ok((config, cpal::SampleFormat::F32))
}

const LISTAR: [&str; 3] = ["list", "short", "modules"];
const SALIDA_MUDA: [&str; 7] = [
    "load-module",
    "module-null-sink",
    "sink_name=rustwaves_interno",
    "rate=48000",
    "channels=1",
    "channel_map=mono",
    "sink_properties=device.description=RustWaves-interno",
];
/// Hace falta porque Chrome y sus derivados no muestran los monitores.
const FUENTE: [&str; 5] = [
    "load-module",
    "module-remap-source",
    "source_name=rustwaves",
    "master=rustwaves_interno.monitor",
    "source_properties=device.description=RustWaves",
];

/// El micrófono «RustWaves», mientras viva. Es del servidor de sonido: si el
/// programa muere queda en silencio y, al volver a abrirlo, se reutiliza.
/// Solo la copia que tiene el candado lo pone y lo quita.
pub struct Microfono {
    candado: Option<File>,
    /// Cómo estaban las salidas cuando hubo que retirarlo por ser la
    /// predeterminada: mientras sigan así, no se vuelve a poner.
    vetado: Mutex<Option<String>>,
}

impl Microfono {
    pub fn nuevo(carpeta: &Path) -> Microfono {
        let candado = crear_carpeta(carpeta).and_then(|()| {
            OpenOptions::new().append(true).create(true).mode(0o600).open(carpeta.join("microfono.lock"))
        });
        let candado = candado.ok().filter(|c| c.try_lock().is_ok());
        Microfono { candado, vetado: Mutex::default() }
    }

    /// Si a esta copia le toca cuidar del micrófono.
    pub fn propio(&self) -> bool {
        self.candado.is_some()
    }

    /// Deja el micrófono puesto, o lo retira si por él entraría todo el sonido
    /// de la PC. Devuelve si está y si se acaba de poner; `None` sin `pactl` o
    /// sin servidor de sonido, que no se sabe.
    pub fn asegurar(&self) -> Option<(bool, bool)> {
        let mut vetado = crate::cerrojo(&self.vetado);
        self.candado.as_ref().and_then(|_| poner(&mut pactl, &mut vetado))
    }
}

impl Drop for Microfono {
    fn drop(&mut self) {
        if self.propio() {
            quitar(&mut pactl);
        }
    }
}

/// Una orden a `pactl`, sin intérprete y con tres segundos de tope. `None` si no
/// está o si falló.
fn pactl(orden: &[&str]) -> Option<String> {
    let hecho = Command::new("timeout").args(["3", "pactl"]).args(orden).env("LC_ALL", "C").output().ok()?;
    hecho.status.success().then(|| String::from_utf8_lossy(&hecho.stdout).into_owned())
}

/// Los números de los módulos de RustWaves en la lista de `pactl`: los del
/// micrófono y los de la salida muda.
fn modulos(lista: &str) -> (Vec<&str>, Vec<&str>) {
    let con = |que: &str| {
        let suyas = lista.lines().filter(|l| l.split_whitespace().any(|palabra| palabra == que));
        suyas.filter_map(|l| l.split_whitespace().next()).collect()
    };
    (con("source_name=rustwaves"), con("sink_name=rustwaves_interno"))
}

/// Si la salida predeterminada es la muda, lo que suena en la PC va a parar al
/// micrófono.
fn es_predeterminada(pactl: &mut impl FnMut(&[&str]) -> Option<String>) -> bool {
    pactl(&["get-default-sink"]).is_some_and(|nombre| nombre.trim() == CABLE)
}

/// La salida predeterminada y las que hay, sin contar la muda.
fn panorama(pactl: &mut impl FnMut(&[&str]) -> Option<String>) -> String {
    let mut vistas = pactl(&["get-default-sink"]).unwrap_or_default();
    for linea in pactl(&["list", "short", "sinks"]).unwrap_or_default().lines() {
        if let Some(nombre) = linea.split_whitespace().nth(1).filter(|n| *n != CABLE) {
            vistas += nombre;
            vistas += "\n";
        }
    }
    vistas
}

/// Si están los dos se reutilizan; si no, se quita lo que haya y se crean.
/// Devuelve lo que `Microfono::asegurar`.
fn poner(pactl: &mut impl FnMut(&[&str]) -> Option<String>, vetado: &mut Option<String>) -> Option<(bool, bool)> {
    let lista = pactl(&LISTAR)?;
    let (fuentes, mudas) = modulos(&lista);
    if fuentes.len() == 1 && mudas.len() == 1 {
        if !es_predeterminada(pactl) {
            return Some((true, false));
        }
        quitar(pactl);
        *vetado = Some(panorama(pactl));
        return Some((false, false));
    }
    for id in fuentes.iter().chain(&mudas) {
        pactl(&["unload-module", id]);
    }
    if vetado.as_deref().is_some_and(|antes| antes == panorama(pactl)) {
        return Some((false, false));
    }
    *vetado = None;
    if pactl(&SALIDA_MUDA).is_none() {
        return Some((false, false));
    }
    // Se mira antes de crear el micrófono: así no llega a oírse nada por él.
    if es_predeterminada(pactl) {
        quitar(pactl);
        *vetado = Some(panorama(pactl));
        return Some((false, false));
    }
    // A medias no sirve: la voz iría a una salida sin micrófono.
    if pactl(&FUENTE).is_none() {
        quitar(pactl);
        return Some((false, false));
    }
    Some((true, true))
}

/// Primero el micrófono y después su salida.
fn quitar(pactl: &mut impl FnMut(&[&str]) -> Option<String>) {
    let Some(lista) = pactl(&LISTAR) else { return };
    let (fuentes, mudas) = modulos(&lista);
    for id in fuentes.iter().chain(&mudas) {
        pactl(&["unload-module", id]);
    }
}

/// En Linux la clave no va cifrada: la protege el permiso del archivo.
pub fn proteger(datos: &[u8], _cifrar: bool) -> std::io::Result<Vec<u8>> {
    Ok(datos.to_vec())
}

/// El archivo donde se escribe la clave: nace legible solo para su usuario.
pub fn crear(ruta: &Path) -> std::io::Result<File> {
    // Uno que quedara de antes conservaría sus permisos.
    let _ = std::fs::remove_file(ruta);
    OpenOptions::new().write(true).create_new(true).mode(0o600).open(ruta)
}

/// Da a `temporal` su nombre definitivo sin pisar lo que ya esté.
pub fn colocar(temporal: &Path, ruta: &Path) -> std::io::Result<()> {
    std::fs::hard_link(temporal, ruta)?;
    std::fs::remove_file(temporal)
}

pub fn mica() -> bool {
    false
}

/// Donde se apunta que el escritorio abra RustWaves al iniciar sesión.
fn arranque() -> Option<PathBuf> {
    let config = base(std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"), ".config")?;
    Some(config.join("autostart/rustwaves.desktop"))
}

/// Si el escritorio abre al iniciar sesión **este** programa: el archivo de otra
/// copia no cuenta.
pub fn inicia_con_la_sesion() -> bool {
    arranque().zip(std::env::current_exe().ok()).is_some_and(|(ruta, programa)| apunta_a(&ruta, &programa))
}

/// Apunta (o borra) este programa en lo que se abre al iniciar sesión.
pub fn iniciar_con_la_sesion(si: bool) {
    if let (Some(ruta), Ok(programa)) = (arranque(), std::env::current_exe()) {
        // Si no se pudo, el interruptor se queda como estaba: se vuelve a leer.
        let _ = apuntar(&ruta, &programa, si);
    }
}

/// La orden, entre comillas y escapada como piden las entradas de escritorio.
fn orden_de_arranque(programa: &Path) -> String {
    let mut orden = String::from("Exec=\"");
    for c in programa.to_string_lossy().chars() {
        match c {
            '\\' => orden.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                orden.push_str(r"\\");
                orden.push(c);
            }
            '%' => orden.push_str("%%"),
            _ => orden.push(c),
        }
    }
    orden.push('"');
    orden
}

fn apunta_a(ruta: &Path, programa: &Path) -> bool {
    let texto = std::fs::read_to_string(ruta).unwrap_or_default();
    let orden = orden_de_arranque(programa);
    // Los escritorios la apagan con una de estas líneas, sin borrar el archivo.
    let apagada = ["Hidden=true", "X-GNOME-Autostart-enabled=false"];
    texto.lines().any(|l| l == orden) && !texto.lines().any(|l| apagada.contains(&l))
}

/// Sin argumentos: solo abre la ventana, no enciende nada.
fn apuntar(ruta: &Path, programa: &Path, si: bool) -> std::io::Result<()> {
    if !si {
        return std::fs::remove_file(ruta);
    }
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let orden = orden_de_arranque(programa);
    std::fs::write(ruta, format!("[Desktop Entry]\nType=Application\nName=RustWaves\n{orden}\nTerminal=false\n"))
}

/// Sin otra biblioteca no se llega al portapapeles: «Copiar» no se muestra.
pub const COPIA: bool = false;

pub fn sistema() -> String {
    "Linux".into()
}

pub fn copiar(_texto: &str) -> bool {
    false
}

/// En Linux cada escritorio lo dice a su manera: se anima.
pub fn animaciones() -> bool {
    true
}

pub fn avisar_fallo(que: &str) {
    eprintln!("RustWaves: {que}");
}

/// En Linux todavía no se calla ni se baja nada: no hay qué devolver.
pub fn al_apagar(_devolver: impl Fn() + Send + Sync + 'static) -> Option<isize> {
    None
}

#[cfg(test)]
mod pruebas {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn solo_cuenta_la_bateria_de_la_propia_maquina() {
        let de = de_la_fuente;
        assert_eq!(de("Battery\n", "", "62\n", "Discharging\n"), Some((62, false)));
        assert_eq!(de("Battery\n", "System\n", "100\n", "Charging\n"), Some((100, true)));
        assert_eq!(de("Battery\n", "", "0\n", "Full\n"), Some((0, false)));
        // El mouse, el enchufe, sin cifra y una que se pasa.
        assert_eq!(de("Battery\n", "Device\n", "45\n", "Discharging\n"), None);
        assert_eq!(de("Mains\n", "", "", ""), None);
        assert_eq!(de("Battery\n", "", "", "Unknown\n"), None);
        assert_eq!(de("Battery\n", "", "101\n", ""), None);
    }

    fn temporal(nombre: &str) -> PathBuf {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        carpeta
    }

    fn modo(ruta: &Path) -> u32 {
        std::fs::metadata(ruta).unwrap().permissions().mode() & 0o7777
    }

    fn poner_modo(ruta: &Path, modo: u32) {
        std::fs::set_permissions(ruta, Permissions::from_mode(modo)).unwrap();
    }

    #[test]
    fn la_clave_y_su_carpeta_quedan_solo_para_su_usuario() {
        let carpeta = temporal("permisos");
        poner_modo(&carpeta, 0o755);
        let primera = crate::clave::cargar_o_crear(&carpeta).unwrap().huella();
        let clave = carpeta.join("identidad.bin");
        assert_eq!((modo(&carpeta), modo(&clave)), (0o700, 0o600));

        poner_modo(&clave, 0o644);
        assert_eq!(crate::clave::cargar_o_crear(&carpeta).unwrap().huella(), primera);
        assert_eq!(modo(&clave), 0o600, "la que estaba abierta se cierra");
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn la_clave_de_otro_usuario_no_se_lee_ni_se_toca() {
        let carpeta = temporal("ajena");
        let ruta = carpeta.join("identidad.bin");
        std::fs::write(&ruta, "clave").unwrap();
        poner_modo(&ruta, 0o644);
        let yo = std::fs::metadata(&ruta).unwrap().uid();
        let fallo = leer_como(&ruta, yo + 1).unwrap_err();
        assert_eq!((fallo.kind(), modo(&ruta)), (ErrorKind::PermissionDenied, 0o644));
        assert_eq!(leer_como(&ruta, yo).unwrap(), b"clave");
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn solo_cuentan_las_redes_con_puerta_de_salida() {
        let rutas = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
                     eth0\t00000000\t01D015AC\t0003\t0\t0\t0\t00000000\n\
                     eth0\t00D015AC\t00000000\t0001\t0\t0\t0\t00F0FFFF\n\
                     docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\n\
                     tun0\t00000000\t00000000\t0001\t0\t0\t0\t00000080\n";
        let interfaces = [
            ("lo", [10, 255, 255, 254]),
            ("eth0", [172, 21, 208, 2]),
            ("docker0", [172, 17, 0, 1]),
            ("tun0", [10, 8, 0, 2]),
        ];
        let interfaces = interfaces.map(|(n, ip)| (n.to_string(), Ipv4Addr::from(ip))).to_vec();
        let ip = |a: [u8; 4]| IpAddr::from(a);
        assert_eq!(con_salida(rutas, interfaces), [ip([172, 21, 208, 2]), ip([10, 8, 0, 2])]);
    }

    type Pactl<'a> = dyn FnMut(&[&str]) -> Option<String> + 'a;

    /// Lo que se le manda a cambiar a un `pactl` de mentira que tiene `lista`,
    /// la salida `predeterminada` y al que le falla lo que empiece por `falla`.
    fn mandado_con(lista: &str, predeterminada: &str, falla: &str, que: impl FnOnce(&mut Pactl<'_>)) -> Vec<String> {
        let mut ordenes = Vec::new();
        que(&mut |orden| {
            let orden = orden.join(" ");
            match orden.as_str() {
                "list short modules" => Some(lista.to_string()),
                "get-default-sink" => Some(format!("{predeterminada}\n")),
                "list short sinks" => Some("1\taltavoces\tmodulo\n2\trustwaves_interno\tmodulo\n".to_string()),
                _ => {
                    let falla_esta = !falla.is_empty() && orden.starts_with(falla);
                    // De las de cargar basta el módulo.
                    ordenes.push(orden.split(' ').take(2).collect::<Vec<_>>().join(" "));
                    (!falla_esta).then(String::new)
                }
            }
        });
        ordenes
    }

    fn mandado(lista: &str, falla: &str, que: impl FnOnce(&mut Pactl<'_>)) -> Vec<String> {
        mandado_con(lista, "altavoces", falla, que)
    }

    /// Lo que hace `poner` y lo que dice que quedó.
    fn puesto(lista: &str, predeterminada: &str, vetado: &mut Option<String>) -> (Vec<String>, Option<(bool, bool)>) {
        let mut dice = None;
        let ordenes = mandado_con(lista, predeterminada, "", |mut p| dice = poner(&mut p, vetado));
        (ordenes, dice)
    }

    const DOS: &str = "7\tmodule-null-sink\tsink_name=rustwaves_interno rate=48000\t\n\
                       8\tmodule-remap-source\tsource_name=rustwaves master=rustwaves_interno.monitor\t\n\
                       9\tmodule-null-sink\tsink_name=rustwaves_interno_de_otro\t\n";
    const CARGAR: [&str; 2] = ["load-module module-null-sink", "load-module module-remap-source"];

    #[test]
    fn el_microfono_entero_se_reutiliza_y_a_medias_se_rehace() {
        let poner_en = |lista| puesto(lista, "altavoces", &mut None);
        assert_eq!(poner_en(DOS), (vec![], Some((true, false))));
        assert_eq!(poner_en(""), (CARGAR.map(String::from).to_vec(), Some((true, true))));
        let solo_la_muda = DOS.lines().next().unwrap();
        assert_eq!(poner_en(solo_la_muda).0, ["unload-module 7", CARGAR[0], CARGAR[1]]);
        // Sin servidor no se sabe: no se toca nada.
        assert_eq!(poner(&mut |_: &[&str]| None, &mut None), None);
    }

    #[test]
    fn si_es_la_salida_predeterminada_se_retira_y_no_vuelve_hasta_que_algo_cambie() {
        let mut vetado = None;
        let retirado = puesto(DOS, CABLE, &mut vetado);
        assert_eq!(retirado.0, ["unload-module 8", "unload-module 7"]);
        assert_eq!(retirado.1, Some((false, false)));
        // Con las salidas como estaban, ni se intenta.
        assert_eq!(puesto("", CABLE, &mut vetado), (vec![], Some((false, false))));
        // Cambió la predeterminada: se prueba otra vez.
        assert_eq!(puesto("", "audifonos", &mut vetado).1, Some((true, true)));
        assert_eq!(vetado, None);
    }

    #[test]
    fn si_al_crearla_queda_de_predeterminada_el_microfono_no_llega_a_existir() {
        // La lista de mentira no cambia: por eso no hay nada que quitar.
        assert_eq!(puesto("", CABLE, &mut None), (vec![CARGAR[0].to_string()], Some((false, false))));
    }

    #[test]
    fn se_quita_primero_el_microfono_y_lo_cargado_a_medias_no_queda() {
        assert_eq!(mandado(DOS, "", |mut p| quitar(&mut p)), ["unload-module 8", "unload-module 7"]);
        // La lista de mentira no cambia: por eso tras el fallo se vuelve a quitar el 7.
        let tras_fallar = mandado(DOS.lines().next().unwrap(), "load-module module-remap", |mut p| {
            assert_eq!(poner(&mut p, &mut None), Some((false, false)));
        });
        assert_eq!(tras_fallar, ["unload-module 7", CARGAR[0], CARGAR[1], "unload-module 7"]);
    }

    #[test]
    fn solo_se_inicia_con_la_sesion_si_apunta_a_este_programa() {
        let carpeta = temporal("arranque");
        let ruta = carpeta.join("autostart/rustwaves.desktop");
        let (este, otro) = (Path::new("/opt/mis cosas/rustwaves"), Path::new("/usr/bin/rustwaves"));
        assert!(!apunta_a(&ruta, este));
        apuntar(&ruta, este, true).unwrap();
        assert!(apunta_a(&ruta, este) && !apunta_a(&ruta, otro));
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(texto.lines().any(|l| l == "Exec=\"/opt/mis cosas/rustwaves\""), "{texto}");
        std::fs::write(&ruta, texto + "Hidden=true\n").unwrap();
        assert!(!apunta_a(&ruta, este), "apagada desde el escritorio");
        apuntar(&ruta, este, false).unwrap();
        assert!(!ruta.exists());
        assert_eq!(orden_de_arranque(Path::new("/a$b%c")), r#"Exec="/a\\$b%%c""#);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn la_carpeta_sigue_la_norma_y_sin_casa_no_se_inventa() {
        let de = |datos: &str, casa: &str| carpeta_de(Some(datos.into()), Some(casa.into()));
        assert_eq!(de("/datos", "/casa").unwrap(), Path::new("/datos/rustwaves"));
        assert_eq!(de("relativa", "/casa").unwrap(), Path::new("/casa/.local/share/rustwaves"));
        assert!(de("", "").is_err());
    }

    #[test]
    fn manda_la_primera_variable_de_idioma_con_algo() {
        let es = |a: &str, b: &str, c: &str| es_espanol([a, b, c].map(|v| Some(v.into())));
        assert!(es("", "", "es_PE.UTF-8"));
        assert!(es("", "es_ES.UTF-8", "en_US.UTF-8"));
        assert!(!es("C", "es_ES.UTF-8", "es_PE.UTF-8"));
        assert!(!es("", "", ""));
    }
}
