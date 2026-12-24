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

private const val AVISO = 0xFFFFC83D.toInt()
private const val RECORRIDO_ES = "https://github.com/dithmarpatpar300-lgtm/RustWaves/blob/main/README.es.md"
private const val RECORRIDO_EN = "https://github.com/dithmarpatpar300-lgtm/RustWaves#readme"

/**
 * Lo que ve quien aún no emparejó: tres pasos y el botón del código. Si no se
 * llega a la PC, los mismos pasos dicen qué revisar.
 */
@SuppressLint("ViewConstructor")
class PrimerosPasos(context: Context, alLeer: () -> Unit) : LinearLayout(context) {
    private val dentro = LinearLayout(context).apply { orientation = VERTICAL }
    private val leer = context.botonBlanco(16f, 28f).apply { setOnClickListener { alLeer() } }
    private val recorrido = context.texto(14f, NARANJA_CLARO).apply {
        gravity = Gravity.CENTER
        setOnClickListener { context.abrirWeb(if (Ajustes.ingles) RECORRIDO_EN else RECORRIDO_ES) }
    }

    init {
        orientation = VERTICAL
        // En pantallas bajas los pasos se desplazan; el botón queda a la vista.
        addView(ScrollView(context).apply { addView(dentro, MATCH_PARENT, WRAP_CONTENT) }, LayoutParams(MATCH_PARENT, 0, 1f))
        addView(leer, LayoutParams(MATCH_PARENT, context.dp(56)).apply { setMargins(0, context.dp(12), 0, context.dp(4)) })
        addView(recorrido, LayoutParams(WRAP_CONTENT, context.dp(48)).apply { gravity = Gravity.CENTER_HORIZONTAL })
    }

    /** `aviso`: lo que falló y los pasos no explican. */
    fun pintar(noLlega: Boolean, aviso: CharSequence?) {
        dentro.removeAllViews()
        val titulo = context.texto(28f, grueso = true).apply {
            text = if (noLlega) tx("No encuentro la PC", "PC not found") else tx("Primeros pasos", "First steps")
        }
        dentro.addView(titulo, MATCH_PARENT, WRAP_CONTENT)
        val bajo = context.texto(15f, SUAVE).apply {
            text = if (noLlega) {
                tx("Revisa estas tres cosas.", "Check these three things.")
            } else {
                tx("Se hace una sola vez.", "You only do this once.")
            }
        }
        dentro.addView(bajo, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(6) })
        if (aviso != null) {
            val falla = context.texto(14f, AVISO).apply { text = aviso }
            dentro.addView(falla, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(14) })
        }
        fun paso(n: Int, titulo: String, detalle: String, mal: Boolean = false) {
            val fila = context.paso(n, titulo, detalle, 17f, 14f, mal)
            dentro.addView(fila, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(28) })
        }
        paso(
            1,
            tx("Abre RustWaves en tu PC", "Open RustWaves on your PC"),
            if (noLlega) {
                tx("Debe seguir abierto y mostrando el código.", "Keep it open and showing the code.")
            } else {
                tx("Verás un código QR.", "You'll see a QR code.")
            },
        )
        paso(
            2,
            tx("El mismo wifi", "The same Wi-Fi"),
            if (noLlega) {
                tx(
                    "Sin datos móviles ni VPN. Las redes de invitados suelen bloquear.",
                    "No mobile data or VPN. Guest networks usually block it.",
                )
            } else {
                tx("El celular y la PC en la misma red.", "Phone and PC on the same network.")
            },
            noLlega,
        )
        if (noLlega) {
            paso(
                3,
                tx("Permisos", "Permissions"),
                tx(
                    "Permite «red local» aquí. En la PC, la red debe ser «privada» y el firewall debe dejar pasar a RustWaves.",
                    "Allow “local network” here. On the PC, the network must be “private” and the firewall must let RustWaves through.",
                ),
            )
        } else {
            paso(
                3,
                tx("Lee el código", "Scan the code"),
                tx(
                    "Si Android pide permiso de red local, acéptalo.",
                    "If Android asks for local network access, allow it.",
                ),
            )
        }
        leer.text = tx("Leer código QR", "Scan QR code")
        recorrido.text = tx("Ver el recorrido completo", "See the full walkthrough")
    }
}

/** «Cómo se usa», encima de la pantalla: tres pasos según lo que se quiera hacer. */
@SuppressLint("ViewConstructor")
class ComoSeUsa(context: Context, cerrar: () -> Unit) : FrameLayout(context) {
    private val pasos = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }

    init {
        // Tocar fuera cierra.
        setOnClickListener { cerrar() }
        val caja = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(context.dp(16), 0, context.dp(16), context.dp(16))
        }
        val asa = View(context).apply { background = context.fondo(0xFF666666.toInt(), 2f) }
        val toque = FrameLayout(context).apply {
            contentDescription = tx("Cerrar la ayuda", "Close the help")
            setOnClickListener { cerrar() }
            addView(asa, LayoutParams(context.dp(40), context.dp(4), Gravity.CENTER))
        }
        caja.addView(toque, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(24)))
        val titulo = context.texto(18f, grueso = true).apply {
            text = tx("Cómo se usa", "How to use it")
            setPadding(context.dp(4), context.dp(4), context.dp(4), context.dp(12))
        }
        caja.addView(titulo, MATCH_PARENT, WRAP_CONTENT)
        val modos = listOf(tx("Micrófono", "Microphone"), tx("Parlante", "Speaker"), tx("Los dos", "Both"))
        caja.addView(Segmento(context, modos, 0) { llenar(it) }, MATCH_PARENT, WRAP_CONTENT)
        caja.addView(pasos, MATCH_PARENT, WRAP_CONTENT)
        val entendido = context.botonBlanco(15f, 24f).apply {
            text = tx("Entendido", "Got it")
            setOnClickListener { cerrar() }
        }
        caja.addView(entendido, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(48)).apply { topMargin = context.dp(8) })
        llenar(0)

        val hoja = ScrollView(context).apply {
            background = context.fondo(if (Build.VERSION.SDK_INT >= 31) 0xE6121213.toInt() else 0xF5121213.toInt(), 32f, RAYA)
            clipToOutline = true
            isClickable = true
            addView(caja, MATCH_PARENT, WRAP_CONTENT)
        }
        addView(hoja, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply {
            setMargins(context.dp(8), context.dp(8), context.dp(8), context.dp(8))
        })
    }

    /** `modo`: 0 micrófono, 1 parlante, 2 los dos. */
    private fun llenar(modo: Int) {
        val wifi = tx("Mismo wifi", "Same Wi-Fi") to
            tx("El celular y la PC en la misma red.", "Phone and PC on the same network.")
        val lista = when (modo) {
            0 -> listOf(
                wifi,
                tx("Toca el micrófono", "Tap the microphone") to tx(
                    "Tu voz llega a la PC. Puedes apagar la pantalla.",
                    "Your voice reaches the PC. You can turn the screen off.",
                ),
                tx("En la app de la PC", "In the app on your PC") to
                    tx("Elige el micrófono «CABLE Output».", "Pick the “CABLE Output” microphone."),
            )
            1 -> listOf(
                wifi,
                tx("Toca el altavoz", "Tap the speaker button") to
                    tx("Suena aquí lo que suena en tu PC.", "What plays on your PC plays here."),
                tx("Volumen", "Volume") to tx("Con las teclas de este celular.", "Use this phone's keys."),
            )
            else -> listOf(
                tx("Ponte audífonos", "Put on headphones") to
                    tx("Así tu micrófono no devuelve el sonido.", "So your mic doesn't send the sound back."),
                tx("Enciende los dos", "Turn both on") to
                    tx("El altavoz y el micrófono.", "The speaker button and the microphone."),
                tx("En la app de la PC", "In the app on your PC") to tx(
                    "Micrófono «CABLE Output»; salida, la de siempre.",
                    "Microphone “CABLE Output”; output, your usual one.",
                ),
            )
        }
        pasos.removeAllViews()
        for ((i, p) in lista.withIndex()) {
            if (i > 0) pasos.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
            val fila = context.paso(i + 1, p.first, p.second, 15f, 13f).apply {
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = context.dp(80)
                setPadding(0, context.dp(8), 0, context.dp(8))
            }
            pasos.addView(fila, MATCH_PARENT, WRAP_CONTENT)
        }
    }
}

/** Un paso numerado: qué hacer y, debajo, el detalle. Con `mal`, es lo que hay que revisar. */
private fun Context.paso(
    n: Int,
    titulo: String,
    detalle: String,
    grande: Float,
    menor: Float,
    mal: Boolean = false,
) = LinearLayout(this).apply {
    val color = if (mal) AVISO else VOZ
    val numero = context.texto(12.5f, color).apply {
        text = n.toString()
        gravity = Gravity.CENTER
        background = context.fondo(0, 14f, color)
    }
    val textos = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        addView(context.texto(grande, grueso = true).apply { text = titulo }, MATCH_PARENT, WRAP_CONTENT)
        val nota = context.texto(menor, if (mal) AVISO else SUAVE).apply {
            text = detalle
            setLineSpacing(context.dp(3f), 1f)
        }
        addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(4) })
    }
    addView(numero, context.dp(28), context.dp(28))
    addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(12) })
}

/** El botón principal de la guía. */
private fun Context.botonBlanco(tamano: Float, radio: Float) = texto(tamano, 0xFF000000.toInt(), grueso = true).apply {
    gravity = Gravity.CENTER
    background = context.fondo(0xFFFFFFFF.toInt(), radio)
    // Ningún toque vale con otra app dibujada encima.
    filterTouchesWhenObscured = true
}
