package pe.rustwaves

import android.content.Context
import android.content.SharedPreferences
import java.util.Locale
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.Future

/**
 * Lo que este celular recuerda. La voz se comparte con la PC, que es quien la
 * guarda; lo demás es solo de aquí.
 */
object Ajustes {
    private lateinit var datos: SharedPreferences

    fun abrir(context: Context) {
        if (::datos.isInitialized) return
        datos = context.applicationContext.getSharedPreferences("ajustes", Context.MODE_PRIVATE)
        ingles = datos.getBoolean("ingles", Locale.getDefault().language != "es")
        // «voz» sigue como en la 0.6.0; lo que no cabe ahí, en «mejoras».
        val deSiempre = datos.getInt("voz", Voz.DE_FABRICA.empacar().toInt()).toLong() and 0xFFFFFFFFL
        voz = Voz.desempacar(deSiempre or (datos.getInt("mejoras", 0).toLong() shl 32))
        volumenes = leerVolumenes()
        TusFuentes.preparar(context.applicationContext)
        letras = Letras.leer(datos.getString("letras", "").orEmpty())
    }

    /** En memoria: se consulta en cada texto. */
    var ingles = false
        set(valor) {
            field = valor
            datos.edit().putBoolean("ingles", valor).apply()
        }

    /** En memoria: se consulta en cada texto. */
    var letras = Letras()
        set(valor) {
            field = valor
            datos.edit().putString("letras", valor.escribir()).apply()
        }

    /** Lo último que dijo la PC. En memoria: la captura lo mira a menudo. */
    @Volatile var voz = Voz.DE_FABRICA
        set(valor) {
            field = valor
            val n = valor.empacar()
            datos.edit().putInt("voz", n.toInt()).putInt("mejoras", (n ushr 32).toInt()).apply()
            // De un cuarto (0) a cuatro veces (100); en 50, como la capta el celular.
            Enlace.ganancia = Math.pow(2.0, (valor.volumen - 50) / 25.0).toFloat()
        }

    /** El micrófono elegido: 0 automático, 1 celular, 2 cable, 3 Bluetooth. */
    var microfono: Int
        get() = datos.getInt("microfono", 0)
        set(valor) = datos.edit().putInt("microfono", valor).apply()

    var luz: Boolean
        get() = datos.getBoolean("luz", true)
        set(valor) = datos.edit().putBoolean("luz", valor).apply()

    /** Si los bordes del micrófono y de quien escucha bailan con la voz. */
    var bordes: Boolean
        get() = datos.getBoolean("bordes", true)
        set(valor) = datos.edit().putBoolean("bordes", valor).apply()

    /** Cuánto se mueve la onda: 0 suave, 1 normal, 2 viva. */
    var reaccion: Int
        get() = datos.getInt("reaccion", 1)
        set(valor) = datos.edit().putInt("reaccion", valor).apply()

    var pantalla: Boolean
        get() = datos.getBoolean("pantalla", false)
        set(valor) = datos.edit().putBoolean("pantalla", valor).apply()

    /** Si la música de la PC sale en la barra del sistema ([Mando]). */
    var tarjeta: Boolean
        get() = datos.getBoolean("tarjeta", false)
        set(valor) = datos.edit().putBoolean("tarjeta", valor).apply()

    /** El botón rápido está en la barra del celular, según lo dijo Android. */
    var botonPuesto: Boolean
        get() = datos.getBoolean("botonPuesto", false)
        set(valor) = datos.edit().putBoolean("botonPuesto", valor).apply()

    /** El botón rápido no llegó a la PC la última vez. Se quita al conectar. */
    var sinPc: Boolean
        get() = datos.getBoolean("sinPc", false)
        set(valor) = datos.edit().putBoolean("sinPc", valor).apply()

    /** Se dijo que no del todo a los aparatos cercanos: Android ya no pregunta. */
    var sinCercanos: Boolean
        get() = datos.getBoolean("sinCercanos", false)
        set(valor) = datos.edit().putBoolean("sinCercanos", valor).apply()

    /** Se tocó «Seguir» para ver la batería de los aparatos. Solo cuenta antes de Android 12, que no lo pregunta. */
    var aparatos: Boolean
        get() = datos.getBoolean("aparatos", false)
        set(valor) = datos.edit().putBoolean("aparatos", valor).apply()

    // --- Lo que se envía a la PC. ---

    /** El sentido del botón de la izquierda: enviar a la PC o, si no, oírla. */
    var enviar: Boolean
        get() = datos.getBoolean("enviar", false)
        set(valor) = datos.edit().putBoolean("enviar", valor).apply()

    /** Todo lo que suene; si no, solo [apps]. */
    var todo: Boolean
        get() = datos.getBoolean("enviarTodo", true)
        set(valor) = datos.edit().putBoolean("enviarTodo", valor).apply()

    /** Los paquetes elegidos. Sin [todo] y sin ninguno, no se envía nada. */
    var apps: Set<String>
        get() = datos.getStringSet("enviarApps", null)?.toSet() ?: emptySet()
        set(valor) = datos.edit().putStringSet("enviarApps", valor).apply()

    /** Si el celular calla mientras envía. */
    var silenciar: Boolean
        get() = datos.getBoolean("silenciar", true)
        set(valor) = datos.edit().putBoolean("silenciar", valor).apply()

    /** Ya se leyó el aviso propio que va antes del de Android. */
    var avisoVisto: Boolean
        get() = datos.getBoolean("avisoVisto", false)
        set(valor) = datos.edit().putBoolean("avisoVisto", valor).apply()

    /**
     * El volumen que tenía cada salida que silenció el envío y aún no se
     * devolvió, como lo anota [Envio]. En memoria: el disco va detrás.
     */
    var volumenes = emptyMap<Int, Int>()
        private set

    /** Las notas del volumen se escriben de a una y en orden. */
    private val disco = Executors.newSingleThreadExecutor()

    private fun leerVolumenes() = datos.getString("volumenes", "").orEmpty().split(' ').mapNotNull { nota ->
        val partes = nota.split(':').mapNotNull(String::toIntOrNull)
        if (partes.size == 2) partes[0] to partes[1] else null
    }.toMap()

    private fun escribirVolumenes(): Future<Boolean> {
        val texto = volumenes.entries.joinToString(" ") { "${it.key}:${it.value}" }
        return disco.submit(Callable { datos.edit().putString("volumenes", texto).commit() })
    }

    /** Espera al disco: si la app muere en silencio, la nota tiene que estar. */
    fun anotarVolumen(salida: Int, volumen: Int): Boolean {
        val antes = volumenes
        volumenes = antes + (salida to volumen)
        return escribirVolumenes().get().also { if (!it) volumenes = antes }
    }

    /**
     * No espera al disco, que al apagar detendría la pantalla. Si la app muere
     * antes, la nota sobra: al abrirla se ve que ya suena y se borra.
     */
    fun olvidarVolumen(salida: Int) {
        volumenes = volumenes - salida
        escribirVolumenes()
    }
}

/** El texto en el idioma elegido. */
fun tx(es: String, en: String) = if (Ajustes.ingles) en else es
