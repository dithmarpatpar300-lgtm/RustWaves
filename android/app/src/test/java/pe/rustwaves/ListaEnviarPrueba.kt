package pe.rustwaves

import java.io.File
import kotlin.random.Random

// La prueba de lo que se decide en ListaEnviar.kt sin llamar a Android. Se corre como la de MusicaDeAqui.kt, con el
// `android.jar` del SDK en el classpath: aquí solo hacen falta sus nombres.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun app(nombre: String) = AppAqui("pe.$nombre", nombre, false)

private val a = app("a")
private val b = app("b")
private val c = app("c")

private fun laPrimeraVez() {
    val demas = LasDemas(null)
    demas.arriba = setOf(a.paquete)
    demas.todas = listOf(a, b)
    espero("sin pedirlas no se arma ninguna", demas.queArmar() == null)
    demas.pedidas = true
    espero("al pedirlas, las que no salen arriba", demas.queArmar() == listOf(b))
    espero("una sola vez", demas.queArmar() == null)
}

private fun tocadasAntesDeLlegar() {
    val demas = LasDemas(null)
    demas.pedidas = true
    espero("sin saber nada, nada", demas.queArmar() == null)
    demas.arriba = emptySet()
    espero("con las de arriba solas, tampoco", demas.queArmar() == null)
    demas.todas = listOf(a, b)
    espero("aparecen al llegar", demas.queArmar() == listOf(a, b))
}

private fun recordadas() {
    val demas = LasDemas(listOf(a, b, c))
    demas.pedidas = true
    espero("hasta saber las de arriba no: saldría repetida", demas.queArmar() == null)
    // La vez anterior la elegida era otra.
    demas.arriba = setOf(b.paquete)
    espero("al momento, y con lo elegido ahora", demas.queArmar() == listOf(a, c))
    demas.todas = listOf(app("a"), app("b"), app("c"))
    espero("el refresco igual no rehace nada", demas.queArmar() == null)
    demas.todas = listOf(a, b)
    espero("si se quitó una app, sí", demas.queArmar() == listOf(a))
    demas.todas = listOf(a, b, c)
    espero("y si se instaló", demas.queArmar() == listOf(a, c))
    demas.todas = listOf(b)
    espero("aunque no quede ninguna", demas.queArmar()?.isEmpty() == true)
}

private fun lasMarcas() {
    var elegida = b
    val marcas = listOf(a, b, c).map { app -> Marca { app == elegida } }
    fun cambios() = marcas.map { it.cambio() }
    espero("la primera vez se pintan todas", cambios() == listOf(false, true, false))
    espero("sin cambios, ninguna", cambios() == listOf(null, null, null))
    elegida = c
    espero("solo las que cambiaron", cambios() == listOf(null, false, true))
}

// --- Con secuencias de pasos: las raras de abajo y otras al azar, siempre las mismas. ---

/** Una regla que no se cumplió. */
private class ListaRota(regla: String) : Exception(regla)

/** El celular y la hoja abierta. Lo que rodea a LasDemas y Marca es una copia de ListaEnviar: si allí cambia, aquí también. */
private class CelularConApps {
    private inner class Fila(val app: AppAqui?) {
        val marca = Marca { if (app == null) todo else !todo && app.paquete in elegidas }
        var pintada: Boolean? = null
    }

    /** La hoja, y lo que su hilo pregunta. */
    private inner class Lista {
        val lasDemas = LasDemas(recordadas)
        val delAbrir = elegidas
        val total = Fila(null)
        val cortas = mutableListOf<Fila>()
        val demas = mutableListOf<Fila>()
        val alSoltar = mutableListOf<() -> Unit>()
        var llevada = false
        var pasos = 0

        /** Las que había al preguntar por todas. */
        var habia = emptyList<AppAqui>()

        fun filas() = listOf(total) + cortas + demas

        fun pintar() {
            for (fila in filas()) fila.pintada = fila.marca.cambio() ?: continue
        }

        fun armar(apps: List<AppAqui>) {
            demas.clear()
            apps.mapTo(demas, ::Fila)
            pintar()
        }

        fun llega(que: () -> Unit) {
            if (this !== lista) return
            if (llevada) alSoltar += que else que()
        }

        fun preguntar() {
            when (pasos++) {
                0 -> {
                    val primeras = instaladas.filter { it.reproductor } +
                        instaladas.filter { !it.reproductor && it.paquete in delAbrir }
                    llega {
                        lasDemas.arriba = primeras.map { it.paquete }.toSet()
                        primeras.sortedBy { it.nombre }.mapTo(cortas, ::Fila)
                        lasDemas.queArmar()?.let(::armar)
                        pintar()
                    }
                }
                1 -> {
                    val todas = instaladas.map { it.copy(reproductor = false) }.sortedBy { it.nombre }
                    recordadas = todas
                    llega {
                        habia = todas
                        lasDemas.todas = todas
                        lasDemas.queArmar()?.let(::armar)
                    }
                }
            }
        }
    }

    private var instaladas = listOf(AppAqui("pe.m", "m", true), AppAqui("pe.r", "r", true), a, b, c)
    private var elegidas = emptySet<String>()
    private var todo = true
    private var recordadas: List<AppAqui>? = null
    private var lista: Lista? = null
    private val preguntan = mutableListOf<Lista>()
    private var nuevas = 0

    private fun marcar(cual: Int) {
        val hoja = lista ?: return
        val app = hoja.filas().getOrNull(cual)?.app
        if (cual > 0 && app == null) return
        if (app == null) {
            todo = true
        } else {
            val antes = if (todo) emptySet() else elegidas
            elegidas = if (app.paquete in antes) antes - app.paquete else antes + app.paquete
            todo = false
        }
        hoja.pintar()
    }

    fun paso(cual: String) {
        val hoja = lista
        when (cual) {
            "abre" -> if (hoja == null) lista = Lista().also {
                it.pintar()
                preguntan += it
            }
            // La hoja nueva puede enterarse antes de que acabe el hilo de la que se cerró.
            "arriba" -> preguntan.lastOrNull { it.pasos == 0 }?.preguntar()
            "todas" -> preguntan.firstOrNull { it.pasos < 2 }?.let { while (it.pasos < 2) it.preguntar() }
            "ver" -> if (hoja != null && !hoja.lasDemas.pedidas) {
                hoja.lasDemas.pedidas = true
                hoja.lasDemas.queArmar()?.let(hoja::armar)
            }
            "marca1" -> marcar(1)
            "marca2" -> marcar(2)
            "marca5" -> marcar(5)
            "total" -> marcar(0)
            "agarra" -> hoja?.llevada = true
            "suelta" -> if (hoja != null) {
                hoja.llevada = false
                hoja.alSoltar.toList().also { hoja.alSoltar.clear() }.forEach { it() }
            }
            "instala" -> instaladas += AppAqui("pe.n${++nuevas}", "n$nuevas", nuevas % 3 == 0)
            "quita" -> instaladas = instaladas.drop(1)
            "quitaelegida" -> instaladas = instaladas.filter { todo || it.paquete !in elegidas }
            "cierra" -> lista = null
            else -> error("ese paso no existe: $cual")
        }
        comprobar()
    }

    private fun comprobar() {
        val hoja = lista ?: return
        val salen = hoja.filas().mapNotNull { it.app?.paquete }
        if (salen.size != salen.toSet().size) throw ListaRota("una app sale dos veces")
        if (!hoja.lasDemas.pedidas && hoja.demas.isNotEmpty()) throw ListaRota("salen las demás sin pedirlas")
        if (hoja.lasDemas.arriba == null && hoja.demas.isNotEmpty()) throw ListaRota("salen las demás antes de saber las de arriba")
        for (fila in hoja.filas()) {
            val toca = if (fila.app == null) todo else !todo && fila.app.paquete in elegidas
            if (fila.pintada != toca) throw ListaRota("una casilla no dice lo elegido")
        }
    }

    fun acabar() {
        paso("abre")
        paso("ver")
        repeat(preguntan.size) { paso("todas") }
        paso("suelta")
        val hoja = lista!!
        val arriba = hoja.cortas.map { it.app!!.paquete }
        val tocan = hoja.habia.filter { it.paquete !in arriba }
        if (hoja.demas.map { it.app } != tocan) throw ListaRota("las demás no son las que hay")
    }
}

private val PASOS = listOf(
    "abre", "arriba", "todas", "ver", "marca1", "marca2", "marca5", "total", "agarra", "suelta", "instala", "quita",
    "quitaelegida", "cierra",
)

private fun correr(pasos: List<String>): String? = try {
    val celular = CelularConApps()
    pasos.forEach(celular::paso)
    celular.acabar()
    null
} catch (e: ListaRota) {
    e.message
}

/** Las que ven más reglas rotas a propósito, de las que propuso Muse Ember. */
private val RARAS = """
    abre todas cierra quita abre ver arriba todas marca1
    abre todas ver marca1 instala quita agarra suelta cierra
    abre total ver arriba todas cierra
    abre arriba instala todas ver marca1 cierra
    abre arriba ver agarra todas suelta marca5
""".trimIndent().lines()

/** `ListaEnviarPruebaKt [cuántas al azar] [semilla] [archivo con más]`. */
private fun conSecuencias(args: Array<String>) {
    val cuantas = args.getOrNull(0)?.toInt() ?: 5_000
    val azar = Random(args.getOrNull(1)?.toInt() ?: 71)
    val pedidas = RARAS + (args.getOrNull(2)?.let { File(it).readLines() } ?: emptyList())
    val todas = pedidas.asSequence().map { it.trim().split(' ') } +
        generateSequence { List(azar.nextInt(4, 31)) { PASOS[azar.nextInt(PASOS.size)] } }.take(cuantas)
    for (pasos in todas) {
        val regla = correr(pasos) ?: continue
        // Los pasos que bastan para romper la misma regla.
        var quedan = pasos
        while (true) quedan = quedan.indices.map { i -> quedan.filterIndexed { j, _ -> j != i } }.firstOrNull { correr(it) == regla } ?: break
        throw AssertionError("$regla: ${quedan.joinToString(" ")}")
    }
    if (args.isNotEmpty()) println("${pedidas.size} escritas, $cuantas al azar")
}

fun main(args: Array<String>) {
    laPrimeraVez()
    tocadasAntesDeLlegar()
    recordadas()
    lasMarcas()
    conSecuencias(args)
    println("bien")
}
