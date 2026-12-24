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

/** Qué se escucha aquí, encima de la pantalla. */
@SuppressLint("ViewConstructor")
class ListaOir(context: Context, private val cerrar: () -> Unit) : FrameLayout(context) {
    private var armada: Any? = null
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
        armar()
    }

    private fun clave() = listOf(Enlace.listaPc, Ajustes.ingles)

    /** Rearma si cambió en la PC; sin PC que sepa mandar por app, no hay qué enseñar. */
    fun mirar() {
        if (Enlace.listaPc == null) {
            cerrar()
        } else if (clave() != armada) {
            armar()
        }
    }

    private fun armar() {
        armada = clave()
        caja.removeAllViews()
        val asa = View(context).apply { background = context.fondo(0xFF666666.toInt(), 2f) }
        val toque = FrameLayout(context).apply {
            contentDescription = tx("Cerrar la lista", "Close the list")
            setOnClickListener { cerrar() }
            addView(asa, LayoutParams(context.dp(40), context.dp(4), Gravity.CENTER))
        }
        caja.addView(toque, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(24)))
        val titulo = context.texto(16f, grueso = true).apply {
            text = tx("¿Qué quieres escuchar aquí?", "What do you want to hear here?")
            setPadding(context.dp(6), context.dp(4), context.dp(6), context.dp(10))
        }
        caja.addView(titulo, MATCH_PARENT, WRAP_CONTENT)

        val pc = Enlace.listaPc
        val porApp = pc?.porApp == true
        val opciones = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
        opciones.addView(
            opcion(
                tx("Todo el sonido", "All sound"),
                tx("Lo que oirías en la PC", "What you'd hear on the PC"),
                !porApp,
            ) {
                Enlace.elegir(false, emptyList())
                armar()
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
                    armar()
                },
            )
        }
        bloque(opciones)

        val listo = context.texto(14f).apply {
            text = tx("Listo", "Done")
            gravity = Gravity.CENTER
            minHeight = context.dp(56)
            setOnClickListener { cerrar() }
        }
        bloque(listo, abajo = 0)
    }

    private fun bloque(dentro: View, abajo: Int = 8) {
        val bloque = FrameLayout(context).apply {
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            setPadding(context.dp(16), 0, context.dp(16), 0)
            addView(dentro, MATCH_PARENT, WRAP_CONTENT)
        }
        caja.addView(
            bloque,
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(abajo) },
        )
    }

    /** Una fila con su casilla; la PC la confirma y la lista se rearma. */
    private fun opcion(nombre: String, nota: String, marcada: Boolean, tocar: () -> Unit): View {
        val casilla = context.texto(13f, 0xFF000000.toInt(), grueso = true).apply {
            text = if (marcada) "✓" else ""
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
