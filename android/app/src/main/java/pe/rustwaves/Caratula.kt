package pe.rustwaves

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import kotlin.concurrent.thread

/**
 * La carátula de lo que suena en la PC. Solo la última y solo en memoria. Se
 * usa desde el hilo de la pantalla; leerla va aparte.
 */
object Caratula {
    /** Lo más que puede medir de lado: lo que manda la PC no pasa de 320. */
    private const val TOPE = 512

    /** Lo que se espera a la nueva sin quitar la de antes: suele tardar menos. */
    private const val ESPERA = 1_000L

    private val pantalla = Handler(Looper.getMainLooper())

    /** La que toca y desde cuándo; 0, ninguna. */
    private var pedida = 0
    private var desde = 0L

    /** La última que se leyó, sirviera o no. */
    private var leida = 0

    /** La que hay que enseñar; `null`, ninguna. */
    var imagen: Bitmap? = null
        private set

    /**
     * Pide la de `medio` si cambió. Sin medio no queda nada. Al cambiar de
     * canción la PC dice primero que no tiene: por eso también ahí se espera.
     */
    fun mirar(medio: MedioPc?) {
        if (medio == null) return soltar()
        val numero = medio.caratula
        val ahora = SystemClock.elapsedRealtime()
        if (numero != pedida) {
            pedida = numero
            desde = ahora
        }
        if (leida == numero && numero != 0) return
        val bytes = if (numero == 0) null else Enlace.caratula(numero)
        if (bytes != null) {
            leida = numero
            thread(name = "caratula") {
                val nueva = leer(bytes)
                pantalla.post { if (pedida == numero) imagen = nueva }
            }
        } else if (ahora - desde > ESPERA) {
            imagen = null
            leida = 0
        }
    }

    fun soltar() {
        pedida = 0
        leida = 0
        imagen = null
    }

    /** Primero las medidas, sin abrirla: la hizo un programa cualquiera de la PC. */
    private fun leer(bytes: ByteArray): Bitmap? {
        val medidas = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, medidas)
        val sirve = medidas.outMimeType == "image/jpeg" && medidas.outWidth in 1..TOPE && medidas.outHeight in 1..TOPE
        return if (sirve) BitmapFactory.decodeByteArray(bytes, 0, bytes.size) else null
    }
}
