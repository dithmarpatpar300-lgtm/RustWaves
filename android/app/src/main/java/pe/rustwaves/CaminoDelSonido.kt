package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout

/**
 * El camino del sonido: sus nodos en fila y, entre ellos, el hilo por donde
 * pasa. Con dos hilos por tramo, el primero viene de vuelta y va debajo. `aqui`:
 * dónde está lo que toca hacer.
 */
@SuppressLint("ViewConstructor")
class CaminoDelSonido(
    context: Context,
    private val nodos: List<Pair<Nodo, Como>>,
    private val hilos: List<List<Hilo>>,
    aqui: Nodo?,
) : LinearLayout(context) {
    private val pintura = Paint()

    /** Milisegundos desde que el sonido echó a correr. */
    private var corrido = Float.MAX_VALUE

    init {
        setWillNotDraw(false)
        setPadding(0, context.dp(16), 0, context.dp(12))
        // Los pasos dicen lo mismo con palabras.
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        for ((nodo, como) in nodos) addView(dibujar(nodo, como, nodo == aqui), LayoutParams(0, WRAP_CONTENT, 1f))
        if (hilos.any { tramo -> tramo.any { it.color != 0 } } && ValueAnimator.areAnimatorsEnabled()) {
            corrido = 0f
            val fin = PASO * (hilos.size - 1) + DURA
            ValueAnimator.ofFloat(0f, fin).apply {
                duration = fin.toLong()
                interpolator = null
                addUpdateListener {
                    corrido = it.animatedValue as Float
                    invalidate()
                }
                start()
            }
        }
    }

    private fun dibujar(nodo: Nodo, como: Como, aqui: Boolean): View {
        val (color, borde) = when {
            como == Como.HECHO -> 0xFF3DDC84.toInt() to 0x803DDC84.toInt()
            como == Como.FALTA -> OJO to 0x99FFB347.toInt()
            aqui -> 0xFFFFFFFF.toInt() to CLARO
            else -> 0xFF9A9A9A.toInt() to 0xFF2C2C2C.toInt()
        }
        val cuadro = context.icono(nodo.icono, 48, color).apply {
            setPadding(context.dp(12), context.dp(12), context.dp(12), context.dp(12))
            background = context.fondo(0xFF0E0E0E.toInt(), 16f, borde, if (borde == CLARO) 1.5f else 1f)
        }
        val nombre = context.texto(11.5f, if (aqui) 0xFFFFFFFF.toInt() else SUAVE).apply {
            text = nodo.nombre()
            gravity = Gravity.CENTER
            hasta(14f)
        }
        return context.columna().apply {
            gravity = Gravity.CENTER_HORIZONTAL
            addView(cuadro)
            addView(nombre, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = context.dp(8) })
        }
    }

    override fun onDraw(canvas: Canvas) {
        val ancho = (width - paddingLeft - paddingRight) / nodos.size.toFloat()
        val medio = context.dp(24f)
        for ((i, tramo) in hilos.withIndex()) {
            val desde = paddingLeft + ancho * (i + 0.5f) + medio
            val hasta = paddingLeft + ancho * (i + 1.5f) - medio
            for ((n, hilo) in tramo.withIndex()) {
                val vuelta = tramo.size > 1 && n == 0
                val y = paddingTop + medio + if (tramo.size == 1) 0f else if (vuelta) context.dp(5f) else -context.dp(5f)
                val turno = if (vuelta) hilos.size - 1 - i else i
                val parte = ((corrido - turno * PASO) / DURA).coerceIn(0f, 1f)
                trazar(canvas, hilo, desde, hasta, y, if (hilo.color == 0) 1f else parte, vuelta)
            }
        }
    }

    private fun trazar(canvas: Canvas, hilo: Hilo, desde: Float, hasta: Float, y: Float, parte: Float, vuelta: Boolean) {
        val grueso = context.dp(1f)
        if (hilo.color == 0 && hilo.roto) {
            pintura.color = 0xFF4A4A4A.toInt()
            var x = desde
            while (x < hasta) {
                canvas.drawRect(x, y - grueso, minOf(x + context.dp(4f), hasta), y + grueso, pintura)
                x += context.dp(9f)
            }
            return
        }
        pintura.color = if (hilo.color == 0) 0xFF2E2E2E.toInt() else hilo.color
        if (hilo.tenue && hilo.color != 0) pintura.alpha = 115
        val largo = (hasta - desde) * parte
        if (vuelta) {
            canvas.drawRect(hasta - largo, y - grueso, hasta, y + grueso, pintura)
        } else {
            canvas.drawRect(desde, y - grueso, desde + largo, y + grueso, pintura)
        }
    }

    private companion object {
        /** Lo que tarda el sonido en cruzar un tramo, y en empezar el siguiente. */
        const val DURA = 140f
        const val PASO = 80f
    }
}
