//! Secuencias de pasos para las pruebas: cada paso es una palabra, y quien las
//! corre comprueba lo que tiene que cumplirse tras cada una. Aquí se eligen al
//! azar, siempre las mismas, y de cada cosa que se incumple sale la secuencia
//! más corta que lo enseña.

use std::collections::BTreeMap;

/// Lo que se incumplió. Siempre el mismo texto para la misma cosa.
pub type Mal = &'static str;

/// Un azar que da siempre lo mismo (SplitMix64).
struct Azar(u64);

impl Azar {
    fn menor_que(&mut self, tope: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % tope as u64) as usize
    }
}

/// Corre las escritas, una por línea, y después `al_azar` de 3 a 25 pasos.
pub fn probar<'a>(pasos: &[&'a str], escritas: &'a str, al_azar: usize, mut correr: impl FnMut(&[&str]) -> Result<(), Mal>) {
    let mut azar = Azar(20_261_228);
    let escritas = escritas.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|s| !s.is_empty());
    let hechas = (0..al_azar).map(|_| {
        let largo = 3 + azar.menor_que(23);
        (0..largo).map(|_| pasos[azar.menor_que(pasos.len())]).collect()
    });
    let mut males = BTreeMap::<Mal, (usize, Vec<&str>)>::new();
    for secuencia in escritas.chain(hechas) {
        assert!(secuencia.iter().all(|p| pasos.contains(p)), "un paso que no existe: {}", secuencia.join(" "));
        if let Err(mal) = correr(&secuencia) {
            let veces = males.entry(mal).or_insert_with(|| (0, achicar(secuencia, mal, &mut correr)));
            veces.0 += 1;
        }
    }
    let dichos: Vec<_> = males.iter().map(|(mal, (n, s))| format!("{mal} ({n} veces): {}", s.join(" "))).collect();
    assert!(dichos.is_empty(), "\n{}", dichos.join("\n"));
}

/// Quita pasos mientras se siga incumpliendo lo mismo.
fn achicar(mut s: Vec<&str>, mal: Mal, mut correr: impl FnMut(&[&str]) -> Result<(), Mal>) -> Vec<&str> {
    let mut i = 0;
    while i < s.len() {
        let mut sin = s.clone();
        sin.remove(i);
        if correr(&sin) == Err(mal) {
            (s, i) = (sin, 0);
        } else {
            i += 1;
        }
    }
    s
}
