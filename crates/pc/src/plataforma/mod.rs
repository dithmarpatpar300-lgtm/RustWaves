//! Lo que cambia según el sistema, elegido aquí y solo aquí: las dos mitades
//! ofrecen las mismas funciones.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;
