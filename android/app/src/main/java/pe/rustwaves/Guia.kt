package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.ScrollView

/** Lo que pide atención en la guía. */
const val AMARILLO = 0xFFFFC83D.toInt()
private const val RECORRIDO_ES = "https://github.com/dithmarpatpar300-lgtm/RustWaves/blob/main/README.es.md"
private const val RECORRIDO_EN = "https://github.com/dithmarpatpar300-lgtm/RustWaves#readme"

/** Abre el recorrido completo en el navegador. */
fun Context.abrirRecorrido() = abrirWeb(if (Ajustes.ingles) RECORRIDO_EN else RECORRIDO_ES)

/**
 * Lo que ve quien aún no emparejó: tres pasos y el botón del código. Si no se
 * llega a la PC, los mismos pasos dicen qué revisar.
 */
@SuppressLint("ViewConstructor")
class PrimerosPasos(context: Context, alLeer: () -> Unit) : LinearLayout(context) {
    private val dentro = LinearLayout(context).apply { orientation = VERTICAL }
    private val leer = context.texto(16f, 0xFF000000.toInt(), grueso = true, parte = Parte.TEXTO).apply {
        gravity = Gravity.CENTER
        background = context.fondo(0xFFFFFFFF.toInt(), 28f)
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        setOnClickListener { alLeer() }
    }
    private val recorrido = context.texto(14f, NARANJA_CLARO).apply {
        gravity = Gravity.CENTER
        setOnClickListener { context.abrirRecorrido() }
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
            val falla = context.texto(14f, AMARILLO).apply { text = aviso }
            dentro.addView(falla, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(14) })
        }
        fun paso(n: Int, titulo: String, detalle: String, mal: Boolean = false) {
            val fila = if (mal) {
                context.paso(n, titulo, detalle, 17f, 14f, AMARILLO, AMARILLO)
            } else {
                context.paso(n, titulo, detalle, 17f, 14f)
            }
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

/** Un paso numerado: qué hacer y, debajo, el detalle. `aro` y `letra`: el borde del número y su color. */
fun Context.paso(
    n: Int,
    titulo: String,
    detalle: String,
    grande: Float,
    menor: Float,
    letra: Int = VOZ,
    deDetalle: Int = SUAVE,
    aro: Int = letra,
) = LinearLayout(this).apply {
    val numero = context.texto(12.5f, letra).apply {
        text = n.toString()
        gravity = Gravity.CENTER
        background = context.fondo(0, 14f, aro)
        hasta(18f)
    }
    val textos = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        addView(context.texto(grande, grueso = true).apply { text = titulo }, MATCH_PARENT, WRAP_CONTENT)
        val nota = context.texto(menor, deDetalle).apply {
            text = detalle
            setLineSpacing(context.dp(3f), 1f)
        }
        addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(4) })
    }
    addView(numero, context.dp(28), context.dp(28))
    addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(12) })
}
