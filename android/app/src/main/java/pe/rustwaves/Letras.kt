package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Paint
import android.graphics.Typeface
import android.text.SpannableString
import android.text.Spanned
import android.text.style.AbsoluteSizeSpan
import android.text.style.TypefaceSpan
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import kotlin.math.roundToInt

/** Lo que se lee, según para qué está, con su tamaño y su grosor de fábrica. */
enum class Parte(val base: Int, val peso: Int) {
    /** El nombre de la pantalla y lo que está pasando. */
    TITULOS(18, 600),

    /** El nombre de una ficha o de un grupo. */
    SUBTITULOS(14, 600),

    /** Opciones, botones y filas. */
    TEXTO(14, 400),

    /** Lo que explica, en gris. */
    NOTAS(13, 400),

    /** Direcciones y versiones. */
    CODIGOS(14, 400),
}

/** Una letra, con los grosores que de verdad tiene. `propia`: la abrió la persona. */
data class Fuente(val nombre: String, val pesos: List<Int>, val propia: Boolean = true) {
    fun tipo(peso: Int): Typeface = when {
        propia -> TusFuentes.tipo(nombre, peso) ?: Typeface.DEFAULT
        this == SERIFA -> Typeface.SERIF
        this == FIJA -> Typeface.MONOSPACE
        else -> Typeface.DEFAULT
    }

    /** El más parecido de los que tiene, mejor de más que de menos. */
    fun peso(pedido: Int) = pesos.firstOrNull { it >= pedido } ?: pesos.last()

    fun escribir() = if (propia) "=$nombre" else nombre

    companion object {
        /** Las que trae todo Android. */
        val CELULAR = Fuente("CELULAR", listOf(400, 600, 700), propia = false)
        val SERIFA = Fuente("SERIFA", listOf(400, 700), propia = false)
        val FIJA = Fuente("FIJA", listOf(400), propia = false)

        fun leer(dicho: String) =
            if (dicho.startsWith("=")) TusFuentes.llamada(dicho.drop(1)) else listOf(CELULAR, SERIFA, FIJA).find { it.nombre == dicho }
    }
}

/** Lo que la persona cambió en una parte; lo demás sigue al estilo. */
data class Cambio(val fuente: Fuente? = null, val mas: Int = 0, val peso: Int? = null, val cursiva: Boolean = false)

/**
 * Con qué letra se escribe en este celular. `serifa`: el estilo del que parten los cambios. `enSuLugar`: si es
 * con serifa el que se usa mientras la personalizada espera guardada.
 */
data class Letras(
    private val serifa: Boolean = false,
    private val partes: Map<Parte, Cambio> = emptyMap(),
    private val enSuLugar: Boolean? = null,
) {
    /** Si hay una personalizada, aunque ahora se escriba con otra. */
    val cambiada get() = partes.isNotEmpty()

    /** Cuál se usa, en el orden en que se ofrecen: la del equipo, con serifa o la personalizada. */
    val elegida get() = if (cambiada && enSuLugar == null) 2 else if (enSuLugar ?: serifa) 1 else 0

    /** Los cambios por partes no se pierden: esperan guardados. */
    fun conEstilo(serifa: Boolean) = if (cambiada) copy(enSuLugar = serifa) else Letras(serifa)

    /** La personalizada, puesta. Cambiarle una parte también la pone. */
    fun tuya() = copy(enSuLugar = null)

    /** Sin los cambios por partes. El estilo puesto sigue; si no, vuelve el suyo. */
    fun deFabrica() = Letras(enSuLugar ?: serifa)

    /** Con la que se escribe. */
    val enUso: Letras = if (enSuLugar == null) this else Letras(enSuLugar)

    /** Si alguna parte lleva otra fuente que la de su estilo. */
    fun cambiaLaFuente(parte: Parte) = fuente(parte) != suya(parte)

    /** La que toca sin cambios. */
    private fun suya(parte: Parte) = when {
        parte == Parte.CODIGOS -> Fuente.FIJA
        serifa && parte == Parte.TITULOS -> Fuente.SERIFA
        else -> Fuente.CELULAR
    }

    private fun cambio(parte: Parte) = partes[parte] ?: Cambio()

    /** Sin ninguna parte cambiada ya no hay personalizada que guardar. */
    private fun con(parte: Parte, cambio: Cambio): Letras {
        val quedan = if (cambio == Cambio()) partes - parte else partes + (parte to cambio)
        return if (quedan.isEmpty()) deFabrica() else copy(partes = quedan)
    }

    fun fuente(parte: Parte) = cambio(parte).fuente ?: suya(parte)

    fun mas(parte: Parte) = cambio(parte).mas

    fun peso(parte: Parte) = fuente(parte).peso(cambio(parte).peso ?: parte.peso)

    fun cursiva(parte: Parte) = cambio(parte).cursiva

    /** Con otra fuente, su grosor vuelve al de fábrica. */
    fun conFuente(parte: Parte, fuente: Fuente) =
        con(parte, cambio(parte).copy(fuente = fuente.takeIf { it != suya(parte) }, peso = null))

    /** Lo escrito con esa fuente vuelve a la que tocaba. */
    fun sin(fuente: Fuente) = partes.keys.filter { fuente(it) == fuente }.fold(this) { letras, parte ->
        letras.conFuente(parte, letras.suya(parte))
    }

    fun conMas(parte: Parte, mas: Int) = con(parte, cambio(parte).copy(mas = mas))

    fun conPeso(parte: Parte, peso: Int) =
        con(parte, cambio(parte).copy(peso = peso.takeIf { it != fuente(parte).peso(parte.peso) }))

    fun conCursiva(parte: Parte, cursiva: Boolean) = con(parte, cambio(parte).copy(cursiva = cursiva))

    /** `fuerte`: lo elegido y los botones, en negrita. */
    fun tipo(parte: Parte, fuerte: Boolean = false): Typeface {
        val fuente = fuente(parte)
        val peso = if (fuerte) fuente.peso(maxOf(600, peso(parte))) else peso(parte)
        return Typeface.create(fuente.tipo(peso), peso, cursiva(parte))
    }

    fun escribir() = (listOf(if (serifa) "serifa" else "") + partes.map { (parte, c) ->
        "${parte.name},${c.fuente?.escribir().orEmpty()},${c.mas},${c.peso ?: ""},${if (c.cursiva) "cursiva" else ""}"
    } + listOfNotNull(enSuLugar?.let { "$EN_SU_LUGAR,${if (it) "serifa" else ""}" })).joinToString(";")

    companion object {
        /** Lo que puede subir o bajar una parte. */
        val PASOS = -1..2
        private const val EN_SU_LUGAR = "EN_SU_LUGAR"

        /** Lo que no se entiende no cambia nada. */
        fun leer(dicho: String): Letras {
            val trozos = dicho.split(';')
            return trozos.drop(1).fold(Letras(serifa = trozos[0] == "serifa")) { letras, trozo ->
                val campos = trozo.split(',')
                // Va después de las partes: sin ninguna no hay qué guardar.
                if (campos[0] == EN_SU_LUGAR && letras.cambiada) return@fold letras.conEstilo(campos.getOrNull(1) == "serifa")
                val parte = Parte.entries.find { it.name == campos[0] }
                if (parte == null || campos.size != 5) return@fold letras
                letras.con(
                    parte,
                    Cambio(
                        Fuente.leer(campos[1]),
                        campos[2].toIntOrNull()?.takeIf { it in PASOS } ?: 0,
                        campos[3].toIntOrNull()?.takeIf { it in 100..900 },
                        campos[4] == "cursiva",
                    ),
                )
            }
        }

        /** Los siete tamaños. */
        fun escala(tamano: Float) = when {
            tamano < 12f -> 12f
            tamano <= 12.5f -> 13f
            tamano <= 14f -> 14f
            tamano <= 16f -> 16f
            tamano <= 18f -> 18f
            tamano <= 20f -> 20f
            else -> 28f
        }
    }
}

/** Lo que se escribe con las letras elegidas y sabe cambiarlas en su sitio. */
interface Escrito {
    fun vestir()
}

/** Cambia la letra de todo lo que hay dentro. */
fun View.revestir() {
    (this as? Escrito)?.vestir()
    if (this is ViewGroup) for (i in 0 until childCount) getChildAt(i).revestir()
}

/** Un texto. Con `crece` en falso no lo agranda «Por partes»: su lugar es fijo. */
@SuppressLint("ViewConstructor", "AppCompatCustomView")
class Rotulo(
    context: Context,
    private val tamano: Float,
    private val parte: Parte,
    private var fuerte: Boolean,
    private val crece: Boolean,
) : TextView(context), Escrito {
    private var tope = Float.MAX_VALUE

    /** Con qué letra se escribe siempre, sin mirar la elegida. */
    var suya: Typeface? = null
        set(valor) {
            field = valor
            vestir()
        }

    /** Como quedaría con la personalizada, aunque ahora se escriba con otra. */
    var muestra = false
        set(valor) {
            field = valor
            vestir()
        }

    init {
        includeFontPadding = false
        vestir()
    }

    override fun vestir() {
        val letras = if (muestra) Ajustes.letras else Ajustes.letras.enUso
        typeface = suya ?: letras.tipo(parte, fuerte)
        textSize = Letras.escala(tamano) + if (crece) letras.mas(parte) else 0
        setTextSize(TypedValue.COMPLEX_UNIT_PX, minOf(textSize, tope))
    }

    /** Crece con la letra del celular, pero no pasa de `tope` dp: su lugar es fijo. */
    fun hasta(tope: Float) {
        this.tope = context.dp(tope)
        vestir()
    }

    fun engrosar(si: Boolean) {
        fuerte = si
        vestir()
    }
}

/** La letra con que se dibuja a mano. */
fun Paint.vestir(context: Context, parte: Parte, tamano: Float, fuerte: Boolean = false) {
    typeface = Ajustes.letras.enUso.tipo(parte, fuerte)
    textSize = TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_SP, Letras.escala(tamano), context.resources.displayMetrics,
    )
}

/** Una dirección o una versión, con su letra, dentro de otro texto. */
fun Context.codigo(dicho: String, resto: String = "", antes: String = "") = SpannableString(antes + dicho + resto).apply {
    val (desde, hasta) = antes.length to antes.length + dicho.length
    val letras = Ajustes.letras.enUso
    val suyo = (Parte.CODIGOS.base + letras.mas(Parte.CODIGOS)).toFloat()
    val pixeles = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, suyo, resources.displayMetrics).roundToInt()
    setSpan(TypefaceSpan(letras.tipo(Parte.CODIGOS)), desde, hasta, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    setSpan(AbsoluteSizeSpan(pixeles), desde, hasta, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
}
