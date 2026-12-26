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

/**
 * Lo que sonó en graves, medios y agudos. Cada banda es una cuerda: su origen
 * vibra con la altura que tiene y al ritmo de su tono, y la onda viaja hasta el
 * final de la línea. La voz y el sonido de la PC se dibujan con esto, igual aquí
 * y en la PC.
 */
class Estela {
    private val puntos = Array(3) { FloatArray(PUNTOS) }
    private var escribir = 0
    private val cuerdas = Array(3) { FloatArray(CUERDA) }
    private val fases = FloatArray(3)
    private var cabeza = 0

    /** La altura del cuadro anterior. Se reutiliza: aquí se pasa 30 veces por segundo. */
    private val antes = FloatArray(3)

    private fun byte(onda: Long, i: Int) = (onda shr (8 * i) and 255L).toFloat()

    /** Un cuadro con lo que dan [Nativo.ondaVoz] u [Nativo.ondaPc]; la altura sigue a la reacción. */
    fun empujar(onda: Long) {
        val reaccion = Ajustes.reaccion
        val sube = if (reaccion == 0) 0.14f else if (reaccion == 2) 0.8f else 0.35f
        val baja = if (reaccion == 0) 0.035f else if (reaccion == 2) 0.22f else 0.08f
        for (k in 0..2) antes[k] = banda(k, PUNTOS - 1)
        for (k in 0..2) {
            val meta = byte(onda, k) / 255f
            val valor = antes[k] + (meta - antes[k]) * if (meta > antes[k]) sube else baja
            puntos[k][escribir] = if (valor < 0.002f) 0f else valor
        }
        escribir = (escribir + 1) % PUNTOS
        for (j in 1..POR_CUADRO) {
            val parte = j.toFloat() / POR_CUADRO
            for (k in 0..2) {
                // El ritmo viene en sextos de vaivén por segundo.
                val vuelta = 2 * PI.toFloat()
                fases[k] = (fases[k] + vuelta * byte(onda, 3 + k) / 6 / (30 * POR_CUADRO)) % vuelta
                val alto = antes[k] + (banda(k, PUNTOS - 1) - antes[k]) * parte
                cuerdas[k][cabeza] = alto * sin(fases[k])
            }
            cabeza = (cabeza + 1) % CUERDA
        }
    }

    fun limpiar() {
        puntos.forEach { it.fill(0f) }
        cuerdas.forEach { it.fill(0f) }
    }

    /** La banda `k` (0 graves, 1 medios, 2 agudos); en `i`, 0 es lo más viejo. */
    fun banda(k: Int, i: Int) = puntos[k][(escribir + i) % PUNTOS]

    /** Cuánto se aparta la cuerda de la banda `k` en `u` del camino: 0 es el origen y 1 el final. */
    fun cuerda(k: Int, u: Float): Float {
        val i = (1f - u.coerceIn(0f, 1f)) * (CUERDA - 1)
        val antes = i.toInt().coerceAtMost(CUERDA - 2)
        val a = cuerdas[k][(cabeza + antes) % CUERDA]
        val b = cuerdas[k][(cabeza + antes + 1) % CUERDA]
        return a + (b - a) * (i - antes)
    }

    companion object {
        const val PUNTOS = 40

        /** Muestras de cada cuerda por cuadro y en total: 36 cuadros, 1,2 segundos a 30. */
        private const val POR_CUADRO = 16
        const val CUERDA = 36 * POR_CUADRO
    }
}

/** Lo que se dibuja del sonido. Avanza un cuadro cada vez que se le pide. */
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
    var cuadro = 0
        private set
    /** La voz, lo que suena de la PC y lo que se le envía. */
    val voz = Estela()
    val pc = Estela()
    val envio = Estela()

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

    /** La banda de la voz que más suena en `i`; 0 es lo más viejo. */
    fun pico(i: Int) = maxOf(voz.banda(0, i), voz.banda(1, i), voz.banda(2, i))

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
        if (Enlace.oyendo) pc.empujar(Enlace.ondaPc)
        if (Enlace.enviando) envio.empujar(Enlace.ondaEnvio)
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
        val (sube, baja) = when (Ajustes.reaccion) {
            0 -> 0.14f to 0.035f
            2 -> 0.8f to 0.22f
            else -> 0.35f to 0.08f
        }
        fuerza += (nivel - fuerza) * if (nivel > fuerza) sube else baja
        voz.empujar(Enlace.ondaVoz)
    }

    private fun db(x: Float) = 20f * log10(max(x, 1e-5f))

    companion object {
        /** Lo que mide el borde suave del frente que llega. */
        const val BORDE = 0.15f
        private const val DURACION = 1.4f
        private const val LLEGADA = 0.45f
        private const val PAUSA = 0.08f
        private const val REGRESO = 0.5f
    }
}

/** Las vueltas de cada banda en el borde de un botón. */
private val VUELTAS = intArrayOf(3, 7, 15)

/**
 * Cuánto se aparta una línea, de −1 a 1: las tres bandas guardan su proporción.
 * `fase` es el ángulo de cada una.
 */
private inline fun empuje(banda: (Int) -> Float, fase: (Int) -> Float): Float {
    var ondas = 0f
    var total = 0f
    for (k in 0..2) {
        val nivel = banda(k)
        ondas += nivel * sin(fase(k))
        total += nivel
    }
    return ondas / max(total, 1f)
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
 * El contorno de un rectángulo de medio ancho `m`, medio alto `n` y esquinas de
 * radio `r` (si son iguales, un círculo): x, y, normal y avance de cada punto.
 * Empieza en el centro del lado derecho.
 */
fun contorno(m: Float, n: Float, r: Float, pasos: Int): FloatArray {
    val a = m - r
    val b = n - r
    val arco = r * PI.toFloat() / 2
    // Medio lado, esquina, lado, esquina, lado, esquina, lado, esquina, medio.
    val largos = floatArrayOf(b, arco, 2 * a, arco, 2 * b, arco, 2 * a, arco, b)
    val total = largos.sum()
    val puntos = FloatArray(pasos * 5)
    for (i in 0 until pasos) {
        var s = i.toFloat() / pasos * total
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
            puntos[i * 5 + 4] = i.toFloat() / pasos
        }
        fun curva(cx: Float, cy: Float, desde: Double) {
            val angulo = desde + s / r
            val nx = cos(angulo).toFloat()
            val ny = sin(angulo).toFloat()
            poner(cx + r * nx, cy + r * ny, nx, ny)
        }
        when (tramo) {
            0 -> poner(m, s, 1f, 0f)
            1 -> curva(a, b, 0.0)
            2 -> poner(a - s, n, 0f, 1f)
            3 -> curva(-a, b, PI / 2)
            4 -> poner(-m, b - s, -1f, 0f)
            5 -> curva(-a, -b, PI)
            6 -> poner(-a + s, -n, 0f, -1f)
            7 -> curva(a, -b, PI * 1.5)
            else -> poner(m, -b + s, 1f, 0f)
        }
    }
    return puntos
}

private const val PASOS = 192

/** En cuántos pedazos se traza una línea del enlace: uno por muestra de su cuerda. */
private const val TRAMOS = Estela.CUERDA - 1

/**
 * El enlace, de pie: la PC arriba y, abajo, sus dos caminos: a la derecha tu
 * voz, que sube, y a la izquierda el sonido: el de la PC, que baja, o el del
 * celular, que sube. Los recuadros no se mueven: baila su borde.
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
    private val mascara = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN) }
    private val mover = Matrix()
    private var rampa: Shader? = null
    private val tapa = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN) }
    private var llegar: Shader? = null
    private var hilos: Shader? = null
    private val punto = mancha(0xFFFFBE78.toInt())
    private val puntoGris = mancha(0xFFD2D2D2.toInt())
    private val relleno = Paint(Paint.ANTI_ALIAS_FLAG)
    private val boton = contorno(52 * d, 52 * d, 52 * d, PASOS)
    private var nodo = FloatArray(PASOS * 5)

    /** Lo que hay del centro a cada botón. */
    private val brazo = 80 * d

    /** Si suena lo de la PC. Al parar, lo que sonó no queda para la próxima. */
    var oyendo = false
        set(valor) {
            field = valor
            if (!valor) pulso.pc.limpiar()
        }

    /** Si se envía a la PC lo que suena aquí. */
    var enviando = false
        set(valor) {
            field = valor
            if (!valor) pulso.envio.limpiar()
        }

    /** Si lo que se envía llega: hay conexión y algo elegido. Sin eso, ni hilos ni PC iluminada. */
    var sube = false

    /** Si hay conexión: sin ella la línea va a trazos. */
    var enlazado = false

    /** Con el micrófono encendido, el aro del botón queda en naranja. */
    var encendido = false

    /** La mitad de lo que mide el recuadro de la PC, en dp. */
    var medio = 0
        set(valor) {
            if (field == valor) return
            field = valor
            nodo = contorno(valor * d, valor * d, valor * 0.556f * d, PASOS)
        }

    /** Lo que baja su centro, en dp. */
    var bajada = 0
    private val centroPc get() = bajada * d
    private val medioPc get() = medio * d

    /** Dónde empiezan y acaban los hilos: en el borde del botón y en el del recuadro. */
    private val ya get() = height - 180 * d
    private val yb get() = centroPc + medioPc

    /** La x del camino de ese lado (1 voz, -1 sonido) a la altura `u` (0 botón, 1 PC). */
    private fun base(x: Float, lado: Float, u: Float): Float {
        val s = min(1f, (1f - u) * 1.8f)
        return x + lado * brazo * s * s * (3f - 2f * s)
    }

    /** Deja en [camino] la línea de un lado, ondulada lo que diga `empuje`. */
    private fun curva(x: Float, lado: Float, empuje: (Int, Float) -> Float) {
        camino.rewind()
        for (i in 0..TRAMOS) {
            val u = i / TRAMOS.toFloat()
            val px = base(x, lado, u) + empuje(i, u)
            val py = ya + (yb - ya) * u
            if (i == 0) camino.moveTo(px, py) else camino.lineTo(px, py)
        }
    }

    private fun lineaEnReposo() {
        linea.color = if (enlazado) 0x24FFFFFF else 0xFF2E2E2E.toInt()
        linea.pathEffect = if (enlazado) null else rayas
    }

    /** El sonido: hilos blancos que bajan de la PC o, al enviar, suben a ella. */
    private fun sonido(canvas: Canvas, x: Float) {
        if (!oyendo && !sube) {
            curva(x, -1f) { _, _ -> 0f }
            lineaEnReposo()
            canvas.drawPath(camino, linea)
            return
        }
        trazo.shader = null
        trazo.color = CLARO
        if (sube) {
            haz(canvas, x, -1f, pulso.envio) { u -> u }
        } else {
            // Sale de la PC, arriba: así la onda baja.
            haz(canvas, x, -1f, pulso.pc) { u -> 1f - u }
        }
    }

    /**
     * Los tres hilos de un lado. `desde` dice cuánto hay del origen del sonido
     * a cada altura y `cuanto`, qué parte queda allí.
     */
    private fun haz(
        canvas: Canvas,
        x: Float,
        lado: Float,
        estela: Estela,
        cuanto: (Float) -> Float = { 1f },
        desde: (Float) -> Float,
    ) {
        val alto = min(56 * d, x - brazo - 8 * d)
        // Primero los finos: el de graves queda encima. Las puntas se afinan.
        for (k in 2 downTo 0) {
            curva(x, lado) { _, u ->
                alto * min(1f, sin(PI.toFloat() * u) * 1.5f) * cuanto(u) * estela.cuerda(k, desde(u))
            }
            hebra(canvas, k)
        }
    }

    /** Traza [camino] como el hilo `k` de un haz: su halo y su línea. */
    private fun hebra(canvas: Canvas, k: Int) {
        trazo.alpha = (ALFAS[k] * 0.14f * 255).toInt()
        trazo.strokeWidth = GROSORES[k] * 3.5f * d
        canvas.drawPath(camino, trazo)
        trazo.alpha = (ALFAS[k] * 255).toInt()
        trazo.strokeWidth = GROSORES[k] * d
        canvas.drawPath(camino, trazo)
    }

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
        val sale = media(pulso.voz, Estela.PUNTOS - 5, vivo)
        // Al enviar, la PC se ilumina de blanco con lo que le llega.
        val llega = if (sube) media(pulso.envio, 0, true) else media(pulso.voz, 0, vivo)
        val suena = if (enviando) pulso.envio else pulso.pc
        val aqui = media(suena, Estela.PUNTOS - 5, oyendo || enviando)
        recuadro(canvas, boton, 52 * d, x + brazo, height - 128 * d, -1f, sale, encendido)
        recuadro(canvas, boton, 52 * d, x - brazo, height - 128 * d, -1f, aqui, oyendo || enviando, blanco = true)
        // Lo que une la PC con el disco de lo que suena en ella.
        linea.pathEffect = null
        linea.color = 0x24FFFFFF
        canvas.drawLine(x - (DiscoPc.LADO - DiscoPc.RADIO) * d, centroPc, x - medioPc, centroPc, linea)
        recuadro(canvas, nodo, medioPc, x, centroPc, 1f, llega, sube, blanco = sube)
        if (height < 330 * d) return
        sonido(canvas, x)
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
            canvas.foco(relleno, punto, base(x, 1f, pulso.frente), ya + (yb - ya) * pulso.frente, 16 * d, 16 * d, alfa)
        }
    }

    /** La línea de la voz en reposo, solo donde la señal no está. */
    private fun gris(canvas: Canvas, x: Float) {
        lineaEnReposo()
        curva(x, 1f) { _, _ -> 0f }
        val largo = yb - ya
        val vuelve = pulso.regreso
        for ((de, hasta) in pulso.gris()) {
            if (hasta <= de) continue
            // Se recorta la línea entera, así las rayas no se corren al crecer.
            canvas.save()
            canvas.clipRect(0f, ya + largo * hasta, width.toFloat(), ya + largo * de)
            canvas.drawPath(camino, linea)
            canvas.restore()
            if (vuelve <= 0f || vuelve >= 1f) continue
            for (punta in floatArrayOf(de, hasta)) {
                if (punta > 0f && punta < 1f) {
                    canvas.foco(relleno, puntoGris, base(x, 1f, punta), ya + largo * punta, 10 * d, 10 * d, 0.55f * (1f - vuelve))
                }
            }
        }
    }

    /** Las bandas en cinco cuadros desde `desde`; calladas si no hay sonido. */
    private fun media(estela: Estela, desde: Int, hay: Boolean) = FloatArray(3) { k ->
        var suma = 0f
        if (hay) for (i in desde until desde + 5) suma += estela.banda(k, i)
        suma / 5
    }

    /** Los hilos de la voz, que suben. */
    private fun trazar(canvas: Canvas, x: Float) {
        trazo.shader = hilos
        haz(canvas, x, 1f, pulso.voz, { pulso.enPunto(it) }) { u -> u }
    }

    private fun recuadro(
        canvas: Canvas,
        forma: FloatArray,
        medio: Float,
        cx: Float,
        cy: Float,
        giro: Float,
        bandas: FloatArray,
        aro: Boolean,
        blanco: Boolean = false,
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
            trazo.color = if (blanco) CLARO else NARANJA
            trazo.strokeWidth = 2 * d
            canvas.drawPath(camino, trazo)
        }
        val amplitud = maxOf(bandas[0], bandas[1], bandas[2])
        val fuerza = min(1f, amplitud * 3)
        if (fuerza < 0.02f) return
        val baila = if (Ajustes.bordes && ValueAnimator.areAnimatorsEnabled()) 6 * d else 0f
        val colores = if (blanco) intArrayOf(SUAVE, -1, CLARO) else intArrayOf(ROJO, NARANJA, AMBAR)
        trazo.shader = LinearGradient(cx - medio, 0f, cx + medio, 0f, colores, null, Shader.TileMode.CLAMP)
        // Una línea nítida y su eco: con más, el borde se emborrona.
        for (eco in 0..1) {
            val desfase = if (eco == 0) 0f else 2.1f
            val sentido = if (eco == 0) -1f else 1f
            trazarBorde { u ->
                baila * sin(PI.toFloat() * u) *
                    empuje({ bandas[it] }, { 2 * PI.toFloat() * VUELTAS[it] * u + desfase + sentido * pulso.cuadro * 0.14f })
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
        canvas.foco(relleno, punto, base(x, 1f, u), ya + (yb - ya) * u, 14 * d, 14 * d, alfa)
        if (pulso.desde == Desde.AMBOS) {
            canvas.foco(relleno, punto, base(x, 1f, 1f - u), yb - (yb - ya) * u, 14 * d, 14 * d, alfa)
        }
    }

    private companion object {
        /** Los tres hilos de un haz, iguales que en la PC: graves, medios y agudos. */
        val ALFAS = floatArrayOf(1f, 0.8f, 0.6f)
        val GROSORES = floatArrayOf(2.8f, 1.7f, 1.1f)
    }
}
