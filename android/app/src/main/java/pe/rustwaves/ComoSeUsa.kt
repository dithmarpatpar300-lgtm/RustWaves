package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout

/** Lo que la ayuda puede señalar en la pantalla. */
enum class Senal { HABLAR, OIR, ENVIAR }

/** Un lugar por donde pasa el sonido. */
enum class Nodo(val icono: Int) {
    CELULAR(R.drawable.ic_celular), PC(R.drawable.ic_pc), CABLE(R.drawable.ic_enchufe), APP(R.drawable.ic_mensaje),
    OIDOS(R.drawable.ic_audifonos), ALTAVOZ(R.drawable.ic_altavoz);

    fun nombre() = when (this) {
        CELULAR -> tx("Tu celular", "Your phone")
        PC -> tx("Tu PC", "Your PC")
        CABLE -> "VB-CABLE"
        APP -> tx("Tu app", "Your app")
        OIDOS -> tx("Tus oídos", "Your ears")
        ALTAVOZ -> tx("Altavoces", "Speakers")
    }
}

enum class Como { HECHO, PENDIENTE, FALTA }

/** Lo que une dos nodos. `color`: lo que pasa por él, o 0 si no pasa nada. */
class Hilo(val color: Int, val roto: Boolean, val tenue: Boolean = false)

/** Un paso de la guía. `mando`: qué dice su botón y qué hace. */
private class Paso(
    val nodo: Nodo,
    val como: Como,
    val titulo: String,
    val detalle: String,
    val mando: Pair<String, () -> Unit>? = null,
)

/** El camino del sonido y los pasos, en el orden en que viaja. */
private class Guia(val nodos: List<Pair<Nodo, Como>>, val hilos: List<List<Hilo>>, val pasos: List<Paso>)

/**
 * «Cómo se usa»: el camino del sonido, sus pasos y cuál falta. Lo que la app
 * sabe se marca solo; elegir el micrófono en la app de la PC no lo sabe, así que
 * nunca se da por hecho.
 */
@SuppressLint("ViewConstructor")
class ComoSeUsa(context: Context, private val cerrar: () -> Unit, private val senalar: (List<Senal>) -> Unit) :
    HojaPaginas(context, Pagina.AYUDA, cerrar) {
    /** 0 micrófono, 1 parlante, 2 los dos. */
    private var tema = 0

    /** Con el parlante: del celular a la PC y no al revés. */
    private var envia = Ajustes.enviar

    /** El paso abierto a mano; -1 ninguno, y `null` el que toque. */
    private var abierto: Int? = null
    private val acerca = Acerca(context) { crecer { rehacer() } }

    init {
        abrir()
    }

    override fun clave() = if (pagina == Pagina.ACERCA) {
        acerca.clave()
    } else {
        listOf(
            conectado(), Enlace.hablando, Enlace.oyendo, Enlace.enviando, Ajustes.enviar, faltaCable(), Ajustes.ingles,
            Actualizar.nueva,
        )
    }

    override fun avanzar() {
        if (pagina == Pagina.ACERCA) acerca.avanzar()
    }

    override fun contenido() = when (pagina) {
        Pagina.ACERCA -> acerca.contenido()
        Pagina.CONECTA -> conecta()
        else -> guia()
    }

    private fun conectado() = Enlace.estado == Nativo.CONECTADO

    /** La voz suena en los altavoces de la PC. Durante la prueba de la PC es así a propósito: no falta nada. */
    private fun faltaCable(): Boolean {
        val dicho = Enlace.mirarPc()
        return dicho and Nativo.PC_DICHO != 0L && dicho and Nativo.PC_APPS == 0L && (dicho and 15).toInt() != Nativo.PC_PRUEBA
    }

    // --- La guía. ---

    private fun guia(): Contenido {
        val dentro = context.columna()
        val sentido = Segmento(context, listOf(tx("Oír la PC", "Hear PC"), tx("Enviar", "Send")), if (envia) 1 else 0) {
            envia = it == 1
            abierto = null
            crecer { llenar(dentro) }
        }
        sentido.visibility = if (tema == 1) View.VISIBLE else View.GONE
        val modos = listOf(tx("Micrófono", "Microphone"), tx("Parlante", "Speaker"), tx("Los dos", "Both"))
        val temas = context.columna().apply {
            val selector = Segmento(context, modos, tema) {
                tema = it
                abierto = null
                crecer {
                    sentido.visibility = if (it == 1) View.VISIBLE else View.GONE
                    llenar(dentro)
                }
            }
            addView(selector, MATCH_PARENT, WRAP_CONTENT)
            addView(sentido, MATCH_PARENT, WRAP_CONTENT)
            // Los selectores ya dejan 4 dp debajo.
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(4) }
        }
        llenar(dentro)
        val acercaDe = context.filaQueEntra(Acerca.titulo(), Pagina.ACERCA, Actualizar.nueva.isNotEmpty()) {
            acerca.entrar()
            ir(it)
        }
        return Contenido(
            tx("Cómo se usa", "How to use it"),
            listOf(temas, dentro, context.bloque(listOf(acercaDe))),
            context.boton(tx("Entendido", "Got it"), Tono.BLANCO, cerrar),
        )
    }

    /** `antes`: el paso que estaba abierto, si se acaba de tocar uno. */
    private fun llenar(dentro: LinearLayout, antes: Int? = null) {
        dentro.removeAllViews()
        val guia = datos()
        val pasos = guia.pasos
        // El que toca: primero lo que falta, después lo primero sin hacer.
        val toca = pasos.indexOfFirst { it.como == Como.FALTA }.takeIf { it >= 0 }
            ?: pasos.indexOfFirst { it.como != Como.HECHO }
        val cual = abierto ?: toca
        val camino = CaminoDelSonido(context, guia.nodos, guia.hilos, pasos.getOrNull(cual)?.nodo)
        dentro.addView(
            context.bloque(listOf(camino)),
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(8) },
        )
        val filas = pasos.mapIndexed { i, paso ->
            context.columna().apply {
                val suya = i == cual
                addView(cabeza(paso, i, suya, antes != null && suya != (i == antes)) {
                    abierto = if (suya) -1 else i
                    crecer { llenar(dentro, cual) }
                }, MATCH_PARENT, WRAP_CONTENT)
                if (suya) addView(detalle(paso, antes != null), MATCH_PARENT, WRAP_CONTENT)
            }
        }
        dentro.addView(context.bloque(filas), MATCH_PARENT, WRAP_CONTENT)
        if (antes != null) filas.getOrNull(cual)?.let(::dejarVer)
    }

    private fun cabeza(paso: Paso, i: Int, abierta: Boolean, gira: Boolean, alTocar: () -> Unit) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(56)
        setPadding(0, context.dp(8), 0, context.dp(8))
        background = context.alTocar(0f)
        setOnClickListener { alTocar() }
        val numero: View = if (paso.como == Como.HECHO) {
            ImageView(context).apply {
                setImageResource(R.drawable.ic_bien)
                imageTintList = ColorStateList.valueOf(0xFF000000.toInt())
                scaleType = ImageView.ScaleType.FIT_CENTER
                setPadding(context.dp(5), context.dp(5), context.dp(5), context.dp(5))
                background = context.fondo(BIEN, 14f)
                contentDescription = tx("Listo", "Done")
            }
        } else {
            val falta = paso.como == Como.FALTA
            context.texto(12.5f, if (falta) OJO else 0xFFFFFFFF.toInt()).apply {
                text = (i + 1).toString()
                gravity = Gravity.CENTER
                val borde = if (falta) OJO else if (abierta) CLARO else 0xFF666666.toInt()
                background = context.fondo(0, 14f, borde, if (borde == CLARO) 1.5f else 1f)
                hasta(18f)
            }
        }
        addView(numero, context.dp(28), context.dp(28))
        val titulo = context.texto(15f, grueso = abierta).apply { text = paso.titulo }
        addView(titulo, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
            marginStart = context.dp(12)
            marginEnd = context.dp(12)
        })
        addView(context.flecha(abierta, gira))
    }

    private fun detalle(paso: Paso, recien: Boolean) = context.columna().apply {
        setPadding(if (context.letraGrande) 0 else context.dp(40), 0, 0, context.dp(16))
        addView(context.nota(paso.detalle, tamano = 13f).apply { setLineSpacing(0f, 1.18f) }, MATCH_PARENT, WRAP_CONTENT)
        paso.mando?.let { (dicho, accion) ->
            // El botón ya deja 6 dp arriba y abajo.
            addView(context.botonCorto(dicho, accion).apply {
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                    topMargin = context.dp(6)
                    bottomMargin = -context.dp(6)
                }
            })
        }
        if (recien && ValueAnimator.areAnimatorsEnabled()) {
            alpha = 0f
            animate().alpha(1f).duration = 180
        }
    }

    /** Lo que se sabe ahora de cada tema. */
    private fun datos(): Guia {
        val conectado = conectado()
        val sinCable = faltaCable()
        val habla = conectado && Enlace.hablando
        val oye = conectado && Enlace.oyendo
        val manda = conectado && Enlace.enviando
        fun si(hecho: Boolean) = if (hecho) Como.HECHO else Como.PENDIENTE
        fun pasa(que: Boolean, color: Int) = if (que) color else 0
        fun verDonde(hecho: Boolean, vararg que: Senal) =
            if (conectado && !hecho) tx("Ver dónde", "Show me where") to { senalar(que.toList()) } else null
        val cable = if (!conectado) Como.PENDIENTE else if (sinCable) Como.FALTA else Como.HECHO

        val pc = Paso(
            Nodo.PC,
            si(conectado),
            if (conectado) tx("Conectado a tu PC", "Connected to your PC") else tx("Mismo wifi", "Same Wi-Fi"),
            if (conectado) {
                tx("Por el mismo wifi, sin cables.", "Over the same Wi-Fi, no wires.")
            } else {
                tx(
                    "El celular y la PC en la misma red, con RustWaves abierto en la PC.",
                    "Phone and PC on the same network, with RustWaves open on the PC.",
                )
            },
            if (conectado) null else tx("¿No conecta?", "Not connecting?") to { ir(Pagina.CONECTA) },
        )
        fun faltaCable(en: Nodo) = if (!sinCable) null else Paso(
            en,
            Como.FALTA,
            tx("Falta VB-CABLE en la PC", "VB-CABLE is missing on the PC"),
            tx(
                "Sin él, tu voz suena en los altavoces de la PC y no llega a tus apps. En la PC, abre la ayuda «?» para instalarlo.",
                "Without it, your voice plays on the PC speakers and doesn't reach your apps. On the PC, open the “?” help to install it.",
            ),
        )
        fun app(detalle: String) = Paso(
            Nodo.APP,
            Como.PENDIENTE,
            tx("En la app de la PC, elige «CABLE Output»", "In the app on your PC, pick “CABLE Output”"),
            detalle,
        )

        return when {
            tema == 0 -> Guia(
                listOf(Nodo.CELULAR to Como.HECHO, Nodo.PC to si(conectado), Nodo.CABLE to cable, Nodo.APP to Como.PENDIENTE),
                listOf(
                    listOf(Hilo(pasa(habla, VOZ), !conectado)),
                    listOf(Hilo(pasa(habla && !sinCable, VOZ), !conectado || sinCable)),
                    listOf(Hilo(pasa(habla && !sinCable, VOZ), !conectado || sinCable, tenue = true)),
                ),
                listOfNotNull(
                    pc,
                    Paso(
                        Nodo.CELULAR,
                        si(habla),
                        if (habla) tx("Tu micrófono está encendido", "Your microphone is on") else tx("Toca el micrófono", "Tap the microphone"),
                        tx("Tu voz llega a la PC. Puedes apagar la pantalla.", "Your voice reaches the PC. You can turn the screen off."),
                        verDonde(habla, Senal.HABLAR),
                    ),
                    faltaCable(Nodo.CABLE),
                    app(tx("En los ajustes de voz de Discord, Meet o Zoom.", "In the voice settings of Discord, Meet or Zoom.")),
                ),
            )
            tema == 1 && !envia -> Guia(
                listOf(Nodo.PC to si(conectado), Nodo.CELULAR to Como.HECHO, Nodo.OIDOS to Como.PENDIENTE),
                listOf(listOf(Hilo(pasa(oye, SONIDO), !conectado)), listOf(Hilo(pasa(oye, SONIDO), false))),
                listOf(
                    pc,
                    Paso(
                        Nodo.CELULAR,
                        si(oye),
                        if (oye) tx("Escuchas tu PC", "Hearing your PC") else tx("Toca el altavoz", "Tap the speaker button"),
                        tx("Suena aquí lo que suena en tu PC.", "What plays on your PC plays here."),
                        verDonde(oye, Senal.OIR),
                    ),
                    Paso(
                        Nodo.OIDOS,
                        Como.PENDIENTE,
                        tx("Volumen", "Volume"),
                        tx("Con las teclas de este celular.", "Use this phone's keys."),
                    ),
                ),
            )
            tema == 1 -> Guia(
                listOf(Nodo.CELULAR to Como.HECHO, Nodo.PC to si(conectado), Nodo.ALTAVOZ to Como.PENDIENTE),
                listOf(listOf(Hilo(pasa(manda, SONIDO), !conectado)), listOf(Hilo(pasa(manda, SONIDO), false))),
                listOf(
                    pc,
                    Paso(
                        Nodo.CELULAR,
                        si(manda),
                        if (manda) {
                            tx("Suena en tu PC", "Playing on your PC")
                        } else {
                            tx("Elige «Enviar» y toca el botón", "Pick “Send” and tap the button")
                        },
                        tx(
                            "Android pregunta si quieres «compartir la pantalla»: no tiene un permiso solo para el sonido. RustWaves solo toma el sonido, nunca la imagen.",
                            "Android asks if you want to “share your screen”: it has no permission just for sound. RustWaves only takes the sound, never the picture.",
                        ),
                        verDonde(manda, Senal.ENVIAR),
                    ),
                    Paso(
                        Nodo.ALTAVOZ,
                        Como.PENDIENTE,
                        tx("Volumen", "Volume"),
                        tx(
                            "Con «Silenciar este celular» marcado, las teclas de volumen suben y bajan la PC.",
                            "With “Mute this phone” on, the volume keys turn the PC up and down.",
                        ),
                    ),
                ),
            )
            else -> Guia(
                listOf(
                    Nodo.OIDOS to Como.PENDIENTE,
                    Nodo.CELULAR to Como.HECHO,
                    Nodo.PC to cable,
                    Nodo.APP to Como.PENDIENTE,
                ),
                // En cada tramo, el sonido que viene y la voz que va.
                listOf(
                    listOf(Hilo(pasa(oye, SONIDO), false), Hilo(0, false)),
                    listOf(Hilo(pasa(oye, SONIDO), !conectado), Hilo(pasa(habla, VOZ), !conectado)),
                    listOf(
                        Hilo(pasa(oye, SONIDO), !conectado || sinCable),
                        Hilo(pasa(habla && !sinCable, VOZ), !conectado || sinCable, tenue = true),
                    ),
                ),
                listOfNotNull(
                    pc,
                    faltaCable(Nodo.PC),
                    Paso(
                        Nodo.OIDOS,
                        si(habla && oye),
                        if (habla && oye) {
                            tx("Escuchas y hablas", "Hearing and talking")
                        } else {
                            tx("Ponte audífonos y enciende los dos", "Put on headphones and turn both on")
                        },
                        tx(
                            "El altavoz y el micrófono. Con audífonos, tu micrófono no devuelve el sonido.",
                            "The speaker button and the microphone. With headphones, your mic doesn't send the sound back.",
                        ),
                        verDonde(habla && oye, Senal.OIR, Senal.HABLAR),
                    ),
                    app(tx("Es el micrófono. La salida, la de siempre.", "That's the microphone. For output, your usual one.")),
                ),
            )
        }
    }

    // --- «¿No conecta?» ---

    private fun conecta(): Contenido {
        fun paso(n: Int, titulo: String, detalle: String) =
            context.paso(n, titulo, detalle, 15f, 13f, letra = 0xFFFFFFFF.toInt(), aro = 0xFF666666.toInt()).apply {
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = context.dp(80)
                setPadding(0, context.dp(8), 0, context.dp(8))
            }
        val pasos = listOf(
            paso(1, tx("RustWaves en tu PC", "RustWaves on your PC"), tx("Debe seguir abierto.", "Keep it open.")),
            paso(
                2,
                tx("El mismo wifi", "The same Wi-Fi"),
                tx(
                    "Sin datos móviles ni VPN. Las redes de invitados suelen bloquear.",
                    "No mobile data or VPN. Guest networks usually block it.",
                ),
            ),
            paso(
                3,
                tx("Permisos", "Permissions"),
                tx(
                    "Permite «red local» aquí. En la PC, la red debe ser «privada» y el firewall debe dejar pasar a RustWaves.",
                    "Allow “local network” here. On the PC, the network must be “private” and the firewall must let RustWaves through.",
                ),
            ),
        )
        val recorrido = context.fila(
            tx("Ver el recorrido completo", "See the full walkthrough"),
            tx("Se abre en el navegador", "Opens in the browser"),
        ) { context.abrirRecorrido() }
        return Contenido(
            tx("Revisa estas tres cosas", "Check these three things"),
            listOf(context.bloque(pasos), context.bloque(listOf(recorrido))),
        )
    }

    private companion object {
        const val BIEN = 0xFF3DDC84.toInt()

        /** El sonido de la PC o del celular; el naranja es solo la voz. */
        const val SONIDO = 0xFFE8E8E8.toInt()
    }
}
