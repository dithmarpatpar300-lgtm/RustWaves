//! Cuándo se busca y qué se avisa con lo leído.

use novedad::{Aviso, Fallo, Memoria, Novedad, Version, decidir};

fn v(texto: &str) -> Version {
    texto.parse().unwrap()
}

fn anunciada(version: &str) -> Result<Novedad, Fallo> {
    Ok(Novedad {
        version: v(version),
        fecha: "2027-01-20".into(),
        android: 6,
        notas_es: Vec::new(),
        notas_en: Vec::new(),
        archivos: Vec::new(),
    })
}

const DIA: u64 = 24 * 60 * 60;

#[test]
fn se_busca_una_vez_al_dia_y_un_reloj_mal_puesto_no_la_traba() {
    let mut memoria = Memoria::default();
    assert!(memoria.toca(1_000_000), "nunca se ha buscado");
    memoria.intento = 1_000_000;
    assert!(!memoria.toca(1_000_000 + DIA - 1));
    assert!(memoria.toca(1_000_000 + DIA));
    assert!(memoria.toca(999), "el intento quedó en el futuro");
    memoria.buscar_sola = false;
    assert!(!memoria.toca(1_000_000 + 9 * DIA));
}

#[test]
fn solo_se_ofrece_lo_mas_nuevo_y_nunca_se_vuelve_atras() {
    let mut memoria = Memoria::default();
    let instalada = v("0.4.1");
    assert_eq!(decidir(&mut memoria, anunciada("0.4.1"), instalada), Aviso::AlDia);
    // Más vieja que la instalada, sin haber visto nada más: no hay nada que hacer.
    assert_eq!(decidir(&mut memoria, anunciada("0.4.0"), instalada), Aviso::AlDia);
    let hay = Aviso::Hay { novedad: anunciada("0.5.0").unwrap(), omitida: false };
    assert_eq!(decidir(&mut memoria, anunciada("0.5.0"), instalada), hay);
    assert_eq!(memoria.vista, v("0.5.0"));
    // Quien ofrece después una anterior a la ya vista no es de fiar.
    assert_eq!(decidir(&mut memoria, anunciada("0.4.2"), instalada), Aviso::NoValida);
    memoria.omitida = Some(v("0.5.0"));
    let omitida = Aviso::Hay { novedad: anunciada("0.5.0").unwrap(), omitida: true };
    assert_eq!(decidir(&mut memoria, anunciada("0.5.0"), instalada), omitida);
    // Instalada ya esa, al día.
    assert_eq!(decidir(&mut memoria, anunciada("0.5.0"), v("0.5.0")), Aviso::AlDia);
}

#[test]
fn lo_que_no_se_puede_creer_no_cambia_lo_recordado() {
    let mut memoria = Memoria { vista: v("0.5.0"), ..Memoria::default() };
    let antes = memoria;
    for fallo in [Fallo::Firma, Fallo::Formato, Fallo::Grande] {
        assert_eq!(decidir(&mut memoria, Err(fallo), v("0.4.1")), Aviso::NoValida);
    }
    assert_eq!(decidir(&mut memoria, Err(Fallo::FormatoNuevo), v("0.4.1")), Aviso::VerPagina);
    assert_eq!(memoria, antes);
}

#[test]
fn el_punto_es_por_una_nueva_sin_omitir() {
    let instalada = v("0.4.1");
    let mut memoria = Memoria::default();
    assert_eq!(memoria.nueva(instalada), None);
    memoria.vista = v("0.5.0");
    assert_eq!(memoria.nueva(instalada), Some(v("0.5.0")));
    assert_eq!(memoria.nueva(v("0.5.0")), None);
    memoria.omitir();
    assert_eq!((memoria.omitida, memoria.nueva(instalada)), (Some(v("0.5.0")), None));
    // Otra posterior vuelve a avisar.
    memoria.vista = v("0.6.0");
    assert_eq!(memoria.nueva(instalada), Some(v("0.6.0")));
}

#[test]
fn lo_guardado_vuelve_igual_y_lo_roto_no_estorba() {
    let memoria = Memoria { buscar_sola: false, ultima: 5, intento: 7, vista: v("0.5.0"), omitida: Some(v("0.5.0")) };
    assert_eq!(Memoria::de_texto(&memoria.a_texto()), memoria);
    assert_eq!(Memoria::de_texto(""), Memoria::default());
    assert!(Memoria::default().buscar_sola);
    let roto = "ultima mucho\nvista 9\nomitida\nbuscar_sola quizá\nalgo nuevo\nintento 3\n";
    assert_eq!(Memoria::de_texto(roto), Memoria { intento: 3, ..Memoria::default() });
}
