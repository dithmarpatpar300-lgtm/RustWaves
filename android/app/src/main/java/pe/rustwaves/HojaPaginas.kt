package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.os.SystemClock
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import kotlin.math.max

/**
 * Una hoja de abajo con páginas dentro: arriba, la flecha, el nombre de la
 * página y la ×. La flecha y el gesto atrás suben un nivel. Su alto es el de la
 * página, hasta el que haya libre; lo que no cabe se desplaza por dentro.
 */
@SuppressLint("ViewConstructor")
abstract class HojaPaginas(context: Context, inicio: Pagina, private val alCerrar: () -> Unit) :
    HojaMovil(context, 0x121212, 24, alCerrar) {
    private val camino = Camino(inicio)
    protected val pagina get() = camino.actual

    private val atras = mandoDeCabeza(R.drawable.ic_atras, 22) { volver() }
    private val cerrar = mandoDeCabeza(R.drawable.ic_cerrar, 20) { alCerrar() }
    private val nombres = FrameLayout(context)
    private var titulo: TextView? = null
    private var armada: Any? = null
    private var tocada = 0L

    /** Hasta dónde se había bajado en las páginas de antes. */
    private val bajadas = mutableMapOf<Pagina, Int>()

    init {
        cabeza.apply {
            setPadding(context.dp(4), 0, context.dp(4), context.dp(4))
            minimumHeight = context.dp(48) + context.dp(4)
            addView(nombres, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL).apply { marginEnd = context.dp(48) })
            addView(atras, LayoutParams(context.dp(48), context.dp(48), Gravity.START or Gravity.CENTER_VERTICAL))
            addView(cerrar, LayoutParams(context.dp(48), context.dp(48), Gravity.END or Gravity.CENTER_VERTICAL))
        }
    }

    /** Arma la página que toca ahora. */
    protected abstract fun contenido(): Contenido

    /** Todo lo que cambia lo que se ve en la página. */
    protected abstract fun clave(): Any

    /** Un dedo lleva algo que no se puede rehacer. */
    protected open fun ocupada() = false

    /** Lo que cambia en su sitio, sin rehacer la página. */
    protected open fun avanzar() {}

    /** La primera página. La llama quien hereda, ya armado. */
    protected fun abrir() = mostrar(0)

    fun ir(a: Pagina) {
        puesta?.let { bajadas[pagina] = it.rollo.scrollY }
        camino.entrar(a)
        mostrar(1)
    }

    /** Sube un nivel; desde la primera página, cierra. */
    fun volver() {
        val sale = camino.subir() ?: return alCerrar()
        mostrar(-1, sale)
    }

    /** Rearma si algo cambió, sin estorbar a un dedo ni cortar una animación. */
    open fun mirar() {
        if (ocupada() || !tranquila() || SystemClock.elapsedRealtime() - tocada < 340) return
        if (clave() != armada) crecer(soloSiCrece = true) { rehacer() } else avanzar()
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        tocada = SystemClock.elapsedRealtime()
        return super.dispatchTouchEvent(event)
    }

    /** Rehace la página en su sitio. */
    protected fun rehacer() {
        val dicho = contenido()
        armada = clave()
        // El lector de pantalla sigue donde estaba: una barra se mueve de a pasos.
        val foco = puesta?.let(::caminoDelLector)
        puesta?.poner(dicho.cuerpo, dicho.pie)
        foco?.fold(puesta as View?) { vista, i -> (vista as? ViewGroup)?.getChildAt(i) }?.let {
            it.post { it.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null) }
        }
        titulo?.text = dicho.titulo
        rotular(dicho.titulo)
    }

    /** Por qué hijos se llega a lo que lee el lector de pantalla; `null`, nada de aquí. */
    private fun caminoDelLector(de: View): List<Int>? {
        if (de.isAccessibilityFocused) return emptyList()
        val hijos = (de as? ViewGroup)?.childCount ?: return null
        return (0 until hijos).firstNotNullOfOrNull { i -> caminoDelLector(de.getChildAt(i))?.let { listOf(i) + it } }
    }

    /** Deja a la vista algo que se acaba de desplegar. */
    protected fun dejarVer(vista: View) {
        vista.postDelayed({ vista.requestRectangleOnScreen(Rect(0, 0, vista.width, vista.height)) }, 230)
    }

    /** `sentido`: 1 entra más adentro, -1 vuelve de `sale`, 0 abre. */
    private fun mostrar(sentido: Int, sale: Pagina? = null) {
        tocada = SystemClock.elapsedRealtime()
        val dicho = contenido()
        armada = clave()
        rotular(dicho.titulo)
        val viejo = titulo
        val nueva = Vista().apply { poner(dicho.cuerpo, dicho.pie) }
        if (sentido < 0) nueva.rollo.bajada = bajadas.remove(pagina) ?: 0
        val nuevo = context.texto(18f, grueso = true).apply {
            text = dicho.titulo
            setPadding(context.dp(if (camino.dentro) 52 else 16), context.dp(8), 0, context.dp(8))
        }
        titulo = nuevo
        nombres.addView(nuevo, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))
        atras.visibility = if (camino.dentro) View.VISIBLE else View.INVISIBLE
        // La entrada por la que se pasó se enciende un instante.
        val entrada = sale?.let { nueva.findViewWithTag<View>(it) }
        entrada?.isPressed = true
        entrada?.postDelayed({ entrada.isPressed = false }, 200)
        pasar(nueva, sentido, { t ->
            nuevo.translationX = sentido * context.dp(24f) * (1 - t)
            nuevo.alpha = t
            viejo?.alpha = max(0f, 1 - 2.4f * t)
        }) { nombres.removeView(viejo) }
    }

    private fun rotular(titulo: String) {
        atras.contentDescription = tx("Volver", "Back")
        cerrar.contentDescription = tx("Cerrar", "Close")
        nombrar(tx("Cerrar", "Close"), titulo)
    }

    private fun mandoDeCabeza(icono: Int, lado: Int, accion: () -> Unit) = ImageView(context).apply {
        setImageResource(icono)
        scaleType = ImageView.ScaleType.FIT_CENTER
        val aire = (context.dp(48) - context.dp(lado)) / 2
        setPadding(aire, aire, aire, aire)
        background = context.alTocar(24f)
        setOnClickListener { accion() }
    }
}
