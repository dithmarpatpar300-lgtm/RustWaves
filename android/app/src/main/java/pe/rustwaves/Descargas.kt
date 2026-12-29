package pe.rustwaves

import android.annotation.SuppressLint
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.provider.MediaStore.MediaColumns
import android.webkit.MimeTypeMap
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Lo que se recibe, en Descargas › RustWaves. Mientras se escribe, las demás apps no lo ven. Toca el disco: se usa desde el
 * hilo del envío, nunca desde el de la pantalla.
 */
class Descargas(context: Context) {
    private val app = context.applicationContext
    private val archivos = app.contentResolver
    private val datos = app.getSharedPreferences("descargas", Context.MODE_PRIVATE)

    /** Un archivo vacío y oculto. `nombre` viene limpio de Rust. `null` si Android no lo dejó crear. */
    fun crear(nombre: String): Uri? {
        val uri = insertar(nombre) ?: insertar(ReglasTraspaso.conHora(nombre, hora())) ?: return null
        synchronized(vivas) {
            vivas += uri.toString()
            apuntar(apuntadas() + uri.toString())
        }
        return uri
    }

    /** El descriptor para escribir, que pasa a ser de quien lo recibe: aquí ya no se cierra. */
    fun abrir(uri: Uri): Int? = try {
        archivos.openFileDescriptor(uri, "w")?.detachFd()
    } catch (_: IOException) {
        null
    } catch (_: RuntimeException) {
        null
    }

    /**
     * Lo deja a la vista y dice cómo se llama de verdad, que Android puede numerarlo. `null` si no quedó: hay que
     * [descartar].
     */
    fun terminar(uri: Uri): String? {
        val nombre = nombre(uri) ?: return null
        val otro = ReglasTraspaso.conHora(nombre, hora())
        val puesto = when {
            mostrar(uri, null) -> nombre
            mostrar(uri, otro) -> otro
            else -> return null
        }
        olvidar(uri)
        return nombre(uri) ?: puesto
    }

    /** Borra lo que quedó a medias. Uno ya terminado no se toca. */
    fun descartar(uri: Uri) {
        try {
            archivos.delete(uri, "${MediaColumns.IS_PENDING}=1", null)
            olvidar(uri)
        } catch (_: RuntimeException) {
            // Sigue apuntada: se vuelve a intentar al abrir la app.
        }
    }

    /** Al abrir la app: borra lo que dejó a medias otra vez que la cerraron. Lo que se recibe ahora se respeta. */
    fun limpiar() {
        val restos = synchronized(vivas) { apuntadas() - vivas }
        restos.forEach { descartar(Uri.parse(it)) }
    }

    /** Lo que falta para que entren esos bytes y todavía quede sitio en el celular; 0 si caben. */
    fun falta(bytes: Long): Long {
        // Es del mismo disco que Descargas; sin él, Android da `null`.
        val libre = app.getExternalFilesDir(null)?.usableSpace ?: 0
        return ReglasTraspaso.falta(libre, bytes)
    }

    private fun insertar(nombre: String): Uri? = try {
        // El tipo, por el final del nombre: si no cuadran, Android añade otro final.
        val tipo = ReglasTraspaso.finalDe(nombre)?.let(MimeTypeMap.getSingleton()::getMimeTypeFromExtension)
        val fila = ContentValues().apply {
            put(MediaColumns.DISPLAY_NAME, nombre)
            put(MediaColumns.MIME_TYPE, tipo ?: "application/octet-stream")
            put(MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/RustWaves")
            put(MediaColumns.IS_PENDING, 1)
        }
        archivos.insert(MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY), fila)
    } catch (_: RuntimeException) {
        // Entre otras cosas, cuando ya hay demasiados con ese nombre.
        null
    }

    private fun mostrar(uri: Uri, nombre: String?): Boolean = try {
        val fila = ContentValues().apply {
            put(MediaColumns.IS_PENDING, 0)
            if (nombre != null) put(MediaColumns.DISPLAY_NAME, nombre)
        }
        archivos.update(uri, fila, null, null) == 1
    } catch (_: RuntimeException) {
        false
    }

    private fun nombre(uri: Uri): String? = try {
        archivos.query(uri, arrayOf(MediaColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
    } catch (_: RuntimeException) {
        null
    }

    private fun hora() = SimpleDateFormat("HH.mm.ss", Locale.ROOT).format(Date())

    private fun olvidar(uri: Uri) = synchronized(vivas) {
        vivas -= uri.toString()
        apuntar(apuntadas() - uri.toString())
    }

    private fun apuntadas(): Set<String> = datos.getStringSet(PENDIENTES, null)?.toSet().orEmpty()

    /** Con `commit`, para que esté escrito aunque cierren la app enseguida. */
    @SuppressLint("ApplySharedPref")
    private fun apuntar(cuales: Set<String>) {
        datos.edit().putStringSet(PENDIENTES, cuales).commit()
    }

    private companion object {
        const val PENDIENTES = "pendientes"

        /** Las que abrió esta vez la app. Es también el cerrojo de lo apuntado. */
        val vivas = mutableSetOf<String>()
    }
}
