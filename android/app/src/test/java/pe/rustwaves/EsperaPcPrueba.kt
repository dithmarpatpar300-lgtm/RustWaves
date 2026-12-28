package pe.rustwaves

import pe.rustwaves.EsperaPc.Que

// La prueba de EsperaPc.kt. Se corre como la de MusicaDeAqui.kt: `pe.rustwaves.EsperaPcPruebaKt`.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private class Oyente {
    val espera = EsperaPc()
    var estado = Nativo.CONECTADO
    var altavoz = false
    var ahora = 1_000L

    fun mira(parlante: Int) = espera.mirar(parlante, { estado }, { altavoz }, ahora)

    fun corta() {
        estado = Nativo.PERDIDA
        espero("al cortarse se calla y espera", mira(-1) == Que.CALLAR)
    }
}

private fun sinCorte() {
    val m = Oyente()
    espero("suena", m.mira(1) == Que.SONAR)
    m.altavoz = true
    espero("cambiar de salida sin corte no es cosa suya", m.mira(1) == Que.SONAR)
    espero("la PC dijo que no", m.mira(0) == Que.ACABAR)
}

private fun vuelve() {
    for (dice in listOf(0, 1)) {
        val m = Oyente()
        m.mira(1)
        m.corta()
        m.ahora += 20_000
        espero("sigue esperando", m.mira(-1) == Que.CALLAR)
        m.estado = Nativo.CONECTADO
        espero("volvió, y aún no dice qué sabe", m.mira(-1) == Que.CALLAR)
        espero("se le pide otra vez, diga $dice", m.mira(dice) == Que.PEDIR)
        espero("una sola vez", m.mira(1) == Que.SONAR)
        // Un 0 después de pedirlo ya es un no.
        espero("la PC dijo que no", m.mira(0) == Que.ACABAR)
    }
}

private fun noVuelve() {
    val m = Oyente()
    m.mira(1)
    m.corta()
    m.ahora += EsperaPc.ESPERA - 1
    espero("hasta 30 s", m.mira(-1) == Que.CALLAR)
    m.ahora += 1
    espero("y ni uno más", m.mira(-1) == Que.ACABAR)
    // Conectada, pero sin decir nunca que sepa mandar su sonido.
    val muda = Oyente()
    muda.mira(-1)
    muda.ahora += EsperaPc.ESPERA
    espero("tampoco conectada", muda.mira(-1) == Que.ACABAR)
}

private fun cadaCorteCuentaDeCero() {
    val m = Oyente()
    m.mira(1)
    m.corta()
    m.ahora += 25_000
    m.estado = Nativo.CONECTADO
    m.mira(0)
    m.ahora += 10_000
    m.corta()
    m.ahora += 25_000
    espero("el segundo corte tiene sus 30 s", m.mira(-1) == Que.CALLAR)
}

private fun seFue() {
    for (estado in listOf(Nativo.PC_CERRADA, Nativo.REEMPLAZADO, Nativo.OLVIDADO, Nativo.SIN_PC, Nativo.SIN_CLIENTE)) {
        val m = Oyente()
        m.mira(1)
        m.estado = estado
        espero("con $estado se acaba ya", m.mira(-1) == Que.ACABAR)
    }
}

private fun audifonos() {
    val quitados = Oyente()
    quitados.mira(1)
    quitados.corta()
    quitados.altavoz = true
    quitados.estado = Nativo.CONECTADO
    espero("sin los audífonos no vuelve por el altavoz", quitados.mira(0) == Que.ACABAR)
    val deSiempre = Oyente()
    deSiempre.altavoz = true
    deSiempre.mira(1)
    deSiempre.corta()
    deSiempre.estado = Nativo.CONECTADO
    espero("si ya sonaba por el altavoz, sí", deSiempre.mira(0) == Que.PEDIR)
}

fun main() {
    sinCorte()
    vuelve()
    noVuelve()
    cadaCorteCuentaDeCero()
    seFue()
    audifonos()
    println("bien")
}
