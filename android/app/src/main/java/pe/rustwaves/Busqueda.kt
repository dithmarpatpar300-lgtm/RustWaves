package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.LinearLayout.LayoutParams
import android.widget.ScrollView

/** El botón grande de lo que toca hacer ahora; el de al lado, `suave`, en gris. Mide 56 dp de alto. */
fun Context.pildora(suave: Boolean = false, alTocar: () -> Unit = {}) =
    texto(15f, 0, grueso = true, parte = Parte.TEXTO, crece = false).apply {
        gravity = Gravity.CENTER
        isSingleLine = true
        // Con la letra al doble aún cabe en su alto y en el ancho de la pantalla.
        hasta(24f)
        setPadding(dp(28), 0, dp(28), 0)
        tono(suave)
        // Ningún toque vale con otra app dibujada encima.
        filterTouchesWhenObscured = true
        setOnClickListener { alTocar() }
    }

fun Rotulo.tono(suave: Boolean) {
    setTextColor(if (suave) 0xFFFFFFFF.toInt() else 0xFF000000.toInt())
    background = if (suave) context.fondo(0xFF1C1C1C.toInt(), 28f, 0xFF3A3A3A.toInt()) else context.fondo(VOZ, 28f)
}

/** La PC no contestó: qué mirar, buscar otra vez o leer el código. En pantallas bajas se desplaza. */
@SuppressLint("ViewConstructor")
class NoContesta(context: Context, alBuscar: () -> Unit, alLeer: () -> Unit) : ScrollView(context) {
    private val quien = context.texto(12f, SUAVE).apply { gravity = Gravity.CENTER }
    private val pasos = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        background = context.fondo(0xFF141414.toInt(), 20f, 0xFF2C2C2C.toInt())
        setPadding(context.dp(16), context.dp(8), context.dp(16), context.dp(8))
    }
    private val buscar = context.pildora(alTocar = alBuscar)
    private val leer = context.pildora(suave = true, alTocar = alLeer)
    private var ingles: Boolean? = null

    init {
        isVerticalScrollBarEnabled = false
        val nodo = ImageView(context).apply {
            setImageResource(R.drawable.ic_pc)
            scaleType = ImageView.ScaleType.CENTER
            setColorFilter(0xFF777777.toInt())
            background = context.fondo(0xFF101010.toInt(), 20f, 0xFF333333.toInt(), 1.5f)
        }
        fun abajo(ancho: Int, alto: Int, margen: Int) = LayoutParams(ancho, alto).apply { topMargin = context.dp(margen) }
        val todo = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(context.dp(20), 0, context.dp(20), 0)
            addView(quien, MATCH_PARENT, WRAP_CONTENT)
            addView(nodo, abajo(context.dp(72), context.dp(72), 8))
            addView(pasos, abajo(MATCH_PARENT, WRAP_CONTENT, 32))
            addView(buscar, abajo(WRAP_CONTENT, context.dp(56), 40))
            addView(leer, abajo(WRAP_CONTENT, context.dp(56), 12))
        }
        addView(todo, MATCH_PARENT, WRAP_CONTENT)
    }

    fun pintar() {
        if (ingles == Ajustes.ingles) return
        ingles = Ajustes.ingles
        quien.text = tx("Tu PC", "Your PC")
        buscar.text = tx("Buscar otra vez", "Search again")
        leer.text = tx("Leer código QR", "Scan QR code")
        pasos.removeAllViews()
        val dichos = listOf(
            tx("Enciende la PC", "Turn the PC on") to tx("Con RustWaves abierto.", "With RustWaves open."),
            tx("El mismo wifi", "The same Wi-Fi") to tx("Los dos en la misma red.", "Both on the same network."),
            tx("Sin VPN", "No VPN") to tx("Apágala en los dos.", "Turn it off on both."),
        )
        for ((i, dicho) in dichos.withIndex()) {
            if (i > 0) pasos.addView(View(context).apply { setBackgroundColor(0xFF232323.toInt()) }, MATCH_PARENT, context.dp(1))
            val paso = context.paso(i + 1, dicho.first, dicho.second, 15f, 13f, SUAVE, aro = 0xFF5A5A5A.toInt())
            paso.setPadding(0, context.dp(12), 0, context.dp(12))
            pasos.addView(paso, MATCH_PARENT, WRAP_CONTENT)
        }
    }
}

/** Por qué se había ido la PC. Entra sola, y se va sola o al tocarla. */
@SuppressLint("ViewConstructor")
class TarjetaMotivo(context: Context, alTocar: () -> Unit) : LinearLayout(context) {
    private val dibujo = ImageView(context).apply {
        scaleType = ImageView.ScaleType.CENTER_INSIDE
        val aire = context.dp(10)
        setPadding(aire, aire, aire, aire)
        setColorFilter(0xFF3DDC84.toInt())
        background = context.fondo(0xFF0F2417.toInt(), 12f)
    }
    private val titulo = context.texto(15f, grueso = true)
    private val nota = context.texto(13f, SUAVE)

    /** El que se enseña; `null`, ninguno. */
    private var puesto: Motivo? = null

    init {
        gravity = Gravity.CENTER_VERTICAL
        background = context.fondo(0xFF141414.toInt(), 20f, 0xFF2C2C2C.toInt())
        val aire = context.dp(16)
        setPadding(aire, aire, aire, aire)
        val textos = LinearLayout(context).apply {
            orientation = VERTICAL
            addView(titulo, MATCH_PARENT, WRAP_CONTENT)
            addView(nota, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(2) })
        }
        addView(dibujo, context.dp(40), context.dp(40))
        addView(textos, LayoutParams(0, WRAP_CONTENT, 1f).apply { setMargins(context.dp(12), 0, context.dp(12), 0) })
        addView(context.icono(R.drawable.ic_cerrar, 16, 0xFF8A8A8A.toInt()))
        visibility = GONE
        accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
        setOnClickListener { alTocar() }
    }

    /** `espera`: lo que tardan los hilos en dibujarse. Sin animaciones en Android, todo es de golpe. */
    fun mirar(motivo: Motivo?, espera: Long) {
        if (motivo != null) escribir(motivo)
        if (motivo === puesto) return
        puesto = motivo
        animate().cancel()
        if (motivo == null) {
            animate().alpha(0f).setStartDelay(0).setDuration(200).withEndAction { visibility = GONE }
            return
        }
        visibility = VISIBLE
        alpha = 0f
        translationY = context.dp(12f)
        animate().alpha(1f).translationY(0f).setStartDelay(espera).setDuration(250)
    }

    /** Lo que mide a ese ancho, en píxeles. Si pasa de `alto`, con la letra más chica, hasta que quepa. */
    fun caber(ancho: Int, alto: Int): Int {
        val letras = listOf(titulo, nota)
        letras.forEach { it.vestir() }
        fun medir() = measure(MeasureSpec.makeMeasureSpec(ancho, MeasureSpec.EXACTLY), MeasureSpec.UNSPECIFIED)
        medir()
        while (measuredHeight > alto && nota.textSize > context.dp(MINIMA)) {
            for (letra in letras) letra.setTextSize(TypedValue.COMPLEX_UNIT_PX, letra.textSize - 1)
            medir()
        }
        return measuredHeight
    }

    private fun escribir(motivo: Motivo) {
        val (que, detalle) = motivo.textos()
        if (titulo.text.toString() == que && nota.text.toString() == detalle) return
        dibujo.setImageResource(motivo.dibujo)
        titulo.text = que
        nota.text = detalle
        nota.visibility = if (detalle.isEmpty()) GONE else VISIBLE
        contentDescription = listOf("$que.", detalle, tx("Toca para quitarlo.", "Tap to dismiss."))
            .filter { it.isNotEmpty() }.joinToString(" ")
    }

    private companion object {
        /** La letra más chica de la nota, en dp. */
        const val MINIMA = 10f
    }
}
