//! La mitad de las veces, el 95 % y el peor; la tabla y los CSV.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub struct Tres {
    pub n: usize,
    pub mitad: f64,
    pub p95: f64,
    pub peor: f64,
}

/// Por orden, sin promediar: cada cifra es una medida que de verdad ocurrió.
pub fn tres(mut v: Vec<f64>) -> Option<Tres> {
    v.sort_by(f64::total_cmp);
    let en = |parte: usize| v[(v.len() * parte).div_ceil(100).max(1) - 1];
    (!v.is_empty()).then(|| Tres { n: v.len(), mitad: en(50), p95: en(95), peor: en(100) })
}

/// En cuánto tiempo se contaron `n`. Si no se vio ninguno, cuántos podría haber
/// igual: cuando pasan 3 de promedio, no ver ninguno ocurre 5 de cada 100 veces.
fn en_cuanto(n: u64, turnos: u64) -> String {
    let segundos = turnos as f64 / 100.0;
    match (n, turnos) {
        (_, 0) => "sin datos".into(),
        (0, _) => format!("en {segundos:.0} s: menos de {:.1} por minuto (al 95 %)", 180.0 / segundos),
        _ => format!("en {segundos:.0} s"),
    }
}

/// Un CSV que se va escribiendo. La primera línea dice de qué corrida es.
pub struct Csv(BufWriter<File>);

impl Csv {
    pub fn crear(carpeta: &Path, nombre: &str, de_que: &str, columnas: &str) -> std::io::Result<Csv> {
        let mut csv = Csv(BufWriter::new(File::create(carpeta.join(nombre))?));
        csv.linea(&format!("# {de_que}"))?;
        csv.linea(columnas)?;
        Ok(csv)
    }

    pub fn linea(&mut self, linea: &str) -> std::io::Result<()> {
        writeln!(self.0, "{linea}")
    }

    pub fn guardar(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// La tabla que se enseña, que también va a su CSV.
pub struct Tabla(pub Csv);

impl Tabla {
    pub fn medida(&mut self, donde: &str, que: &str, unidad: &str, v: Vec<f64>) -> std::io::Result<()> {
        match tres(v) {
            None => {
                println!("  {que:<44} sin datos");
                self.0.linea(&format!("{donde};{que};{unidad};0;;;"))
            }
            Some(t) => {
                println!("  {que:<44} {:>9.1} {:>9.1} {:>9.1} {unidad:<4} n {}", t.mitad, t.p95, t.peor, t.n);
                self.0.linea(&format!("{donde};{que};{unidad};{};{:.2};{:.2};{:.2}", t.n, t.mitad, t.p95, t.peor))
            }
        }
    }

    /// Una cuenta: `n`, en cuántos turnos de 10 ms y cuánto se puede afirmar con eso.
    pub fn cuenta(&mut self, donde: &str, que: &str, n: u64, de: u64) -> std::io::Result<()> {
        println!("  {que:<44} {n:>9} {}", en_cuanto(n, de));
        self.0.linea(&format!("{donde};{que};veces de {de};{n};;;"))
    }
}

/// Una carpeta de trabajo que se borra al salir, también si algo falla.
pub struct Temporal(pub PathBuf);

impl Temporal {
    pub fn en(carpeta: &Path) -> std::io::Result<Temporal> {
        let suya = carpeta.join(format!("temporal-{}", std::process::id()));
        std::fs::create_dir_all(&suya)?;
        Ok(Temporal(suya))
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
