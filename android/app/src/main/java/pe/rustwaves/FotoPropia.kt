package pe.rustwaves

import android.content.ContentProvider
import android.content.ContentResolver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.FileNotFoundException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Presta a la cámara un único archivo, de nombre fijo, para que deje la foto. No sirve ningún otro, y solo entra quien
 * recibió el permiso al abrir la cámara.
 */
class FotoPropia : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val app = context
        if (app == null || uri.path != RUTA) throw FileNotFoundException()
        return ParcelFileDescriptor.open(archivo(app), ParcelFileDescriptor.parseMode(mode))
    }

    override fun getType(uri: Uri) = "image/jpeg"

    override fun query(uri: Uri, cuales: Array<out String>?, donde: String?, con: Array<out String>?, orden: String?): Cursor? = null

    override fun insert(uri: Uri, valores: ContentValues?): Uri? = null

    override fun delete(uri: Uri, donde: String?, con: Array<out String>?) = 0

    override fun update(uri: Uri, valores: ContentValues?, donde: String?, con: Array<out String>?) = 0

    companion object {
        private const val RUTA = "/foto"

        /**
         * Dónde tiene que escribir la cámara, sin la foto de antes. Va en `EXTRA_OUTPUT` y en `clipData`, con los permisos
         * de leer y escribir puestos a mano.
         */
        fun preparar(context: Context): Uri {
            borrar(context)
            return direccion(context)
        }

        /** La foto recién tomada; `null` si la cámara no dejó nada. Desde aquí la cámara ya no la puede cambiar. */
        fun pieza(context: Context): Pieza? {
            cerrar(context)
            val bytes = archivo(context).length()
            if (bytes == 0L) return null
            val cuando = SimpleDateFormat("dd-MM HH.mm", Locale.ROOT).format(Date())
            return Pieza(direccion(context), "${tx("Foto", "Photo")} $cuando.jpg", bytes)
        }

        /** Al terminar, al cancelar y al abrir la app, salvo si se vuelve de la cámara. */
        fun borrar(context: Context) {
            cerrar(context)
            archivo(context).delete()
        }

        private fun cerrar(context: Context) = context.revokeUriPermission(
            direccion(context),
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
        )

        private fun direccion(context: Context): Uri =
            Uri.Builder().scheme(ContentResolver.SCHEME_CONTENT).authority("${context.packageName}.foto").path(RUTA).build()

        private fun archivo(context: Context) = File(context.cacheDir, "foto-directa.jpg")
    }
}
