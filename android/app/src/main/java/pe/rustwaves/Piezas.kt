package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.net.Uri
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.SeekBar
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sin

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

/** Con `crece` en falso no lo agranda «Por partes»: su lugar es fijo. */
fun Context.texto(
    tamano: Float,
    color: Int = 0xFFFFFFFF.toInt(),
    grueso: Boolean = false,
    parte: Parte = when {
        grueso -> if (tamano < 16f) Parte.SUBTITULOS else Parte.TITULOS
        else -> if (tamano < 13f) Parte.NOTAS else Parte.TEXTO
    },
    crece: Boolean = true,
) = Rotulo(this, tamano, parte, grueso && parte == Parte.TEXTO, crece).apply { setTextColor(color) }

fun Context.fondo(color: Int, radio: Float, borde: Int = 0, grueso: Float = 1f) = GradientDrawable().apply {
    setColor(color)
    cornerRadius = dp(radio)
    if (borde != 0) setStroke(dp(grueso).toInt(), borde)
}

/**
 * Varias opciones en una fila; la elegida va bajo una pieza de vidrio que se
 * desliza. Se dibuja de 40 dp y se toca en los 48 que mide. Si la letra no cabe,
 * las opciones van una debajo de otra. Cada opción es una vista sin dibujo: así
 * el lector de pantalla las recorre, dice cuál está puesta y las elige.
 */
@SuppressLint("ViewConstructor")
class Segmento(
    context: Context,
    val opciones: List<String>,
    private var elegida: Int,
    private val permitida: (Int) -> Boolean = { true },
    /** La que abre algo: se puede tocar siempre y la pieza no va a ella. */
    private val abre: Int = -1,
    private val alElegir: (Int) -> Unit,
) : ViewGroup(context), Escrito {
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        vestir(context, Parte.TEXTO, 13f, fuerte = true)
    }
    private var lugar = elegida.toFloat()
    private var estirado = 0f
    private var animacion: ValueAnimator? = null

    /** Las opciones van en columna. */
    private var pila = false

    init {
        setWillNotDraw(false)
        for ((i, opcion) in opciones.withIndex()) {
            addView(View(context).apply {
                contentDescription = opcion
                seMarca(RadioButton::class.java) { i == elegida }
                setOnClickListener { if (i == abre) alElegir(i) else if (i != elegida) elegir(i) }
                isEnabled = permitida(i)
            })
        }
    }

    override fun vestir() {
        pintura.vestir(context, Parte.TEXTO, 13f, fuerte = true)
        requestLayout()
        invalidate()
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val (ancho, alto) = if (pila) width to height / opciones.size else width / opciones.size to height
        for (i in opciones.indices) {
            val (x, y) = if (pila) 0 to i * alto else i * ancho to 0
            getChildAt(i).layout(x, y, x + ancho, y + alto)
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val ancho = resolveSize(context.dp(56) * opciones.size, widthMeasureSpec)
        val tramo = (ancho - context.dp(6)) / opciones.size
        pila = opciones.any { pintura.measureText(it) > tramo - context.dp(4) }
        setMeasuredDimension(ancho, if (pila) context.dp(48) * opciones.size + context.dp(6) else context.dp(48))
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val orilla = context.dp(3f)
        val arriba = if (pila) 0f else context.dp(4f)
        val abajo = height - arriba
        val tramo = if (pila) w - 2 * orilla else (w - 2 * orilla) / opciones.size
        val alto = if (pila) (abajo - 2 * orilla) / opciones.size else abajo - arriba - 2 * orilla
        val radio = context.dp(20f)
        pintura.style = Paint.Style.FILL
        pintura.color = 0x12FFFFFF
        canvas.drawRoundRect(0f, arriba, w, abajo, radio, radio, pintura)
        // Sin ninguna elegida no hay pieza que dibujar.
        if (elegida >= 0) {
            val x = orilla + if (pila) 0f else lugar * tramo
            val y = arriba + orilla + if (pila) lugar * alto else 0f
            val ancha = if (pila) 0f else estirado * context.dp(5f)
            val baja = if (pila) 0f else estirado * context.dp(2f)
            fun pieza() = canvas.drawRoundRect(x - ancha, y + baja, x + tramo + ancha, y + alto - baja, radio, radio, pintura)
            pintura.color = 0x2EFFFFFF
            pieza()
            pintura.style = Paint.Style.STROKE
            pintura.strokeWidth = context.dp(1f)
            pintura.color = 0x38FFFFFF
            pieza()
            pintura.style = Paint.Style.FILL
        }
        val base = arriba + orilla + (alto - pintura.ascent() - pintura.descent()) / 2
        for ((i, opcion) in opciones.withIndex()) {
            pintura.color = when {
                !permitida(i) -> 0xFF555555.toInt()
                i == elegida -> 0xFFFFFFFF.toInt()
                else -> SUAVE
            }
            val x = if (pila) w / 2 else orilla + tramo * (i + 0.5f)
            canvas.drawText(opcion, x, if (pila) base + i * alto else base, pintura)
        }
    }

    private fun elegir(i: Int) {
        val desde = lugar
        elegida = i
        animacion?.cancel()
        animacion = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 240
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

/**
 * «Oír la PC | Enviar», sobre el botón de la izquierda. Se dibuja de 32 dp de
 * alto y se toca en los 48 que mide.
 */
@SuppressLint("ViewConstructor")
class Sentido(context: Context, alElegir: (enviar: Boolean) -> Unit) : LinearLayout(context) {
    private var enviar = false
    private val lados = listOf(false, true).map { suyo ->
        context.texto(12f, parte = Parte.TEXTO).apply {
            background = InsetDrawable(context.fondo(0xFF3B3B3B.toInt(), 13f), 0, context.dp(11), 0, context.dp(11))
            gravity = Gravity.CENTER
            // Con letra muy grande se achica hasta caber; `isSingleLine` lo impediría.
            maxLines = 1
            setAutoSizeTextTypeUniformWithPresetSizes(intArrayOf(9, 10, 11, 12), TypedValue.COMPLEX_UNIT_SP)
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            seMarca(RadioButton::class.java) { enviar == suyo }
            setOnClickListener { alElegir(suyo) }
        }
    }

    init {
        background = InsetDrawable(context.fondo(0xFF121212.toInt(), 16f, 0xFF242424.toInt()), 0, context.dp(8), 0, context.dp(8))
        // El fondo impone el suyo: el margen es solo a los lados.
        setPadding(context.dp(3), 0, context.dp(3), 0)
        for (lado in lados) addView(lado, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f))
    }

    /** Una de las dos mitades. */
    fun lado(enviar: Boolean): View = lados[if (enviar) 1 else 0]

    fun pintar(enviar: Boolean) {
        this.enviar = enviar
        val nombres = listOf(tx("Oír la PC", "Hear PC"), tx("Enviar", "Send"))
        for ((i, lado) in lados.withIndex()) {
            val elegido = (i == 1) == enviar
            lado.text = nombres[i]
            lado.setTextColor(if (elegido) 0xFFFFFFFF.toInt() else 0xFFA0A0A0.toInt())
            lado.engrosar(elegido)
            lado.background.alpha = if (elegido) 255 else 0
        }
    }
}

/** Para el lector de pantalla, la vista es una `clase` (casilla, opción o llave) y dice si está marcada. */
fun View.seMarca(clase: Class<*>, marcada: () -> Boolean) {
    accessibilityDelegate = object : View.AccessibilityDelegate() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.className = clase.name
            info.isCheckable = true
            @Suppress("DEPRECATION")
            info.isChecked = marcada()
        }
    }
}

/** Un interruptor. */
@SuppressLint("ViewConstructor")
class Llave(context: Context, inicial: Boolean, private val alCambiar: (Boolean) -> Unit) : View(context) {
    var puesta = inicial
        private set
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
        mover(((event.x - bola) / (width - 2 * bola) * 100).toInt())
        return true
    }

    private fun mover(a: Int) {
        val nuevo = a.coerceIn(minimo, 100)
        if (nuevo == valor) return
        valor = nuevo
        invalidate()
        alCambiar(nuevo)
    }

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.comoBarra(valor, minimo, isEnabled)
    }

    override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean {
        val nuevo = (if (isEnabled) barraMovida(action, arguments, valor) else null)
            ?: return super.performAccessibilityAction(action, arguments)
        mover(nuevo)
        return true
    }
}

/** Para el lector de pantalla, una barra de `minimo` a 100 que él también mueve. */
fun AccessibilityNodeInfo.comoBarra(valor: Int, minimo: Int = 0, seMueve: Boolean = true) {
    className = SeekBar::class.java.name
    @Suppress("DEPRECATION")
    rangeInfo = AccessibilityNodeInfo.RangeInfo.obtain(
        AccessibilityNodeInfo.RangeInfo.RANGE_TYPE_INT, minimo.toFloat(), 100f, valor.toFloat(),
    )
    if (!seMueve) return
    addAction(AccessibilityAction.ACTION_SET_PROGRESS)
    if (valor < 100) addAction(AccessibilityAction.ACTION_SCROLL_FORWARD)
    if (valor > minimo) addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD)
}

/** A dónde la lleva el lector, de 5 en 5; `null`, no era para moverla. */
fun barraMovida(accion: Int, datos: Bundle?, valor: Int): Int? = when (accion) {
    AccessibilityAction.ACTION_SCROLL_FORWARD.id -> valor + 5
    AccessibilityAction.ACTION_SCROLL_BACKWARD.id -> valor - 5
    AccessibilityAction.ACTION_SET_PROGRESS.id ->
        datos?.getFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE)?.roundToInt()
    else -> null
}
