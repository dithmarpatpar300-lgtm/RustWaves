package pe.rustwaves

import android.content.Context
import android.content.SharedPreferences
import java.util.Locale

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
        voz = Voz.desempacar(datos.getInt("voz", Voz.DE_FABRICA.empacar()))
    }

    /** En memoria: se consulta en cada texto. */
    var ingles = false
        set(valor) {
            field = valor
            datos.edit().putBoolean("ingles", valor).apply()
        }

    /** Lo último que dijo la PC. En memoria: la captura lo mira a menudo. */
    @Volatile var voz = Voz.DE_FABRICA
        set(valor) {
            field = valor
            datos.edit().putInt("voz", valor.empacar()).apply()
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
}

/** El texto en el idioma elegido. */
fun tx(es: String, en: String) = if (Ajustes.ingles) en else es
