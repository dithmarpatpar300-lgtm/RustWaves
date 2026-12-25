package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout

/** Qué se escucha aquí, encima de la pantalla. */
@SuppressLint("ViewConstructor")
class ListaOir(context: Context, private val cerrar: () -> Unit) : HojaDeLista(context, 24, cerrar) {
    private var armada: Any? = null

    init {
        armar()
    }

    private fun clave() = listOf(Enlace.listaPc, Ajustes.ingles)

    /** Rearma si cambió en la PC; sin PC que sepa mandar por app, no hay qué enseñar. */
    fun mirar() {
        if (!tranquila()) return
        if (Enlace.listaPc == null) {
            cerrar()
        } else if (clave() != armada) {
            crecer(soloSiCrece = true, ::armar)
        }
    }

    private fun armar() {
        armada = clave()
        nombrar(tx("Cerrar la lista", "Close the list"))
        nombre.text = tx("¿Qué quieres escuchar aquí?", "What do you want to hear here?")
        val pc = Enlace.listaPc
        val porApp = pc?.porApp == true
        val opciones = Bloque(context).apply { setPadding(context.dp(16), 0, context.dp(16), 0) }
        opciones.addView(
            opcion(
                tx("Todo el sonido", "All sound"),
                tx("Lo que oirías en la PC", "What you'd hear on the PC"),
                !porApp,
            ) {
                Enlace.elegir(false, emptyList())
                crecer(soloSiCrece = true, ::armar)
            },
        )
        for (app in pc?.apps.orEmpty()) {
            val aqui = porApp && app.elegida
            val donde = if (aqui) tx("suena aquí", "plays here") else tx("suena en la PC", "plays on the PC")
            opciones.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
            opciones.addView(
                opcion(app.nombre, donde, aqui) {
                    // Desde «Todo», marcar una app es querer solo esa.
                    val antes = if (porApp) pc?.elegidas.orEmpty().map { it.id } else emptyList()
                    Enlace.elegir(true, if (app.id in antes) antes - app.id else antes + app.id)
                    crecer(soloSiCrece = true, ::armar)
                },
            )
        }
        val listo = context.texto(14f).apply {
            text = tx("Listo", "Done")
            gravity = Gravity.CENTER
            minHeight = context.dp(56)
            setOnClickListener { cerrar() }
        }
        val abajo = Bloque(context).apply {
            setPadding(context.dp(16), 0, context.dp(16), 0)
            addView(listo, MATCH_PARENT, WRAP_CONTENT)
        }
        pagina.poner(listOf(opciones, abajo))
    }

    /** Una fila con su casilla; la PC la confirma y la lista se rearma. */
    private fun opcion(nombre: String, nota: String, marcada: Boolean, tocar: () -> Unit): View {
        val casilla = context.texto(13f, 0xFF000000.toInt(), grueso = true).apply {
            text = if (marcada) "✓" else ""
            hasta(13f)
            gravity = Gravity.CENTER
            background = if (marcada) {
                context.fondo(0xFFF2F2F2.toInt(), 6f)
            } else {
                context.fondo(0x00000000, 6f, 0xFF666666.toInt())
            }
            layoutParams = LinearLayout.LayoutParams(context.dp(20), context.dp(20))
        }
        return fila(nombre, nota, casilla).apply {
            isSelected = marcada
            filterTouchesWhenObscured = true
            setOnClickListener { tocar() }
        }
    }

    private fun fila(nombre: String, nota: String, mando: View) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(56)
        val textos = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, context.dp(8), 0, context.dp(8))
            addView(context.texto(14f).apply { text = nombre }, MATCH_PARENT, WRAP_CONTENT)
            addView(context.texto(12f, SUAVE).apply { text = nota }, MATCH_PARENT, WRAP_CONTENT)
        }
        addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(10) })
        addView(mando)
    }
}
