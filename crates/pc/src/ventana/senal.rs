//! Lo que se calcula de la voz para dibujarla, sin dibujar nada.

use std::f32::consts::{PI, TAU};

use audio::bandas::Bandas;

use crate::EN_PANTALLA;

/// Puntos de cada hilo.
pub const PUNTOS: usize = 40;
pub const BANDAS: usize = 32;
/// Muestras de la transformada.
const NF: usize = 2048;
pub const F0: f32 = 80.0;
pub const F1: f32 = 16_000.0;

pub fn acota(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// Decibelios respecto al máximo; nunca menos de −100.
pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-5).log10()
}

fn rms(tramo: &[f32]) -> f32 {
    (tramo.iter().map(|m| m * m).sum::<f32>() / tramo.len().max(1) as f32).sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reaccion {
    Suave,
    #[default]
    Normal,
    Viva,
}

impl Reaccion {
    /// Cuánto se acerca en cada cuadro al subir y al bajar.
    fn pasos(self) -> (f32, f32) {
        match self {
            Reaccion::Suave => (0.14, 0.035),
            Reaccion::Normal => (0.35, 0.08),
            Reaccion::Viva => (0.8, 0.22),
        }
    }
}

/// Desde qué lado se limpia la onda: el de quien cortó.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Desde {
    #[default]
    Celular,
    Pc,
    /// Nadie: se perdió la señal.
    Ambos,
}

impl Desde {
    /// El mismo lado en una línea que empieza en la PC.
    pub fn al_reves(self) -> Desde {
        match self {
            Desde::Celular => Desde::Pc,
            Desde::Pc => Desde::Celular,
            Desde::Ambos => Desde::Ambos,
        }
    }
}

/// Segundos que tarda la señal en llegar de un extremo al otro.
const LLEGADA: f32 = 0.45;
/// El respiro en negro entre la limpieza y la vuelta de la línea gris.
const PAUSA: f32 = 0.08;
/// Segundos que tarda en volver la línea gris.
const REGRESO: f32 = 0.5;
/// Lo que mide el borde suave del frente que llega.
const BORDE: f32 = 0.15;

fn suave(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// La onda que llega y se va: `p` va de 0 (onda entera) a 1 (limpia).
#[derive(Debug, Clone, Copy)]
pub struct Apagado {
    pub p: f32,
    /// Cuánto lleva recorrido la señal que llega.
    entra: f32,
    /// Segundos desde que quedó limpia.
    despues: f32,
}

impl Default for Apagado {
    fn default() -> Apagado {
        Apagado { p: 1.0, entra: 0.0, despues: PAUSA + REGRESO }
    }
}

impl Apagado {
    /// Como queda al rato: la onda entera o la línea sola.
    fn asentado(vivo: bool) -> Apagado {
        if vivo { Apagado { p: 0.0, entra: 1.0, despues: 0.0 } } else { Apagado::default() }
    }

    /// `dt` segundos después; `duracion` es lo que tarda en limpiarse.
    pub fn avanzar(&mut self, vivo: bool, dt: f32, duracion: f32) {
        if vivo {
            // Cada vez que vuelve, entra de nuevo desde el celular.
            if self.p > 0.0 {
                self.entra = 0.0;
            }
            (self.p, self.despues) = (0.0, 0.0);
            self.entra = acota(self.entra + dt / LLEGADA);
        } else {
            if self.p >= 1.0 {
                self.despues = (self.despues + dt).min(PAUSA + REGRESO);
            }
            self.p = acota(self.p + dt / duracion);
        }
    }

    /// Cuánto queda de la voz en conjunto.
    pub fn presente(&self) -> f32 {
        (1.0 - self.p) * (1.0 - self.p) * self.entra
    }

    /// Cuánto queda en el punto `x` (0 a la izquierda, 1 a la derecha).
    pub fn en_punto(&self, x: f32, desde: Desde) -> f32 {
        let llegado =
            if self.entra >= 1.0 { 1.0 } else { acota((suave(self.entra) * (1.0 + BORDE) - x) / BORDE) };
        if self.p <= 0.0 {
            return llegado;
        }
        let d = match desde {
            Desde::Celular => x,
            Desde::Pc => 1.0 - x,
            Desde::Ambos => x.min(1.0 - x) * 2.0,
        };
        acota((d - self.p * 1.35 + 0.35) / 0.35) * (1.0 - self.p * 0.5) * llegado
    }

    /// El punto de luz de la señal que llega: dónde va y cuánto brilla.
    pub fn llegada(&self) -> Option<(f32, f32)> {
        (self.p <= 0.0 && self.entra < 1.0).then(|| (suave(self.entra), 0.9 * (1.0 - self.entra * 0.5)))
    }

    /// Cuánto va de la vuelta de la línea gris, mientras vuelve.
    pub fn regreso(&self) -> Option<f32> {
        let t = (self.despues - PAUSA) / REGRESO;
        (self.p >= 1.0 && t > 0.0 && t < 1.0).then_some(t)
    }

    /// Los tramos de línea gris que se ven (0 a la izquierda, 1 a la derecha):
    /// nunca donde todavía hay señal. Un tramo sin largo no se dibuja.
    pub fn gris(&self, desde: Desde) -> [(f32, f32); 2] {
        const NADA: (f32, f32) = (0.0, 0.0);
        if self.p <= 0.0 {
            // Por delante de la señal que llega.
            return [(acota(suave(self.entra) * (1.0 + BORDE)), 1.0), NADA];
        }
        if self.p < 1.0 {
            return [NADA, NADA];
        }
        let e = suave(acota((self.despues - PAUSA) / REGRESO));
        match desde {
            _ if e >= 1.0 => [(0.0, 1.0), NADA],
            Desde::Celular => [(0.0, e), NADA],
            Desde::Pc => [(1.0 - e, 1.0), NADA],
            Desde::Ambos => [(0.0, e / 2.0), (1.0 - e / 2.0, 1.0)],
        }
    }

    /// Si la señal ya se fue y la línea terminó de volver.
    pub fn quieto(&self) -> bool {
        self.p >= 1.0 && self.despues >= PAUSA + REGRESO
    }
}

fn fft(re: &mut [f32; NF], im: &mut [f32; NF]) {
    let mut j = 0;
    for i in 1..NF {
        let mut bit = NF >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut largo = 2;
    while largo <= NF {
        let (wi, wr) = (-2.0 * PI / largo as f32).sin_cos();
        for i in (0..NF).step_by(largo) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..largo / 2 {
                let (a, b) = (i + k, i + k + largo / 2);
                let (xr, xi) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                (re[b], im[b]) = (re[a] - xr, im[a] - xi);
                re[a] += xr;
                im[a] += xi;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        largo <<= 1;
    }
}

/// Lo que se saca de las últimas muestras.
#[derive(Debug, Clone, Copy, Default)]
pub struct Medida {
    pub pico: f32,
    pub nivel: f32,
    /// Cuántos decibelios cambió, como mucho, entre tramos de 10 ms.
    pub cambio: f32,
    pub bandas: [f32; BANDAS],
    pub graves: f32,
    pub agudos: f32,
    /// Graves, medios y agudos, medidos como en el celular.
    pub tres: [f32; 3],
    /// Y a qué ritmo vibra cada una al dibujarla.
    pub ritmos: [f32; 3],
}

fn corte(banda: usize) -> f32 {
    F0 * (F1 / F0).powf(banda as f32 / BANDAS as f32)
}

pub fn analizar(onda: &[f32; EN_PANTALLA], frecuencia: u32) -> Medida {
    let n = EN_PANTALLA;
    let cuadro = (frecuencia as usize / 30).min(n);
    let diez = (frecuencia as usize / 100).min(n / 5);
    let ultimas = &onda[n - cuadro..];
    let pico = ultimas.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let tramo = |k: usize| db(rms(&onda[n - k * diez..n - (k - 1) * diez])).max(-60.0);
    let mut cambio = 0.0f32;
    let mut antes = tramo(4);
    for k in [3, 2, 1] {
        let ahora = tramo(k);
        if (ahora - antes).abs() > cambio.abs() {
            cambio = ahora - antes;
        }
        antes = ahora;
    }
    let mut re = [0.0; NF];
    let mut im = [0.0; NF];
    for (i, (destino, m)) in re.iter_mut().zip(&onda[n - NF..]).enumerate() {
        *destino = m * (0.5 - 0.5 * (2.0 * PI * i as f32 / (NF - 1) as f32).cos());
    }
    fft(&mut re, &mut im);
    let mut bandas = [0.0; BANDAS];
    let casilla = |f: f32| f * NF as f32 / frecuencia as f32;
    for (b, valor) in bandas.iter_mut().enumerate() {
        let desde = (casilla(corte(b)) as usize).min(NF / 2 - 1);
        let hasta = (casilla(corte(b + 1)).ceil() as usize).clamp(desde + 1, NF / 2);
        let mayor = (desde..hasta).fold(0.0f32, |m, i| m.max(re[i].hypot(im[i])));
        *valor = acota((db(mayor / (NF / 4) as f32) + 72.0) / 62.0);
    }
    let mayor = |a: f32, z: f32| (0..BANDAS).filter(|b| corte(*b) >= a && corte(*b) < z).fold(0.0f32, |m, b| m.max(bandas[b]));
    // Los filtros arrancan de cero en cada cuadro: en 2048 muestras ya asentaron.
    let mut separadas = Bandas::default();
    let tres = separadas.medir(onda[n - NF..].iter().copied());
    let ritmos = separadas.ritmos();
    Medida { pico, nivel: rms(ultimas), cambio, graves: mayor(F0, 300.0), agudos: mayor(3000.0, F1), bandas, tres, ritmos }
}

/// Muestras de cada cuerda por cuadro y en total: 36 cuadros, 1,2 segundos a 30.
const POR_CUADRO: usize = 16;
pub const CUERDA: usize = 36 * POR_CUADRO;

/// Lo que sonó en graves, medios y agudos. Cada banda es una cuerda: su origen
/// vibra con la altura que tiene y al ritmo de su tono, y la onda viaja hasta
/// el final de la línea. La voz y el sonido de la PC se dibujan con esto, igual
/// aquí y en el celular.
#[derive(Debug, Clone, Copy)]
pub struct Estela {
    puntos: [[f32; 3]; PUNTOS],
    escribir: usize,
    cuerdas: [[f32; CUERDA]; 3],
    fases: [f32; 3],
    cabeza: usize,
}

impl Default for Estela {
    // A mano: la biblioteca solo trae el valor inicial hasta 32 puntos.
    fn default() -> Estela {
        Estela { puntos: [[0.0; 3]; PUNTOS], escribir: 0, cuerdas: [[0.0; CUERDA]; 3], fases: [0.0; 3], cabeza: 0 }
    }
}

impl Estela {
    /// Un cuadro: la altura se acerca a `nueva` según la reacción y cada cuerda
    /// vibra `ritmos` veces por segundo.
    pub fn empujar(&mut self, nueva: [f32; 3], ritmos: [f32; 3], reaccion: Reaccion) {
        let (sube, baja) = reaccion.pasos();
        let antes = self.punto(PUNTOS - 1);
        let ahora: [f32; 3] = std::array::from_fn(|i| {
            let valor = antes[i] + (nueva[i] - antes[i]) * if nueva[i] > antes[i] { sube } else { baja };
            if valor < 0.002 { 0.0 } else { valor }
        });
        self.puntos[self.escribir] = ahora;
        self.escribir = (self.escribir + 1) % PUNTOS;
        for j in 1..=POR_CUADRO {
            let parte = j as f32 / POR_CUADRO as f32;
            for k in 0..3 {
                self.fases[k] = (self.fases[k] + TAU * ritmos[k] / (30 * POR_CUADRO) as f32) % TAU;
                let alto = antes[k] + (ahora[k] - antes[k]) * parte;
                self.cuerdas[k][self.cabeza] = alto * self.fases[k].sin();
            }
            self.cabeza = (self.cabeza + 1) % CUERDA;
        }
    }

    /// Las alturas del cuadro `i`; 0 es el más viejo.
    pub fn punto(&self, i: usize) -> [f32; 3] {
        self.puntos[(self.escribir + i) % PUNTOS]
    }

    /// Cuánto se aparta la cuerda de la banda `k` en `u` del camino, de −1 a 1:
    /// 0 es el origen (lo nuevo) y 1 el final.
    pub fn cuerda(&self, k: usize, u: f32) -> f32 {
        let i = (1.0 - acota(u)) * (CUERDA - 1) as f32;
        let antes = (i as usize).min(CUERDA - 2);
        let en = |i: usize| self.cuerdas[k][(self.cabeza + i) % CUERDA];
        en(antes) + (en(antes + 1) - en(antes)) * (i - antes as f32)
    }
}

/// Cada cuánto viaja la onda del sonido, en segundos: como la de la voz.
const VIAJE: f64 = 0.030;

/// Lo que se recuerda del sonido que va de un equipo al otro, para dibujar su
/// onda. Empieza donde suena: 0 es ese equipo y 1, el que lo oye.
#[derive(Default)]
pub struct Sonido {
    pub estela: Estela,
    pub apagado: Apagado,
    /// Desde qué punta se limpia: la de quien lo cortó.
    pub desde: Desde,
    /// Si lo que suena viene del celular.
    del_celular: bool,
    /// El último «Parar» de la PC cuando empezó a sonar: si al cortarse es otro,
    /// lo paró la PC.
    pub parar: u16,
    /// El cuadro en que se dibujó por última vez y a qué hora.
    visto: (u64, f64),
    empujada: f64,
}

impl Sonido {
    /// Si en el cuadro anterior ya se veía sonar en este mismo sentido.
    pub fn sigue(&self, cuadro: u64, del_celular: bool) -> bool {
        self.apagado.p <= 0.0 && cuadro <= self.visto.0 + 1 && self.del_celular == del_celular
    }

    /// El cuadro número `cuadro`, a la hora `t`. Devuelve si toca empujar la
    /// estela. Lo que cambió sin que se viera no se cuenta al volver.
    pub fn avanzar(&mut self, (cuadro, t): (u64, f64), suena: bool, del_celular: bool, corta: Desde, dura: f32) -> bool {
        let (antes, hora) = std::mem::replace(&mut self.visto, (cuadro, t));
        let otro = std::mem::replace(&mut self.del_celular, del_celular) != del_celular;
        if suena && (otro || self.apagado.p > 0.0) {
            self.estela = Estela::default();
        }
        if otro || cuadro > antes + 1 {
            self.apagado = Apagado::asentado(suena);
        } else {
            if !suena && self.apagado.p <= 0.0 {
                self.desde = corta;
            }
            self.apagado.avanzar(suena, (t - hora).clamp(0.0, 0.1) as f32, dura);
        }
        let toca = suena && t - self.empujada >= VIAJE;
        if toca {
            self.empujada = t;
        }
        toca
    }
}

impl Default for Voz {
    fn default() -> Voz {
        Voz {
            estela: Estela::default(),
            cuadro: 0,
            fuerza: 0.0,
            graves: 0.0,
            agudos: 0.0,
            bandas: [0.0; BANDAS],
            anillos: Vec::new(),
            ultimo_anillo: 0,
            medida: Medida::default(),
            apagado: Apagado::default(),
        }
    }
}

/// Lo que se recuerda entre cuadros para que la onda se mueva con suavidad.
pub struct Voz {
    /// Las bandas que dibujan los hilos.
    pub estela: Estela,
    pub cuadro: u32,
    pub fuerza: f32,
    pub graves: f32,
    pub agudos: f32,
    pub bandas: [f32; BANDAS],
    /// Ondas que salen del centro con cada golpe de voz (0 a 1).
    pub anillos: Vec<f32>,
    ultimo_anillo: u32,
    pub medida: Medida,
    pub apagado: Apagado,
}

impl Voz {
    /// Un cuadro. Sin voz (`nueva` es `None`) lo último queda quieto y solo se
    /// va apagando.
    pub fn avanzar(&mut self, nueva: Option<Medida>, reaccion: Reaccion, dt: f32, duracion: f32) {
        self.cuadro = self.cuadro.wrapping_add(1);
        self.anillos.iter_mut().for_each(|a| *a += 0.07);
        self.anillos.retain(|a| *a < 1.0);
        self.apagado.avanzar(nueva.is_some(), dt, duracion);
        let Some(m) = nueva else { return };
        let (sube, baja) = reaccion.pasos();
        let seguir = |antes: f32, meta: f32| antes + (meta - antes) * if meta > antes { sube } else { baja };
        let meta = acota((db(m.nivel) + 48.0) / 40.0);
        self.estela.empujar(m.tres, m.ritmos, reaccion);
        self.fuerza = seguir(self.fuerza, meta);
        self.graves = seguir(self.graves, m.graves * meta);
        self.agudos = seguir(self.agudos, m.agudos * meta);
        for (antes, meta) in self.bandas.iter_mut().zip(m.bandas) {
            *antes = seguir(*antes, meta);
        }
        if m.cambio > 14.0 && self.cuadro.wrapping_sub(self.ultimo_anillo) > 8 {
            self.anillos.push(0.0);
            self.ultimo_anillo = self.cuadro;
        }
        self.medida = m;
    }

    /// Si queda algo moviéndose en la pantalla.
    pub fn se_mueve(&self) -> bool {
        !self.apagado.quieto() || !self.anillos.is_empty()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tono(frecuencia: f32, amplitud: f32) -> [f32; EN_PANTALLA] {
        std::array::from_fn(|i| amplitud * (2.0 * PI * frecuencia * i as f32 / 48_000.0).sin())
    }

    #[test]
    fn un_tono_cae_en_su_banda() {
        let m = analizar(&tono(1000.0, 0.5), 48_000);
        let mayor = (0..BANDAS).max_by(|a, b| m.bandas[*a].total_cmp(&m.bandas[*b])).unwrap();
        assert!(corte(mayor) <= 1000.0 && 1000.0 < corte(mayor + 1), "banda {mayor}");
        assert!((db(m.pico) + 6.0).abs() < 0.1 && (db(m.nivel) + 9.0).abs() < 0.1, "{m:?}");
        assert!(m.cambio.abs() < 1.0);
    }

    /// Lo más que se aparta la cuerda de la banda `k` entre `de` y `hasta`.
    fn mayor(estela: &Estela, k: usize, de: f32, hasta: f32) -> f32 {
        (0..200).map(|i| estela.cuerda(k, de + (hasta - de) * i as f32 / 199.0).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn lo_nuevo_entra_por_el_origen_y_viaja() {
        let mut estela = Estela::default();
        for _ in 0..6 {
            estela.empujar([1.0, 0.0, 0.0], [10.0; 3], Reaccion::Viva);
        }
        // Recién dicho: solo junto al origen y solo en su banda.
        assert!(mayor(&estela, 0, 0.0, 0.1) > 0.7);
        assert!(mayor(&estela, 0, 0.5, 1.0) == 0.0 && mayor(&estela, 2, 0.0, 1.0) == 0.0);
        for _ in 0..18 {
            estela.empujar([0.0; 3], [10.0; 3], Reaccion::Viva);
        }
        // Después va por el medio y en el origen casi no queda.
        assert!(mayor(&estela, 0, 0.45, 0.65) > 0.5 && mayor(&estela, 0, 0.0, 0.1) < 0.05);
        // Sube según la reacción: la viva llega antes que la suave.
        let (mut viva, mut suave) = (Estela::default(), Estela::default());
        viva.empujar([1.0; 3], [10.0; 3], Reaccion::Viva);
        suave.empujar([1.0; 3], [10.0; 3], Reaccion::Suave);
        assert!(viva.punto(PUNTOS - 1)[1] > 3.0 * suave.punto(PUNTOS - 1)[1]);
    }

    #[test]
    fn un_tono_mas_agudo_junta_las_ondas() {
        let cruces = |ritmo: f32| {
            let mut estela = Estela::default();
            for _ in 0..PUNTOS {
                estela.empujar([1.0; 3], [ritmo; 3], Reaccion::Viva);
            }
            let lados: Vec<f32> = (0..2000).map(|i| estela.cuerda(1, i as f32 / 1999.0)).collect();
            lados.windows(2).filter(|p| p[0] * p[1] < 0.0).count()
        };
        let (grave, agudo) = (cruces(2.0), cruces(30.0));
        // La línea guarda algo más de un segundo: dos cruces por vaivén.
        assert!((3..=6).contains(&grave) && agudo >= 60, "{grave} {agudo}");
    }

    #[test]
    fn sin_sonido_la_cuerda_es_una_raya() {
        let mut estela = Estela::default();
        for _ in 0..PUNTOS {
            estela.empujar([0.0; 3], [12.0; 3], Reaccion::Viva);
        }
        assert!((0..3).all(|k| mayor(&estela, k, 0.0, 1.0) == 0.0));
    }

    #[test]
    fn los_graves_y_los_agudos_de_la_voz_se_distinguen() {
        for (hz, fuerte, flojo) in [(100.0, 0, 2), (8_000.0, 2, 0)] {
            let mut v = Voz::default();
            v.avanzar(Some(analizar(&tono(hz, 0.3), 48_000)), Reaccion::Viva, 0.033, 1.4);
            let ahora = v.estela.punto(PUNTOS - 1);
            assert!(ahora[fuerte] > 0.5 && ahora[flojo] < 0.15, "{hz}: {ahora:?}");
            assert!(v.medida.ritmos[fuerte] > 1.0, "{hz}: {:?}", v.medida.ritmos);
        }
    }

    #[test]
    fn el_silencio_no_dibuja() {
        let m = analizar(&[0.0; EN_PANTALLA], 48_000);
        assert_eq!((m.pico, m.graves, m.agudos, m.bandas), (0.0, 0.0, 0.0, [0.0; BANDAS]));
    }

    #[test]
    fn se_apaga_poco_a_poco_desde_quien_corto() {
        let mut a = Apagado::default();
        for _ in 0..20 {
            a.avanzar(true, 0.033, 1.4);
        }
        assert_eq!((a.presente(), a.en_punto(0.5, Desde::Celular)), (1.0, 1.0));
        a.avanzar(false, 0.7, 1.4);
        assert!((a.p - 0.5).abs() < 1e-3 && a.presente() > 0.0 && a.presente() < 1.0);
        // A medio camino el lado de quien cortó ya está limpio y el otro no.
        assert!(a.en_punto(0.05, Desde::Celular) == 0.0 && a.en_punto(0.95, Desde::Celular) > 0.4);
        assert!(a.en_punto(0.95, Desde::Pc) == 0.0 && a.en_punto(0.05, Desde::Pc) > 0.4);
        assert!(a.en_punto(0.02, Desde::Ambos) == 0.0 && a.en_punto(0.5, Desde::Ambos) > 0.4);
        a.avanzar(false, 0.8, 1.4);
        assert_eq!((a.p, a.presente(), a.en_punto(0.5, Desde::Ambos)), (1.0, 0.0, 0.0));
    }

    /// Lo que hay de señal y de línea gris no se pisa en ningún punto.
    fn no_se_pisan(a: &Apagado, desde: Desde) {
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let gris = a.gris(desde).iter().any(|&(de, hasta)| x > de + 1e-3 && x < hasta - 1e-3);
            assert!(!gris || a.en_punto(x, desde) == 0.0, "en {x} se ven las dos (p {})", a.p);
        }
    }

    #[test]
    fn la_linea_gris_espera_a_que_la_senal_se_vaya() {
        let mut a = Apagado::default();
        assert_eq!(a.gris(Desde::Celular), [(0.0, 1.0), (0.0, 0.0)]);
        for desde in [Desde::Celular, Desde::Pc, Desde::Ambos] {
            // Llega desde el celular: la línea queda solo por delante.
            a.avanzar(true, 0.1, 1.4);
            let (de, hasta) = a.gris(desde)[0];
            assert!(de > 0.0 && de < 1.0 && hasta == 1.0, "{de}");
            assert!(a.llegada().is_some() && a.en_punto(0.02, desde) == 1.0 && a.en_punto(0.98, desde) == 0.0);
            no_se_pisan(&a, desde);
            for _ in 0..20 {
                a.avanzar(true, 0.033, 1.4);
            }
            assert_eq!((a.presente(), a.en_punto(0.98, desde), a.llegada()), (1.0, 1.0, None));
            assert_eq!(a.gris(desde).map(|(de, hasta)| hasta > de), [false, false]);
            // Cortada: mientras quede algo naranja no hay línea.
            for _ in 0..42 {
                a.avanzar(false, 0.033, 1.4);
                assert!(a.p >= 1.0 || a.gris(desde).iter().all(|(de, hasta)| hasta <= de), "p {}", a.p);
            }
            a.avanzar(false, 0.1, 1.4);
            a.avanzar(false, 0.2, 1.4);
            assert!(a.p == 1.0 && a.regreso().is_some() && !a.quieto());
            let [uno, dos] = a.gris(desde);
            match desde {
                Desde::Celular => assert!(uno.0 == 0.0 && uno.1 > 0.0 && uno.1 < 1.0),
                Desde::Pc => assert!(uno.1 == 1.0 && uno.0 > 0.0 && uno.0 < 1.0),
                Desde::Ambos => assert!(uno.0 == 0.0 && dos.1 == 1.0 && uno.1 < 0.5 && dos.0 > 0.5),
            }
            no_se_pisan(&a, desde);
            a.avanzar(false, 0.6, 1.4);
            assert_eq!((a.gris(desde), a.regreso(), a.quieto()), ([(0.0, 1.0), (0.0, 0.0)], None, true));
        }
    }

    #[test]
    fn cortar_mientras_llega_no_deja_aparecer_lo_que_no_llego() {
        let mut a = Apagado::default();
        a.avanzar(true, 0.1, 1.4);
        a.avanzar(false, 0.1, 1.4);
        assert_eq!(a.en_punto(0.98, Desde::Celular), 0.0);
    }

    /// Un sonido que ya lleva un rato, en el cuadro 40.
    fn sonando(del_celular: bool) -> Sonido {
        let mut s = Sonido::default();
        for n in 0..=40 {
            if s.avanzar((n, n as f64 * 0.033), true, del_celular, Desde::Celular, 1.4) {
                s.estela.empujar([0.8; 3], [10.0; 3], Reaccion::Viva);
            }
        }
        s
    }

    #[test]
    fn el_sonido_cortado_se_limpia_desde_quien_lo_corto_y_no_desaparece_de_golpe() {
        for corta in [Desde::Celular, Desde::Pc, Desde::Ambos] {
            let mut s = sonando(true);
            assert_eq!((s.apagado.p, s.apagado.en_punto(0.5, s.desde)), (0.0, 1.0));
            let alto = mayor(&s.estela, 0, 0.0, 1.0);
            assert!(alto > 0.5);
            for n in 41..=62 {
                // Quién lo cortó se decide una vez, al cortarlo.
                let ahora = if n == 41 { corta } else { Desde::Ambos };
                assert!(!s.avanzar((n, n as f64 * 0.033), false, true, ahora, 1.4));
            }
            assert_eq!((s.desde, mayor(&s.estela, 0, 0.0, 1.0)), (corta, alto));
            let queda = |x: f32| s.apagado.en_punto(x, s.desde) > 0.0;
            let espera = match corta {
                Desde::Celular => (false, true),
                Desde::Pc => (true, false),
                Desde::Ambos => (false, false),
            };
            assert_eq!((queda(0.05), queda(0.95)), espera, "{corta:?}");
            for n in 63..=110 {
                s.avanzar((n, n as f64 * 0.033), false, true, corta, 1.4);
            }
            assert!(s.apagado.quieto());
        }
    }

    #[test]
    fn el_sonido_vuelve_a_entrar_sin_restos_del_anterior() {
        let mut s = sonando(false);
        for n in 41..=50 {
            s.avanzar((n, n as f64 * 0.033), false, false, Desde::Pc, 1.4);
        }
        s.avanzar((51, 1.7), true, false, Desde::Pc, 1.4);
        assert_eq!(mayor(&s.estela, 0, 0.0, 1.0), 0.0);
        assert!(s.apagado.en_punto(0.9, s.desde) == 0.0 && s.apagado.p == 0.0);
    }

    #[test]
    fn lo_que_se_corto_sin_verse_no_se_anima_al_volver() {
        // Se miraba otra página: hubo cuadros sin este dibujo.
        let mut s = sonando(true);
        s.avanzar((60, 2.0), false, true, Desde::Pc, 1.4);
        assert!(s.apagado.quieto());
        // Y mirar el otro sentido no es cortar nada.
        let mut s = sonando(true);
        s.avanzar((41, 1.36), false, false, Desde::Pc, 1.4);
        assert!(s.apagado.quieto());
    }

    #[test]
    fn sin_voz_la_onda_queda_quieta_y_termina() {
        let mut v = Voz::default();
        v.avanzar(Some(analizar(&tono(200.0, 0.8), 48_000)), Reaccion::Viva, 0.033, 1.4);
        let alto = v.estela.punto(PUNTOS - 1)[0];
        assert!(alto > 0.5 && v.se_mueve());
        // La limpieza y, después, la vuelta de la línea.
        for _ in 0..70 {
            v.avanzar(None, Reaccion::Viva, 0.033, 1.4);
        }
        assert_eq!(v.estela.punto(PUNTOS - 1)[0], alto);
        assert!(!v.se_mueve());
    }
}
