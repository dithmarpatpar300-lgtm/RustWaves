package pe.rustwaves

import android.animation.ValueAnimator
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.InsetDrawable
import android.graphics.drawable.StateListDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.Switch
import android.widget.TextView

// Las piezas con que se arman las páginas de la ayuda y de Ajustes.

/** De quién es lo que se toca: se dice al pie del bloque. */
enum class Alcance(val icono: Int) {
    COMPARTIDO(R.drawable.ic_compartido), PROPIO(R.drawable.ic_celular);

    fun dicho() = when (this) {
        COMPARTIDO -> tx("También cambia en la PC", "Also changes on the PC")
        PROPIO -> tx("Solo en este celular", "Only on this phone")
    }
}

/** Con la letra del celular muy grande, lo que iba lado a lado va en columna. */
val Context.letraGrande get() = resources.configuration.fontScale >= 1.5f

/** Lo que se enciende mientras se toca. */
fun Context.alTocar(radio: Float) = StateListDrawable().apply {
    addState(intArrayOf(android.R.attr.state_pressed), fondo(0x24FFFFFF, radio))
    addState(intArrayOf(), fondo(0, radio))
    setExitFadeDuration(120)
}

fun Context.icono(recurso: Int, lado: Int, color: Int? = null) = ImageView(this).apply {
    setImageResource(recurso)
    scaleType = ImageView.ScaleType.FIT_CENTER
    if (color != null) imageTintList = ColorStateList.valueOf(color)
    layoutParams = LinearLayout.LayoutParams(context.dp(lado), context.dp(lado))
}

/** La línea de explicación. */
fun Context.nota(dicho: CharSequence, color: Int = SUAVE, tamano: Float = 12f) = texto(tamano, color, parte = Parte.NOTAS).apply {
    text = dicho
    setLineSpacing(0f, 1.1f)
}

fun Context.columna() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

/** El nombre de lo que va debajo, a `arriba` dp de lo anterior. */
fun Context.rotulo(dicho: String, arriba: Int) = texto(14f, grueso = true).renglon(20f / 14).apply {
    text = dicho
    isAccessibilityHeading = true
    layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(8), dp(arriba), dp(8), dp(8)) }
}

/** Pone las piezas una debajo de otra, con una raya entre ellas. */
fun LinearLayout.apilar(piezas: List<View>, rayaArriba: Boolean = false) {
    for ((i, pieza) in piezas.withIndex()) {
        if (i > 0 || rayaArriba) {
            val raya = View(context).apply { setBackgroundColor(RAYA) }
            addView(raya, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(1)).apply {
                marginStart = context.dp(16)
                marginEnd = context.dp(16)
            })
        }
        pieza.setPadding(context.dp(16), pieza.paddingTop, context.dp(16), pieza.paddingBottom)
        addView(pieza, MATCH_PARENT, WRAP_CONTENT)
    }
}

/** Un bloque negro. `apagado`: se ve, pero no se puede tocar. */
fun Context.bloque(piezas: List<View>, pie: Alcance? = null, apagado: Boolean = false): View = Bloque(this, recorta = true).apply {
    setPadding(0, dp(4), 0, dp(4))
    if (apagado) {
        for (pieza in piezas) {
            pieza.alpha = 0.38f
            pieza.apagar()
        }
    }
    apilar(piezas)
    if (pie != null) {
        val alcance = LinearLayout(context).apply {
            gravity = Gravity.CENTER
            minimumHeight = dp(36)
            setPadding(0, dp(6), 0, dp(6))
            addView(icono(pie.icono, 14))
            addView(nota(pie.dicho()), LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8) })
        }
        apilar(listOf(alcance), rayaArriba = true)
    }
}

/** Deja de poder tocarse, con todo lo que tenga dentro. */
fun View.apagar() {
    isEnabled = false
    isClickable = false
    if (this is ViewGroup) for (i in 0 until childCount) getChildAt(i).apagar()
}

/** Una fila: qué es, su nota y, a la derecha, un valor o un mando. Con `al`, se toca entera. */
fun Context.fila(
    titulo: String,
    nota: CharSequence? = null,
    valor: String? = null,
    mando: View? = null,
    punto: Boolean = false,
    letra: Typeface? = null,
    al: (() -> Unit)? = null,
) = LinearLayout(this).apply {
    gravity = Gravity.CENTER_VERTICAL
    minimumHeight = dp(52)
    setPadding(0, dp(7), 0, dp(7))
    if (punto) addView(puntoDeNueva(), LinearLayout.LayoutParams(dp(10), dp(10)).apply { setMargins(dp(6), 0, dp(16), 0) })
    val textos = columna().apply {
        val nombre = texto(14f).apply {
            text = titulo
            suya = letra
        }
        addView(nombre, MATCH_PARENT, WRAP_CONTENT)
        if (nota != null) {
            addView(nota(nota), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(3) })
        }
    }
    addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    fun derecha(vista: View) {
        val suyo = vista.layoutParams as? LinearLayout.LayoutParams ?: LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT)
        addView(vista, suyo.apply { marginStart = dp(10) })
    }
    if (valor != null) {
        derecha(texto(13f, SUAVE).apply {
            text = valor
            gravity = Gravity.END
            maxWidth = dp(144)
        })
    }
    if (mando != null) derecha(mando)
    if (al != null) {
        background = alTocar(0f)
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        setOnClickListener { al() }
    }
}

/** La fila que lleva a otra página. */
fun Context.filaQueEntra(titulo: String, a: Pagina, punto: Boolean = false, entrar: (Pagina) -> Unit) =
    fila(titulo, punto = punto, mando = icono(R.drawable.ic_siguiente, 18, SUAVE)) { entrar(a) }.apply { tag = a }

/** La flecha de lo que se despliega; con `gira`, acaba de cambiar y da la vuelta. */
fun Context.flecha(abierta: Boolean, gira: Boolean) = icono(R.drawable.ic_abajo, 20, SUAVE).apply {
    val fin = if (abierta) 180f else 0f
    if (gira && ValueAnimator.areAnimatorsEnabled()) {
        rotation = 180f - fin
        animate().rotation(fin).duration = 200
    } else {
        rotation = fin
    }
}

/** El punto naranja: hay una versión nueva. */
fun Context.puntoDeNueva() = View(this).apply { background = fondo(VOZ, 5f) }

/** Un interruptor. Toda la fila lo cambia: es un blanco más fácil. */
fun Context.filaLlave(titulo: String, nota: String, puesta: Boolean, alCambiar: (Boolean) -> Unit): View {
    val llave = Llave(this, puesta, alCambiar).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    return fila(titulo, nota, mando = llave).apply {
        background = alTocar(0f)
        setOnClickListener { llave.performClick() }
        seMarca(Switch::class.java) { llave.puesta }
    }
}

/** Una de varias, cada una en su fila con para qué es. */
class Aros(
    context: Context,
    opciones: List<Pair<String, String>>,
    private var elegida: Int,
    letras: List<Typeface?> = emptyList(),
    alElegir: (Int) -> Unit,
) {
    private val aros = opciones.map {
        View(context).apply { layoutParams = LinearLayout.LayoutParams(context.dp(20), context.dp(20)) }
    }
    val filas: List<View> = opciones.mapIndexed { i, (titulo, nota) ->
        context.fila(titulo, nota, mando = aros[i], letra = letras.getOrNull(i)).apply {
            background = context.alTocar(0f)
            seMarca(RadioButton::class.java) { elegida == i }
            setOnClickListener {
                if (i != elegida) {
                    marcar(i)
                    alElegir(i)
                }
            }
        }
    }

    init {
        marcar(elegida)
    }

    fun marcar(cual: Int) {
        elegida = cual
        for ((i, aro) in aros.withIndex()) {
            aro.background = aro.context.fondo(0, 10f).apply {
                val (ancho, color) = if (i == cual) 6 to 0xFFF2F2F2.toInt() else 1 to 0xFF666666.toInt()
                setStroke(aro.context.dp(ancho), color)
            }
        }
    }
}

/** Título a la izquierda y, si hay, su cifra a la derecha. */
private fun Context.renglon(titulo: String, cifra: TextView?) = LinearLayout(this).apply {
    isBaselineAligned = true
    addView(texto(14f).apply { text = titulo }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    if (cifra != null) addView(cifra, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(10) })
}

/** Un título, sus opciones y la explicación de la elegida, que cambia con ella. */
fun Context.grupo(
    titulo: String,
    opciones: List<String>,
    elegida: Int,
    permitida: (Int) -> Boolean = { true },
    lado: String = "",
    notas: ((Int) -> String)? = null,
    abre: Int = -1,
    alElegir: (Int) -> Unit,
): LinearLayout = columna().apply {
    setPadding(0, dp(10), 0, dp(10))
    addView(renglon(titulo, texto(12f, SUAVE).apply { text = lado }), MATCH_PARENT, WRAP_CONTENT)
    val dicha = notas?.let { nota(it(elegida)) }
    val selector = Segmento(context, opciones, elegida, permitida, abre) {
        if (notas != null) dicha?.text = notas(it)
        alElegir(it)
    }
    // El selector mide 4 dp más que lo que dibuja, arriba y abajo.
    addView(selector, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
        topMargin = dp(4)
        if (dicha == null) bottomMargin = -dp(4)
    })
    if (dicha != null) addView(dicha, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(2) })
}

/** Una barra con su cifra y qué se oye al moverla. */
fun Context.barra(titulo: String, nota: String, mando: Deslizante, cifra: TextView): View = columna().apply {
    setPadding(0, dp(10), 0, dp(10))
    mando.contentDescription = titulo
    addView(renglon(titulo, cifra), MATCH_PARENT, WRAP_CONTENT)
    addView(mando, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(2) })
    addView(nota(nota), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })
}

enum class Tono { BLANCO, SUAVE, PLANO, ROJO }

/** Un botón a lo ancho, de 48 dp o más si la letra crece. */
fun Context.boton(dicho: String, tono: Tono = Tono.SUAVE, accion: () -> Unit) =
    texto(14f, if (tono == Tono.BLANCO) 0xFF000000.toInt() else 0xFFFFFFFF.toInt(), grueso = tono != Tono.PLANO, parte = Parte.TEXTO).apply {
        text = dicho
        gravity = Gravity.CENTER
        minHeight = dp(48)
        setPadding(dp(16), dp(10), dp(16), dp(10))
        when (tono) {
            Tono.BLANCO -> background = fondo(0xFFFFFFFF.toInt(), 24f)
            Tono.SUAVE -> background = fondo(0x14FFFFFF, 24f, RAYA)
            Tono.ROJO -> background = fondo(0xFFB3261E.toInt(), 24f)
            Tono.PLANO -> Unit
        }
        foreground = pulsado(24f, 0)
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        setOnClickListener { accion() }
    }

/** Un botón dentro de una fila: se dibuja de 36 dp y se toca en 48. */
fun Context.botonCorto(dicho: String, accion: () -> Unit) = texto(13f, grueso = true, parte = Parte.TEXTO).apply {
    text = dicho
    gravity = Gravity.CENTER
    minHeight = dp(48)
    background = InsetDrawable(fondo(0x14FFFFFF, 18f, RAYA), 0, dp(6), 0, dp(6))
    // El fondo impone el suyo.
    setPadding(dp(16), dp(12), dp(16), dp(12))
    foreground = pulsado(18f, dp(6))
    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
        topMargin = -dp(6)
        bottomMargin = -dp(6)
    }
    // Ningún toque vale con otra app dibujada encima.
    filterTouchesWhenObscured = true
    setOnClickListener { accion() }
}

private fun Context.pulsado(radio: Float, aire: Int) = StateListDrawable().apply {
    addState(intArrayOf(android.R.attr.state_pressed), InsetDrawable(fondo(0x33808080, radio), 0, aire, 0, aire))
}

/** Un texto que abre una dirección en el navegador. */
fun Context.enlaceWeb(dicho: String, direccion: String) = texto(13.5f, NARANJA_CLARO).apply {
    text = dicho
    gravity = Gravity.CENTER
    minHeight = dp(48)
    setOnClickListener { abrirWeb(direccion) }
}
