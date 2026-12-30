package pe.rustwaves

// Lo que se decide al enviar y al recibir archivos, sin Android para poder probarlo solo.

/** Por qué no sale un lote entero. */
enum class Tope { Demasiados, MuyGrande }

object ReglasTraspaso {
    const val MAS_ARCHIVOS = 100
    private const val GB = 1L shl 30
    private const val MAS_CADA_UNO = 2 * GB
    private const val MAS_TODOS = 4 * GB

    /** Lo que tiene que quedar libre en el celular después de guardar. */
    private const val LIBRE = GB

    /** Bytes en UTF-8, como `MAX_NOMBRE_ARCHIVO` en Rust. */
    private const val MAS_NOMBRE = 200

    /** Bytes que puede medir el nombre de una red. */
    private const val MAS_RED = 32

    /** El punto y 20 letras: lo más largo que Rust toma por un final (`final_de`). */
    private const val MAS_FINAL = 21

    /**
     * Si esa dirección la atendería la propia app: otra podría pedir así que se envíen sus claves. Android quita lo que
     * va antes de la última `@`, que es el usuario; aquí igual. Sin autoridad tampoco se le cree.
     */
    fun esPropia(autoridad: String?, paquete: String): Boolean {
        val suya = autoridad.orEmpty().substringAfterLast('@').lowercase()
        return suya.isEmpty() || suya == paquete || suya.startsWith("$paquete.")
    }

    /**
     * El nombre que dice otra app, para enseñarlo y ofrecerlo; vacío si no queda nada. Quien recibe lo vuelve a limpiar con
     * su regla completa (`nombre.rs`).
     */
    fun limpio(nombre: String): String {
        val todo = aLaVista(nombre.substringAfterLast('/').substringAfterLast('\\'))
        if (bytes(todo) <= MAS_NOMBRE) return todo
        // Un final larguísimo no es un final.
        val cola = cola(todo).takeIf { it.length <= MAS_FINAL }.orEmpty()
        return recortar(todo.dropLast(cola.length), MAS_NOMBRE - bytes(cola)).trimEnd() + cola
    }

    /** El nombre de una red, que lo escribe quien hizo el código; vacío si no lo dice o no queda nada. */
    fun red(nombre: String?) = recortar(aLaVista(nombre.orEmpty()), MAS_RED).trimEnd()

    /** Sin lo que no se ve ni lo que da la vuelta al texto, y con un solo espacio donde había varios. */
    private fun aLaVista(texto: String): String {
        val visto = StringBuilder()
        texto.codePoints().forEach {
            when {
                Character.isSpaceChar(it) -> if (!visto.endsWith(' ')) visto.append(' ')
                Character.getType(it).toByte() !in INVISIBLES -> visto.appendCodePoint(it)
            }
        }
        return visto.trim().toString()
    }

    /** Lo de después del último punto, en minúsculas. Como lo mira Android para decidir el tipo. */
    fun finalDe(nombre: String) = cola(nombre).drop(1).lowercase().ifEmpty { null }

    /** El mismo nombre con la hora antes del final: Android se cansa de numerar repetidos hacia los 30. */
    fun conHora(nombre: String, hora: String): String {
        val cola = cola(nombre)
        return "${nombre.dropLast(cola.length)} $hora$cola"
    }

    /** `null` si el lote cabe en un envío. */
    fun tope(tamanos: List<Long>): Tope? = when {
        tamanos.size > MAS_ARCHIVOS -> Tope.Demasiados
        // Primero cada uno: así la suma no puede dar la vuelta.
        tamanos.any { it > MAS_CADA_UNO } || tamanos.sum() > MAS_TODOS -> Tope.MuyGrande
        else -> null
    }

    /** Los bytes que faltan para que quepan; 0 si caben. */
    fun falta(libre: Long, bytes: Long) = maxOf(0, bytes - (libre - LIBRE))

    /** Lo que aparece o cambia bajo el dedo no hace caso al toque que iba para lo de antes. En milisegundos. */
    fun valeElToque(puesto: Long, ahora: Long) = ahora - puesto >= 500

    /** El final con su punto;vacío si no hay o si el nombre empieza ahí. */
    private fun cola(nombre: String): String {
        val punto = nombre.lastIndexOf('.')
        return if (punto > 0) nombre.substring(punto) else ""
    }

    private fun bytes(texto: String) = texto.toByteArray().size

    /** Por letras enteras. */
    private fun recortar(texto: String, tope: Int): String {
        var van = 0
        var hasta = 0
        while (hasta < texto.length) {
            val letra = Character.charCount(texto.codePointAt(hasta))
            van += bytes(texto.substring(hasta, hasta + letra))
            if (van > tope) break
            hasta += letra
        }
        return texto.substring(0, hasta)
    }

    private val INVISIBLES = setOf(Character.CONTROL, Character.FORMAT, Character.SURROGATE)
}
