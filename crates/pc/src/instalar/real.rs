//! La parte de Windows de instalar y desinstalar. Corre con permiso de
//! administrador: los programas de Windows se llaman por su ruta completa y
//! solo se escribe en carpetas que necesitan ese permiso.

use std::fs::File;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use novedad::{MAX_TEXTO, Version};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, WPARAM,
};
use windows::Win32::Security::{
    DuplicateTokenEx, ImpersonateLoggedOnUser, RevertToSelf, SecurityImpersonation, TOKEN_DUPLICATE,
    TOKEN_IMPERSONATE, TOKEN_QUERY, TokenImpersonation,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_ANY,
    RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegOpenCurrentUser,
    RegSetKeyValueW,
};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, SYNCHRONIZATION_SYNCHRONIZE, TerminateProcess,
    WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_LocalAppData, FOLDERID_System, FOLDERID_Windows, IShellLinkW, IsUserAnAdmin,
    ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetShellWindow, GetWindowThreadProcessId, PostMessageW, SW_SHOWNORMAL, WM_CLOSE,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

use super::{Descarga, Motivo, PLAZO, Sistema, relevo};
use crate::actualizar::{ABIERTO, ANUNCIADA, DESCARGAS, SETUP, leer_hasta, misma_ruta};
use crate::bandeja;

/// Que `curl`, `netsh` y compañía no abran una consola.
const SIN_VENTANA: u32 = 0x0800_0000;
const NOMBRE: &str = "rustwaves.exe";
const DESINSTALAR: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RustWaves");
/// Lo pone el `.msi`.
const PROPIA: PCWSTR = w!("Software\\RustWaves");
const ARRANQUE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const SERVICIO_CABLE: PCWSTR = w!("SYSTEM\\CurrentControlSet\\Services\\VBAudioVACMME");
/// Cómo empiezan las carpetas de paso, junto a la del programa.
pub const PREPARACION: &str = "RustWaves.instalando-";
pub const RETIRADA: &str = "RustWaves.quitando-";
pub const ACTUALIZANDO: &str = "RustWaves.actualizando-";
/// Lo más que puede ocupar el instalador que se baja.
const MAX_SETUP: u64 = 64 * 1024 * 1024;

fn carpeta(cual: &windows::core::GUID) -> Result<PathBuf, String> {
    paquete::carpeta_conocida(cual).ok_or_else(|| "falta una carpeta de Windows".to_string())
}

/// Un programa de Windows por su ruta, sin buscarlo en ningún otro sitio.
fn de_windows(nombre: &str) -> Result<Command, String> {
    let mut orden = Command::new(carpeta(&FOLDERID_System)?.join(nombre));
    orden.creation_flags(SIN_VENTANA);
    Ok(orden)
}

fn correcto(mut orden: Command) -> Result<(), String> {
    let salida = orden.output().map_err(|e| e.to_string())?;
    if salida.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&salida.stdout).trim().to_string())
}

/// Como [`relevo::insistir`], con el fallo ya escrito.
fn insistir<T>(paso: impl FnMut() -> std::io::Result<T>) -> Result<T, String> {
    relevo::insistir(paso).map_err(|e| e.to_string())
}

fn hay_valor(raiz: HKEY, clave: PCWSTR, nombre: PCWSTR) -> bool {
    // SAFETY: solo se pregunta si el valor existe; no se recibe nada.
    unsafe { RegGetValueW(raiz, clave, nombre, RRF_RT_ANY | RRF_NOEXPAND, None, None, None) }.is_ok()
}

fn leer_texto(raiz: HKEY, clave: PCWSTR, nombre: PCWSTR) -> Option<String> {
    let mut texto = [0u16; 1024];
    let mut bytes = (texto.len() * 2) as u32;
    let destino = Some(texto.as_mut_ptr().cast());
    // SAFETY: el destino y su tamaño en bytes son los de `texto`.
    unsafe { RegGetValueW(raiz, clave, nombre, RRF_RT_REG_SZ, None, destino, Some(&mut bytes)) }.ok().ok()?;
    let largo = (bytes as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&texto[..largo]))
}

fn apuntar(nombre: &str, tipo: REG_VALUE_TYPE, datos: &[u8]) -> Result<(), String> {
    let nombre = HSTRING::from(nombre);
    // SAFETY: `datos` y su tamaño van juntos; los nombres viven en la llamada.
    unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            DESINSTALAR,
            &nombre,
            tipo.0,
            Some(datos.as_ptr().cast()),
            datos.len() as u32,
        )
    }
    .ok()
    .map_err(|e| e.to_string())
}

fn ancho(texto: &str) -> Vec<u8> {
    texto.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Los procesos que corren el `.exe` que está en `ruta`, menos este.
fn procesos_de(ruta: &Path) -> Vec<u32> {
    let buscado = ruta.to_string_lossy().to_lowercase();
    let mut hallados = Vec::new();
    // SAFETY: la foto se recorre con una ficha del tamaño que se declara y se
    // cierra al final; cada proceso abierto también.
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return hallados;
        };
        let mut ficha = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut hay = Process32FirstW(foto, &mut ficha).is_ok();
        while hay {
            let id = ficha.th32ProcessID;
            if id != std::process::id()
                && let Ok(proceso) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)
            {
                let mut texto = [0u16; 1024];
                let mut largo = texto.len() as u32;
                let destino = PWSTR(texto.as_mut_ptr());
                if QueryFullProcessImageNameW(proceso, PROCESS_NAME_WIN32, destino, &mut largo).is_ok()
                    && String::from_utf16_lossy(&texto[..largo as usize]).to_lowercase() == buscado
                {
                    hallados.push(id);
                }
                let _ = CloseHandle(proceso);
            }
            hay = Process32NextW(foto, &mut ficha).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    hallados
}

unsafe extern "system" fn pedir_cierre(ventana: HWND, proceso: LPARAM) -> BOOL {
    let mut suyo = 0;
    // SAFETY: `suyo` vive durante la llamada.
    unsafe { GetWindowThreadProcessId(ventana, Some(&mut suyo)) };
    if suyo == proceso.0 as u32 {
        // SAFETY: solo se deja un mensaje en la cola de esa ventana.
        let _ = unsafe { PostMessageW(Some(ventana), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    true.into()
}

/// Pide a ese proceso que salga y, si no lo hace, lo termina. El que tiene icono
/// junto al reloj solo escondería su ventana si se le cerrara.
fn cerrar(id: u32) -> Result<(), String> {
    // SAFETY: el manejador se usa solo aquí y se cierra al final.
    unsafe {
        let Ok(proceso) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, id) else {
            return Ok(());
        };
        if !bandeja::pedir_salida(id) {
            let _ = EnumWindows(Some(pedir_cierre), LPARAM(id as isize));
        }
        let mut hecho = Ok(());
        if WaitForSingleObject(proceso, 5000).0 != 0 {
            hecho = TerminateProcess(proceso, 1).map_err(|e| e.to_string());
            WaitForSingleObject(proceso, 2000);
        }
        let _ = CloseHandle(proceso);
        hecho
    }
}

/// La credencial de quien tiene el escritorio abierto: la de su Explorador.
fn credencial_del_escritorio() -> windows::core::Result<HANDLE> {
    // SAFETY: cada manejador se usa solo aquí y se cierra; el que se devuelve
    // lo cierra quien lo pide.
    unsafe {
        let mut proceso = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut proceso));
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, proceso)?;
        let mut suya = HANDLE::default();
        let abierta = OpenProcessToken(proceso, TOKEN_DUPLICATE | TOKEN_QUERY, &mut suya);
        let _ = CloseHandle(proceso);
        abierta?;
        let mut copia = HANDLE::default();
        let para = TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_DUPLICATE;
        let copiada = DuplicateTokenEx(suya, para, None, SecurityImpersonation, TokenImpersonation, &mut copia);
        let _ = CloseHandle(suya);
        copiada.map(|()| copia)
    }
}

/// Corre `trabajo` como quien tiene el escritorio abierto. Si se elevó con la
/// contraseña de otra cuenta, su arranque y sus datos no son los de este
/// proceso; y borrando como esa persona, una carpeta trucada no llega a más de
/// lo que ella ya podía borrar.
fn como_la_persona<T>(trabajo: impl FnOnce(HANDLE) -> Result<T, String>) -> Result<T, String> {
    let credencial = credencial_del_escritorio().map_err(|e| {
        let que = if paquete::en_espanol() {
            "No se pudo quitar lo de tu cuenta (arranque con Windows y celulares emparejados)"
        } else {
            "Could not remove what belongs to your account (start with Windows and paired phones)"
        };
        format!("{que}: {e}")
    })?;
    // SAFETY: la credencial vale hasta que se cierra, después de volver.
    let hecho = unsafe { ImpersonateLoggedOnUser(credencial) }.map_err(|e| e.to_string()).and_then(|()| {
        let hecho = trabajo(credencial);
        // Seguir con otra identidad no es una opción.
        // SAFETY: no recibe ni devuelve punteros.
        if unsafe { RevertToSelf() }.is_err() {
            std::process::abort();
        }
        hecho
    });
    // SAFETY: nadie más la usa.
    let _ = unsafe { CloseHandle(credencial) };
    hecho
}

fn carpeta_de_la_persona(cual: &windows::core::GUID, credencial: HANDLE) -> Result<PathBuf, String> {
    paquete::carpeta_conocida_de(cual, Some(credencial)).ok_or_else(|| "falta una carpeta de Windows".to_string())
}

/// Lo que significa cómo terminó `curl`: 22 es que el servidor dijo que no y
/// 63, que pesa más de lo anotado. Lo demás es la red.
fn motivo_de_curl(codigo: Option<i32>) -> Motivo {
    match codigo {
        Some(22 | 63) => Motivo::NoServido,
        _ => Motivo::Descarga,
    }
}

/// Si RustWaves lo instaló el `.msi`.
pub(crate) fn hay_msi() -> bool {
    hay_valor(HKEY_LOCAL_MACHINE, PROPIA, w!("msi"))
}

pub struct Windows {
    /// El `.exe` que está corriendo, en su carpeta de paso.
    origen: PathBuf,
    destino: PathBuf,
}

impl Windows {
    pub fn nuevo() -> Result<Windows, String> {
        let origen = std::env::current_exe().map_err(|e| e.to_string())?;
        let destino = paquete::archivos_de_programa().ok_or("falta Archivos de programa")?.join("RustWaves");
        Ok(Windows { origen, destino })
    }

    /// Si este `.exe` corre desde una carpeta de paso que empiece así, dentro
    /// de Archivos de programa.
    pub fn desde(&self, principio: &str) -> bool {
        let Some(suya) = self.origen.parent() else { return false };
        suya.parent().zip(self.destino.parent()).is_some_and(|(a, b)| misma_ruta(a, b))
            && suya.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(&principio.to_lowercase()))
    }

    pub fn desde_instalado(&self) -> bool {
        self.origen.parent().is_some_and(|c| misma_ruta(c, &self.destino))
    }

    pub fn programa(&self) -> PathBuf {
        self.destino.join(NOMBRE)
    }

    fn acceso(&self) -> Result<PathBuf, String> {
        Ok(carpeta(&FOLDERID_CommonPrograms)?.join("RustWaves.lnk"))
    }

    /// Junto al instalador, donde nadie sin permiso puede cambiar nada.
    fn de_paso(&self, nombre: &str) -> PathBuf {
        self.origen.with_file_name(nombre)
    }

}

fn regla(accion: &str) -> Result<Command, String> {
    let mut orden = de_windows("netsh.exe")?;
    orden.args(["advfirewall", "firewall", accion, "rule"]);
    Ok(orden)
}

/// Todas las de ese programa, permitan o bloqueen.
fn borrar_reglas(programa: &Path) -> Result<(), String> {
    let mut orden = regla("delete")?;
    orden.arg("name=all").arg(format!("program={}", programa.display()));
    correcto(orden)
}

/// La regla que deja entrar al celular en las redes privadas.
fn poner_regla(programa: &Path) -> Result<(), String> {
    // Fuera las que hubiera, también las de «bloquear» de un aviso anterior,
    // que ganarían a la nueva. Que no hubiera ninguna no es un fallo.
    let _ = borrar_reglas(programa);
    let mut orden = regla("add")?;
    orden.args(["name=RustWaves", "dir=in", "action=allow"]);
    orden.arg(format!("program={}", programa.display()));
    orden.args(["protocol=UDP", "profile=private", "remoteip=localsubnet", "enable=yes"]);
    correcto(orden)
}

/// `--permitir`: deja entrar al celular a este mismo programa, esté donde esté.
/// Corre con permiso de administrador y no recibe nada de fuera.
pub fn permitir() -> Result<(), String> {
    // Tampoco las DLL que se carguen después salen de la carpeta del programa.
    // SAFETY: es un ajuste de este proceso, sin punteros.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|e| e.to_string())?;
    poner_regla(&std::env::current_exe().map_err(|e| e.to_string())?)
}

impl Sistema for Windows {
    fn hay_cable(&self) -> bool {
        hay_valor(HKEY_LOCAL_MACHINE, SERVICIO_CABLE, w!("ImagePath"))
    }

    fn hay_msi(&self) -> bool {
        hay_msi()
    }

    fn cerrar_programa(&mut self) -> Result<(), String> {
        procesos_de(&self.programa()).into_iter().try_for_each(cerrar)
    }

    fn copiar_programa(&mut self) -> Result<(), String> {
        std::fs::create_dir_all(&self.destino).map_err(|e| e.to_string())?;
        // Primero entero y en disco al lado; después, de una vez en su sitio.
        let nuevo = self.destino.join(relevo::NUEVO);
        insistir(|| {
            std::fs::copy(&self.origen, &nuevo)?;
            File::options().write(true).open(&nuevo)?.sync_all()
        })?;
        insistir(|| relevo::cambiar(&nuevo, &self.programa(), &self.destino.join(relevo::ANTERIOR)))
    }

    fn crear_acceso(&mut self) -> Result<(), String> {
        let programa = HSTRING::from(self.programa().as_os_str());
        let donde = HSTRING::from(self.acceso()?.as_os_str());
        let dentro = HSTRING::from(self.destino.as_os_str());
        // SAFETY: COM en este hilo; las cadenas viven durante las llamadas.
        unsafe {
            // Si el hilo ya lo tenía puesto, también sirve.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let acceso: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            acceso
                .SetPath(&programa)
                .and_then(|()| acceso.SetWorkingDirectory(&dentro))
                .and_then(|()| acceso.cast::<IPersistFile>()?.Save(&donde, true))
                .map_err(|e| e.to_string())
        }
    }

    fn registrar(&mut self) -> Result<(), String> {
        let programa = self.programa().display().to_string();
        let kilos = std::fs::metadata(self.programa()).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
        for (nombre, valor) in [
            ("DisplayName", "RustWaves"),
            ("DisplayVersion", env!("CARGO_PKG_VERSION")),
            ("Publisher", "RustWaves"),
            ("DisplayIcon", programa.as_str()),
            ("InstallLocation", &self.destino.display().to_string()),
            ("UninstallString", &format!("\"{programa}\" --desinstalar")),
        ] {
            apuntar(nombre, REG_SZ, &ancho(valor))?;
        }
        for (nombre, valor) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", kilos)] {
            apuntar(nombre, REG_DWORD, &u32::to_le_bytes(valor))?;
        }
        Ok(())
    }

    fn abrir_cortafuegos(&mut self) -> Result<(), String> {
        poner_regla(&self.programa())
    }

    fn bajar_cable(&mut self, de: &Descarga, avance: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Motivo> {
        let zip = self.de_paso("cable.zip");
        let _ = std::fs::remove_file(&zip);
        let mut orden = de_windows("curl.exe").map_err(|_| Motivo::Descarga)?;
        // `-q` va primero: sin él, curl leería la configuración que cualquiera
        // puede dejar en la carpeta de la persona, y aquí corre elevado.
        orden.args(["-q", "--fail", "--silent", "--location", "--proto", "=https", "--proto-redir", "=https"]);
        orden.args(["--connect-timeout", "20", "--max-time", "300"]);
        orden.arg("--max-filesize").arg(de.bytes.to_string()).arg("--output").arg(&zip).arg(de.url);
        let mut curl = orden.spawn().map_err(|_| Motivo::Descarga)?;
        loop {
            match curl.try_wait() {
                Ok(Some(fin)) if fin.success() => break,
                Ok(Some(fin)) => return Err(motivo_de_curl(fin.code())),
                Err(_) => return Err(Motivo::Descarga),
                Ok(None) => {}
            }
            if !avance(std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(0)) {
                let _ = curl.kill();
                let _ = curl.wait();
                return Err(Motivo::Cancelado);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        std::fs::read(&zip).map_err(|_| Motivo::Descarga)
    }

    fn correr_cable(&mut self) -> Result<(), Motivo> {
        let abierto = self.de_paso("cable");
        let _ = std::fs::remove_dir_all(&abierto);
        std::fs::create_dir(&abierto).map_err(|_| Motivo::NoAbierto)?;
        let mut orden = de_windows("tar.exe").map_err(|_| Motivo::NoAbierto)?;
        orden.arg("-xf").arg(self.de_paso("cable.zip")).arg("-C").arg(&abierto);
        correcto(orden).map_err(|_| Motivo::NoAbierto)?;
        // Su ventana se ve: la persona pulsa «Install Driver» y la cierra.
        Command::new(abierto.join("VBCABLE_Setup_x64.exe"))
            .current_dir(&abierto)
            .status()
            .map(|_| ())
            .map_err(|_| Motivo::NoAbierto)
    }

    fn quitar_cortafuegos(&mut self) -> Result<(), String> {
        // Si no había regla, netsh lo dice como fallo y no lo es.
        let _ = borrar_reglas(&self.programa());
        Ok(())
    }

    fn quitar_acceso(&mut self) -> Result<(), String> {
        match std::fs::remove_file(self.acceso()?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }

    fn quitar_arranque(&mut self) -> Result<(), String> {
        let suyo = self.programa().display().to_string().to_lowercase();
        como_la_persona(|_| {
            let mut suya = HKEY::default();
            // SAFETY: la clave se cierra antes de salir; los nombres son fijos.
            unsafe { RegOpenCurrentUser((KEY_READ | KEY_SET_VALUE).0, &mut suya) }.ok().map_err(|e| e.to_string())?;
            let apuntado = leer_texto(suya, ARRANQUE, w!("RustWaves"));
            let hecho = if apuntado.is_some_and(|orden| orden.to_lowercase().contains(&suyo)) {
                // SAFETY: nombres fijos terminados en cero.
                unsafe { RegDeleteKeyValueW(suya, ARRANQUE, w!("RustWaves")) }.ok().map_err(|e| e.to_string())
            } else {
                Ok(())
            };
            // SAFETY: la abrió esta función y nadie más la usa.
            let _ = unsafe { RegCloseKey(suya) };
            hecho
        })
    }

    fn borrar_datos(&mut self) -> Result<(), String> {
        como_la_persona(|credencial| {
            let datos = carpeta_de_la_persona(&FOLDERID_LocalAppData, credencial)?.join("RustWaves");
            if !datos.exists() {
                return Ok(());
            }
            insistir(|| std::fs::remove_dir_all(&datos))
        })
    }

    fn borrar_programa(&mut self) -> Result<(), String> {
        if !self.destino.exists() {
            return Ok(());
        }
        insistir(|| std::fs::remove_dir_all(&self.destino))
    }

    fn quitar_registro(&mut self) -> Result<(), String> {
        // SAFETY: nombre fijo terminado en cero.
        unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, DESINSTALAR) }.ok().map_err(|e| e.to_string())
    }

    fn abrir_como_persona(&mut self) -> Result<(), String> {
        // Que no se pueda borrar la señal no impide abrir.
        let _ = como_la_persona(|credencial| {
            let _ = std::fs::remove_file(senal(credencial)?);
            Ok(())
        });
        abrir_sin_permiso(self.programa().as_os_str())
    }

    fn anotar_prueba(&mut self) {
        let _ = como_la_persona(|credencial| {
            let datos = carpeta_de_la_persona(&FOLDERID_LocalAppData, credencial)?.join("RustWaves");
            crate::actualizar::anotar_prueba(&datos);
            Ok(())
        });
    }

    fn esperar_abierto(&mut self, version: Version, plazo: Duration) -> bool {
        let esperada = version.to_string();
        esperar(plazo, || {
            let dicha = como_la_persona(|credencial| Ok(std::fs::read_to_string(senal(credencial)?).ok()));
            dicha.ok().flatten().is_some_and(|d| d == esperada)
        })
    }

    fn volver_al_anterior(&mut self, instalada: Version) -> Result<(), String> {
        insistir(|| relevo::volver(&self.programa(), &self.destino.join(relevo::ANTERIOR)))?;
        apuntar("DisplayVersion", REG_SZ, &ancho(&instalada.to_string()))
    }

    fn quitar_restos(&mut self) {
        relevo::limpiar_restos(&self.destino);
    }
}

/// Donde el programa abierto dice qué versión es.
fn senal(credencial: HANDLE) -> Result<PathBuf, String> {
    Ok(carpeta_de_la_persona(&FOLDERID_LocalAppData, credencial)?.join("RustWaves").join(ABIERTO))
}

/// Mira cada poco si ya pasó, hasta que se cumpla el plazo.
fn esperar(plazo: Duration, mut ya: impl FnMut() -> bool) -> bool {
    let empezo = Instant::now();
    loop {
        if ya() {
            return true;
        }
        if empezo.elapsed() >= plazo {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Deja `rustwaves.nuevo.exe` junto a la portable y lo abre. No pide permiso:
/// escribe solo donde la persona ya puede.
pub fn lanzar_relevo(zip: &Path) -> std::io::Result<()> {
    let programa = std::env::current_exe()?;
    let junto = programa.parent().ok_or(std::io::ErrorKind::NotFound)?;
    relevo::preparar(zip, junto)?;
    let nuevo = junto.join(relevo::NUEVO);
    // La copia del de ahora, con él aún abierto: si no cabe, no se cierra nada.
    relevo::guardar(&programa, &junto.join(relevo::ANTERIOR))
        .and_then(|()| Command::new(&nuevo).arg("--relevar").current_dir(junto).spawn().map(|_| ()))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&nuevo);
        })
}

/// Si es la portable, borra lo que dejó una versión nueva que no abrió. Aparte,
/// para no frenar la ventana.
pub fn limpiar_portable() {
    let Ok(yo) = std::env::current_exe() else { return };
    let Some(junto) = yo.parent().filter(|c| c.join("portable.txt").is_file()) else { return };
    let junto = junto.to_owned();
    std::thread::spawn(move || relevo::borrar_el_que_no_abrio(&junto));
}

/// Corre como el programa nuevo, junto al de la portable: cierra el de siempre,
/// ocupa su sitio y lo abre; si no abre, deja el de antes.
pub fn relevar() -> Result<(), String> {
    let yo = std::env::current_exe().map_err(|e| e.to_string())?;
    let junto = yo.parent().ok_or("sin carpeta")?;
    if yo.file_name() != Some(relevo::NUEVO.as_ref()) || !junto.join("portable.txt").is_file() {
        return Err("solo releva a una portable".into());
    }
    unica()?;
    let programa = junto.join(NOMBRE);
    let datos = crate::carpeta()?;
    let senal = datos.join(ABIERTO);
    let cerrar_todos = || procesos_de(&programa).into_iter().try_for_each(cerrar);
    // Si no se deja cerrar, el relevo sigue: falla el cambio y aun así se abre.
    let _ = cerrar_todos();
    let esperada = Version::ESTA.to_string();
    let abierta = relevo::relevar_en(junto, NOMBRE, &mut |nueva| {
        let _ = std::fs::remove_file(&senal);
        if nueva {
            crate::actualizar::anotar_prueba(&datos);
        }
        if Command::new(&programa).current_dir(junto).spawn().is_err() {
            return false;
        }
        // La de antes no se comprueba: ya abrió otras veces.
        let bien = !nueva || esperar(PLAZO, || std::fs::read_to_string(&senal).is_ok_and(|d| d == esperada));
        if !bien {
            let _ = cerrar_todos();
        }
        bien
    });
    match abierta.map_err(|e| e.to_string())? {
        true => Ok(()),
        false => Err("la versión nueva no abrió".into()),
    }
}

/// La versión instalada, según «Aplicaciones».
pub fn version_instalada() -> Option<Version> {
    leer_texto(HKEY_LOCAL_MACHINE, DESINSTALAR, w!("DisplayVersion"))?.parse().ok()
}

pub fn es_administrador() -> bool {
    // SAFETY: no recibe ni devuelve punteros.
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// Vuelve a abrir este programa pidiendo permiso de administrador.
pub fn pedir_permiso(argumento: &str) -> Result<(), String> {
    let programa = std::env::current_exe().map_err(|e| e.to_string())?;
    let programa = HSTRING::from(programa.as_os_str());
    let argumento = HSTRING::from(argumento);
    // SAFETY: las cadenas viven durante la llamada.
    let hecho = unsafe { ShellExecuteW(None, w!("runas"), &programa, &argumento, None, SW_SHOWNORMAL) };
    // Windows devuelve más de 32 si lo abrió.
    if hecho.0 as usize > 32 { Ok(()) } else { Err("no se concedió el permiso".into()) }
}

/// Abre una dirección o el programa como la persona, no como administrador: lo
/// abre el Explorador, que corre sin ese permiso.
pub fn abrir_sin_permiso(que: &std::ffi::OsStr) -> Result<(), String> {
    let explorador = carpeta(&FOLDERID_Windows)?.join("explorer.exe");
    Command::new(explorador).arg(que).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn reiniciar() -> Result<(), String> {
    let mut orden = de_windows("shutdown.exe")?;
    orden.args(["/r", "/t", "0"]);
    correcto(orden)
}

/// Ni el desinstalador puede borrar la carpeta desde la que corre ni el que
/// actualiza pisar el programa que es: se copia a otra, junto a ella, y sigue
/// desde la copia.
pub fn mudarse(s: &Windows, principio: &str, argumento: &str) -> Result<(), String> {
    let archivos = paquete::archivos_de_programa().ok_or("falta Archivos de programa")?;
    let otra = archivos.join(format!("{principio}{}", std::process::id()));
    std::fs::create_dir_all(&otra).map_err(|e| e.to_string())?;
    let copia = otra.join(NOMBRE);
    std::fs::copy(&s.origen, &copia).map_err(|e| e.to_string())?;
    Command::new(copia).arg(argumento).current_dir(archivos).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// La marca de que se está cambiando el programa.
const MARCA: PCWSTR = w!("Global\\RustWaves.actualizando");

/// Si algún proceso la tiene puesta, también uno con más permisos que este.
pub fn actualizando() -> bool {
    // SAFETY: nombre fijo terminado en cero; lo abierto se cierra al momento.
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, MARCA) } {
        Ok(marca) => {
            // SAFETY: lo abrió esta función y nadie más lo usa.
            let _ = unsafe { CloseHandle(marca) };
            true
        }
        // La de un administrador no se deja abrir, pero está.
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// Una sola actualización a la vez: la marca dura lo que este proceso.
fn unica() -> Result<(), String> {
    // SAFETY: nombre fijo terminado en cero. No se cierra: la suelta Windows al
    // salir.
    unsafe { CreateMutexW(None, false, MARCA) }.map_err(|e| e.to_string())?;
    // SAFETY: no recibe ni devuelve punteros.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err("ya hay una actualización en marcha".into());
    }
    Ok(())
}

/// Corre ya fuera de la carpeta del programa. No se fía de nada de fuera: lee lo
/// que bajó la persona como ella, lo deja donde nadie más puede escribir y lo
/// comprueba allí antes de abrirlo.
pub fn correr_setup(s: &Windows, claves: &[[u8; 32]; 2]) -> Result<(), String> {
    unica()?;
    let (texto, setup) = como_la_persona(|credencial| {
        let datos = carpeta_de_la_persona(&FOLDERID_LocalAppData, credencial)?.join("RustWaves");
        Ok((leer_tope(&datos.join(ANUNCIADA), MAX_TEXTO)?, leer_tope(&datos.join(DESCARGAS).join(SETUP), MAX_SETUP)?))
    })?;
    super::comprobar_descarga(&texto, &setup, claves, Version::ESTA).ok_or("lo descargado no es una versión nueva")?;
    let propio = s.de_paso(SETUP);
    std::fs::write(&propio, &setup).map_err(|e| e.to_string())?;
    let fin = Command::new(&propio).arg("--actualizar").status().map_err(|e| e.to_string())?;
    if fin.success() { Ok(()) } else { Err("no se pudo actualizar".into()) }
}

/// Hasta un byte más del tope: quien lo recibe ve que es de más.
fn leer_tope(ruta: &Path, tope: u64) -> Result<Vec<u8>, String> {
    File::open(ruta).and_then(|archivo| leer_hasta(archivo, tope)).map_err(|e| e.to_string())
}

/// La copia se borra cuando ya se ha cerrado: lo hace una consola que espera.
pub fn borrar_al_salir(s: &Windows) {
    let (Some(suya), true) = (s.origen.parent(), s.desde(RETIRADA) || s.desde(ACTUALIZANDO)) else { return };
    let Ok(mut orden) = de_windows("cmd.exe") else { return };
    let espera = carpeta(&FOLDERID_System).map(|c| c.join("ping.exe")).unwrap_or_default();
    // La ruta es nuestra y sin comillas dentro; `cmd` necesita las suyas tal cual.
    orden.raw_arg(format!(
        "/d /c \"\"{}\" -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"\"",
        espera.display(),
        suya.display()
    ));
    let _ = orden.spawn();
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Solo lee. Aquí el escritorio es de quien corre la prueba.
    #[test]
    fn lo_de_la_persona_es_lo_de_quien_tiene_el_escritorio() {
        let local = como_la_persona(|credencial| carpeta_de_la_persona(&FOLDERID_LocalAppData, credencial));
        assert_eq!(local.ok(), std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    }

    /// Windows da la ruta con las mayúsculas de quien lo abrió.
    #[test]
    fn abierto_con_otras_mayusculas_sigue_siendo_el_instalado() {
        let destino = PathBuf::from(r"C:\Program Files\RustWaves");
        let con = |origen: &str| Windows { origen: origen.into(), destino: destino.clone() };
        assert!(con(r"c:\program files\rustwaves\rustwaves.exe").desde_instalado());
        assert!(con(r"c:\PROGRAM FILES\rustwaves.actualizando-7\rustwaves.exe").desde(ACTUALIZANDO));
        assert!(!con(r"c:\program files\otra\rustwaves.exe").desde_instalado());
        assert!(!con(r"d:\rustwaves.actualizando-7\rustwaves.exe").desde(ACTUALIZANDO));
    }

    #[test]
    fn un_archivo_retirado_o_mas_grande_no_se_achaca_a_la_red() {
        assert_eq!(motivo_de_curl(Some(63)), Motivo::NoServido);
        assert_eq!(motivo_de_curl(Some(22)), Motivo::NoServido);
        assert_eq!(motivo_de_curl(Some(6)), Motivo::Descarga);
        assert_eq!(motivo_de_curl(None), Motivo::Descarga);
    }
}
