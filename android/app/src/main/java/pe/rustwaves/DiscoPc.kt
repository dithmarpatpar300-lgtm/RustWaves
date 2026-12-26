package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Path
import android.os.Build
import android.text.TextUtils
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewOutlineProvider
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.widget.Button
import android.widget.FrameLayout
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin

/**
 * El disco de la portada: la carátula de lo que suena en la PC y su nombre
 * debajo. Está siempre, suene algo o no. Un toque abre «Tu PC»; mantenerlo
 * apretado pausa o sigue.
 */
@SuppressLint("ViewConstructor")
class DiscoPc(context: Context, private val baile: Baile, alAbrir: () -> Unit) : FrameLayout(context) {
    private val d = resources.displayMetrics.density

    /** Lo que va dentro del borde: de aquí sale la carátula hacia la hoja. */
    val tapa = Relevo(context, esTexto = false).apply {
        outlineProvider = object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) = outline.setOval(0, 0, view.width, view.height)
        }
        clipToOutline = true
        // Se aclara mientras se aprieta.
        foreground = context.alPulsar(0x40FFFFFF)
    }

    /** En pausa: oscuro y con el triángulo de seguir. */
    private val velo = FrameLayout(context).apply {
        background = context.fondo(0x99000000.toInt(), 24f)
        addView(context.icono(R.drawable.ic_seguir, 22, -1), LayoutParams(context.dp(22), context.dp(22), Gravity.CENTER))
        alpha = 0f
    }
    private var pausado = false
    private val nombre = Relevo(context, esTexto = true)

    /** Lo que se ve ahora: solo se toca si cambia. */
    private var pintado: Any? = null
    private var medio: MedioPc? = null
    private var fijo = false

    init {
        clipChildren = false
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        fun enDisco(cual: View) = addView(
            cual,
            LayoutParams(context.dp(DENTRO), context.dp(DENTRO), Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply {
                topMargin = context.dp(CENTRO - DENTRO / 2)
            },
        )
        enDisco(tapa)
        enDisco(velo)
        addView(nombre, LayoutParams(MATCH_PARENT, context.dp(16), Gravity.TOP).apply { topMargin = context.dp(CENTRO + 36) })
        for (muda in listOf(tapa, velo, nombre)) muda.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        setOnClickListener {
            // Apenas, y solo si el celular vibra al tocar.
            performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
            alAbrir()
        }
        // Al devolver que sí, Android vibra. Sin nada que pausar, sigue siendo un toque.
        setOnLongClickListener {
            val suyo = medio?.takeIf { it.pausa } ?: return@setOnLongClickListener false
            Enlace.mandarPc(suyo.id, if (suyo.suena) OrdenPc.PAUSAR else OrdenPc.SEGUIR)
            true
        }
    }

    /** Lo que da [Sonando] y si la PC deja controlarla. Con una hoja encima no se llama: se pone al día al cerrarla. */
    fun mirar(nuevo: MedioPc?, enlazado: Boolean) {
        val control = Enlace.control
        // Recién conectado aún no se sabe: sigue apagado, sin decir nada que no se sepa.
        val senal = enlazado && control != null && (control.sabe == 0 || control.sabe == 1 && control.permiso >= 0)
        val permiso = control?.permiso == 1
        // Por dónde va cambia siempre, y aquí no se enseña.
        val ahora = listOf(nuevo?.copy(va = 0), Caratula.imagen, senal, permiso, Ajustes.ingles)
        if (ahora != pintado) {
            pintado = ahora
            medio = nuevo
            pintar(nuevo, senal, permiso)
        }
        if (fijo != baile.fijo) {
            fijo = baile.fijo
            invalidate()
        }
    }

    private fun pintar(medio: MedioPc?, senal: Boolean, permiso: Boolean) {
        isEnabled = senal
        val dicho = when {
            !senal -> tx("Sin señal", "No signal")
            medio != null -> medio.titulo.ifEmpty { medio.programa }
            permiso -> tx("Nada suena", "Nothing playing")
            else -> tx("Controlar la PC", "Control the PC")
        }
        if (medio != null) {
            tapa.ponerTapa(medio, DENTRO, 20f)
        } else {
            val dibujo = if (senal && !permiso) R.drawable.ic_mando else R.drawable.ic_nota
            tapa.poner(dibujo) {
                context.icono(dibujo, 22, 0xFFCFCFCF.toInt()).apply {
                    val aire = context.dp((DENTRO - 22) / 2)
                    setPadding(aire, aire, aire, aire)
                    minimumHeight = context.dp(DENTRO)
                }
            }
        }
        tapa.alpha = if (senal) 1f else APAGADO
        nombre.poner(dicho to (medio != null)) {
            context.texto(12f, if (medio != null) CLARO else SUAVE).apply {
                text = dicho
                isSingleLine = true
                ellipsize = TextUtils.TruncateAt.END
                // No crece con la letra: no cabría. La hoja sí lo muestra en grande.
                hasta(12f)
                minHeight = context.dp(16)
                gravity = Gravity.CENTER
            }
        }
        pausar(medio?.suena == false)
        val quien = medio?.artista.orEmpty().takeIf { medio?.titulo?.isNotEmpty() == true && it.isNotEmpty() }
        contentDescription = listOfNotNull(tx("Tu PC", "Your PC"), dicho, quien).joinToString(", ")
        invalidate()
    }

    /** Cambia en 0,12 s, y solo cuando la PC lo confirma. */
    private fun pausar(si: Boolean) {
        if (si == pausado) return
        pausado = si
        velo.animate().cancel()
        val hasta = if (si) 1f else 0f
        if (isShown && ValueAnimator.areAnimatorsEnabled()) velo.animate().alpha(hasta).duration = 120 else velo.alpha = hasta
    }

    /** Sin nadie mirando no queda ni un título. */
    fun soltar() {
        tapa.vaciar()
        nombre.vaciar()
        medio = null
        pintado = null
        contentDescription = null
    }

    // --- Para el lector de pantalla. ---

    override fun getAccessibilityClassName(): CharSequence = Button::class.java.name

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.removeAction(AccessibilityAction.ACTION_LONG_CLICK)
        val suyo = medio?.takeIf { it.pausa } ?: return
        val dicho = if (suyo.suena) tx("Pausa", "Pause") else tx("Seguir", "Resume")
        info.addAction(AccessibilityAction(AccessibilityAction.ACTION_LONG_CLICK.id, dicho))
        if (Build.VERSION.SDK_INT >= 30) info.stateDescription = if (suyo.suena) tx("Sonando", "Playing") else tx("En pausa", "Paused")
    }

    // --- El borde, que baila con lo que suena. ---

    private val relleno = Paint(Paint.ANTI_ALIAS_FLAG)
    private val trazo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
    }
    private val camino = Path()

    // Se hacen una vez: en cada cuadro solo se suman.
    private val forma = contorno(RADIO * d, RADIO * d, RADIO * d, PASOS)
    private val senos = FloatArray(PASOS * 3) { sin(angulo(it)) }
    private val cosenos = FloatArray(PASOS * 3) { cos(angulo(it)) }
    private val alcance = FloatArray(PASOS) { VAIVEN * d * sin(PI.toFloat() * it / PASOS) }

    private fun angulo(i: Int) = 2 * PI.toFloat() * VUELTAS[i % 3] * (i / 3) / PASOS

    override fun dispatchDraw(canvas: Canvas) {
        val x = width / 2f
        val y = CENTRO * d
        val radio = RADIO * d
        val alfa = tapa.alpha
        relleno.color = 0xFF0D0D0D.toInt()
        relleno.alpha = (255 * alfa).toInt()
        canvas.drawCircle(x, y, radio, relleno)
        super.dispatchDraw(canvas)
        pasada(canvas, -1, 0.14f * alfa, 1f) { drawCircle(x, y, radio, trazo) }
        val fuerza = baile.fuerza
        if (fijo) {
            pasada(canvas, -1, 0.12f, 6f) { drawCircle(x, y, radio, trazo) }
            pasada(canvas, -1, 1f, 1.6f) { drawCircle(x, y, radio, trazo) }
        } else if (fuerza >= Baile.MINIMO) {
            trazar(x, y, 0f, -1f)
            pasada(canvas, -1, 0.12f * fuerza, 6f) { drawPath(camino, trazo) }
            pasada(canvas, -1, fuerza, 1.6f) { drawPath(camino, trazo) }
            trazar(x, y, 2.1f, 1f)
            pasada(canvas, CLARO, 0.4f * fuerza, 1f) { drawPath(camino, trazo) }
        }
    }

    private inline fun pasada(canvas: Canvas, color: Int, alfa: Float, grueso: Float, dibujar: Canvas.() -> Unit) {
        trazo.color = color
        trazo.alpha = (alfa * 255).toInt()
        trazo.strokeWidth = grueso * d
        canvas.dibujar()
    }

    /** Deja en [camino] el borde ondulado, como el de los botones. */
    private fun trazar(x: Float, y: Float, desfase: Float, sentido: Float) {
        val bandas = baile.bandas
        val fase = desfase + sentido * baile.cuadro * 0.14f
        val seno = sin(fase)
        val coseno = cos(fase)
        val total = max(1f, bandas[0] + bandas[1] + bandas[2])
        camino.rewind()
        for (i in 0 until PASOS) {
            var ondas = 0f
            for (k in 0..2) ondas += bandas[k] * (senos[i * 3 + k] * coseno + cosenos[i * 3 + k] * seno)
            val empuje = alcance[i] * ondas / total
            // El contorno empieza a la derecha: de lado, empieza arriba, donde no se aparta.
            val px = x + forma[i * 5 + 1] + forma[i * 5 + 3] * empuje
            val py = y - forma[i * 5] - forma[i * 5 + 2] * empuje
            if (i == 0) camino.moveTo(px, py) else camino.lineTo(px, py)
        }
        camino.close()
    }

    companion object {
        /** Lo que mide para el dedo, con el nombre, en dp. */
        const val ANCHO = 112
        const val ALTO = 88

        /** Lo que baja el centro del disco dentro de su sitio, y su radio. */
        const val CENTRO = 32
        const val RADIO = 28

        /** El centro del disco, a la izquierda del dibujo de la PC. */
        const val LADO = 108

        /** Lo que mide la carátula. */
        private const val DENTRO = 48

        /** Hasta dónde se aparta el borde. */
        private const val VAIVEN = 5
        private const val PASOS = 124
        private val VUELTAS = intArrayOf(2, 5, 10)
        private const val APAGADO = 0.45f
    }
}
