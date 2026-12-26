package pe.rustwaves

/**
 * Lo que suena en la PC, igual para la barra y para la tarjeta del sistema. Vive
 * en memoria. Sin Android, para poder probarlo solo; solo en el hilo principal.
 */
object Sonando {
    /** Entre dos canciones la PC se queda un instante sin nada: hasta aquí no cuenta. */
    const val HUECO = 2_000L

    var medio: MedioPc? = null
        private set

    /** Cuándo hubo algo por última vez, o cuándo empezó a poder saberse. */
    private var visto = 0L

    /** Sin conexión o sin el permiso de la PC se va al momento; sin medio, pasado [HUECO]. */
    fun mirar(control: EnControl?, enlazado: Boolean, ahora: Long): MedioPc? {
        val nuevo = control?.medio
        when {
            !enlazado || control?.permiso != 1 -> {
                medio = null
                visto = ahora
            }
            nuevo != null -> {
                medio = nuevo
                visto = ahora
            }
            ahora - visto >= HUECO -> medio = null
        }
        return medio
    }

    /** Sin nadie mirando no queda ni un título. */
    fun soltar() {
        medio = null
    }
}
