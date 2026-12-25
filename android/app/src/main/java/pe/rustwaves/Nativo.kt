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

    /** Pide oír la PC, o dejar de oírla. */
    external fun oir(id: Long, quiere: Boolean)

    /** Lo que la PC dice saber del parlante: -1 no ha dicho qué es, 0 no lo tiene, 1 sí. */
    external fun sabeParlante(id: Long): Int

    /** Si la PC manda su sonido: -1 no sabe hacerlo, 0 no, 1 sí. */
    external fun parlante(id: Long): Int

    /** Si la PC calla mientras se la oye: -1 no sabe hacerlo, 0 no, 1 sí. */
    external fun soloCelular(id: Long): Int

    /** Pide a la PC que calle mientras se la oye, o que no. */
    external fun callar(id: Long, quiere: Boolean)

    /**
     * Las apps que suenan en la PC: en la primera línea 1 o 0 (si manda solo
     * algunas) y luego `id`, 1 o 0 y nombre de cada una, con tabuladores. Vacío
     * si la PC no sabe.
     */
    external fun apps(id: Long): String

    /** Pide oír todo, o solo las apps de esos `ids`, separados por comas. */
    external fun elegir(id: Long, porApp: Boolean, ids: String)

    /** Unos 10 ms de la PC, en dos lados entrelazados; cuántas muestras puso. */
    external fun sonido(id: Long, pcm: ShortArray): Int

    /**
     * Las primeras `hasta` muestras de la voz, para dibujarla, en bytes (el de
     * más abajo primero): las alturas de graves, medios y agudos, de 0 a 255, y
     * los ritmos de cada uno, en sextos de vaivén por segundo.
     */
    external fun ondaVoz(pcm: ShortArray, hasta: Int): Long

    /** Lo mismo de lo de la PC, que viene en dos lados entrelazados. */
    external fun ondaPc(pcm: ShortArray, hasta: Int): Long

    external fun cerrar(id: Long)

    /** De dónde se lee la versión publicada. */
    external fun direccionVersion(): String

    /** Si hay que buscar sin que nadie lo pida; `ahora`, en segundos. */
    external fun tocaBuscar(memoria: String, ahora: Long): Boolean

    /** «sola ultima nueva», con «-» si no hay nueva. */
    external fun resumenVersion(memoria: String): String

    /**
     * La memoria nueva, un salto de página y el aviso. `texto`, lo bajado;
     * `aMano`, si la persona lo pidió.
     */
    external fun buscado(memoria: String, texto: ByteArray?, ahora: Long, aMano: Boolean): String

    /** Igual, con el archivo guardado vuelto a comprobar; sin él, no hay aviso. */
    external fun recordado(memoria: String, texto: ByteArray): String

    external fun omitirVersion(memoria: String): String

    /** De dónde se baja la app de `version`; vacío si no es una versión. */
    external fun direccionApk(version: String): String

    /**
     * Si el archivo de `ruta` es exactamente la app que anuncia `texto`,
     * firmado, y más nueva que esta. Lo demás no se instala.
     */
    external fun comprobarApk(ruta: String, texto: ByteArray): Boolean

    external fun buscarSola(memoria: String, sola: Boolean): String

    /** La versión de la PC, o vacío si no la ha dicho. */
    external fun versionPc(id: Long): String
}
