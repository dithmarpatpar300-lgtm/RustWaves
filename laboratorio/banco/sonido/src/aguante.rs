//! El modo largo: habla, oye, corta la conexión una y otra vez y manda 100
//! archivos en cada vuelta, mirando si crecen la memoria, los hilos o las asas.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::archivos;
use crate::cifras::{Csv, Temporal};
use crate::hilos::{self, Hilos, Que, Turno};
use crate::pareja::{Pareja, hasta};
use crate::sistema::{Tomado, Uso, gasto, tomado};
use crate::Falla;

/// El corte corto, que la conexión aguanta, y el que acaba con la app cerrada.
const CORTO: Duration = Duration::from_millis(1500);
const LARGO: Duration = Duration::from_secs(3);
const VUELVE: Duration = Duration::from_secs(20);
/// Entre dos miradas a lo tomado.
const MIRADA: Duration = Duration::from_secs(5);
/// Con menos vueltas no se dice si algo crece.
const POCAS: usize = 6;

/// Lo que cuentan los hilos de sonido, sin guardar cada turno.
#[derive(Default)]
struct Cuenta {
    suenan: AtomicU64,
    faltan: AtomicU64,
    /// Lo peor de la vuelta, en µs.
    llenar: AtomicU64,
    candado: AtomicU64,
}

impl Cuenta {
    fn anota(self: &Arc<Cuenta>) -> impl FnMut(Turno) + Send + 'static {
        let yo = self.clone();
        move |t| {
            if t.que == Que::Suena { &yo.suenan } else { &yo.faltan }.fetch_add(1, Relaxed);
            yo.llenar.fetch_max(t.llenar as u64, Relaxed);
            yo.candado.fetch_max(t.candado as u64, Relaxed);
        }
    }

    /// Cuánto tarda en volver a sonar. Se comprueba que sigue: 10 turnos más.
    fn vuelve(&self) -> Result<Duration, Falla> {
        let van = self.suenan.load(Relaxed);
        let tardo = hasta("vuelve el sonido", VUELVE, || self.suenan.load(Relaxed) > van)?;
        hasta("el sonido sigue", VUELVE, || self.suenan.load(Relaxed) >= van + 10)?;
        Ok(tardo)
    }
}

pub fn correr(minutos: u64, marca: &str, carpeta: &Path) -> Result<(), Falla> {
    let temporal = Temporal::en(carpeta)?;
    let cien = archivos::crear(&temporal.0, 100, 50_000)?;
    let pareja = Arc::new(Pareja::nueva(&temporal.0, true, true, hilos::capturar)?);
    let (voz, musica) = (Arc::<Cuenta>::default(), Arc::<Cuenta>::default());
    let mut en_marcha = Hilos::nuevos();
    pareja.hablar();
    pareja.oir()?;
    hilos::salida_de_voz(&mut en_marcha, &pareja.mezcla, voz.anota())?;
    hilos::microfono(&mut en_marcha, &pareja, Duration::ZERO);
    hilos::altavoz_del_celular(&mut en_marcha, &pareja, musica.anota());
    hilos::ventana(&mut en_marcha, &pareja, &Arc::new(AtomicBool::new(true)), None);

    let cuantos = thread::available_parallelism().map_or(0, |n| n.get());
    let de_que = format!("{marca}; modo largo de {minutos} min; hilos del equipo {cuantos}");
    let nombre = marca.split(' ').next().unwrap_or_default();
    let columnas = "s;memoria_kb;hilos;asas";
    let mut tomas = Csv::crear(carpeta, &format!("{nombre}-aguante-tomado.csv"), &de_que, columnas)?;
    en_marcha.lanzar(move |sigue| {
        let desde = Instant::now();
        while sigue.load(Relaxed) {
            let t = tomado();
            let _ = tomas.linea(&format!("{};{};{};{}", desde.elapsed().as_secs(), t.memoria, t.hilos, t.asas));
            let _ = tomas.guardar();
            let otra = Instant::now() + MIRADA;
            while sigue.load(Relaxed) && Instant::now() < otra {
                thread::sleep(Duration::from_millis(100));
            }
        }
    });
    let columnas = "vuelta;s;memoria_kb;hilos;asas;voz_vuelve_corto_ms;musica_vuelve_corto_ms;abrir_ms;voz_vuelve_largo_ms;\
                    musica_vuelve_largo_ms;archivos;enteros;enviar_ms;voz_vacios_sin_corte;musica_cortes_sin_corte;peor_llenar_us;\
                    peor_candado_us;ajeno_pct";
    let mut vueltas = Csv::crear(carpeta, &format!("{nombre}-aguante-vueltas.csv"), &de_que, columnas)?;
    println!("{de_que}");
    println!("Cada vuelta: 8 s seguidos, corte de 1,5 s, 100 archivos, corte de 3 s con la app cerrada y abierta otra vez.");

    let (desde, dura) = (Instant::now(), Duration::from_secs(minutos * 60));
    let (mut fotos, mut llegaron, mut fallos): (Vec<Tomado>, usize, Vec<String>) = (Vec::new(), 0, Vec::new());
    while desde.elapsed() < dura {
        let vuelta = fotos.len() + 1;
        match una(&pareja, &voz, &musica, &cien) {
            Ok(v) => {
                let t = tomado();
                llegaron += v.enteros;
                println!(
                    "vuelta {vuelta:>3} · {:>4} s · {:>7} KB · {} hilos · {} asas · la voz vuelve en {} y {} ms · {} de 100 archivos en {} ms · faltas sin corte: voz {}, música {}",
                    desde.elapsed().as_secs(), t.memoria, t.hilos, t.asas, v.voz[0], v.voz[1], v.enteros, v.enviar, v.faltas[0], v.faltas[1]
                );
                vueltas.linea(&format!(
                    "{vuelta};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{:.0}",
                    desde.elapsed().as_secs(), t.memoria, t.hilos, t.asas, v.voz[0], v.musica[0], v.abrir, v.voz[1], v.musica[1],
                    v.llegaron, v.enteros, v.enviar, v.faltas[0], v.faltas[1],
                    voz.llenar.swap(0, Relaxed), voz.candado.swap(0, Relaxed), v.ajeno
                ))?;
                vueltas.guardar()?;
                fotos.push(t);
            }
            Err(e) => {
                println!("vuelta {vuelta}: FALLÓ: {e}");
                fallos.push(e.to_string());
                // Dos fallos: ya no se mide lo mismo.
                if fallos.len() == 2 {
                    break;
                }
                pareja.puente.iter().for_each(|p| p.cortar(false));
                pareja.cerrar_celular();
                pareja.abrir_celular()?;
                pareja.hablar();
                pareja.oir()?;
            }
        }
    }
    println!("{} vueltas, {} cortes, {llegaron} archivos enteros, {} fallos", fotos.len(), 2 * fotos.len(), fallos.len());
    crecio(&fotos);
    Ok(())
}

struct Vuelta {
    /// En ms, tras el corte corto y tras el largo.
    voz: [u128; 2],
    musica: [u128; 2],
    abrir: u128,
    llegaron: usize,
    enteros: usize,
    enviar: u128,
    /// Turnos sin nada que sonar en los 8 s sin cortes.
    faltas: [u64; 2],
    ajeno: f64,
}

/// Cuánto tardan en volver la voz y la música, en ms, contado desde ahora.
fn vuelven(voz: &Cuenta, musica: &Cuenta) -> Result<[u128; 2], String> {
    thread::scope(|s| {
        let esperas = [voz, musica].map(|c| s.spawn(|| c.vuelve().map_err(|e| e.to_string())));
        let [voz, musica] = esperas.map(|e| e.join().map_err(|_| "falló la espera".to_string()));
        Ok([voz??.as_millis(), musica??.as_millis()])
    })
}

fn una(pareja:&Arc<Pareja>, voz: &Cuenta, musica: &Cuenta, cien: &[std::path::PathBuf]) -> Result<Vuelta, Falla> {
    let puente = pareja.puente.as_ref().ok_or("falta el puente")?;
    let antes = gasto(None);
    // Que se acomode lo del final de la vuelta anterior.
    thread::sleep(Duration::from_secs(2));
    let faltaban = [voz, musica].map(|c| c.faltan.load(Relaxed));
    thread::sleep(Duration::from_secs(8));
    let faltan = [voz, musica].map(|c| c.faltan.load(Relaxed));

    puente.cortar(true);
    thread::sleep(CORTO);
    puente.cortar(false);
    let corto = vuelven(voz, musica)?;

    let hecho = archivos::mandar(pareja, cien, || true)?;

    puente.cortar(true);
    thread::sleep(LARGO);
    pareja.cerrar_celular();
    puente.cortar(false);
    // Los dos sonidos se esperan ya, mientras el celular se abre.
    let (abrir, largo) = thread::scope(|s| -> Result<(u128, [u128; 2]), Falla> {
        let espera = s.spawn(|| vuelven(voz, musica).map_err(|e| e.to_string()));
        let abre = Instant::now();
        pareja.abrir_celular()?;
        let abrir = abre.elapsed().as_millis();
        pareja.hablar();
        pareja.oir()?;
        Ok((abrir, espera.join().map_err(|_| "falló la espera")??))
    })?;
    let uso = Uso::entre(antes, gasto(None));
    Ok(Vuelta {
        voz: [corto[0], largo[0]],
        musica: [corto[1], largo[1]],
        abrir,
        llegaron: hecho.llegaron,
        enteros: hecho.enteros,
        enviar: hecho.tardo.as_millis(),
        faltas: [faltan[0] - faltaban[0], faltan[1] - faltaban[1]],
        ajeno: uso.ajeno(),
    })
}

/// Compara el primer tercio de las vueltas con el último, siempre en el mismo
/// momento de la vuelta. La primera no cuenta: ahí se carga todo.
fn crecio(fotos: &[Tomado]) {
    if fotos.len() < POCAS {
        println!("¿Crece algo?: con {} vueltas no se puede decir; hacen falta {POCAS} (unos 4 minutos).", fotos.len());
        return;
    }
    let fotos = &fotos[1..];
    let tercio = fotos.len() / 3;
    for (que, de) in [("memoria (KB)", (|t: &Tomado| t.memoria) as fn(&Tomado) -> u64), ("hilos", |t| t.hilos), ("asas", |t| t.asas)] {
        let rango = |v: &[Tomado]| (v.iter().map(de).min().unwrap_or(0), v.iter().map(de).max().unwrap_or(0));
        let (al_principio, al_final) = (rango(&fotos[..tercio]), rango(&fotos[fotos.len() - tercio..]));
        let media = |v: &[Tomado]| v.iter().map(de).sum::<u64>() as f64 / v.len() as f64;
        let subio = media(&fotos[fotos.len() - tercio..]) - media(&fotos[..tercio]);
        let por_vuelta = subio / (fotos.len() - tercio) as f64;
        let dicho = if al_final.0 > al_principio.1 { "CRECE" } else { "no se ve crecer" };
        println!(
            "{que:<13} primer tercio {} a {} · último {} a {} · {por_vuelta:+.1} por vuelta · {dicho}",
            al_principio.0, al_principio.1, al_final.0, al_final.1
        );
    }
    println!("CRECE: todo el último tercio está por encima de todo el primero. Un programa recién abierto sube un rato: vale en corridas largas.");
}
