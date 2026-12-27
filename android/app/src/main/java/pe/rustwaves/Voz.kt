package pe.rustwaves

/**
 * Los ajustes de la voz, empaquetados como en `enlace::voz::Voz`. Los guarda la
 * PC; aquí se piden cambios y se recuerda lo último que dijo.
 */
data class Voz(
    val perfil: Int,
    val volumen: Int,
    val ruido: Int,
    /** Corte de graves: 0 no, 1 80 Hz, 2 100 Hz, 3 150 Hz. */
    val graves: Int,
    val nivelar: Boolean,
    val captura: Int,
    val efecto: Int,
    val calidad: Int,
    val respuesta: Int,
    /** Corte de agudos: 0 no, 1 8 kHz, 2 12 kHz, 3 16 kHz. */
    val agudos: Int,
    /** Anti-acople: 0 suave, 1 firme. */
    val acople: Int,
    /** «Limpiar mientras hablas». */
    val limpiar: Boolean = false,
    /** «De lejos». Lleva puesto [nivelar]. */
    val lejos: Boolean = false,
) {
    /** Como `Voz::empacar_todo`: desde el bit 32, lo que una PC de antes no conoce. */
    fun empacar() = (deSiempre().toLong() and 0xFFFFFFFFL) or (bit(limpiar).toLong() shl 32) or (bit(lejos).toLong() shl 33)

    private fun deSiempre(): Int {
        // El 0 es 100 Hz, como en la PC.
        val corte = when (graves) {
            1 -> 1
            3 -> 2
            else -> 0
        }
        return perfil or (volumen shl 2) or (ruido shl 9) or (bit(graves != 0) shl 16) or
            (bit(nivelar) shl 17) or (captura shl 18) or (efecto shl 20) or (calidad shl 23) or
            (respuesta shl 25) or (corte shl 27) or (agudos shl 29) or (acople shl 31)
    }

    /** Si el micrófono entra sin filtrar: la PC pone su protección. */
    val cruda get() = captura != LIMPIA

    /** Lo que de verdad hace la PC, para enseñarlo. Como `Voz::protegida`. */
    fun protegida(): Voz {
        val voz = if (lejos) copy(limpiar = true, nivelar = true) else this
        if (!cruda) return voz
        return voz.copy(
            graves = if (graves == 0) 2 else graves,
            agudos = if (agudos == 0) 1 else agudos,
            ruido = maxOf(ruido, RUIDO_MINIMO),
        )
    }

    /** «Igualar la voz»: 0 no, 1 normal, 2 de lejos. */
    val nivel get() = if (lejos) 2 else bit(nivelar)

    /** Lo que ocupa la voz al viajar, en kbit por segundo. */
    val kbit get() = intArrayOf(24, 32, 64)[calidad.coerceIn(0, 2)]

    private fun bit(puesto: Boolean) = if (puesto) 1 else 0

    companion object {
        // Qué campos cambia un pedido.
        const val PERFIL = 1
        const val VOLUMEN = 2
        const val RUIDO = 4
        const val GRAVES = 8
        const val NIVELAR = 16
        const val CAPTURA = 32
        const val EFECTO = 64
        const val CALIDAD = 128
        const val RESPUESTA = 256
        const val AGUDOS = 512
        const val ACOPLE = 1024
        const val LIMPIAR = 2048
        const val LEJOS = 4096

        /** Con captura cruda, «Ruido de fondo» no baja de aquí. */
        const val RUIDO_MINIMO = 20

        // Valores de `captura`.
        const val LIMPIA = 0
        const val NATURAL = 1
        const val SIN_TRATAR = 2

        val DE_FABRICA = Voz(2, 50, 25, 2, false, LIMPIA, 0, 1, 1, 0, 0)

        fun desempacar(n: Long): Voz {
            fun parte(desde: Int, bits: Int) = (n ushr desde).toInt() and ((1 shl bits) - 1)
            val graves = when {
                parte(16, 1) == 0 -> 0
                parte(27, 2) == 1 -> 1
                parte(27, 2) == 2 -> 3
                else -> 2
            }
            return Voz(
                parte(0, 2), parte(2, 7), parte(9, 7), graves, parte(17, 1) == 1,
                parte(18, 2), parte(20, 3), parte(23, 2), parte(25, 2), parte(29, 2), parte(31, 1),
                parte(32, 1) == 1, parte(33, 1) == 1,
            )
        }
    }
}
