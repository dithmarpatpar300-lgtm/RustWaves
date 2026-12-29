package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.graphics.drawable.TransitionDrawable
import android.os.Build
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sign

/** Lo que enseña una página: su título, lo que se desplaza y lo que queda siempre abajo. */
class Contenido(val titulo: String, val cuerpo: List<View>, val pie: View? = null)

/**
 * Un bloque negro de filas. Si la hoja cambia, las que siguen se reconocen y van a
 * su sitio nuevo. `recorta`: sus filas llegan al borde y no deben salirse de él.
 */
@SuppressLint("ViewConstructor")
class Bloque(context: Context, private val recorta: Boolean = false) : LinearLayout(context) {
    init {
        orientation = VERTICAL
        background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
        clipToOutline = recorta
    }

    /** Enseña solo `alto` de los `suyo` que mide, con su borde entero. */
    fun cortar(alto: Int, suyo: Int) {
        bottom = top + alto
        clipToOutline = recorta || alto != suyo
    }
}

/**
 * Una hoja al pie de la pantalla: la barrita, la cabecera y lo que se desplaza.
 * Aquí está todo lo que se mueve: entra, sale, sigue al dedo, rebota y cambia de
 * alto sin saltos. Lo de cada hoja es solo su contenido.
 */
@SuppressLint("ViewConstructor")
abstract class HojaMovil(context: Context, color: Int, altoDeLaBarrita: Int, private val alCerrar: () -> Unit) :
    FrameLayout(context) {
    /** Cuánto tapa la hoja la pantalla, de 0 a 1. */
    var alTapar: ((Float) -> Unit)? = null

    private val densidad = resources.displayMetrics.density
    private val raya = View(context).apply {
        background = TransitionDrawable(
            arrayOf<Drawable>(context.fondo(0xFF666666.toInt(), 2f), context.fondo(0xFFC8C8C8.toInt(), 2f)),
        )
    }
    private val barrita = FrameLayout(context).apply {
        setOnClickListener { alCerrar() }
        val lugar = LayoutParams(context.dp(40), context.dp(4), Gravity.TOP or Gravity.CENTER_HORIZONTAL)
        addView(raya, lugar.apply { topMargin = context.dp(10) })
    }

    /** Lo que va junto a la barrita, encima de la página. */
    protected val cabeza = FrameLayout(context)
    private val sitio = Sitio(context)
    private val caja = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        // Sin desenfoque detrás (Android 10 y 11) la hoja es más opaca.
        background = context.fondo(color or if (Build.VERSION.SDK_INT >= 31) 0xE6000000.toInt() else 0xF5000000.toInt(), 32f, RAYA)
        clipToOutline = true
        isClickable = true
    }

    /** La página que se ve. */
    protected var puesta: Vista? = null
        private set

    /** Cuánto está bajada, en dp. */
    private var y = 0.0
    private var yendo: Movimiento? = null
    private var alLlegar: (() -> Unit)? = null

    /** El cambio de alto en marcha. */
    private var creciendo: Muelle? = null
    private val fundidos = mutableListOf<Fundido>()
    private var cambio: Cambio? = null
    private var reloj: ValueAnimator? = null

    private var dedo: Dedo? = null
    private var encendida = false

    /** La velocidad con que la soltó el dedo que la oculta. */
    private var impulso: Double? = null
    private val alSoltarla = mutableListOf<() -> Unit>()
    private var entro = false
    protected var seVa = false
        private set

    init {
        // Al bajar sale por el borde de la pantalla, no se corta en la barra del sistema.
        clipToPadding = false
        // Tocar fuera cierra.
        setOnClickListener { alCerrar() }
        val arriba = FrameLayout(context).apply {
            addView(cabeza, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(24) })
            addView(barrita, MATCH_PARENT, context.dp(altoDeLaBarrita))
        }
        caja.addView(arriba, MATCH_PARENT, WRAP_CONTENT)
        caja.addView(sitio, MATCH_PARENT, WRAP_CONTENT)
        // Los 8 dp de arriba los deja el sitio de las páginas, que al rebotar los puede pisar.
        addView(caja, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply {
            setMargins(context.dp(8), 0, context.dp(8), context.dp(8))
        })
    }

    protected fun nombrar(barrita: String, ventana: String? = null) {
        this.barrita.contentDescription = barrita
        if (ventana != null) caja.accessibilityPaneTitle = ventana
    }

    /** Mientras valga, lo de dentro no se lleva la hoja; la barrita y la cabecera, sí. */
    protected open fun sujeta() = false

    /** Ni un dedo la lleva ni hay nada a medias: se puede rehacer lo que se ve. */
    protected fun tranquila() = dedo?.lleva != true && !seVa && !moviendose()

    /** Ahora o, si un dedo lleva la hoja, cuando la suelte. */
    protected fun alSoltar(que: () -> Unit) {
        if (dedo?.lleva == true) alSoltarla += que else que()
    }

    private fun animada() = ValueAnimator.areAnimatorsEnabled()

    private fun aPx(dp: Double) = (dp * densidad).toFloat()

    // --- El tiempo. ---

    private fun moviendose() = yendo != null || creciendo != null || fundidos.isNotEmpty()

    private fun mover() {
        if (reloj != null) return
        var antes = 0L
        // Un animador, y no un reloj suelto, para ir a la velocidad que diga el sistema.
        reloj = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 60_000
            addUpdateListener {
                val ahora = it.currentPlayTime
                // Tras un parón se sigue desde donde estaba, sin saltar.
                paso(min(50L, ahora - antes).toDouble())
                antes = ahora
            }
            start()
        }
    }

    private fun parar() {
        reloj?.cancel()
        reloj = null
    }

    private fun paso(ms: Double) {
        yendo?.let {
            val llego = it.paso(ms)
            y = it.donde
            if (llego) {
                yendo = null
                val luego = alLlegar
                alLlegar = null
                if (luego != null) {
                    pintar()
                    parar()
                    return luego()
                }
            }
        }
        creciendo?.let {
            val llego = it.paso(ms)
            if (llego) creciendo = null
            sitio.fijo = if (llego) -1 else aPx(it.donde).roundToInt()
        }
        for (fundido in fundidos.toList()) {
            fundido.t += ms
            val p = min(1.0, fundido.t / fundido.dura).toFloat()
            fundido.cuadro(p)
            if (p == 1f) {
                fundidos.remove(fundido)
                fundido.alFin()
            }
        }
        if (creciendo == null && fundidos.isEmpty()) quitarCambio()
        pintar()
        if (!moviendose()) parar()
    }

    private fun pintar() {
        caja.translationY = aPx(y)
        // El fondo se aclara a la vez que baja la hoja.
        alTapar?.invoke((1 - max(0f, caja.translationY) / afuera()).coerceIn(0f, 1f))
        if (!sitio.isLayoutRequested) cambio?.colocar()
    }

    /** Cuánto hay que bajar la hoja para que no se vea, en píxeles. */
    private fun afuera() = max(1f, caja.height + paddingBottom + context.dp(8f))

    private fun fundir(dura: Double, cuadro: (Float) -> Unit, alFin: () -> Unit = {}) {
        cuadro(0f)
        fundidos += Fundido(dura, cuadro, alFin)
    }

    private fun acabarFundidos() {
        val todos = fundidos.toList()
        fundidos.clear()
        for (fundido in todos) {
            fundido.cuadro(1f)
            fundido.alFin()
        }
        quitarCambio()
    }

    private fun quitarCambio() {
        cambio?.quitar()
        cambio = null
    }

    // --- Entrar e irse. ---

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        super.onLayout(changed, left, top, right, bottom)
        if (entro) return
        entro = true
        if (animada()) {
            y = (afuera() / densidad).toDouble()
            yendo = PorCurva(y, 0.0, 240.0, PASA::getInterpolation)
            mover()
        }
        pintar()
    }

    /** Baja hasta salir y entonces `alFin`. Mientras tanto, los toques son de la pantalla. */
    open fun irse(alFin: () -> Unit) {
        seVa = true
        dedo = null
        val hasta = (afuera() / densidad).toDouble()
        val suelta = impulso
        alLlegar = alFin
        if (!animada()) {
            y = hasta
            return acabarDeIrse()
        }
        yendo = if (suelta != null) Caida(y, suelta, hasta) else PorCurva(y, hasta, 200.0, SALE::getInterpolation)
        mover()
    }

    /** Lo que quede de irse, ya: entra otra hoja. */
    fun acabarDeIrse() {
        parar()
        pintar()
        val luego = alLlegar
        alLlegar = null
        luego?.invoke()
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        parar()
    }

    // --- El dedo. ---

    override fun dispatchTouchEvent(event: MotionEvent) = !seVa && super.dispatchTouchEvent(event)

    /** Quien lo pide se queda con el dedo: un deslizante o la lista que se desplaza. */
    override fun requestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {
        if (disallowIntercept) dedo?.let { soltar(it, 0, cortado = true) }
        super.requestDisallowInterceptTouchEvent(disallowIntercept)
    }

    override fun onInterceptTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) tocar(event) else seguir(event)
        return dedo?.movio == true
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        // Sin arrastre, es un toque fuera de la hoja.
        if (dedo?.movio != true) return super.onTouchEvent(event)
        seguir(event)
        return true
    }

    private fun tocar(event: MotionEvent) {
        dedo = null
        val enCaja = event.y - caja.top - caja.translationY
        if (enCaja < 0 || enCaja >= caja.height || event.x < caja.left || event.x >= caja.right) return
        val dentro = enCaja >= sitio.top
        // Con la lista a medio bajar, el dedo es de la lista.
        if (dentro && (sujeta() || (puesta?.rollo?.scrollY ?: 0) > 0)) return
        val nuevo = Dedo(event.getPointerId(0), event.x, event.y, dentro)
        dedo = nuevo
        if (yendo != null) {
            // Se la coge donde esté, también en pleno rebote.
            agarrar(nuevo, event.y, event.eventTime)
        } else if (!dentro && !enUnMando(event.x - caja.left, enCaja)) {
            encender(true)
        }
    }

    /** Si en ese punto de la hoja hay un botón de la cabecera. */
    private fun enUnMando(x: Float, y: Float) = (0 until cabeza.childCount).map(cabeza::getChildAt).any {
        it.isClickable && it.visibility == VISIBLE &&
            x >= it.left + cabeza.left && x < it.right + cabeza.left && y >= it.top + cabeza.top && y < it.bottom + cabeza.top
    }

    private fun seguir(event: MotionEvent) {
        val suyo = dedo ?: return
        val cual = event.findPointerIndex(suyo.id)
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE -> if (cual >= 0) llevar(suyo, event.getX(cual), event.getY(cual), event.eventTime)
            MotionEvent.ACTION_UP -> soltar(suyo, event.eventTime, cortado = false)
            MotionEvent.ACTION_POINTER_UP -> if (cual == event.actionIndex) soltar(suyo, event.eventTime, cortado = false)
            MotionEvent.ACTION_CANCEL -> soltar(suyo, event.eventTime, cortado = true)
        }
    }

    private fun agarrar(suyo: Dedo, donde: Float, cuando: Long) {
        yendo = null
        suyo.lleva = true
        suyo.de = (donde / densidad).toDouble()
        suyo.base = Tacto.encoge(y)
        suyo.rastro = Rastro(cuando, suyo.de)
        encender(true)
    }

    private fun llevar(suyo: Dedo, x: Float, donde: Float, cuando: Long) {
        val dx = abs(x - suyo.x) / densidad
        val dy = (donde - suyo.y) / densidad
        if (!suyo.lleva) {
            // De lado no es para la hoja; y hacia arriba, si queda contenido, es para la lista.
            val otro = dx > 12 && dx > abs(dy) || suyo.dentro && dy < -Tacto.AGARRE && puesta?.rollo?.cabe() != true
            if (otro) return soltar(suyo, cuando, cortado = true)
            if (abs(dy) < Tacto.AGARRE) return
            suyo.movio = true
            agarrar(suyo, suyo.y + aPx(sign(dy) * Tacto.AGARRE), cuando)
        } else if (abs(dy) > 4) {
            suyo.movio = true
        }
        val ahora = (donde / densidad).toDouble()
        suyo.rastro?.seguir(cuando, ahora)
        y = Tacto.estira(suyo.base + ahora - suyo.de)
        pintar()
    }

    private fun soltar(suyo: Dedo, cuando: Long, cortado: Boolean) {
        dedo = null
        encender(false)
        if (!suyo.lleva) return
        // Cortado por el sistema, o un toque mientras se movía: sigue a su sitio.
        val vale = !cortado && suyo.movio
        val veloz = if (vale) suyo.rastro?.velocidad(cuando) ?: 0.0 else 0.0
        if (vale && Tacto.seVa(y, (caja.height / densidad).toDouble(), veloz)) {
            impulso = veloz
            return alCerrar()
        }
        if (!animada()) {
            y = 0.0
            pintar()
        } else if (y != 0.0) {
            yendo = Tacto.vuelta(y, veloz)
            mover()
        }
        val pendientes = alSoltarla.toList()
        alSoltarla.clear()
        pendientes.forEach { it() }
    }

    /** La barrita, mientras se la tiene cogida. */
    private fun encender(si: Boolean) {
        if (si == encendida) return
        encendida = si
        raya.animate().scaleX(if (si) 1.2f else 1f).duration = 80
        val luz = raya.background as TransitionDrawable
        val dura = if (animada()) 80 else 0
        if (si) luz.startTransition(dura) else luz.reverseTransition(dura)
    }

    // --- El alto y las páginas. ---

    /** Va al alto de la página de ahora, pasándose un poco. Devuelve ese alto. */
    private fun ajustar(vista: Vista): Int {
        val fin = sitio.natural(vista)
        val antes = sitio.height
        if (fin == antes && creciendo == null) {
            sitio.fijo = -1
            return fin
        }
        val de = creciendo?.donde ?: (antes / densidad).toDouble()
        creciendo = Tacto.alto(de, creciendo?.veloz ?: 0.0, (fin / densidad).toDouble())
        sitio.fijo = antes
        sitio.fin = fin
        mover()
        return fin
    }

    private fun alInstante() {
        creciendo = null
        sitio.fijo = -1
    }

    /**
     * Pasa a otra página. `sentido`: 1 entra más adentro, -1 vuelve. `cuadro` mueve
     * lo que cambie fuera de la página, y `alFin` lo recoge.
     */
    protected fun pasar(nueva: Vista, sentido: Int, cuadro: (Float) -> Unit = {}, alFin: () -> Unit = {}) {
        acabarFundidos()
        val vieja = puesta
        puesta = nueva
        sitio.addView(nueva, MATCH_PARENT, WRAP_CONTENT)
        if (vieja == null) return
        vieja.seVa = true
        // Con «menos movimiento» en el celular, las páginas cambian sin desplazarse.
        if (sitio.height == 0 || !animada()) {
            sitio.removeView(vieja)
            alInstante()
            return alFin()
        }
        ajustar(nueva)
        val ancho = sitio.width
        // Lo nuevo viene del lado al que se va; lo viejo se aparta un poco.
        fundir(240.0, { p ->
            val t = PASA.getInterpolation(p)
            nueva.translationX = sentido * ancho * 0.3f * (1 - t)
            nueva.alpha = t
            vieja.translationX = -sentido * ancho * 0.2f * t
            vieja.alpha = max(0f, 1 - 2 * t)
            cuadro(t)
        }) {
            sitio.removeView(vieja)
            alFin()
        }
        mover()
    }

    /**
     * Hace un cambio dentro de la página. Lo que cambia se funde, y lo que sigue
     * igual debajo no se mueve de la pantalla. Con `soloSiCrece`, si el alto queda
     * igual no se nota nada: la PC cambia cifras a menudo.
     */
    protected fun crecer(soloSiCrece: Boolean = false, hacer: () -> Unit) {
        val vista = puesta
        acabarFundidos()
        if (vista == null || seVa || sitio.height == 0 || !animada()) {
            hacer()
            return alInstante()
        }
        val antes = sitio.height
        val baja = vista.rollo.scrollY
        val viejas = vista.piezas().map { Pieza(it, vista) }
        hacer()
        val fin = ajustar(vista)
        vista.measure(
            MeasureSpec.makeMeasureSpec(sitio.width, MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(fin, MeasureSpec.EXACTLY),
        )
        vista.layout(0, 0, sitio.width, fin)
        sitio.requestLayout()
        if (soloSiCrece && fin == antes) return
        val nuevas = vista.piezas().map { Pieza(it, vista) }
        val hecho = Cambio(vista, antes, fin, baja, viejas, nuevas)
        if (!hecho.hay) return
        cambio = hecho
        fundir(200.0, hecho::fundir, hecho::soltarViejas)
        fundir(300.0, { hecho.avance = PASA.getInterpolation(it) })
        hecho.colocar()
        mover()
    }

    /** Un dedo sobre la hoja. */
    private class Dedo(val id: Int, val x: Float, val y: Float, val dentro: Boolean) {
        /** La hoja va con él. */
        var lleva = false

        /** Ya no es un toque: lo de debajo no se entera. */
        var movio = false
        var de = 0.0
        var base = 0.0
        var rastro: Rastro? = null
    }

    private class Fundido(val dura: Double, val cuadro: (Float) -> Unit, val alFin: () -> Unit) {
        var t = 0.0
    }

    /** Una pieza de la página, como está en este momento. */
    private class Pieza(val vista: View, pagina: Vista) {
        val lugar = pagina.lugarDe(vista)
        val huella = huella(vista)
        val filas = hijos(vista).map { Fila(it) }
    }

    private class Fila(val vista: View) {
        val huella = huella(vista)
        val y = vista.top
        val dentro = hijos(vista)
    }

    /**
     * Un cambio a medias: lo viejo que se apaga, lo nuevo que se enciende y dónde
     * va cada cosa según el alto que tenga la hoja.
     */
    private inner class Cambio(
        private val vista: Vista,
        private val antes: Int,
        private val fin: Int,
        private val bajaba: Int,
        viejas: List<Pieza>,
        nuevas: List<Pieza>,
    ) {
        private val salen: List<Pieza>
        private val entran: List<Pieza>
        private val siguen: List<Pieza>

        /** Los mismos recuadros, que cambian de tamaño y mueven sus filas. */
        private val enPareja: Boolean
        private val apaga = mutableListOf<View>()
        private val enciende = mutableListOf<Pair<View, Float>>()

        /** Las filas que siguen y cuánto distaban de su sitio nuevo. */
        private val mueven = mutableListOf<Pair<View, Int>>()

        /** De cada recuadro que sale, lo que se ve apagarse. */
        private val copias: List<View?>
        private val deAbajo: Float
        private val aire: Int

        /** Si el alto no cambia, lo de dentro se mueve con esto. */
        var avance = 0f

        val hay get() = salen.isNotEmpty() || entran.isNotEmpty() || enciende.isNotEmpty()

        init {
            fun igual(vieja: Pieza, nueva: Pieza) =
                vieja.huella == nueva.huella || vieja.vista === nueva.vista && nueva.vista !is Bloque
            val i = viejas.zip(nuevas).takeWhile { (a, b) -> igual(a, b) }.size
            val j = viejas.drop(i).asReversed().zip(nuevas.drop(i).asReversed()).takeWhile { (a, b) -> igual(a, b) }.size
            salen = viejas.subList(i, viejas.size - j)
            entran = nuevas.subList(i, nuevas.size - j)
            siguen = nuevas.takeLast(j)
            enPareja = salen.size == entran.size && (salen + entran).all { it.vista is Bloque }
            // Lo que aparece dentro de una pieza que sigue: la segunda fila de pestañas de «Parlante».
            for ((vieja, nueva) in viejas.zip(nuevas).take(i)) if (vieja.vista === nueva.vista) {
                val estaban = vieja.filas.map { it.vista }
                nueva.filas.filter { it.vista !in estaban }.forEach { encender(it.vista) }
            }
            val vivas = nuevas.map { it.vista }
            copias = salen.map { it.vista.takeIf { vista -> vista !in vivas } }
            if (enPareja) {
                for ((vieja, nueva) in salen.zip(entran)) emparejar(vieja, nueva)
            } else {
                copias.filterNotNull().forEach { apaga += it }
                entran.forEach { encender(it.vista) }
            }
            for ((vieja, copia) in salen.zip(copias)) if (copia != null) {
                if (enPareja) copia.background = null
                sitio.overlay.add(copia)
                val x = vieja.lugar.left
                val y = vieja.lugar.top - bajaba
                copia.layout(x, y, x + vieja.lugar.width(), y + vieja.lugar.height())
            }
            val primera = siguen.firstOrNull()
            deAbajo = if (primera == null) 0f else (antes - (viejas[viejas.size - j].lugar.top - bajaba)).toFloat()
            val anterior = nuevas.getOrNull(nuevas.size - j - 1)
            aire = if (primera == null || anterior == null) context.dp(8) else primera.lugar.top - anterior.lugar.bottom
        }

        private fun encender(que: View) {
            enciende += que to que.alpha
        }

        /** Las filas que siguen van a su sitio nuevo; las demás se funden. */
        private fun emparejar(vieja: Pieza, nueva: Pieza) {
            val quedan = vieja.filas.toMutableList()
            for (fila in nueva.filas) {
                val suya = quedan.find { it.vista === fila.vista } ?: quedan.find { it.huella == fila.huella }
                if (suya == null) {
                    encender(fila.vista)
                    continue
                }
                quedan.remove(suya)
                mueven += fila.vista to suya.y - fila.y
                if (suya.vista === fila.vista) {
                    fila.dentro.filter { it !in suya.dentro }.forEach(::encender)
                } else {
                    suya.vista.visibility = INVISIBLE
                }
            }
            apaga += quedan.map { it.vista }
        }

        /** Lo que sale se apaga antes de que se encienda lo que entra: nunca hay dos textos encimados. */
        fun fundir(p: Float) {
            for (que in apaga) que.alpha = 1 - (p / 0.4f).coerceIn(0f, 1f)
            for ((que, suya) in enciende) que.alpha = suya * ((p - 0.35f) / 0.65f).coerceIn(0f, 1f)
        }

        fun soltarViejas() = copias.filterNotNull().forEach { sitio.overlay.remove(it) }

        fun colocar() {
            val alto = sitio.height
            val baja = vista.rollo.scrollY
            val q = if (abs(fin - antes) > densidad) (alto - antes).toFloat() / (fin - antes) else avance
            val falta = 1 - q.coerceIn(0f, 1f)
            // Lo que no va a caber llega hasta el borde; lo demás deja su aire.
            val rollo = vista.rollo
            val cabra = vista.dentro.height - baja <= fin - (vista.height - rollo.height)
            var tope = (rollo.height - if (cabra) vista.dentro.paddingBottom else 0).toFloat()
            siguen.firstOrNull()?.let { primera ->
                // Se cuenta desde el borde de abajo, que nunca se mueve.
                val ya = primera.lugar.top - baja
                val va = alto - (deAbajo + (fin - ya - deAbajo) * q)
                for (pieza in siguen) pieza.vista.translationY = va - ya
                tope = va - aire
            }
            for ((k, pieza) in entran.withIndex()) {
                var arriba = (pieza.lugar.top - baja).toFloat()
                var mide = pieza.lugar.height().toFloat()
                if (enPareja) {
                    val de = salen[k].lugar.top - bajaba
                    val sube = (de - arriba) * falta
                    arriba += sube
                    pieza.vista.translationY = sube
                    copias[k]?.translationY = arriba - de
                    // El último recuadro llega siempre hasta lo de debajo.
                    if (siguen.isNotEmpty() && k == entran.lastIndex) mide = max(mide, tope - arriba)
                }
                cortar(pieza.vista, pieza.lugar.height(), min(mide, tope - arriba))
            }
            for ((pieza, copia) in salen.zip(copias)) if (copia != null) {
                val arriba = pieza.lugar.top - bajaba + copia.translationY
                cortar(copia, pieza.lugar.height(), min(pieza.lugar.height().toFloat(), tope - arriba))
            }
            for ((fila, distaba) in mueven) fila.translationY = distaba * falta
        }

        /** Un recuadro cambia de tamaño con su borde; lo demás solo se recorta. */
        private fun cortar(que: View, suyo: Int, mide: Float) {
            val alto = max(0, mide.roundToInt())
            if (que is Bloque) {
                que.cortar(alto, suyo)
            } else {
                que.clipBounds = if (alto < suyo) Rect(0, 0, que.width, alto) else null
            }
        }

        fun quitar() {
            soltarViejas()
            for (pieza in siguen) pieza.vista.translationY = 0f
            for (pieza in entran) {
                pieza.vista.translationY = 0f
                cortar(pieza.vista, pieza.lugar.height(), pieza.lugar.height().toFloat())
            }
            for ((fila, _) in mueven) fila.translationY = 0f
        }
    }

    /** Donde van las páginas. Mientras algo cambia de alto, mide lo que se le diga. */
    private inner class Sitio(context: Context) : FrameLayout(context) {
        private var tope = 0

        /** En píxeles; -1, el de la página. */
        var fijo = -1
            set(valor) {
                field = valor
                requestLayout()
            }

        /** El alto al que va. */
        var fin = 0

        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val ancho = MeasureSpec.getSize(widthMeasureSpec)
            val cabe = MeasureSpec.getSize(heightMeasureSpec)
            tope = cabe - context.dp(8)
            val alto = if (fijo >= 0) min(fijo, cabe) else puesta?.let { medir(it, ancho) } ?: 0
            for (i in 0 until childCount) {
                getChildAt(i).measure(
                    MeasureSpec.makeMeasureSpec(ancho, MeasureSpec.EXACTLY),
                    MeasureSpec.makeMeasureSpec(alto, MeasureSpec.EXACTLY),
                )
            }
            setMeasuredDimension(ancho, alto)
        }

        override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
            super.onLayout(changed, left, top, right, bottom)
            cambio?.colocar()
        }

        /** Lo que mediría la hoja con esa página. */
        fun natural(vista: View) = medir(vista, width)

        private fun medir(vista: View, ancho: Int): Int {
            vista.measure(
                MeasureSpec.makeMeasureSpec(ancho, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(tope, MeasureSpec.AT_MOST),
            )
            return vista.measuredHeight
        }
    }

    /** Una página: lo que se desplaza y, debajo, su pie. `deLista`: sin desvanecer lo que no cabe. */
    protected inner class Vista(deLista: Boolean = false, aire: Int = 12) : LinearLayout(context) {
        val dentro = LinearLayout(context).apply {
            orientation = VERTICAL
            // Al cambiar de alto, las piezas se mueven fuera de su sitio.
            clipChildren = false
            clipToPadding = false
            setPadding(context.dp(12), 0, context.dp(12), context.dp(aire))
        }
        val rollo = Rollo(deLista).apply { addView(dentro, MATCH_PARENT, WRAP_CONTENT) }

        /** Ya está saliendo: no se le puede tocar nada. */
        var seVa = false

        init {
            orientation = VERTICAL
            addView(rollo, LayoutParams(MATCH_PARENT, 0, 1f))
        }

        fun poner(cuerpo: List<View>, pie: View? = null) {
            dentro.removeAllViews()
            for ((i, pieza) in cuerpo.withIndex()) {
                val suyo = pieza.layoutParams as? LayoutParams ?: LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                    if (i < cuerpo.lastIndex) bottomMargin = context.dp(8)
                }
                dentro.addView(pieza, suyo)
            }
            while (childCount > 1) removeViewAt(1)
            pie?.let {
                addView(it, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(context.dp(12), 0, context.dp(12), context.dp(12)) })
            }
        }

        /** Las piezas, de arriba abajo. La guía de la ayuda guarda las suyas juntas: se abren. */
        fun piezas(): List<View> = hijos(dentro).flatMap { if (hijos(it).firstOrNull() is Bloque) hijos(it) else listOf(it) }

        fun lugarDe(pieza: View) = Rect(0, 0, pieza.width, pieza.height).also {
            var esta = pieza
            while (esta !== dentro) {
                it.offset(esta.left, esta.top)
                esta = esta.parent as View
            }
        }

        override fun dispatchTouchEvent(event: MotionEvent) = !seVa && super.dispatchTouchEvent(event)
    }

    /** Lo que se desplaza, desvanecido abajo si hay más. */
    protected inner class Rollo(deLista: Boolean) : ScrollView(context) {
        /** Hasta dónde bajar en cuanto tenga su tamaño. */
        var bajada = 0

        init {
            clipChildren = false
            if (!deLista) {
                isVerticalScrollBarEnabled = false
                isVerticalFadingEdgeEnabled = true
                setFadingEdgeLength(context.dp(32))
            }
        }

        /** Cuánto queda por debajo de lo que se ve, contando con el alto al que va la hoja. */
        private fun queda(): Int {
            val creceria = if (creciendo != null) sitio.fin - sitio.height else 0
            return (getChildAt(0)?.height ?: 0) - scrollY - height - creceria
        }

        fun cabe() = scrollY == 0 && queda() <= 0

        /** Mientras crece hasta que quepa todo, sin barra de desplazamiento. */
        override fun computeVerticalScrollRange() = if (cabe()) height else super.computeVerticalScrollRange()

        override fun getTopFadingEdgeStrength() = 0f

        override fun getBottomFadingEdgeStrength() = (queda().toFloat() / verticalFadingEdgeLength).coerceIn(0f, 1f)

        /** Lo de dentro mide lo mismo sea cual sea el alto de la hoja: así no se vuelve a medir en cada cuadro. */
        override fun measureChildWithMargins(hijo: View, anchoDado: Int, usado: Int, altoDado: Int, usadoAlto: Int) {
            hijo.measure(
                MeasureSpec.makeMeasureSpec(MeasureSpec.getSize(anchoDado), MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED),
            )
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            super.onLayout(changed, l, t, r, b)
            if (bajada > 0) scrollTo(0, bajada)
            bajada = 0
        }
    }

    private companion object {
        /** Cómo cambian de sitio las cosas, y cómo se van. */
        val PASA = PathInterpolator(0.2f, 0f, 0f, 1f)
        val SALE = PathInterpolator(0.3f, 0f, 0.8f, 0.15f)
        val CIFRA = Regex("^(✓|\\d+%)$")

        fun hijos(de: View): List<View> =
            if (de is ViewGroup) (0 until de.childCount).map(de::getChildAt).filter { it.visibility != GONE } else emptyList()

        /** Lo que dice una vista: dos con la misma huella son la misma aunque se haya rehecho. */
        fun huella(de: View): String = when (de) {
            is Segmento -> de.opciones.joinToString("/")
            // Ni marcar una casilla ni mover un volumen la cambian por otra.
            is TextView -> "«${de.text.toString().replace(CIFRA, "")}»"
            is ViewGroup -> hijos(de).joinToString("|", "(", ")", transform = ::huella)
            else -> de.javaClass.simpleName
        }
    }
}

/** Una hoja de una sola página, con su título: las listas de elegir. */
@SuppressLint("ViewConstructor")
abstract class HojaDeLista(context: Context, altoDeLaBarrita: Int, cerrar: () -> Unit, aire: Int = 12) :
    HojaMovil(context, 0x121213, altoDeLaBarrita, cerrar) {
    protected val nombre = context.texto(16f, grueso = true).apply {
        val lado = context.dp(12) + context.dp(6)
        setPadding(lado, context.dp(4), lado, context.dp(10))
    }
    protected val pagina = Vista(deLista = true, aire = aire)

    init {
        cabeza.addView(nombre, MATCH_PARENT, WRAP_CONTENT)
        pasar(pagina, 0)
    }
}
