package pe.rustwaves

import pe.rustwaves.AvisoTraspaso.Codigo
import pe.rustwaves.ClaseCodigo.Barras
import pe.rustwaves.ClaseCodigo.Qr

// La prueba de LeerCodigo.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun de(crudo: String?, clase: ClaseCodigo = Qr, wifi: RedLeida? = null) = LeerCodigo.de(crudo, clase, wifi)

private fun aviso(crudo: String?, wifi: RedLeida? = null) = (de(crudo, wifi = wifi) as? PorEnviar.Dicho)?.que

private fun texto(crudo: String?, wifi: RedLeida? = null) = de(crudo, wifi = wifi) as? PorEnviar.Texto

private fun textos() {
    for (dicho in listOf("Equipo 14 · Laboratorio 2", "https://museo.gob.pe/sala-3/audio", " con espacios \n", "ñ🎂".repeat(2000))) {
        val que = texto(dicho)
        espero("sale entero y sin tapar", que?.texto == dicho && !que.privado && !que.copiado)
        espero("con su clase, y no es de un wifi", que?.leido?.clase == Qr && que.leido?.wifi == null)
    }
    val barras = de("0786123045678", Barras) as? PorEnviar.Texto
    espero("un número conserva sus ceros", barras?.texto == "0786123045678" && !barras.privado && barras.leido?.clase == Barras)
}

private fun sinTexto() {
    for (nada in listOf(null, "", "   ", " \t\n\u00A0", "\u0000\u0007 \u001B")) espero("sin nada que leer, se dice", aviso(nada) == Codigo.SinTexto)
}

private fun deEmparejar() {
    for (invitacion in listOf("rustwaves1|a|b", "  RUSTWAVES1|", "\u0000rustwaves1|a", "rustwaves2|x", "rustwaves1", "RustWaves9")) {
        espero("ni se enseña ni se envía, valga o no", aviso(invitacion) == Codigo.DeEmparejar)
    }
    espero("tampoco si Google dice que es un wifi", aviso("rustwaves1|a", RedLeida("Casa", "secreta")) == Codigo.DeEmparejar)
    for (otro in listOf("rustwaves.pe", "RustWaves es un programa", "rustwaves", "mira rustwaves1|", "https://rustwaves1.pe")) {
        espero("lo que solo se parece es un texto", texto(otro)?.texto == otro)
    }
}

private fun wifi() {
    val crudo = "WIFI:T:WPA;S:Casa;P:cl;ave 1;;"
    val que = texto(crudo, RedLeida("Ca\u202Esa\u0000", " cl;ave 1"))
    espero("sale solo la clave, letra por letra", que?.texto == " cl;ave 1")
    espero("tapada", que?.privado == true)
    espero("y se dice de qué red, limpia", que?.leido?.wifi == "Casa" && que.leido?.clase == Qr)
    espero("sin nombre, vacío", texto(crudo, RedLeida(null, "x"))?.leido?.wifi == "")
}

private fun wifiSinClave() {
    for (clave in listOf(null, "")) espero("no se envía nada", aviso("WIFI:S:Casa;;", RedLeida("Casa", clave)) == Codigo.SinClave)
    for (raro in listOf("WIFI:S:Casa;P:secreta;;", "  wifi:s:Casa")) espero("uno que Google no entendió, tampoco", aviso(raro) == Codigo.SinClave)
    espero("hablar de un wifi no lo es", texto("wifi gratis")?.privado == false)
}

private fun secretos() {
    for (uno in listOf("otpauth://totp/Ana?secret=ABC", "OTPAUTH://totp/x", " otpauth://hotp/x", "otpauth-migration://offline?data=x")) {
        val que = texto(uno)
        espero("va tapado y entero", que?.texto == uno && que.privado)
        espero("y no es de un wifi", que?.leido != null && que.leido?.wifi == null)
    }
    for (otro in listOf("https://a.pe/otpauth:", "otpauth es un formato")) espero("solo si empieza así", texto(otro)?.privado == false)
}

/** Un secreto de más de 1000 letras no se envía: se dice al leerlo, no después de «Enviar igual». */
private fun secretoLargo() {
    val inicio = "otpauth-migration://offline?data="
    // El último cuenta como una letra, aunque ocupe dos.
    fun con(letras: Int) = inicio + "x".repeat(letras - inicio.length - 1) + "🎂"
    fun larga(que: PorEnviar) = ((que as? PorEnviar.Dicho)?.que as? AvisoTraspaso.NoSalio)?.porQue == NoSalio.ClaveLarga
    espero("con 1000 cabe", texto(con(1000))?.let { it.texto == con(1000) && it.privado } == true)
    espero("con 1001 ya no, y se dice", larga(de(con(1001))))
    val red = { letras: Int -> de("WIFI:S:Casa;;", wifi = RedLeida("Casa", "x".repeat(letras))) }
    espero("la clave de un wifi, igual", red(1000) is PorEnviar.Texto && larga(red(1001)))
}

/** Nada de lo leído puede acabar en un registro. */
private fun callado() {
    val red = RedLeida("Casa", "secreta")
    val que = texto("WIFI:S:Casa;P:secreta;;", red)!!
    for (cosa in listOf(red, que, que.leido, de("secreta"), de("Casa", Barras))) {
        espero("no dice lo que lleva", "secreta" !in "$cosa" && "Casa" !in "$cosa")
    }
}

fun main() {
    textos()
    sinTexto()
    deEmparejar()
    wifi()
    wifiSinClave()
    secretos()
    secretoLargo()
    callado()
    println("LeerCodigo: bien")
}
