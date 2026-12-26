//! El dibujo del icono: una sola onda gruesa, que a 16 puntos aún se
//! distingue, y un punto cuando hay algo que decir.

use windows::Win32::UI::WindowsAndMessaging::{CreateIcon, HICON};

use crate::ventana::Estado;

/// La onda de la maqueta en su rejilla de 16: tres curvas seguidas.
const ONDA: [[(f32, f32); 4]; 3] = [
    [(1.2, 8.0), (3.6, 8.0), (4.0, 2.8), (6.0, 2.8)],
    [(6.0, 2.8), (8.0, 2.8), (8.8, 13.2), (11.0, 13.2)],
    [(11.0, 13.2), (13.2, 13.2), (13.0, 8.0), (14.8, 8.0)],
];
const GROSOR: f32 = 2.2;
const PUNTO: (f32, f32) = (12.5, 3.5);

const GRIS: [u8; 3] = [0x8c, 0x8c, 0x8c];
const NARANJA: [u8; 3] = [0xf7, 0x4c, 0x00];
/// Lo que separa el punto de la onda.
const HUECO: [u8; 3] = [0x1c, 0x1c, 0x1c];
const BLANCO: [u8; 3] = [0xff, 0xff, 0xff];
const AMARILLO: [u8; 3] = [0xff, 0xb3, 0x47];

/// Las muestras de cada lado de un punto, para que los bordes queden suaves.
const FINO: usize = 4;

/// El icono de `lado` puntos en RGBA, de arriba abajo.
pub fn puntos(lado: usize, estado: Estado) -> Vec<u8> {
    let curva: Vec<(f32, f32)> = ONDA.iter().flat_map(|c| (0..=16).map(|i| en_curva(c, i as f32 / 16.0))).collect();
    let punto = match estado {
        Estado::Habla => Some(BLANCO),
        Estado::Ojo => Some(AMARILLO),
        Estado::Nadie | Estado::Bien => None,
    };
    let onda = if estado == Estado::Nadie { GRIS } else { NARANJA };
    let color = |p: (f32, f32)| {
        let lejos = (p.0 - PUNTO.0).hypot(p.1 - PUNTO.1);
        match punto {
            Some(color) if lejos <= 2.5 => Some(color),
            Some(_) if lejos <= 3.5 => Some(HUECO),
            _ => curva.windows(2).any(|t| distancia(p, t[0], t[1]) <= GROSOR / 2.0).then_some(onda),
        }
    };
    let paso = 16.0 / (lado * FINO) as f32;
    let mut salida = Vec::with_capacity(lado * lado * 4);
    for i in 0..lado * lado {
        let (mut suma, mut dentro) = ([0u32; 3], 0u32);
        for n in 0..FINO * FINO {
            let x = (i % lado * FINO + n % FINO) as f32 + 0.5;
            let y = (i / lado * FINO + n / FINO) as f32 + 0.5;
            if let Some(c) = color((x * paso, y * paso)) {
                dentro += 1;
                (0..3).for_each(|k| suma[k] += u32::from(c[k]));
            }
        }
        // El color no se oscurece en los bordes: solo se hace transparente.
        salida.extend(suma.map(|s| (s / dentro.max(1)) as u8));
        salida.push((dentro * 255 / (FINO * FINO) as u32) as u8);
    }
    salida
}

fn en_curva(c: &[(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let pesos = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    c.iter().zip(pesos).fold((0.0, 0.0), |(x, y), (p, w)| (x + p.0 * w, y + p.1 * w))
}

/// De un punto al tramo de `a` a `b`.
pub(super) fn distancia(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo = dx * dx + dy * dy;
    let t = if largo > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / largo).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

/// El mismo dibujo como icono de Windows; lo destruye quien lo pide.
pub fn crear(lado: usize, estado: Estado) -> windows::core::Result<HICON> {
    de(lado, puntos(lado, estado))
}

/// El logo de la app, el mismo de la ventana; lo destruye quien lo pide.
pub fn logo() -> windows::core::Result<HICON> {
    de(64, include_bytes!("../../icono.rgba").to_vec())
}

fn de(lado: usize, mut colores: Vec<u8>) -> windows::core::Result<HICON> {
    // Windows los quiere en azul, verde, rojo.
    colores.chunks_mut(4).for_each(|p| p.swap(0, 2));
    // Sin recorte: de eso se encarga la transparencia. Cada fila, en pares de bytes.
    let recorte = vec![0u8; lado.div_ceil(16) * 2 * lado];
    // SAFETY: los dos mapas tienen los `lado`×`lado` puntos que se declaran, de
    // 1 y de 32 bits, y Windows los copia antes de volver.
    unsafe { CreateIcon(None, lado as i32, lado as i32, 1, 32, recorte.as_ptr(), colores.as_ptr()) }
}

#[cfg(test)]
mod pruebas {
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;

    use super::*;

    const TODOS: [Estado; 4] = [Estado::Nadie, Estado::Bien, Estado::Habla, Estado::Ojo];

    /// El punto del dibujo que cae en ese sitio de la rejilla de 16.
    fn en(puntos: &[u8], lado: usize, x: f32, y: f32) -> [u8; 4] {
        let i = |v: f32| (v * lado as f32 / 16.0) as usize;
        let n = (i(y) * lado + i(x)) * 4;
        puntos[n..n + 4].try_into().unwrap()
    }

    #[test]
    fn la_onda_pasa_por_el_centro_y_las_esquinas_quedan_vacias() {
        for lado in [16, 20, 24, 32] {
            for estado in TODOS {
                let p = puntos(lado, estado);
                assert_eq!(p.len(), lado * lado * 4);
                let onda = if estado == Estado::Nadie { GRIS } else { NARANJA };
                assert_eq!(en(&p, lado, 8.5, 8.2), [onda[0], onda[1], onda[2], 255], "{lado} {estado:?}");
                for (x, y) in [(0.0, 0.0), (0.0, 15.9), (15.9, 15.9)] {
                    assert_eq!(en(&p, lado, x, y)[3], 0, "{lado} {estado:?}");
                }
            }
        }
    }

    #[test]
    fn el_punto_solo_sale_si_hay_algo_que_decir() {
        for lado in [16, 20, 24, 32] {
            let punto = |estado| en(&puntos(lado, estado), lado, PUNTO.0, PUNTO.1);
            assert_eq!(punto(Estado::Habla), [255, 255, 255, 255]);
            assert_eq!(punto(Estado::Ojo), [0xff, 0xb3, 0x47, 255]);
            assert_eq!(punto(Estado::Bien)[3], 0);
            assert_eq!(punto(Estado::Nadie)[3], 0);
        }
    }

    #[test]
    fn windows_recibe_el_mismo_dibujo() {
        let icono = crear(16, Estado::Habla).expect("sin icono");
        // SAFETY: es un icono recién creado, y se destruye una vez.
        let leido = unsafe {
            let leido = crate::plataforma::puntos_del_icono(icono);
            let _ = DestroyIcon(icono);
            leido
        };
        let (lado, leido) = leido.expect("sin puntos");
        assert_eq!(lado, 16);
        for sitio in [(8.5, 8.2), PUNTO, (0.0, 0.0), (6.0, 2.8)] {
            assert_eq!(en(&leido, 16, sitio.0, sitio.1), en(&puntos(16, Estado::Habla), 16, sitio.0, sitio.1));
        }
    }
}
