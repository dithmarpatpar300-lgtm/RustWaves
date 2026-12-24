//! Los equipos ya emparejados. La primera línea dice cuántos hay, para
//! notar un archivo cortado; luego va una huella por línea.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::Error;
use crate::identidad::Huella;

const MARCA: &str = "rustwaves-confianza 1";

pub struct Confianza {
    ruta: PathBuf,
    huellas: HashSet<Huella>,
    /// Mientras está tomado, ningún otro programa usa este archivo.
    bloqueo: Option<File>,
}

impl Confianza {
    /// Sin archivo no hay nadie de confianza. Un archivo dañado es un error y no se toca.
    pub fn cargar(ruta: &Path) -> Result<Confianza, Error> {
        let bloqueo = OpenOptions::new()
            // Windows no deja bloquear un archivo abierto solo para añadir.
            .read(true)
            .create(true)
            .append(true)
            .open(ruta.with_extension("lock"))?;
        bloqueo.try_lock().map_err(|_| Error::EnUso)?;
        let huellas = match std::fs::read_to_string(ruta) {
            Ok(texto) => leer(&texto)?,
            Err(e) if e.kind() == ErrorKind::NotFound => HashSet::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Confianza { ruta: ruta.to_owned(), huellas, bloqueo: Some(bloqueo) })
    }

    pub fn contiene(&self, h: &Huella) -> bool {
        self.huellas.contains(h)
    }

    /// Siempre en el mismo orden.
    pub fn lista(&self) -> Vec<Huella> {
        let mut lista: Vec<Huella> = self.huellas.iter().copied().collect();
        lista.sort_by_key(|h| h.0);
        lista
    }

    pub fn recordar(&mut self, h: Huella) -> Result<(), Error> {
        let mut nuevas = self.huellas.clone();
        nuevas.insert(h);
        self.guardar(&nuevas)?;
        self.huellas = nuevas;
        Ok(())
    }

    /// Deja de confiar al momento, aunque luego falle el disco; en ese caso
    /// devuelve el error y el equipo reaparece al volver a cargar.
    pub fn olvidar(&mut self, h: &Huella) -> Result<(), Error> {
        self.huellas.remove(h);
        self.guardar(&self.huellas)
    }

    /// Suelta el archivo; desde aquí ya no se escribe.
    pub(crate) fn soltar(&mut self) {
        self.bloqueo = None;
    }

    /// Escribe aparte, fuerza a disco y renombra: o queda lo viejo o lo nuevo.
    fn guardar(&self, huellas: &HashSet<Huella>) -> Result<(), Error> {
        if self.bloqueo.is_none() {
            return Err(Error::EnUso);
        }
        let mut texto = format!("{MARCA} {}\n", huellas.len());
        huellas.iter().for_each(|h| texto.push_str(&format!("{h}\n")));
        let temporal = self.ruta.with_extension("tmp");
        let mut archivo = File::create(&temporal)?;
        archivo.write_all(texto.as_bytes())?;
        archivo.sync_all()?;
        drop(archivo);
        std::fs::rename(&temporal, &self.ruta)?;
        Ok(())
    }
}

fn leer(texto: &str) -> Result<HashSet<Huella>, Error> {
    let danado = || Error::Formato("archivo de confianza dañado");
    let mut lineas = texto.lines();
    let cuantas: usize = lineas
        .next()
        .and_then(|l| l.strip_prefix(MARCA))
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(danado)?;
    let huellas: HashSet<Huella> = lineas.map(str::parse).collect::<Result<_, _>>()?;
    if huellas.len() != cuantas {
        return Err(danado());
    }
    Ok(huellas)
}
