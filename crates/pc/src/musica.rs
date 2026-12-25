//! Lo que suena en el celular, sonando en la PC: saca del colchón largo lo que
//! la salida pida, en estéreo, y recuerda el volumen y la salida elegidos.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use audio::bandas::Bandas;
use audio::codec::DecodificadorMusica;
use audio::colchon::Paso;
use audio::reloj::Reloj;

use crate::{Mezcla, cerrojo};

const ARCHIVO: &str = "musica.txt";

/// Lo que la persona eligió para oír el celular.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ajustes {
    /// De 0 a 100.
    pub volumen: u8,
    /// El `id` de la salida; `None`, la general del sistema.
    pub salida: Option<String>,
}

impl Default for Ajustes {
    fn default() -> Ajustes {
        Ajustes { volumen: 80, salida: None }
    }
}

/// Un archivo que falta o no se entiende da los de fábrica.
pub fn cargar(carpeta: &Path) -> Ajustes {
    std::fs::read_to_string(carpeta.join(ARCHIVO)).ok().and_then(|texto| leer(&texto)).unwrap_or_default()
}

/// Dos líneas: el volumen y el `id` de la salida, vacío si no se eligió.
fn leer(texto: &str) -> Option<Ajustes> {
    let mut lineas = texto.lines();
    let volumen = lineas.next()?.parse().ok().filter(|v| *v <= 100)?;
    let salida = lineas.next().filter(|s| !s.is_empty()).map(String::from);
    lineas.next().is_none().then_some(Ajustes { volumen, salida })
}

pub fn guardar(carpeta: &Path, ajustes: &Ajustes) -> std::io::Result<()> {
    let texto = format!("{}\n{}\n", ajustes.volumen, ajustes.salida.as_deref().unwrap_or_default());
    std::fs::write(carpeta.join(ARCHIVO), texto)
}

pub struct ReproductorMusica {
    mezcla: Arc<Mezcla>,
    decodificador: DecodificadorMusica,
    reloj: Reloj,
    bandas: Bandas,
    /// Muestras ya listas, entrelazadas, a la frecuencia de la salida.
    cola: VecDeque<f32>,
    frecuencia: u32,
}

impl ReproductorMusica {
    pub fn nuevo(mezcla: Arc<Mezcla>, frecuencia: u32) -> Result<ReproductorMusica, audio::Error> {
        Ok(ReproductorMusica {
            mezcla,
            decodificador: DecodificadorMusica::nuevo()?,
            reloj: Reloj::musica_para(frecuencia)?,
            bandas: Bandas::default(),
            // Cabe un segundo de los dos lados: no crece mientras suena.
            cola: VecDeque::with_capacity(2 * frecuencia as usize),
            frecuencia,
        })
    }

    /// Llena `salida` (izquierda y derecha entrelazadas). Lo que no haya se
    /// completa con silencio.
    pub fn llenar(&mut self, salida: &mut [f32]) {
        let por_trama = self.frecuencia as usize / 100;
        cerrojo(&self.mezcla.colchon_musica).fijar_bloque((salida.len() / 2).div_ceil(por_trama));
        while self.cola.len() < salida.len() {
            if !self.otra_trama() {
                break;
            }
        }
        let volumen = f32::from(self.mezcla.volumen_musica()) / 100.0;
        for muestra in salida.iter_mut() {
            *muestra = self.cola.pop_front().unwrap_or(0.0) * volumen;
        }
    }

    pub(crate) fn mezcla(&self) -> Arc<Mezcla> {
        self.mezcla.clone()
    }

    fn otra_trama(&mut self) -> bool {
        let (paso, nivel, objetivo) = {
            let mut colchon = cerrojo(&self.mezcla.colchon_musica);
            let nivel = colchon.nivel();
            (colchon.sacar(), nivel, colchon.objetivo())
        };
        // La música no lleva copia de reserva: lo que falta, Opus lo disimula.
        let carga = match &paso {
            Paso::Sonar(carga) => Some(carga.as_slice()),
            Paso::Perdida | Paso::Vacio => None,
            Paso::Esperar => return false,
        };
        let pcm = self.decodificador.decodificar(carga).or_else(|_| self.decodificador.decodificar(None));
        let Ok(pcm) = pcm else { return false };
        let uno = pcm.as_chunks::<2>().0.iter().map(|[i, d]| (f32::from(*i) + f32::from(*d)) / 65_536.0);
        let niveles = self.bandas.medir(uno);
        self.mezcla.anotar_ondas(niveles, self.bandas.ritmos(), &[]);
        let Ok(corregido) = self.reloj.corregir(nivel, objetivo, &pcm) else { return false };
        self.cola.extend(corregido);
        true
    }
}

#[cfg(test)]
mod pruebas {
    use std::f32::consts::TAU;
    use std::time::Duration;

    use audio::codec::CodificadorMusica;
    use audio::trama::Trama;
    use audio::{FRECUENCIA, MAX_CARGA, MUESTRAS, MUESTRAS_MUSICA};

    use super::*;

    /// 30 tramas con un tono fuerte a la izquierda y nada a la derecha.
    fn con_tono() -> Arc<Mezcla> {
        let mezcla = Arc::new(Mezcla::nueva(Duration::ZERO));
        let mut codificador = CodificadorMusica::nuevo().unwrap();
        for seq in 0..30u32 {
            let mut pcm = [0i16; MUESTRAS_MUSICA];
            for (i, lado) in pcm.chunks_mut(2).enumerate() {
                let t = (seq as usize * MUESTRAS + i) as f32 / FRECUENCIA as f32;
                lado[0] = (10_000.0 * (TAU * 440.0 * t).sin()) as i16;
            }
            let mut carga = [0u8; MAX_CARGA];
            let n = codificador.codificar_en(&pcm, &mut carga).unwrap();
            let trama = Trama { seq, carga: carga[..n].to_vec() };
            cerrojo(&mezcla.colchon_musica).meter(trama, Duration::from_millis(u64::from(seq) * 10));
        }
        mezcla
    }

    /// Lo que sale en 50 ms: la energía de cada lado.
    fn oir(reproductor: &mut ReproductorMusica) -> [f32; 2] {
        let mut energia = [0.0f32; 2];
        for _ in 0..5 {
            let mut bloque = [1.0f32; MUESTRAS_MUSICA];
            reproductor.llenar(&mut bloque);
            for par in bloque.chunks(2) {
                energia[0] += par[0] * par[0];
                energia[1] += par[1] * par[1];
            }
        }
        energia
    }

    #[test]
    fn cada_lado_suena_lo_suyo_y_a_volumen_cero_calla() {
        let mezcla = con_tono();
        let mut reproductor = ReproductorMusica::nuevo(mezcla.clone(), FRECUENCIA).unwrap();
        let [izquierda, derecha] = oir(&mut reproductor);
        assert!(izquierda > 10.0 && izquierda > 100.0 * derecha, "{izquierda} {derecha}");
        // Las ondas que se dibujan salen de lo que llega.
        assert!(mezcla.onda_pc().0.iter().any(|banda| *banda > 0.0));
        mezcla.fijar_volumen_musica(0);
        assert_eq!(oir(&mut reproductor), [0.0, 0.0]);
        mezcla.fijar_volumen_musica(80);
        assert!(oir(&mut reproductor)[0] > 10.0);
    }

    #[test]
    fn lo_elegido_vuelve_y_un_archivo_danado_da_lo_de_fabrica() {
        let carpeta = std::env::temp_dir().join(format!("rustwaves-musica-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let fabrica = Ajustes { volumen: 80, salida: None };
        assert_eq!(cargar(&carpeta), fabrica, "sin archivo");
        let audifonos = Ajustes { volumen: 35, salida: Some("Audífonos (USB)".into()) };
        for elegido in [audifonos, Ajustes { volumen: 0, salida: None }] {
            guardar(&carpeta, &elegido).unwrap();
            assert_eq!(cargar(&carpeta), elegido);
        }
        for roto in [&b""[..], b"101\n\n", b"alto\nx\n", b"50\nx\nsobra\n", b"\xff\xfe"] {
            std::fs::write(carpeta.join(ARCHIVO), roto).unwrap();
            assert_eq!(cargar(&carpeta), fabrica, "{roto:?}");
        }
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
