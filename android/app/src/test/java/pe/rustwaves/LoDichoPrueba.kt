package pe.rustwaves

// La prueba de LoDicho.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt,
// con la app ya compilada en el classpath: de ahí sale `Bateria`.
// (`android\app\build\intermediates\built_in_kotlinc\debug\compileDebugKotlin\classes`).

private const val MIN = 60_000L

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun reloj() {
    val oido = Dicho("r", Bateria(40, true), 10 * MIN, listOf(8 * MIN to 39, 10 * MIN to 40))
    // Se cierra la app, el reloj sale del cargador y se vuelve a los 2 minutos.
    val desde = 12 * MIN
    espero("al volver enseguida aún se le cree", oido.dudar(desde, desde) === oido)
    espero("y hasta los 5 minutos", oido.dudar(desde, 15 * MIN - 1) === oido)
    val dudado = oido.dudar(desde, 15 * MIN)
    espero("a los 5 minutos ya no carga", !dudado.bateria.cargando)
    espero("ni tiene de dónde sacar lo que falta", dudado.subidas.isEmpty())
    espero("queda su carga, de quién y de cuándo", dudado.bateria.carga == 40 && dudado.direccion == "r" && dudado.cuando == 10 * MIN)
    espero("dudar otra vez no cambia nada", dudado.dudar(desde, 60 * MIN) === dudado)
    espero("si se le está oyendo cargar, no se toca", oido.dudar(10 * MIN, 600 * MIN) === oido)
}

private fun estuches() {
    val e = Estuches()
    e.anotar("a", Bateria(80, true), 10)
    e.anotar("b", Bateria(30, false), 10)
    espero("oído ahora, con su rayo", e.de("a", 10, 20) == Bateria(80, true))
    espero("de antes, la carga sin el rayo", e.de("a", 11, 20) == Bateria(80, false) && e.de("b", 11, 20) == Bateria(30, false))
    espero("y así casi una hora", e.de("a", 11, 10 + 60 * MIN - 1) == Bateria(80, false))
    espero("de hace una hora ya no se dice: pudo llenarse", e.de("a", 11, 10 + 60 * MIN) == null)
    espero("aunque se haya vuelto a la app mucho después", e.de("b", 600 * MIN, 600 * MIN) == null)
    espero("si se le está oyendo, vale lo último que dijo", e.de("a", 10, 600 * MIN) == Bateria(80, true))
    e.anotar("a", Bateria(81, true), 12)
    espero("si vuelve a hablar, vuelve el rayo", e.de("a", 11, 20) == Bateria(81, true))
    e.dejar(setOf("a", "c"))
    espero("el que se desconecta se borra", e.de("b", 0, 20) == null)
    espero("los demás se quedan", e.de("a", 0, 20) == Bateria(81, true))
    e.anotar("a", null, 13)
    espero("si dice que no la sabe, tampoco se sabe aquí", e.de("a", 0, 20) == null)
    e.anotar("a", Bateria(50, false), 14)
    e.dejar(emptySet())
    espero("al apagar el Bluetooth no queda ninguno", e.de("a", 0, 20) == null)
}

private fun permiso() {
    for (android in 29..30) {
        espero("en $android no basta con lo concedido al instalar", !puedeMirarAparatos(android, concedido = true, tocado = false))
        espero("en $android vale el toque", puedeMirarAparatos(android, concedido = true, tocado = true))
    }
    for (android in 31..37) {
        espero("en $android manda el permiso", puedeMirarAparatos(android, concedido = true, tocado = false))
        espero("en $android el toque no lo reemplaza", !puedeMirarAparatos(android, concedido = false, tocado = true))
    }
}

fun main() {
    reloj()
    estuches()
    permiso()
    println("bien")
}
