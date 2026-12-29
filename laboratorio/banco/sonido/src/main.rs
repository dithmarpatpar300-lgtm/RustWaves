//! Mide el sonido y las esperas de RustWaves con el motor de la PC y el código del
//! celular de verdad, dentro de esta máquina y sin que se oiga nada. Se corre con
//! `laboratorio\medir\sonido.ps1`, que dice cómo.

mod aguante;
mod archivos;
mod cifras;
mod hilos;
/// El archivo del programa, tal cual: `pc` no lo deja ver desde fuera.
#[allow(dead_code)]
#[path = "../../../../crates/pc/src/musica.rs"]
mod musica;
mod pareja;
mod sistema;
mod tanda;

use std::path::PathBuf;
use std::time::{Duration, Instant};

// Los busca `musica` en la raíz, como en `pc`.
use pc::{Mezcla, cerrojo};

use crate::tanda::{Parte, Pedido};

pub type Falla = Box<dyn std::error::Error>;

/// Lo más que dura la carga, en segundos.
pub const TOPE_CARGA: u64 = 60;
const USO: &str = "uso: sonido --parte voz|musica-baja|musica-sube [--segundos 7] [--rondas 2] [--sin-archivo] [--carga N] [--limpiar] [--ensayo] \
--salida CARPETA --marca TEXTO [--padre N] | --aguante MINUTOS --salida CARPETA --marca TEXTO [--padre N]";

/// Hilos que solo calculan, sin prioridad. Acaba solo.
fn cargar(cuantos: usize, segundos: u64) {
    let hasta = Instant::now() + Duration::from_secs(segundos.min(TOPE_CARGA));
    std::thread::scope(|s| {
        for _ in 0..cuantos {
            s.spawn(|| {
                let mut x = 0u64;
                while Instant::now() < hasta {
                    for _ in 0..100_000 {
                        x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(1));
                    }
                }
            });
        }
    });
}

fn main() -> Result<(), Falla> {
    let mut args = std::env::args().skip(1);
    let (mut parte, mut aguante, mut solo_cargar) = (None, None, None);
    let (mut carpeta, mut padre) = (None::<PathBuf>, None);
    let mut p = Pedido {
        parte: Parte::Voz,
        segundos: 7,
        rondas: 2,
        sin_archivo: false,
        carga: 0,
        limpiar: false,
        ensayo: false,
        marca: "sin-marca".into(),
    };
    while let Some(a) = args.next() {
        let mut dato = || args.next().ok_or(USO);
        match a.as_str() {
            "--parte" => {
                let nombre = dato()?;
                let todas = [Parte::Voz, Parte::MusicaBaja, Parte::MusicaSube];
                parte = Some(todas.into_iter().find(|p| p.nombre() == nombre).ok_or(USO)?);
            }
            "--segundos" => p.segundos = dato()?.parse()?,
            "--rondas" => p.rondas = dato()?.parse()?,
            "--carga" => p.carga = dato()?.parse()?,
            "--sin-archivo" => p.sin_archivo = true,
            "--limpiar" => p.limpiar = true,
            "--ensayo" => p.ensayo = true,
            "--marca" => p.marca = dato()?,
            "--salida" => carpeta = Some(dato()?.into()),
            "--padre" => padre = Some(dato()?.parse()?),
            "--aguante" => aguante = Some(dato()?.parse::<u64>()?.clamp(1, 60)),
            "--cargar" => solo_cargar = Some(dato()?.parse::<usize>()?),
            _ => return Err(USO.into()),
        }
    }
    if let Some(cuantos) = solo_cargar {
        sistema::vigilar(padre, Duration::from_secs(TOPE_CARGA + 2));
        cargar(cuantos, p.segundos);
        return Ok(());
    }
    let carpeta = carpeta.ok_or(USO)?;
    std::fs::create_dir_all(&carpeta)?;
    if let Some(minutos) = aguante {
        sistema::vigilar(padre, Duration::from_secs(minutos * 60 + 180));
        return aguante::correr(minutos, &p.marca, &carpeta);
    }
    p.parte = parte.ok_or(USO)?;
    sistema::vigilar(padre, Duration::from_secs(p.dura() + 120));
    tanda::correr(&p, &carpeta)
}
