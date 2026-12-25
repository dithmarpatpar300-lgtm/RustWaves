package pe.rustwaves

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

// Cómo se mueve una hoja, sin Android, para poder probarlo solo. Las medidas van
// en dp, los tiempos en milisegundos y las velocidades en dp por segundo.

/** Los números aprobados en la maqueta de la barrita. */
object Tacto {
    /** Parte de su alto a partir de la cual se oculta al soltarla. */
    const val SUELTA = 0.3

    /** O a esta velocidad hacia abajo. */
    const val GOLPE = 800.0

    /** Y a esta hacia arriba vuelve, aunque esté lejos. */
    const val ARREPIENTE = 200.0

    /** Lo más que sube, y cuánto cede al empezar. */
    const val CHICLE = 24.0
    const val DUREZA = 0.55

    /** Lo más que se pasa un rebote, y nunca más que esta parte del camino. */
    const val PASA = 6.0
    const val REBOTA = 0.08

    /** Lo que se mueve el dedo antes de llevarse la hoja. */
    const val AGARRE = 8.0

    /** Dónde queda la hoja si el dedo ha ido `r`: hacia abajo, con él; hacia arriba cede cada vez menos. */
    fun estira(r: Double) = if (r >= 0) r else -CHICLE * (1 - 1 / (-r * DUREZA / CHICLE + 1))

    /** Lo contrario de [estira]: por dónde iría el dedo de una hoja que está en `y`. */
    fun encoge(y: Double): Double {
        if (y >= 0) return y
        val parte = min(-y, CHICLE - 0.2) / CHICLE
        return -CHICLE * (1 / (1 - parte) - 1) / DUREZA
    }

    /** Si al soltarla en `y` se va. `alto`: lo que mide la hoja. */
    fun seVa(y: Double, alto: Double, veloz: Double): Boolean {
        val lejos = y > alto * SUELTA && veloz > -ARREPIENTE
        return lejos || veloz > GOLPE && y > 0
    }

    /** El muelle que la devuelve a su sitio. En el chicle, el dedo casi no le deja impulso. */
    fun vuelta(y: Double, veloz: Double) =
        Muelle(y, if (y < 0) 0.0 else veloz.coerceIn(-1500.0, 1500.0), 0.0, min(PASA, max(1.5, abs(y) * REBOTA)))

    /** El muelle de un cambio de alto. */
    fun alto(de: Double, veloz: Double, a: Double) = Muelle(de, veloz, a, min(PASA, abs(a - de) * REBOTA))
}

/** Algo que va de un sitio a otro. */
abstract class Movimiento(var donde: Double, var veloz: Double, val meta: Double) {
    /** Avanza `ms` y dice si llegó. */
    abstract fun paso(ms: Double): Boolean
}

/** Con una curva y en un tiempo fijo. */
class PorCurva(private val de: Double, a: Double, private val dura: Double, private val curva: (Float) -> Float) :
    Movimiento(de, 0.0, a) {
    private var t = 0.0

    override fun paso(ms: Double): Boolean {
        t += ms
        val p = min(1.0, t / dura)
        donde = if (p == 1.0) meta else de + (meta - de) * curva(p.toFloat())
        return p == 1.0
    }
}

/**
 * Un muelle amortiguado, resuelto de forma exacta: sale de `de` con la velocidad
 * que traiga y llega a `a`. Se amortigua lo justo para pasarse `pasa` como mucho,
 * venga de cerca, de lejos o lanzado.
 */
class Muelle(de: Double, veloz: Double, a: Double, pasa: Double) : Movimiento(de, veloz, a) {
    private var t = 0.0
    private val pulso = PI / PICO
    private var freno = 0.0
    private var coseno = 0.0
    private var seno = 0.0

    init {
        val r = ln((pasa / max(abs(a - de), 0.01)).coerceIn(0.002, 0.5))
        val lado = if (de < a || de == a && veloz > 0) 1 else -1
        var z = min(0.95, -r / hypot(PI, r))
        var impulso = veloz
        do {
            freno = pulso / sqrt(1 - z * z) * z
            coseno = de - a
            seno = (impulso + freno * coseno) / pulso
            // Lanzada casi en su sitio, amortiguar no basta: se le quita impulso.
            if (z < 0.94) z += 0.03 else impulso *= 0.9
        } while (sobra(lado) > max(pasa * 1.01, 0.3))
    }

    private fun lugar(s: Double) = exp(-freno * s) * (coseno * cos(pulso * s) + seno * sin(pulso * s))

    private fun velocidad(s: Double) = exp(-freno * s) *
        ((seno * pulso - freno * coseno) * cos(pulso * s) - (coseno * pulso + freno * seno) * sin(pulso * s))

    /** Cuánto se pasa del sitio, hacia `lado`. */
    private fun sobra(lado: Int) = (0 until 70).maxOf { lugar(it / 100.0) * lado }

    override fun paso(ms: Double): Boolean {
        t += ms
        val x = lugar(t / 1000)
        veloz = velocidad(t / 1000)
        val quieto = abs(x) < 0.45 && abs(veloz) < 12
        donde = if (quieto) meta else meta + x
        if (quieto) veloz = 0.0
        return quieto
    }

    private companion object {
        /** Cuándo llega a lo más que se pasa, en segundos. */
        const val PICO = 0.21
    }
}

/** Se la lleva el dedo: sigue a su velocidad y, si iba despacio, toma impulso. */
class Caida(de: Double, veloz: Double, hasta: Double) : Movimiento(de, max(0.0, veloz), hasta) {
    private val tope = max(veloz, (hasta - de) / 0.2).coerceIn(0.0, 5000.0)

    override fun paso(ms: Double): Boolean {
        veloz += (tope - veloz) * (1 - exp(-ms / 50))
        donde = min(meta, donde + veloz * ms / 1000)
        return donde >= meta
    }
}

/** Por dónde pasó el dedo en los últimos 80 ms, para saber a qué velocidad suelta. */
class Rastro(cuando: Long, donde: Double) {
    private val puntos = ArrayDeque(listOf(cuando to donde))

    fun seguir(cuando: Long, donde: Double) {
        puntos.addLast(cuando to donde)
        while (puntos.size > 2 && cuando - puntos.first().first > 80) puntos.removeFirst()
    }

    fun velocidad(cuando: Long): Double {
        val (t0, y0) = puntos.first()
        val (t1, y1) = puntos.last()
        // Si el dedo se quedó quieto antes de soltar, no lanza nada.
        return if (cuando - t1 > 60 || t1 - t0 < 1) 0.0 else (y1 - y0) / (t1 - t0) * 1000
    }
}
