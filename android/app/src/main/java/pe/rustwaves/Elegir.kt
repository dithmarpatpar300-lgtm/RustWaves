package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView

/** Una de las respuestas de [Elegir]. */
data class Opcion(val nombre: String, val nota: String, val marcada: Boolean, val valor: Int)

/**
 * Una pregunta con sus respuestas, encima de la pantalla: se toca una y se
 * cierra. Sin respuestas que ofrecer, se cierra sola.
 */
@SuppressLint("ViewConstructor")
class Elegir(
    context: Context,
    private val titulo: () -> String,
    private val opciones: () -> List<Opcion>,
    private val alElegir: (Int) -> Unit,
    private val cerrar: () -> Unit,
) : FrameLayout(context) {
    private var armada: List<Opcion> = emptyList()
    private val caja = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(context.dp(12), 0, context.dp(12), context.dp(12))
    }

    init {
        // Tocar fuera cierra.
        setOnClickListener { cerrar() }
        val hoja = ScrollView(context).apply {
            background = context.fondo(if (Build.VERSION.SDK_INT >= 31) 0xE6121213.toInt() else 0xF5121213.toInt(), 32f, RAYA)
            clipToOutline = true
            isClickable = true
            addView(caja, MATCH_PARENT, WRAP_CONTENT)
        }
        addView(hoja, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply {
            setMargins(context.dp(8), context.dp(8), context.dp(8), context.dp(8))
        })
        armar(opciones())
    }

    /** Rearma si cambió en la PC. */
    fun mirar() {
        val ahora = opciones()
        if (ahora.isEmpty()) {
            cerrar()
        } else if (ahora != armada) {
            armar(ahora)
        }
    }

    private fun armar(ahora: List<Opcion>) {
        armada = ahora
        caja.removeAllViews()
        val asa = View(context).apply { background = context.fondo(0xFF666666.toInt(), 2f) }
        val toque = FrameLayout(context).apply {
            contentDescription = tx("Cerrar la lista", "Close the list")
            setOnClickListener { cerrar() }
            addView(asa, LayoutParams(context.dp(40), context.dp(4), Gravity.CENTER))
        }
        caja.addView(toque, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(24)))
        val pregunta = context.texto(16f, grueso = true).apply {
            text = titulo()
            setPadding(context.dp(6), context.dp(4), context.dp(6), context.dp(10))
        }
        caja.addView(pregunta, MATCH_PARENT, WRAP_CONTENT)

        val bloque = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            setPadding(context.dp(16), 0, context.dp(16), 0)
        }
        for (opcion in ahora) {
            if (bloque.childCount > 0) {
                bloque.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
            }
            bloque.addView(fila(opcion), MATCH_PARENT, WRAP_CONTENT)
        }
        caja.addView(bloque, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun fila(opcion: Opcion) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(58)
        val textos = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, context.dp(8), 0, context.dp(8))
            addView(context.texto(14f).apply { text = opcion.nombre }, MATCH_PARENT, WRAP_CONTENT)
            addView(context.texto(12f, SUAVE).apply { text = opcion.nota }, MATCH_PARENT, WRAP_CONTENT)
        }
        val aro = View(context).apply {
            background = context.fondo(0, 10f).apply {
                setStroke(context.dp(if (opcion.marcada) 6 else 1), if (opcion.marcada) 0xFFF2F2F2.toInt() else 0xFF666666.toInt())
            }
        }
        addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(10) })
        addView(aro, context.dp(20), context.dp(20))
        isSelected = opcion.marcada
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        setOnClickListener {
            alElegir(opcion.valor)
            cerrar()
        }
    }
}
