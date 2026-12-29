package pe.rustwaves

import android.content.Context
import android.content.ContextWrapper
import java.lang.reflect.Field
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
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
        return null
    }

    fun guardar(@Suppress("UNUSED_PARAMETER") identidad: ByteArray, direcciones: String) {
        guardada = direcciones.substringBefore('\n')
    }

    companion object {
        @Volatile var guardada: String? = "vieja 10.0.0.2:1"
        @Volatile var abriendo = CountDownLatch(1)
        @Volatile var sigue = CountDownLatch(1)
    }
}

/** La PC de mentira: contesta si `llega`. */
@Suppress("UNUSED_PARAMETER")
object Nativo {
    @Volatile var llega = true

    fun identidadNueva() = ByteArray(1)
    fun emparejar(identidad: ByteArray, qr: String, anterior: String): String =
        if (llega) "7 nueva 10.0.0.3:1" else throw RuntimeException("se agotó el plazo")
    fun traspasoPermitir(pc: String, recibe: Boolean) {}
    fun avisar(id: Long, mic: Int, nombre: String) {}
    fun calidad(id: Long, bits: Int) {}
}

@Suppress("UNUSED_PARAMETER")
class OidoBateria(context: Context, al: (BateriaAqui?) -> Unit)

@Suppress("UNUSED_PARAMETER")
class OidoAparatos(context: Context, al: (List<BateriaAqui>) -> Unit)

@Suppress("UNUSED_PARAMETER")
class OidoRed(context: Context, alVolver: () -> Unit)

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
