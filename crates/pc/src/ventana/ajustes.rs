//! Lo que la persona eligió en la ventana, guardado en un archivo de texto.

use std::path::Path;

use super::letras::Letras;
use super::senal::Reaccion;
use super::textos::Idioma;
use crate::atajo::{Cual, Teclas};

const ARCHIVO: &str = "ajustes.txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ajustes {
    pub idioma: Idioma,
    pub luz: bool,
    pub reaccion: Reaccion,
    /// Si los bordes de los recuadros bailan con la voz.
    pub bordes: bool,
    /// Ya se le contó que la X la deja junto al reloj.
    pub avisado: bool,
    /// El atajo para silenciarse, sus teclas y cómo avisa.
    pub atajo: bool,
    pub teclas: Teclas,
    pub cartel: bool,
    pub tono: bool,
    /// El de enviar lo copiado, que viene sin teclas.
    pub envia: bool,
    pub teclas_enviar: Option<Teclas>,
    pub letras: Letras,
}

impl Ajustes {
    /// Como viene: en el idioma que tenga Windows.
    pub fn de_fabrica(sistema: Idioma) -> Ajustes {
        Ajustes {
            idioma: sistema,
            luz: true,
            reaccion: Reaccion::Normal,
            bordes: true,
            avisado: false,
            atajo: false,
            teclas: Teclas::DE_FABRICA,
            cartel: true,
            tono: false,
            envia: false,
            teclas_enviar: None,
            letras: Letras::default(),
        }
    }

    /// Las teclas de un atajo, y si está encendido.
    pub(super) fn de(self, cual: Cual) -> (bool, Option<Teclas>) {
        match cual {
            Cual::Silencio => (self.atajo, Some(self.teclas)),
            Cual::Enviar => (self.envia, self.teclas_enviar),
        }
    }

    pub(super) fn con(self, cual: Cual, si: bool, teclas: Teclas) -> Ajustes {
        match cual {
            Cual::Silencio => Ajustes { atajo: si, teclas, ..self },
            Cual::Enviar => Ajustes { envia: si, teclas_enviar: Some(teclas), ..self },
        }
    }

    /// Lo que no se entiende se queda como viene de fábrica.
    fn de_texto(texto: &str, sistema: Idioma) -> Ajustes {
        let mut a = Ajustes::de_fabrica(sistema);
        for linea in texto.lines() {
            match linea.trim() {
                "idioma=es" => a.idioma = Idioma::Es,
                "idioma=en" => a.idioma = Idioma::En,
                "luz=0" => a.luz = false,
                "bordes=0" => a.bordes = false,
                "avisado=1" => a.avisado = true,
                "reaccion=suave" => a.reaccion = Reaccion::Suave,
                "reaccion=viva" => a.reaccion = Reaccion::Viva,
                "atajo=1" => a.atajo = true,
                "cartel=0" => a.cartel = false,
                "tono=1" => a.tono = true,
                "envia=1" => a.envia = true,
                otra => {
                    if let Some(teclas) = otra.strip_prefix("teclas=").and_then(Teclas::de_texto) {
                        a.teclas = teclas;
                    }
                    if let Some(teclas) = otra.strip_prefix("teclas_enviar=") {
                        a.teclas_enviar = Teclas::de_texto(teclas);
                    }
                    a.letras.leer(otra);
                }
            }
        }
        a.envia &= a.teclas_enviar.is_some();
        a
    }

    /// El idioma solo se apunta si no es el de Windows: así lo sigue mientras
    /// la persona no elija otro.
    fn a_texto(self, sistema: Idioma) -> String {
        let idioma = match self.idioma {
            _ if self.idioma == sistema => "",
            Idioma::Es => "idioma=es\n",
            Idioma::En => "idioma=en\n",
        };
        let reaccion = match self.reaccion {
            Reaccion::Suave => "suave",
            Reaccion::Normal => "normal",
            Reaccion::Viva => "viva",
        };
        let (luz, bordes) = (u8::from(self.luz), u8::from(self.bordes));
        let avisado = if self.avisado { "avisado=1\n" } else { "" };
        let (atajo, cartel, tono) = (u8::from(self.atajo), u8::from(self.cartel), u8::from(self.tono));
        let teclas = self.teclas.a_texto();
        let atajo = format!("atajo={atajo}\nteclas={teclas}\ncartel={cartel}\ntono={tono}\n");
        let envia = self.teclas_enviar.map_or(String::new(), |t| {
            format!("envia={}\nteclas_enviar={}\n", u8::from(self.envia), t.a_texto())
        });
        let letras = self.letras.a_texto();
        format!("{idioma}luz={luz}\nreaccion={reaccion}\nbordes={bordes}\n{avisado}{atajo}{envia}{letras}")
    }

    pub fn cargar(carpeta: &Path) -> Ajustes {
        let texto = std::fs::read_to_string(carpeta.join(ARCHIVO)).unwrap_or_default();
        Ajustes::de_texto(&texto, Idioma::del_sistema())
    }

    /// Si no se puede guardar, se sigue: es solo una preferencia.
    pub fn guardar(self, carpeta: &Path) {
        let _ = std::fs::write(carpeta.join(ARCHIVO), self.a_texto(Idioma::del_sistema()));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_guardado_vuelve_igual_y_lo_raro_no_estorba() {
        for sistema in [Idioma::Es, Idioma::En] {
            let a = Ajustes {
                idioma: Idioma::En,
                luz: false,
                reaccion: Reaccion::Viva,
                bordes: false,
                avisado: true,
                atajo: true,
                teclas: Teclas { shift: true, tecla: 0x2E, ..Teclas::DE_FABRICA },
                cartel: false,
                tono: true,
                envia: true,
                teclas_enviar: Some(Teclas { tecla: u16::from(b'C'), ..Teclas::DE_FABRICA }),
                letras: Letras::default().con_tamano(1),
            };
            for a in [a, Ajustes { envia: false, ..a }, Ajustes { envia: false, teclas_enviar: None, ..a }] {
                assert_eq!(Ajustes::de_texto(&a.a_texto(sistema), sistema), a);
            }
            let fabrica = Ajustes::de_fabrica(sistema);
            assert_eq!(Ajustes::de_texto("idioma=xx\n???\n", sistema), fabrica);
            assert_eq!(Ajustes::de_texto(&fabrica.a_texto(sistema), sistema), fabrica);
        }
    }

    #[test]
    fn un_archivo_de_antes_conserva_sus_teclas() {
        let a = Ajustes::de_texto("atajo=1\nteclas=5+46\n", Idioma::Es);
        let suyas = Teclas { ctrl: true, alt: false, shift: true, win: false, tecla: 46 };
        assert_eq!((a.de(Cual::Silencio), a.de(Cual::Enviar)), ((true, Some(suyas)), (false, None)));
        // Encendido sin teclas, o con unas que no valen, no hay nada que pedir.
        for raro in ["envia=1\n", "envia=1\nteclas_enviar=0+67\n"] {
            assert_eq!(Ajustes::de_texto(raro, Idioma::Es).de(Cual::Enviar), (false, None), "{raro}");
        }
    }

    #[test]
    fn nace_con_el_idioma_de_windows_y_solo_se_fija_si_se_elige_otro() {
        assert_eq!(Ajustes::de_texto("", Idioma::En).idioma, Idioma::En);
        assert_eq!(Ajustes::de_texto("", Idioma::Es).idioma, Idioma::Es);
        // Guardar otro ajuste no fija el idioma: si Windows cambia, se le sigue.
        let sin_luz = Ajustes { luz: false, ..Ajustes::de_fabrica(Idioma::Es) };
        assert_eq!(Ajustes::de_texto(&sin_luz.a_texto(Idioma::Es), Idioma::En).idioma, Idioma::En);
        // El elegido a mano gana al de Windows.
        let elegido = Ajustes::de_fabrica(Idioma::Es).a_texto(Idioma::En);
        assert_eq!(Ajustes::de_texto(&elegido, Idioma::En).idioma, Idioma::Es);
    }
}
