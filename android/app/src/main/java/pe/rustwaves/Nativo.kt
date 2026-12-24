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

    /** De dónde entra la voz. */
    const val CELULAR = 0
    const val CABLE = 1
    const val BLUETOOTH = 2

    /**
     * Qué micrófono toca. `preferencia`: 0 automático, 1 celular, 2 cable, 3
     * Bluetooth. Bits 0-1 lo que hay que usar, 2 respaldo, 3 volver, 4 aviso
     * del Bluetooth, 5-6 lo caído. `pendiente`: el Bluetooth elegido no estaba
     * al empezar a hablar.
     */
    external fun elegirMicrofono(preferencia: Int, cable: Boolean, bluetooth: Boolean, caido: Int, pendiente: Boolean): Int

    /**
     * Si el micrófono pedido se dio por caído. `estado` es lo que devolvió la
     * mirada anterior (0 al abrir): bit 4, cayó. `ruta`, la clase por la que
     * entra la voz, o -1.
     */
    external fun vigilarMicrofono(
        estado: Int,
        pedido: Int,
        presente: Boolean,
        ruta: Int,
        silenciado: Boolean,
        llamada: Boolean,
        desdeMs: Long,
    ): Int

    external fun identidadNueva(): ByteArray

    /** Devuelve «número huella dirección». Espera a la PC. */
    external fun emparejar(identidad: ByteArray, qr: String): String

    external fun reconectar(identidad: ByteArray, pc: String): Long

    external fun enviar(id: Long, pcm: ShortArray): Boolean

    external fun estado(id: Long): Int

    /** Cómo está el micrófono y cómo se llama este celular, para la PC. */
    external fun avisar(id: Long, mic: Int, nombre: String)

    /** Con qué micrófono se escucha; `nombre`, el del Bluetooth. */
    external fun avisarMicrofono(id: Long, clase: Int, respaldo: Boolean, nombre: String)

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
