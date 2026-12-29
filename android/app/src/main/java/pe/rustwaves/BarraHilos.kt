package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.os.SystemClock
import android.view.View
import kotlin.math.PI
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin

/**
 * La barra de algo de `ocupa` bytes que se descarga, se envía o se recibe: los
 * tres hilos hasta lo que ya pasó (`van`), más altos y agudos cuanto más deprisa
 * va, y delante una línea tenue. Las mismas cuentas que en la PC
 * (`ventana/bajada.rs`).
 */
@SuppressLint("ViewConstructor")
class BarraHilos(context: Context, private val ocupa: Long, private val van: () -> Long) : View(context) {
    private val d = resources.displayMetrics.density
    private val trazo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = VOZ
    }
    private val falta = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2 * d
        color = 0x29FFFFFF
    }
    private val punto = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFFF8A4D.toInt() }
    private val camino = Path()

    /** La última medida: cuándo, en milisegundos, y cuántos bytes iban. */
    private var medidaEn = 0L
    private var medida = 0L
    private var megas = 0f
    private var antes = 0L
    private var fuerza = 0f
    private var fase = 0f

    private fun avanzar(van: Long) {
        val ahora = SystemClock.elapsedRealtime()
        val dt = if (antes == 0L) 0f else (ahora - antes) / 1000f
        // El primer cuadro, o un rato sin mirarla: nada de lo de antes vale.
        if (antes == 0L || dt > 1f || van < medida) {
            medidaEn = ahora
            medida = van
            megas = 0f
            fuerza = 0f
        } else if (ahora - medidaEn >= VENTANA) {
            megas = (van - medida) / ((ahora - medidaEn) / 1000f) / 1e6f
            medidaEn = ahora
            medida = van
        }
        antes = ahora
        // Por proporción y sin escalones; sube rápido y baja suave.
        val meta = min(1f, ln(max(megas, LENTO) / LENTO) / ln(RAPIDO / LENTO))
        val queda = if (meta > fuerza) 0.7f else 0.88f
        fuerza = meta + (fuerza - meta) * queda.pow(min(dt, 1f) / 0.033f)
        if (ValueAnimator.areAnimatorsEnabled()) {
            fase = (fase + min(dt, 1f) * (1f + fuerza * 9f)) % (2 * PI.toFloat())
        }
    }

    override fun onDraw(canvas: Canvas) {
        // Una sola vez por cuadro: puede costar una llamada a Rust.
        val ya = van()
        avanzar(ya)
        val medio = height / 2f
        val desde = 4 * d
        val hasta = width - 4 * d
        val parte = (ya.toFloat() / ocupa.coerceAtLeast(1)).coerceIn(0f, 1f)
        val cabeza = desde + (hasta - desde) * parte
        canvas.drawLine(cabeza, medio, hasta, medio, falta)
        val alto = (1.5f + fuerza * 17f) * d
        val estira = 1.9f - 1.25f * fuerza
        val largo = cabeza - desde
        for (n in 0..2) {
            val media = LARGOS[n] * estira * d
            camino.rewind()
            for (i in 0..TRAZOS) {
                val u = i / TRAZOS.toFloat()
                val vientre = min(1f, sin(PI.toFloat() * u) * 1.5f)
                val y = medio + sin(u * largo / media * PI.toFloat() - fase + n * 2.1f) * alto * vientre
                if (i == 0) camino.moveTo(desde, y) else camino.lineTo(desde + largo * u, y)
            }
            trazo.alpha = (ALFAS[n] * 255).toInt()
            trazo.strokeWidth = GROSORES[n] * d
            canvas.drawPath(camino, trazo)
        }
        canvas.drawCircle(cabeza, medio, 3.5f * d, punto)
        // Solo mientras está a la vista.
        postInvalidateOnAnimation()
    }

    private companion object {
        /** Los MB/s a los que la onda casi no se mueve, y a los que va al máximo. */
        const val LENTO = 0.1f
        const val RAPIDO = 20f
        const val VENTANA = 250L
        const val TRAZOS = 240

        /** El largo de media onda, el grosor y la fuerza de cada hilo. */
        val LARGOS = floatArrayOf(46f, 23f, 12f)
        val GROSORES = floatArrayOf(2.8f, 1.7f, 1.1f)
        val ALFAS = floatArrayOf(1f, 0.8f, 0.6f)
    }
}
