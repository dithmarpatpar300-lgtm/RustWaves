package pe.rustwaves

// La prueba de ReglasTraspaso.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt.

private const val GB = 1L shl 30

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun autoridades() {
    val propia = { a: String? -> ReglasTraspaso.esPropia(a, "pe.rustwaves") }
    espero("la nuestra", propia("pe.rustwaves") && propia("pe.rustwaves.foto"))
    espero("con usuario delante es la misma", propia("0@pe.rustwaves.foto"))
    espero("y con dos arrobas vale lo último, como en Android", propia("otra@0@pe.rustwaves.foto"))
    espero("sin mirar mayúsculas", propia("PE.RustWaves.foto"))
    espero("sin autoridad no se le cree", propia(null) && propia("") && propia("0@"))
    espero("la de otra app pasa", !propia("media") && !propia("0@media"))
    espero("una que solo empieza igual es de otra", !propia("pe.rustwavesotra.foto"))
}

private fun nombres() {
    val limpio = ReglasTraspaso::limpio
    espero("uno normal no cambia", limpio("Cumpleaños de Ana 🎂.jpg") == "Cumpleaños de Ana 🎂.jpg")
    espero("solo el último trozo", limpio("../../datos/claves.xml") == "claves.xml" && limpio("C:\\Inicio\\a.exe") == "a.exe")
    espero("sin controles ni lo que da la vuelta al nombre", limpio("a\u0000b\nc\u202Egpj.exe") == "abcgpj.exe")
    espero("sin invisibles", limpio("fo\u200Bto\uFEFF.jpg") == "foto.jpg")
    espero("los espacios, de a uno", limpio("  foto.jpg \u00A0\t   .exe ") == "foto.jpg .exe")
    espero("sin nada que se vea queda vacío", limpio("") == "" && limpio("carpeta/") == "" && limpio("\u200B \u202E") == "")
    espero("media letra se quita", limpio("a\uD83D.jpg") == "a.jpg")

    val largo = limpio("ñ".repeat(500) + ".jpg")
    espero("uno largo se recorta y conserva su final", largo == "ñ".repeat(98) + ".jpg")
    val emojis = limpio("🎂".repeat(300))
    espero("se corta por letras enteras", emojis == "🎂".repeat(50))
    espero("un final que no lo es no se conserva", limpio("a." + "b".repeat(500)).length == 200)
    espero("limpiar dos veces da lo mismo", limpio(largo) == largo && limpio(emojis) == emojis)
    val corte = limpio("a".repeat(195) + " " + "b".repeat(50) + ".jpg")
    espero("no queda un espacio donde se cortó", corte == "a".repeat(195) + ".jpg" && limpio(corte) == corte)
}

private fun redes() {
    val red = ReglasTraspaso::red
    espero("una barra es parte del nombre", red("Casa/5G") == "Casa/5G" && red("a\\b") == "a\\b")
    espero("sin invisibles ni lo que da la vuelta al texto", red(" Ca\u202Es\u200Ba\u0000 \n") == "Casa")
    espero("sin nombre, vacío", red(null) == "" && red(" \u200B") == "")
    espero("hasta 32 bytes, por letras enteras", red("🎂".repeat(9)) == "🎂".repeat(8) && red("a" + "🎂".repeat(9)) == "a" + "🎂".repeat(7))
    espero("no queda un espacio donde se cortó", red("a".repeat(31) + " b") == "a".repeat(31))
}

private fun finales() {
    val final = ReglasTraspaso::finalDe
    espero("tras el último punto y en minúsculas", final("Playa.tar.GZ") == "gz")
    espero("sin punto no hay", final("LEEME") == null && final("a.") == null)
    espero("uno escondido no es un final", final(".jpg") == null)
}

private fun repetidos() {
    espero("la hora va antes del final", ReglasTraspaso.conHora("Playa.jpg", "09.00.12") == "Playa 09.00.12.jpg")
    espero("aunque sus minúsculas midan otra cosa", ReglasTraspaso.conHora("a.İ", "09.00.12") == "a 09.00.12.İ")
    espero("sin final, detrás", ReglasTraspaso.conHora("LEEME", "09.00.12") == "LEEME 09.00.12")
}

private fun topes() {
    val tope = ReglasTraspaso::tope
    espero("cien caben", tope(List(100) { 1L }) == null)
    espero("ciento uno no", tope(List(101) { 1L }) == Tope.Demasiados)
    espero("2 GB justos caben", tope(listOf(2 * GB)) == null)
    espero("uno más no", tope(listOf(2 * GB + 1)) == Tope.MuyGrande)
    espero("4 GB entre todos caben", tope(listOf(2 * GB, 2 * GB)) == null)
    espero("uno más no", tope(listOf(2 * GB, 2 * GB, 1)) == Tope.MuyGrande)
    espero("la suma no da la vuelta", tope(listOf(Long.MAX_VALUE, Long.MAX_VALUE)) == Tope.MuyGrande)
    espero("uno vacío vale", tope(listOf(0L)) == null)
}

private fun espacio() {
    val falta = ReglasTraspaso::falta
    espero("tiene que quedar 1 GB", falta(3 * GB, 2 * GB) == 0L && falta(3 * GB - 1, 2 * GB) == 1L)
    espero("con sitio de sobra no falta nada", falta(9 * GB, 1) == 0L)
    espero("sin espacio, ni uno vacío", falta(GB - 1, 0) == 1L && falta(0, 0) == GB)
}

private fun toques() {
    val vale = ReglasTraspaso::valeElToque
    espero("recién puesto no", !vale(1000, 1000) && !vale(1000, 1499))
    espero("a los 500 ms sí", vale(1000, 1500) && vale(1000, 60_000))
}

fun main() {
    toques()
    autoridades()
    nombres()
    redes()
    finales()
    repetidos()
    topes()
    espacio()
    println("bien")
}
