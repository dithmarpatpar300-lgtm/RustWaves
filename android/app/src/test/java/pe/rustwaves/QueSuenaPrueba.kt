package pe.rustwaves

// La prueba de QueSuena.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt.

private const val SAMSUNG = "com.sec.android.app.music"
private const val SPOTIFY = QueSuena.SPOTIFY

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

/** Con un reloj de mentira que mira cada medio segundo, como el servicio. */
private class Mesa {
    val que = QueSuena()
    var ahora = 100_000L
    var suena = false
    val paquete get() = que.que?.paquete

    fun pasan(ms: Long, suena: Boolean = this.suena) {
        this.suena = suena
        que.mirar(suena, ahora)
        val fin = ahora + ms
        while (ahora < fin) {
            ahora = minOf(ahora + 500, fin)
            que.mirar(suena, ahora)
        }
    }

    fun abre(paquete: String, numero: Int = 7) = que.abre(paquete, numero, ahora)

    fun cancion(id: String, titulo: String?, dura: Long? = 180_000, va: Long? = null, suena: Boolean? = null) =
        que.aviso(id, titulo, "Los Faros", dura, va, suena, 0, ahora)

    fun estado(suena: Boolean, va: Long, tarde: Long = 0) = que.aviso(null, null, null, null, va, suena, tarde, ahora)
}

private fun nadie() {
    val m = Mesa()
    m.pasan(5_000, suena = true)
    espero("sin avisos no se sabe", m.que.que == null)
}

private fun samsung() {
    val m = Mesa()
    m.abre(SAMSUNG)
    espero("abrir la sesión no es sonar", m.que.que == null)
    m.pasan(5_000, suena = true)
    espero("la app, sin canción", m.que.que == QueSuena.Cancion(SAMSUNG))
    // Al pausar cierra su sesión un poco antes de que se note.
    m.que.cierra(SAMSUNG, 7)
    m.pasan(100)
    m.pasan(60_000, suena = false)
    espero("en pausa se conserva", m.paquete == SAMSUNG)
    m.abre(SAMSUNG, 8)
    m.pasan(100, suena = true)
    espero("al seguir la abre otra vez", m.paquete == SAMSUNG)
}

private fun samsungYDespuesYtMusic() {
    val m = Mesa()
    m.abre(SAMSUNG)
    m.pasan(5_000, suena = true)
    m.que.cierra(SAMSUNG, 7)
    m.pasan(5_000, suena = false)
    m.pasan(1_000, suena = true)
    espero("la que no avisa no lleva el nombre de la otra", m.que.que == null)
    // Sin pausa en medio: YT Music le quita el sonido.
    m.abre(SAMSUNG)
    m.pasan(5_000)
    m.que.cierra(SAMSUNG, 7)
    m.pasan(1_500)
    espero("ni si empieza encima", m.que.que == null)
}

private fun laQueNoCierra() {
    val m = Mesa()
    m.abre("otra")
    m.pasan(5_000, suena = true)
    m.pasan(5_000, suena = false)
    espero("en pausa se conserva, aunque no la cerró", m.paquete == "otra")
    m.pasan(1_000, suena = true)
    espero("lo dicho antes de callar ya no vale", m.que.que == null)
    m.abre("otra")
    m.pasan(100)
    espero("si la reabre, sí", m.paquete == "otra")
    // Entre dos canciones se calla un instante.
    m.pasan(700, suena = false)
    m.pasan(3_000, suena = true)
    espero("un hueco corto no es parar", m.paquete == "otra")
    m.abre(SAMSUNG)
    m.pasan(100)
    espero("vale la última que abrió", m.paquete == SAMSUNG)
    m.que.cierra(SAMSUNG, 99)
    m.pasan(5_000)
    espero("cerrar otra sesión no la quita", m.paquete == SAMSUNG)
    m.que.cierra(SAMSUNG, 7)
    m.pasan(100)
    m.pasan(5_000, suena = false)
    espero("al pararla no aparece la que se quedó abierta", m.paquete == SAMSUNG)
}

private fun spotify() {
    val m = Mesa()
    m.abre(SAMSUNG)
    m.pasan(1_000, suena = true)
    m.cancion("a", "Marea alta")
    m.estado(true, va = 10_000)
    m.pasan(2_000)
    val suena = m.que.que!!
    espero("manda Spotify mientras diga que suena", suena.paquete == SPOTIFY && suena.titulo == "Marea alta")
    espero("con su artista y su duración", suena.artista == "Los Faros" && suena.dura == 180_000L)
    espero("avanza sola", suena.vaEn(m.ahora) == 12_000L)
    m.pasan(500)
    espero("y eso no es un cambio", m.que.que == suena)
    m.estado(true, va = 90_000)
    m.pasan(0)
    espero("un salto sí", m.que.que!!.vaEn(m.ahora) == 90_000L && m.que.que!!.titulo == "Marea alta")
    m.estado(false, va = 95_000)
    m.pasan(100)
    m.pasan(60_000, suena = false)
    espero("en pausa se conserva y no avanza", m.que.que!!.titulo == "Marea alta" && m.que.que!!.vaEn(m.ahora) == 95_000L)
    m.pasan(300, suena = true)
    espero("si lo dice un poco después, no se borra mientras", m.que.que!!.titulo == "Marea alta")
    m.estado(true, va = 95_000)
    m.pasan(1_000, suena = true)
    espero("al seguir, también", m.que.que!!.vaEn(m.ahora) == 96_000L)
}

private fun spotifyYDespuesOtra() {
    val m = Mesa()
    m.abre(SPOTIFY)
    m.cancion("a", "Marea alta", va = 0, suena = true)
    m.pasan(5_000, suena = true)
    m.estado(false, va = 5_000)
    m.pasan(5_000, suena = false)
    m.pasan(1_000, suena = true)
    espero("ni su canción ni su sesión abierta le valen a otra", m.que.que == null)
    // Spotify se cerró de golpe, sin decir que paraba.
    m.estado(true, va = 5_000)
    m.pasan(5_000)
    m.pasan(5_000, suena = false)
    m.pasan(1_000, suena = true)
    espero("ni si no llegó a decir que paraba", m.que.que == null)
    // Con su interruptor apagado solo se sabe la app.
    val sola = Mesa()
    sola.abre(SPOTIFY)
    sola.pasan(1_000, suena = true)
    espero("sin sus avisos, el nombre", sola.que.que == QueSuena.Cancion(SPOTIFY))
}

private fun cancionesDeSpotify() {
    val m = Mesa()
    m.cancion("a", "Marea alta", va = 170_000, suena = true)
    m.pasan(1_000, suena = true)
    m.cancion("", null, dura = null)
    m.pasan(0)
    espero("un aviso vacío: no se sabe cuál", m.que.que!!.let { it.titulo.isEmpty() && it.dura == 0L })
    m.cancion("b", "Sur", dura = 60_000)
    m.pasan(1_000)
    espero("la siguiente empieza de cero", m.que.que!!.let { it.titulo == "Sur" && it.vaEn(m.ahora) == 1_000L })
}

private fun elPrimerTitulo() {
    val m = Mesa()
    m.abre(SAMSUNG)
    m.pasan(1_000, suena = true)
    m.estado(suena = true, va = 0)
    m.cancion("", "  ", dura = null)
    espero("sin título todavía no ha llegado", !m.que.conTitulo)
    m.cancion("a", "Marea alta", suena = false)
    espero("llegó, aunque esté en pausa", m.que.conTitulo)
    m.cancion("", null, dura = null)
    espero("y no se olvida con uno vacío", m.que.conTitulo)
}

private fun loAjeno() {
    val m = Mesa()
    fun de(va: Long, dura: Long, suena: Boolean, tarde: Long): QueSuena.Cancion {
        m.que.aviso("a", "x".repeat(5_000), " y ", dura, va, suena, tarde, m.ahora)
        m.pasan(0, suena)
        return m.que.que!!
    }
    espero("lo que tardó en llegar se suma", de(1_000, 60_000, true, tarde = 300).va == 1_300L)
    espero("si la hora es creíble", de(1_000, 60_000, true, tarde = -5).va == 1_000L)
    espero("y no de hace años", de(1_000, 60_000, true, tarde = Long.MAX_VALUE).va == 1_000L)
    espero("no pasa del final", de(90_000, 60_000, true, tarde = 0).va == 60_000L)
    espero("una duración imposible no se sabe", de(90_000, Long.MAX_VALUE, true, tarde = 0).let { it.dura == 0L && it.va == 0L })
    espero("los textos se recortan", m.que.que!!.let { it.titulo.length == 200 && it.artista == "y" })
    espero("en pausa no se suma", de(1_000, 60_000, false, tarde = 300).va == 1_000L)
}

fun main() {
    nadie()
    samsung()
    samsungYDespuesYtMusic()
    laQueNoCierra()
    spotify()
    spotifyYDespuesOtra()
    cancionesDeSpotify()
    elPrimerTitulo()
    loAjeno()
    println("bien")
}
