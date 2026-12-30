//! Qué clase de archivo es, por el final de su nombre ya limpio y según quién lo recibe.
//!
//! El contenido no se mira: Windows y Android abren por el nombre. Lo que no
//! está en ninguna lista es [`Tipo::Desconocido`], con la pregunta fuerte.

use crate::nombre::final_de;

/// El equipo que recibe, que es quien podría abrirlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Donde {
    Windows,
    Linux,
    Android,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    NoPasa(PorQue),
    /// Se ejecuta, o abre algo que se ejecuta, en quien lo recibe.
    Programa,
    /// Una app, en el celular.
    App,
    /// Un programa que aquí no se ejecuta.
    DeOtroSistema,
    /// Un documento que puede traer macros.
    Macros,
    Comprimido,
    Foto,
    Video,
    Musica,
    Pdf,
    Documento,
    Desconocido,
}

/// Por qué no se envía ni se recibe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorQue {
    AccesoDirecto,
    /// Un `.url`: se puede enviar su dirección ([`crate::direccion::de_url`]).
    EsEnlace,
    EsteTipo,
}

// Los finales, en minúsculas y separados por un espacio.
const ACCESOS: &str = "lnk desktop";
const ENLACES: &str = "url website";
/// Windows los lee con solo mirar la carpeta, y así ya se filtraron claves.
const NO_PASAN: &str = "scf library-ms search-ms searchconnector-ms theme";
/// Los que Windows obedece por su nombre entero.
const NOMBRES_QUE_NO_PASAN: [&str; 2] = ["desktop.ini", "autorun.inf"];
const DE_WINDOWS: &str = "exe com scr pif cpl msi msix msixbundle appx appxbundle appinstaller msp mst msu application \
    appref-ms gadget dll ocx sys drv \
    bat cmd ps1 psm1 psd1 ps1xml ps2 ps2xml psc1 psc2 pssc cdxml msh vbs vbe vb js jse wsf wsh wsc ws sct hta reg inf msc \
    py pyc pyw pyz pyzw pl rb sh ksh csh jar jnlp \
    chm hlp settingcontent-ms diagcab cab iso img vhd vhdx xll wll xla xlam ppa ppam ade adp mda mdb mde accda accdb accde \
    udl shb shs xbap vsix osd grp printerexport webpnp themepack deskthemepack rdp slk iqy mht mhtml crt cer der job";
/// Además de los de Windows, que en Linux también se ejecutan algunos.
const DE_LINUX: &str = "appimage deb rpm run flatpak flatpakref flatpakrepo snap bash zsh out bin so ko";
const DE_ANDROID: &str = "apk apks apkm xapk aab";
/// Los de Office viejos no dicen en el nombre si las traen.
const CON_MACROS: &str = "docm dotm xlsm xltm xlsb pptm potm ppsm sldm doc dot xls xlt ppt pot pps";
const COMPRIMIDOS: &str = "zip 7z rar tar gz tgz bz2 tbz xz txz zst lz4 lzh arj";
const FOTOS: &str = "jpg jpeg png gif webp bmp heic heif avif tif tiff dng";
const VIDEOS: &str = "mp4 m4v mov mkv webm avi 3gp mpg mpeg";
const MUSICA: &str = "mp3 m4a aac ogg oga opus flac wav wma mid midi";
const DOCUMENTOS: &str = "txt md csv tsv json xml log srt vtt docx dotx xlsx xltx pptx potx ppsx rtf odt ods odp epub \
    html htm svg eml ics vcf gpx";

impl Tipo {
    /// Lleva la pregunta fuerte.
    pub fn fuerte(self) -> bool {
        matches!(self, Tipo::Programa | Tipo::App | Tipo::Desconocido)
    }

    /// Se puede enviar y recibir, si la persona acepta.
    pub fn pasa(self) -> bool {
        !matches!(self, Tipo::NoPasa(_))
    }

    /// Lleva «Copiar» al llegar a la PC. La lista de los que sí: uno nuevo nace sin él.
    pub fn se_copia(self) -> bool {
        matches!(self, Tipo::Foto | Tipo::Video | Tipo::Musica | Tipo::Pdf | Tipo::Documento)
    }
}

/// El tipo de un nombre ya pasado por [`crate::nombre::limpio`].
pub fn tipo(nombre: &str, recibe: Donde) -> Tipo {
    let Some(tras) = final_de(nombre).map(str::to_ascii_lowercase) else { return Tipo::Desconocido };
    let en = |lista: &str| lista.split(' ').any(|e| e == tras);
    // En orden: gana la primera.
    if en(ACCESOS) {
        Tipo::NoPasa(PorQue::AccesoDirecto)
    } else if en(ENLACES) {
        Tipo::NoPasa(PorQue::EsEnlace)
    } else if en(NO_PASAN) || NOMBRES_QUE_NO_PASAN.iter().any(|n| n.eq_ignore_ascii_case(nombre)) {
        Tipo::NoPasa(PorQue::EsteTipo)
    } else if en(DE_WINDOWS) && recibe != Donde::Android || en(DE_LINUX) && recibe == Donde::Linux {
        Tipo::Programa
    } else if en(DE_ANDROID) && recibe == Donde::Android {
        Tipo::App
    } else if en(DE_WINDOWS) || en(DE_LINUX) || en(DE_ANDROID) {
        Tipo::DeOtroSistema
    } else if en(CON_MACROS) {
        Tipo::Macros
    } else if en(COMPRIMIDOS) {
        Tipo::Comprimido
    } else if en(FOTOS) {
        Tipo::Foto
    } else if en(VIDEOS) {
        Tipo::Video
    } else if en(MUSICA) {
        Tipo::Musica
    } else if tras == "pdf" {
        Tipo::Pdf
    } else if en(DOCUMENTOS) {
        Tipo::Documento
    } else {
        Tipo::Desconocido
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::nombre::{MAX_NOMBRE_ARCHIVO, limpio};

    const ACCESO: Tipo = Tipo::NoPasa(PorQue::AccesoDirecto);
    const ENLACE: Tipo = Tipo::NoPasa(PorQue::EsEnlace);
    const ESTE: Tipo = Tipo::NoPasa(PorQue::EsteTipo);

    fn en(entra: &str, recibe: Donde) -> Tipo {
        tipo(&limpio(entra, MAX_NOMBRE_ARCHIVO), recibe)
    }

    /// Los casos 1 a 28 del estudio de seguridad, §10, tal como llegan.
    #[test]
    fn el_tipo_sale_del_nombre_limpio() {
        let espacios = format!("foto.jpg{}.exe", " ".repeat(100));
        let largo = format!("{}.pdf", "ñ".repeat(300));
        for (entra, sale) in [
            ("Playa.jpg", Tipo::Foto),
            ("foto.jpg.exe", Tipo::Programa),
            (&espacios, Tipo::Programa),
            ("fotogpj\u{202E}.exe", Tipo::Programa),
            ("foto.e\u{200B}xe", Tipo::Programa),
            (r"..\..\Startup\x.exe", Tipo::Programa),
            ("../../.bashrc", Tipo::Desconocido),
            ("C:malo.bat", Tipo::Programa),
            ("nota.txt:malo.exe", Tipo::Programa),
            ("malo.exe::$DATA", Tipo::Desconocido),
            ("malo.exe. . ", Tipo::Programa),
            ("NUL.txt", Tipo::Documento),
            ("com¹.pdf", Tipo::Pdf),
            ("AUX .txt", Tipo::Documento),
            ("Consejos.pdf", Tipo::Pdf),
            (".nomedia", Tipo::Desconocido),
            ("desktop.ini.", ESTE),
            ("Informe.LNK", ACCESO),
            ("tema.theme", ESTE),
            ("foto.ехе", Tipo::Desconocido),
            ("pago\u{2024}exe", Tipo::Desconocido),
            ("LEEME", Tipo::Desconocido),
            ("", Tipo::Desconocido),
            ("..", Tipo::Desconocido),
            ("///", Tipo::Desconocido),
            ("\u{200B}", Tipo::Desconocido),
            (&largo, Tipo::Pdf),
            ("a\0b.txt", Tipo::Documento),
            ("juego.apk", Tipo::DeOtroSistema),
            ("Cuentas.xlsm", Tipo::Macros),
            ("Trabajo.tar.gz", Tipo::Comprimido),
            ("Playa (2).jpg", Tipo::Foto),
        ] {
            assert_eq!(en(entra, Donde::Windows), sale, "{entra:?}");
        }
    }

    #[test]
    fn un_programa_solo_lo_es_donde_se_ejecuta() {
        use Donde::*;
        for (entra, windows, linux, android) in [
            ("a.exe", Tipo::Programa, Tipo::Programa, Tipo::DeOtroSistema),
            ("a.MSIX", Tipo::Programa, Tipo::Programa, Tipo::DeOtroSistema),
            ("a.deb", Tipo::DeOtroSistema, Tipo::Programa, Tipo::DeOtroSistema),
            ("a.apk", Tipo::DeOtroSistema, Tipo::DeOtroSistema, Tipo::App),
            ("a.xapk", Tipo::DeOtroSistema, Tipo::DeOtroSistema, Tipo::App),
        ] {
            assert_eq!([Windows, Linux, Android].map(|d| en(entra, d)), [windows, linux, android], "{entra}");
        }
    }

    #[test]
    fn lo_que_no_pasa_no_pasa_en_ningun_equipo() {
        for (entra, sale) in [
            ("a.lnk", ACCESO),
            ("a.desktop", ACCESO),
            ("a.url", ENLACE),
            ("a.website", ENLACE),
            ("a.scf", ESTE),
            ("a.library-ms", ESTE),
            ("a.search-ms", ESTE),
            ("a.searchConnector-ms", ESTE),
            ("a.theme", ESTE),
            ("Desktop.INI", ESTE),
            ("autorun.inf", ESTE),
        ] {
            for d in [Donde::Windows, Donde::Linux, Donde::Android] {
                assert_eq!(en(entra, d), sale, "{entra}");
            }
        }
    }

    #[test]
    fn cada_lista_dice_lo_suyo() {
        for (entra, sale) in [
            ("a.themepack", Tipo::Programa),
            ("a.settingcontent-ms", Tipo::Programa),
            ("a.appref-ms", Tipo::Programa),
            ("a.HEIC", Tipo::Foto),
            ("a.mp4", Tipo::Video),
            ("a.flac", Tipo::Musica),
            ("a.docx", Tipo::Documento),
            ("a.html", Tipo::Documento),
            ("a.doc", Tipo::Macros),
            ("a.7z", Tipo::Comprimido),
            ("a.ini", Tipo::Desconocido),
        ] {
            assert_eq!(en(entra, Donde::Windows), sale, "{entra}");
        }
    }

    /// Un final repetido o mal escrito en una lista no se notaría de otro modo.
    #[test]
    fn ningun_final_esta_en_dos_listas() {
        let listas = [
            ACCESOS, ENLACES, NO_PASAN, DE_WINDOWS, DE_LINUX, DE_ANDROID, CON_MACROS, COMPRIMIDOS, FOTOS, VIDEOS, MUSICA, "pdf",
            DOCUMENTOS,
        ];
        let todos: Vec<&str> = listas.iter().flat_map(|l| l.split(' ')).collect();
        for (i, e) in todos.iter().enumerate() {
            assert!(!todos[..i].contains(e), "repetido: {e}");
            assert_eq!(final_de(&format!("a.{e}")), Some(*e), "no se reconocería: {e}");
            assert_eq!(*e, e.to_ascii_lowercase());
        }
    }

    #[test]
    fn la_pregunta_fuerte_es_para_lo_que_se_ejecuta_y_lo_desconocido() {
        for t in [Tipo::Programa, Tipo::App, Tipo::Desconocido] {
            assert!(t.fuerte() && t.pasa(), "{t:?}");
        }
        for t in [Tipo::DeOtroSistema, Tipo::Macros, Tipo::Comprimido, Tipo::Foto, Tipo::Pdf, Tipo::Documento] {
            assert!(!t.fuerte() && t.pasa(), "{t:?}");
        }
        assert!(!ACCESO.pasa() && !ENLACE.pasa() && !ESTE.pasa());
    }

    #[test]
    fn solo_se_copia_lo_que_se_abre_sin_peligro() {
        for si in ["a.jpg", "a.mp4", "a.mp3", "a.pdf", "a.docx"] {
            assert!(en(si, Donde::Windows).se_copia(), "{si}");
        }
        for no in ["a.exe", "a.apk", "a.zip", "a.xlsm", "a.doc", "a.xls", "a.ppt", "LEEME", "a.lnk"] {
            assert!(!en(no, Donde::Windows).se_copia(), "{no}");
        }
    }
}
