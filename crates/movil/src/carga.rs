//! Lo que se deduce de los aparatos del celular: cuánto le falta al reloj para
//! llenarse, que nadie lo dice, y el estuche que cuentan los audífonos de Samsung.

use enlace::aparatos::MAX_FALTA;

/// El tiempo se dice en saltos de estos minutos: es una estimación.
const SALTO: u64 = 5;
const MINUTO_MS: u64 = 60_000;
/// Cuántas veces lo que tarda una subida se espera a la siguiente.
const PACIENCIA: u64 = 3;

/// Los minutos que faltan para llenarse; 0, no se sabe. Las lecturas van desde
/// que se vio cargando: cuándo, en ms, y la carga.
pub fn falta_de_carga(tiempos: &[i64], cargas: &[i32], ahora: i64) -> i32 {
    estimar(tiempos, cargas, ahora).unwrap_or(0)
}

fn estimar(tiempos: &[i64], cargas: &[i32], ahora: i64) -> Option<i32> {
    if tiempos.len() != cargas.len() {
        return None;
    }
    // Cuándo llegó a cada carga. Si baja, se empieza de nuevo.
    let mut llegadas: Vec<(u64, u64)> = Vec::new();
    let mut antes = 0;
    for (&tiempo, &carga) in tiempos.iter().zip(cargas) {
        let (tiempo, carga) = (u64::try_from(tiempo).ok()?, u64::try_from(carga).ok()?);
        if tiempo < antes || carga > 100 {
            return None;
        }
        antes = tiempo;
        let ultima = llegadas.last().map(|&(_, ultima)| ultima);
        if ultima.is_some_and(|ultima| carga < ultima) {
            llegadas.clear();
        }
        if ultima != Some(carga) {
            llegadas.push((tiempo, carga));
        }
    }
    // La primera es de cuando empezó: lo que tardó hasta la siguiente iba a medias.
    let [_, .., (t0, c0), (t1, c1), (t2, c2)] = llegadas[..] else {
        return None;
    };
    let ahora = u64::try_from(ahora).ok().filter(|ahora| *ahora >= antes)?;
    if ahora - t2 >= (t1 - t0).max(t2 - t1).saturating_mul(PACIENCIA) {
        return None;
    }
    // Si subió varios puntos de una vez, se reparte.
    let por_punto = (t1 - t0).div_ceil(c1 - c0).max((t2 - t1).div_ceil(c2 - c1));
    let minutos = por_punto.saturating_mul(100 - c2).div_ceil(SALTO * MINUTO_MS) * SALTO;
    (minutos <= u64::from(MAX_FALTA)).then_some(minutos as i32)
}

/// La carga del estuche, en las piezas del aviso de Samsung.
const ESTUCHE: u16 = 0x020a;
/// Si el estuche carga.
const ESTUCHE_CARGA: u16 = 0x022a;

/// El estuche de unos audífonos de Samsung: -1, el aviso no lo trae; -2, lo trae
/// y no se sabe; si no, la carga en los bits 0-7 y, en el 8, si está cargando. Son
/// piezas seguidas: número (el byte menor primero), largo y valor. Una cortada no
/// cuenta.
pub fn estuche_de_samsung(datos: &[u8]) -> i32 {
    let (mut carga, mut cargando) = (-1, false);
    let mut resto = datos;
    while let &[n0, n1, largo, ref mas @ ..] = resto {
        let Some((valor, sigue)) = mas.split_at_checked(usize::from(largo)) else {
            break;
        };
        match u16::from_le_bytes([n0, n1]) {
            ESTUCHE => carga = if let &[c @ 0..=100] = valor { i32::from(c) } else { -2 },
            ESTUCHE_CARGA => cargando = valor == [1],
            _ => {}
        }
        resto = sigue;
    }
    if carga < 0 { carga } else { carga | i32::from(cargando) << 8 }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un Galaxy Fit3 de verdad: a los cuántos segundos llegó a cada carga.
    const FIT3: [(i64, i32); 20] = [
        (0, 78),
        (38, 79),
        (75, 80),
        (113, 81),
        (150, 82),
        (189, 83),
        (227, 84),
        (303, 85),
        (378, 86),
        (453, 87),
        (529, 88),
        (605, 89),
        (680, 90),
        (755, 91),
        (831, 92),
        (906, 93),
        (982, 94),
        (1058, 95),
        (1133, 96),
        (1209, 97),
    ];

    /// Con las lecturas y el ahora en segundos.
    fn falta(lecturas: &[(i64, i32)], ahora: i64) -> i32 {
        let tiempos: Vec<i64> = lecturas.iter().map(|(t, _)| t * 1000).collect();
        let cargas: Vec<i32> = lecturas.iter().map(|(_, c)| *c).collect();
        falta_de_carga(&tiempos, &cargas, ahora * 1000)
    }

    #[test]
    fn el_tiempo_del_reloj_sale_de_sus_dos_ultimas_subidas_enteras() {
        // Lo que se dice al llegar a cada carga.
        let dicho: Vec<i32> = (1..=FIT3.len()).map(|n| falta(&FIT3[..n], FIT3[n - 1].0)).collect();
        assert_eq!(dicho, [0, 0, 0, 15, 15, 15, 15, 20, 20, 20, 20, 15, 15, 15, 15, 10, 10, 10, 10, 5]);
        // La primera subida, que iba a medias, no cuenta aunque sea la más lenta.
        assert_eq!(falta(&[(0, 50), (600, 51), (660, 52), (720, 53)], 720), 50);
        // De las dos últimas, la más lenta, esté donde esté.
        assert_eq!(falta(&[(0, 50), (10, 51), (130, 52), (190, 53)], 190), 95);
        assert_eq!(falta(&[(0, 50), (10, 51), (70, 52), (190, 53)], 190), 95);
        // Justo en un múltiplo no se redondea a más.
        assert_eq!(falta(&[(0, 87), (10, 88), (70, 89), (130, 90)], 130), 10);
        assert_eq!(falta(&[(0, 87), (10, 88), (70, 89), (131, 90)], 131), 15);
    }

    #[test]
    fn varios_puntos_de_una_vez_se_reparten() {
        // 5 minutos por cada 5 puntos: a uno por minuto.
        let de_a_cinco = [(0, 40), (100, 45), (400, 50), (700, 55)];
        assert_eq!(falta(&de_a_cinco, 700), 45);
        // Y la siguiente se espera lo que tardan los cinco, no uno.
        assert_eq!(falta(&de_a_cinco, 1_599), 45);
        assert_eq!(falta(&de_a_cinco, 1_600), 0);
    }

    #[test]
    fn si_deja_de_subir_no_hay_tiempo() {
        // La más lenta de las dos últimas tardó 76 s.
        assert_eq!((falta(&FIT3, 1209 + 227), falta(&FIT3, 1209 + 228)), (5, 0));
        // Repetir la misma carga no es subir.
        let repetida = [&FIT3[..], &[(1300, 97), (1400, 97)]].concat();
        assert_eq!((falta(&repetida, 1436), falta(&repetida, 1437)), (5, 0));
        // Si baja, lo anterior ya no vale.
        let baja = [&FIT3[..], &[(1250, 96), (1300, 97), (1376, 98)]].concat();
        assert_eq!(falta(&baja, 1376), 0);
        assert_eq!(falta(&[&baja[..], &[(1452, 99)]].concat(), 1452), 5);
    }

    #[test]
    fn sin_con_que_calcular_no_hay_tiempo() {
        assert_eq!(falta(&[], 0), 0);
        // Lleno, y más de un día.
        assert_eq!(falta(&[(0, 97), (60, 98), (120, 99), (180, 100)], 180), 0);
        assert_eq!(falta(&[(0, 1), (60, 2), (960, 3), (1860, 4)], 1860), 1440);
        assert_eq!(falta(&[(0, 1), (60, 2), (960, 3), (1861, 4)], 1861), 0);
        // Todo a la vez no dice cuánto tarda.
        assert_eq!(falta(&[(5, 50), (5, 51), (5, 52), (5, 53)], 5), 0);
        // Imposibles: de otro largo, hacia atrás, cargas que no existen y extremos.
        assert_eq!(falta_de_carga(&[0, 1, 2, 3], &[1, 2, 3], 3), 0);
        assert_eq!(falta(&FIT3, 1208), 0);
        assert_eq!(falta(&[(0, 50), (60, 51), (30, 52), (90, 53)], 90), 0);
        for mala in [-1, 101, i32::MIN, i32::MAX] {
            assert_eq!(falta(&[(0, 50), (60, 51), (120, 52), (180, mala)], 180), 0, "{mala}");
        }
        assert_eq!(falta_de_carga(&[i64::MIN, 0, 1, i64::MAX], &[1, 2, 3, 4], i64::MAX), 0);
        assert_eq!(falta_de_carga(&[0, 1, 2, i64::MAX], &[1, 2, 3, 4], i64::MAX), 0);
        assert_eq!(falta_de_carga(&[0, 1, 2, 3], &[1, 2, 3, 4], i64::MIN), 0);
    }

    fn de_hexadecimal(texto: &str) -> Vec<u8> {
        (0..texto.len()).step_by(2).map(|i| u8::from_str_radix(&texto[i..i + 2], 16).unwrap()).collect()
    }

    /// Avisos de unos Buds Core de verdad.
    #[test]
    fn el_estuche_sale_del_aviso_de_samsung() {
        let cargando = "08020164090201640302010106020101070201030a0201640202010128020100290201002a020101";
        let sin_saber = "08020164090201640302010106020101070201020a0201ff0202010128020100290201002a020100";
        let (cargando, sin_saber) = (de_hexadecimal(cargando), de_hexadecimal(sin_saber));
        assert_eq!(estuche_de_samsung(&cargando), 100 | 1 << 8);
        assert_eq!(estuche_de_samsung(&sin_saber), -2);
        assert_eq!(estuche_de_samsung(&de_hexadecimal("0c0201000d020100")), -1);

        // Cortado, vale lo que llegó entero: el estuche termina en el byte 24.
        for corto in 0..cargando.len() {
            let esperado = if corto < 24 { -1 } else { 100 };
            assert_eq!(estuche_de_samsung(&cargando[..corto]), esperado, "{corto}");
        }
        // Una carga imposible, de otro largo o vacía; y el orden no importa.
        assert_eq!(estuche_de_samsung(&[0x0a, 2, 1, 101]), -2);
        assert_eq!(estuche_de_samsung(&[0x0a, 2, 2, 50, 0]), -2);
        assert_eq!(estuche_de_samsung(&[0x0a, 2, 0]), -2);
        assert_eq!(estuche_de_samsung(&[0x2a, 2, 1, 1, 0x0a, 2, 1, 0]), 1 << 8);
        assert_eq!(estuche_de_samsung(&[0x2a, 2, 1, 1]), -1);
    }
}
