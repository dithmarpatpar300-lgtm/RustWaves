package pe.rustwaves

// La prueba de lo que se dice en Numero.kt, sin dibujarlo. Se corre como la de MusicaDeAqui.kt.

private fun igual(cual: String, es: Any?, debe: Any?) {
    if (es != debe) throw AssertionError("$cual: «$es» y no «$debe»")
}

/** Como lo da Rust: el número abajo y, encima, los milisegundos que quedan. */
private fun deRust(numero: Int, quedan: Long) = quedan shl 16 or numero.toLong()

private fun elNumero() {
    igual("las cuatro cifras", cifras(deRust(4821, 48_000)), "4821")
    igual("con sus ceros delante", cifras(deRust(42, 48_000)), "0042")
    igual("también si es todo ceros", cifras(deRust(0, 0)), "0000")
    igual("el más alto", cifras(deRust(9999, 60_000)), "9999")
}

private fun elMinuto(ingles: Boolean) {
    fun dicho(resto: String) = if (ingles) "$resto left" else "Quedan $resto"
    igual("los segundos", quedan(deRust(4821, 48_000)), dicho("0:48"))
    igual("con su cero", quedan(deRust(4821, 7_900)), dicho("0:07"))
    igual("el minuto entero", quedan(deRust(9999, 60_000)), dicho("1:00"))
    igual("se acabó y la PC aún no lo dijo", quedan(deRust(9999, 0)), dicho("0:00"))
}

private fun losMotivos(vararg titulos: String) {
    // En el orden de los números de `Nativo.emparejar`.
    for ((i, titulo) in titulos.withIndex()) igual("motivo ${i + 1}", NoEntro.de("${i + 1}")?.dicho()?.first, titulo)
    igual("si se canceló no se dice nada", NoEntro.de("7"), null)
    igual("ni con algo que no es un motivo", NoEntro.de("x") ?: NoEntro.de("0"), null)
}

fun main() {
    val ingles = Ajustes::class.java.getDeclaredField("ingles").apply { isAccessible = true }
    elNumero()
    elMinuto(false)
    losMotivos(
        "Tu PC no te dejó entrar", "Se acabó el tiempo", "Ese código ya no sirve",
        "Otro celular leyó ese código antes", "Tu PC no pudo guardarte", "Se cortó la conexión con tu PC",
    )
    ingles.setBoolean(null, true)
    elMinuto(true)
    losMotivos(
        "Your PC didn't let you in", "Time ran out", "That code no longer works",
        "Another phone scanned that code first", "Your PC couldn't save you", "The connection to your PC was lost",
    )
    println("bien")
}
