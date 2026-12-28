package pe.rustwaves

/**
 * Qué hace [Parlante] mientras oye la PC: si la conexión se corta, espera callado y
 * al volver la pide otra vez. Sin Android, para poder probarlo solo. Un solo hilo.
 */
class EsperaPc {
    enum class Que { SONAR, CALLAR, PEDIR, ACABAR }

    /** Cuándo se cortó; -1, no hay corte. */
    private var corte = -1L

    /** Al cortarse sonaba por el altavoz. */
    private var altavoz = false

    /**
     * `parlante`, como [Enlace.parlante]: con -1 no hay conexión, o acaba de volver y la
     * PC aún no dice qué sabe. `porAltavoz`, por dónde sale ahora.
     */
    fun mirar(parlante: Int, estado: () -> Int, porAltavoz: () -> Boolean, ahora: Long): Que {
        if (parlante < 0) {
            if (corte < 0) {
                corte = ahora
                altavoz = porAltavoz()
            }
            // Con cualquier otro estado la PC se fue a propósito, o ya no se la espera.
            val vuelve = estado().let { it == Nativo.PERDIDA || it == Nativo.CONECTADO }
            return if (vuelve && ahora - corte < ESPERA) Que.CALLAR else Que.ACABAR
        }
        if (corte < 0) return if (parlante == 1) Que.SONAR else Que.ACABAR
        corte = -1
        // Se quitaron los audífonos durante el corte: no debe sonar de golpe.
        if (!altavoz && porAltavoz()) return Que.ACABAR
        // La PC empieza cada conexión sin mandar sonido: ese 0 no es un «Parar».
        return Que.PEDIR
    }

    companion object {
        const val ESPERA = 30_000L
    }
}
