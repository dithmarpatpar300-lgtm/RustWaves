package pe.rustwaves

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import kotlin.concurrent.thread

/** Un archivo por enviar. `nombre` ya viene limpio y `bytes` es lo que dice la app que lo entrega. */
class Pieza(val uri: Uri, val nombre: String, val bytes: Long)

/** Cómo quedó lo elegido o lo compartido. */
sealed interface Armado {
    /** `sinLeer`, los nombres de lo que se quedó fuera: «No se pudo leer X». */
    class Listo(val lote: Lote, val sinLeer: List<String>) : Armado

    /** No se pudo leer ninguno. */
    class NoSeLeyo(val nombres: List<String>) : Armado

    class NoCabe(val porQue: Tope) : Armado
}

/** Lo que va en un envío. */
class Lote(val piezas: List<Pieza>) {
    companion object {
        private val pantalla = Handler(Looper.getMainLooper())

        /**
         * Mira nombre y tamaño de cada uno y lo dice en el hilo de la pantalla. Va aparte porque contesta otra app, que
         * puede tardar o no volver.
         */
        fun armar(context: Context, uris: List<Uri>, alAcabar: (Armado) -> Unit) {
            val app = context.applicationContext
            thread(name = "lote") {
                val armado = mirar(app, uris)
                pantalla.post { alAcabar(armado) }
            }
        }

        private fun mirar(app: Context, uris: List<Uri>): Armado {
            // Antes de preguntar por cada uno: otra app puede mandar miles.
            if (uris.size > ReglasTraspaso.MAS_ARCHIVOS) return Armado.NoCabe(Tope.Demasiados)
            val piezas = mutableListOf<Pieza>()
            val sinLeer = mutableListOf<String>()
            for (uri in uris) {
                val (nombre, bytes) = preguntar(app, uri)
                val limpio = ReglasTraspaso.limpio(nombre.orEmpty())
                // Sin tamaño no se sabe si cabe ni cuánto falta.
                if (bytes == null || bytes < 0) sinLeer += limpio else piezas += Pieza(uri, limpio.ifEmpty { tx("Archivo", "File") }, bytes)
            }
            if (piezas.isEmpty()) return Armado.NoSeLeyo(sinLeer)
            val tope = ReglasTraspaso.tope(piezas.map { it.bytes })
            return if (tope != null) Armado.NoCabe(tope) else Armado.Listo(Lote(piezas), sinLeer)
        }

        /** Nombre y tamaño, lo que se sepa. A una dirección que no es de otra app ni se le pregunta. */
        private fun preguntar(app: Context, uri: Uri): Pair<String?, Long?> {
            if (uri.scheme != ContentResolver.SCHEME_CONTENT || ReglasTraspaso.esPropia(uri.authority, app.packageName)) {
                return null to null
            }
            return try {
                val pido = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
                app.contentResolver.query(uri, pido, null, null, null)?.use { fila ->
                    if (!fila.moveToFirst()) return null to null
                    val nombre = fila.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val tamano = fila.getColumnIndex(OpenableColumns.SIZE)
                    (if (nombre < 0) null else fila.getString(nombre)) to
                        (if (tamano < 0 || fila.isNull(tamano)) null else fila.getLong(tamano))
                } ?: (null to null)
            } catch (_: Exception) {
                // Quien lo entrega es otra app: puede fallar de cualquier forma.
                null to null
            }
        }
    }
}
