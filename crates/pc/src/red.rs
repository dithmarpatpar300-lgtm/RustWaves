//! Qué dirección de esta PC va en el QR.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use enlace::red::es_local;

use crate::plataforma::direcciones;

/// Fijo, para que el celular vuelva a encontrar la PC sin otro QR.
pub const PUERTO: u16 = 47_800;

/// Las direcciones IPv4 privadas desde las que esta PC sale a la red, para
/// avisar si hay varias (cable, wifi, VPN). Las redes internas de máquinas
/// virtuales (WSL, Hyper-V) no tienen salida y no cuentan.
pub fn direcciones_privadas() -> Vec<IpAddr> {
    let mut lista: Vec<IpAddr> = direcciones()
        .into_iter()
        .filter(|ip| matches!(ip, IpAddr::V4(v4) if v4.is_private()))
        .filter(|&ip| sale_desde(ip).is_some())
        .collect();
    lista.sort();
    lista.dedup();
    lista
}

/// La dirección con la que esta PC sale a la red.
pub fn direccion_local() -> Option<IpAddr> {
    let ip = sale_desde(Ipv4Addr::UNSPECIFIED.into())?;
    (es_local(ip) && !ip.is_loopback()).then_some(ip)
}

/// Dónde escuchar si ahora se sale a la red con `nueva` y se venía escuchando en
/// `actual`: así encender una VPN no corta al celular.
pub fn donde_escuchar(actual: Option<IpAddr>, nueva: Option<IpAddr>) -> Option<IpAddr> {
    // En Linux no se distingue el cable del celular: se va a la nueva.
    if cfg!(windows) { elegir(actual, nueva, es_de_esta_pc, es_usb) } else { nueva }
}

/// Se queda en la `actual` mientras sea de esta PC, salvo que la nueva sea la
/// del celular conectado por cable.
fn elegir(
    actual: Option<IpAddr>,
    nueva: Option<IpAddr>,
    es_suya: impl Fn(IpAddr) -> bool,
    es_usb: impl Fn(IpAddr) -> bool,
) -> Option<IpAddr> {
    // Sin cambio no se pregunta nada: se mira cada segundo.
    if actual == nueva || nueva.is_some_and(es_usb) {
        return nueva;
    }
    actual.filter(|&ip| es_suya(ip)).or(nueva)
}

/// Si alguna red de esta PC tiene ahora esa dirección, salga o no a internet.
fn es_de_esta_pc(ip: IpAddr) -> bool {
    UdpSocket::bind((ip, 0)).is_ok()
}

/// Con qué dirección saldría un paquete mandado desde `desde`; `None` si desde
/// ahí no se sale. No se envía nada: solo se pregunta al sistema la ruta.
fn sale_desde(desde: IpAddr) -> Option<IpAddr> {
    let zocalo = UdpSocket::bind((desde, 0)).ok()?;
    zocalo.connect("192.0.2.1:9").ok()?;
    Some(zocalo.local_addr().ok()?.ip())
}

/// Los controladores con los que Windows ve el internet que comparte un celular.
#[cfg(windows)]
const DE_CELULAR: [&str; 4] = ["usbrndis6", "usbrndis", "usb_rndisx", "UsbNcm"];

/// Si el adaptador que tiene esa dirección es el de un celular por USB. Solo lee
/// el registro.
#[cfg(windows)]
pub fn es_usb(ip: IpAddr) -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR, w};

    const TCPIP: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces");
    const RED: &str = r"SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}";

    let leer = |clave: &str, nombre: PCWSTR| {
        let clave = HSTRING::from(clave);
        let mut valor = [0u16; 512];
        let mut bytes = size_of_val(&valor) as u32;
        let destino = Some(valor.as_mut_ptr().cast());
        // SAFETY: `valor` tiene los `bytes` que se declaran.
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &clave, nombre, RRF_RT_REG_SZ, None, destino, Some(&mut bytes)) }
            .ok()
            .ok()?;
        let largo = valor.iter().position(|&c| c == 0).unwrap_or(valor.len());
        Some(String::from_utf16_lossy(&valor[..largo]))
    };
    let de_celular = |id: &str| {
        let conexion = format!(r"{RED}\{id}\Connection");
        leer(&conexion, w!("PnPInstanceId"))
            .and_then(|equipo| leer(&format!(r"SYSTEM\CurrentControlSet\Enum\{equipo}"), w!("Service")))
            .is_some_and(|s| DE_CELULAR.iter().any(|d| d.eq_ignore_ascii_case(&s)))
    };

    let mut clave = HKEY::default();
    // SAFETY: la clave que se abre se cierra abajo.
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, TCPIP, None, KEY_READ, &mut clave) }.is_err() {
        return false;
    }
    let buscada = ip.to_string();
    let mut suya = false;
    for n in 0.. {
        let mut nombre = [0u16; 256];
        let mut largo = nombre.len() as u32;
        let destino = Some(PWSTR(nombre.as_mut_ptr()));
        // SAFETY: `nombre` tiene los `largo` que se declaran.
        if unsafe { RegEnumKeyExW(clave, n, destino, &mut largo, None, None, None, None) }.is_err() {
            break;
        }
        let id = String::from_utf16_lossy(&nombre[..largo as usize]);
        let tcpip = format!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{id}");
        // La dirección guardada puede ser vieja: cuenta que sea la de ahora.
        if leer(&tcpip, w!("DhcpIPAddress")).is_some_and(|d| d == buscada) && de_celular(&id) {
            suya = true;
            break;
        }
    }
    // SAFETY: abierta arriba.
    let _ = unsafe { RegCloseKey(clave) };
    suya
}

/// En Linux no se averigua.
#[cfg(not(windows))]
pub fn es_usb(_: IpAddr) -> bool {
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_red_sin_salida_no_cuenta() {
        assert_eq!(sale_desde(Ipv4Addr::LOCALHOST.into()), None);
    }

    /// La dirección de la propia PC no es la de ningún celular.
    #[test]
    fn la_direccion_propia_no_es_un_celular_por_usb() {
        assert!(!es_usb(Ipv4Addr::LOCALHOST.into()));
    }

    #[test]
    fn una_direccion_es_de_esta_pc_aunque_no_salga_a_internet() {
        assert!(es_de_esta_pc(Ipv4Addr::LOCALHOST.into()));
        // Reservada para documentación: no la tiene nadie.
        assert!(!es_de_esta_pc(Ipv4Addr::new(192, 0, 2, 7).into()));
    }

    #[test]
    fn una_vpn_no_mueve_la_escucha_y_el_cable_del_celular_si() {
        let [wifi, otra, vpn, usb]: [Option<IpAddr>; 4] =
            ["192.168.1.20", "192.168.7.4", "10.8.0.2", "192.168.42.10"].map(|ip| ip.parse().ok());
        let con = |actual, nueva, propias: &[Option<IpAddr>]| {
            elegir(actual, nueva, |ip| propias.contains(&Some(ip)), |ip| Some(ip) == usb)
        };
        assert_eq!(con(wifi, vpn, &[wifi, vpn]), wifi, "se enciende la VPN");
        assert_eq!(con(wifi, None, &[wifi]), wifi, "sin salida a internet, el wifi sigue");
        assert_eq!(con(wifi, usb, &[wifi, usb]), usb, "«Conectar por cable»");
        assert_eq!(con(usb, vpn, &[wifi, usb, vpn]), usb, "por cable, y se enciende la VPN");
        assert_eq!(con(usb, wifi, &[wifi]), wifi, "se saca el cable");
        assert_eq!(con(vpn, wifi, &[wifi]), wifi, "se apaga la VPN con que se abrió");
        assert_eq!(con(wifi, otra, &[otra]), otra, "otra red");
        assert_eq!(con(wifi, None, &[]), None, "sin red");
        assert_eq!(con(None, wifi, &[wifi]), wifi, "llega la primera");
        assert_eq!(elegir(wifi, wifi, |_| panic!("sin cambio no se pregunta"), |_| panic!()), wifi);
    }
}
