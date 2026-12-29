package pe.rustwaves

import java.util.concurrent.Executor

/**
 * Un encendido del micrófono, desde que se toca hasta que se suelta: qué va antes de qué.
 * Sin Android, para poder probarlo solo. Apagado no vuelve: el siguiente es otro.
 *
 * Abrir y soltar pueden tardar y van en [turno], de a uno y en orden: no se abre el siguiente
 * hasta que se soltó el anterior. Lo que se ve se decide en [principal], el hilo de la pantalla.
 */
class Captura<T : Any>(
    private val turno: Executor,
    private val principal: Executor,
    private val soltar: (T) -> Unit,
    private val quitarRuta: () -> Unit,
) {
    @Volatile var sigue = true
        private set

    /** Lo cortó una llamada. */
    @Volatile var llamada = false

    private val ruta = Any()

    // Solo en el turno.
    private var toma: T? = null

    // Solo en el hilo de la pantalla.
    private var hilo: Thread? = null

    /**
     * Hace algo solo si aún no se apagó, y lo dice. Mientras tanto [apagar] espera: al volver de
     * ella ya no sale nada de este encendido. Aquí dentro, nada que tarde.
     */
    fun si(hacer: () -> Unit): Boolean = synchronized(this) {
        if (sigue) hacer()
        sigue
    }

    /** Como [si], para la ruta del sonido: puede tardar, y a quien apaga no le hace esperar. */
    fun enRuta(poner: () -> Unit): Boolean = synchronized(ruta) {
        if (sigue) poner()
        sigue
    }

    /** `alAbrir` recibe lo abierto, o `null` si no se pudo, y da el hilo que captura, sin arrancar. */
    fun encender(abrir: () -> T?, alAbrir: (T?) -> Thread?) = turno.execute {
        // Se apagó antes de que le tocara.
        if (!sigue) return@execute
        toma = try {
            abrir()
        } catch (_: RuntimeException) {
            null
        }
        principal.execute {
            // Apagado mientras se abría, lo suelta [apagar], que va detrás en el turno.
            if (sigue) hilo = alAbrir(toma)?.apply { start() }
        }
    }

    /** Corta ya; lo que tarde Android en soltarlo no se espera. Una sola vez, en el hilo de la pantalla. */
    fun apagar() {
        synchronized(this) { sigue = false }
        val suyo = hilo
        turno.execute {
            // El hilo suelta lo que esté usando, que puede no ser ya lo primero que se abrió.
            if (suyo != null) suyo.join(ESPERA) else toma?.let(soltar)
            synchronized(ruta) { quitarRuta() }
        }
    }

    private companion object {
        /** Lo más que se espera a un hilo atascado, en ms. */
        const val ESPERA = 500L
    }
}

/**
 * De quién es lo que comparten todas las pantallas. Al reabrir la app la vieja puede
 * despedirse cuando la nueva ya está delante: lo de todos solo lo suelta la última que se vio.
 */
class Duena {
    private var ultima = 0

    fun tomar() = ++ultima

    fun es(numero: Int) = numero == ultima
}
