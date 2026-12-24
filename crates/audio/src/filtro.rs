//! El filtro de segundo orden con el que se corta y se separa el sonido.

use std::f32::consts::TAU;

use crate::FRECUENCIA;

const F: f32 = FRECUENCIA as f32;

/// Filtro de segundo orden. No reserva memoria.
#[derive(Clone, Copy)]
pub struct Filtro {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Filtro {
    /// Deja pasar lo de arriba (`altos`) o lo de abajo de `hz`.
    pub fn nuevo(hz: f32, altos: bool, q: f32) -> Filtro {
        let (sen, cos) = (TAU * hz / F).sin_cos();
        let alfa = sen / (2.0 * q);
        let a0 = 1.0 + alfa;
        let (borde, medio) =
            if altos { ((1.0 + cos) / 2.0, -(1.0 + cos)) } else { ((1.0 - cos) / 2.0, 1.0 - cos) };
        Filtro { b: [borde / a0, medio / a0, borde / a0], a: [-2.0 * cos / a0, (1.0 - alfa) / a0], z: [0.0; 2] }
    }

    /// Quita solo una franja estrecha alrededor de `hz`.
    pub fn muesca(hz: f32) -> Filtro {
        let (sen, cos) = (TAU * hz / F).sin_cos();
        let alfa = sen / 60.0;
        let a0 = 1.0 + alfa;
        let medio = -2.0 * cos / a0;
        Filtro { b: [1.0 / a0, medio, 1.0 / a0], a: [medio, (1.0 - alfa) / a0], z: [0.0; 2] }
    }

    pub fn pasar(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// Los restos diminutos hacen lentísimas las cuentas.
    pub fn asentar(&mut self) {
        for z in &mut self.z {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
    }
}
