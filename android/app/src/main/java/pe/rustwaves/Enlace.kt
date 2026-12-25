package pe.rustwaves

import android.content.Context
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
     * Abrir y soltar lo que suena y lo que se copia, de a uno y fuera del hilo
     * de la pantalla: Android puede tardar en devolverlo. Lo siguiente no
     * empieza hasta que acabó lo anterior.
     */
    val sonido: Executor = Executors.newSingleThreadExecutor()

    @Volatile var id = 0L
        private set

    @Volatile var ocupado = false
        private set

    @Volatile var aviso: Aviso? = null

    /** Lo que dijo el sistema al fallar [aviso]. */
    @Volatile var detalle: String? = null

    /** La PC emparejada («huella dirección»), para mostrarla. */
    @Volatile var pc: String? = null

    /** Se acaba de emparejar. */
    @Volatile var recien = false

    /** Ya se abrió sola «Cómo se usa» desde que se emparejó: Android puede rehacer la pantalla. */
    @Volatile var guiaPuesta = false

    @Volatile var hablando = false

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

    /** La pantalla está a la vista. Sin ella y sin nada [enMarcha] no queda conexión. */
    @Volatile var visible = false

    /** Se habla, se escucha o se envía. */
    val enMarcha: Boolean
        get() = hablando || oyendo || enviando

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

    /** Android le dio el micrófono a otro. */
    @Volatile var silenciado = false

    /** Por cuánto se multiplica la voz antes de enviarla. */
    @Volatile var ganancia = 1f

    // La última trama de la voz, para dibujarla: su fuerza (0 a 1) y sus
    // bandas, como las da [Nativo.ondaVoz].
    @Volatile var rms = 0f
    @Volatile var ondaVoz = 0L

    /** La PC dice que la voz suena en las aplicaciones y no en los altavoces. */
    @Volatile var apps = true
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
        val dicho = if (estado == Nativo.CONECTADO) Nativo.pc(id) else 0L
        if (dicho and Nativo.PC_DICHO != 0L) {
            apps = dicho and Nativo.PC_APPS != 0L
            val voz = Voz.desempacar((dicho shr 16).toInt())
            val antes = Ajustes.voz
            if (voz != antes) {
                Ajustes.voz = voz
                if (voz.kbit != antes.kbit) calidad(voz.kbit)
            }
        }
        return dicho
    }

    /** Pide a la PC los `campos` de `voz`; se ven ya, antes de que conteste. */
    fun pedir(campos: Int, voz: Voz) {
        if (id != 0L) Nativo.pedir(id, campos, voz.empacar())
        mirarPc()
    }

    /** Vuelve a conectar con la PC guardada, si hay y no está ya conectando. */
    fun conectar(context: Context, denuevo: Boolean = false) {
        val app = context.applicationContext
        turno.execute {
            // Sin pantalla y sin nada en marcha no se abre nada.
            if (!visible && !enMarcha) return@execute
            if (id != 0L && !denuevo) return@execute
            val guardado = Boveda(app).leer() ?: return@execute
            soltar()
            runCatching { abrir(Nativo.reconectar(guardado.identidad, guardado.pc)) }
                .onFailure { fallo(Aviso.EMPAREJAR, it) }
        }
    }

    fun emparejar(context: Context, qr: String) {
        val app = context.applicationContext
        ocupado = true
        aviso = null
        turno.execute {
            val boveda = Boveda(app)
            runCatching {
                val identidad = boveda.leer()?.identidad ?: Nativo.identidadNueva()
                // Antes se suelta la anterior, para no reemplazarse a sí mismo.
                soltar()
                val partes = Nativo.emparejar(identidad, qr).split(" ", limit = 2)
                abrir(partes[0].toLong())
                boveda.guardar(identidad, partes[1])
                pc = partes[1]
                guiaPuesta = false
                recien = true
            }.onFailure { fallo(Aviso.EMPAREJAR, it) }
            ocupado = false
            if (id == 0L) conectar(app)
        }
    }

    fun olvidar(context: Context) {
        val app = context.applicationContext
        pc = null
        turno.execute {
            soltar()
            Boveda(app).borrar()
            // Por si un emparejamiento en curso la había vuelto a poner.
            pc = null
            recien = false
        }
    }

    /** Suelta la conexión si, al llegar su turno, nadie la usa. */
    fun cerrar() {
        turno.execute { if (!visible && !enMarcha) soltar() }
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
        detalle = causa.message?.removePrefix("Parse failed for input: ")
        aviso = cual
    }

    // La calidad va dentro: [mirarPc] no debe colarse y quedar pisado.
    @Synchronized
    private fun abrir(nuevo: Long) {
        id = nuevo
        Nativo.avisar(nuevo, mic, Build.MODEL)
        microfono?.let { (clase, respaldo, nombre) -> Nativo.avisarMicrofono(nuevo, clase, respaldo, nombre) }
        if (fuente != null) avisarEnvio()
        calidad(Ajustes.voz.kbit)
    }

    private fun soltar() {
        val viejo = id
        id = 0L
        if (viejo != 0L) Nativo.cerrar(viejo)
    }
}
