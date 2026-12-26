package pe.rustwaves

import android.animation.ValueAnimator
import kotlin.math.max
import kotlin.math.min

/**
 * El compás de lo que suena en la PC, para el borde del disco o para la barra de
 * la canción: nunca se ven los dos a la vez. Avanza un cuadro cada vez que se le pide.
 */
class Baile {
    /** Si suena y se puede mover. */
    var baila = false
        private set

    /** Si suena y no se puede mover: encendido y quieto. */
    var fijo = false
        private set

    /** Al callar se apaga en 0,2 s, sin seguir bailando. */
    private var brillo = 0f

    /** Si queda algo que mover. */
    val moviendo get() = baila || brillo > 0f

    private val estela = Estela()
    val bandas = FloatArray(3)

    /** De 0 a 1: menos de [MINIMO] no se dibuja. */
    var fuerza = 0f
        private set
    var cuadro = 0
        private set

    fun mirar(suena: Boolean) {
        val mueve = Ajustes.bordes && ValueAnimator.areAnimatorsEnabled()
        baila = suena && mueve
        fijo = suena && !mueve
        if (baila) brillo = 1f
    }

    /** Un cuadro, y si hay que dibujarlo. Si el celular oye la PC, con eso mismo; si no, con lo que ella mide. */
    fun avanzar(): Boolean {
        estela.empujar(if (Enlace.oyendo) Enlace.ondaPc else Enlace.baile())
        if (!baila) brillo = max(0f, brillo - 1f / 6)
        for (k in 0..2) {
            var suma = 0f
            for (i in Estela.PUNTOS - 5 until Estela.PUNTOS) suma += estela.banda(k, i)
            bandas[k] = suma / 5
        }
        cuadro++
        val antes = fuerza
        fuerza = min(1f, max(bandas[0], max(bandas[1], bandas[2])) * 3) * brillo
        if (brillo == 0f) estela.limpiar()
        return fuerza >= MINIMO || antes >= MINIMO
    }

    /** Sin nadie mirando, quieto y sin memoria. */
    fun soltar() {
        baila = false
        fijo = false
        brillo = 0f
        fuerza = 0f
        estela.limpiar()
    }

    companion object {
        const val MINIMO = 0.02f
    }
}
