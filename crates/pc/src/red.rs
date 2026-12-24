//! Qué dirección de esta PC va en el QR.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs, UdpSocket};

use enlace::red::es_local;

/// Fijo, para que el celular vuelva a encontrar la PC sin otro QR.
pub const PUERTO: u16 = 47_800;

/// Las direcciones IPv4 privadas desde las que esta PC sale a la red, para
/// avisar si hay varias (cable, wifi, VPN). Las redes internas de máquinas
/// virtuales (WSL, Hyper-V) no tienen salida y no cuentan.
pub fn direcciones_privadas() -> Vec<IpAddr> {
    let Ok(nombre) = std::env::var("COMPUTERNAME") else {
        return Vec::new();
    };
    let Ok(halladas) = (nombre.as_str(), 0).to_socket_addrs() else {
        return Vec::new();
    };
    let mut lista: Vec<IpAddr> = halladas
        .map(|d| d.ip())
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

/// Con qué dirección saldría un paquete mandado desde `desde`; `None` si desde
/// ahí no se sale. No se envía nada: solo se pregunta a Windows la ruta.
fn sale_desde(desde: IpAddr) -> Option<IpAddr> {
    let zocalo = UdpSocket::bind((desde, 0)).ok()?;
    zocalo.connect("192.0.2.1:9").ok()?;
    Some(zocalo.local_addr().ok()?.ip())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_red_sin_salida_no_cuenta() {
        assert_eq!(sale_desde(Ipv4Addr::LOCALHOST.into()), None);
    }
}
