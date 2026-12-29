package pe.rustwaves

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle

/** Lo copiado. `privado` si la app de donde salió dijo que es una clave: muchas no lo dicen. */
class Copiado(val texto: String, val privado: Boolean) {
    companion object {
        /** El nombre vale en todas las versiones; la constante de Android es de la 13. */
        private const val PRIVADO = "android.content.extra.IS_SENSITIVE"

        /** Si hay algún texto, sin leerlo: Android avisa a la persona cuando se lee. */
        fun hay(context: Context) = portapapeles(context).primaryClipDescription?.hasMimeType("text/*") == true

        /** Solo al tocar «Lo copiado». `null` si no hay texto. */
        fun leer(context: Context): Copiado? {
            val copiado = portapapeles(context).primaryClip ?: return null
            // Solo su texto: a la dirección de un archivo copiado no se le pregunta nada.
            val texto = (0 until copiado.itemCount).firstNotNullOfOrNull { i ->
                copiado.getItemAt(i).text?.toString()?.ifEmpty { null }
            }
            return texto?.let { Copiado(it, esPrivado(copiado.description)) }
        }

        fun copiar(context: Context, texto: String, privado: Boolean) {
            val copia = ClipData.newPlainText("RustWaves", texto)
            if (privado) copia.description.extras = PersistableBundle().apply { putBoolean(PRIVADO, true) }
            portapapeles(context).setPrimaryClip(copia)
        }

        private fun esPrivado(que: ClipDescription) = try {
            que.extras?.getBoolean(PRIVADO) == true
        } catch (_: RuntimeException) {
            // Lo puso otra app y no se puede leer: mejor taparlo.
            true
        }

        private fun portapapeles(context: Context) = context.getSystemService(ClipboardManager::class.java)
    }
}
