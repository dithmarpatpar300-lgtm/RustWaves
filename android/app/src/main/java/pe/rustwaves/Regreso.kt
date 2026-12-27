package pe.rustwaves

import android.os.SystemClock

/** La dirección IP de lo guardado de la PC, la que sirvió por última vez. */
fun ipDe(guardada: String) = guardada.substringBefore('\n').substringAfter(' ').substringBeforeLast(':')

/** Por qué se había ido la PC, para decirlo al volver. `dicho`, lo que da [Nativo.motivo]. */
class Motivo(dicho: Long, private val antes: String, private val ahora: String) {
    private val cual = (dicho and 255).toInt()
    private val unidad = (dicho shr 8 and 255).toInt()
    private val cuantos = (dicho shr 16).toInt()

    /** Desde cuándo se enseña; 0, aún no: pudo saberse con la pantalla apagada. */
    var visto = 0L

    private val sabido = SystemClock.elapsedRealtime()

    /** «Encendió hace N» deja de ser cierto si tarda en enseñarse. */
    val vale get() = cual != REINICIADA || SystemClock.elapsedRealtime() - sabido < 60_000

    val dibujo = when (cual) {
        MUDADA -> R.drawable.ic_cambio
        DORMIDA -> R.drawable.ic_luna
        REINICIADA -> R.drawable.ic_apagar
        else -> R.drawable.ic_wifi
    }

    /** El título y su nota, que puede ir vacía. */
    fun textos(): Pair<String, String> = when (cual) {
        MUDADA -> tx("Tu PC cambió de dirección", "Your PC changed address") to
            tx("Antes $antes, ahora $ahora.", "Was $antes, now $ahora.")
        DORMIDA -> tx("Tu PC estaba dormida", "Your PC was asleep") to
            tx("Estuvo suspendida ${tiempo()}.", "It was suspended for ${tiempo()}.")
        // Vale igual si se reinició que si la acaban de encender: la PC solo sabe desde cuándo lo está.
        REINICIADA -> tx("Tu PC estuvo apagada", "Your PC was off") to
            tx("Encendió hace ${tiempo()}.", "It started ${tiempo()} ago.")
        else -> tx("Se cortó ${tiempo()}", "It dropped for ${tiempo()}") to when (cual) {
            CORTE_MISMA -> tx("Tu PC sigue en la misma dirección.", "Your PC is still at the same address.")
            CORTE_DEBIL -> tx("Puede que fuera el wifi: llegaba débil.", "It may have been the Wi-Fi: it was weak.")
            else -> ""
        }
    }

    private fun tiempo(): String {
        val uno = when (unidad) {
            0 -> tx("segundo", "second")
            1 -> tx("minuto", "minute")
            else -> tx("hora", "hour")
        }
        return "$cuantos $uno" + if (cuantos == 1) "" else "s"
    }

    companion object {
        const val NADA = 0
        const val ESPERA = 1
        private const val MUDADA = 2
        private const val DORMIDA = 3
        private const val REINICIADA = 4
        private const val CORTE_MISMA = 6
        private const val CORTE_DEBIL = 7
    }
}

/**
 * Lo que se sabe del corte mientras dura, en memoria: sigue aunque la conexión se
 * abra de nuevo. Lo miran varios hilos.
 */
class Regreso {
    /** La PC como estaba guardada la última vez que se estuvo con ella. */
    private var antes: String? = null

    /** Cuándo empezó; 0, no hay ninguno. */
    private var desde = 0L

    /** Había conexión, y no fue que la PC se cerrara. */
    private var habia = false
    private var debil = false

    /** La última mirada, y la primera con conexión (0, no ha vuelto). */
    private var mirada = 0L
    private var volvio = 0L

    /** Se emparejó, o se olvidó: de lo anterior no queda nada. */
    @Synchronized
    fun empezar(guardada: String?) {
        antes = guardada
        desde = 0L
    }

    /** Con lo guardado de otras veces: así se nota si se mudó con la app cerrada. */
    @Synchronized
    fun recordar(guardada: String) {
        if (antes == null) antes = guardada
    }

    /**
     * Una mirada. Devuelve el motivo una sola vez, al saberlo. Solo al empezar el
     * corte se mira `callada`, lo que la PC ya llevaba sin oírse, y `flojo`, si el
     * wifi llega débil.
     */
    @Synchronized
    fun mirar(estado: Int, guardada: String, dePc: () -> String, callada: () -> Long, flojo: () -> Boolean): Motivo? {
        val ahora = SystemClock.elapsedRealtime()
        // Un rato sin que nadie mirara: cuándo empezó o acabó ya no se sabe.
        val seguida = ahora - mirada <= HUECO
        mirada = ahora
        if (!seguida || estado == Nativo.PC_CERRADA) habia = false
        if (estado != Nativo.CONECTADO) {
            if (desde == 0L && estado in CORTES) {
                desde = if (estado == Nativo.PERDIDA) ahora - callada() else ahora
                habia = seguida && estado == Nativo.PERDIDA
                debil = flojo()
            }
            volvio = 0L
            return null
        }
        if (volvio == 0L) volvio = ahora
        val conocida = antes
        if (desde == 0L && guardada == conocida) return null
        val corte = if (desde == 0L) -1L else ahora - desde
        val dicho = Nativo.motivo(conocida.orEmpty(), guardada, dePc(), corte, habia, debil, ahora - volvio)
        if (dicho == Motivo.ESPERA.toLong()) return null
        empezar(guardada)
        return if (dicho == Motivo.NADA.toLong()) null else Motivo(dicho, ipDe(conocida.orEmpty()), ipDe(guardada))
    }

    private companion object {
        val CORTES = setOf(Nativo.PERDIDA, Nativo.SIN_PC, Nativo.PC_CERRADA)
        const val HUECO = 2_000L
    }
}
