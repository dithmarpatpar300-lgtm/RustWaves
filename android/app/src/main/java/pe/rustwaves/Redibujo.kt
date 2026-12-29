package pe.rustwaves

/**
 * Cuándo pedir otro cuadro de algo que se mueve a ratos: mientras cambia y una vez más al
 * quedarse quieto, para que lo último que se vea sea cómo acabó.
 */
class Redibujo {
    private var cambiaba = false

    /** Una vez por cuadro, después de avanzarlo. `cambia`, si se ve distinto que en el anterior. */
    fun toca(cambia: Boolean): Boolean {
        val pide = cambia || cambiaba
        cambiaba = cambia
        return pide
    }
}
