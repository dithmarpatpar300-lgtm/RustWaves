//! Los avisos de que el celular o sus audífonos se quedan sin batería: uno por
//! bajada.

use std::time::{Duration, Instant};

use enlace::aparatos::Aparato;
use enlace::estado::{Clase, Mic};
use enlace::identidad::Huella;

use super::parlante;
use super::textos::Textos;
use crate::motor::Vista;

/// Con esto o menos, y sin cargar, está baja.
pub(super) const BAJA: u8 = 15;
/// Al volver a esto se puede avisar otra vez.
const REPUESTA: u8 = 20;
/// Lo mismo, de los audífonos del celular.
const AUDIFONOS_BAJOS: u8 = 10;
const AUDIFONOS_REPUESTOS: u8 = 15;
/// Entre un aviso y el otro: si salen a la vez, Windows no enseña el primero.
const ENTRE: Duration = Duration::from_secs(8);

/// El celular del que ya se avisó, y el de los audífonos que ya se avisaron.
#[derive(Default)]
pub(super) struct Avisado {
    celular: Option<Huella>,
    audifonos: Option<Huella>,
    ultimo: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub(super) enum Toca {
    Nada,
    /// El título y el texto.
    Avisar(String, &'static str),
    /// Hay otro, para dentro de un momento.
    Esperar(Duration),
}

/// Si que se apaguen los audífonos puede cortar algo: el celular oye la PC o el
/// micrófono es Bluetooth. Por dónde la oye, no lo dice: puede ser su altavoz.
fn pueden_cortar(v: &Vista) -> bool {
    parlante::suena(v) || v.mic != Mic::Apagado && matches!(v.usado, Some((Clase::Bluetooth, ..)))
}

impl Avisado {
    /// Lo que toca hacer ahora. El del celular va primero.
    pub(super) fn toca(&mut self, v: &Vista, t: &Textos, ahora: Instant) -> Toca {
        let Some(huella) = v.huella else { return Toca::Nada };
        let audifonos = v.aparatos.iter().filter(|b| b.aparato == Aparato::Audifonos);
        let audifonos = audifonos.filter_map(|b| Some((b.carga?, b.cargando)));
        if v.bateria.is_some_and(|(carga, _)| carga >= REPUESTA) {
            self.celular.take_if(|h| *h == huella);
        }
        if audifonos.clone().map(|(carga, _)| carga).min().is_some_and(|menor| menor >= AUDIFONOS_REPUESTOS) {
            self.audifonos.take_if(|h| *h == huella);
        }
        // `suena` pide la conexión buena y algo en uso.
        if !v.suena() {
            return Toca::Nada;
        }
        let baja = |avisado: Option<Huella>, tope: u8| {
            move |&(carga, cargando): &(u8, bool)| avisado != Some(huella) && carga <= tope && !cargando
        };
        let celular = v.bateria.filter(baja(self.celular, BAJA));
        let audifonos = audifonos.filter(|_| pueden_cortar(v)).filter(baja(self.audifonos, AUDIFONOS_BAJOS)).min();
        let (avisado, (carga, _), (antes, despues), que) = match (celular, audifonos) {
            (Some(dato), _) => {
                let que = if v.mic == Mic::Apagado { t.si_se_apaga.1 } else { t.si_se_apaga.0 };
                (&mut self.celular, dato, t.bateria_baja, que)
            }
            (None, Some(dato)) => (&mut self.audifonos, dato, t.audifonos_bajos, t.si_se_apagan),
            (None, None) => return Toca::Nada,
        };
        let falta = self.ultimo.map_or(Duration::ZERO, |u| ENTRE.saturating_sub(ahora.duration_since(u)));
        if !falta.is_zero() {
            return Toca::Esperar(falta);
        }
        (*avisado, self.ultimo) = (Some(huella), Some(ahora));
        Toca::Avisar(format!("{antes}{carga}{despues}"), que)
    }
}

#[cfg(test)]
mod pruebas {
    use enlace::aparatos::Bateria;

    use super::super::textos::Idioma;
    use super::*;
    use crate::motor::{Conexion, Llegada};

    /// Lo que se avisa en ese instante, si se avisa.
    fn dicho(avisado: &mut Avisado, v: &Vista, ahora: Instant) -> Option<(String, &'static str)> {
        match avisado.toca(v, Idioma::Es.textos(), ahora) {
            Toca::Avisar(titulo, que) => Some((titulo, que)),
            _ => None,
        }
    }

    fn en_uso(huella: Huella) -> Vista {
        Vista { conexion: Conexion::Conectado, mic: Mic::Encendido, huella: Some(huella), ..Vista::default() }
    }

    fn buds(carga: u8, cargando: bool) -> Bateria {
        Bateria { aparato: Aparato::Audifonos, nombre: "Buds".into(), ..Bateria::propia(carga, cargando) }
    }

    #[test]
    fn se_avisa_una_vez_por_bajada_y_solo_si_corta_algo() {
        let (uno, otro) = (Huella([1; 32]), Huella([2; 32]));
        let mut avisado = Avisado::default();
        let (mut v, mut ahora) = (en_uso(uno), Instant::now());
        let mut con = |v: &mut Vista, carga: u8, cargando: bool| {
            v.bateria = Some((carga, cargando));
            ahora += ENTRE;
            dicho(&mut avisado, v, ahora)
        };
        assert_eq!(con(&mut v, 16, false), None);
        assert_eq!(con(&mut v, 15, true), None, "cargando");
        let aviso = Some(("Tu celular tiene 15 % de batería".to_string(), "Si se apaga, dejarán de oírte."));
        assert_eq!(con(&mut v, 15, false), aviso);
        // Una vez: ni al seguir bajando, ni cargando un rato, ni al reconectar.
        assert_eq!(con(&mut v, 9, false), None);
        assert_eq!(con(&mut v, 14, true), None);
        assert_eq!(con(&mut v, 19, false), None);
        assert_eq!(con(&mut v, 14, false), None);
        // Con 20 o más se rearma.
        assert_eq!(con(&mut v, 20, true), None);
        assert_eq!(con(&mut v, 9, false).map(|a| a.0), Some("Tu celular tiene 9 % de batería".into()));
        // Otro celular es otro aviso.
        v.huella = Some(otro);
        assert!(con(&mut v, 9, false).is_some());

        // Sin usarse no se avisa; al usarse, sí. Sin micrófono, se corta el sonido.
        v.huella = Some(uno);
        v.mic = Mic::Apagado;
        assert_eq!(con(&mut v, 8, false), None);
        v.parlante = true;
        assert_eq!(con(&mut v, 8, false).map(|a| a.1), Some("Si se apaga, se corta el sonido."));
        // Con la conexión perdida no se sabe cómo está.
        v.huella = Some(otro);
        v.conexion = Conexion::Perdida;
        assert_eq!(con(&mut v, 8, false), None);

        v.conexion = Conexion::Conectado;
        let v = Vista { bateria: Some((15, false)), ..v };
        let ingles = Avisado::default().toca(&v, Idioma::En.textos(), Instant::now());
        assert_eq!(ingles, Toca::Avisar("Your phone is at 15% battery".into(), "If it turns off, the sound stops."));
    }

    #[test]
    fn los_audifonos_tienen_su_aviso_uno_por_bajada() {
        let mut avisado = Avisado::default();
        let (mut v, mut ahora) = (en_uso(Huella([1; 32])), Instant::now());
        v.usado = Some((Clase::Bluetooth, false, "Buds".into()));
        let mut con = |v: &mut Vista, aparatos: &[Bateria]| {
            v.aparatos = aparatos.to_vec();
            ahora += ENTRE;
            dicho(&mut avisado, v, ahora)
        };
        assert_eq!(con(&mut v, &[buds(11, false)]), None);
        assert_eq!(con(&mut v, &[buds(10, true)]), None, "cargando");
        assert_eq!(con(&mut v, &[Bateria { carga: None, ..buds(0, false) }]), None, "sin dato");
        assert_eq!(con(&mut v, &[Bateria { aparato: Aparato::Reloj, ..buds(5, false) }]), None, "no suenan");
        v.mic = Mic::Apagado;
        assert_eq!(con(&mut v, &[buds(10, false)]), None, "sin usarse");
        v.mic = Mic::Encendido;
        let aviso = Some(("Tus audífonos tienen 10 % de batería".to_string(), "Si se apagan, se corta el sonido."));
        assert_eq!(con(&mut v, &[buds(10, false)]), aviso);
        // Ni al seguir bajando, ni al desconectarse y volver.
        assert_eq!(con(&mut v, &[buds(4, false)]), None);
        assert_eq!(con(&mut v, &[]), None);
        assert_eq!(con(&mut v, &[buds(14, false)]), None);
        assert_eq!(con(&mut v, &[buds(9, false)]), None);
        // Con 15 o más se rearma.
        assert_eq!(con(&mut v, &[buds(15, true)]), None);
        assert!(con(&mut v, &[buds(9, false)]).is_some());

        let ingles = Avisado::default().toca(&v, Idioma::En.textos(), Instant::now());
        let titulo = "Your headphones are at 9% battery".into();
        assert_eq!(ingles, Toca::Avisar(titulo, "If they turn off, the sound stops."));
    }

    #[test]
    fn de_los_audifonos_se_avisa_solo_si_pueden_cortar_algo() {
        let (mut avisado, ahora) = (Avisado::default(), Instant::now());
        let base = Vista { aparatos: vec![buds(8, false)], ..en_uso(Huella([1; 32])) };
        let mudo = Vista { mic: Mic::Apagado, ..base.clone() };
        let con = |clase| Some((clase, false, String::new()));
        let callados = [
            ("no dijo con qué micrófono", base.clone()),
            ("su propio micrófono", Vista { usado: con(Clase::Celular), ..base.clone() }),
            ("un micrófono con cable", Vista { usado: con(Clase::Cable), ..base.clone() }),
            ("solo llega su música", Vista { llegada: Llegada::Suena, ..mudo.clone() }),
            ("aún no oye la PC", Vista { parlante: true, usado: con(Clase::Bluetooth), ..mudo.clone() }),
        ];
        for (caso, v) in callados {
            assert!(v.suena(), "{caso}");
            assert_eq!(dicho(&mut avisado, &v, ahora), None, "{caso}");
        }
        // Y no gastaron el aviso: al usarse de verdad, sale.
        let oye = Vista { parlante: true, oido: true, ..mudo };
        assert!(dicho(&mut avisado, &oye, ahora).is_some());
        let habla = Vista { usado: con(Clase::Bluetooth), ..base };
        assert!(dicho(&mut Avisado::default(), &habla, ahora).is_some());
    }

    #[test]
    fn si_los_dos_estan_bajos_se_dan_los_dos_y_no_a_la_vez() {
        let (mut avisado, t, ahora) = (Avisado::default(), Idioma::Es.textos(), Instant::now());
        let oye = Vista { parlante: true, oido: true, ..en_uso(Huella([1; 32])) };
        let v = Vista { bateria: Some((12, false)), aparatos: vec![buds(8, false)], ..oye };
        assert!(dicho(&mut avisado, &v, ahora).unwrap().0.starts_with("Tu celular"));
        let pronto = ahora + Duration::from_secs(3);
        assert_eq!(avisado.toca(&v, t, pronto), Toca::Esperar(ENTRE - Duration::from_secs(3)));
        assert!(dicho(&mut avisado, &v, ahora + ENTRE).unwrap().0.starts_with("Tus audífonos"));
        assert_eq!(avisado.toca(&v, t, ahora + ENTRE * 2), Toca::Nada);
        // Que se reponga uno no repite el otro.
        let v = Vista { bateria: Some((80, false)), ..v };
        assert_eq!(avisado.toca(&v, t, ahora + ENTRE * 3), Toca::Nada);
        let v = Vista { bateria: Some((14, false)), ..v };
        assert!(dicho(&mut avisado, &v, ahora + ENTRE * 4).unwrap().0.starts_with("Tu celular"));
    }
}
