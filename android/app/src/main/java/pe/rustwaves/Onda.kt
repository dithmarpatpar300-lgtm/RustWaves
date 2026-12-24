package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.Shader
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/** Desde dónde se limpia la onda: el lado de quien cortó la voz. */
enum class Desde { CELULAR, PC, AMBOS }

/** Lo que se dibuja de la voz. Avanza un cuadro cada vez que se le pide. */
class Pulso {
    var vivo = false
    var desde = Desde.CELULAR

    /** 0 es la onda entera; 1, ya limpia. */
    var limpieza = 1f
        private set
    /** Cuánto lleva recorrido la señal que llega, de 0 a 1. */
    var entra = 0f
        private set

    /** Segundos desde que quedó limpia. */
    private var despues = PAUSA + REGRESO
    var fuerza = 0f
        private set
    var agudos = 0f
        private set
    var cuadro = 0
        private set
    private val picos = FloatArray(PUNTOS)
    private var escribir = 0

    val animando get() = vivo || limpieza < 1f || despues < PAUSA + REGRESO

    /** Cuánto queda de la voz en conjunto. */
    val presente get() = (1f - limpieza) * (1f - limpieza) * entra

    /** Hasta dónde llegó la señal (0 en el celular, 1 en la PC). */
    val frente get() = 1f - (1f - entra) * (1f - entra) * (1f - entra)

    /** Cuánto va de la vuelta de la línea gris, de 0 a 1. */
    val regreso get() = if (limpieza < 1f) 0f else ((despues - PAUSA) / REGRESO).coerceIn(0f, 1f)

    /**
     * Los tramos de línea gris que se ven (0 en el celular, 1 en la PC): nunca
     * donde todavía hay señal.
     */
    fun gris(): List<Pair<Float, Float>> {
        // Por delante de la señal que llega.
        if (limpieza <= 0f) return listOf(min(1f, frente * (1f + BORDE)) to 1f)
        if (limpieza < 1f) return emptyList()
        val e = 1f - (1f - regreso) * (1f - regreso) * (1f - regreso)
        return when {
            e >= 1f -> listOf(0f to 1f)
            desde == Desde.CELULAR -> listOf(0f to e)
            desde == Desde.PC -> listOf(1f - e to 1f)
            else -> listOf(0f to e / 2, 1f - e / 2 to 1f)
        }
    }

    /** 0 es lo más viejo. */
    fun pico(i: Int) = picos[(escribir + i) % PUNTOS]

    /** Cuánto queda en el punto `x` (0 en el celular, 1 en la PC). */
    fun enPunto(x: Float): Float {
        val llegado = if (entra >= 1f) 1f else ((frente * (1f + BORDE) - x) / BORDE).coerceIn(0f, 1f)
        if (limpieza <= 0f) return llegado
        val d = when (desde) {
            Desde.CELULAR -> x
            Desde.PC -> 1f - x
            Desde.AMBOS -> min(x, 1f - x) * 2f
        }
        return ((d - limpieza * 1.35f + 0.35f) / 0.35f).coerceIn(0f, 1f) * (1f - limpieza * 0.5f) * llegado
    }

    fun avanzar(segundos: Float) {
        cuadro++
        if (!vivo) {
            // La última señal queda quieta y solo se va apagando.
            if (limpieza >= 1f) despues = min(PAUSA + REGRESO, despues + segundos)
            limpieza = min(1f, limpieza + segundos / DURACION)
            return
        }
        // Cada vez que vuelve, entra de nuevo desde el micrófono.
        if (limpieza > 0f) entra = 0f
        limpieza = 0f
        despues = 0f
        entra = min(1f, entra + segundos / LLEGADA)
        val nivel = ((db(Enlace.rms) + 48f) / 40f).coerceIn(0f, 1f)
        picos[escribir] = ((db(Enlace.pico) + 42f) / 40f).coerceIn(0f, 1f)
        escribir = (escribir + 1) % PUNTOS
        val (sube, baja) = when (Ajustes.reaccion) {
            0 -> 0.14f to 0.035f
            2 -> 0.8f to 0.22f
            else -> 0.35f to 0.08f
        }
        val seguir = { actual: Float, meta: Float -> actual + (meta - actual) * if (meta > actual) sube else baja }
        fuerza = seguir(fuerza, nivel)
        agudos = seguir(agudos, min(1f, Enlace.agudos) * nivel)
    }

    private fun db(x: Float) = 20f * log10(max(x, 1e-5f))

    companion object {
        const val PUNTOS = 40

        /** Lo que mide el borde suave del frente que llega. */
        const val BORDE = 0.15f
        private const val DURACION = 1.4f
        private const val LLEGADA = 0.45f
        private const val PAUSA = 0.08f
        private const val REGRESO = 0.5f
    }
}

private const val ROJO = 0xFFCE301E.toInt()
private const val NARANJA = 0xFFF74C00.toInt()
private const val AMBAR = 0xFFFF9628.toInt()

private fun conAlfa(color: Int, alfa: Float) = (color and 0x00FFFFFF) or ((alfa * 255).toInt() shl 24)

/** Una mancha de color que se desvanece hacia fuera; se estira al dibujarla. */
private fun mancha(color: Int) = RadialGradient(
    0f, 0f, RADIO,
    intArrayOf(color, conAlfa(color, 0.38f), conAlfa(color, 0f)),
    floatArrayOf(0f, 0.55f, 1f),
    Shader.TileMode.CLAMP,
)

private const val RADIO = 100f

private fun Canvas.foco(pintura: Paint, color: Shader, x: Float, y: Float, rx: Float, ry: Float, alfa: Float) {
    if (alfa < 0.01f) return
    save()
    translate(x, y)
    scale(rx / RADIO, ry / RADIO)
    pintura.shader = color
    pintura.alpha = (alfa * 255).toInt()
    drawCircle(0f, 0f, RADIO, pintura)
    restore()
}

/** La luz de fondo, que responde a la voz. */
@SuppressLint("ViewConstructor")
class Luz(context: Context, private val pulso: Pulso) : View(context) {
    private val relleno = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rojo = mancha(ROJO)
    private val naranja = mancha(NARANJA)

    override fun onDraw(canvas: Canvas) {
        val parte = pulso.presente
        if (!Ajustes.luz || parte <= 0f) return
        val w = width.toFloat()
        val h = height.toFloat()
        val f = pulso.fuerza
        canvas.foco(relleno, naranja, w / 2, h * 0.55f, w * (0.55f + 0.3f * f), h * (0.12f + 0.12f * f), min(0.34f, f * 0.42f) * parte)
        canvas.foco(relleno, rojo, w / 2, h * 1.03f, w * (0.7f + 0.3f * f), h * 0.16f, min(0.5f, f * 0.55f) * parte)
    }
}

/**
 * El contorno de un cuadrado de medio lado `m` y esquinas de radio `r` (si son
 * iguales, un círculo): x, y, normal y avance de cada punto. Empieza en el
 * centro del lado derecho.
 */
private fun contorno(m: Float, r: Float): FloatArray {
    val a = m - r
    val arco = r * PI.toFloat() / 2
    // Medio lado, esquina, lado, esquina, lado, esquina, lado, esquina, medio.
    val largos = floatArrayOf(a, arco, 2 * a, arco, 2 * a, arco, 2 * a, arco, a)
    val total = largos.sum()
    val puntos = FloatArray(PASOS * 5)
    for (i in 0 until PASOS) {
        var s = i.toFloat() / PASOS * total
        var tramo = 0
        while (tramo < 8 && s > largos[tramo]) {
            s -= largos[tramo]
            tramo++
        }
        fun poner(x: Float, y: Float, nx: Float, ny: Float) {
            puntos[i * 5] = x
            puntos[i * 5 + 1] = y
            puntos[i * 5 + 2] = nx
            puntos[i * 5 + 3] = ny
            puntos[i * 5 + 4] = i.toFloat() / PASOS
        }
        fun curva(cx: Float, cy: Float, desde: Double) {
            val angulo = desde + s / r
            val nx = cos(angulo).toFloat()
            val ny = sin(angulo).toFloat()
            poner(cx + r * nx, cy + r * ny, nx, ny)
        }
        when (tramo) {
            0 -> poner(m, s, 1f, 0f)
            1 -> curva(a, a, 0.0)
            2 -> poner(a - s, m, 0f, 1f)
            3 -> curva(-a, a, PI / 2)
            4 -> poner(-m, a - s, -1f, 0f)
            5 -> curva(-a, -a, PI)
            6 -> poner(-a + s, -m, 0f, -1f)
            7 -> curva(a, -a, PI * 1.5)
            else -> poner(m, -a + s, 1f, 0f)
        }
    }
    return puntos
}

private const val PASOS = 192

/**
 * El enlace, de pie: el micrófono abajo, quien escucha arriba y los hilos
 * entre los dos. Los recuadros no se mueven: baila su borde.
 */
@SuppressLint("ViewConstructor")
class Vinculo(context: Context, private val pulso: Pulso) : View(context) {
    private val d = resources.displayMetrics.density
    private val trazo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val linea = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = d
    }
    private val fondo = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x0DFFFFFF }
    private val rayas = DashPathEffect(floatArrayOf(4 * d, 6 * d), 0f)
    private val camino = Path()
    private val xs = FloatArray(Pulso.PUNTOS)
    private val ys = FloatArray(Pulso.PUNTOS)
    private val mascara = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN) }
    private val mover = Matrix()
    private var rampa: Shader? = null
    private val tapa = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN) }
    private var llegar: Shader? = null
    private var hilos: Shader? = null
    private val punto = mancha(0xFFFFBE78.toInt())
    private val puntoGris = mancha(0xFFD2D2D2.toInt())
    private val relleno = Paint(Paint.ANTI_ALIAS_FLAG)
    private val boton = contorno(56 * d, 56 * d)
    private val nodo = contorno(36 * d, 20 * d)

    /** Si hay conexión: sin ella la línea va a trazos. */
    var enlazado = false

    /** Con el micrófono encendido, el aro del botón queda en naranja. */
    var encendido = false

    /** Dónde empiezan y acaban los hilos. */
    private val ya get() = height - 144 * d
    private val yb get() = 96 * d

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        hilos = LinearGradient(0f, ya, 0f, yb, intArrayOf(ROJO, NARANJA, AMBAR), null, Shader.TileMode.CLAMP)
        rampa = LinearGradient(0f, ya, 0f, ya + 0.35f * (yb - ya), 0, 0xFF000000.toInt(), Shader.TileMode.CLAMP)
        mascara.shader = rampa
        llegar = LinearGradient(0f, ya, 0f, ya + Pulso.BORDE * (yb - ya), 0xFF000000.toInt(), 0, Shader.TileMode.CLAMP)
        tapa.shader = llegar
    }

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val vivo = pulso.vivo
        // Lo nuevo sale del micrófono y viaja hacia arriba.
        val sale = if (vivo) media(Pulso.PUNTOS - 5) else 0f
        val llega = if (vivo) media(0) else 0f
        recuadro(canvas, boton, 56 * d, x, height - 88 * d, -1f, sale, encendido)
        recuadro(canvas, nodo, 36 * d, x, 60 * d, 1f, llega, false)
        if (height < 250 * d) return
        gris(canvas, x)
        if (pulso.limpieza >= 1f) return
        val alto = height.toFloat()
        val capa = canvas.saveLayerAlpha(0f, 0f, width.toFloat(), alto, ((1f - pulso.limpieza * 0.5f) * 255).toInt())
        trazar(canvas, x)
        if (pulso.limpieza > 0f) borrar(canvas)
        if (pulso.entra < 1f) {
            mover.setTranslate(0f, (pulso.frente * (1f + Pulso.BORDE) - Pulso.BORDE) * (yb - ya))
            llegar?.setLocalMatrix(mover)
            canvas.drawRect(0f, 0f, width.toFloat(), alto, tapa)
        }
        canvas.restoreToCount(capa)
        if (pulso.limpieza > 0f) {
            frente(canvas, x)
        } else if (pulso.entra < 1f) {
            val alfa = 0.9f * (1f - pulso.entra * 0.5f)
            canvas.foco(relleno, punto, x, ya + (yb - ya) * pulso.frente, 16 * d, 16 * d, alfa)
        }
    }

    /** La línea en reposo, solo donde la señal no está. */
    private fun gris(canvas: Canvas, x: Float) {
        linea.color = if (enlazado) 0x24FFFFFF else 0xFF2E2E2E.toInt()
        linea.pathEffect = if (enlazado) null else rayas
        val largo = yb - ya
        val vuelve = pulso.regreso
        for ((de, hasta) in pulso.gris()) {
            if (hasta <= de) continue
            // Se recorta la línea entera, así las rayas no se corren al crecer.
            canvas.save()
            canvas.clipRect(x - 4 * d, ya + largo * hasta, x + 4 * d, ya + largo * de)
            canvas.drawLine(x, ya, x, yb, linea)
            canvas.restore()
            if (vuelve <= 0f || vuelve >= 1f) continue
            for (punta in floatArrayOf(de, hasta)) {
                if (punta > 0f && punta < 1f) {
                    canvas.foco(relleno, puntoGris, x, ya + largo * punta, 10 * d, 10 * d, 0.55f * (1f - vuelve))
                }
            }
        }
    }

    private fun media(desde: Int): Float {
        var suma = 0f
        for (i in desde until desde + 5) suma += pulso.pico(i)
        return suma / 5
    }

    /** Los cuatro hilos; lo más nuevo, abajo. */
    private fun trazar(canvas: Canvas, x: Float) {
        // De pie, con menos vueltas: con las mismas que tumbada parece un resorte.
        val rizo = (0.45f + 0.8f * pulso.agudos) * 0.62f
        val alto = min(96 * d, x - 8 * d)
        trazo.shader = hilos
        for (k in ESCALAS.indices) {
            val signo = if (k % 2 == 1) -1f else 1f
            for (i in 0 until Pulso.PUNTOS) {
                val u = i / (Pulso.PUNTOS - 1f)
                val amplitud = pulso.pico(Pulso.PUNTOS - 1 - i) * alto * ESCALAS[k] * sin(PI.toFloat() * u) * pulso.enPunto(u)
                xs[i] = x + signo * amplitud * sin(i * rizo + DESFASES[k] - pulso.cuadro * 0.12f)
                ys[i] = ya + (yb - ya) * u
            }
            camino.rewind()
            camino.moveTo(xs[0], ys[0])
            for (i in 1 until Pulso.PUNTOS - 1) {
                camino.quadTo(xs[i], ys[i], (xs[i] + xs[i + 1]) / 2, (ys[i] + ys[i + 1]) / 2)
            }
            camino.lineTo(xs[Pulso.PUNTOS - 1], ys[Pulso.PUNTOS - 1])
            trazo.alpha = (ALFAS[k] * 0.14f * 255).toInt()
            trazo.strokeWidth = GROSORES[k] * 3.5f * d
            canvas.drawPath(camino, trazo)
            trazo.alpha = (ALFAS[k] * 255).toInt()
            trazo.strokeWidth = GROSORES[k] * d
            canvas.drawPath(camino, trazo)
        }
    }

    private fun recuadro(
        canvas: Canvas,
        forma: FloatArray,
        medio: Float,
        cx: Float,
        cy: Float,
        giro: Float,
        amplitud: Float,
        aro: Boolean,
    ) {
        // `giro` lleva el punto de unión (el centro del lado derecho) arriba (-1) o abajo (1).
        fun trazarBorde(ondula: (Float) -> Float) {
            camino.rewind()
            for (i in 0 until PASOS) {
                val empuje = ondula(forma[i * 5 + 4])
                val px = forma[i * 5] + forma[i * 5 + 2] * empuje
                val py = forma[i * 5 + 1] + forma[i * 5 + 3] * empuje
                val x = cx - giro * py
                val y = cy + giro * px
                if (i == 0) camino.moveTo(x, y) else camino.lineTo(x, y)
            }
            camino.close()
        }
        trazarBorde { 0f }
        canvas.drawPath(camino, fondo)
        linea.pathEffect = null
        linea.color = 0x24FFFFFF
        canvas.drawPath(camino, linea)
        trazo.shader = null
        if (aro) {
            trazo.color = NARANJA
            trazo.strokeWidth = 2 * d
            canvas.drawPath(camino, trazo)
        }
        val fuerza = min(1f, amplitud * 3)
        if (fuerza < 0.02f) return
        val baila = if (Ajustes.bordes && ValueAnimator.areAnimatorsEnabled()) amplitud * 6 * d else 0f
        trazo.shader = LinearGradient(cx - medio, 0f, cx + medio, 0f, intArrayOf(ROJO, NARANJA, AMBAR), null, Shader.TileMode.CLAMP)
        // Una línea nítida y su eco: con más, el borde se emborrona.
        for (eco in 0..1) {
            val vueltas = if (eco == 0) 6 else 4
            val desfase = if (eco == 0) 0f else 2.1f
            val sentido = if (eco == 0) -1f else 1f
            trazarBorde { u ->
                baila * sin(PI.toFloat() * u) * sin(2 * PI.toFloat() * vueltas * u + desfase + sentido * pulso.cuadro * 0.14f)
            }
            if (eco == 0) {
                trazo.alpha = (0.12f * fuerza * 255).toInt()
                trazo.strokeWidth = 6 * d
                canvas.drawPath(camino, trazo)
            }
            trazo.alpha = ((if (eco == 0) 1f else 0.4f) * fuerza * 255).toInt()
            trazo.strokeWidth = (if (eco == 0) 1.6f else 1f) * d
            canvas.drawPath(camino, trazo)
        }
    }

    /** Quita el color de donde la limpieza ya pasó. */
    private fun borrar(canvas: Canvas) {
        val w = width.toFloat()
        val largo = yb - ya
        val mitad = if (pulso.desde == Desde.AMBOS) 0.5f else 1f
        mover.setScale(1f, mitad, 0f, ya)
        mover.postTranslate(0f, (pulso.limpieza * 1.35f - 0.35f) * largo * mitad)
        rampa?.setLocalMatrix(mover)
        val fin = ya + largo * mitad
        if (pulso.desde != Desde.PC) canvas.drawRect(0f, min(ya, fin), w, max(ya, fin), mascara)
        if (pulso.desde != Desde.CELULAR) {
            canvas.save()
            canvas.scale(1f, -1f, 0f, (ya + yb) / 2)
            canvas.drawRect(0f, min(ya, fin), w, max(ya, fin), mascara)
            canvas.restore()
        }
    }

    /** Un punto de luz que recorre la línea delante de la limpieza. */
    private fun frente(canvas: Canvas, x: Float) {
        val f = pulso.limpieza * 1.35f - 0.2f
        if (f <= 0f || f >= 1f) return
        val alfa = (1f - pulso.limpieza) * 0.9f
        val u = when (pulso.desde) {
            Desde.CELULAR -> f
            Desde.PC -> 1f - f
            Desde.AMBOS -> f / 2
        }
        canvas.foco(relleno, punto, x, ya + (yb - ya) * u, 14 * d, 14 * d, alfa)
        if (pulso.desde == Desde.AMBOS) canvas.foco(relleno, punto, x, yb - (yb - ya) * u, 14 * d, 14 * d, alfa)
    }

    private companion object {
        val ESCALAS = floatArrayOf(1f, 0.75f, 0.55f, 0.9f)
        val DESFASES = floatArrayOf(0f, 1.7f, 3.4f, 5.1f)
        val ALFAS = floatArrayOf(1f, 0.6f, 0.38f, 0.2f)
        val GROSORES = floatArrayOf(2.2f, 1.4f, 1.2f, 1f)
    }
}
