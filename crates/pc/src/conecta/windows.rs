//! Lo que la página le pregunta a Windows: la red, las reglas del cortafuegos y
//! quién ocupa el puerto. Todo es de solo lectura; la única que se escribe la
//! pone el instalador, con permiso, en otro proceso.

use std::net::IpAddr;

use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    GetExtendedUdpTable, IP_ADAPTER_ADDRESSES_LH, MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, UDP_TABLE_OWNER_PID,
};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, NET_FW_ACTION_ALLOW, NET_FW_MODIFY_STATE_GP_OVERRIDE, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE,
    NET_FW_PROFILE2_PUBLIC, NET_FW_RULE_DIR_IN, NetFwPolicy2,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PRIVATE,
    NLM_NETWORK_CATEGORY_PUBLIC, NetworkListManager,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IDispatch,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::VARIANT;
use windows::core::Interface;

use super::{Categoria, Cortafuegos, DOMINIO, Ocupante, PRIVADO, PUBLICO, Red, Regla, Sistema, red_de};
use crate::red::direccion_local;

pub struct Real;

impl Sistema for Real {
    fn programa(&self) -> String {
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
    }

    fn red(&self, ip: Option<IpAddr>) -> Option<Red> {
        con_com();
        red_de(ip.or_else(direccion_local)?, &adaptadores()?, &redes().ok()?)
    }

    fn cortafuegos(&self) -> Option<Cortafuegos> {
        con_com();
        reglas(&self.programa()).ok()
    }

    fn permitir(&self) -> bool {
        con_com();
        crate::instalar::pedir_cortafuegos()
    }

    fn cerrar(&self, proceso: u32) {
        crate::bandeja::pedir_salida(proceso);
    }
}

/// COM en este hilo, una sola vez: dura lo que él.
fn con_com() {
    thread_local! {
        // SAFETY: sin más argumentos que el modo; si ya estaba puesto, también sirve.
        static PUESTO: () = drop(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok());
    }
    PUESTO.with(|()| {});
}

/// Cada adaptador con su identificador y sus direcciones IPv4.
fn adaptadores() -> Option<Vec<(String, Vec<IpAddr>)>> {
    let marcas = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut bytes = 16 * 1024u32;
    // De `u64` para que quede alineada como pide la lista.
    let mut memoria: Vec<u64> = Vec::new();
    // Puede crecer entre una llamada y la siguiente.
    for _ in 0..3 {
        memoria.resize(bytes.div_ceil(8) as usize, 0);
        let primero = memoria.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: la memoria mide lo que dice `bytes`.
        let hecho = unsafe { GetAdaptersAddresses(u32::from(AF_INET.0), marcas, None, Some(primero), &mut bytes) };
        match hecho {
            0 => {
                let mut lista = Vec::new();
                let mut uno = primero;
                // SAFETY: Windows deja una lista enlazada dentro de `memoria`,
                // que vive mientras se recorre.
                unsafe {
                    while let Some(adaptador) = uno.as_ref() {
                        let nombre = adaptador.AdapterName.to_string().unwrap_or_default();
                        let mut suyas = Vec::new();
                        let mut una = adaptador.FirstUnicastAddress;
                        while let Some(direccion) = una.as_ref() {
                            let en = direccion.Address.lpSockaddr;
                            if en.as_ref().is_some_and(|s| s.sa_family == AF_INET) {
                                let v4 = (*en.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr;
                                suyas.push(IpAddr::from(v4.to_ne_bytes()));
                            }
                            una = direccion.Next;
                        }
                        lista.push((nombre, suyas));
                        uno = adaptador.Next;
                    }
                }
                return Some(lista);
            }
            // ERROR_BUFFER_OVERFLOW: `bytes` ya dice cuánto hace falta.
            111 => {}
            _ => return None,
        }
    }
    None
}

/// Las redes a las que está conectada la PC, con el identificador de su
/// adaptador.
fn redes() -> windows::core::Result<Vec<(String, Red)>> {
    // SAFETY: COM en este hilo; cada lista de un sitio y su cuenta van juntas.
    unsafe {
        let gestor: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?;
        let conexiones = gestor.GetNetworkConnections()?;
        let mut lista = Vec::new();
        loop {
            let mut una = [None];
            let mut cuantas = 0;
            conexiones.Next(&mut una, Some(&mut cuantas))?;
            let [Some(conexion)] = una else { return Ok(lista) };
            let red = conexion.GetNetwork()?;
            let categoria = match red.GetCategory()? {
                NLM_NETWORK_CATEGORY_PRIVATE => Categoria::Privada,
                NLM_NETWORK_CATEGORY_PUBLIC => Categoria::Publica,
                NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => Categoria::Dominio,
                _ => continue,
            };
            let id = format!("{{{:?}}}", conexion.GetAdapterId()?);
            lista.push((id, Red { nombre: red.GetName()?.to_string(), categoria }));
        }
    }
}

/// Cómo está el cortafuegos, con las reglas que apuntan a `programa`.
fn reglas(programa: &str) -> windows::core::Result<Cortafuegos> {
    let suyo = programa.to_lowercase();
    let mut c = Cortafuegos::default();
    // SAFETY: COM en este hilo; la lista y su cuenta van juntas.
    unsafe {
        let politica: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
        // Si manda una directiva, lo que se lee aquí no es lo que rige.
        if politica.LocalPolicyModifyState()? == NET_FW_MODIFY_STATE_GP_OVERRIDE {
            return Err(E_ACCESSDENIED.into());
        }
        for (perfil, bit) in
            [(NET_FW_PROFILE2_DOMAIN, DOMINIO), (NET_FW_PROFILE2_PRIVATE, PRIVADO), (NET_FW_PROFILE2_PUBLIC, PUBLICO)]
        {
            if politica.get_FirewallEnabled(perfil)?.as_bool() {
                c.encendido |= bit;
            }
            if politica.get_BlockAllInboundTraffic(perfil)?.as_bool() {
                c.cierra_todo |= bit;
            }
        }
        let lista: IEnumVARIANT = politica.Rules()?._NewEnum()?.cast()?;
        loop {
            let mut una = [VARIANT::default()];
            let mut cuantas = 0;
            lista.Next(&mut una, &mut cuantas).ok()?;
            if cuantas == 0 {
                return Ok(c);
            }
            let regla: INetFwRule = IDispatch::try_from(&una[0])?.cast()?;
            // Las de otros programas, o de ninguno, ni se leen.
            let de = regla.ApplicationName().map(|n| n.to_string()).unwrap_or_default();
            if de.to_lowercase() != suyo {
                continue;
            }
            c.reglas.push(Regla {
                programa: de,
                activa: regla.Enabled()?.as_bool(),
                entrada: regla.Direction()? == NET_FW_RULE_DIR_IN,
                permite: regla.Action()? == NET_FW_ACTION_ALLOW,
                protocolo: regla.Protocol()?,
                perfiles: regla.Profiles()?,
            });
        }
    }
}

/// Quién tiene el puerto UDP: otro RustWaves, al que se le puede pedir que se
/// cierre, u otro programa.
pub fn quien_ocupa(puerto: u16) -> Ocupante {
    // El propio puede tardar un momento en soltarse al reabrir.
    let otros = procesos_del_puerto(puerto).into_iter().filter(|&p| p != std::process::id());
    otros.into_iter().find(|&p| crate::bandeja::es_rustwaves(p)).map_or(Ocupante::Otro, Ocupante::Copia)
}

/// Si esa otra copia sigue abierta, o se está actualizando y va a volver.
pub fn sigue_abierta(proceso: u32) -> bool {
    crate::bandeja::es_rustwaves(proceso) || crate::instalar::actualizando()
}

/// Los procesos que tienen ese puerto UDP, en la dirección que sea.
fn procesos_del_puerto(puerto: u16) -> Vec<u32> {
    let mut bytes = 0u32;
    let mut memoria: Vec<u32> = Vec::new();
    for _ in 0..3 {
        let destino = (!memoria.is_empty()).then(|| memoria.as_mut_ptr().cast());
        // SAFETY: la memoria mide al menos lo que dice `bytes`, o no hay.
        let hecho = unsafe {
            GetExtendedUdpTable(destino, &mut bytes, false, u32::from(AF_INET.0), UDP_TABLE_OWNER_PID, 0)
        };
        if hecho == 0 && !memoria.is_empty() {
            let tabla = memoria.as_ptr().cast::<MIB_UDPTABLE_OWNER_PID>();
            // SAFETY: Windows deja la cuenta y, detrás, esas filas.
            let filas: &[MIB_UDPROW_OWNER_PID] = unsafe {
                std::slice::from_raw_parts((&raw const (*tabla).table).cast(), (*tabla).dwNumEntries as usize)
            };
            return filas
                .iter()
                // El puerto viene en el orden de la red.
                .filter(|f| u16::from_be(f.dwLocalPort as u16) == puerto)
                .map(|f| f.dwOwningPid)
                .collect();
        }
        memoria.resize(bytes.div_ceil(4) as usize, 0);
    }
    Vec::new()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Solo lee. Dice lo que tardan las reglas, que decide cada cuánto se releen.
    #[test]
    fn se_leen_la_red_y_las_reglas_de_esta_pc() {
        let antes = std::time::Instant::now();
        let cortafuegos = Real.cortafuegos();
        println!("reglas: {:?} {:?}", antes.elapsed(), cortafuegos);
        println!("red: {:?}", Real.red(None).map(|r| r.categoria));
        assert!(cortafuegos.is_some());
    }

    #[test]
    fn se_sabe_que_proceso_tiene_un_puerto() {
        let mio = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        assert_eq!(procesos_del_puerto(mio.local_addr().unwrap().port()), [std::process::id()]);
    }
}
