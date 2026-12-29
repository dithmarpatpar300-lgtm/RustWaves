package pe.rustwaves

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

// La prueba de Captura.kt. Se corre como la de MusicaDeAqui.kt: `pe.rustwaves.CapturaPruebaKt`.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

/** Un hilo de mentira: lo encargado se hace cuando la prueba dice. */
private class Cola : Executor {
    private val falta = ArrayDeque<Runnable>()

    override fun execute(que: Runnable) {
        falta.addLast(que)
    }

    fun una() = falta.removeFirst().run()

    fun todas() {
        while (falta.isNotEmpty()) una()
    }
}

/** El micrófono y su ruta, y lo que les va pasando. */
private class Celular {
    val turno = Cola()
    val pantalla = Cola()
    val pasos = mutableListOf<String>()
    var ruta = ""

    fun nueva() = Captura<String>(turno, pantalla, { pasos += "suelta $it" }) {
        ruta = ""
        pasos += "quita la ruta"
    }

    /** Enciende por Bluetooth, sin hilo de verdad: basta saber que se pidió. */
    fun enciende(cual: String, suya: Captura<String>) = suya.encender({
        pasos += "abre $cual"
        suya.enRuta { ruta = cual }
        cual
    }) {
        pasos += "habla ${it.orEmpty()}"
        null
    }

    fun todo() {
        turno.todas()
        pantalla.todas()
        turno.todas()
    }
}

private fun encender() {
    val c = Celular()
    c.enciende("uno", c.nueva())
    espero("tocar no espera a Android", c.pasos.isEmpty())
    c.turno.una()
    espero("abierto, aún no se dice que habla", c.pasos == listOf("abre uno"))
    c.pantalla.una()
    espero("se dice en el hilo de la pantalla", c.pasos == listOf("abre uno", "habla uno"))
}

private fun apagarAntesDeQueLeToque() {
    val c = Celular()
    val uno = c.nueva()
    c.enciende("uno", uno)
    uno.apagar()
    c.todo()
    espero("no se llega a abrir: ${c.pasos}", c.pasos == listOf("quita la ruta"))
}

private fun apagarMientrasSeAbre() {
    val c = Celular()
    val uno = c.nueva()
    c.enciende("uno", uno)
    c.turno.una()
    uno.apagar()
    c.todo()
    espero("se suelta y nunca habla: ${c.pasos}", c.pasos == listOf("abre uno", "suelta uno", "quita la ruta"))
}

private fun apagarYEncenderSeguido() {
    val c = Celular()
    val uno = c.nueva()
    c.enciende("uno", uno)
    c.turno.una()
    uno.apagar()
    val dos = c.nueva()
    c.enciende("dos", dos)
    c.todo()
    val esperado = listOf("abre uno", "suelta uno", "quita la ruta", "abre dos", "habla dos")
    espero("el segundo abre cuando el primero soltó: ${c.pasos}", c.pasos == esperado)
    espero("y se queda con su ruta", c.ruta == "dos")
    // El hilo del primero, atascado, despierta ahora e intenta seguir con lo suyo.
    espero("el viejo no toca la ruta", !uno.enRuta { c.ruta = "uno" } && c.ruta == "dos")
    var salio = false
    espero("ni manda voz ni pisa lo que se ve", !uno.si { salio = true } && !salio)
    espero("el nuevo, sí", dos.si { salio = true } && salio)
    uno.llamada = true
    espero("la llamada del viejo no es del nuevo", !dos.llamada)
}

private fun noAbre() {
    val c = Celular()
    val visto = mutableListOf<String?>()
    val uno = c.nueva()
    uno.encender({ throw SecurityException("sin permiso") }) {
        visto += it
        null
    }
    c.todo()
    espero("si Android se niega se cuenta, sin cerrar la app", visto == listOf<String?>(null))
    uno.apagar()
    c.todo()
    espero("y no hay nada que soltar: ${c.pasos}", c.pasos == listOf("quita la ruta"))
}

/** Al volver de apagar no puede quedar una trama saliendo. */
private fun ningunaTramaDespues() {
    val c = Celular()
    val uno = c.nueva()
    val saliendo = CountDownLatch(1)
    val suelta = CountDownLatch(1)
    val voz = thread(isDaemon = true) {
        uno.si {
            saliendo.countDown()
            suelta.await()
        }
    }
    saliendo.await()
    val vuelto = CountDownLatch(1)
    val toque = thread(isDaemon = true) {
        uno.apagar()
        vuelto.countDown()
    }
    espero("apagar espera a la trama que está saliendo", !vuelto.await(100, TimeUnit.MILLISECONDS))
    suelta.countDown()
    espero("y vuelve en cuanto salió", vuelto.await(5, TimeUnit.SECONDS))
    voz.join()
    toque.join()
    espero("después, ninguna", !uno.si { throw AssertionError("salió otra") })
}

/** Poner la ruta puede tardar: quien toca para apagar no lo espera. */
private fun laRutaNoHaceEsperar() {
    val c = Celular()
    val uno = c.nueva()
    val poniendo = CountDownLatch(1)
    val suelta = CountDownLatch(1)
    val voz = thread(isDaemon = true) {
        uno.enRuta {
            poniendo.countDown()
            suelta.await()
            c.ruta = "uno"
        }
    }
    poniendo.await()
    uno.apagar()
    espero("ya está apagado", !uno.sigue)
    suelta.countDown()
    c.turno.todas()
    voz.join()
    espero("la ruta que se estaba poniendo también se quita", c.ruta == "")
}

/** Con hilos de verdad: el siguiente no abre hasta que el hilo del anterior soltó. */
private fun elHiloSuelta() {
    // Que un fallo no deje la prueba abierta.
    fun hilo() = Executors.newSingleThreadExecutor { Thread(it).apply { isDaemon = true } }
    val turno = hilo()
    val pantalla = hilo()
    val pasos = java.util.Collections.synchronizedList(mutableListOf<String>())
    val hablando = CountDownLatch(1)
    val otra = CountDownLatch(1)
    val uno = Captura<String>(turno, pantalla, { pasos += "suelta desde fuera" }) { pasos += "quita la ruta" }
    uno.encender({ "uno" }) {
        Thread {
            hablando.countDown()
            while (uno.sigue) Thread.sleep(1)
            Thread.sleep(60)
            pasos += "el hilo suelta"
        }
    }
    espero("arranca", hablando.await(5, TimeUnit.SECONDS))
    val antes = System.nanoTime()
    pantalla.submit { uno.apagar() }.get()
    espero("apagar no espera al hilo", System.nanoTime() - antes < 50_000_000)
    val dos = Captura<String>(turno, pantalla, {}) {}
    dos.encender({ "dos".also { pasos += "abre dos" } }) {
        otra.countDown()
        null
    }
    espero("abre el segundo", otra.await(5, TimeUnit.SECONDS))
    turno.shutdown()
    pantalla.shutdown()
    espero("en orden: $pasos", pasos == listOf("el hilo suelta", "quita la ruta", "abre dos"))
}

private fun lasPantallas() {
    val duena = Duena()
    val vieja = duena.tomar()
    espero("sola, es suya", duena.es(vieja))
    // Al reabrir, la nueva se ve antes de que la vieja se despida.
    val nueva = duena.tomar()
    espero("la vieja ya no apaga nada", !duena.es(vieja))
    espero("la nueva sí, al salir", duena.es(nueva))
    espero("y la que vuelve a verse, otra vez", duena.es(duena.tomar()) && !duena.es(nueva))
}

fun main() {
    encender()
    apagarAntesDeQueLeToque()
    apagarMientrasSeAbre()
    apagarYEncenderSeguido()
    noAbre()
    ningunaTramaDespues()
    laRutaNoHaceEsperar()
    elHiloSuelta()
    lasPantallas()
    println("bien")
}
