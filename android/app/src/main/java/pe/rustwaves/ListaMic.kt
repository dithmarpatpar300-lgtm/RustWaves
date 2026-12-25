package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioManager
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout

/** La lista de micrófonos, encima de la pantalla: solo salen los que hay. */
@SuppressLint("ViewConstructor")
class ListaMic(
    context: Context,
    private val alElegir: (Int) -> Unit,
    cerrar: () -> Unit,
) : HojaDeLista(context, 24, cerrar) {
    private val audio = context.getSystemService(AudioManager::class.java)
    private var armada: Any? = null

    init {
        armar()
    }

    private fun hay(clase: Int) = Entradas.buscar(audio, clase) != null

    /** Todo lo que cambia lo que se ve aquí. */
    private fun clave() = listOf(
        Ajustes.microfono,
        Ajustes.ingles,
        hay(Nativo.CABLE),
        hay(Nativo.BLUETOOTH),
        Entradas.nombreBluetooth(audio),
    )

    /** Rearma si se enchufó o se quitó algo. */
    fun mirar() {
        if (tranquila() && clave() != armada) crecer(soloSiCrece = true, ::armar)
    }

    private fun armar() {
        armada = clave()
        nombrar(tx("Cerrar la lista", "Close the list"))
        nombre.text = tx("¿Qué micrófono escucha?", "Which microphone listens?")
        val bloque = Bloque(context).apply { setPadding(context.dp(16), 0, context.dp(16), 0) }
        // Lo elegido que no está se comporta como «Automático», y así se ve.
        val elegida = Ajustes.microfono.takeUnless {
            it == 2 && !hay(Nativo.CABLE) || it == 3 && !hay(Nativo.BLUETOOTH)
        } ?: 0
        fun opcion(n: Int, nombre: String, nota: String? = null, color: Int = SUAVE) =
            fila(bloque, nombre, nota, color, n == elegida) { alElegir(n) }
        opcion(
            0,
            tx("Automático", "Automatic"),
            tx("El de cable si está; si no, el celular", "The wired mic if plugged, else the phone"),
        )
        opcion(1, Entradas.nombre(Nativo.CELULAR, audio), tx("El micrófono del teléfono", "The phone's own microphone"))
        if (hay(Nativo.CABLE)) opcion(2, Entradas.nombre(Nativo.CABLE, audio))
        if (hay(Nativo.BLUETOOTH)) {
            val nota = tx(
                "Bluetooth · calidad de llamada\nPuede quitar la cancelación de ruido",
                "Bluetooth · call quality\nMay turn off noise cancelling",
            )
            opcion(3, Entradas.nombre(Nativo.BLUETOOTH, audio), nota, OJO)
        }
        raya(bloque)
        val alcance = context.texto(12f, SUAVE).apply {
            text = tx("Solo en este celular", "Only on this phone")
            setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_celular, 0, 0, 0)
            compoundDrawablePadding = context.dp(8)
            gravity = Gravity.CENTER_VERTICAL
        }
        bloque.addView(
            alcance,
            LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(36)).apply { gravity = Gravity.CENTER_HORIZONTAL },
        )
        pagina.poner(listOf(bloque))
    }

    private fun raya(bloque: LinearLayout) {
        if (bloque.childCount == 0) return
        bloque.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
    }

    private fun fila(bloque: LinearLayout, nombre: String, nota: String?, color: Int, marcada: Boolean, alTocar: () -> Unit) {
        raya(bloque)
        val textos = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, context.dp(8), 0, context.dp(8))
            addView(context.texto(14f).apply {
                text = nombre
                isSingleLine = true
                ellipsize = TextUtils.TruncateAt.END
            }, MATCH_PARENT, WRAP_CONTENT)
            if (nota != null) {
                addView(
                    context.texto(12f, color).apply { text = nota },
                    LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(3) },
                )
            }
        }
        val aro = View(context).apply {
            background = context.fondo(0, 9f).apply {
                setStroke(context.dp(if (marcada) 5 else 1), if (marcada) 0xFFF2F2F2.toInt() else 0xFF666666.toInt())
            }
        }
        val fila = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = context.dp(58)
            addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(10) })
            addView(aro, context.dp(18), context.dp(18))
            isSelected = marcada
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            setOnClickListener { alTocar() }
        }
        bloque.addView(fila, MATCH_PARENT, WRAP_CONTENT)
    }
}
