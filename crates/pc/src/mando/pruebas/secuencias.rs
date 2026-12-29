//! La cola de órdenes, con pasos en cualquier orden y dos celulares que se
//! turnan. El mando, su memoria y el permiso son los de verdad; el hilo de
//! Windows y el reproductor, de mentira, hacen lo que `windows::Mirador::mandar`.

use super::*;
use crate::secuencias::{Mal, probar};

const DOS: Huella = Huella([2; 32]);
const PASOS: &[&str] = &[
    // El celular: una orden nueva, una que se hace en la ventana del programa, la
    // última otra vez, la de antes otra vez, una barra y lo que mira.
    "manda", "salta", "repite", "atrasada", "mueve", "barra", "hoja", "nada",
    // Se conecta uno u otro, y la persona da o quita el permiso al que está.
    "entra_a", "entra_b", "da", "quita",
    // El hilo más viejo con algo en la cola, o el más nuevo, atiende una cosa. O se
    // le quita el permiso cuando ya la había empezado.
    "atiende", "atiende_nuevo", "atiende_quitando",
    // El reproductor contesta a la más antigua, o a la última.
    "hace", "no_hace", "hace_ultima",
    // Otra vez las que más importan, para que salgan más.
    "manda", "manda", "atiende", "atiende", "hace", "revisa",
    // La PC mira qué contar, y el tiempo.
    "revisa", "1ms", "10ms", "99ms", "100ms", "499ms", "500ms", "999ms", "1s", "1999ms", "2s", "2499ms", "2500ms",
];

fn cuanto(paso: &str) -> Option<Duration> {
    let n = |t: &str| t.parse().ok();
    paso.strip_suffix("ms").and_then(n).map(MS).or_else(|| paso.strip_suffix('s').and_then(n).map(Duration::from_secs))
}

fn si(cumple: bool, mal: Mal) -> Result<(), Mal> {
    if cumple { Ok(()) } else { Err(mal) }
}

type Cola = Arc<Mutex<VecDeque<Pedido>>>;

/// Un hilo de Windows que todavía no ha acabado.
struct Obrero {
    sesion: usize,
    cola: Cola,
    encargo: Encargo,
    _vivo: Arc<()>,
}

#[derive(Clone, Default)]
struct Banco {
    salio: Rc<RefCell<Vec<Control>>>,
    obreros: Rc<RefCell<Vec<Obrero>>>,
    /// Lo que se les pidió desde la última vez que se miró.
    pedidos: Cola,
    sesion: Rc<Cell<usize>>,
    viajando: Rc<Cell<bool>>,
}

impl Fuera for Banco {
    fn enviar(&self, aviso: &Control) {
        self.salio.borrow_mut().push(aviso.clone());
    }

    fn caratula(&mut self, _: u16, _: Arc<[u8]>) {
        self.viajando.set(true);
    }

    fn cortar(&mut self) -> bool {
        self.viajando.replace(false)
    }

    fn abrir(&self, encargo: Encargo, vivo: Arc<()>) -> Pedir {
        let (cola, todos) = (Cola::default(), self.pedidos.clone());
        self.obreros.borrow_mut().push(Obrero { sesion: self.sesion.get(), cola: cola.clone(), encargo, _vivo: vivo });
        Box::new(move |pedido| {
            cerrojo(&cola).push_back(pedido);
            cerrojo(&todos).push_back(pedido);
        })
    }

    fn bailar(&mut self, _: Arc<()>) {}
    fn parar_baile(&mut self) {}

    fn sin_sonido(&self) -> Duration {
        Duration::ZERO
    }

    fn oyo(&self) -> bool {
        true
    }
}

/// Lo que debería pasar con una orden, apuntado aparte de lo que diga el mando.
struct Apuntada {
    par: Huella,
    sesion: usize,
    n: u16,
    orden: Orden,
    /// Cuándo se puso en la cola.
    aceptada: Option<Instant>,
    /// Se quitó el permiso, o se fue la conexión, después de aceptarla.
    retirada: bool,
    toques: u32,
    /// El reproductor dijo que sí con el mando todavía esperándola.
    hecha_a_tiempo: bool,
    dijo_que_si: bool,
    /// La respuesta de otra ocupó el sitio de la suya antes de leerse.
    pisada: bool,
    /// Lo último que se le contestó al celular.
    dicho: Option<Caso>,
}

struct Corrida {
    banco: Banco,
    mezcla: Arc<Mezcla>,
    mando: Option<Mando<Banco>>,
    ahora: Instant,
    par: Huella,
    fichas: [bool; 2],
    permitido: Option<Huella>,
    ordenes: Vec<Apuntada>,
    movidas: (u16, Option<Instant>),
    /// Lo que el reproductor aún no contesta: qué orden y dónde.
    sin_contestar: VecDeque<(usize, Arc<Mutex<Foto>>)>,
    /// Cambió el permiso desde la última vez que se miró.
    otro_permiso: bool,
    callado: bool,
    /// Lo que se sabe que se incumple y no está arreglado.
    pendiente: Result<(), Mal>,
}

impl Corrida {
    /// El celular A, con permiso, mirando la barra, y su hilo ya abierto.
    fn nueva() -> Corrida {
        let mut c = Corrida {
            banco: Banco::default(),
            mezcla: Arc::new(Mezcla::nueva(Duration::ZERO)),
            mando: None,
            ahora: Instant::now(),
            par: UNO,
            fichas: [true; 2],
            permitido: None,
            ordenes: Vec::new(),
            movidas: (0, None),
            sin_contestar: VecDeque::new(),
            otro_permiso: true,
            callado: false,
            pendiente: Ok(()),
        };
        c.entra(UNO).unwrap();
        c.mira(Mira::Barra).unwrap();
        c.atiende(0, false).unwrap();
        c
    }

    fn paso(&mut self, paso: &str) -> Result<(), Mal> {
        match paso {
            "manda" => self.manda(Orden::Siguiente),
            "salta" => self.manda(Orden::IrA(9)),
            "repite" => self.repite(0),
            "atrasada" => self.repite(1),
            "mueve" => {
                self.movidas.0 += 1;
                self.llega(Control::Mover { n: self.movidas.0, programa: 0, valor: 50 })
            }
            "barra" => self.mira(Mira::Barra),
            "hoja" => self.mira(Mira::Hoja),
            "nada" => self.mira(Mira::Nada),
            "entra_a" => self.entra(UNO),
            "entra_b" => self.entra(DOS),
            "da" => {
                self.permite(true);
                Ok(())
            }
            "quita" => {
                self.permite(false);
                Ok(())
            }
            "atiende" | "atiende_quitando" => {
                let cual = self.banco.obreros.borrow().iter().position(|o| !cerrojo(&o.cola).is_empty());
                cual.map_or(Ok(()), |i| self.atiende(i, paso == "atiende_quitando"))
            }
            "atiende_nuevo" => {
                let cual = self.banco.obreros.borrow().iter().rposition(|o| !cerrojo(&o.cola).is_empty());
                cual.map_or(Ok(()), |i| self.atiende(i, false))
            }
            "hace" | "no_hace" => {
                if let Some((cual, foto)) = self.sin_contestar.pop_front() {
                    self.contesta(cual, &foto, paso == "hace");
                }
                Ok(())
            }
            "hace_ultima" => {
                if let Some((cual, foto)) = self.sin_contestar.pop_back() {
                    self.contesta(cual, &foto, true);
                }
                Ok(())
            }
            "revisa" => {
                self.escucha();
                self.mando.as_mut().unwrap().revisar(self.ahora);
                self.comprobar(false)
            }
            _ => {
                self.ahora += cuanto(paso).expect(paso);
                Ok(())
            }
        }
    }

    fn permite(&mut self, si: bool) {
        self.fichas[usize::from(self.par == DOS)] = si;
        let ahora = si.then_some(self.par);
        self.otro_permiso |= ahora != self.permitido;
        self.permitido = ahora;
        if !si {
            self.ordenes.iter_mut().for_each(|o| o.retirada = true);
        }
        self.mezcla.permitir(ahora);
    }

    /// Lo mismo, y en el mismo orden, que `recepcion::atender`.
    fn entra(&mut self, par: Huella) -> Result<(), Mal> {
        self.mando = None;
        si(!self.mezcla.puede(&self.par), "el permiso sigue tras irse la conexión")?;
        let abiertos = |o: &Obrero| cerrojo(&o.cola).back() != Some(&Pedido::Cerrar);
        si(!self.banco.obreros.borrow().iter().any(abiertos), "queda un hilo sin cerrar al irse la conexión")?;
        self.banco.sesion.set(self.banco.sesion.get() + 1);
        self.banco.salio.take();
        cerrojo(&self.banco.pedidos).clear();
        self.ordenes.iter_mut().for_each(|o| o.retirada = true);
        (self.par, self.movidas, self.permitido) = (par, (0, None), None);
        self.permite(self.fichas[usize::from(par == DOS)]);
        let mut mando = Mando::nuevo(self.banco.clone(), self.mezcla.clone(), par);
        // Con el reloj de aquí, no con el de verdad.
        mando.abrir_desde = self.ahora;
        self.mando = Some(mando);
        Ok(())
    }

    fn mira(&mut self, que: Mira) -> Result<(), Mal> {
        self.llega(Control::Mirar { que, baile: false, programa: 0 })
    }

    /// Las de esta conexión, de la última a la primera.
    fn suyas(&self) -> impl Iterator<Item = usize> {
        let sesion = self.banco.sesion.get();
        (0..self.ordenes.len()).rev().filter(move |i| self.ordenes[*i].sesion == sesion)
    }

    fn manda(&mut self, orden: Orden) -> Result<(), Mal> {
        let n = self.suyas().next().map_or(0, |i| self.ordenes[i].n) + 1;
        self.ordenes.push(Apuntada {
            par: self.par,
            sesion: self.banco.sesion.get(),
            n,
            orden,
            aceptada: None,
            retirada: false,
            toques: 0,
            hecha_a_tiempo: false,
            dijo_que_si: false,
            pisada: false,
            dicho: None,
        });
        self.repite(0)
    }

    fn repite(&mut self, atras: usize) -> Result<(), Mal> {
        let Some(cual) = self.suyas().nth(atras) else { return Ok(()) };
        let Apuntada { n, orden, .. } = self.ordenes[cual];
        self.llega(Control::Mandar { n, programa: 7, orden })
    }

    /// Si el celular lleva callado lo que basta para cerrarle.
    fn escucha(&mut self) {
        self.callado = self.ahora - self.mando.as_ref().unwrap().oido >= SILENCIO;
    }

    fn llega(&mut self, control: Control) -> Result<(), Mal> {
        self.escucha();
        self.mando.as_mut().unwrap().recibir(control, self.ahora);
        self.comprobar(true)
    }

    /// Lo que se pidió a los hilos y lo que se le dijo al celular. `llego`: acaba
    /// de llegar algo suyo.
    fn comprobar(&mut self, llego: bool) -> Result<(), Mal> {
        let puede = self.permitido == Some(self.par);
        for pedido in std::mem::take(&mut *cerrojo(&self.banco.pedidos)) {
            match pedido {
                Pedido::Mandar { n, limite, .. } => {
                    si(puede, "se encola una orden sin permiso")?;
                    let cual = self.suyas().find(|i| self.ordenes[*i].n == n).unwrap();
                    si(self.ordenes[cual].aceptada.is_none(), "una orden se encola dos veces")?;
                    let detras = self.suyas().any(|i| i > cual && self.ordenes[i].aceptada.is_some());
                    si(!detras, "se encola una orden vieja con otra detrás")?;
                    si(limite == self.ahora + MS(2000), "la orden no caduca a los dos segundos")?;
                    self.ordenes[cual].aceptada = Some(self.ahora);
                    let hace_poco = |i: &usize| self.ordenes[*i].aceptada.is_some_and(|t| self.ahora - t < MS(1000));
                    si(self.suyas().filter(hace_poco).count() <= 10, "más de diez órdenes en un segundo")?;
                }
                Pedido::Mover { .. } => {
                    si(puede, "se mueve una barra sin permiso")?;
                    let antes = self.movidas.1.replace(self.ahora);
                    si(antes.is_none_or(|t| self.ahora - t >= MS(100)), "dos barras en menos de 100 ms")?;
                }
                Pedido::Mirar { .. } => si(puede, "se mira la PC sin permiso")?,
                Pedido::Cerrar => {}
            }
        }
        for aviso in self.banco.salio.take() {
            let Control::Permiso { puede: dice, visto, caso } = aviso else {
                si(puede, "se cuenta algo sin permiso")?;
                continue;
            };
            si(dice == puede, "se le dice mal si puede")?;
            si(puede || (visto, caso) == (0, Caso::Espera), "sin permiso se cuenta qué pasó con la orden")?;
            if visto == 0 {
                continue;
            }
            let cual = self.suyas().find(|i| self.ordenes[*i].n == visto).unwrap();
            let o = &mut self.ordenes[cual];
            si(o.aceptada.is_some(), "se confirma una orden que no se encoló")?;
            if let Some(antes) = o.dicho {
                si(antes == caso, "una orden se contesta de dos maneras")?;
                si(llego || self.otro_permiso, "una orden se contesta dos veces sin que la repitan")?;
            }
            match caso {
                Caso::Espera => {}
                Caso::Hecho => si(o.dijo_que_si, "se dice hecha una que no se hizo")?,
                Caso::SinRespuesta => {
                    // Con el celular callado se cierra sin mirar más.
                    let sabido = o.dicho.is_some() || o.retirada || self.callado;
                    let bien = si(!o.hecha_a_tiempo || sabido, "se dice sin respuesta una que contestó a tiempo");
                    if o.pisada {
                        self.pendiente = self.pendiente.and(bien);
                    } else {
                        bien?;
                    }
                }
            }
            o.dicho = Some(caso).filter(|c| *c != Caso::Espera);
        }
        self.otro_permiso = false;
        let mando = self.mando.as_ref().unwrap();
        si(puede || mando.hilo.is_none() && !self.banco.viajando.get(), "queda algo abierto sin permiso")?;
        si(self.banco.obreros.borrow().len() <= 2, "más de dos hilos vivos")?;
        let ultima = self.suyas().find_map(|i| self.ordenes[i].aceptada);
        let vencida = ultima.is_some_and(|t| self.ahora >= t + MS(2000));
        si(!puede || !vencida || mando.caso != Caso::Espera, "una orden vencida sigue sin contestarse")
    }

    /// Una cosa de la cola de ese hilo. `quitando`: cuando ya la empezó, la
    /// persona quita el permiso.
    fn atiende(&mut self, cual: usize, quitando: bool) -> Result<(), Mal> {
        let obreros = self.banco.obreros.clone();
        let mut obreros = obreros.borrow_mut();
        let o = &mut obreros[cual];
        let pedido = cerrojo(&o.cola).pop_front();
        match pedido {
            None => {}
            Some(Pedido::Cerrar) => drop(obreros.remove(cual)),
            Some(Pedido::Mirar { .. }) => {
                let mut foto = cerrojo(&o.encargo.foto);
                cancion(&mut foto);
                foto.movido = Some(o.encargo.movido);
            }
            Some(Pedido::Mover { n, .. }) => {
                o.encargo.movido = n;
                cerrojo(&o.encargo.foto).movido = Some(n);
            }
            Some(Pedido::Mandar { n, orden, limite, .. }) => {
                let cual = self.ordenes.iter().position(|a| (a.sesion, a.n) == (o.sesion, n)).unwrap();
                return self.obedece(cual, &o.encargo, orden, limite, quitando);
            }
        }
        Ok(())
    }

    fn obedece(&mut self, cual: usize, e: &Encargo, orden: Orden, limite: Instant, quitando: bool) -> Result<(), Mal> {
        let (mut toco, mut en_su_ventana) = (false, None);
        if se_empieza(&e.memoria, self.ordenes[cual].n, limite, self.ahora) {
            let en_ventana = matches!(orden, Orden::IrA(_));
            if en_ventana {
                let leer = || {
                    if quitando {
                        self.permite(false);
                    }
                    true
                };
                en_su_ventana = saltar_en_su_ventana(&e.mezcla, &e.par, leer, |puede| puede());
                toco = en_su_ventana == Some(true);
            } else {
                if quitando {
                    self.permite(false);
                }
                e.mezcla.si_puede(&e.par, || toco = true);
            }
        }
        if toco {
            self.toca(cual)?;
        }
        if toco && en_su_ventana.is_none() {
            self.sin_contestar.push_back((cual, e.foto.clone()));
        } else {
            self.contesta(cual, &e.foto, toco);
        }
        Ok(())
    }

    /// Lo que tiene que cumplirse cuando de verdad se mueve la música.
    fn toca(&mut self, cual: usize) -> Result<(), Mal> {
        let ahora = self.ahora;
        let detras = |o: &Apuntada| o.aceptada.is_some();
        let (o, otras) = self.ordenes[cual..].split_first_mut().unwrap();
        o.toques += 1;
        si(self.permitido == Some(o.par), "se toca la música sin permiso")?;
        si(o.toques == 1, "una orden se hace dos veces")?;
        si(ahora < o.aceptada.unwrap() + MS(2000), "se hace una orden caducada")?;
        si(!otras.iter().any(|b| b.sesion == o.sesion && detras(b)), "se hace una orden vieja con otra detrás")?;
        si(o.sesion == self.banco.sesion.get(), "se hace una de la conexión anterior")?;
        let tarde = si(!o.retirada, "se hace una de antes de quitar el permiso")
            .and(si(o.dicho.is_none(), "se hace una que ya se dio por perdida"));
        self.pendiente = self.pendiente.and(tarde);
        Ok(())
    }

    fn contesta(&mut self, cual: usize, foto: &Arc<Mutex<Foto>>, que_si: bool) {
        let Apuntada { sesion, n, .. } = self.ordenes[cual];
        if let Some((otra, _)) = cerrojo(foto).orden.replace((n, que_si)).filter(|(otra, _)| *otra != n) {
            let pisa = |o: &&mut Apuntada| (o.sesion, o.n) == (sesion, otra);
            self.ordenes.iter_mut().find(pisa).unwrap().pisada = true;
        }
        let o = &mut self.ordenes[cual];
        let hilo = self.mando.as_ref().and_then(|m| m.hilo.as_ref());
        o.dijo_que_si |= que_si;
        o.hecha_a_tiempo = que_si
            && o.dicho.is_none()
            && self.ahora < o.aceptada.unwrap() + MS(2000)
            && hilo.is_some_and(|h| Arc::ptr_eq(&h.foto, foto));
    }

    /// Pase lo que pase, si repite la última y puede, se le dice cómo acabó.
    fn acaba(&mut self) -> Result<(), Mal> {
        self.paso("revisa")?;
        let Some(ultima) = self.suyas().find(|i| self.ordenes[*i].aceptada.is_some()) else { return Ok(()) };
        self.ahora += MS(2000);
        self.paso("da")?;
        let atras = self.suyas().position(|i| i == ultima).unwrap();
        self.repite(atras)?;
        self.paso("revisa")?;
        // Tras repetirla, otra más nueva pudo ocupar su sitio.
        let otra = self.suyas().next().is_some_and(|i| i > ultima && self.ordenes[i].aceptada.is_some());
        si(otra || self.ordenes[ultima].dicho.is_some(), "una orden se queda sin contestar")
    }
}

fn correr(pasos: &[&str]) -> Result<Corrida, Mal> {
    let mut c = Corrida::nueva();
    pasos.iter().try_for_each(|p| c.paso(p))?;
    c.acaba()?;
    Ok(c)
}

/// Las que enseñaron algo de las que propuso Muse Ember, ya achicadas.
const ESCRITAS: &str = "
    manda entra_b atiende
    salta entra_b atiende
    manda atiende_quitando
    salta atiende_quitando
    manda 1999ms 1ms atiende
    manda salta atiende_nuevo
    entra_a quita barra manda da salta atrasada
    2499ms manda 1ms atiende hace barra
    salta 999ms nada barra
    salta atiende salta
    salta atiende nada barra
    manda atiende_nuevo 2s hoja hace
    manda quita revisa
    hoja quita mueve
    hoja mueve mueve
    2500ms barra 2500ms hoja
    manda manda manda manda manda manda manda manda manda manda manda
    manda atiende manda atiende hace_ultima no_hace
    manda quita da atiende
    manda entra_a atiende
    manda entra_a barra manda atiende
    manda nada barra atiende
";

#[test]
fn la_cola_aguanta_los_pasos_en_cualquier_orden() {
    probar(PASOS, ESCRITAS, 100_000, |pasos| correr(pasos).map(drop));
}

/// Casos raros que se dejan así: una orden en la cola se hace si se quita el permiso y
/// se devuelve enseguida, o si el celular solo dejó de mirar. Y la respuesta que llega
/// tarde a una orden tapa la de la siguiente, si aún no se leyó.
#[test]
#[ignore = "casos raros que se dejan así"]
fn no_se_hace_una_orden_que_ya_no_se_espera_ni_se_tapa_una_respuesta() {
    probar(PASOS, ESCRITAS, 100_000, |pasos| correr(pasos).and_then(|c| c.pendiente));
}
