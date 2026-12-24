//! Qué direcciones se consideran de la red local.

use std::net::IpAddr;

/// Privada, de enlace o de bucle. Todo lo demás se rechaza.
pub fn es_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unicast_link_local() || v6.is_unique_local(),
    }
}
