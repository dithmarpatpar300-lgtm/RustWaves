package pe.rustwaves

// La prueba de MusicaDeAqui.kt, que no usa Android. Sin JUnit, para no sumar una
// dependencia: se compilan los dos con el Kotlin que trae Gradle
// (`.entorno\gradle-dist\lib`, org.jetbrains.kotlin.cli.jvm.K2JVMCompiler), con la
// app ya compilada en el classpath por las constantes de `Nativo`, y se corre
// `pe.rustwaves.MusicaDeAquiPruebaKt`. Falla con el nombre de la regla.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun lista() {
    val m = MusicaDeAqui()
    m.mirar(0, activa = false, callado = false, pc = false, ahora = 0)
    espero("nada sonó todavía: no es una pausa", m.que == 0 && !m.sono)
    m.mirar(1, activa = true, callado = false, pc = false, ahora = 1)
    espero("suena", m.que == 2 && m.sono)
    m.mirar(0, activa = false, callado = false, pc = false, ahora = 2)
    espero("al callar es una pausa", m.que == 1 && m.sono)
}

private fun conLaPc() {
    val m = MusicaDeAqui()
    // La pista de la PC se abre: la lista puede ir por delante o por detrás.
    m.mirar(1, activa = true, callado = false, pc = true, ahora = 1_000)
    m.mirar(2, activa = true, callado = false, pc = true, ahora = 1_100)
    espero("mientras la PC empieza a sonar no se decide nada", m.que == 0)
    m.mirar(1, activa = true, callado = false, pc = true, ahora = 1_300)
    espero("lo de la PC no es música de aquí", m.que == 0)
    m.mirar(2, activa = true, callado = false, pc = true, ahora = 1_400)
    espero("algo más, además de la PC", m.que == 2)
    m.mirar(1, activa = true, callado = false, pc = true, ahora = 1_500)
    espero("queda solo la PC", m.que == 1)
    // Calla la PC, y su pista sigue un instante en la lista.
    m.mirar(1, activa = true, callado = false, pc = false, ahora = 2_000)
    espero("la pista que se está cerrando no cuenta", m.que == 1)
    m.mirar(1, activa = true, callado = false, pc = false, ahora = 2_300)
    espero("y si sigue, es de otra app", m.que == 2)
}

private fun enCero() {
    val m = MusicaDeAqui()
    m.mirar(0, activa = true, callado = true, pc = false, ahora = 0)
    espero("con el volumen en 0 la lista vacía no quiere decir nada", m.que == 2)
    m.mirar(0, activa = true, callado = true, pc = true, ahora = 1_000)
    m.mirar(0, activa = false, callado = true, pc = true, ahora = 2_000)
    espero("en 0 y con la PC sonando vale lo último", m.que == 2)
    m.mirar(0, activa = false, callado = true, pc = false, ahora = 3_000)
    m.mirar(0, activa = false, callado = true, pc = false, ahora = 4_000)
    espero("en 0 también se nota la pausa", m.que == 1)
}

private fun aQuienLlegan() {
    val m = MusicaDeAqui()
    fun mirar(sonidos: Int, pc: Boolean, ahora: Long, tarjeta: Boolean = true) =
        m.mirar(sonidos, activa = sonidos > 0, callado = false, pc = pc, ahora = ahora, tarjeta = tarjeta)
    mirar(1, pc = false, ahora = 0)
    espero("con la tarjeta puesta y la PC sin sonar aquí, le llegan", m.llegan)
    mirar(1, pc = true, ahora = 1_000)
    espero("al sonar la PC aquí se las lleva la tarjeta", !m.llegan)
    mirar(2, pc = true, ahora = 2_000)
    espero("aunque suenen las dos", m.suena && !m.llegan)
    mirar(0, pc = false, ahora = 3_000)
    mirar(0, pc = false, ahora = 4_000)
    espero("al callar la PC no vuelven solas", !m.llegan)
    mirar(1, pc = false, ahora = 5_000)
    espero("vuelven cuando suena algo de aquí", m.llegan)
    mirar(1, pc = true, ahora = 6_000, tarjeta = false)
    espero("sin tarjeta no hay quien se las lleve", m.llegan)
}

private fun versiones() {
    for (vieja in listOf("0.6.4", "0.5.9", "0.6")) espero("$vieja es de antes", anterior(vieja, SABE_MANEJAR))
    for (nueva in listOf("0.6.5", "0.6.10", "0.7.0", "1.0.0")) espero("$nueva sabe", !anterior(nueva, SABE_MANEJAR))
}

private fun sinPc() {
    val s = SinPc()
    espero("conectada", s.mirar(true, 5) == 0L)
    espero("recién perdida", s.mirar(false, 10) == 0L)
    espero("se cuenta desde que se perdió", s.mirar(false, 10 + SinPc.ESPERA) == SinPc.ESPERA)
    espero("al volver se olvida", s.mirar(true, 20 + SinPc.ESPERA) == 0L)
    espero("y la siguiente empieza de cero", s.mirar(false, 30 + SinPc.ESPERA) == 0L)
    espero("30 s despierto y 30 minutos esperándola", SinPc.DESPIERTO == 30_000L && SinPc.ESPERA == 1_800_000L)
}

private fun otroCliente() {
    val sinElla = setOf(Nativo.PC_CERRADA, Nativo.SIN_PC)
    for (estado in Nativo.SIN_CLIENTE..Nativo.PERDIDA) {
        espero("al volver a la app en el estado $estado", yaBusco(estado, enMarcha = false) == estado in sinElla)
        espero("con algo en marcha se queda el que hay, en $estado", !yaBusco(estado, enMarcha = true))
    }
}

private fun tecla() {
    espero("sin mandar ninguna, todas son de fuera", !TeclaNuestra.es(100_000))
    TeclaNuestra.mandar(100_000)
    espero("la nuestra no se devuelve durante 1 s", TeclaNuestra.es(100_000) && TeclaNuestra.es(100_999))
    espero("después, sí", !TeclaNuestra.es(101_000))
}

private fun volumen() {
    for (maximo in listOf(1, 15, 25, 30, 100)) {
        espero("0 y 100 son los extremos de $maximo", aPaso(0, maximo) == 0 && aPaso(100, maximo) == maximo)
        for (paso in 0..maximo) espero("$paso de $maximo va y vuelve", aPaso(aValor(paso, maximo), maximo) == paso)
    }
    espero("el paso más cercano", aPaso(50, 15) == 8 && aPaso(49, 15) == 7)
    espero("se contesta el que quedó, no el pedido", aValor(aPaso(50, 15), 15) == 53 && aValor(1, 15) == 7)
    espero("sin pasos no se divide", aValor(3, 0) == 0)
    // Con más pasos que valores, son los valores los que van y vuelven.
    for (valor in 0..100) espero("$valor de 100 va y vuelve", aValor(aPaso(valor, 150), 150) == valor)
    espero("0 y 100, también en la fina", aPaso(0, 150) == 0 && aPaso(100, 150) == 150)
}

private fun escalaFina() {
    val e = EscalaFina()
    // Medidos en el Galaxy: 64 de 150 es el 7 de 15.
    for ((fino, grueso) in listOf(0 to 0, 5 to 0, 5 to 1, 64 to 7, 64 to 6, 150 to 15)) {
        espero("$fino cuadra con $grueso", e.cuadra(fino, grueso, 15))
    }
    for ((fino, grueso) in listOf(-1 to 0, 7 to 7, 100 to 15, 151 to 15)) {
        espero("$fino no cuadra con $grueso", !e.cuadra(fino, grueso, 15))
    }
    espero("a media subida se le cree", e.vale(150, 0, 15, 1_000) && e.vale(150, 15, 15, 1_100))
    espero("y otra vez cuenta de cero", e.vale(150, 0, 15, 5_000) && e.vale(150, 0, 15, 6_999))
    espero("si sigue sin cuadrar, no", !e.vale(150, 0, 15, 7_000))
}

fun main() {
    lista()
    conLaPc()
    enCero()
    aQuienLlegan()
    versiones()
    sinPc()
    otroCliente()
    tecla()
    volumen()
    escalaFina()
    println("bien")
}
