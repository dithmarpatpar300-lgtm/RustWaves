package pe.rustwaves

/** Las páginas de la ayuda, de Ajustes y de «Tu PC». */
enum class Pagina {
    AYUDA, CONECTA, AJUSTES, VOZ, RUIDO, EFECTOS, CONEXION, PANTALLA, LETRAS, PARTES, TUYAS, DESDE_PC, CERCANOS, ACERCA,
    PC, FUENTES, POR_QUE,
}

/**
 * Por dónde se fue entrando. «Volver» y el gesto atrás suben un nivel, así que
 * de «Acerca de» se vuelve a donde se entró: la ayuda o la portada. Sin Android,
 * para poder probarlo solo.
 */
class Camino(inicio: Pagina) {
    private val pila = mutableListOf(inicio)

    val actual get() = pila.last()

    /** Si hay a dónde subir. */
    val dentro get() = pila.size > 1

    fun entrar(pagina: Pagina) {
        if (pagina != actual) pila.add(pagina)
    }

    /** Sube un nivel y dice de qué página se salió; `null` si ya era la primera: toca cerrar. */
    fun subir(): Pagina? = if (dentro) pila.removeAt(pila.lastIndex) else null
}

/**
 * Lo que había antes de tocar «Llamada» o «Grabación», para poder volver. Solo
 * en memoria y mientras Ajustes siga abierto. Sin Android, para poder probarlo
 * solo.
 */
class Deshacer {
    private var antes: Voz? = null
    private var elegido = PROPIO

    val hay get() = antes != null

    /** Se tocó un perfil: `antes` es la voz que había y `ahora`, la que quedó. */
    fun eligio(antes: Voz, ahora: Voz) {
        elegido = ahora.perfil
        // Si no cambió ningún valor, no hay nada que deshacer.
        val cambio = ahora.perfil != PROPIO && ahora.copy(perfil = antes.perfil) != antes
        this.antes = if (cambio) antes else null
    }

    /** Se olvida sin conexión y si otro control, de aquí o de la PC, ya movió la voz. */
    fun mirar(voz: Voz, conectado: Boolean) {
        if (!conectado || voz.perfil != elegido) olvidar()
    }

    fun olvidar() {
        antes = null
    }

    /**
     * Qué campos pedir y con qué valores, y se olvida. Un perfil con nombre se
     * pide por su nombre; «Mi ajuste», con todos sus valores sueltos, y también
     * una «Llamada» de la 0.6.0, que no traía la limpieza.
     */
    fun pedido(): Pair<Int, Voz>? {
        val voz = antes ?: return null
        olvidar()
        return (if (voz.perfil == PROPIO || voz.perfil == LLAMADA && !voz.limpiar) SUELTOS else Voz.PERFIL) to voz
    }

    companion object {
        private const val LLAMADA = 0

        /** El perfil «Mi ajuste». */
        const val PROPIO = 2

        /** Todos los campos menos el perfil. */
        const val SUELTOS = Voz.VOLUMEN or Voz.RUIDO or Voz.GRAVES or Voz.NIVELAR or Voz.CAPTURA or Voz.EFECTO or
            Voz.CALIDAD or Voz.RESPUESTA or Voz.AGUDOS or Voz.ACOPLE or Voz.LIMPIAR or Voz.LEJOS
    }
}
