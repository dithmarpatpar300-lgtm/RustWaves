package pe.rustwaves

import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import kotlin.random.Random

// Captura.kt (Captura y Duena) con secuencias de pasos: las raras de abajo y otras al azar, siempre las mismas. Se corre
// como la de MusicaDeAqui.kt: `pe.rustwaves.CapturaSecuenciasPruebaKt [cuántas al azar] [semilla] [archivo con más]`.
// Nada espera de verdad: cada cola y cada hilo avanzan cuando la secuencia lo dice. Lo que rodea a Captura (el
// servicio, la grabadora, el bucle de la voz) es una copia de Microfono.kt: si allí cambia el orden, aquí también.

/** Una regla que no se cumplió. `conocido`: ya apuntado, no hace fallar la prueba. */
private class MicrofonoRoto(regla: String, val conocido: Boolean = false) : Exception(regla)

private const val BLUETOOTH = "bluetooth"
private const val CELULAR = "celular"

private class Telefono(private val conHilos: Boolean) {
    /** `cierra`, si es soltar lo de un encendido. */
    private class Cosa(val que: Runnable, val cierra: Encendido?)

    private inner class Cola : Executor {
        val falta = ArrayDeque<Cosa>()

        override fun execute(que: Runnable) {
            falta.addLast(Cosa(que, cerrando))
        }
    }

    private class Grabadora(val clase: String, val de: Encendido)

    private inner class Encendido(val numero: Int, val servicio: Servicio) {
        val captura = Captura<Grabadora>(turno, pantalla, ::soltar) { ruta = null }
        var voz: Voz? = null

        /** Se siguió sin esperar más a su hilo. */
        var abandonado = false
    }

    private class Servicio {
        var inicio = 0
        var ultimo = 0

        /** Los «hablar» que Android aún no entregó. */
        var enCamino = 0
    }

    private class Ventana(val numero: Int) {
        var empezada = true
        var ve = false
    }

    private enum class Va { LEER, ENVIAR, RUTA, GRABADORA, NADA }

    /** El bucle de `Microfono.capturar`, de a un paso. Con hilos, uno de verdad está vivo mientras tanto. */
    private inner class Voz(val de: Encendido, var toma: Grabadora) : Thread("voz") {
        private val acaba = CountDownLatch(1)
        var va = Va.LEER
        var hacia = CELULAR
        var viva = false
        var atascada = false
        var seVa = false
        var cambia = false
        var pcCierra = false

        override fun start() {
            viva = true
            isDaemon = true
            if (conHilos) super.start()
        }

        override fun run() = acaba.await()

        /** Para quien lo espera, como si ya hubiera pasado el plazo. */
        fun dejar() {
            de.abandonado = true
            acaba.countDown()
        }

        fun hastaElFin() {
            repeat(9) { if (viva) paso() }
            if (viva) throw MicrofonoRoto("un hilo apagado no acaba")
        }

        fun paso() {
            val suyo = de.captura
            when (va) {
                Va.LEER -> when {
                    !suyo.sigue -> fin(false)
                    seVa -> {
                        seVa = false
                        soltar(toma)
                        respaldar()
                    }
                    cambia && !suyo.llamada -> {
                        cambia = false
                        soltar(toma)
                        hacia = if (toma.clase == CELULAR) BLUETOOTH else CELULAR
                        va = Va.RUTA
                    }
                    else -> va = Va.ENVIAR
                }
                Va.ENVIAR -> when {
                    suyo.llamada -> fin(false)
                    !suyo.si { enviar(de) } || pcCierra -> fin(false)
                    else -> va = Va.LEER
                }
                Va.RUTA -> {
                    suyo.enRuta { ruta = if (hacia == BLUETOOTH) de.numero else null }
                    if (suyo.sigue) va = Va.GRABADORA else fin(true)
                }
                Va.GRABADORA -> {
                    toma = grabadora(hacia, de)
                    va = Va.LEER
                }
                Va.NADA -> Unit
            }
        }

        private fun respaldar() {
            if (toma.clase == CELULAR || de.captura.llamada || !de.captura.si {}) return fin(true)
            hacia = CELULAR
            va = Va.RUTA
        }

        private fun fin(fallo: Boolean) {
            soltar(toma)
            if (fallo) de.captura.si { aviso(de) }
            viva = false
            va = Va.NADA
            // Se acabó solo: lo último que pasó ya no es el toque.
            if (encendido === de && servicio === de.servicio) pedido = false
            pantalla.execute { acabar(de) }
            acaba.countDown()
        }
    }

    private var cerrando: Encendido? = null
    private val turno = Cola()
    private val pantalla = Cola()
    private var servicio: Servicio? = null
    private var encendido: Encendido? = null
    private val voces = mutableListOf<Voz>()
    private val abiertas = mutableListOf<Grabadora>()
    private var ruta: Int? = null
    private var hablando = false
    private var abriendo = false
    private var numeros = 0

    /** Lo último que se pidió: encendido o apagado. */
    private var pedido = false

    /** El botón rápido espera a que abra. */
    private var esperaBoton = false
    private var fallan = 0
    private var aMitad = false

    private val duena = Duena()
    private var visible = true
    private var avisada: Ventana? = null
    private val detras = ArrayDeque<Ventana>()
    private var delante = empezar()

    var tramas = 0
        private set

    // --- Lo de Microfono.kt. ---

    private fun hablar() {
        pedido = true
        arrancar { suyo, n ->
            suyo.enCamino--
            suyo.inicio = n
            if (encendido == null) encender(suyo)
        }
        servicio!!.enCamino++
    }

    private fun silenciar() {
        pedido = false
        apagar()
        parar(servicio)
    }

    private fun encender(servicio: Servicio) {
        val suyo = Encendido(++numeros, servicio)
        encendido = suyo
        abriendo = true
        suyo.captura.encender({ primera(suyo) }) { abierta(it, suyo) }
    }

    private fun primera(suyo: Encendido): Grabadora? {
        if (!suyo.captura.sigue) throw MicrofonoRoto("se intenta abrir uno ya apagado")
        abrir(BLUETOOTH, suyo)?.let { return it }
        if (suyo.captura.si {}) abrir(CELULAR, suyo)?.let { return it }
        // No abrió: lo último que pasó ya no es el toque.
        if (encendido === suyo && servicio === suyo.servicio) pedido = false
        return null
    }

    private fun abrir(clase: String, suyo: Encendido): Grabadora? {
        suyo.captura.enRuta { ruta = if (clase == BLUETOOTH) suyo.numero else null }
        if (!suyo.captura.sigue) return null
        if (aMitad) {
            aMitad = false
            tocar()
        }
        if (fallan-- > 0) return null
        return grabadora(clase, suyo)
    }

    private fun abierta(toma: Grabadora?, suyo: Encendido): Thread? {
        esperaBoton = false
        if (toma == null) {
            aviso(suyo)
            acabar(suyo)
            return null
        }
        if (abriendo.not()) throw MicrofonoRoto("dice que habla sin haber estado abriendo")
        hablando = true
        abriendo = false
        contarCambio()
        return Voz(suyo, toma).also {
            suyo.voz = it
            voces += it
        }
    }

    private fun acabar(suyo: Encendido) {
        if (encendido !== suyo) return
        apagar()
        if (suyo.servicio.ultimo == suyo.servicio.inicio) parar(suyo.servicio)
    }

    private fun apagar() {
        val suyo = encendido ?: return
        encendido = null
        cerrando = suyo
        suyo.captura.apagar()
        cerrando = null
        hablando = false
        abriendo = false
        contarCambio()
    }

    private fun contarCambio() = pantalla.execute { avisada?.ve = hablando }

    private fun enviar(de: Encendido) {
        if (de !== encendido || !hablando) throw MicrofonoRoto("sale una trama después de apagar")
        tramas++
    }

    private fun aviso(de: Encendido) {
        if (de !== encendido) throw MicrofonoRoto("un encendido viejo avisa de su fallo")
    }

    // --- Android. ---

    private fun arrancar(alLlegar: (Servicio, Int) -> Unit) {
        val suyo = servicio ?: Servicio().also { servicio = it }
        val n = ++suyo.ultimo
        pantalla.execute { alLlegar(suyo, n) }
    }

    private fun parar(cual: Servicio?) {
        if (cual == null || cual !== servicio) return
        // Android cierra la app si se para el servicio antes de que atienda un «hablar».
        if (cual.enCamino > 0) throw MicrofonoRoto("se para el servicio con un «hablar» en camino", conocido = true)
        servicio = null
        pantalla.execute { apagar() }
    }

    private fun grabadora(clase: String, de: Encendido): Grabadora {
        // Pasado el plazo no se espera más a un hilo atascado: es la única manera de que haya dos.
        if (abiertas.any { !it.de.abandonado && !de.abandonado }) throw MicrofonoRoto("dos grabadoras abiertas a la vez")
        return Grabadora(clase, de).also(abiertas::add)
    }

    private fun soltar(toma: Grabadora) {
        abiertas -= toma
    }

    // --- Pantalla.kt: quién suelta lo de todos. ---

    private fun empezar() = Ventana(duena.tomar()).also {
        visible = true
        avisada = it
        it.ve = hablando
    }

    private fun despedir(una: Ventana, gira: Boolean = false) {
        una.empezada = false
        if (!duena.es(una.numero)) return
        avisada = null
        if (!gira) visible = false
    }

    // --- Los pasos. ---

    private fun tocar() {
        if (hablando || abriendo) silenciar() else hablar()
        if (delante.empezada) delante.ve = hablando
    }

    private fun atender(): Boolean {
        (pantalla.falta.removeFirstOrNull() ?: return false).que.run()
        return true
    }

    private fun turnar(): Boolean {
        val cosa = turno.falta.removeFirstOrNull() ?: return false
        val voz = cosa.cierra?.voz
        if (voz == null || !voz.viva) {
            cosa.que.run()
        } else if (voz.atascada) {
            voz.dejar()
            cosa.que.run()
        } else if (conHilos) {
            esperando(cosa.que, voz)
        } else {
            voz.hastaElFin()
            cosa.que.run()
        }
        if (voz != null && voz.viva && !voz.atascada) throw MicrofonoRoto("se siguió sin esperar al hilo de la voz")
        return true
    }

    /** Cierra en otro hilo; cuando ya espera al de la voz, ese acaba. */
    private fun esperando(que: Runnable, voz: Voz) {
        var fallo: Throwable? = null
        val turno = Thread {
            try {
                que.run()
            } catch (e: Throwable) {
                fallo = e
            }
        }
        turno.start()
        while (turno.isAlive && turno.state != Thread.State.TIMED_WAITING) Thread.onSpinWait()
        if (!turno.isAlive) throw fallo ?: MicrofonoRoto("se siguió sin esperar al hilo de la voz")
        voz.hastaElFin()
        turno.join()
        fallo?.let { throw it }
    }

    private fun abrirUno(fallos: Int = 0, mitad: Boolean = false) {
        fallan = fallos
        aMitad = mitad
        turnar()
        fallan = 0
        aMitad = false
    }

    fun paso(cual: String) {
        val suya = encendido?.voz?.takeIf { it.viva }
        when (cual) {
            "toca" -> tocar()
            "boton" -> if (hablando) silenciar() else if (!esperaBoton) {
                esperaBoton = true
                hablar()
            }
            // La notificación está mientras haya servicio. Android entrega las dos cosas en la misma cola.
            "aviso", "recientes" -> if (servicio != null) {
                pedido = false
                arrancar { suyo, _ ->
                    apagar()
                    parar(suyo)
                }
            }
            "sistema" -> if (servicio?.enCamino == 0) {
                pedido = false
                parar(servicio)
            }
            "llega" -> atender()
            "abre" -> abrirUno()
            "noabre" -> abrirUno(fallos = 1)
            "nadaabre" -> abrirUno(fallos = 2)
            "mitad" -> abrirUno(mitad = true)
            "voz" -> suya?.takeIf { !it.atascada }?.paso()
            "seva" -> suya?.seVa = true
            "cambia" -> suya?.cambia = true
            "pccierra" -> suya?.pcCierra = true
            "llamada" -> encendido?.captura?.llamada = true
            "atasca" -> voces.lastOrNull { it.viva && !it.atascada }?.atascada = true
            "despierta" -> despertar()
            "suelta" -> voces.firstOrNull { it.viva && !it.atascada && !it.de.captura.sigue }?.hastaElFin()
            "nueva" -> {
                if (delante.empezada) detras += delante
                delante = empezar()
            }
            "vieja" -> detras.removeFirstOrNull()?.let(::despedir)
            "gira" -> if (delante.empezada) {
                despedir(delante, gira = true)
                delante = empezar()
            }
            "sale" -> if (delante.empezada) despedir(delante)
            "vuelve" -> if (!delante.empezada) delante = empezar()
            "todo" -> vaciar()
            else -> error("ese paso no existe: $cual")
        }
        comprobar()
    }

    /** Siguen donde estaban; los ya apagados, hasta el final. */
    private fun despertar() {
        for (voz in voces.toList()) {
            if (!voz.viva || !voz.atascada) continue
            voz.atascada = false
            if (!voz.de.captura.sigue) voz.hastaElFin()
        }
    }

    private fun vaciar() {
        while (atender() || turnar()) comprobar()
        // Lo que le quede por hacer a la voz, y un par de tramas.
        repeat(9) { encendido?.voz?.takeIf { it.viva && !it.atascada }?.paso() }
        while (atender() || turnar()) comprobar()
        esperaBoton = false
        quieto()
    }

    /** En cualquier momento. */
    private fun comprobar() {
        if ((encendido != null) != (hablando || abriendo)) throw MicrofonoRoto("lo que se ve no es lo que hay")
        if (hablando && abriendo) throw MicrofonoRoto("habla y abre a la vez")
        if (visible != delante.empezada) throw MicrofonoRoto("la pantalla que se fue soltó lo de la que está")
        if (avisada !== delante.takeIf { it.empezada }) throw MicrofonoRoto("la pantalla a la vista se quedó sin avisos")
    }

    /** Con todo vacío. */
    private fun quieto() {
        if (hablando != pedido || abriendo) throw MicrofonoRoto("no quedó como se pidió")
        if (hablando != (servicio != null)) throw MicrofonoRoto("el servicio no acompaña al micrófono")
        if (delante.empezada && delante.ve != hablando) throw MicrofonoRoto("la pantalla no se enteró")
        val mias = abiertas.filter { !it.de.abandonado }
        if (mias.any { it.de !== encendido }) throw MicrofonoRoto("la grabadora es de un encendido viejo")
        // Atascado a mitad de cambiar de micrófono, aún no se puede saber.
        if (encendido?.voz?.atascada == true) return
        if (mias.size != (if (hablando) 1 else 0)) throw MicrofonoRoto("quedan ${mias.size} grabadoras y habla: $hablando")
        val suya = mias.firstOrNull { it.clase == BLUETOOTH }?.de?.numero
        if (ruta != suya) throw MicrofonoRoto(if (suya == null) "la ruta no se quitó" else "la ruta no es la suya")
    }

    fun acabar() {
        vaciar()
        comprobar()
        despertar()
        vaciar()
        comprobar()
        if (voces.any { it.viva && it !== encendido?.voz }) throw MicrofonoRoto("queda un hilo de más")
        if (abiertas.any { it.de !== encendido }) throw MicrofonoRoto("lo atascado no soltó su grabadora")
    }

    /** Que no quede ningún hilo de verdad. */
    fun soltarTodo() = voces.forEach { it.dejar() }
}

private val PASOS = listOf(
    "toca", "boton", "aviso", "recientes", "sistema", "llega", "abre", "noabre", "nadaabre", "mitad", "voz", "seva",
    "cambia", "llamada", "pccierra", "atasca", "despierta", "suelta", "nueva", "vieja", "gira", "sale", "vuelve", "todo",
)

/** Al azar salen más los que hacen avanzar: sin ellos casi nada llega a abrir. */
private val AL_AZAR = PASOS + List(5) { "toca" } + List(7) { "llega" } + List(6) { "abre" } + List(6) { "voz" } + "atasca"

private var tramas = 0L

/** La regla que se rompe, o `null`. */
private fun correr(pasos: List<String>, conHilos: Boolean): MicrofonoRoto? {
    val telefono = Telefono(conHilos)
    return try {
        pasos.forEach(telefono::paso)
        telefono.acabar()
        null
    } catch (e: MicrofonoRoto) {
        e
    } finally {
        tramas += telefono.tramas
        telefono.soltarTodo()
    }
}

/** Los pasos que bastan para romper la misma regla. */
private fun reducir(pasos: List<String>, regla: String?, conHilos: Boolean): List<String> {
    var quedan = pasos
    var i = 0
    while (i < quedan.size) {
        val sin = quedan.filterIndexed { j, _ -> j != i }
        if (correr(sin, conHilos)?.message == regla) {
            quedan = sin
            i = 0
        } else {
            i++
        }
    }
    return quedan
}

/** Las que ven más reglas rotas a propósito: de las que propuso Muse Ember y, la última, de las que salieron al azar. */
private val RARAS = """
    boton boton boton llega abre llega llamada toca toca toca llega todo
    toca llega abre mitad toca boton aviso llega todo
    toca llega mitad boton llega abre voz voz toca llega todo toca llega abre voz todo
    nueva toca llega gira toca llega abre voz vieja voz todo
    nueva vieja toca llega abre llega gira voz toca llega todo
    recientes toca boton llega noabre llega abre voz todo
    toca llega nadaabre aviso llega toca llega abre voz todo
    toca llega abre voz cambia atasca toca llega abre despierta voz todo
    toca llega abre voz llamada atasca toca llega abre despierta voz todo
    toca llega abre llega voz atasca toca toca llega abre suelta despierta todo
    toca llega abre llega voz atasca sistema toca llega abre llega despierta todo
    toca llega abre llega seva voz atasca toca toca
""".trimIndent().lines()

fun main(args: Array<String>) {
    val cuantas = args.getOrNull(0)?.toInt() ?: 5_000
    val azar = Random(args.getOrNull(1)?.toInt() ?: 71)
    val pedidas = RARAS + (args.getOrNull(2)?.let { File(it).readLines() } ?: emptyList())
    val rotas = linkedMapOf<String, List<String>>()
    var conocidas = 0
    fun probar(pasos: List<String>, conHilos: Boolean) {
        val rota = correr(pasos, conHilos) ?: return
        val regla = rota.message.orEmpty()
        if (rota.conocido) conocidas++
        val clave = if (rota.conocido) "conocido: $regla" else regla
        if (clave !in rotas) rotas[clave] = reducir(pasos, regla, conHilos)
    }
    for (linea in pedidas) {
        val pasos = linea.trim().split(' ')
        probar(pasos, conHilos = false)
        probar(pasos, conHilos = true)
    }
    repeat(cuantas) {
        val pasos = List(azar.nextInt(4, 31)) { AL_AZAR[azar.nextInt(AL_AZAR.size)] }
        // Los hilos de verdad cuestan: una de cada veinte.
        probar(pasos, conHilos = it % 20 == 0)
    }
    if (args.isNotEmpty()) {
        println("${pedidas.size} escritas, $cuantas al azar, $tramas tramas, $conocidas cortadas por lo conocido")
        for ((regla, pasos) in rotas) println("$regla: ${pasos.joinToString(" ")}")
    }
    val nuevas = rotas.filterKeys { !it.startsWith("conocido") }
    if (nuevas.isNotEmpty()) throw AssertionError(nuevas.map { (regla, pasos) -> "$regla: ${pasos.joinToString(" ")}" }.joinToString("\n"))
    println("bien")
}
