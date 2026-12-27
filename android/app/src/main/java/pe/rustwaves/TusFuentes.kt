package pe.rustwaves

import android.content.Context
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontFamily
import android.net.Uri
import android.os.Handler
import android.os.Looper
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.util.concurrent.Executors

/**
 * Las fuentes que la persona abrió de un archivo. La app guarda su copia, una
 * carpeta por familia y un archivo por grosor, y no sale de este celular.
 */
object TusFuentes {
    private lateinit var carpeta: File
    private val leyendo = Executors.newSingleThreadExecutor()
    private val tipos = mutableMapOf<Pair<String, Int>, Typeface?>()

    /** Por orden, cada una con los grosores que de verdad tiene. */
    var todas = emptyList<Fuente>()
        private set

    fun preparar(context: Context) {
        carpeta = File(context.filesDir, "fuentes")
        mirar()
    }

    private fun mirar() {
        tipos.clear()
        todas = carpeta.listFiles().orEmpty()
            .mapNotNull { suya -> archivos(suya).keys.sorted().takeIf { it.isNotEmpty() }?.let { Fuente(Uri.decode(suya.name), it) } }
            .sortedBy { it.nombre.lowercase() }
    }

    fun llamada(nombre: String) = todas.find { it.nombre == nombre }

    private fun deLa(nombre: String) = File(carpeta, Uri.encode(nombre))

    /** De qué archivo sale cada grosor. Uno solo puede llevarlos todos: «300-700». */
    private fun archivos(familia: File): Map<Int, File> {
        val hay = mutableMapOf<Int, File>()
        for (archivo in familia.listFiles().orEmpty()) {
            val lleva = archivo.nameWithoutExtension.split('-').mapNotNull(String::toIntOrNull)
            when (lleva.size) {
                1 -> hay[lleva[0]] = archivo
                2 -> for (peso in PESOS) if (peso in lleva[0]..lleva[1]) hay.putIfAbsent(peso, archivo)
            }
        }
        return hay
    }

    /** `null` si el archivo dejó de poder leerse. */
    fun tipo(nombre: String, peso: Int): Typeface? = tipos.getOrPut(nombre to peso) {
        archivos(deLa(nombre))[peso]?.let { construir(it, peso, '-' in it.name) }
    }

    /** `null` si Android no puede con ella: no lo dice hasta que se construye. */
    private fun construir(archivo: File, peso: Int, varios: Boolean): Typeface? = try {
        val letra = Font.Builder(archivo).setWeight(peso)
        if (varios) letra.setFontVariationSettings("'wght' $peso")
        // Lo que le falte sale de la del celular.
        Typeface.CustomFallbackBuilder(FontFamily.Builder(letra.build()).build()).setSystemFallback("sans-serif").build()
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    /** Copia los archivos y dice en el hilo principal cuál quedó, o `null` si alguno no sirve. */
    fun abrir(context: Context, cuales: List<Uri>, alAcabar: (Fuente?) -> Unit) {
        val app = context.applicationContext
        leyendo.execute {
            val copias = File(app.cacheDir, "fuentes").apply { deleteRecursively(); mkdirs() }
            // De a una: varias grandes a la vez no caben en la memoria.
            val suyos = cuales.take(MAS_ARCHIVOS)
            val letras = suyos.asSequence().mapIndexed { i, uri -> leer(app, uri, File(copias, "$i")) }.takeWhile { it != null }
                .filterNotNull().toList()
            val guardada = if (letras.isEmpty() || letras.size < suyos.size) null else guardar(letras)
            copias.deleteRecursively()
            Handler(Looper.getMainLooper()).post {
                mirar()
                alAcabar(guardada?.let(::llamada))
            }
        }
    }

    private fun leer(app: Context, uri: Uri, copia: File): Leida? = try {
        val cabe = app.contentResolver.openInputStream(uri)?.use { copiar(it, copia) } ?: false
        if (cabe) Leida.de(copia)?.takeIf { construir(copia, it.uno, it.varios) != null } else null
    } catch (_: Exception) {
        // Quien lo entrega es otra app: puede fallar de cualquier forma.
        null
    }

    /** `false` si no es del tamaño de una fuente. */
    private fun copiar(entrada: InputStream, copia: File): Boolean = copia.outputStream().use { sale ->
        val trozo = ByteArray(64 * 1024)
        var todo = 0
        while (true) {
            val leidos = entrada.read(trozo)
            if (leidos < 0) break
            todo += leidos
            if (todo > MAS_GRANDE) return@use false
            sale.write(trozo, 0, leidos)
        }
        true
    }

    /** Devuelve la familia de la primera. */
    private fun guardar(letras: List<Leida>): String? = try {
        // Una cursiva solo vale si no vino también la recta.
        val puestos = mutableSetOf<Pair<String, String>>()
        for (letra in letras.sortedBy { it.cursiva }) {
            if (!puestos.add(letra.nombre to letra.pesos)) continue
            val suya = deLa(letra.nombre).apply { mkdirs() }
            // Entera o nada: un corte a medias no deja una fuente rota.
            if (!letra.archivo.renameTo(File(suya, "${letra.pesos}.ttf"))) throw IOException()
        }
        letras.first().nombre
    } catch (_: IOException) {
        null
    }

    fun quitar(nombre: String) {
        deLa(nombre).deleteRecursively()
        mirar()
    }

    /** Lo que un archivo dice de sí. `pesos`: el suyo, o desde y hasta. `uno`: cualquiera de ellos. */
    private class Leida(val nombre: String, val pesos: String, val cursiva: Boolean, val archivo: File, val uno: Int, val varios: Boolean) {
        companion object {
            fun de(archivo: File): Leida? {
                val (nombre, peso, cursiva, desde, hasta) =
                    Nativo.leerFuente(archivo.readBytes()).split('\n').takeIf { it.size == 5 } ?: return null
                val lleva = PESOS.filter { it in desde.toInt()..hasta.toInt() }
                val varios = lleva.size > 1
                val suyo = when {
                    peso.toInt() < 550 -> 400
                    peso.toInt() <= 650 -> 600
                    else -> 700
                }
                val pesos = if (varios) "$desde-$hasta" else "$suyo"
                return Leida(nombre, pesos, cursiva == "1", archivo, if (varios) lleva[0] else suyo, varios)
            }
        }
    }

    private val PESOS = listOf(400, 600, 700)
    private const val MAS_GRANDE = 32 * 1024 * 1024
    private const val MAS_ARCHIVOS = 8
}
