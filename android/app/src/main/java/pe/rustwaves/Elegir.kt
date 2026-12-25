package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout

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
) : HojaDeLista(context, 24, cerrar) {
    private var armada: List<Opcion> = emptyList()

    init {
        armar(opciones())
    }

    /** Rearma si cambió en la PC. */
    fun mirar() {
        if (!tranquila()) return
        val ahora = opciones()
        if (ahora.isEmpty()) {
            cerrar()
        } else if (ahora != armada) {
            crecer(soloSiCrece = true) { armar(ahora) }
        }
    }

    private fun armar(ahora: List<Opcion>) {
        armada = ahora
        nombrar(tx("Cerrar la lista", "Close the list"))
        nombre.text = titulo()
        val bloque = Bloque(context).apply { setPadding(context.dp(16), 0, context.dp(16), 0) }
        for (opcion in ahora) {
            if (bloque.childCount > 0) {
                bloque.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
            }
            bloque.addView(fila(opcion), MATCH_PARENT, WRAP_CONTENT)
        }
        pagina.poner(listOf(bloque))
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
