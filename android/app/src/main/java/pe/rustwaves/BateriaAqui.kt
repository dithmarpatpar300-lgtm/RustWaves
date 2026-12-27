package pe.rustwaves

import android.content.Context
import android.text.SpannableStringBuilder
import android.text.Spanned

/** Una de las baterías que ve la PC: la de este celular o la de un aparato unido a él. */
data class BateriaAqui(
    /** Qué es, como lo espera [Nativo.avisarBaterias]. */
    val clase: Int,
    val nombre: String,
    /** `null`, está conectado pero no la dice. */
    val bateria: Bateria?,
    /** Los minutos hasta llenarse; 0, no se sabe. */
    val falta: Int = 0,
    /** [falta] es una cuenta nuestra y no de Android. */
    val estimada: Boolean = false,
    /** La del estuche de unos audífonos; `null`, no se sabe. */
    val estuche: Bateria? = null,
    /** Hace cuántos minutos se supo. */
    val hace: Int = 0,
) {
    val dibujo
        get() = when (clase) {
            CELULAR -> R.drawable.ic_celular
            AUDIFONOS -> R.drawable.ic_audifonos
            MOUSE -> R.drawable.ic_raton
            TECLADO -> R.drawable.ic_teclado
            MANDO -> R.drawable.ic_juego
            RELOJ -> R.drawable.ic_reloj
            else -> R.drawable.ic_bluetooth
        }

    /** Los ocho números de [Nativo.avisarBaterias]. */
    fun numeros() = intArrayOf(
        clase,
        bateria?.carga ?: -1,
        if (bateria?.cargando == true) 1 else 0,
        falta,
        if (estimada) 1 else 0,
        estuche?.carga ?: -1,
        if (estuche?.cargando == true) 1 else 0,
        hace,
    )

    /** Lo primero que valga la pena decir, en el mismo orden que la PC; `null`, nada. */
    fun nota(context: Context): CharSequence? = when {
        bateria == null -> tx("No la informa.", "It doesn't report it.")
        // Lleno ya no carga, aunque siga en el cargador.
        bateria.cargando && bateria.carga < 100 -> if (falta > 0) faltan() else tx("Cargando", "Charging")
        hace >= 24 * 60 -> tx("Hace ${hace / (24 * 60)} d", "${hace / (24 * 60)} d ago")
        hace >= 60 -> tx("Hace ${hace / 60} h", "${hace / 60} h ago")
        estuche != null -> deEstuche(context, estuche)
        else -> null
    }

    /** Lo estimado se dice en minutos hasta las dos horas: «unos» no va con una sola. */
    private fun faltan(): String {
        val enHoras = listOfNotNull("${falta / 60} h".takeIf { falta >= 60 }, "${falta % 60} min".takeIf { falta % 60 > 0 }).joinToString(" ")
        return when {
            estimada && falta < 120 -> tx("Faltan unos $falta min", "About $falta min left")
            estimada -> tx("Faltan unas $enHoras", "About $enHoras left")
            falta == 1 || falta == 60 -> tx("Falta $enHoras", "$enHoras left")
            else -> tx("Faltan $enHoras", "$enHoras left")
        }
    }

    private fun deEstuche(context: Context, suyo: Bateria): CharSequence {
        val dicho = SpannableStringBuilder(tx("Estuche ${suyo.carga} %", "Case ${suyo.carga} %"))
        if (!suyo.cargando) return dicho
        // El último blanco es el sitio del rayo.
        dicho.append("  ")
        val rayo = requireNotNull(context.getDrawable(R.drawable.ic_rayo))
        rayo.setBounds(0, 0, rayo.intrinsicWidth, rayo.intrinsicHeight)
        dicho.setSpan(DibujoEnTexto(rayo), dicho.length - 1, dicho.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        return dicho
    }

    /** Para el lector de pantalla, que no ve ni la pila ni el rayo. */
    fun dicha(nombre: String, nota: CharSequence?) = listOfNotNull(
        nombre,
        bateria?.let { "${it.carga} %" },
        nota?.trim(),
        tx("cargando", "charging").takeIf { hace < 60 && bateria?.cargando != true && estuche?.cargando == true },
    ).joinToString(", ")

    companion object {
        const val CELULAR = 0
        const val AUDIFONOS = 1
        const val MOUSE = 2
        const val TECLADO = 3
        const val MANDO = 4
        const val LAPIZ = 5
        const val RELOJ = 6
        const val OTRO = 255
    }
}
