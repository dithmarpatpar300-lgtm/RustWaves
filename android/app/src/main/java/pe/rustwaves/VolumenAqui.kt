package pe.rustwaves

import android.media.AudioManager
import android.os.SystemClock
import java.lang.reflect.Method

/**
 * El volumen de la música de este celular. Android lo da en pocos pasos (15 en
 * muchos); Samsung tiene debajo una escala de 150, que no es pública pero deja
 * usarse. Si falta, falla o no cuadra, vale la de Android.
 */
class VolumenAqui(private val audio: AudioManager) {
    private class Fino(val leer: Method, val poner: Method)

    private val escala = EscalaFina()

    @Volatile private var fino: Fino? = runCatching {
        val entero = Int::class.javaPrimitiveType
        val clase = AudioManager::class.java
        Fino(
            clase.getMethod("semGetFineVolume", entero),
            clase.getMethod("semSetFineVolume", entero, entero, entero),
        )
    }.getOrNull()

    init {
        // Antes de creerle a una escala que no es pública, que cuadre una vez.
        val primero = leerFino()
        if (primero != null && !enSilencio() && !escala.cuadra(primero, grueso(), gruesoMaximo())) fino = null
    }

    /** Cuántos pasos tiene, sin contar el 0. */
    val maximo get() = if (fino != null) EscalaFina.PASOS else gruesoMaximo()

    /** En qué paso está, de 0 a [maximo]. En silencio, 0. */
    fun paso(): Int {
        val grueso = grueso()
        // La fina puede seguir diciendo el de antes de callarlo.
        if (grueso == 0 && enSilencio()) return 0
        val paso = leerFino() ?: return grueso
        if (escala.vale(paso, grueso, gruesoMaximo(), SystemClock.elapsedRealtime())) return paso
        fino = null
        return grueso
    }

    /** `valor`, de 0 a 100. Android puede no dejar, o dejar menos. */
    fun poner(valor: Int) {
        fino?.let {
            if (runCatching { it.poner.invoke(audio, MUSICA, aPaso(valor, EscalaFina.PASOS), 0) }.isSuccess) return
            fino = null
        }
        runCatching { audio.setStreamVolume(MUSICA, aPaso(valor, gruesoMaximo()), 0) }
    }

    /** `null`, no hay escala fina, o acaba de fallar. */
    private fun leerFino(): Int? {
        val paso = fino?.let { runCatching { it.leer.invoke(audio, MUSICA) as Int }.getOrNull() }
        if (paso == null) fino = null
        return paso
    }

    fun enSilencio() = audio.isStreamMute(MUSICA)

    private fun grueso() = audio.getStreamVolume(MUSICA)

    private fun gruesoMaximo() = audio.getStreamMaxVolume(MUSICA)

    private companion object {
        const val MUSICA = AudioManager.STREAM_MUSIC
    }
}
