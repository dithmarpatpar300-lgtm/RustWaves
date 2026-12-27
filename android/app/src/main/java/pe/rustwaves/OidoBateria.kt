package pe.rustwaves

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.Looper

/**
 * La batería de este celular, sin permiso: la que Android tiene a mano llega al
 * registrarse, y después cada cambio. Avisa si cambió la carga o si está
 * cargando y, mientras carga, cada minuto con lo que falta: eso Android no lo
 * avisa. `null`, sin dato. Todo en el hilo de la pantalla.
 */
class OidoBateria(private val context: Context, private val al: (BateriaAqui?) -> Unit) : BroadcastReceiver() {
    private val gestor = context.getSystemService(BatteryManager::class.java)
    private val reloj = Handler(Looper.getMainLooper())
    private val vuelta = Runnable { contar() }

    /** La primera se cuenta siempre: quien escucha es nuevo, aunque sea la misma de antes. */
    private var contada = false

    init {
        val filtro = IntentFilter(Intent.ACTION_BATTERY_CHANGED)
        if (Build.VERSION.SDK_INT >= 33) {
            context.registerReceiver(this, filtro, Context.RECEIVER_NOT_EXPORTED)
        } else {
            // Solo lo manda Android.
            @SuppressLint("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(this, filtro)
        }
    }

    override fun onReceive(context: Context, intent: Intent) {
        val ahora = leer(intent)
        val antes = dicha
        if (contada && ahora == antes) return
        contada = true
        if (ahora != antes) {
            dicha = ahora
            noAlcanza = ahora?.cargando == true && antes?.cargando == true && ahora.carga < antes.carga
        }
        contar()
    }

    private fun leer(intent: Intent): Bateria? {
        val nivel = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val escala = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 0)
        if (nivel < 0 || escala <= 0) return null
        val carga = minOf(100, nivel * 100 / escala)
        // Llena, Android deja de decir que carga aunque siga enchufada.
        val llena = carga == 100 && intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
        return Bateria(carga, llena || intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1) == BatteryManager.BATTERY_STATUS_CHARGING)
    }

    private fun contar() {
        reloj.removeCallbacks(vuelta)
        val suya = dicha
        val carga = suya?.cargando == true && suya.carga < 100
        al(suya?.let { BateriaAqui(BateriaAqui.CELULAR, "", it, if (carga && !noAlcanza) falta() else 0) })
        if (carga) reloj.postDelayed(vuelta, MINUTO)
    }

    /** Los minutos que calcula Android; 0, no lo sabe. */
    private fun falta(): Int {
        val ms = gestor.computeChargeTimeRemaining()
        return if (ms in 1 until DIA) ((ms + MINUTO - 1) / MINUTO).toInt() else 0
    }

    fun parar() {
        context.unregisterReceiver(this)
        // En su hilo: así no queda una vuelta a medias que se vuelva a citar.
        reloj.post { reloj.removeCallbacks(vuelta) }
    }

    private companion object {
        const val MINUTO = 60_000L
        const val DIA = 24 * 60 * MINUTO

        // Mientras viva la app: al volver a ella se escucha de nuevo, y el cargador sigue siendo el mismo.

        /** Lo último que dijo Android. */
        var dicha: Bateria? = null

        /** Baja estando enchufado: el tiempo que calcula Android no se va a cumplir. */
        var noAlcanza = false
    }
}
