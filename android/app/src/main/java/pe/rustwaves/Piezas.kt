package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.view.MotionEvent
import android.view.View
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.sin

/** Lo alto de la hoja de ajustes: cabe «Aspecto» entera, con su entrada al pie. */
const val ALTO_HOJA = 552

const val VOZ = 0xFFF74C00.toInt()
const val SUAVE = 0xFFA3A3A3.toInt()
const val RAYA = 0x17FFFFFF
const val CLARO = 0xFFE6E6E6.toInt()

/** Algo que conviene mirar, sin ser un fallo. */
const val OJO = 0xFFFFB347.toInt()

/** Los enlaces y lo que se ofrece volver a tocar. */
const val NARANJA_CLARO = 0xFFFF8A4D.toInt()

/** Abre una dirección en el navegador. */
fun Context.abrirWeb(direccion: String) {
    try {
        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(direccion)))
    } catch (_: ActivityNotFoundException) {
        // Sin navegador no hay a dónde ir.
    }
}

fun Context.dp(n: Float) = n * resources.displayMetrics.density

fun Context.dp(n: Int) = dp(n.toFloat()).toInt()

fun Context.texto(tamano: Float, color: Int = 0xFFFFFFFF.toInt(), grueso: Boolean = false) = TextView(this).apply {
    textSize = tamano
    setTextColor(color)
    if (grueso) typeface = Typeface.create(Typeface.DEFAULT, 600, false)
    includeFontPadding = false
}

fun Context.fondo(color: Int, radio: Float, borde: Int = 0) = GradientDrawable().apply {
    setColor(color)
    cornerRadius = dp(radio)
    if (borde != 0) setStroke(dp(1), borde)
}

/** Varias opciones en una fila; la elegida va bajo una pieza de vidrio que se desliza. */
@SuppressLint("ViewConstructor")
class Segmento(
    context: Context,
    private val opciones: List<String>,
    private var elegida: Int,
    private val permitida: (Int) -> Boolean = { true },
    private val alElegir: (Int) -> Unit,
) : View(context) {
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        textSize = context.dp(13f) * resources.configuration.fontScale
        typeface = Typeface.create(Typeface.DEFAULT, 600, false)
    }
    private var lugar = elegida.toFloat()
    private var estirado = 0f
    private var animacion: ValueAnimator? = null

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val ancho = resolveSize(context.dp(56) * opciones.size, widthMeasureSpec)
        setMeasuredDimension(ancho, context.dp(38))
    }

    /** Pone la elegida sin que nadie la haya tocado: lo cambió la PC. */
    fun fijar(i: Int) {
        if (i == elegida) return
        animacion?.cancel()
        elegida = i
        lugar = i.toFloat()
        estirado = 0f
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        val tramo = (w - context.dp(6)) / opciones.size
        pintura.style = Paint.Style.FILL
        pintura.color = 0x12FFFFFF
        canvas.drawRoundRect(0f, 0f, w, h, h / 2, h / 2, pintura)
        // Sin ninguna elegida no hay pieza que dibujar.
        if (elegida >= 0) {
            val x = context.dp(3) + lugar * tramo
            val extra = estirado * context.dp(5)
            val alto = context.dp(3) + estirado * context.dp(2)
            pintura.color = 0x2EFFFFFF
            canvas.drawRoundRect(x - extra, alto, x + tramo + extra, h - alto, h / 2, h / 2, pintura)
            pintura.style = Paint.Style.STROKE
            pintura.strokeWidth = context.dp(1f)
            pintura.color = 0x38FFFFFF
            canvas.drawRoundRect(x - extra, alto, x + tramo + extra, h - alto, h / 2, h / 2, pintura)
            pintura.style = Paint.Style.FILL
        }
        val base = h / 2 - (pintura.ascent() + pintura.descent()) / 2
        for ((i, opcion) in opciones.withIndex()) {
            pintura.color = when {
                !permitida(i) -> 0xFF555555.toInt()
                i == elegida -> 0xFFFFFFFF.toInt()
                else -> SUAVE
            }
            canvas.drawText(opcion, context.dp(3) + tramo * (i + 0.5f), base, pintura)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled) return false
        if (event.action == MotionEvent.ACTION_UP) {
            val i = (event.x * opciones.size / width).toInt().coerceIn(0, opciones.size - 1)
            if (i != elegida && permitida(i)) elegir(i)
        }
        return true
    }

    private fun elegir(i: Int) {
        val desde = lugar
        elegida = i
        animacion?.cancel()
        animacion = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 320
            addUpdateListener {
                val t = it.animatedValue as Float
                lugar = desde + (i - desde) * t
                estirado = sin(t * Math.PI.toFloat()) * minOf(1f, abs(i - desde))
                invalidate()
            }
            start()
        }
        alElegir(i)
    }
}

/** Un interruptor. */
@SuppressLint("ViewConstructor")
class Llave(context: Context, private var puesta: Boolean, private val alCambiar: (Boolean) -> Unit) : View(context) {
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG)

    init {
        isFocusable = true
        setOnClickListener {
            puesta = !puesta
            invalidate()
            alCambiar(puesta)
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(context.dp(44), context.dp(24))
    }

    // Puesta se ve clara y neutra: el naranja es solo la voz.
    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        pintura.color = if (puesta) CLARO else 0x24FFFFFF
        canvas.drawRoundRect(0f, 0f, w, h, h / 2, h / 2, pintura)
        pintura.color = if (puesta) 0xFF000000.toInt() else 0xFFFFFFFF.toInt()
        canvas.drawCircle(if (puesta) w - h / 2 else h / 2, h / 2, h / 2 - context.dp(3), pintura)
    }
}

/** Una barra de 0 a 100. */
@SuppressLint("ViewConstructor")
class Deslizante(
    context: Context,
    private var valor: Int,
    private val minimo: Int = 0,
    private val alCambiar: (Int) -> Unit,
) : View(context) {
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG)

    /** Mientras el dedo la lleva, nadie debe rearmar la hoja. */
    var sujeta = false
        private set

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(resolveSize(context.dp(200), widthMeasureSpec), context.dp(28))
    }

    override fun onDraw(canvas: Canvas) {
        val medio = height / 2f
        val bola = context.dp(9f)
        val x = bola + (width - 2 * bola) * valor / 100f
        val grosor = context.dp(1.5f)
        pintura.color = 0x24FFFFFF
        canvas.drawRoundRect(0f, medio - grosor, width.toFloat(), medio + grosor, grosor, grosor, pintura)
        pintura.color = CLARO
        canvas.drawRoundRect(0f, medio - grosor, x, medio + grosor, grosor, grosor, pintura)
        pintura.color = 0xFFFFFFFF.toInt()
        canvas.drawCircle(x, medio, bola, pintura)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled) return false
        sujeta = event.actionMasked != MotionEvent.ACTION_UP && event.actionMasked != MotionEvent.ACTION_CANCEL
        if (event.actionMasked == MotionEvent.ACTION_CANCEL) return true
        parent.requestDisallowInterceptTouchEvent(true)
        val bola = context.dp(9f)
        val nuevo = ((event.x - bola) / (width - 2 * bola) * 100).toInt().coerceIn(minimo, 100)
        if (nuevo != valor) {
            valor = nuevo
            invalidate()
            alCambiar(nuevo)
        }
        return true
    }
}
