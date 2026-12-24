package pe.rustwaves

/** La parte en Rust. Los fallos llegan como [RuntimeException]. */
object Nativo {
    init {
        System.loadLibrary("rustwaves")
    }

    const val SIN_CLIENTE = -1
    const val CONECTANDO = 0
    const val CONECTADO = 1
    const val SIN_PC = 2
    const val REEMPLAZADO = 3
    const val OLVIDADO = 4
    const val PC_CERRADA = 5
    const val PERDIDA = 6

    /** Lo que la PC hace con la voz (los 4 bits bajos de [pc]). */
    const val PC_SILENCIA = 1
    const val PC_PRUEBA = 2

    /** En [pc]: la voz suena en las aplicaciones, y la PC ya habló. */
    const val PC_APPS = 1L shl 8
    const val PC_DICHO = 1L shl 9

    const val MIC_APAGADO = 0
    const val MIC_ENCENDIDO = 1
    const val MIC_LLAMADA = 2

    external fun identidadNueva(): ByteArray

    /** Devuelve «número huella dirección». Espera a la PC. */
    external fun emparejar(identidad: ByteArray, qr: String): String

    external fun reconectar(identidad: ByteArray, pc: String): Long

    external fun enviar(id: Long, pcm: ShortArray): Boolean

    external fun estado(id: Long): Int

    /** Cómo está el micrófono y cómo se llama este celular, para la PC. */
    external fun avisar(id: Long, mic: Int, nombre: String)

    /**
     * El modo de la PC (bits 0 a 3), la señal (4 a 7, de 0 a 3), [PC_APPS],
     * [PC_DICHO] y, desde el 16, los ajustes de la voz. 0 si aún no dijo nada.
     */
    external fun pc(id: Long): Long

    /** Pide a la PC cambiar los `campos` de los ajustes de la voz. */
    external fun pedir(id: Long, campos: Int, voz: Int)

    /** Bits por segundo de la voz. */
    external fun calidad(id: Long, bits: Int)

    external fun cerrar(id: Long)
}
