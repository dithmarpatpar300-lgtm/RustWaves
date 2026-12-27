package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout

/**
 * Por qué se oye peor en una llamada con audífonos Bluetooth, y qué hacer. Sigue
 * abierta al colgar: el primer paso es salir de la llamada. `porApp`: se puede
 * entrar en ella desde la PC; en una por número, no.
 */
@SuppressLint("ViewConstructor")
class PorQue(context: Context, private val porApp: Boolean, private val cerrar: () -> Unit) :
    HojaPaginas(context, Pagina.POR_QUE, cerrar) {
    init {
        abrir()
    }

    override fun clave() = Ajustes.ingles

    override fun contenido(): Contenido {
        val porque = context.texto(14f, SUAVE).apply {
            text = tx(
                "La llamada usa el micrófono de tus audífonos. Mientras dure, el Bluetooth baja la calidad de todo lo que oyes, no solo de la PC.",
                "The call uses your headphones' microphone. While it lasts, Bluetooth lowers the quality of everything you hear, not just the PC.",
            )
            setLineSpacing(0f, 1.15f)
            // En la línea del título.
            setPadding(context.dp(8), 0, context.dp(8), context.dp(8))
        }
        val conCable = if (porApp) {
            tx("O usa audífonos de cable", "Or use wired headphones")
        } else {
            tx("Usa audífonos de cable", "Use wired headphones")
        }
        val cable = salida(
            R.drawable.ic_enchufe,
            conCable,
            listOf(
                context.nota(
                    tx(
                        "Con cable la calidad casi no cambia: solo baja un poco el volumen.",
                        "With a cable the quality barely changes: only the volume drops a little.",
                    ),
                    tamano = 13f,
                ),
            ),
        )
        val salidas = if (porApp) listOf(desdeLaPc(), cable) else listOf(cable)
        return Contenido(
            tx("Por qué se oye peor", "Why it sounds worse"),
            listOf(porque) + salidas,
            context.boton(tx("Entendido", "Got it")) { cerrar() },
        )
    }

    private fun desdeLaPc() = salida(
        R.drawable.ic_pc,
        tx("Entra a la llamada desde la PC", "Join the call from the PC"),
        listOf(
            tx("Sal de la llamada en este celular.", "Leave the call on this phone."),
            tx(
                "En la PC, abre la misma app y elige el micrófono «CABLE Output». Si no aparece, instala VB-CABLE.",
                "On the PC, open the same app and pick the “CABLE Output” microphone. If it isn't listed, install VB-CABLE.",
            ),
            tx(
                "Aquí, toca el micrófono y habla con «Celular», no con tus audífonos.",
                "Here, tap the microphone and talk with “Phone”, not your headphones.",
            ),
        ).mapIndexed { i, dicho -> paso(i + 1, dicho) },
    )

    private fun paso(numero: Int, dicho: String) = LinearLayout(context).apply {
        addView(context.texto(14f, NARANJA_CLARO).apply { text = "$numero" }, context.dp(20), WRAP_CONTENT)
        addView(context.texto(14f, CLARO).apply {
            text = dicho
            setLineSpacing(0f, 1.1f)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    }

    /** Una forma de recuperar la calidad: su icono, su nombre y, debajo, cómo. */
    private fun salida(icono: Int, titulo: String, como: List<View>): View {
        val textos = context.columna().apply {
            addView(context.texto(14f, grueso = true).apply { text = titulo }, MATCH_PARENT, WRAP_CONTENT)
            for (pieza in como) {
                addView(pieza, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(if (como.size == 1) 4 else 8) })
            }
        }
        return Bloque(context).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(context.dp(16), context.dp(16), context.dp(16), context.dp(16))
            addView(context.icono(icono, 24, 0xFFFFFFFF.toInt()))
            addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(12) })
        }
    }
}
