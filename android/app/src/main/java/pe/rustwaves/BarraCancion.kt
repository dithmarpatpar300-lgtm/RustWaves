package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityNodeInfo.RangeInfo
import android.widget.ProgressBar
import android.widget.SeekBar
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Por dónde va la canción y cuánto dura. Lo ya sonado es un hilo que baila con
 * la música. La bola sigue al dedo y la PC salta una sola vez, al soltar.
 */
@SuppressLint("ViewConstructor")
class BarraCancion(context: Context, private val baile: Baile) : View(context) {
    private val d = resources.displayMetrics.density
    private val trazo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val relleno = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = -1 }
    private val cifras = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        vestir(context, Parte.NOTAS, 12.5f)
        fontFeatureSettings = "tnum"
    }
    private val normal: Typeface = cifras.typeface
    private val fuerte = Ajustes.letras.enUso.tipo(Parte.NOTAS, fuerte = true)
    private val altoCifras = max(16 * d, cifras.fontSpacing)
    private val camino = Path()
    private val roce = ViewConfiguration.get(context).scaledTouchSlop

    private var medio: MedioPc? = null

    /** Lo que se enseña: dónde va la PC o, con el dedo puesto, a dónde se va. En ms. */
    private var va = 0L
    private var dura = 0L
    private var salta = false

    /** Lo último dibujado: solo se vuelve a dibujar si se nota. */
    private var pintado: Any? = null

    /** Un dedo la lleva. */
    var sujeta = false
        private set

    /** Dónde bajó el dedo; `null`, no hay o ya no cuenta. */
    private var tocada: Float? = null

    init {
        isFocusable = true
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
    }

    /** Lo que dice la PC. Sin `medio`, o si no dice cuánto dura, se queda en cero. */
    fun poner(nuevo: MedioPc?) {
        val antes = medio
        // Con otra canción, el dedo ya no lleva nada: no se salta dentro de ella.
        val misma = nuevo != null && antes != null && nuevo.id == antes.id && nuevo.titulo == antes.titulo && nuevo.artista == antes.artista
        medio = nuevo
        dura = nuevo?.dura ?: 0
        salta = nuevo?.salta == true && dura > 0
        if (!misma || !salta) dejar()
        if (!sujeta) va = (nuevo?.va ?: 0).coerceIn(0, dura)
        contentDescription = tx("Por dónde va", "Position")
        repintar()
    }

    /** El dedo ya no la lleva, y no se salta a ninguna parte. */
    fun dejar() {
        tocada = null
        sujeta = false
    }

    /** Si lo ya sonado se ve bailar ahora. */
    fun seVe() = dura > 0 && !sujeta && isShown && getGlobalVisibleRect(Rect())

    private fun largo() = width - 2 * AIRE * d

    private fun parte() = if (dura > 0) va.toFloat() / dura else 0f

    private fun repintar() {
        val ahora = listOf((largo() * parte()).roundToInt(), va / 1000, dura / 1000, salta, sujeta)
        if (ahora == pintado) return
        pintado = ahora
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(resolveSize(context.dp(200), widthMeasureSpec), (CIFRAS * d + altoCifras).roundToInt())
    }

    // --- El dibujo. ---

    override fun onDraw(canvas: Canvas) {
        val de = AIRE * d
        val y = CENTRO * d
        val x = de + largo() * parte()
        val fin = de + largo()
        val fuerza = if (sujeta || baile.fuerza < Baile.MINIMO) 0f else baile.fuerza
        // Sin bola, un respiro entre lo que ya sonó y lo que falta.
        trazar(canvas, 0x33, 4f) { drawLine(min(fin, x + if (salta) 0f else 4 * d), y, fin, y, trazo) }
        if (fuerza > 0f) {
            ondular(de, x, y, 2.1f)
            trazar(canvas, 0x66, 1f, CLARO) { drawPath(camino, trazo) }
            ondular(de, x, y, 0f)
            // Al callar vuelve a su grueso a la vez que se aquieta.
            trazar(canvas, 0xFF, 4f - 1.5f * fuerza) { drawPath(camino, trazo) }
        } else {
            trazar(canvas, 0xFF, 4f) { drawLine(de, y, x, y, trazo) }
        }
        if (salta) canvas.drawCircle(x, y, (if (sujeta) 11 else 7) * d, relleno)
        val base = CIFRAS * d + (altoCifras - cifras.ascent() - cifras.descent()) / 2
        cifras.textAlign = Paint.Align.LEFT
        cifras.color = if (sujeta) -1 else SUAVE
        cifras.typeface = if (sujeta) fuerte else normal
        canvas.drawText(reloj(va), de, base, cifras)
        cifras.textAlign = Paint.Align.RIGHT
        cifras.color = SUAVE
        cifras.typeface = normal
        if (dura > 0) canvas.drawText(reloj(dura), fin, base, cifras)
    }

    private inline fun trazar(canvas: Canvas, alfa: Int, grueso: Float, color: Int = -1, dibujar: Canvas.() -> Unit) {
        trazo.color = color
        trazo.alpha = alfa
        trazo.strokeWidth = grueso * d
        canvas.dibujar()
    }

    /** Deja en [camino] lo ya sonado, ondulado; las puntas se afinan. */
    private fun ondular(de: Float, hasta: Float, y: Float, desfase: Float) {
        val bandas = baile.bandas
        val alto = VAIVEN * d * baile.fuerza / max(1f, bandas[0] + bandas[1] + bandas[2])
        val largo = hasta - de
        val pasos = max(1, (largo / (2 * d)).roundToInt())
        camino.rewind()
        for (i in 0..pasos) {
            val x = largo * i / pasos
            val punta = min(1f, min(x, largo - x) / (16 * d))
            var ondas = 0f
            for (k in 0..2) ondas += bandas[k] * sin(2 * PI.toFloat() * x / (ONDAS[k] * d) + desfase - baile.cuadro * 0.14f)
            val py = y + alto * punta * ondas
            if (i == 0) camino.moveTo(de + x, py) else camino.lineTo(de + x, py)
        }
    }

    // --- El dedo. ---

    private fun llevar(x: Float) {
        va = ((x - AIRE * d) / largo() * dura).toLong().coerceIn(0, dura)
        repintar()
    }

    private fun saltar(ms: Long) {
        va = ms.coerceIn(0, dura)
        medio?.let { Enlace.saltarPc(it.id, va) }
        repintar()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!salta) return false
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                tocada = event.x
                // Con el dedo en la bola, el gesto es suyo; en el resto, solo si toca o va de lado.
                if (abs(event.x - AIRE * d - largo() * parte()) <= COGE * d) coger(event.x)
            }
            MotionEvent.ACTION_MOVE -> {
                val desde = tocada ?: return true
                if (sujeta) llevar(event.x) else if (abs(event.x - desde) > roce) coger(event.x)
            }
            MotionEvent.ACTION_UP -> {
                if (tocada == null) return true
                dejar()
                llevar(event.x)
                saltar(va)
            }
            MotionEvent.ACTION_CANCEL -> {
                dejar()
                poner(medio)
            }
        }
        return true
    }

    private fun coger(x: Float) {
        sujeta = true
        parent.requestDisallowInterceptTouchEvent(true)
        llevar(x)
    }

    // --- Para el lector de pantalla. ---

    private fun dicho() = tx("${enPalabras(va)} de ${enPalabras(dura)}", "${enPalabras(va)} of ${enPalabras(dura)}")

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.className = (if (salta) SeekBar::class.java else ProgressBar::class.java).name
        // Se dice al preguntarlo: avisando de cada segundo, el lector no callaría.
        if (Build.VERSION.SDK_INT >= 30) info.stateDescription = dicho() else info.contentDescription = "$contentDescription, ${dicho()}"
        @Suppress("DEPRECATION")
        info.rangeInfo = RangeInfo.obtain(RangeInfo.RANGE_TYPE_INT, 0f, dura / 1000f, va / 1000f)
        if (!salta) return
        info.addAction(AccessibilityAction.ACTION_SET_PROGRESS)
        if (va < dura) info.addAction(AccessibilityAction.ACTION_SCROLL_FORWARD)
        if (va > 0) info.addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD)
    }

    override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean {
        val nuevo = when (action) {
            AccessibilityAction.ACTION_SCROLL_FORWARD.id -> va + PASO
            AccessibilityAction.ACTION_SCROLL_BACKWARD.id -> va - PASO
            AccessibilityAction.ACTION_SET_PROGRESS.id ->
                ((arguments ?: return false).getFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE) * 1000).toLong()
            else -> return super.performAccessibilityAction(action, arguments)
        }
        if (!salta) return false
        saltar(nuevo)
        // Esto sí se avisa: lo acaba de pedir.
        if (Build.VERSION.SDK_INT >= 30) stateDescription = dicho()
        return true
    }

    companion object {
        /** Lo que sobresale a cada lado, para que la bola quepa en las puntas. En dp, como lo demás. */
        const val AIRE = 12

        /** Dónde va la línea y dónde empiezan los tiempos: con ellos, se toca en 48. */
        private const val CENTRO = 20
        private const val CIFRAS = 32

        /** A cuánto de la bola se la coge. */
        private const val COGE = 24

        /** Hasta dónde se aparta el hilo, y lo que mide cada onda. */
        private const val VAIVEN = 5
        private val ONDAS = intArrayOf(26, 13, 7)

        /** Cuánto la mueve de una vez el lector de pantalla. */
        private const val PASO = 10_000L

        /** «3:41» o, desde la hora, «1:24:14». */
        private fun reloj(ms: Long): String {
            val s = ms / 1000
            val fin = (s % 60).toString().padStart(2, '0')
            return if (s < 3600) "${s / 60}:$fin" else "${s / 3600}:${(s / 60 % 60).toString().padStart(2, '0')}:$fin"
        }

        /** «1 hora 24 minutos 14 segundos», sin lo que sea cero. */
        private fun enPalabras(ms: Long): String {
            val s = ms / 1000
            fun parte(n: Long, es: String, en: String) = if (n == 0L) null else "$n ${tx(es, en)}${if (n == 1L) "" else "s"}"
            return listOfNotNull(parte(s / 3600, "hora", "hour"), parte(s / 60 % 60, "minuto", "minute"), parte(s % 60, "segundo", "second"))
                .joinToString(" ").ifEmpty { tx("0 segundos", "0 seconds") }
        }
    }
}
