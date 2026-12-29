package pe.rustwaves

import android.content.SharedPreferences
import java.io.File
import java.lang.reflect.Proxy
import kotlin.math.min
import kotlin.random.Random

// Redibujo.kt y Pulso (Onda.kt) con secuencias de pasos: las raras de abajo y otras al azar, siempre las mismas. Se
// corre como la de RedibujoPrueba.kt: `pe.rustwaves.RedibujoSecuenciasPruebaKt [cuántas al azar] [semilla] [archivo con más]`.
// El reloj es un número: nada espera. El latido y la mirada son una copia de Pantalla.kt y [Linea], de Vinculo, que sin
// Android no se puede crear: si allí cambian, aquí también.

/** Una regla que no se cumplió. `conocido`: ya apuntado, no hace fallar la prueba. */
private class DibujoRoto(regla: String, val conocido: Boolean = false) : Exception(regla)

private const val CUADRO = 33L
private const val LENTO = 250L

/** Lo que tarda en dibujarse lo pedido. */
private const val PINTAR = 8L

private var reloj = 0L

/** Los ajustes, en memoria. */
private val guardado = mutableMapOf<String, Any?>()

private fun prepararAjustes() {
    val cargador = Ajustes::class.java.classLoader
    lateinit var editor: Any
    editor = Proxy.newProxyInstance(cargador, arrayOf(SharedPreferences.Editor::class.java)) { _, que, a ->
        if (que.name.startsWith("put")) guardado[a[0] as String] = a[1]
        if (que.name == "apply") null else editor
    }
    val datos = Proxy.newProxyInstance(cargador, arrayOf(SharedPreferences::class.java)) { _, que, a ->
        if (que.name == "edit") editor else guardado.getOrDefault(a[0] as String, a[1])
    }
    Ajustes::class.java.getDeclaredField("datos").apply { isAccessible = true }.set(null, datos)
}

/** Lo que decide un dibujo, en un número. */
private class Huella {
    var suma = 17L
        private set

    fun mas(x: Float) {
        // Cero y menos cero se dibujan igual.
        suma = suma * 1_000_003 + (x + 0f).toRawBits()
    }

    fun mas(si: Boolean) = mas(if (si) 1f else 2f)
}

/** De Vinculo, lo que decide cuándo cambia y lo que se ve. */
private class Linea(private val pulso: Pulso) {
    var oyendo = false
    var enviando = false
    var sube = false
    var enlazado = true
    var buscando = false
    var encendido = false
    private var unida = -LENTO * 100
    private var porUnir = false

    fun unir() {
        unida = reloj
        porUnir = true
    }

    fun avanzar() {
        if (unido == 1f) porUnir = false
    }

    /** Al volver la PC, la línea entera va ganando a la de trazos. */
    val unido get() = min(1f, (reloj - unida) / UNIR.toFloat())
    val moviendo get() = buscando || porUnir
    val cambia get() = moviendo || pulso.cambia(oyendo, enviando)

    fun huella(): Long {
        val h = Huella()
        listOf(oyendo || enviando, sube, buscando, encendido).forEach(h::mas)
        borde(h, pulso.voz, Estela.PUNTOS - 5, pulso.vivo)
        if (sube) borde(h, pulso.envio, 0, true) else borde(h, pulso.voz, 0, pulso.vivo)
        borde(h, if (enviando) pulso.envio else pulso.pc, Estela.PUNTOS - 5, oyendo || enviando)
        // Las luces de la búsqueda van con el reloj.
        if (buscando) h.mas(reloj.toFloat())
        val sonido = pulso.sonido
        lado(h, sonido, if (sonido.origen == Desde.PC) pulso.pc else pulso.envio, sonido.origen == Desde.PC)
        lado(h, pulso, pulso.voz, false)
        return h.suma
    }

    /** El borde que baila: quieto por debajo de lo que se pinta. */
    private fun borde(h: Huella, estela: Estela, desde: Int, hay: Boolean) {
        if (!hay) return
        val bandas = FloatArray(3) { k -> (desde until desde + 5).fold(0f) { suma, i -> suma + estela.banda(k, i) } / 5 }
        if (min(1f, bandas.max() * 3) < 0.02f) return
        bandas.forEach(h::mas)
        h.mas(pulso.cuadro.toFloat())
    }

    private fun lado(h: Huella, barrido: Barrido, estela: Estela, alReves: Boolean) {
        val grises = barrido.gris().filter { (de, hasta) -> hasta > de }
        for ((de, hasta) in grises) {
            h.mas(de)
            h.mas(hasta)
            h.mas(barrido.regreso)
        }
        if (grises.isNotEmpty()) h.mas(if (enlazado) unido else -1f)
        if (barrido.limpieza >= 1f) return
        h.mas(barrido.limpieza)
        h.mas(barrido.entra)
        for (i in 0..Estela.CUERDA step 8) {
            val u = i / Estela.CUERDA.toFloat()
            for (k in 0..2) h.mas(barrido.enPunto(u) * estela.cuerda(k, if (alReves) 1f - u else u))
        }
    }
}

/** Una mancha con menos que esto no se pinta. */
private const val TENUE = 0.01f

/** La luz de fondo, como la de Onda.kt. */
private class Fondo(private val pulso: Pulso) {
    val pinta get() = Ajustes.luz && pulso.brillo >= TENUE

    fun huella(): Long {
        val h = Huella()
        if (!pinta) return h.suma
        h.mas(pulso.fuerza)
        h.mas(pulso.presente)
        return h.suma
    }
}

private enum class Pc { ESTA, PERDIDA, CERRADA }

/** Lo que la pantalla ve cada vez que mira. */
private data class Vista(
    val pc: Pc,
    val hablando: Boolean,
    val buscando: Boolean,
    val oyendo: Boolean,
    val enviando: Boolean,
    val nada: Boolean,
)

private class EscenaLarga {
    private val pulso = Pulso()
    private val linea = Linea(pulso)
    private val fondo = Fondo(pulso)
    private val enLinea = Redibujo()
    private val enFondo = Redibujo()

    // Lo que pasa de verdad; la pantalla lo sabe al mirar.
    private var pc = Pc.ESTA
    private var mic = false
    private var busca = false
    private var nada = false
    private var hoja = false
    private var vista: Vista? = null
    private var mirado = 0L
    private var ultimo = 0L
    private var espera = LENTO
    private var pideLinea = false
    private var pideFondo = false

    /** Lo último que se dibujó. */
    private var enPantalla = 0L
    private var enPantallaFondo = 0L
    private var brillo = 0f

    /** Cuántas veces seguidas se pidió dibujar lo mismo. */
    private var deMas = 0
    var pedidos = 0
        private set
    var cuadros = 0
        private set

    init {
        guardado.clear()
        reloj = 100_000
        Enlace.oyendo = false
        Enlace.enviando = false
        callar()
        sonar(0)
        refrescar()
        dibujar()
    }

    private fun onda(alto: Int) = alto.toLong() or (alto * 2L / 3 shl 8) or (alto / 3L shl 16) or (12L shl 24) or (30L shl 32) or (60L shl 40)

    private fun callar() = decir(0, 0f)

    private fun decir(alto: Int, nivel: Float) {
        Enlace.ondaVoz = onda(alto)
        Enlace.rms = nivel
    }

    private fun sonar(alto: Int) {
        Enlace.ondaPc = onda(alto)
        Enlace.ondaEnvio = onda(alto)
    }

    // --- Lo de Pantalla.kt. ---

    private fun refrescar() {
        mirado = 0
        ultimo = reloj
        latido()
    }

    private fun latido() {
        if (reloj - mirado >= LENTO) mirar()
        val moviendo = (pulso.animando || Enlace.oyendo || Enlace.enviando || linea.moviendo) && !hoja
        if (moviendo) {
            pulso.avanzar(min(0.1f, (reloj - ultimo) / 1000f))
            if (enFondo.toca(fondo.pinta)) pideFondo = true
            if (enLinea.toca(linea.cambia)) pideLinea = true
            linea.avanzar()
        }
        ultimo = reloj
        espera = if (moviendo) CUADRO else LENTO
    }

    private fun mirar() {
        mirado = reloj
        val nueva = Vista(pc, mic, busca, Enlace.oyendo, Enlace.enviando, nada)
        val antes = vista
        if (nueva == antes) return
        if (nueva.pc == Pc.ESTA && antes != null && (antes.pc != Pc.ESTA || antes.buscando)) {
            linea.unir()
        }
        vista = nueva
        pintar(nueva)
    }

    private fun pintar(v: Vista) {
        pulso.vivo = v.pc == Pc.ESTA && v.hablando
        pulso.desde = when (v.pc) {
            Pc.CERRADA -> Desde.PC
            Pc.PERDIDA -> Desde.AMBOS
            Pc.ESTA -> Desde.CELULAR
        }
        linea.enlazado = v.pc == Pc.ESTA
        linea.buscando = v.buscando
        linea.encendido = v.hablando
        linea.oyendo = v.oyendo
        linea.enviando = v.enviando
        linea.sube = v.enviando && linea.enlazado && !v.nada
        val corta = when {
            v.pc == Pc.CERRADA -> Desde.PC
            !linea.enlazado -> Desde.AMBOS
            v.enviando -> Desde.CELULAR
            else -> Desde.PC
        }
        pulso.sonar(v.oyendo, linea.sube, corta)
        pideFondo = true
        pideLinea = true
    }

    // --- Lo que se comprueba. ---

    /** Lo pedido se dibuja un poco después; lo no pedido tiene que verse igual que lo último dibujado. */
    private fun dibujar() {
        val eraLinea = enPantalla
        if (pideLinea) {
            reloj += PINTAR
            enPantalla = linea.huella()
            reloj -= PINTAR
            pedidos++
        } else if (!hoja && linea.huella() != enPantalla) {
            throw DibujoRoto("la línea cambió sin pedir cuadro")
        }
        if (pideFondo) {
            enPantallaFondo = fondo.huella()
            brillo = pulso.brillo
        } else if (!hoja && fondo.huella() != enPantallaFondo) {
            // Encendida en los ajustes justo cuando se iba: queda un resto que no se distingue del negro.
            if (brillo < 2 * TENUE) throw DibujoRoto("un resto de luz invisible se queda", conocido = true)
            throw DibujoRoto("la luz cambió sin pedir cuadro")
        }
        // Una onda ya invisible tarda en irse del todo: con la reacción suave, unos 75 cuadros.
        deMas = if (pideLinea && enPantalla == eraLinea) deMas + 1 else 0
        if (deMas > 80) throw DibujoRoto("se pide y se pide sin que cambie nada")
        pideLinea = false
        pideFondo = false
        cuadros++
    }

    private fun cuadro(tarde: Long = 0) {
        reloj += espera + tarde
        latido()
        dibujar()
    }

    private fun mirarYa() {
        refrescar()
        dibujar()
    }

    fun paso(cual: String) {
        when (cual) {
            "cuadro" -> cuadro()
            "cinco" -> repeat(5) { cuadro() }
            "treinta" -> repeat(30) { cuadro() }
            "tarde" -> cuadro(tarde = 700)
            "mira" -> mirarYa()
            "mic" -> mic = !mic
            "habla" -> decir(220, 0.25f)
            "susurra" -> decir(3, 0.005f)
            "calla" -> callar()
            "oye" -> {
                Enlace.oyendo = !Enlace.oyendo
                Enlace.enviando = false
            }
            "envia" -> {
                Enlace.enviando = !Enlace.enviando
                Enlace.oyendo = false
            }
            "nada" -> nada = !nada
            "suena" -> sonar(200)
            "silencio" -> sonar(0)
            "pierde" -> pc = Pc.PERDIDA
            "pc" -> {
                pc = Pc.ESTA
                busca = false
            }
            "apagapc" -> {
                pc = Pc.CERRADA
                mic = false
                Enlace.oyendo = false
                Enlace.enviando = false
            }
            "busca" -> busca = pc != Pc.ESTA && !busca
            "hoja" -> {
                hoja = true
            }
            "quita" -> if (hoja) {
                hoja = false
                mirarYa()
            }
            "viva" -> Ajustes.reaccion = (Ajustes.reaccion + 1) % 3
            "luz" -> {
                Ajustes.luz = !Ajustes.luz
                pideFondo = true
                pideLinea = true
                dibujar()
            }
            "quieto" -> quieto()
            else -> error("ese paso no existe: $cual")
        }
    }

    /** Hasta que nada cambie. Buscando, o con música, no acaba nunca. */
    private fun quieto() {
        var iguales = 0
        repeat(260) {
            val antes = pedidos
            cuadro()
            iguales = if (pedidos == antes) iguales + 1 else 0
            // Más de lo que tarda en volver a mirar.
            if (iguales == 10) return
        }
    }

    fun acabar() {
        paso("quita")
        paso("calla")
        paso("silencio")
        busca = false
        quieto()
        val antes = pedidos
        repeat(5) { cuadro() }
        if (pedidos != antes) throw DibujoRoto("callado y quieto se sigue pidiendo")
    }
}

private val PASOS = listOf(
    "cuadro", "cinco", "treinta", "tarde", "mira", "mic", "habla", "susurra", "calla", "oye", "envia", "nada", "suena",
    "silencio", "pierde", "pc", "apagapc", "busca", "hoja", "quita", "viva", "luz", "quieto",
)

/** Al azar pasa más el tiempo. */
private val AL_AZAR = PASOS + List(6) { "cuadro" } + List(5) { "cinco" } + List(2) { "mira" } + List(2) { "pc" }

private var cuadros = 0L
private var pedidos = 0L

/** La regla que se rompe, o `null`. */
private fun correr(pasos: List<String>): DibujoRoto? {
    val escena = EscenaLarga()
    return try {
        pasos.forEach(escena::paso)
        escena.acabar()
        null
    } catch (e: DibujoRoto) {
        e
    } finally {
        cuadros += escena.cuadros
        pedidos += escena.pedidos
    }
}

/** Los pasos que bastan para romper la misma regla. */
private fun reducir(pasos: List<String>, regla: String?): List<String> {
    var quedan = pasos
    var i = 0
    while (i < quedan.size) {
        val sin = quedan.filterIndexed { j, _ -> j != i }
        if (correr(sin)?.message == regla) {
            quedan = sin
            i = 0
        } else {
            i++
        }
    }
    return quedan
}

/** Las que ven más reglas rotas a propósito, de las que propuso Muse Ember. */
private val RARAS = """
    mic habla cuadro calla cuadro quieto
    mira mic habla cinco calla quieto
    oye suena cuadro silencio mira quieto
    mic oye suena envia cinco oye nada tarde mira quieto
    mic oye cinco cuadro envia cinco cuadro mira cuadro suena cinco cuadro silencio treinta quieto nada cuadro mira cuadro quieto
    apagapc cuadro pc cuadro mira quieto
    busca busca busca busca oye cuadro mira cuadro pierde cuadro mira cuadro busca cuadro mira cuadro quieto pc cuadro quieto
    apagapc tarde busca cuadro cinco mira pc tarde cuadro cuadro oye mira suena envia tarde cuadro luz cinco quieto mira cuadro
    viva luz habla mic tarde cinco calla mira hoja susurra viva quita cuadro mira treinta mic habla cuadro quieto
    mic habla pierde hoja cinco pc treinta quita tarde mira calla quieto
    pierde cuadro hoja pc cinco quita
    pierde cuadro pc cuadro tarde
""".trimIndent().lines()

fun main(args: Array<String>) {
    prepararAjustes()
    val cuantas = args.getOrNull(0)?.toInt() ?: 2_000
    val azar = Random(args.getOrNull(1)?.toInt() ?: 71)
    val pedidas = RARAS + (args.getOrNull(2)?.let { File(it).readLines() } ?: emptyList())
    val rotas = linkedMapOf<String, List<String>>()
    var conocidas = 0
    fun probar(pasos: List<String>) {
        val rota = correr(pasos) ?: return
        val regla = rota.message.orEmpty()
        if (rota.conocido) conocidas++
        val clave = if (rota.conocido) "conocido: $regla" else regla
        val corta = if (clave in rotas) return else reducir(pasos, regla)
        rotas[clave] = corta
    }
    for (linea in pedidas) probar(linea.trim().split(' '))
    repeat(cuantas) { probar(List(azar.nextInt(4, 31)) { AL_AZAR[azar.nextInt(AL_AZAR.size)] }) }
    if (args.isNotEmpty()) {
        println("${pedidas.size} escritas, $cuantas al azar, $cuadros cuadros, $pedidos pedidos, $conocidas cortadas por lo conocido")
        for ((regla, pasos) in rotas) println("$regla: ${pasos.joinToString(" ")}")
    }
    val nuevas = rotas.filterKeys { !it.startsWith("conocido") }
    if (nuevas.isNotEmpty()) throw AssertionError(nuevas.map { (regla, pasos) -> "$regla: ${pasos.joinToString(" ")}" }.joinToString("\n"))
    println("bien")
}
