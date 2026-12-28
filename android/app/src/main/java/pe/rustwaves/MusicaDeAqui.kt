package pe.rustwaves

import kotlin.math.abs
import kotlin.math.roundToInt

// Lo que decide [Obediencia]. Sin Android, para poder probarlo solo.

/** Si suena la música de este celular, sin contar la de la PC. Se escribe en el hilo principal. */
class MusicaDeAqui {
    /** Suena ahora. */
    @Volatile var suena = false
        private set

    /** Sonó algo desde que se encendió el servicio. */
    @Volatile var sono = false
        private set

    /** Como lo pide [Nativo.obedeceSuena]: al callar es una pausa, y se puede seguir. */
    val que get() = if (suena) 2 else if (sono) 1 else 0

    /** Las teclas le llegan a la música de aquí, y no a la tarjeta de RustWaves. */
    @Volatile var llegan = true
        private set

    private var pc = false
    private var cambio = -ASIENTO

    /**
     * `sonidos`, los de medios que lista Android, sin decir de quién es cada uno:
     * uno es de RustWaves si suena la `pc`. `callado`, con el volumen en 0: esa
     * lista puede salir vacía y vale `activa`, que tampoco dice de quién es.
     * `tarjeta`, si está puesta la de la música de la PC.
     */
    fun mirar(sonidos: Int, activa: Boolean, callado: Boolean, pc: Boolean, ahora: Long, tarjeta: Boolean = false) {
        // Android le da las teclas a la última app que sonó: la tarjeta, si la PC
        // sonó aquí. Al callar la PC no las devuelve hasta que suene otra.
        if (pc && tarjeta) llegan = false
        if (pc != this.pc) {
            this.pc = pc
            cambio = ahora
        }
        suena = when {
            // La lista aún puede traer el sonido de la PC, o no traerlo todavía.
            ahora - cambio < ASIENTO -> return
            !callado -> sonidos > if (pc) 1 else 0
            // No hay cómo saberlo: vale lo último que se supo.
            pc -> return
            else -> activa
        }
        sono = sono || suena
        if (suena && !(pc && tarjeta)) llegan = true
    }

    companion object {
        /** Lo que tarda Android en contar que la PC empezó a sonar aquí, o que calló. */
        const val ASIENTO = 300L
    }
}

/** Cuánto lleva sin llegar la PC. */
class SinPc {
    private var desde = -1L

    fun mirar(conectada: Boolean, ahora: Long): Long {
        if (conectada) desde = -1 else if (desde < 0) desde = ahora
        return if (conectada) 0 else ahora - desde
    }

    companion object {
        /** Hasta aquí se mantiene despierto el celular. */
        const val DESPIERTO = 30_000L

        /** Y hasta aquí se la espera. */
        const val ESPERA = 30 * 60 * 1000L
    }
}

/**
 * Si el cliente que [Obediencia] mantuvo sin la PC ya gastó su búsqueda por el nombre:
 * si ella volvió con otra dirección, solo la encuentra uno nuevo. Con algo en marcha no
 * se cambia: el micrófono o el envío tienen que ver el corte, y no seguir con el otro.
 */
fun yaBusco(estado: Int, enMarcha: Boolean) = !enMarcha && (estado == Nativo.PC_CERRADA || estado == Nativo.SIN_PC)

/** Si la versión `a` es anterior a `b`, número a número. */
fun anterior(a: String, b: String): Boolean {
    val suyos = a.split('.').map { it.toIntOrNull() ?: 0 }
    val propios = b.split('.').map { it.toIntOrNull() ?: 0 }
    for (i in 0 until 3) {
        val x = suyos.getOrElse(i) { 0 }
        val y = propios.getOrElse(i) { 0 }
        if (x != y) return x < y
    }
    return false
}

/** Desde qué versión la PC sabe manejar la música de aquí. */
const val SABE_MANEJAR = "0.6.5"

/** Y desde cuál enseña qué canción es. */
const val SABE_TITULOS = "0.6.6"

/** Las teclas que se mandan por encargo de la PC, para no devolvérselas. */
object TeclaNuestra {
    private const val DURA = 1_000L

    @Volatile private var hasta = 0L

    fun mandar(ahora: Long) {
        hasta = ahora + DURA
    }

    /** Lo que llega ahora puede ser la nuestra, de vuelta. */
    fun es(ahora: Long) = ahora < hasta
}

/** Si se le puede creer a la escala fina del volumen, que Android no documenta. */
class EscalaFina {
    private var mal = -1L

    /** El paso fino y el de Android son el mismo sitio, con lo que cada uno redondee. */
    fun cuadra(fino: Int, grueso: Int, maximo: Int) = fino in 0..PASOS && abs(fino * maximo - grueso * PASOS) <= PASOS

    /** Mientras se mueve se leen uno antes y otro después: solo es malo si sigue. */
    fun vale(fino: Int, grueso: Int, maximo: Int, ahora: Long): Boolean {
        if (cuadra(fino, grueso, maximo)) mal = -1 else if (mal < 0) mal = ahora
        return mal < 0 || ahora - mal < DEMASIADO
    }

    companion object {
        const val PASOS = 150
        const val DEMASIADO = 2_000L
    }
}

/** El paso del volumen, de 0 a `maximo`, más cercano a `valor`, de 0 a 100. */
fun aPaso(valor: Int, maximo: Int) = (valor * maximo / 100f).roundToInt()

/** Y al revés: el de 0 a 100 que de verdad quedó. */
fun aValor(paso: Int, maximo: Int) = if (maximo > 0) (paso * 100f / maximo).roundToInt().coerceIn(0, 100) else 0
