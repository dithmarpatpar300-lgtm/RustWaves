package pe.rustwaves

// Lo que [OidoAparatos] recuerda mientras viva la app, y cuánto le cree. Sin Android, para poder probarlo solo.
// `desde`, cuándo empezó a oír quien pregunta: lo dicho antes pudo cambiar sin que nadie lo oyera.

/** Lo último que dijo un reloj, y las subidas desde que se le vio cargando. */
class Dicho(
    val direccion: String,
    val bateria: Bateria,
    val cuando: Long,
    val subidas: List<Pair<Long, Int>>,
) {
    /** Pudo salir del cargador sin nadie que lo oyera: pasado un rato queda su carga y se duda de lo demás. */
    fun dudar(desde: Long, ahora: Long) = if (bateria.cargando && cuando < desde && ahora - cuando >= VALE) {
        Dicho(direccion, bateria.copy(cargando = false), cuando, emptyList())
    } else {
        this
    }

    private companion object {
        const val VALE = 5 * 60_000L
    }
}

/** La carga de cada estuche, que solo se dice cuando algo cambia. La escribe un hilo a la vez. */
class Estuches {
    private class Dicha(val bateria: Bateria, val cuando: Long)

    @Volatile private var dichas = emptyMap<String, Dicha>()

    /** `null`, el aparato dice que no la sabe. */
    fun anotar(direccion: String, bateria: Bateria?, cuando: Long) {
        dichas = if (bateria == null) dichas - direccion else dichas + (direccion to Dicha(bateria, cuando))
    }

    /** De lo que se desconectó no queda nada. */
    fun dejar(conectados: Set<String>) {
        dichas = dichas.filterKeys { it in conectados }
    }

    /**
     * Si es de antes, sin el rayo: pudo dejar de cargar. Y pasado un rato, ni la
     * carga: pudo llenarse, y aquí no hay un «hace» que lo avise.
     */
    fun de(direccion: String, desde: Long, ahora: Long): Bateria? {
        val suya = dichas[direccion] ?: return null
        return when {
            suya.cuando >= desde -> suya.bateria
            ahora - suya.cuando >= VALE -> null
            else -> suya.bateria.copy(cargando = false)
        }
    }

    private companion object {
        const val VALE = 60 * 60_000L
    }
}

/**
 * Si se pueden mirar los aparatos. Desde Android 12 lo dice su permiso. Antes se
 * concede al instalar, sin que nadie se entere: hace falta el mismo toque.
 */
fun puedeMirarAparatos(android: Int, concedido: Boolean, tocado: Boolean) = if (android >= 31) concedido else tocado
