//! Por qué se había ido la PC, dicho al volver. Solo lo que se sabe: si no hay con
//! qué afirmarlo, no se dice nada.

use crate::cliente::PcGuardada;

/// Lo que se puede añadir a un corte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nota {
    /// El wifi llegaba débil justo antes.
    Debil,
    /// Sigue en la misma dirección.
    Misma,
    /// Volvió por otra que ya se le conocía: ni una cosa ni la otra.
    Nada,
}

/// Los tiempos, en segundos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Nada,
    /// Aún no contó si durmió: hay que volver a preguntar.
    Espera,
    Mudada,
    /// Cuánto durmió.
    Dormida(u32),
    /// Cuánto lleva encendida.
    Reiniciada(u32),
    /// Cuánto duró.
    Corte(u32, Nota),
}

/// Lo que se vio del corte.
#[derive(Debug, Clone, Copy)]
pub struct Corte {
    /// Cuánto hace que empezó.
    pub hace_ms: i64,
    /// Había conexión, no se despidió la PC y se vio el momento en que volvió.
    pub medido: bool,
    /// El wifi llegaba débil al empezar.
    pub debil: bool,
}

/// Lo que cuenta la PC de sí, en segundos.
#[derive(Debug, Clone, Copy)]
pub struct DePc {
    pub encendida: u32,
    /// Cuánto duró su última suspensión y hace cuánto despertó.
    pub durmio: Option<(u32, u32)>,
}

/// Lo que se espera a que la PC cuente si durmió: una de antes no lo hace nunca.
const ESPERA_MS: i64 = 1_500;

/// `antes`: la PC como estaba guardada la última vez que se estuvo con ella.
/// `corte`: `None` si no se vio ninguno. `volvio_ms`: hace cuánto que volvió.
pub fn por_que(
    antes: Option<&PcGuardada>,
    ahora: &PcGuardada,
    corte: Option<Corte>,
    de_pc: Option<DePc>,
    volvio_ms: i64,
) -> Motivo {
    let antes = antes.filter(|pc| pc.huella == ahora.huella);
    let ip = ahora.direcciones()[0].ip();
    // Una que ya se le conocía (cable y wifi de la misma PC) no es un cambio.
    if antes.is_some_and(|pc| pc.direcciones().iter().all(|d| d.ip() != ip)) {
        return Motivo::Mudada;
    }
    let Some(corte) = corte else { return Motivo::Nada };
    match de_pc {
        None if volvio_ms < ESPERA_MS => return Motivo::Espera,
        Some(DePc { durmio: Some((duro, hace)), .. }) if i64::from(hace) * 1_000 < corte.hace_ms => {
            return Motivo::Dormida(duro);
        }
        Some(DePc { encendida, .. }) if i64::from(encendida) * 1_000 < corte.hace_ms => {
            return Motivo::Reiniciada(encendida);
        }
        _ => {}
    }
    if !corte.medido {
        return Motivo::Nada;
    }
    let segundos = ((corte.hace_ms - volvio_ms) / 1_000).clamp(1, u32::MAX.into()) as u32;
    let nota = match antes {
        _ if corte.debil => Nota::Debil,
        Some(pc) if pc.direcciones()[0].ip() == ip => Nota::Misma,
        _ => Nota::Nada,
    };
    Motivo::Corte(segundos, nota)
}

/// Un tiempo como se dice: cuántos, y si son segundos (0), minutos (1) u horas (2).
fn en_palabras(segundos: u32) -> (u32, i64) {
    let redondo = |cada: u32| segundos.saturating_add(cada / 2) / cada;
    match segundos {
        0..=90 => (segundos, 0),
        _ if redondo(60) <= 90 => (redondo(60), 1),
        _ => (redondo(3_600), 2),
    }
}

/// [`por_que`] con lo de Kotlin. `antes` y `ahora`, lo guardado; `de_pc`, lo que da
/// [`de_pc`](crate::puerta::de_pc); `corte_ms`, -1 si no hubo. Devuelve en los bits
/// 0-7 0 nada, 1 esperar, 2 cambió de dirección, 3 dormía, 4 se reinició, 5 un corte,
/// 6 un corte y sigue en su dirección, 7 un corte con el wifi débil; en los 8-15, la
/// unidad del tiempo (0 segundos, 1 minutos, 2 horas); y desde el 16, cuántos.
pub fn en_numeros(
    antes: &str,
    ahora: &str,
    de_pc: &str,
    corte_ms: i64,
    medido: bool,
    debil: bool,
    volvio_ms: i64,
) -> i64 {
    let Ok(ahora) = PcGuardada::de_texto(ahora) else { return 0 };
    let antes = PcGuardada::de_texto(antes).ok();
    let corte = (corte_ms >= 0).then_some(Corte { hace_ms: corte_ms, medido, debil });
    let (cual, tiempo) = match por_que(antes.as_ref(), &ahora, corte, leer(de_pc), volvio_ms) {
        Motivo::Nada => (0, 0),
        Motivo::Espera => (1, 0),
        Motivo::Mudada => (2, 0),
        Motivo::Dormida(s) => (3, s),
        Motivo::Reiniciada(s) => (4, s),
        Motivo::Corte(s, Nota::Nada) => (5, s),
        Motivo::Corte(s, Nota::Misma) => (6, s),
        Motivo::Corte(s, Nota::Debil) => (7, s),
    };
    let (cuantos, unidad) = en_palabras(tiempo);
    cual | unidad << 8 | i64::from(cuantos) << 16
}

/// «encendida duró hace»; los dos últimos, -1 si no durmió.
fn leer(texto: &str) -> Option<DePc> {
    let mut numeros = texto.split(' ');
    let encendida = numeros.next()?.parse().ok()?;
    let durmio = numeros.next()?.parse().ok().zip(numeros.next()?.parse().ok());
    Some(DePc { encendida, durmio })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enlace::identidad::Huella;

    const A: &str = "192.168.1.20:7000";
    const B: &str = "192.168.1.34:7000";
    const C: &str = "10.0.0.5:7000";
    const DESPIERTA: Option<DePc> = Some(DePc { encendida: 90_000, durmio: None });

    fn huella(n: u8) -> Huella {
        format!("{n:02x}").repeat(32).parse().unwrap()
    }

    fn pc(direcciones: &[&str]) -> PcGuardada {
        let huella = huella(1);
        let mut texto = format!("{huella} {}\n{huella}", direcciones[0]);
        direcciones[1..].iter().for_each(|d| texto.push_str(&format!(" {d}")));
        PcGuardada::de_texto(&texto).unwrap()
    }

    fn corte(segundos: i64) -> Option<Corte> {
        Some(Corte { hace_ms: segundos * 1_000, medido: true, debil: false })
    }

    /// Vuelve a la dirección de siempre.
    fn vuelve(corte: Option<Corte>, de_pc: Option<DePc>, volvio_ms: i64) -> Motivo {
        por_que(Some(&pc(&[A])), &pc(&[A]), corte, de_pc, volvio_ms)
    }

    #[test]
    fn cambiar_de_direccion_gana_y_no_espera_a_nada() {
        let durmio = Some(DePc { encendida: 9_000, durmio: Some((60, 2)) });
        for (corte, de_pc) in [(corte(70), durmio), (corte(70), None), (None, None), (None, durmio)] {
            assert_eq!(por_que(Some(&pc(&[A, C])), &pc(&[B, A, C]), corte, de_pc, 0), Motivo::Mudada);
        }
    }

    #[test]
    fn otra_direccion_que_ya_se_le_conocia_no_es_un_cambio() {
        let (antes, ahora) = (pc(&[A, B]), pc(&[B, A]));
        assert_eq!(por_que(Some(&antes), &ahora, None, DESPIERTA, 0), Motivo::Nada);
        // Tampoco es cierto que siga en la misma.
        assert_eq!(por_que(Some(&antes), &ahora, corte(12), DESPIERTA, 0), Motivo::Corte(12, Nota::Nada));
        // Solo cambió el puerto.
        assert_eq!(por_que(Some(&pc(&[A])), &pc(&["192.168.1.20:7001", A]), None, None, 0), Motivo::Nada);
    }

    #[test]
    fn de_otra_pc_o_sin_saber_la_de_antes_no_se_compara() {
        let mut otra = pc(&[B]);
        otra.huella = huella(2);
        assert_eq!(por_que(Some(&pc(&[A])), &otra, None, None, 9_000), Motivo::Nada);
        assert_eq!(por_que(None, &pc(&[B]), None, None, 9_000), Motivo::Nada);
        assert_eq!(por_que(None, &pc(&[B]), corte(12), DESPIERTA, 0), Motivo::Corte(12, Nota::Nada));
    }

    #[test]
    fn dormia_si_desperto_despues_de_empezar_el_corte() {
        let durmio = |hace| Some(DePc { encendida: 90_000, durmio: Some((840, hace)) });
        assert_eq!(vuelve(corte(850), durmio(3), 0), Motivo::Dormida(840));
        // Lo que durmió antes del corte no lo explica.
        assert_eq!(vuelve(corte(850), durmio(850), 0), Motivo::Corte(850, Nota::Misma));
        assert_eq!(vuelve(corte(12), durmio(600), 0), Motivo::Corte(12, Nota::Misma));
        // Y manda sobre el reinicio.
        let las_dos = Some(DePc { encendida: 100, durmio: Some((30, 5)) });
        assert_eq!(vuelve(corte(850), las_dos, 0), Motivo::Dormida(30));
    }

    #[test]
    fn se_reinicio_si_lleva_encendida_menos_que_el_corte() {
        let encendida = |encendida| Some(DePc { encendida, durmio: None });
        assert_eq!(vuelve(corte(300), encendida(120), 0), Motivo::Reiniciada(120));
        assert_eq!(vuelve(corte(300), encendida(300), 0), Motivo::Corte(300, Nota::Misma));
    }

    #[test]
    fn un_corte_que_no_se_midio_solo_dice_lo_que_cuenta_la_pc() {
        let sin_medir = |s| corte(s).map(|c| Corte { medido: false, debil: true, ..c });
        assert_eq!(vuelve(sin_medir(300), DESPIERTA, 9_000), Motivo::Nada);
        let encendida = Some(DePc { encendida: 120, durmio: None });
        assert_eq!(vuelve(sin_medir(300), encendida, 0), Motivo::Reiniciada(120));
        assert_eq!(vuelve(None, encendida, 9_000), Motivo::Nada);
    }

    #[test]
    fn espera_a_la_pc_un_segundo_y_medio_como_mucho() {
        assert_eq!(vuelve(corte(12), None, 0), Motivo::Espera);
        assert_eq!(vuelve(corte(12), None, 1_499), Motivo::Espera);
        // Lo esperado no cuenta como corte.
        assert_eq!(
            vuelve(Some(Corte { hace_ms: 13_500, medido: true, debil: false }), None, 1_500),
            Motivo::Corte(12, Nota::Misma)
        );
        // Sin corte no hay nada que esperar.
        assert_eq!(vuelve(None, None, 0), Motivo::Nada);
    }

    #[test]
    fn el_wifi_debil_solo_acompana_a_un_corte() {
        let debil = |s| corte(s).map(|c| Corte { debil: true, ..c });
        assert_eq!(vuelve(debil(12), DESPIERTA, 0), Motivo::Corte(12, Nota::Debil));
        assert_eq!(vuelve(debil(300), Some(DePc { encendida: 9, durmio: None }), 0), Motivo::Reiniciada(9));
    }

    #[test]
    fn un_corte_de_menos_de_un_segundo_no_es_de_cero() {
        let breve = Some(Corte { hace_ms: 400, medido: true, debil: false });
        assert_eq!(vuelve(breve, DESPIERTA, 0), Motivo::Corte(1, Nota::Misma));
    }

    #[test]
    fn segundos_hasta_90_minutos_hasta_90_y_luego_horas() {
        let casos = [(1, 1, 0), (90, 90, 0), (91, 2, 1), (840, 14, 1), (5_400, 90, 1), (5_430, 2, 2), (36_000, 10, 2)];
        for (segundos, cuantos, unidad) in casos {
            assert_eq!(en_palabras(segundos), (cuantos, unidad), "{segundos}");
        }
        assert_eq!(en_palabras(u32::MAX).1, 2);
    }

    #[test]
    fn los_numeros_que_ve_kotlin() {
        let (a, b) = (pc(&[A]).a_texto(), pc(&[B, A]).a_texto());
        assert_eq!(en_numeros(&a, &b, "", -1, false, false, 0), 2);
        assert_eq!(en_numeros(&a, &a, "", 5_000, true, false, 0), 1);
        assert_eq!(en_numeros(&a, &a, "90000 840 3", 900_000, true, false, 0), 3 | 1 << 8 | 14 << 16);
        assert_eq!(en_numeros(&a, &a, "120 -1 -1", 900_000, true, false, 0), 4 | 1 << 8 | 2 << 16);
        assert_eq!(en_numeros(&b, &a, "90000 -1 -1", 12_000, true, false, 0), 5 | 12 << 16);
        assert_eq!(en_numeros(&a, &a, "90000 -1 -1", 12_000, true, false, 0), 6 | 12 << 16);
        assert_eq!(en_numeros(&a, &a, "90000 -1 -1", 12_000, true, true, 0), 7 | 12 << 16);
        // Nada que comparar, o algo que no se entiende.
        assert_eq!(en_numeros("", &b, "x", -1, true, true, 0), 0);
        assert_eq!(en_numeros(&a, "", "", 5_000, true, true, 9_000), 0);
    }
}
