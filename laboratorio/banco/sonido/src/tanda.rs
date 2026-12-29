//! Una tanda: una parte del sonido, en calma, con la ventana y con un archivo
//! pasando, en rondas alternadas sobre la misma conexión.

use std::path::Path;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

use enlace::voz::Voz;
use pc::cerrojo;
use rustwaves::puerta;

use crate::cifras::{Csv, Tabla, Temporal};
use crate::hilos::{self, Escena, Hilos, Que, Turno};
use crate::pareja::{Pareja, hasta};
use crate::sistema::{Uso, gasto};
use crate::{Falla, TOPE_CARGA, archivos};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Voz,
    /// De la PC al celular.
    MusicaBaja,
    /// Del celular a la PC.
    MusicaSube,
}

impl Parte {
    pub fn nombre(self) -> &'static str {
        match self {
            Parte::Voz => "voz",
            Parte::MusicaBaja => "musica-baja",
            Parte::MusicaSube => "musica-sube",
        }
    }
}

const CALMA: usize = 0;
const VENTANA: usize = 1;
const ARCHIVO: usize = 2;
const ESCENARIOS: [&str; 3] = ["calma", "ventana", "archivo"];
/// Al cambiar de escenario, lo que no cuenta.
const ACOMODO: Duration = Duration::from_secs(1);
const CALENTAMIENTO: Duration = Duration::from_secs(4);
/// 3 archivos de este tamaño: que no se acaben antes que el escenario.
const PESO: usize = 100 << 20;

pub struct Pedido {
    pub parte: Parte,
    pub segundos: u64,
    pub rondas: u8,
    /// Solo calma y ventana: más segundos de cada una en el mismo minuto.
    pub sin_archivo: bool,
    /// Hilos que solo calculan, en otro proceso; 0, ninguno.
    pub carga: usize,
    pub limpiar: bool,
    /// Estorbos puestos a propósito, para comprobar el medidor.
    pub ensayo: bool,
    /// Lo que se pone en el nombre y la cabeza de los CSV.
    pub marca: String,
}

impl Pedido {
    /// Con el motor, la música que sube abriría una salida de sonido de verdad.
    fn escenarios(&self) -> &'static [usize] {
        if self.sin_archivo || self.parte == Parte::MusicaSube { &[CALMA, VENTANA] } else { &[CALMA, VENTANA, ARCHIVO] }
    }

    /// Los segundos con la carga puesta, más un margen para cancelar el archivo.
    pub fn dura(&self) -> u64 {
        u64::from(self.rondas) * self.escenarios().len() as u64 * (self.segundos + ACOMODO.as_secs() + 1) + 2
    }
}

/// La carga: se apaga al soltarla, y sola si este programa muere.
struct Carga(Child);

impl Carga {
    fn nueva(cuantos: usize, segundos: u64) -> std::io::Result<Carga> {
        use std::os::windows::process::CommandExt;
        const NORMAL_Y_SIN_VENTANA: u32 = 0x20 | 0x0800_0000;
        let yo = std::process::id().to_string();
        let args = ["--cargar", &cuantos.to_string(), "--segundos", &segundos.to_string(), "--padre", &yo];
        Command::new(std::env::current_exe()?).args(args).creation_flags(NORMAL_Y_SIN_VENTANA).spawn().map(Carga)
    }
}

impl Drop for Carga {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn numero(d: f32) -> String {
    format!("{d:.1}")
}

pub fn correr(p: &Pedido, carpeta: &Path) -> Result<(), Falla> {
    let (escenarios, dura) = (p.escenarios(), p.dura());
    if p.carga > 0 && dura > TOPE_CARGA {
        return Err(format!("con carga serían {dura} s y el tope es {TOPE_CARGA}: menos --segundos o --rondas").into());
    }

    let antes = gasto(None);
    thread::sleep(Duration::from_secs(2));
    let antes = Uso::entre(antes, gasto(None));

    let temporal = Temporal::en(carpeta)?;
    let archivos = if escenarios.contains(&ARCHIVO) { archivos::crear(&temporal.0, 3, PESO)? } else { Vec::new() };
    let pareja = Arc::new(Pareja::nueva(&temporal.0, p.parte != Parte::MusicaSube, false, hilos::capturar)?);
    if p.limpiar {
        pareja.mezcla.fijar_voz(Voz { limpiar: true, ..pareja.mezcla.voz() });
    }
    let (turnos, cuadros) = (hilos::turnos(), hilos::Cuadros::default());
    cerrojo(&cuadros).reserve(10_000);
    cerrojo(&hilos::ENTREGAS).reserve(20_000);
    let abierta = Arc::<AtomicBool>::default();
    let mut en_marcha = Hilos::nuevos();
    let suyos = turnos.clone();
    let anota = move |t: Turno| cerrojo(&suyos).push(t);
    let atasco = Duration::from_millis(if p.ensayo { 150 } else { 0 });
    match p.parte {
        Parte::Voz => {
            pareja.hablar();
            hilos::salida_de_voz(&mut en_marcha, &pareja.mezcla, anota)?;
            hilos::microfono(&mut en_marcha, &pareja, atasco);
        }
        Parte::MusicaBaja => {
            hilos::ANOTAR_ENTREGAS.store(true, Relaxed);
            pareja.oir()?;
            hilos::altavoz_del_celular(&mut en_marcha, &pareja, anota);
        }
        Parte::MusicaSube => {
            puerta::avisar_envio(pareja.celular(), true, "", None);
            hasta("la PC sabe que llega música", Duration::from_secs(5), || pareja.mezcla.llega_musica())?;
            hilos::salida_de_musica(&mut en_marcha, &pareja.mezcla, anota)?;
            hilos::musica_del_celular(&mut en_marcha, &pareja);
        }
    }
    hilos::ventana(&mut en_marcha, &pareja, &abierta, Some(cuadros.clone()));
    if p.ensayo {
        hilos::estorbo(&mut en_marcha, &pareja.mezcla);
    }
    thread::sleep(CALENTAMIENTO);

    let mut carga = if p.carga > 0 { Some(Carga::nueva(p.carga, dura)?) } else { None };
    let empieza = gasto(carga.as_ref().map(|c| &c.0));
    let mut conectado = pareja.conectado();
    let (mut pasaron, mut pasando) = (0u64, Duration::ZERO);
    for ronda in 0..p.rondas {
        // Una de ida y otra de vuelta: lo que cambie en la PC se reparte.
        let mut orden = escenarios.to_vec();
        if ronda % 2 == 1 {
            orden.reverse();
        }
        for cual in orden {
            let escena = Escena { cuenta: false, ronda, cual: cual as u8 };
            escena.poner();
            abierta.store(cual == VENTANA, Relaxed);
            let manda = AtomicBool::new(cual == ARCHIVO);
            thread::scope(|s| -> Result<(), String> {
                let envio = manda.load(Relaxed).then(|| {
                    s.spawn(|| -> Result<(u64, Duration), String> {
                        let (mut bytes, mut tardo) = (0, Duration::ZERO);
                        while manda.load(Relaxed) {
                            let hecho = archivos::mandar(&pareja, &archivos, || manda.load(Relaxed));
                            let hecho = hecho.map_err(|e| e.to_string())?;
                            (bytes, tardo) = (bytes + hecho.bytes, tardo + hecho.tardo);
                        }
                        Ok((bytes, tardo))
                    })
                });
                thread::sleep(ACOMODO);
                Escena { cuenta: true, ..escena }.poner();
                thread::sleep(Duration::from_secs(p.segundos));
                escena.poner();
                manda.store(false, Relaxed);
                if let Some(envio) = envio {
                    let (bytes, tardo) = envio.join().map_err(|_| "falló el envío")??;
                    (pasaron, pasando) = (pasaron + bytes, pasando + tardo);
                }
                Ok(())
            })?;
            conectado &= pareja.conectado();
        }
    }
    let durante = Uso::entre(empieza, gasto(carga.as_ref().map(|c| &c.0)));
    let se_apago = carga.as_mut().is_some_and(|c| !matches!(c.0.try_wait(), Ok(None)));
    drop(carga);
    drop(en_marcha);
    drop(pareja);
    drop(temporal);

    // ---- Lo que salió ----
    let nombre = format!("{}-carga{}{}", p.parte.nombre(), p.carga, if p.ensayo { "-ENSAYO" } else { "" });
    // Va también en los CSV: el guion no suma las tandas que no valen.
    let no_vale = match (se_apago, conectado) {
        (true, _) => "; NO VALE: la carga se apagó antes de acabar",
        (_, false) => "; NO VALE: la conexión se cortó durante la tanda",
        _ => "",
    };
    let de_que = format!(
        "{}; parte {}; carga {} hilos; hilos del equipo {}; procesador ajeno antes {:.0} %, durante {:.0} %; este medidor {:.0} %; la carga {:.0} %{no_vale}",
        p.marca,
        p.parte.nombre(),
        p.carga,
        thread::available_parallelism().map_or(0, |n| n.get()),
        antes.total,
        durante.ajeno(),
        durante.mio,
        durante.carga
    );
    println!("{de_que}");
    if p.ensayo {
        println!("ENSAYO: con estorbos a propósito. Estas cifras no son del programa.");
    }
    if pasaron > 0 {
        println!("Archivo: {:.0} MB en {:.1} s", pasaron as f64 / 1e6, pasando.as_secs_f64());
    }

    let marca: String = p.marca.chars().take_while(|c| *c != ' ').collect();
    let columnas = "escenario;medida;unidad;n;mitad;p95;peor";
    let mut tabla = Tabla(Csv::crear(carpeta, &format!("{marca}-{nombre}-resumen.csv"), &de_que, columnas)?);
    let columnas = "ms;escenario;ronda;cuenta;tarde_us;candado_us;ondas_us;llenar_us;nivel;objetivo;que;vacios;perdidas;retraso_ms";
    let mut crudo = Csv::crear(carpeta, &format!("{marca}-{nombre}-crudo.csv"), &de_que, columnas)?;
    let turnos = std::mem::take(&mut *cerrojo(&turnos));
    for t in &turnos {
        crudo.linea(&format!(
            "{:.1};{};{};{};{};{};{};{};{};{};{:?};{};{};{:.2}",
            t.ms,
            ESCENARIOS[usize::from(t.escena.cual)],
            t.escena.ronda,
            u8::from(t.escena.cuenta),
            numero(t.tarde),
            numero(t.candado),
            numero(t.ondas),
            numero(t.llenar),
            t.nivel,
            t.objetivo,
            t.que,
            t.vacios,
            t.perdidas,
            t.retraso
        ))?;
    }
    crudo.guardar()?;
    let columnas = "que;escenario;ronda;cuenta;a_us;b_us;c_us";
    let mut otros = Csv::crear(carpeta, &format!("{marca}-{nombre}-otros-hilos.csv"), &de_que, columnas)?;
    let (cuadros, entregas) = (cerrojo(&cuadros), cerrojo(&hilos::ENTREGAS));
    let donde = |e: &Escena| format!("{};{};{}", ESCENARIOS[usize::from(e.cual)], e.ronda, u8::from(e.cuenta));
    for (e, [a, b, c]) in &*cuadros {
        otros.linea(&format!("ventana(vista,onda,todo);{};{a:.1};{b:.1};{c:.1}", donde(e)))?;
    }
    for (e, a) in &*entregas {
        otros.linea(&format!("comprimir y mandar;{};{a:.1};;", donde(e)))?;
    }
    otros.guardar()?;

    println!("  {:<44} {:>9} {:>9} {:>9}", "", "mitad", "95 %", "peor");
    for &cual in escenarios {
        let suya = |e: &Escena| e.cuenta && usize::from(e.cual) == cual;
        let suyos: Vec<&Turno> = turnos.iter().filter(|t| suya(&t.escena)).collect();
        let de = |que: fn(&Turno) -> f32| suyos.iter().map(|t| f64::from(que(t))).collect::<Vec<_>>();
        let cuantos = |que: Que| suyos.iter().filter(|t| t.que == que).count() as u64;
        let (donde, n) = (ESCENARIOS[cual], suyos.len() as u64);
        println!("{} ({n} turnos de 10 ms)", donde.to_uppercase());
        let retrasos = de(|t| t.retraso).into_iter().filter(|r| *r > 0.0).collect();
        if p.parte == Parte::MusicaBaja {
            tabla.cuenta(donde, "cortes (al altavoz del celular le faltó)", cuantos(Que::Vacio) + cuantos(Que::Espera), n)?;
            tabla.medida(donde, "retraso, de la captura al altavoz", "ms", retrasos)?;
            let suyas = entregas.iter().filter(|(e, _)| suya(e)).map(|(_, a)| f64::from(*a)).collect();
            tabla.medida(donde, "comprimir y mandar 10 ms, en la PC", "us", suyas)?;
        } else {
            if p.parte == Parte::Voz {
                let suma = |que: fn(&Turno) -> u16| suyos.iter().map(|t| u64::from(que(t))).sum::<u64>();
                tabla.cuenta(donde, "vacíos, según el programa", suma(|t| t.vacios), n)?;
                tabla.cuenta(donde, "perdidas, según el programa", suma(|t| t.perdidas), n)?;
            }
            tabla.cuenta(donde, "vacíos, vistos por fuera", cuantos(Que::Vacio) + cuantos(Que::Espera), n)?;
            tabla.cuenta(donde, "perdidas, vistas por fuera", cuantos(Que::Perdida), n)?;
            tabla.medida(donde, "colchón, tramas de 10 ms guardadas", "", de(|t| f32::from(t.nivel)))?;
            tabla.medida(donde, "colchón, tramas que se propone guardar", "", de(|t| f32::from(t.objetivo)))?;
            tabla.medida(donde, "retraso, del celular a la salida de la PC", "ms", retrasos)?;
            tabla.medida(donde, "hilo de sonido: despierta tarde", "us", de(|t| t.tarde))?;
            tabla.medida(donde, "hilo de sonido: espera por el colchón", "us", de(|t| t.candado))?;
            if p.parte == Parte::MusicaSube {
                tabla.medida(donde, "hilo de sonido: espera por las ondas", "us", de(|t| t.ondas))?;
            }
            tabla.medida(donde, "hilo de sonido: llenar 10 ms", "us", de(|t| t.llenar))?;
            let pasa = |t: &&&Turno| t.tarde + t.candado + t.ondas + t.llenar > 10_000.0;
            tabla.cuenta(donde, "turnos que no llegaron en sus 10 ms", suyos.iter().filter(pasa).count() as u64, n)?;
        }
        if cual == VENTANA {
            let de = |i: usize| cuadros.iter().filter(|(e, _)| suya(e)).map(|(_, v)| f64::from(v[i])).collect::<Vec<_>>();
            tabla.medida(donde, "la ventana: pedir la vista", "us", de(0))?;
            tabla.medida(donde, "la ventana: copiar la onda", "us", de(1))?;
            tabla.medida(donde, "la ventana: todo lo que pide en un cuadro", "us", de(2))?;
        }
    }
    tabla.0.guardar()?;
    println!("Crudo y resumen: {}\\{marca}-{nombre}-*.csv", carpeta.display());
    Ok(())
}
