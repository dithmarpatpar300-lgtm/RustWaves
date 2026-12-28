package pe.rustwaves

/**
 * De qué app es lo que suena aquí y, si es Spotify y lo cuenta, qué canción. Sin
 * Android, para poder probarlo solo. Todo en el hilo principal.
 *
 * Android no dice quién suena. Se sabe por dos avisos de las propias apps: los de
 * Spotify, y el de abrir y cerrar una sesión de audio. La regla:
 *  1. Spotify, mientras diga que suena.
 *  2. Si no, la última app que abrió su sesión, si no la cerró.
 *  3. Si no, nada: mejor callar que decir otra.
 *
 * Hay apps que no cierran la sesión al pausar y otras que no avisan de nada (YT
 * Music). Por eso, si todo calló un momento y vuelve a sonar algo, lo dicho antes
 * de callar ya no vale: quien sigue lo dice otra vez, y a quien no avisa no se le
 * pone el nombre de la anterior. En pausa se conserva lo último.
 */
class QueSuena {
    /** Los tiempos, en milisegundos; `va`, por dónde iba en el instante `cuando`. */
    data class Cancion(
        val paquete: String,
        val titulo: String = "",
        val artista: String = "",
        val dura: Long = 0,
        val va: Long = 0,
        val cuando: Long = 0,
        val avanza: Boolean = false,
    ) {
        fun vaEn(ahora: Long) = if (avanza) va + ahora - cuando else va
    }

    private class Sesion(val paquete: String, val numero: Int, val desde: Long)

    /** Lo que suena, o lo último que sonó. `null`, no se sabe. */
    var que: Cancion? = null
        private set

    /** Spotify ya contó alguna canción. */
    var conTitulo = false
        private set

    /** Solo la última abierta: al cerrarse, una anterior sin cerrar no dice que suene. */
    private var sesion: Sesion? = null

    /** Lo último que contó Spotify, y cuándo fue si dice que suena; -1, no suena. */
    private var spotify = Cancion(SPOTIFY)
    private var id = ""
    private var spotifyDesde = -1L

    private var sonaba = false

    /** Cuándo calló todo por última vez, y desde cuándo vale lo dicho. */
    private var callo = 0L
    private var valeDesde = 0L

    /** Cuándo volvió a sonar algo. */
    private var empezo = 0L

    /** La última vez que alguien decía ser quien suena. */
    private var conDueno = 0L

    /**
     * Un aviso de Spotify. Lo que no traiga va en `null`, y sigue como estaba si la
     * canción es la misma. `id` vacío: es otra y no se sabe cuál. `tarde`, lo que
     * tardó en llegar.
     */
    fun aviso(id: String?, titulo: String?, artista: String?, dura: Long?, va: Long?, suena: Boolean?, tarde: Long, ahora: Long) {
        val suyo = id?.let(::texto)
        val otra = suyo != null && suyo != this.id
        if (suyo != null) this.id = suyo
        val avanza = suena ?: (spotifyDesde >= 0)
        val duracion = (dura ?: if (otra) 0 else spotify.dura).takeIf { it in 0..UN_DIA } ?: 0
        // El retraso solo cuenta si la canción avanzaba mientras tanto.
        val sitio = va?.let { if (avanza && tarde in 0..TARDE) it + tarde else it }
            ?: if (otra) 0 else spotify.vaEn(ahora)
        spotify = Cancion(
            SPOTIFY,
            texto(titulo ?: if (otra) "" else spotify.titulo),
            texto(artista ?: if (otra) "" else spotify.artista),
            duracion,
            sitio.coerceIn(0, duracion),
            ahora,
            avanza,
        )
        conTitulo = conTitulo || spotify.titulo.isNotEmpty()
        if (avanza) {
            // Le quitó el sonido a la que hubiera: su sesión ya no dice nada.
            if (spotifyDesde < 0) sesion = null
            spotifyDesde = ahora
        } else if (suena == false) {
            spotifyDesde = -1
            // Si su sesión sigue abierta, lo que suene ahora es de otra.
            if (sesion?.paquete == SPOTIFY) sesion = null
        }
    }

    fun abre(paquete: String, numero: Int, ahora: Long) {
        sesion = Sesion(paquete, numero, ahora)
    }

    fun cierra(paquete: String, numero: Int) {
        if (sesion?.let { it.paquete == paquete && it.numero == numero } == true) sesion = null
    }

    /** `suena`, si suena música de aquí ([MusicaDeAqui.suena]). */
    fun mirar(suena: Boolean, ahora: Long) {
        if (suena != sonaba) {
            sonaba = suena
            // Entre dos canciones también se calla un instante: eso no es parar.
            if (!suena) {
                callo = ahora
            } else {
                empezo = ahora
                if (ahora - callo >= RATO) valeDesde = callo - RATO
            }
        }
        val dueno = when {
            !suena -> que?.paquete
            spotifyDesde >= 0 && spotifyDesde >= valeDesde -> SPOTIFY
            else -> sesion?.takeIf { it.desde >= valeDesde }?.paquete
        }
        // Al parar, la app se despide un poco antes de que se note el silencio; y al
        // seguir puede decirlo un poco después: no se borra lo que ya se veía en pausa.
        if (suena && dueno == null && ahora - maxOf(conDueno, empezo) < RATO) return
        if (suena && dueno != null) conDueno = ahora
        que = dueno?.let { if (it == SPOTIFY) spotify else Cancion(it) }
    }

    companion object {
        const val SPOTIFY = "com.spotify.music"

        /** Lo que se tolera entre un aviso y lo que se oye. */
        const val RATO = 1_000L

        /** Un aviso que tardó más que esto trae la hora mal. */
        const val TARDE = 60_000L

        private const val UN_DIA = 24 * 60 * 60 * 1000L

        /** A la PC le caben menos: solo es para no guardar un texto enorme. */
        private const val LETRAS = 200

        private fun texto(ajeno: String) = ajeno.take(LETRAS).trim()
    }
}
