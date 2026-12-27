package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.drawable.Drawable
import android.text.style.ReplacementSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import kotlin.math.roundToInt

/** Una batería que se sabe: de 0 a 100 y si está cargando. */
data class Bateria(val carga: Int, val cargando: Boolean) {
    /** Se ve en rojo. */
    val baja get() = carga <= 15 && !cargando

    /** La de la PC, para el lector de pantalla. */
    fun dichaDeLaPc() = tx("Batería de tu PC, $carga %", "Your PC battery, $carga %") +
        if (cargando) tx(", cargando", ", charging") else ""

    companion object {
        /** Como la da [Nativo.bateriaPc]. */
        fun de(dicho: Int) = if (dicho < 0) null else Bateria(dicho and 0xFF, dicho and 0x100 != 0)
    }
}

/** La pila de la maqueta, en 24 × 16 dp y con el color de lo que la rodea. */
class Pila(context: Context, private val bateria: Bateria, private val color: Int) : Drawable() {
    private val dp = context.dp(1f)
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val rayo = Path().apply {
        moveTo(11f, 1.5f)
        lineTo(7.5f, 8.5f)
        lineTo(12.5f, 8.5f)
        lineTo(9f, 14.5f)
    }

    init {
        setBounds(0, 0, intrinsicWidth, intrinsicHeight)
    }

    override fun getIntrinsicWidth() = (24 * dp).roundToInt()

    override fun getIntrinsicHeight() = (16 * dp).roundToInt()

    override fun draw(canvas: Canvas) {
        canvas.save()
        canvas.translate(bounds.left.toFloat(), bounds.top.toFloat())
        canvas.scale(dp, dp)
        pintura.style = Paint.Style.STROKE
        pintura.strokeWidth = 1.3f
        pintura.color = color
        canvas.drawRoundRect(1f, 3f, 19f, 13f, 2.5f, 2.5f, pintura)
        canvas.drawLine(22f, 6.5f, 22f, 9.5f, pintura)
        pintura.style = Paint.Style.FILL
        pintura.color = if (bateria.baja) ROJO else color
        if (bateria.carga > 0) canvas.drawRoundRect(3f, 5f, 3f + 14f * bateria.carga / 100f, 11f, 1f, 1f, pintura)
        if (bateria.cargando) {
            pintura.style = Paint.Style.STROKE
            pintura.strokeWidth = 1.8f
            pintura.color = VERDE
            canvas.drawPath(rayo, pintura)
        }
        canvas.restore()
    }

    override fun setAlpha(alpha: Int) {}

    override fun setColorFilter(colorFilter: ColorFilter?) {}

    @Deprecated("Android ya no la usa", ReplaceWith("PixelFormat.TRANSLUCENT"))
    override fun getOpacity() = PixelFormat.TRANSLUCENT

    private companion object {
        const val ROJO = 0xFFFF5252.toInt()
        const val VERDE = 0xFF3DDC84.toInt()
    }
}

/** Un dibujo (la pila, el rayo) dentro de un texto, centrado en su renglón y sin hacerlo más alto. */
class DibujoEnTexto(private val dibujo: Drawable, private val aire: Int = 0) : ReplacementSpan() {
    override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
        if (fm != null) paint.getFontMetricsInt(fm)
        return dibujo.intrinsicWidth + aire
    }

    override fun draw(
        canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float,
        top: Int, y: Int, bottom: Int, paint: Paint,
    ) {
        val medio = y + (paint.fontMetrics.ascent + paint.fontMetrics.descent) / 2
        canvas.save()
        canvas.translate(x, medio - dibujo.intrinsicHeight / 2f)
        dibujo.draw(canvas)
        canvas.restore()
    }
}

/** Un equipo y su batería: su dibujo, su nombre, una nota si toca y la pila con su número. `mando`: un botón al final. */
@SuppressLint("ViewConstructor")
class FilaBateria(context: Context, dibujo: Int, nombre: String, mando: View? = null) : LinearLayout(context) {
    private val nota = context.nota("", tamano = 12.5f)
    private val pila = ImageView(context)
    private val cifra = context.texto(14f).apply { fontFeatureSettings = "tnum" }
    private var pintada: Any? = null

    init {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(72)
        setPadding(0, context.dp(12), 0, context.dp(12))
        isFocusable = true
        val cuadro = FrameLayout(context).apply {
            background = context.fondo(0xFF1C1C1C.toInt(), 12f)
            addView(context.icono(dibujo, 20, 0xFFCFCFCF.toInt()), FrameLayout.LayoutParams(context.dp(20), context.dp(20), Gravity.CENTER))
        }
        val textos = context.columna().apply {
            addView(context.texto(14f).renglon(20f / 14).apply { text = nombre }, MATCH_PARENT, WRAP_CONTENT)
            addView(nota, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(2) })
        }
        addView(cuadro, context.dp(40), context.dp(40))
        addView(textos, LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(16) })
        addView(pila, LayoutParams(context.dp(24), context.dp(16)).apply { marginStart = context.dp(16) })
        addView(cifra, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(4) })
        for (i in 0 until childCount) getChildAt(i).importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        if (mando != null) addView(mando, (mando.layoutParams as LayoutParams).apply { marginStart = context.dp(12) })
    }

    /** `dicho`, para el lector de pantalla. */
    fun pintar(bateria: Bateria?, dicha: CharSequence?, dicho: String) {
        val ahora = Triple(bateria, dicha?.toString(), dicho)
        if (ahora == pintada) return
        pintada = ahora
        nota.text = dicha
        nota.visibility = if (dicha == null) View.GONE else View.VISIBLE
        for (suya in listOf(pila, cifra)) suya.visibility = if (bateria == null) View.GONE else View.VISIBLE
        if (bateria != null) {
            pila.setImageDrawable(Pila(context, bateria, 0xFFFFFFFF.toInt()))
            cifra.text = "${bateria.carga} %"
        }
        contentDescription = dicho
    }
}
