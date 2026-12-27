package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.drawable.StateListDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import kotlin.math.roundToInt

// Lo que comparten la hoja «Tu PC» y el disco de la portada.

/** La inicial de un programa, donde no hay dibujo que enseñar. Su lugar es fijo: no crece con la letra. */
fun Context.inicial(nombre: String, tamano: Float) = texto(tamano, 0xFFB5B5B5.toInt(), grueso = true, crece = false).apply {
    text = nombre.trim().takeIf { it.isNotEmpty() }?.let { String(Character.toChars(it.codePointAt(0))) }.orEmpty()
    hasta(tamano)
    gravity = Gravity.CENTER
}

/** Cada renglón ocupa `alto` veces su letra, como en la maqueta. Al final: `isSingleLine` lo borraría. */
fun TextView.renglon(alto: Float) = apply {
    minHeight = (textSize * alto).roundToInt()
    gravity = Gravity.CENTER_VERTICAL
}

/** El lector de pantalla lo dice como botón. */
fun View.comoBoton() {
    // Ningún toque vale con otra app dibujada encima.
    filterTouchesWhenObscured = true
    accessibilityDelegate = object : View.AccessibilityDelegate() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.className = Button::class.java.name
        }
    }
}

/** Un sitio fijo donde lo nuevo ocupa el lugar de lo viejo en 0,2 s. Se funden sin moverse. */
@SuppressLint("ViewConstructor")
class Relevo(context: Context, private val esTexto: Boolean) : FrameLayout(context) {
    private var puesto: Any? = null

    fun poner(que: Any, hacer: () -> View) {
        if (que == puesto) return
        puesto = que
        while (childCount > 1) removeViewAt(0)
        val vieja = getChildAt(0)
        val nueva = hacer()
        addView(nueva, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))
        if (vieja == null) return
        if (!ValueAnimator.areAnimatorsEnabled()) return removeView(vieja)
        nueva.alpha = 0f
        if (esTexto) {
            // Lo viejo se apaga antes de que se lea lo nuevo: nunca hay dos textos encimados.
            nueva.animate().alpha(1f).setStartDelay(70).duration = 130
            vieja.animate().alpha(0f).duration = 80
        } else {
            nueva.animate().alpha(1f).duration = 200
        }
        nueva.animate().withEndAction { removeView(vieja) }
    }

    /** La carátula de `medio`, la inicial de su programa o, sin nada, una nota. */
    fun ponerTapa(medio: MedioPc?, lado: Int, letra: Float) {
        val imagen = Caratula.imagen.takeIf { medio != null }
        poner(imagen ?: medio?.programa ?: 0) {
            when {
                imagen != null -> ImageView(context).apply {
                    setImageBitmap(imagen)
                    scaleType = ImageView.ScaleType.CENTER_CROP
                    clipToOutline = true
                }
                medio != null -> context.inicial(medio.programa, letra)
                else -> context.icono(R.drawable.ic_nota, lado, 0xFFB5B5B5.toInt()).apply {
                    val aire = context.dp(22)
                    setPadding(aire, aire, aire, aire)
                }
            }.apply {
                background = context.fondo(0xFF262626.toInt(), 12f)
                minimumHeight = context.dp(lado)
                importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        }
    }

    /** No queda nada de lo que hubo. */
    fun vaciar() {
        puesto = null
        removeAllViews()
    }
}

/** Pausa o seguir. El dibujo cambia en 0,12 s, y solo cuando la PC lo confirma. */
@SuppressLint("ViewConstructor")
class BotonPausa(context: Context, lado: Int, tocado: Int, alPulsar: (OrdenPc) -> Unit) : FrameLayout(context) {
    private val pausa = context.icono(R.drawable.ic_pausa, lado)
    private val seguir = context.icono(R.drawable.ic_seguir, lado)

    /** Lo que dice el botón; `null`, aún nada. */
    private var suena: Boolean? = null

    init {
        for (icono in listOf(pausa, seguir)) {
            icono.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
            addView(icono, LayoutParams(context.dp(lado), context.dp(lado), Gravity.CENTER))
        }
        foreground = context.alPulsar(tocado)
        comoBoton()
        setOnClickListener { alPulsar(if (suena == true) OrdenPc.PAUSAR else OrdenPc.SEGUIR) }
    }

    fun pintar(ahora: Boolean, puede: Boolean, color: Int) {
        isEnabled = puede
        pausa.imageTintList = ColorStateList.valueOf(color)
        seguir.imageTintList = pausa.imageTintList
        contentDescription = if (ahora) tx("Pausa", "Pause") else tx("Seguir", "Resume")
        if (ahora == suena) return
        val anima = suena != null && ValueAnimator.areAnimatorsEnabled()
        suena = ahora
        for ((icono, hasta) in listOf(pausa to if (ahora) 1f else 0f, seguir to if (ahora) 0f else 1f)) {
            icono.animate().cancel()
            if (anima) icono.animate().alpha(hasta).duration = 120 else icono.alpha = hasta
        }
    }
}

/** El círculo que se enciende mientras se toca. */
fun Context.alPulsar(color: Int) = StateListDrawable().apply {
    addState(intArrayOf(android.R.attr.state_pressed), fondo(color, 36f))
}
