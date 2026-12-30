package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView

/** Por qué no se emparejó, en el orden en que lo cuenta [Nativo.emparejar]. */
enum class NoEntro {
    RECHAZADO, TIEMPO, VENCIDO, OTRO_ANTES, SIN_GUARDAR, CORTE;

    /** El título y qué hacer. */
    fun dicho(): Pair<String, String> = when (this) {
        RECHAZADO -> tx("Tu PC no te dejó entrar", "Your PC didn't let you in") to tx(
            "En la PC pulsaron «No es mi celular», o el número no era. Si eras tú, lee el código nuevo.",
            "Someone pressed “Not my phone” on the PC, or the number was wrong. If it was you, scan the new code.",
        )
        TIEMPO -> tx("Se acabó el tiempo", "Time ran out") to tx(
            "Nadie escribió el número en la PC. Lee el código nuevo.",
            "Nobody typed the number on the PC. Scan the new code.",
        )
        VENCIDO -> tx("Ese código ya no sirve", "That code no longer works") to tx(
            "Lee el que muestra ahora tu PC. Si no hay ninguno, pulsa «Crear otro código».",
            "Scan the one your PC shows now. If there isn't one, press “New code”.",
        )
        OTRO_ANTES -> tx("Otro celular leyó ese código antes", "Another phone scanned that code first") to tx(
            "Si la PC pregunta por un celular que no es tuyo, pulsa «No es mi celular». Después lee el código nuevo.",
            "If the PC is asking about a phone that isn't yours, press “Not my phone”. Then scan the new code.",
        )
        SIN_GUARDAR -> tx("Tu PC no pudo guardarte", "Your PC couldn't save you") to tx(
            "El número era correcto, pero no se guardó. Mira el aviso en la PC.",
            "The number was right, but it wasn't saved. Check the message on the PC.",
        )
        CORTE -> tx("Se cortó la conexión con tu PC", "The connection to your PC was lost") to tx(
            "Revisa que los dos sigan en la misma red y lee el código nuevo.",
            "Check that both are on the same network and scan the new code.",
        )
    }

    companion object {
        /** `null` si se canceló: quien lo hizo ya lo sabe. */
        fun de(motivo: String): NoEntro? = entries.getOrNull((motivo.toIntOrNull() ?: 0) - 1)
    }
}

/** Las cuatro cifras de lo que da [Enlace.numero], con sus ceros delante. */
fun cifras(numero: Long) = (numero and 0xFFFF).toString().padStart(4, '0')

/** Lo que queda, de lo mismo. */
fun quedan(numero: Long): String {
    val segundos = (numero shr 16) / 1000
    val resto = "${segundos / 60}:${(segundos % 60).toString().padStart(2, '0')}"
    return tx("Quedan $resto", "$resto left")
}

/** El número que hay que escribir en la PC, grande para leerlo de lejos. */
@SuppressLint("ViewConstructor")
class PaginaNumero(context: Context, alCancelar: () -> Unit) : LinearLayout(context) {
    private val titulo = context.texto(26f, grueso = true).apply { gravity = Gravity.CENTER }
    private val detalle = context.texto(13f, SUAVE, parte = Parte.NOTAS).apply { gravity = Gravity.CENTER }
    private val quien = context.texto(12f, SUAVE).apply {
        gravity = Gravity.CENTER
        hasta(15f)
    }
    private val casillas = Casillas(context)

    // No es una región viva: el lector de pantalla no debe contar los segundos.
    private val resto = context.texto(12.5f, SUAVE).apply {
        gravity = Gravity.CENTER
        fontFeatureSettings = "tnum"
    }
    private val cancelar = context.pildora(suave = true, alTocar = alCancelar)

    init {
        orientation = VERTICAL
        val encabezado = context.columna().apply {
            minimumHeight = context.dp(56)
            addView(titulo, MATCH_PARENT, WRAP_CONTENT)
            addView(detalle, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(6) })
        }
        val nodo = ImageView(context).apply {
            setImageResource(R.drawable.ic_pc)
            scaleType = ImageView.ScaleType.CENTER
            imageTintList = ColorStateList.valueOf(NARANJA_CLARO)
            background = context.fondo(0xFF101010.toInt(), 20f, NARANJA_CLARO, 1.5f)
        }
        val dentro = context.columna().apply {
            fun poner(que: View, ancho: Int, alto: Int, arriba: Int) =
                addView(que, LayoutParams(ancho, alto).apply {
                    gravity = Gravity.CENTER_HORIZONTAL
                    topMargin = context.dp(arriba)
                })
            poner(encabezado, MATCH_PARENT, WRAP_CONTENT, 16)
            poner(quien, MATCH_PARENT, WRAP_CONTENT, 40)
            poner(nodo, context.dp(72), context.dp(72), 6)
            poner(Punteado(context), MATCH_PARENT, context.dp(64), 0)
            poner(casillas, WRAP_CONTENT, WRAP_CONTENT, 8)
            poner(resto, MATCH_PARENT, WRAP_CONTENT, 16)
        }
        // «Cancelar» va debajo de lo demás, pero su sitio se aparta antes: en pantallas bajas lo de arriba se desplaza.
        val rollo = ScrollView(context).apply { addView(dentro, MATCH_PARENT, WRAP_CONTENT) }
        addView(rollo, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(32) + context.dp(56) })
        addView(cancelar, LayoutParams(WRAP_CONTENT, context.dp(56)).apply {
            gravity = Gravity.CENTER_HORIZONTAL
            topMargin = -context.dp(56)
        })
    }

    /** `numero`, como lo da [Enlace.numero]. En cada mirada: solo toca lo que cambió. */
    fun pintar(numero: Long) {
        titulo.decir(tx("Escríbelo en tu PC", "Type it on your PC"))
        detalle.decir(tx("Así tu PC sabe que eres tú.", "That way your PC knows it's you."))
        quien.decir(tx("Tu PC", "Your PC"))
        resto.decir(quedan(numero))
        cancelar.decir(tx("Cancelar", "Cancel"))
        casillas.poner(cifras(numero))
        // Al aparecer se dice todo de una vez: solo hay un minuto.
        val ventana = "${titulo.text}. ${casillas.contentDescription}"
        if (accessibilityPaneTitle != ventana) accessibilityPaneTitle = ventana
    }

    private fun Rotulo.decir(dicho: String) {
        if (text.toString() != dicho) text = dicho
    }
}

/** Las mismas cuatro casillas que en la PC. La cifra no crece con la letra del celular: ya llena la suya. */
@SuppressLint("ViewConstructor")
private class Casillas(context: Context) : View(context), Escrito {
    private var cifras = ""
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG)
    private val letra = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = 0xFFFFFFFF.toInt()
        textAlign = Paint.Align.CENTER
    }

    init {
        isScreenReaderFocusable = true
        vestir()
    }

    override fun vestir() {
        letra.vestir(context, Parte.TITULOS, 28f, fuerte = true)
        letra.textSize = context.dp(44f)
        invalidate()
    }

    fun poner(nuevas: String) {
        if (nuevas == cifras) return
        cifras = nuevas
        // Separadas: juntas se leerían como miles.
        contentDescription = nuevas.toList().joinToString(", ")
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        // Cuatro de 72 y sus tres huecos; donde no caben, más estrechas.
        setMeasuredDimension(resolveSize(context.dp(4 * 72 + 3 * HUECO), widthMeasureSpec), context.dp(96))
    }

    override fun onDraw(canvas: Canvas) {
        val hueco = context.dp(HUECO.toFloat())
        val ancho = (width - 3 * hueco) / 4
        val radio = context.dp(16f)
        val medio = context.dp(0.5f)
        pintura.strokeWidth = context.dp(1f)
        for ((i, cifra) in cifras.withIndex()) {
            val x = i * (ancho + hueco)
            pintura.style = Paint.Style.FILL
            pintura.color = 0xFF141414.toInt()
            canvas.drawRoundRect(x, 0f, x + ancho, height.toFloat(), radio, radio, pintura)
            pintura.style = Paint.Style.STROKE
            pintura.color = 0xFF2C2C2C.toInt()
            canvas.drawRoundRect(x + medio, medio, x + ancho - medio, height - medio, radio - medio, radio - medio, pintura)
            canvas.drawText(cifra.toString(), x + ancho / 2, (height - letra.ascent() - letra.descent()) / 2, letra)
        }
    }

    private companion object {
        const val HUECO = 12
    }
}

/** De la PC a las casillas. */
private class Punteado(context: Context) : View(context) {
    private val trazo = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dp(1.5f)
        color = NARANJA_CLARO
        pathEffect = DashPathEffect(floatArrayOf(context.dp(1f), context.dp(7f)), 0f)
    }

    override fun onDraw(canvas: Canvas) = canvas.drawLine(width / 2f, 0f, width / 2f, height.toFloat(), trazo)
}

/** No se pudo emparejar: la causa y volver a leer el código. */
@SuppressLint("ViewConstructor")
class HojaNoEntro(context: Context, que: NoEntro, alLeer: () -> Unit, alCerrar: () -> Unit) :
    HojaMovil(context, 0x1A1A1A, 24, alCerrar) {
    init {
        val (titulo, nota) = que.dicho()
        val lado = context.dp(16)
        nombrar(tx("Cerrar", "Close"), titulo)
        val arriba = context.texto(18f, grueso = true).apply {
            text = titulo
            setPadding(lado, context.dp(4), lado, 0)
        }
        cabeza.addView(arriba, MATCH_PARENT, WRAP_CONTENT)
        val pagina = Vista(deLista = true)
        pagina.dentro.setPadding(lado, 0, lado, lado)
        pasar(pagina, 0)
        val pie = context.columna().apply {
            setPadding(context.dp(4), 0, context.dp(4), context.dp(4))
            addView(context.botonPrincipal(tx("Leer código QR", "Scan QR code"), alLeer), MATCH_PARENT, WRAP_CONTENT)
        }
        pagina.poner(listOf(context.nota(nota).debajo(12)), pie)
    }
}
