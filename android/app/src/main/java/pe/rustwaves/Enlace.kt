package pe.rustwaves

import android.content.Context
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.SystemClock
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/** Algo que la pantalla debe contar. */
enum class Aviso { LLAMADA, MICROFONO, EMPAREJAR, LECTOR, PERMISO_RED, PERMISO_MICROFONO, PERMISO_COPIAR, PARLANTE }

/**
 * La conexión abierta y lo que se ve de ella. La comparten la pantalla y el
 * micrófono, y sobrevive a que la pantalla se cierre mientras se habla.
 */
object Enlace {
    /** Cuánto se ignora un micrófono caído que Android aún lista. */
    private const val ESPERA = 15_000L

    /** Como terminan los fallos del enlace cuando la PC no contesta. */
    private val SIN_RESPUESTA = listOf("se agotó el plazo", "la otra parte dejó de responder")

    /** Abrir y cerrar, de a uno y fuera del hilo de la pantalla. */
    private val turno = Executors.newSingleThreadExecutor()

    /**
     * Abrir y soltar el micrófono, lo que suena y lo que se copia, de a uno y
     * fuera del hilo de la pantalla: Android puede tardar en devolverlo. Lo
     * siguiente no empieza hasta que acabó lo anterior.
     */
    val sonido: Executor = Executors.newSingleThreadExecutor()

    @Volatile var id = 0L
        private set

    /** Un código leído: su número en Rust y si ya no se quiere. Lo crea y lo cancela el hilo de la pantalla. */
    private class Intento(val cual: Long) {
        @Volatile var cancelado = false
    }

    /** El último; `null` cuando acaba. */
    @Volatile private var intento: Intento? = null

    @Volatile var ocupado = false
        private set

    /** Se está emparejando y nadie lo ha cancelado: tras cancelar, lo que se ve es lo de antes. */
    val emparejando get() = ocupado && intento?.cancelado != true

    /** Lo que hay que escribir en la PC, como lo da [Nativo.intentoNumero]; -1, nada. */
    val numero: Long
        get() = intento?.takeUnless { it.cancelado }?.let { Nativo.intentoNumero(it.cual) } ?: -1L

    /** Por qué no se emparejó, hasta que la pantalla lo cuenta y se cierra. */
    @Volatile var noEntro: NoEntro? = null

    @Volatile var aviso: Aviso? = null

    /** Lo que dijo el sistema al fallar [aviso]. */
    @Volatile var detalle: String? = null

    /** La PC emparejada («huella dirección»), para mostrarla. */
    @Volatile var pc: String? = null

    /** Hay una PC guardada, pero su identidad ya no se puede abrir: toca emparejar otra vez. */
    @Volatile var sinLlave = false
        private set

    /** Donde se guarda la dirección que sirve; se pone al abrir. */
    private var boveda: Boveda? = null

    /** Lo último guardado de la PC, entero: su dirección, las demás y su nombre. */
    @Volatile private var guardado: String? = null

    /** Se acaba de emparejar. */
    @Volatile var recien = false

    /** Ya se abrió sola «Cómo se usa» desde que se emparejó: Android puede rehacer la pantalla. */
    @Volatile var guiaPuesta = false

    @Volatile var hablando = false

    /** Se tocó el micrófono y Android aún lo está abriendo: todavía no entra voz. */
    @Volatile var abriendo = false

    /** Suena aquí lo de la PC. */
    @Volatile var oyendo = false

    /** Las bandas de lo de la PC, como las da [Nativo.ondaPc], para dibujarlo. */
    @Volatile var ondaPc = 0L

    /** Se envía a la PC lo que suena aquí. */
    @Volatile var enviando = false

    /** El envío se cortó sin que nadie lo pidiera. */
    @Volatile var envioCortado = false

    /** Mientras se envía, el volumen de medios está en 0: aquí no suena. */
    @Volatile var envioSilenciado = false

    /** Las bandas de lo que se envía, como las da [Nativo.ondaPc], para dibujarlo. */
    @Volatile var ondaEnvio = 0L

    /** La app que no deja copiar su sonido; vacío, no se sabe cuál; `null`, ninguna. */
    @Volatile var negada: String? = null
        private set

    /** De qué se envía, como se le contó a la PC; `null` si no se envía. */
    private var fuente: String? = null

    /** Le cuenta a la PC qué se le envía (`null`, ya nada; vacío, todo), solo si cambió. */
    @Synchronized
    fun contarEnvio(deQue: String?, sinCopiar: String?) {
        if (deQue == fuente && sinCopiar == negada) return
        fuente = deQue
        negada = sinCopiar
        if (id != 0L) avisarEnvio()
    }

    private fun avisarEnvio() = Nativo.avisarEnvio(id, fuente != null, fuente.orEmpty(), negada != null, negada.orEmpty())

    /** -1 la PC no ha dicho qué es, 0 no sabe tocar lo del celular, 1 sí. */
    val sabeRecibir: Int
        get() = if (id == 0L) -1 else Nativo.sabeRecibir(id)

    /** En la PC tocaron «Parar». Solo vale mientras se envía. */
    val pideParar: Boolean
        get() = id != 0L && Nativo.recibe(id) and 2 != 0

    /** -1 la PC no ha dicho qué es, 0 no deja que el celular mueva su volumen, 1 sí. */
    val sabeVolumen: Int
        get() = if (id == 0L) -1 else Nativo.sabeVolumen(id)

    /** Sube o baja esos pasos lo que suena en la PC. */
    fun moverVolumen(pasos: Int) {
        if (id != 0L) Nativo.moverVolumen(id, pasos)
    }

    /** La pantalla está a la vista. Sin ella y sin nada más que la use no queda conexión. */
    @Volatile var visible = false

    /** Se dejó de ver solo porque se apagó la pantalla: al desbloquear vuelve sola. */
    @Volatile var debajo = false

    /** Se habla, se escucha o se envía. */
    val enMarcha: Boolean
        get() = hablando || oyendo || enviando

    /** [Toque] la sostiene mientras conecta y enciende el micrófono desde el botón rápido. */
    /** El último sonido entre los dos, de ida o de vuelta, se paró en el celular y no en la PC. */
    @Volatile var paroAqui = false

    @Volatile var sostenida = false

    /** La música de la PC está en la barra del sistema ([Mando]). Mantiene la conexión, no la abre. */
    @Volatile var controlando = false

    /** La PC puede manejar la música de aquí ([Obediencia]). También la mantiene, sin abrirla. */
    @Volatile var obedeciendo = false

    /** Se envía o se recibe algo ([Traspaso]). También la mantiene, sin abrirla. */
    @Volatile var traspasando = false

    /** La usa un servicio: Android no duerme la app aunque no se vea. */
    val conServicio: Boolean
        get() = enMarcha || controlando || obedeciendo || traspasando

    /** Alguien la usa: sin esto no se abre ni se mantiene. Una pregunta sin contestar la mantiene su minuto. */
    private val usada: Boolean
        get() = visible || sostenida || abriendo || conServicio || id != 0L && Traspaso.ver()?.sinContestar == true

    /** Cambia si se recibe lo que envía esta PC. Vale desde ya. */
    @Synchronized
    fun recibir(context: Context, quiere: Boolean) {
        val suya = Boveda(context)
        suya.recibir = quiere
        permitir(suya)
    }

    /** Rust recuerda el permiso de cada PC, no el del cliente: se le dice antes de que pueda ofrecer algo. */
    @Synchronized
    private fun permitir(suya: Boveda) {
        guardado?.let { Nativo.traspasoPermitir(it, suya.recibir) }
    }

    /** -1 la PC no ha dicho qué es, 0 dice que no tiene parlante, 1 que sí. */
    val sabeParlante: Int
        get() = if (id == 0L) -1 else Nativo.sabeParlante(id)

    /** -1 la PC no sabe mandar su sonido (o no hay conexión), 0 no lo manda, 1 sí. */
    val parlante: Int
        get() = if (id == 0L) -1 else Nativo.parlante(id)

    /** Pide a la PC su sonido, o que deje de mandarlo. */
    fun oir(quiere: Boolean) {
        if (id != 0L) Nativo.oir(id, quiere)
    }

    /** -1 la PC no sabe callarse (o no hay conexión), 0 suena en los dos, 1 solo aquí. */
    val soloCelular: Int
        get() = if (id == 0L) -1 else Nativo.soloCelular(id)

    /** La versión de la PC, o vacío si no la ha dicho. */
    val versionPc: String
        get() = if (id == 0L) "" else Nativo.versionPc(id)

    /** Si la PC conectada es de antes de `cual`. Una 0.4.0 o más vieja nunca dice su versión. */
    fun pcAnteriorA(cual: String): Boolean {
        if (estado != Nativo.CONECTADO) return false
        val suya = versionPc
        return if (suya.isEmpty()) mirarPc() and Nativo.PC_DICHO != 0L else anterior(suya, cual)
    }

    /** La batería de la PC; `null` sin conexión buena, sin dato o si no tiene. */
    val bateriaPc: Bateria?
        get() = Bateria.de(if (id == 0L) -1 else Nativo.bateriaPc(id))

    /** Las baterías que ve la PC, la de este celular la primera; vacía sin cliente o sin dato. */
    @Volatile var baterias = emptyList<BateriaAqui>()
        private set

    /** La batería de este celular se mira solo mientras hay un cliente abierto. */
    private var oidoBateria: OidoBateria? = null

    /** Las de sus aparatos, igual. */
    @Volatile private var oidoAparatos: OidoAparatos? = null

    /** Pregunta otra vez por los aparatos: pudo darse el permiso. */
    fun mirarAparatos() {
        oidoAparatos?.releer()
    }

    /**
     * Cambia la de este celular (`propia`) o las de sus aparatos y, si es otra
     * cosa, se lo cuenta a la PC. Lo que llegue de un cliente ya soltado no vale.
     */
    @Synchronized
    private fun contarBaterias(suyo: Long, propia: Boolean, nuevas: List<BateriaAqui>) {
        if (suyo != id) return
        val otras = baterias.filter { (it.clase == BateriaAqui.CELULAR) != propia }
        val todas = if (propia) nuevas + otras else otras + nuevas
        if (todas == baterias) return
        baterias = todas
        val numeros = todas.flatMap { it.numeros().asList() }.toIntArray()
        Nativo.avisarBaterias(suyo, numeros, todas.map { it.nombre }.toTypedArray())
    }

    /** El wifi, igual. */
    @Volatile private var oidoRed: OidoRed? = null

    /** Se llegaba a la PC por el wifi, y no por un cable ni por la zona wifi de este celular. */
    @Volatile private var porWifi = false
    private var enlazada = false

    /** Qué le pasa al wifi, si es por él por donde se llegaba a la PC. */
    val red: Red
        get() = if (porWifi) oidoRed?.como(ipDe(guardado.orEmpty())) ?: Red.BIEN else Red.BIEN

    private val regreso = Regreso()

    /** El nombre por el que se la busca; vacío si no se sabe. */
    val nombrePc: String
        get() = if (id == 0L) "" else Nativo.nombrePc(id)

    /** Cómo va la búsqueda de un toque, como la da [Nativo.busqueda]. */
    val busqueda: Int
        get() = if (id == 0L) 0 else Nativo.busqueda(id)

    fun buscar() {
        if (id != 0L) Nativo.buscar(id)
    }

    fun pararBusqueda() {
        if (id != 0L) Nativo.pararBusqueda(id)
    }

    /** Por qué se había ido la PC, hasta que la pantalla lo cuenta. */
    @Volatile var motivo: Motivo? = null

    fun callar(quiere: Boolean) {
        if (id != 0L) Nativo.callar(id, quiere)
    }

    /** Lo que suena en la PC, por app; `null` si la PC no sabe mandarlo así. */
    val listaPc: ListaPc?
        get() = ListaPc.de(if (id == 0L) "" else Nativo.apps(id))

    /** Pide oír todo, o solo estas apps. */
    fun elegir(porApp: Boolean, ids: List<Int>) {
        if (id != 0L) Nativo.elegir(id, porApp, ids.joinToString(","))
    }

    // --- Controlar la PC. Se mira desde el hilo de la pantalla. ---

    /** Lo último que contó la PC de lo que se controla; `null` sin conexión o sin mirarlo. */
    var control: EnControl? = null
        private set

    /**
     * Le dice a la PC qué se está mirando, y si hace falta el baile de lo que
     * suena, y deja en [control] lo que ella contó. El programa elegido lo
     * recuerda Rust: -1 deja el que hay.
     */
    fun mirarControl(que: Mira, baile: Boolean = false) {
        val suyo = id
        if (suyo != 0L) Nativo.controlMirar(suyo, que.ordinal, baile, -1)
        control = if (suyo == 0L || que == Mira.NADA) null else EnControl.de(Nativo.control(suyo))
    }

    /** Qué programa se controla desde ahora. No pausa a los demás. */
    fun elegirPrograma(cual: Int) {
        if (id != 0L) Nativo.controlMirar(id, Mira.HOJA.ordinal, false, cual)
    }

    /** Las seis bandas de lo que suena en la PC, empaquetadas como [ondaPc]; 0 si no llegan. */
    fun baile() = if (id == 0L) 0L else Nativo.controlBaile(id)

    /** Una orden a la música de ese programa. */
    fun mandarPc(cual: Int, orden: OrdenPc) {
        if (id != 0L) Nativo.controlMandar(id, cual, orden.ordinal)
    }

    /** Lleva la canción de ese programa a `ms`. */
    fun saltarPc(cual: Int, ms: Long) {
        if (id != 0L) Nativo.controlSaltar(id, cual, ms)
    }

    /** Mueve el volumen de ese programa; 0, el de toda la PC. */
    fun moverPc(cual: Int, valor: Int) {
        if (id != 0L) Nativo.controlMover(id, cual, valor)
    }

    /** La carátula de ese número (JPEG), si ya llegó. */
    fun caratula(numero: Int): ByteArray? = if (id == 0L) null else Nativo.controlCaratula(id, numero)

    /** Android le dio el micrófono a otro. */
    @Volatile var silenciado = false

    /** La PC silencia la voz, según lo último que dijo. */
    @Volatile var mudo = false
        private set

    /** Por cuánto se multiplica la voz antes de enviarla. */
    @Volatile var ganancia = 1f

    // La última trama de la voz, para dibujarla: su fuerza (0 a 1) y sus
    // bandas, como las da [Nativo.ondaVoz].
    @Volatile var rms = 0f
    @Volatile var ondaVoz = 0L

    /** La PC dice que la voz suena en las aplicaciones y no en los altavoces. */
    @Volatile var apps = true
        private set

    /** Si la PC sabe limpiar la voz y acercarla: una de antes, no. */
    @Volatile var mejora = true
        private set

    private var mic = Nativo.MIC_APAGADO

    /** Lo que se cayó mientras se hablaba ([Nativo.CABLE] o [Nativo.BLUETOOTH]); 0, nada. */
    @Volatile var caido = 0
        private set
    private var caidoEn = 0L

    /** Lo caído ya desapareció de la lista: si está, es que volvió. */
    private var fuera = false

    /** El Bluetooth elegido no estaba al empezar a hablar. */
    private var pendiente = false

    /** Por dónde entra la voz de verdad; -1 si no se habla. */
    @Volatile var enUso = -1

    /** Hace rato que no entra nada. */
    @Volatile var sinSonido = false

    /** Lo último contado a la PC del micrófono: clase, respaldo y nombre. */
    private var microfono: Triple<Int, Boolean, String>? = null

    /** Qué micrófono toca ahora, como lo da [Nativo.elegirMicrofono]. */
    @Synchronized
    fun eleccion(context: Context): Int {
        val audio = context.getSystemService(AudioManager::class.java)
        var cable = Entradas.buscar(audio, Nativo.CABLE) != null
        var bluetooth = Entradas.buscar(audio, Nativo.BLUETOOTH) != null
        if (caido != 0) {
            if (!(if (caido == Nativo.CABLE) cable else bluetooth)) {
                fuera = true
            } else if (!fuera && SystemClock.elapsedRealtime() - caidoEn < ESPERA) {
                // Recién caído, Android aún puede listarlo: no ha vuelto.
                if (caido == Nativo.CABLE) cable = false else bluetooth = false
            }
        }
        val elegido = Nativo.elegirMicrofono(Ajustes.microfono, cable, bluetooth, caido, pendiente)
        caido = elegido shr 5 and 3
        return elegido
    }

    @Synchronized
    fun caer(clase: Int) {
        caido = clase
        caidoEn = SystemClock.elapsedRealtime()
        fuera = false
    }

    /** El Bluetooth elegido no está: cuando llegue se ofrece, no entra solo. */
    @Synchronized
    fun aplazar() {
        pendiente = true
    }

    /** La persona eligió o pidió volver: ya no hay nada caído ni aplazado. */
    @Synchronized
    fun levantar() {
        caido = 0
        pendiente = false
    }

    /** Le cuenta a la PC con qué micrófono se escucha, solo si cambió. */
    @Synchronized
    fun contarMicrofono(clase: Int, respaldo: Boolean, nombre: String) {
        val nuevo = Triple(clase, respaldo, nombre)
        if (nuevo == microfono) return
        microfono = nuevo
        if (id != 0L) Nativo.avisarMicrofono(id, clase, respaldo, nombre)
    }

    /**
     * Llamada entrando o en curso, del teléfono o de otra app. Mientras dure no
     * se habla: el micrófono es de la llamada.
     */
    fun hayLlamada(context: Context) =
        context.getSystemService(AudioManager::class.java).mode != AudioManager.MODE_NORMAL

    /**
     * La llamada va por el Bluetooth de siempre, que con el micrófono abierto baja
     * la calidad de todo. Antes de Android 12 no se puede saber.
     */
    fun porBluetooth(context: Context) = Build.VERSION.SDK_INT >= 31 &&
        context.getSystemService(AudioManager::class.java).communicationDevice?.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO

    val estado: Int
        get() = if (id == 0L) Nativo.SIN_CLIENTE else Nativo.estado(id)

    /** Le cuenta a la PC cómo está el micrófono, solo si cambió. */
    @Synchronized
    fun contar(nuevo: Int) {
        if (nuevo == mic) return
        mic = nuevo
        if (id != 0L) Nativo.avisar(id, mic, Build.MODEL)
    }

    private fun calidad(kbit: Int) {
        if (id != 0L) Nativo.calidad(id, kbit * 1000)
    }

    /**
     * Lo que dice la PC, como lo da [Nativo.pc] (0 sin PC), y aplica aquí lo
     * que toca de la voz. Nada de esto enciende el micrófono.
     */
    @Synchronized
    fun mirarPc(): Long {
        // Antes que lo guardado: al decir que conectó, la dirección ya es la buena.
        val como = estado
        recordar()
        if (pc != null) mirarRegreso(como)
        val dicho = if (como == Nativo.CONECTADO) Nativo.pc(id) else 0L
        val calla = (dicho and 15).toInt() == Nativo.PC_SILENCIA
        if (calla != mudo) {
            mudo = calla
            BotonRapido.reflejar()
        }
        if (dicho and Nativo.PC_DICHO != 0L) {
            apps = dicho and Nativo.PC_APPS != 0L
            mejora = dicho and Nativo.PC_MEJORA != 0L
            val voz = Voz.desempacar(dicho ushr 16)
            val antes = Ajustes.voz
            if (voz != antes) {
                Ajustes.voz = voz
                if (voz.kbit != antes.kbit) calidad(voz.kbit)
            }
        }
        return dicho
    }

    /** Anota el corte y, al volver, por qué fue. */
    private fun mirarRegreso(como: Int) {
        val guardada = guardado.orEmpty()
        val conectada = como == Nativo.CONECTADO
        // Se decide al conectar: perdido el wifi, la dirección ya no cabe en él.
        if (conectada) porWifi = enlazada && porWifi || oidoRed?.cabe(ipDe(guardada)) == true
        enlazada = conectada
        val flojo = { porWifi && oidoRed?.debil == true }
        regreso.mirar(como, guardada, { Nativo.dePc(id) }, { Nativo.callada(id) }, flojo)?.let { motivo = it }
    }

    /** Pide a la PC los `campos` de `voz`; se ven ya, antes de que conteste. */
    fun pedir(campos: Int, voz: Voz) {
        if (id != 0L) Nativo.pedir(id, campos, voz.empacar())
        mirarPc()
    }

    /** Vuelve a conectar con la PC guardada, si hay y no hay ya un cliente que sirva. */
    fun conectar(context: Context, denuevo: Boolean = false) {
        val app = context.applicationContext
        sinLlave = false
        turno.execute {
            // Sin pantalla y sin nada en marcha no se abre nada.
            if (!usada) return@execute
            if (id != 0L && !denuevo && !yaBusco(estado, enMarcha)) return@execute
            soltar()
            val guardada = Boveda(app).also { boveda = it }
            val suya = guardada.leer()
            if (suya == null) {
                sinLlave = guardada.pc != null
                pc = null
                return@execute
            }
            // Sin pantalla (el botón rápido) también hay que saber cuál era.
            pc = suya.pc
            guardado = suya.direcciones
            regreso.recordar(suya.direcciones)
            permitir(guardada)
            runCatching { abrir(app, Nativo.reconectar(suya.identidad, suya.direcciones)) }
                .onFailure { fallo(Aviso.EMPAREJAR, it) }
        }
    }

    fun emparejar(context: Context, qr: String) {
        val app = context.applicationContext
        val suyo = empezarIntento()
        turno.execute {
            val guardada = Boveda(app).also { boveda = it }
            var pedido = false
            val fin = runCatching {
                // Antes se suelta la anterior, para no reemplazarse a sí mismo.
                soltar()
                val antes = guardada.leer()
                val identidad = antes?.identidad ?: Nativo.identidadNueva()
                pedido = true
                val partes = Nativo.emparejar(suyo.cual, identidad, qr, antes?.direcciones.orEmpty(), Build.MODEL).split(" ", limit = 2)
                val cliente = partes[0].toLong()
                if (cliente == 0L) return@runCatching NoEntro.de(partes[1])
                if (suyo.cancelado) {
                    // La PC ya había dicho que sí.
                    Nativo.cerrar(cliente)
                    return@runCatching null
                }
                // Antes de abrirla: lo que se le permitió a la PC de antes no vale para esta.
                guardada.musica = false
                // A la misma, si se le dijo que no, sigue siendo que no.
                if (antes?.pc?.substringBefore(' ') != partes[1].substringBefore(' ')) {
                    guardada.recibir = true
                    guardada.yaRecibio = false
                }
                guardado = partes[1]
                permitir(guardada)
                abrir(app, cliente)
                guardada.guardar(identidad, partes[1])
                empezar(partes[1])
                // Aquí y no al tocar: un [conectar] de antes, aún en su turno, pudo no abrir la de antes.
                sinLlave = false
                pc = partes[1].substringBefore('\n')
                guiaPuesta = false
                recien = true
                null
            }
            // Rust lo recuerda hasta que se le llama con él. Sin identidad no llega a ninguna PC.
            if (!pedido) runCatching { Nativo.emparejar(suyo.cual, ByteArray(0), qr, "", "") }
            if (acabarIntento(suyo, fin) && id == 0L) conectar(app)
        }
    }

    /** El de antes tiene el turno mientras espera su número: hasta que acabe no empieza este. */
    @Synchronized
    private fun empezarIntento(): Intento {
        cancelarIntento()
        aviso = null
        noEntro = null
        ocupado = true
        return Intento(Nativo.intento()).also { intento = it }
    }

    /** Uno cancelado no cuenta cómo acabó. `true` si era el último: solo él deja de estar ocupado. */
    @Synchronized
    private fun acabarIntento(suyo: Intento, fin: Result<NoEntro?>): Boolean {
        if (!suyo.cancelado) fin.onSuccess { noEntro = it }.onFailure { fallo(Aviso.EMPAREJAR, it) }
        if (intento !== suyo) return false
        intento = null
        ocupado = false
        return true
    }

    /** Deja de emparejar, si se estaba. La PC lo nota al momento. */
    fun cancelarIntento() {
        val suyo = intento ?: return
        suyo.cancelado = true
        Nativo.intentoCancelar(suyo.cual)
    }

    fun olvidar(context: Context) {
        val app = context.applicationContext
        pc = null
        turno.execute {
            soltar()
            Boveda(app).borrar()
            // Por si un emparejamiento en curso la había vuelto a poner.
            pc = null
            empezar(null)
            recien = false
        }
        // Con el olvido ya en la cola: al acabar, el intento no vuelve a abrir la PC de antes.
        cancelarIntento()
    }

    /** De lo que se sabía de la PC de antes no queda nada. */
    @Synchronized
    private fun empezar(guardada: String?) {
        regreso.empezar(guardada)
        motivo = null
        porWifi = false
    }

    /** Suelta la conexión si, al llegar su turno, nadie la usa. */
    fun cerrar() {
        turno.execute { if (!usada) soltar() }
    }

    /**
     * Si al emparejar no se llegó a la PC; un código malo o vencido es otra
     * cosa. El enlace en Rust solo lo distingue por el texto del fallo.
     */
    fun noLlego(): Boolean {
        val causa = detalle
        return aviso == Aviso.EMPAREJAR && causa != null && SIN_RESPUESTA.any(causa::endsWith)
    }

    fun fallo(cual: Aviso, causa: Throwable) {
        // El puente con Rust antepone un texto en inglés que aquí sobra.
        detalle = causa.message?.substringAfter("Parse failed for input: ")
        aviso = cual
    }

    // La calidad va dentro: [mirarPc] no debe colarse y quedar pisado.
    @Synchronized
    private fun abrir(context: Context, nuevo: Long) {
        id = nuevo
        enlazada = false
        // Android da al momento la que tiene: el cliente nuevo no espera al siguiente cambio.
        oidoBateria = OidoBateria(context) { contarBaterias(nuevo, propia = true, listOfNotNull(it)) }
        oidoAparatos = OidoAparatos(context) { contarBaterias(nuevo, propia = false, it) }
        oidoRed = OidoRed(context) { Nativo.volvioLaRed(nuevo) }
        AvisoPregunta.oir(context, nuevo)
        Nativo.avisar(nuevo, mic, Build.MODEL)
        microfono?.let { (clase, respaldo, nombre) -> Nativo.avisarMicrofono(nuevo, clase, respaldo, nombre) }
        if (fuente != null) avisarEnvio()
        calidad(Ajustes.voz.kbit)
    }

    private fun soltar() {
        // Junto, para que [recordar] no anote una PC que ya se está dejando.
        val viejo = synchronized(this) {
            recordar()
            oidoBateria?.parar()
            oidoBateria = null
            oidoAparatos?.parar()
            oidoAparatos = null
            baterias = emptyList()
            oidoRed?.parar()
            oidoRed = null
            id.also { id = 0L }
        }
        if (viejo != 0L) Nativo.cerrar(viejo)
    }

    /**
     * Guarda la dirección que sirve y el nombre de la PC si algo cambió, para
     * empezar por ahí la próxima vez. Olvidando la PC no se anota nada. Solo con
     * el cerrojo de [Enlace].
     */
    private fun recordar() {
        if (id == 0L || pc == null) return
        val ahora = Nativo.pcGuardada(id)
        if (ahora == guardado) return
        boveda?.recordar(ahora)
        guardado = ahora
        pc = ahora.substringBefore('\n')
    }
}
