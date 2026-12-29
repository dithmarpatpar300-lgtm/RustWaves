package pe.rustwaves

import android.content.SharedPreferences
import java.lang.reflect.Proxy
import kotlin.random.Random

// La prueba de Redibujo.kt con las ondas de verdad (Onda.kt). Se corre como la de MusicaDeAqui.kt, con el
// `android.jar` del SDK en el classpath: `pe.rustwaves.RedibujoPruebaKt`.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private const val PASO = 0.033f

/** Ajustes sin nada guardado: cada uno da lo de fábrica. */
private fun prepararAjustes() {
    val vacios = Proxy.newProxyInstance(Ajustes::class.java.classLoader, arrayOf(SharedPreferences::class.java)) { _, _, a -> a[1] }
    Ajustes::class.java.getDeclaredField("datos").apply { isAccessible = true }.set(null, vacios)
}

/** Graves, medios y agudos, y el ritmo de cada uno, como los empaqueta Rust. */
private fun onda(graves: Int, medios: Int, agudos: Int) =
    graves.toLong() or (medios.toLong() shl 8) or (agudos.toLong() shl 16) or (12L shl 24) or (30L shl 32) or (60L shl 40)

/** La pantalla: avanza las ondas y apunta cuándo pediría dibujar. */
private class Escena {
    val pulso = Pulso()
    val enlace = Redibujo()
    val luz = Redibujo()
    var oyendo = false
    var enviando = false
    var pide = false
    var pideLuz = false

    fun cuadro(): Boolean {
        pulso.avanzar(PASO)
        pide = enlace.toca(pulso.cambia(oyendo, enviando))
        pideLuz = luz.toca(pulso.brillo >= 0.01f)
        return pide
    }

    fun cuadros(cuantos: Int) = (1..cuantos).count { cuadro() }

    /** Lo que la persona, la PC o la red cambian. La pantalla se repinta entera. */
    fun poner(vivo: Boolean, oye: Boolean, envia: Boolean, desde: Desde = Desde.CELULAR) {
        pulso.vivo = vivo
        pulso.desde = desde
        oyendo = oye
        enviando = envia
        Enlace.oyendo = oye
        Enlace.enviando = envia
        pulso.sonar(oye, envia, desde)
    }

    private fun lado(barrido: Barrido, estela: Estela, alReves: Boolean): List<Float> = buildList {
        for ((de, hasta) in barrido.gris()) if (hasta > de) addAll(listOf(de, hasta, barrido.regreso))
        if (barrido.limpieza >= 1f) return@buildList
        addAll(listOf(barrido.limpieza, barrido.entra))
        for (i in 0..Estela.CUERDA) {
            val u = i / Estela.CUERDA.toFloat()
            for (k in 0..2) add(barrido.enPunto(u) * estela.cuerda(k, if (alReves) 1f - u else u) + 0f)
        }
    }

    /** El borde que baila: quieto por debajo de lo que se pinta. */
    private fun borde(estela: Estela, desde: Int, hay: Boolean): List<Float> {
        val bandas = List(3) { k -> if (hay) (desde until desde + 5).sumOf { estela.banda(k, it).toDouble() }.toFloat() / 5 else 0f }
        return if (bandas.max() * 3 < 0.02f) emptyList() else bandas + pulso.cuadro.toFloat()
    }

    /** Todo lo que decide el dibujo del enlace, como lo usa `Vinculo.onDraw`. */
    fun dibujo(): List<Any> {
        val suena = if (enviando) pulso.envio else pulso.pc
        val sonido = pulso.sonido
        return listOf(
            borde(pulso.voz, Estela.PUNTOS - 5, pulso.vivo),
            if (enviando) borde(pulso.envio, 0, true) else borde(pulso.voz, 0, pulso.vivo),
            borde(suena, Estela.PUNTOS - 5, oyendo || enviando),
            lado(sonido, if (sonido.origen == Desde.PC) pulso.pc else pulso.envio, sonido.origen == Desde.PC),
            lado(pulso, pulso.voz, false),
        )
    }

    fun dibujoLuz(): List<Float> = if (pulso.brillo < 0.01f) emptyList() else listOf(pulso.fuerza, pulso.presente)
}

private fun callar() {
    Enlace.rms = 0f
    Enlace.ondaVoz = 0L
    Enlace.ondaPc = 0L
    Enlace.ondaEnvio = 0L
}

private fun hablar() {
    Enlace.rms = 0.2f
    Enlace.ondaVoz = onda(180, 120, 60)
}

private fun unaVezMas() {
    val r = Redibujo()
    espero("quieto desde el principio, nada", !r.toca(false))
    espero("mientras cambia, sí", r.toca(true) && r.toca(true))
    espero("al parar, una vez más", r.toca(false))
    espero("y ya no", !r.toca(false) && !r.toca(false))
}

private fun hablandoYCallado() {
    callar()
    val e = Escena()
    e.poner(vivo = true, oye = false, envia = false)
    espero("al encender, la línea entra", e.cuadro())
    e.cuadros(60)
    espero("encendido y callado no se pide ni un cuadro", e.cuadros(300) == 0 && !e.pideLuz)
    hablar()
    espero("con la primera voz se pide ya", e.cuadro())
    espero("y todos mientras se habla", e.cuadros(90) == 90 && e.pideLuz)
    callar()
    val bajada = e.cuadros(400)
    espero("al callar sigue lo que tarda en llegar a la PC: $bajada", bajada in Estela.PUNTOS..150)
    espero("y se queda quieto", e.cuadros(300) == 0 && !e.pideLuz)
    espero("el final es una línea sin ondas", (0..20).all { u -> (0..2).all { e.pulso.voz.cuerda(it, u / 20f) == 0f } })
}

private fun oyendoYEnviando() {
    for (envia in listOf(false, true)) {
        callar()
        val e = Escena()
        e.poner(vivo = false, oye = !envia, envia = envia)
        e.cuadros(60)
        espero("sin que suene nada, quieto", e.cuadros(100) == 0)
        if (envia) Enlace.ondaEnvio = onda(200, 90, 30) else Enlace.ondaPc = onda(200, 90, 30)
        espero("en cuanto suena, se pide", e.cuadros(90) == 90)
        callar()
        e.cuadros(150)
        espero("y al callar se queda quieto", e.cuadros(100) == 0)
    }
}

private fun apagar() {
    for (desde in Desde.entries) {
        callar()
        hablar()
        val e = Escena()
        e.poner(vivo = true, oye = false, envia = false)
        e.cuadros(90)
        e.poner(vivo = false, oye = false, envia = false, desde = desde)
        var pedidos = 0
        while (e.pulso.animando) {
            espero("se limpia y vuelve la línea gris, sin saltarse ni uno ($desde)", e.cuadro())
            pedidos++
        }
        // 1,4 s de limpieza, una pausa y medio segundo de regreso.
        espero("hasta el final: $pedidos", pedidos in 55..70)
        espero("la línea gris vuelve entera", e.pulso.gris() == listOf(0f to 1f))
        espero("y nada más", e.cuadros(100) <= 1 && e.cuadros(100) == 0)
    }
}

/** Lo que importa: si un cuadro se vería distinto que el anterior, se pide. Con mil enredos al azar, siempre los mismos. */
private fun nuncaSeOlvidaNada() {
    var iguales = 0
    for (semilla in 1..60) {
        val azar = Random(semilla)
        callar()
        val e = Escena()
        var antes = e.dibujo()
        var antesLuz = e.dibujoLuz()
        repeat(500) {
            if (azar.nextInt(40) == 0) {
                val oye = azar.nextInt(3) == 0
                e.poner(azar.nextBoolean(), oye, !oye && azar.nextInt(3) == 0, Desde.entries[azar.nextInt(3)])
                // Aquí se repinta entera.
                antes = e.dibujo()
                antesLuz = e.dibujoLuz()
            }
            if (azar.nextInt(25) == 0) {
                val calla = azar.nextInt(3) > 0
                fun algo() = if (calla) 0L else onda(azar.nextInt(256), azar.nextInt(256), azar.nextInt(256))
                Enlace.ondaVoz = algo()
                Enlace.ondaPc = algo()
                Enlace.ondaEnvio = algo()
                Enlace.rms = if (calla) 0f else azar.nextFloat() / 2
            }
            e.cuadro()
            val ahora = e.dibujo()
            val ahoraLuz = e.dibujoLuz()
            espero("semilla $semilla, cuadro $it: el enlace cambió y no se pidió", e.pide || ahora == antes)
            espero("semilla $semilla, cuadro $it: la luz cambió y no se pidió", e.pideLuz || ahoraLuz == antesLuz)
            if (!e.pide) iguales++
            antes = ahora
            antesLuz = ahoraLuz
        }
    }
    espero("y algo se ahorra: $iguales de 30000", iguales > 3_000)
}

fun main() {
    prepararAjustes()
    unaVezMas()
    hablandoYCallado()
    oyendoYEnviando()
    apagar()
    nuncaSeOlvidaNada()
    println("bien")
}
