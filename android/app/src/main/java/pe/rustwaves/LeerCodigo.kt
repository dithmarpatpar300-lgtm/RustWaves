package pe.rustwaves

import pe.rustwaves.AvisoTraspaso.Codigo

// Qué se hace con lo leído de un código, sin Android para poder probarlo solo. Nada de `data`: ni lo leído ni el nombre de
// una red deben salir en ningún registro.

enum class ClaseCodigo {
    Qr,
    Barras,
    ;

    fun dicho() = when (this) {
        Qr -> tx("Código QR", "QR code")
        Barras -> tx("Código de barras", "Barcode")
    }
}

/** De dónde salió un texto. `wifi`: el nombre limpio de la red si es su clave, vacío si no lo dice; `null`, no es de un wifi. */
class Leido(val clase: ClaseCodigo, val wifi: String? = null)

/** Lo que el lector entendió de un código de wifi. */
class RedLeida(val nombre: String?, val clave: String?)

object LeerCodigo {
    /** La invitación de una PC, de esta versión o de otra. No se mira si vale: ninguna se enseña ni se envía. */
    private val INVITACION = Regex("^rustwaves[0-9]", RegexOption.IGNORE_CASE)

    /** Los de verificación en dos pasos llevan su clave dentro. */
    private val DOS_PASOS = listOf("otpauth:", "otpauth-migration:")

    /** `crudo`, el texto entero del código; `wifi`, si es de uno. Un [PorEnviar.Texto] con su `leido`, o un [PorEnviar.Dicho]. */
    fun de(crudo: String?, clase: ClaseCodigo, wifi: RedLeida?): PorEnviar {
        val inicio = crudo.orEmpty().dropWhile { it.isWhitespace() || it.isISOControl() }
        return when {
            crudo == null || inicio.isEmpty() -> PorEnviar.Dicho(Codigo.SinTexto)
            INVITACION.containsMatchIn(inicio) -> PorEnviar.Dicho(Codigo.DeEmparejar)
            // Solo la clave: ni la red ni el código entero van a la PC.
            wifi != null && !wifi.clave.isNullOrEmpty() -> tapado(wifi.clave, Leido(clase, ReglasTraspaso.red(wifi.nombre)))
            wifi != null || inicio.startsWith("wifi:", ignoreCase = true) -> PorEnviar.Dicho(Codigo.SinClave)
            DOS_PASOS.any { inicio.startsWith(it, ignoreCase = true) } -> tapado(crudo, Leido(clase))
            else -> PorEnviar.Texto(crudo, leido = Leido(clase))
        }
    }

    /** Si no cabe como texto no va a salir: se dice ya, sin preguntar antes si se envía. */
    private fun tapado(que: String, leido: Leido) = if (que.codePointCount(0, que.length) <= Traspaso.MAS_LETRAS) {
        PorEnviar.Texto(que, privado = true, leido = leido)
    } else {
        PorEnviar.Dicho(AvisoTraspaso.NoSalio(NoSalio.ClaveLarga))
    }
}
