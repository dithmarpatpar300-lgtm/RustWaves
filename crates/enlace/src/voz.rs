//! Los ajustes de la voz, que comparten los dos equipos. La PC los guarda por
//! celular; el celular pide cambios. Viajan empaquetados en un `u32`, que es
//! también como los guarda la PC. Lo que ya no cupo ahí ([`Voz::mejoras`]) va
//! aparte, y un programa de antes no lo ve.
//!
//! Ninguno enciende el micrófono.

/// Qué campos cambia un pedido.
pub type Campos = u16;
pub const PERFIL: Campos = 1;
pub const VOLUMEN: Campos = 1 << 1;
pub const RUIDO: Campos = 1 << 2;
pub const GRAVES: Campos = 1 << 3;
pub const NIVELAR: Campos = 1 << 4;
pub const CAPTURA: Campos = 1 << 5;
pub const EFECTO: Campos = 1 << 6;
pub const CALIDAD: Campos = 1 << 7;
pub const RESPUESTA: Campos = 1 << 8;
pub const AGUDOS: Campos = 1 << 9;
pub const ACOPLE: Campos = 1 << 10;
/// Los que entiende cualquier programa; los de abajo, desde la 0.6.1.
pub const DE_SIEMPRE: Campos = (1 << 11) - 1;
pub const LIMPIAR: Campos = 1 << 11;
pub const LEJOS: Campos = 1 << 12;
pub const TODOS: Campos = (1 << 13) - 1;

/// Con captura cruda, «Ruido de fondo» no baja de aquí.
pub const RUIDO_MINIMO: u8 = 20;

/// Corte de graves: quita retumbo por debajo de esa frecuencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Graves {
    No,
    Hz80,
    #[default]
    Hz100,
    Hz150,
}

/// Corte de agudos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Agudos {
    #[default]
    No,
    K8,
    K12,
    K16,
}

/// Con cuánta prisa apaga el anti-acople un tono que se sostiene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Acople {
    #[default]
    Suave,
    Firme,
}

impl Graves {
    pub const TODOS: [Graves; 4] = [Graves::No, Graves::Hz80, Graves::Hz100, Graves::Hz150];

    pub fn hz(self) -> Option<f32> {
        match self {
            Graves::No => None,
            Graves::Hz80 => Some(80.0),
            Graves::Hz100 => Some(100.0),
            Graves::Hz150 => Some(150.0),
        }
    }
}

impl Agudos {
    pub const TODOS: [Agudos; 4] = [Agudos::No, Agudos::K8, Agudos::K12, Agudos::K16];

    pub fn hz(self) -> Option<f32> {
        match self {
            Agudos::No => None,
            Agudos::K8 => Some(8_000.0),
            Agudos::K12 => Some(12_000.0),
            Agudos::K16 => Some(16_000.0),
        }
    }
}

impl Acople {
    pub const TODOS: [Acople; 2] = [Acople::Suave, Acople::Firme];
}

/// Un conjunto de ajustes con nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Perfil {
    Llamada,
    Grabacion,
    #[default]
    Propio,
}

/// Cómo abre el micrófono el celular.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Captura {
    #[default]
    Limpia,
    Natural,
    SinTratar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Efecto {
    #[default]
    Ninguno,
    Radio,
    Grave,
    Aguda,
    Eco,
}

/// Cuánto ocupa la voz al viajar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Calidad {
    Ahorro,
    #[default]
    Normal,
    Alta,
}

/// Menos retraso o menos cortes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Respuesta {
    Rapida,
    #[default]
    Media,
    Estable,
}

impl Perfil {
    pub const TODOS: [Perfil; 3] = [Perfil::Llamada, Perfil::Grabacion, Perfil::Propio];
}

impl Captura {
    pub const TODAS: [Captura; 3] = [Captura::Limpia, Captura::Natural, Captura::SinTratar];
}

impl Efecto {
    pub const TODOS: [Efecto; 5] = [Efecto::Ninguno, Efecto::Radio, Efecto::Grave, Efecto::Aguda, Efecto::Eco];
}

impl Calidad {
    pub const TODAS: [Calidad; 3] = [Calidad::Ahorro, Calidad::Normal, Calidad::Alta];
}

impl Respuesta {
    pub const TODAS: [Respuesta; 3] = [Respuesta::Rapida, Respuesta::Media, Respuesta::Estable];

    /// Tramas de 10 ms que la PC guarda como mínimo antes de hacer sonar.
    pub fn tramas(self) -> usize {
        match self {
            Respuesta::Rapida => 2,
            Respuesta::Media => 4,
            Respuesta::Estable => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voz {
    pub perfil: Perfil,
    /// 0 a 100; en 50 la voz sale como la capta el celular.
    pub volumen: u8,
    /// Cuánto ruido de fondo se quita, 0 a 100.
    pub ruido: u8,
    pub graves: Graves,
    pub nivelar: bool,
    pub captura: Captura,
    pub efecto: Efecto,
    pub calidad: Calidad,
    pub respuesta: Respuesta,
    pub agudos: Agudos,
    pub acople: Acople,
    /// «Limpiar mientras hablas».
    pub limpiar: bool,
    /// «De lejos»: sube mucho más que [`Voz::nivelar`], que va puesto con él
    /// para que un programa de antes lo vea encendido.
    pub lejos: bool,
}

impl Default for Voz {
    fn default() -> Voz {
        Voz {
            perfil: Perfil::Propio,
            volumen: 50,
            ruido: 25,
            graves: Graves::Hz100,
            nivelar: false,
            captura: Captura::Limpia,
            efecto: Efecto::Ninguno,
            calidad: Calidad::Normal,
            respuesta: Respuesta::Media,
            agudos: Agudos::No,
            acople: Acople::Suave,
            limpiar: false,
            lejos: false,
        }
    }
}

impl Voz {
    /// Los valores que trae un perfil. «Propio» deja lo que había.
    fn con_perfil(self, perfil: Perfil) -> Voz {
        let base = Voz { perfil, volumen: 50, efecto: Efecto::Ninguno, lejos: false, ..self };
        match perfil {
            Perfil::Llamada => Voz {
                ruido: 35,
                graves: Graves::Hz100,
                agudos: Agudos::No,
                nivelar: true,
                limpiar: true,
                captura: Captura::Limpia,
                calidad: Calidad::Normal,
                respuesta: Respuesta::Rapida,
                ..base
            },
            Perfil::Grabacion => Voz {
                ruido: 0,
                graves: Graves::No,
                agudos: Agudos::No,
                nivelar: false,
                limpiar: false,
                captura: Captura::SinTratar,
                calidad: Calidad::Alta,
                respuesta: Respuesta::Estable,
                ..base
            },
            Perfil::Propio => Voz { perfil, ..self },
        }
    }

    /// Cómo quedan tras pedir los `campos` de `pedida`. Elegir un perfil pone
    /// sus valores; tocar un valor suelto pasa a «Propio».
    #[must_use]
    pub fn aplicar(self, pedida: Voz, campos: Campos) -> Voz {
        let base = if campos & PERFIL != 0 { self.con_perfil(pedida.perfil) } else { self };
        let sueltos = campos & TODOS & !PERFIL;
        let mut v = base.copiar(pedida, sueltos);
        if sueltos & LEJOS != 0 {
            v.nivelar |= v.lejos;
        } else if sueltos & NIVELAR != 0 {
            // Un celular de antes solo sabe de «Igualar la voz»: manda él.
            v.lejos = false;
        }
        if sueltos != 0 { Voz { perfil: Perfil::Propio, ..v } } else { v }
    }

    /// Si el micrófono entra sin filtrar, y por tanto puede pitar.
    pub fn cruda(self) -> bool {
        self.captura != Captura::Limpia
    }

    /// Lo que de verdad se le hace a la voz: «De lejos» lleva la limpieza y, con
    /// captura cruda, los cortes quedan puestos y el ruido no baja del mínimo. Lo guardado no cambia, así
    /// «Limpia» vuelve como estaba. Lo usan el filtrado y las pantallas
    /// (`Voz.kt` hace lo mismo).
    #[must_use]
    pub fn protegida(mut self) -> Voz {
        self.limpiar |= self.lejos;
        self.nivelar |= self.lejos;
        if self.cruda() {
            if self.graves == Graves::No {
                self.graves = Graves::Hz100;
            }
            if self.agudos == Agudos::No {
                self.agudos = Agudos::K8;
            }
            self.ruido = self.ruido.max(RUIDO_MINIMO);
        }
        self
    }

    /// Los valores de `de` en los `campos` pedidos, sin más consecuencias.
    #[must_use]
    pub fn copiar(self, de: Voz, campos: Campos) -> Voz {
        let mut v = self;
        macro_rules! tomar {
            ($($bit:ident => $campo:ident),*) => {$(
                if campos & $bit != 0 {
                    v.$campo = de.$campo;
                }
            )*};
        }
        tomar!(PERFIL => perfil, VOLUMEN => volumen, RUIDO => ruido, GRAVES => graves, NIVELAR => nivelar,
            CAPTURA => captura, EFECTO => efecto, CALIDAD => calidad, RESPUESTA => respuesta, AGUDOS => agudos,
            ACOPLE => acople, LIMPIAR => limpiar, LEJOS => lejos);
        v
    }

    /// Lo que no cabe en [`Voz::empacar`]: el bit 0, limpiar; el 1, de lejos.
    pub fn mejoras(self) -> u8 {
        u8::from(self.limpiar) | u8::from(self.lejos) << 1
    }

    /// Los bits que no se conozcan se ignoran.
    #[must_use]
    pub fn con_mejoras(self, bits: u8) -> Voz {
        Voz { limpiar: bits & 1 != 0, lejos: bits & 2 != 0, ..self }
    }

    /// Todo en un número, para guardarlo de una vez o pasarlo a Kotlin: lo de
    /// [`Voz::empacar`] y, desde el bit 32, [`Voz::mejoras`].
    pub fn empacar_todo(self) -> u64 {
        u64::from(self.empacar()) | u64::from(self.mejoras()) << 32
    }

    pub fn desempacar_todo(n: u64) -> Option<Voz> {
        Some(Voz::desempacar(n as u32)?.con_mejoras((n >> 32) as u8))
    }

    /// Bits, de menor a mayor: perfil 2, volumen 7, ruido 7, con corte de graves 1,
    /// nivelar 1, captura 2, efecto 3, calidad 2, respuesta 2, cuál corte de
    /// graves 2, corte de agudos 2, anti-acople 1. `Voz.kt` arma lo mismo.
    pub fn empacar(self) -> u32 {
        // El 0 es 100 Hz: así lo guardado con «Quitar retumbo» sigue valiendo.
        let corte = match self.graves {
            Graves::No | Graves::Hz100 => 0,
            Graves::Hz80 => 1,
            Graves::Hz150 => 2,
        };
        self.perfil as u32
            | u32::from(self.volumen.min(100)) << 2
            | u32::from(self.ruido.min(100)) << 9
            | u32::from(self.graves != Graves::No) << 16
            | u32::from(self.nivelar) << 17
            | (self.captura as u32) << 18
            | (self.efecto as u32) << 20
            | (self.calidad as u32) << 23
            | (self.respuesta as u32) << 25
            | corte << 27
            | (self.agudos as u32) << 29
            | (self.acople as u32) << 31
    }

    /// `None` si algún campo se sale de lo que existe. Las mejoras quedan apagadas.
    pub fn desempacar(n: u32) -> Option<Voz> {
        let parte = |desde: u32, bits: u32| ((n >> desde) & ((1 << bits) - 1)) as usize;
        let porciento = |desde| u8::try_from(parte(desde, 7)).ok().filter(|v| *v <= 100);
        let graves = match (parte(16, 1), parte(27, 2)) {
            (0, 0) => Graves::No,
            (1, 0) => Graves::Hz100,
            (1, 1) => Graves::Hz80,
            (1, 2) => Graves::Hz150,
            _ => return None,
        };
        Some(Voz {
            perfil: *Perfil::TODOS.get(parte(0, 2))?,
            volumen: porciento(2)?,
            ruido: porciento(9)?,
            graves,
            nivelar: parte(17, 1) == 1,
            captura: *Captura::TODAS.get(parte(18, 2))?,
            efecto: *Efecto::TODOS.get(parte(20, 3))?,
            calidad: *Calidad::TODAS.get(parte(23, 2))?,
            respuesta: *Respuesta::TODAS.get(parte(25, 2))?,
            agudos: *Agudos::TODOS.get(parte(29, 2))?,
            acople: *Acople::TODOS.get(parte(31, 1))?,
            limpiar: false,
            lejos: false,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn empacar_va_y_vuelve_y_lo_imposible_se_rechaza() {
        let a = Voz::default();
        let b = Voz { volumen: 100, ruido: 100, efecto: Efecto::Eco, respuesta: Respuesta::Estable, ..a };
        for v in [a, b] {
            assert_eq!(Voz::desempacar(v.empacar()), Some(v));
        }
        let malos = [
            3,              // perfil 3
            101 << 2,       // volumen 101
            127 << 9,       // ruido 127
            3 << 18,        // captura 3
            5 << 20,        // efecto 5
            3 << 23,        // calidad 3
            3 << 25,        // respuesta 3
            1 << 16 | 3 << 27, // corte de graves que no existe
            1 << 27,        // corte de graves elegido pero apagado
        ];
        for n in malos {
            assert_eq!(Voz::desempacar(n), None, "{n:#x}");
        }
    }

    #[test]
    fn los_cortes_viajan_sin_mover_lo_que_ya_se_guardaba() {
        // Lo que se guardó con «Quitar retumbo» puesto pasa a 100 Hz; sin él, a «No».
        let con = Voz::desempacar(2 | 50 << 2 | 25 << 9 | 1 << 16).unwrap();
        assert_eq!((con.graves, con.agudos, con.acople), (Graves::Hz100, Agudos::No, Acople::Suave));
        assert_eq!(Voz::desempacar(2 | 50 << 2 | 25 << 9).unwrap().graves, Graves::No);
        // Los mismos números que arma `Voz.kt`.
        let v = Voz { graves: Graves::Hz150, agudos: Agudos::K16, acople: Acople::Firme, ..Voz::default() };
        assert_eq!(v.empacar(), 2 | 50 << 2 | 25 << 9 | 1 << 16 | 1 << 23 | 1 << 25 | 2 << 27 | 3 << 29 | 1 << 31);
        assert_eq!(Voz::desempacar(v.empacar()), Some(v));
        let w = Voz { graves: Graves::Hz80, ..v };
        assert_eq!(Voz::desempacar(w.empacar()), Some(w));
    }

    #[test]
    fn la_captura_cruda_se_protege_sin_cambiar_lo_guardado() {
        let libre = Voz { graves: Graves::No, agudos: Agudos::No, ruido: 0, ..Voz::default() };
        // En «Limpia» se puede apagar todo.
        assert_eq!(libre.protegida(), libre);
        for captura in [Captura::Natural, Captura::SinTratar] {
            let cruda = libre.aplicar(Voz { captura, ..libre }, CAPTURA);
            let hecho = cruda.protegida();
            assert_eq!((hecho.graves, hecho.agudos, hecho.ruido), (Graves::Hz100, Agudos::K8, RUIDO_MINIMO));
            // Al volver a «Limpia» sigue como estaba.
            assert_eq!(cruda.aplicar(libre, CAPTURA), Voz { perfil: Perfil::Propio, ..libre });
            // Y lo que pide de más se respeta.
            let mas = Voz { graves: Graves::Hz150, agudos: Agudos::K16, ruido: 70, ..cruda };
            assert_eq!(mas.protegida(), mas);
        }
    }

    #[test]
    fn lo_nuevo_va_aparte_y_no_mueve_lo_de_siempre() {
        let v = Voz { limpiar: true, lejos: true, nivelar: true, ..Voz::default() };
        assert_eq!(v.empacar(), Voz { nivelar: true, ..Voz::default() }.empacar());
        assert_eq!(Voz::desempacar_todo(v.empacar_todo()), Some(v));
        // Los bits que aún no existen no estorban.
        assert_eq!(Voz::desempacar_todo(v.empacar_todo() | 0xFC << 32), Some(v));
    }

    #[test]
    fn de_lejos_lleva_la_limpieza_y_al_dejarlo_vuelve_lo_que_habia() {
        let lejos = Voz::default().aplicar(Voz { lejos: true, ..Voz::default() }, LEJOS);
        assert!(lejos.nivelar && !lejos.limpiar && lejos.protegida().limpiar);
        let normal = lejos.aplicar(Voz { nivelar: true, ..Voz::default() }, NIVELAR | LEJOS);
        assert_eq!((normal.nivelar, normal.lejos, normal.protegida().limpiar), (true, false, false));
        // Un celular de antes, que solo conoce el interruptor.
        for nivelar in [false, true] {
            let v = lejos.aplicar(Voz { nivelar, ..Voz::default() }, NIVELAR);
            assert_eq!((v.nivelar, v.lejos), (nivelar, false));
        }
        // Lo demás no lo toca.
        assert!(lejos.aplicar(Voz { volumen: 80, ..Voz::default() }, VOLUMEN).lejos);
    }

    #[test]
    fn llamada_enciende_la_limpieza_y_grabacion_la_apaga() {
        let con = |perfil| Voz { limpiar: true, ..Voz::default() }.aplicar(Voz { perfil, ..Voz::default() }, PERFIL);
        assert!(!con(Perfil::Grabacion).limpiar && con(Perfil::Propio).limpiar);
        let lejos = Voz { lejos: true, nivelar: true, ..Voz::default() };
        let llamada = lejos.aplicar(Voz { perfil: Perfil::Llamada, ..Voz::default() }, PERFIL);
        assert_eq!((llamada.limpiar, llamada.nivelar, llamada.lejos), (true, true, false));
    }

    #[test]
    fn un_perfil_pone_sus_valores_y_un_ajuste_suelto_pasa_a_propio() {
        let pedida = Voz { perfil: Perfil::Grabacion, volumen: 80, ..Voz::default() };
        let v = Voz::default().aplicar(pedida, PERFIL);
        assert_eq!((v.perfil, v.ruido, v.captura, v.volumen), (Perfil::Grabacion, 0, Captura::SinTratar, 50));
        let w = v.aplicar(pedida, VOLUMEN);
        assert_eq!((w.perfil, w.volumen, w.ruido), (Perfil::Propio, 80, 0));
        // Volver a «Propio» no cambia ningún valor.
        assert_eq!(w.aplicar(Voz::default(), PERFIL), w);
        // Lo que no se pide no se pisa.
        assert_eq!(v.aplicar(pedida, 0), v);
    }
}
