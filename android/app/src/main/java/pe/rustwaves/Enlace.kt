package pe.rustwaves

import android.content.Context
import android.media.AudioManager
import android.os.Build
import java.util.concurrent.Executors

/** Algo que la pantalla debe contar. */
enum class Aviso { LLAMADA, MICROFONO, EMPAREJAR, LECTOR, PERMISO_RED, PERMISO_MICROFONO }

/**
 * La conexión abierta y lo que se ve de ella. La comparten la pantalla y el
 * micrófono, y sobrevive a que la pantalla se cierre mientras se habla.
 */
object Enlace {
    /** Abrir y cerrar, de a uno y fuera del hilo de la pantalla. */
    private val turno = Executors.newSingleThreadExecutor()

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

    @Volatile var hablando = false

    /** La pantalla está a la vista. Sin ella y sin hablar, no queda conexión. */
    @Volatile var visible = false

    /** Android le dio el micrófono a otro. */
    @Volatile var silenciado = false

    /** Por cuánto se multiplica la voz antes de enviarla. */
    @Volatile var ganancia = 1f

    // La última trama, para dibujarla: 0 a 1.
    @Volatile var rms = 0f
    @Volatile var pico = 0f
    @Volatile var agudos = 0f

    /** La PC dice que la voz suena en las aplicaciones y no en los altavoces. */
    @Volatile var apps = true
        private set

    private var mic = Nativo.MIC_APAGADO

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
            // Sin pantalla y sin hablar no se abre nada.
            if (!visible && !hablando) return@execute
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
        turno.execute { if (!visible && !hablando) soltar() }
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
        calidad(Ajustes.voz.kbit)
    }

    private fun soltar() {
        val viejo = id
        id = 0L
        if (viejo != 0L) Nativo.cerrar(viejo)
    }
}
