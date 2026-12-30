package pe.rustwaves

import android.content.Context
import android.content.ContextWrapper
import java.lang.reflect.Field
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.ExecutorService
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.system.exitProcess

// La prueba de emparejar en Enlace.kt, el de verdad. Se corre como la de MusicaDeAqui.kt:
// `pe.rustwaves.EmparejarPruebaKt`, con esto delante de la app: lo que habla con Android o con Rust va de mentira.
// Antes del «bien» salen cuatro líneas de Java por usar `Unsafe`: no son un fallo.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

/** Lo guardado: hay una PC, pero su identidad ya no se puede abrir. Abrirla tarda hasta que la prueba dice. */
class Boveda(@Suppress("UNUSED_PARAMETER") context: Context) {
    class Guardado(val identidad: ByteArray, val pc: String, val direcciones: String)

    var musica = false
    var recibir = true
    var yaRecibio = false
    val pc: String? get() = guardada

    fun leer(): Guardado? {
        abriendo.countDown()
        sigue.await()
        return guardada?.takeIf { seAbre }?.let { Guardado(ByteArray(1), it, it) }
    }

    fun guardar(@Suppress("UNUSED_PARAMETER") identidad: ByteArray, direcciones: String) {
        guardada = direcciones.substringBefore('\n')
    }

    fun recordar(@Suppress("UNUSED_PARAMETER") direcciones: String) {}

    fun borrar() {
        guardada = null
    }

    companion object {
        @Volatile var guardada: String? = "vieja 10.0.0.2:1"

        /** La identidad se puede abrir. */
        @Volatile var seAbre = false
        @Volatile var abriendo = CountDownLatch(1)
        @Volatile var sigue = CountDownLatch(1)
    }
}

/**
 * La PC de mentira: contesta si `llega`. Con `pregunta`, enseña un número y espera a [contesta]; cancelar la corta, salvo que
 * sea `tarde`: ya había dicho que sí.
 */
@Suppress("UNUSED_PARAMETER")
object Nativo {
    @Volatile var llega = true
    @Volatile var pregunta = false
    @Volatile var tarde = false
    @Volatile var hayIdentidad = true

    /** Lo creado, con lo que se le va a contestar; y con cuáles se llamó a [emparejar], por orden. */
    private val intentos = ConcurrentHashMap<Long, CompletableFuture<String>>()
    val creados get() = intentos.keys.sorted()
    val llamados = CopyOnWriteArrayList<Long>()
    val esperando = CopyOnWriteArrayList<Long>()

    /** Los clientes cerrados, y cuántas veces se volvió a la PC de antes. */
    val cerrados = CopyOnWriteArrayList<Long>()
    val reabiertas = AtomicInteger()
    @Volatile var nombre = ""

    fun limpiar() {
        llega = true
        pregunta = false
        tarde = false
        hayIdentidad = true
        intentos.clear()
        llamados.clear()
        esperando.clear()
        cerrados.clear()
        reabiertas.set(0)
    }

    /** `que`, como lo devuelve Rust; vacío, un fallo. */
    fun contesta(intento: Long, que: String) {
        intentos.getValue(intento).complete(que)
    }

    fun identidadNueva() = if (hayIdentidad) ByteArray(1) else throw RuntimeException("sin azar")

    private var siguiente = 100L
    fun intento(): Long {
        siguiente += 1
        intentos[siguiente] = CompletableFuture()
        return siguiente
    }
    fun intentoNumero(intento: Long): Long = if (intento in esperando) 48_000L shl 16 or 42 else -1
    fun intentoCancelar(intento: Long) {
        if (!tarde) contesta(intento, "0 7")
    }

    fun emparejar(intento: Long, identidad: ByteArray, qr: String, anterior: String, nombre: String): String {
        llamados += intento
        // Como en Rust: sin identidad no se llega a la red.
        if (identidad.isEmpty()) throw RuntimeException("identidad mal formada")
        this.nombre = nombre
        val fin = intentos.getValue(intento)
        if (!pregunta && !fin.isDone) return if (llega) "7 nueva 10.0.0.3:1" else throw RuntimeException("se agotó el plazo")
        esperando += intento
        return fin.get().also { esperando -= intento }.ifEmpty { throw RuntimeException("se agotó el plazo") }
    }

    fun reconectar(identidad: ByteArray, pc: String): Long = 9L.also { reabiertas.incrementAndGet() }
    fun cerrar(id: Long) {
        cerrados += id
    }
    fun estado(id: Long) = CONECTADO
    fun pcGuardada(id: Long) = Boveda.guardada.orEmpty()
    fun traspasoPermitir(pc: String, recibe: Boolean) {}
    fun avisar(id: Long, mic: Int, nombre: String) {}
    fun calidad(id: Long, bits: Int) {}

    private const val CONECTADO = 1
}

@Suppress("UNUSED_PARAMETER")
class OidoBateria(context: Context, al: (BateriaAqui?) -> Unit) {
    fun parar() {}
}

@Suppress("UNUSED_PARAMETER")
class OidoAparatos(context: Context, al: (List<BateriaAqui>) -> Unit) {
    fun parar() {}
}

@Suppress("UNUSED_PARAMETER")
class OidoRed(context: Context, alVolver: () -> Unit) {
    fun parar() {}
}

@Suppress("UNUSED_PARAMETER")
object AvisoPregunta {
    fun oir(context: Context, id: Long) {}
}

private class CelularVacio : ContextWrapper(null) {
    override fun getApplicationContext(): Context = this
}

/** Fuera de un celular, Android no deja construir un `Context` ni dice el modelo: se ponen a la fuerza. */
private fun celular(): Context {
    val puerta = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
    fun llamar(cual: String, vararg con: Pair<Class<*>, Any>) = puerta.javaClass
        .getMethod(cual, *con.map { it.first }.toTypedArray()).invoke(puerta, *con.map { it.second }.toTypedArray())

    // Por su nombre, para que quede cargada antes: si no, al cargarse lo borraría.
    val modelo = Class.forName("android.os.Build").getField("MODEL")
    val donde = llamar("staticFieldBase", Field::class.java to modelo)
    val sitio = llamar("staticFieldOffset", Field::class.java to modelo)
    llamar("putObject", Any::class.java to donde, Long::class.java to sitio, Any::class.java to "de prueba")
    return llamar("allocateInstance", Class::class.java to CelularVacio::class.java) as Context
}

private fun hasta(cual: String, si: () -> Boolean) {
    val tope = System.nanoTime() + 5_000_000_000
    while (!si()) {
        espero(cual, System.nanoTime() < tope)
        Thread.sleep(1)
    }
}

/** Llega el código mientras [Enlace.conectar] todavía intenta abrir la identidad. */
private fun leerElCodigoMientrasAbre(celular: Context) {
    Boveda.abriendo = CountDownLatch(1)
    Boveda.sigue = CountDownLatch(1)
    Enlace.conectar(celular)
    espero("está abriendo la identidad", Boveda.abriendo.await(5, TimeUnit.SECONDS))
    Enlace.emparejar(celular, "código")
    Boveda.sigue.countDown()
    hasta("acaba de emparejar") { !Enlace.ocupado }
}

private fun todo() {
    val celular = celular()
    Enlace.visible = true

    Nativo.llega = false
    leerElCodigoMientrasAbre(celular)
    hasta("si no se llega a la PC, la clave sigue perdida") { Enlace.sinLlave }

    Nativo.llega = true
    leerElCodigoMientrasAbre(celular)
    espero("quedó emparejado: ${Enlace.detalle}", Enlace.id == 7L && Boveda.guardada == "nueva 10.0.0.3:1")
    espero("emparejado, ya no falta la clave", !Enlace.sinLlave)
    espero("la PC sabe cómo se llama este celular", Nativo.nombre == "de prueba")

    // Se dicen todas las que fallan, no solo la primera.
    val mal = listOf(
        ::cadaFinal, ::elNumero, ::cancelar, ::cancelarTarde, ::otroCodigo, ::olvidarMientras, ::unFalloCancelado, ::sinIdentidad,
    ).filter {
        limpio()
        runCatching { it(celular) }.onFailure { e -> println("${it.name}: ${e.message}") }.isFailure
    }
    espero("fallaron ${mal.size}", mal.isEmpty())
}

private const val VIEJA = "vieja 10.0.0.2:1"

/** Hay una PC que se puede abrir, y nada en marcha. */
private fun limpio() {
    Nativo.tarde = false
    Nativo.creados.forEach { Nativo.contesta(it, "0 7") }
    hasta("queda libre") { !Enlace.ocupado }
    enTurno()
    Nativo.limpiar()
    Boveda.guardada = VIEJA
    Boveda.seAbre = true
    Enlace.pc = VIEJA
    Enlace.aviso = null
    Enlace.noEntro = null
}

/** Espera a que acabe todo lo que ya estaba en su cola. */
private fun enTurno() {
    val turno = Enlace::class.java.getDeclaredField("turno").apply { isAccessible = true }.get(null) as ExecutorService
    // Lo de la cola puede encolar algo más.
    repeat(3) { turno.submit {}.get(5, TimeUnit.SECONDS) }
}

/** Lee un código y espera a tener su número. */
private fun leerCodigo(celular: Context): Long {
    Nativo.pregunta = true
    Enlace.emparejar(celular, "código")
    val suyo = Nativo.creados.last()
    hasta("espera el número") { suyo in Nativo.esperando }
    return suyo
}

private fun cadaFinal(celular: Context) {
    for ((i, motivo) in (NoEntro.entries + null).withIndex()) {
        val suyo = leerCodigo(celular)
        espero("leer otro código quita lo que dijo el de antes", Enlace.noEntro == null)
        Nativo.contesta(suyo, "0 ${i + 1}")
        hasta("acaba con $motivo") { !Enlace.ocupado }
        espero("dice $motivo y dijo ${Enlace.noEntro}", Enlace.noEntro == motivo)
        espero("y nada más", Enlace.aviso == null)
        enTurno()
        espero("vuelve la PC de antes", Enlace.id == 9L && Boveda.guardada == VIEJA)
    }
}

private fun elNumero(celular: Context) {
    espero("sin leer nada no hay número", Enlace.numero == -1L)
    val suyo = leerCodigo(celular)
    espero("el de Rust", cifras(Enlace.numero) == "0042")
    Nativo.contesta(suyo, "8 nueva 10.0.0.3:1")
    hasta("acaba") { !Enlace.ocupado }
    espero("al acabar no queda número", Enlace.numero == -1L)
    espero("y queda emparejado", Enlace.id == 8L && Enlace.recien && Boveda.guardada == "nueva 10.0.0.3:1")
}

private fun cancelar(celular: Context) {
    leerCodigo(celular)
    Enlace.cancelarIntento()
    espero("el número se quita ya", Enlace.numero == -1L)
    hasta("acaba") { !Enlace.ocupado }
    enTurno()
    espero("no se dice nada", Enlace.noEntro == null && Enlace.aviso == null)
    espero("y vuelve la PC de antes", Enlace.id == 9L && Enlace.pc == VIEJA)
}

private fun cancelarTarde(celular: Context) {
    val suyo = leerCodigo(celular)
    Nativo.tarde = true
    Enlace.cancelarIntento()
    // Mientras la PC se entera, la pantalla ya enseña lo de antes.
    espero("ocupado, pero sin decir que empareja", Enlace.ocupado && !Enlace.emparejando)
    Nativo.contesta(suyo, "8 nueva 10.0.0.3:1")
    hasta("acaba") { !Enlace.ocupado }
    enTurno()
    espero("se cierra la que entró", 8L in Nativo.cerrados)
    espero("y no se guarda: ${Boveda.guardada}", Boveda.guardada == VIEJA && Enlace.pc == VIEJA && Enlace.id == 9L)
}

private fun otroCodigo(celular: Context) {
    val primero = leerCodigo(celular)
    // Con la respuesta de la PC en camino, el turno sigue ocupado y los otros dos hacen cola.
    Nativo.tarde = true
    Enlace.emparejar(celular, "otro")
    Nativo.tarde = false
    val segundo = Nativo.creados.last()
    Enlace.emparejar(celular, "y otro")
    val tercero = Nativo.creados.last()
    Nativo.contesta(primero, "0 1")
    hasta("le toca al último") { tercero in Nativo.esperando }
    espero("se llamó con los tres", Nativo.llamados.toList() == listOf(primero, segundo, tercero))
    espero("solo el último deja de estar ocupado", Enlace.ocupado)
    espero("lo del primero ya no se dice", Enlace.noEntro == null)
    Nativo.contesta(tercero, "8 nueva 10.0.0.3:1")
    hasta("acaba") { !Enlace.ocupado }
    enTurno()
    espero("entra el último", Enlace.id == 8L)
    espero("sin volver a la PC de antes entre uno y otro", Nativo.reabiertas.get() == 0)
}

private fun olvidarMientras(celular: Context) {
    leerCodigo(celular)
    Enlace.olvidar(celular)
    hasta("acaba") { !Enlace.ocupado }
    enTurno()
    espero("no queda nada", Enlace.pc == null && Enlace.id == 0L && Boveda.guardada == null)
    espero("ni se volvió a abrir la de antes", Nativo.reabiertas.get() == 0)
    espero("ni se dice nada", Enlace.noEntro == null && Enlace.aviso == null)
}

private fun unFalloCancelado(celular: Context) {
    val suyo = leerCodigo(celular)
    Nativo.tarde = true
    Enlace.cancelarIntento()
    Nativo.contesta(suyo, "")
    hasta("acaba") { !Enlace.ocupado }
    espero("tampoco se cuenta", Enlace.aviso == null)
}

private fun sinIdentidad(celular: Context) {
    Boveda.seAbre = false
    Nativo.hayIdentidad = false
    Enlace.emparejar(celular, "código")
    hasta("acaba") { !Enlace.ocupado }
    espero("se llama igual, para que Rust lo olvide", Nativo.llamados.toList() == Nativo.creados)
    espero("y se dice el fallo de verdad: ${Enlace.detalle}", Enlace.aviso == Aviso.EMPAREJAR && Enlace.detalle == "sin azar")
}

fun main() {
    // El turno de `Enlace` no acaba solo: hay que salir a mano.
    try {
        todo()
        println("bien")
    } catch (e: Throwable) {
        e.printStackTrace()
        exitProcess(1)
    }
    exitProcess(0)
}
