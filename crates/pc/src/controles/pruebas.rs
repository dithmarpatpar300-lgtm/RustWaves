use super::*;

#[test]
fn se_reconoce_a_rustwaves_por_su_archivo_y_no_por_lo_que_dice() {
    // Instalado, como lo nombra el menú Inicio; portable; y con otro nombre.
    for id in [
        r"{6D809377-6AF0-444B-8957-A3773F02200E}\RustWaves\rustwaves.exe",
        "rustwaves.exe",
        "RustWaves.EXE",
        r"D:\Descargas\RustWaves-portable-x64\rustwaves.exe",
        r"D:\Descargas\ondas.exe",
    ] {
        assert!(es_rustwaves(id, "ondas.exe"), "{id}");
    }
    // Los demás se cuentan, también uno que solo se le parezca.
    for id in ["Chrome", "foobar2000.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", r"C:\RustWaves\otro.exe", ""] {
        assert!(!es_rustwaves(id, "ondas.exe"), "{id}");
    }
    assert!(este_archivo().to_lowercase().ends_with(".exe"));
}

#[test]
fn cada_boton_pide_lo_suyo_y_los_demas_nada() {
    let pide = [
        (Boton::Play, Some(Toque::Seguir)),
        (Boton::Pause, Some(Toque::Pausar)),
        (Boton::Previous, Some(Toque::Anterior)),
        (Boton::Next, Some(Toque::Siguiente)),
        (Boton::Stop, None),
        (Boton::FastForward, None),
        (Boton::ChannelUp, None),
    ];
    for (boton, toque) in pide {
        assert_eq!(toque_de(boton), toque, "{boton:?}");
    }
}
