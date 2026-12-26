//! El baile del borde en el celular: se mide lo que suena en la PC y salen seis
//! números. Nunca sale sonido.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio::bandas::Bandas;
use enlace::control::Control;
use enlace::estado::Mensaje;
use enlace::sesion::Sesion;

use crate::captura::{Capturar, Entrega, Fuente, Guardia};
use crate::{Mezcla, cerrojo};

/// De cada cuántos trozos de 10 ms sale uno: unos 33 por segundo.
const DE_CADA: u8 = 3;
/// Lo que pasa de esto ya se oye (-80 dB).
const SE_OYE: u16 = 3;

pub struct Baile {
    desde: Instant,
    /// Cuándo se oyó algo por última vez; hasta entonces, `desde`.
    sono: Arc<Mutex<Instant>>,
    /// Se abre fuera del hilo que recibe la voz. Si se suelta antes de que
    /// termine de abrirse, la captura se cierra con ella.
    _guardia: Arc<Mutex<Option<Guardia>>>,
}

impl Baile {
    pub fn nuevo(sesion: Arc<Sesion>, mezcla: Arc<Mezcla>, capturar: Capturar, vivo: Arc<()>) -> Baile {
        let desde = Instant::now();
        let sono = Arc::new(Mutex::new(desde));
        let guardia = Arc::<Mutex<Option<Guardia>>>::default();
        let par = sesion.par();
        let mandar = move |aviso: Control| {
            // Se va con la captura, que es quien tiene esto.
            let _vivo = &vivo;
            mezcla.si_puede(&par, || {
                let _ = sesion.enviar(Mensaje::Control(aviso).codificar().into());
            });
        };
        let (entrega, suya) = (medir(sono.clone(), mandar), Arc::downgrade(&guardia));
        tokio::task::spawn_blocking(move || {
            // Si no abre no baila: es una que no oyó nada, y se vuelve a intentar.
            let abierta = capturar(&Fuente::Todo, entrega).ok();
            if let Some(sitio) = suya.upgrade() {
                *cerrojo(&sitio) = abierta;
            }
        });
        Baile { desde, sono, _guardia: guardia }
    }

    pub fn oyo(&self) -> bool {
        *cerrojo(&self.sono) != self.desde
    }

    pub fn sin_sonido(&self) -> Duration {
        cerrojo(&self.sono).elapsed()
    }
}

/// Lo que recibe la captura: mide cada trozo y manda uno de cada tres.
fn medir(sono: Arc<Mutex<Instant>>, mandar: impl Fn(Control) + Send + 'static) -> Entrega {
    let (mut bandas, mut cuenta) = (Bandas::default(), 0);
    Box::new(move |pcm, _| {
        if pcm.iter().any(|m| m.unsigned_abs() > SE_OYE) {
            *cerrojo(&sono) = Instant::now();
        }
        let uno = pcm.as_chunks::<2>().0.iter().map(|[i, d]| (f32::from(*i) + f32::from(*d)) / 65_536.0);
        let niveles = bandas.medir(uno);
        cuenta = (cuenta + 1) % DE_CADA;
        if cuenta == 0 {
            mandar(Control::Baile(empacar(niveles, bandas.ritmos())));
        }
    })
}

/// Como `ondaPc` en el celular: alturas de 0 a 255 y ritmos en sextos.
fn empacar(niveles: [f32; 3], ritmos: [f32; 3]) -> [u8; 6] {
    let [g, m, a] = niveles.map(|n| (n * 255.0).round() as u8);
    let [rg, rm, ra] = ritmos.map(|r| (r * 6.0).round() as u8);
    [g, m, a, rg, rm, ra]
}

#[cfg(test)]
mod pruebas {
    use audio::MUESTRAS_MUSICA;

    use super::*;

    #[test]
    fn sale_uno_de_cada_tres_y_el_silencio_no_cuenta_como_sonido() {
        let salieron = Arc::new(Mutex::new(Vec::new()));
        let antes = Instant::now() - Duration::from_secs(5);
        let sono = Arc::new(Mutex::new(antes));
        let suyos = salieron.clone();
        let mut entrega = medir(sono.clone(), move |c| cerrojo(&suyos).push(c));
        for _ in 0..30 {
            entrega(&[0; MUESTRAS_MUSICA], &[]);
        }
        assert_eq!(cerrojo(&salieron).len(), 10);
        assert_eq!(*cerrojo(&sono), antes);
        let mut fuerte = [0i16; MUESTRAS_MUSICA];
        fuerte.iter_mut().enumerate().for_each(|(i, m)| *m = if i / 200 % 2 == 0 { 9_000 } else { -9_000 });
        for _ in 0..30 {
            entrega(&fuerte, &[]);
        }
        assert!(*cerrojo(&sono) > antes);
        let ultimo = cerrojo(&salieron).pop();
        assert!(matches!(ultimo, Some(Control::Baile([g, ..])) if g > 0));
    }

    #[test]
    fn se_empaca_como_la_onda_del_celular() {
        assert_eq!(empacar([0.0, 0.5, 1.0], [1.0, 0.5, 2.0]), [0, 128, 255, 6, 3, 12]);
    }
}
