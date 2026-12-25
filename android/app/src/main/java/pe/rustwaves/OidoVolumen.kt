package pe.rustwaves

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.os.SystemClock

/**
 * Avisa de cada cambio del volumen de medios, con el de antes y el de ahora (-1
 * si solo cambió el silencio). En su propio hilo: si esperara a la pantalla, una
 * tecla mantenida llegaría a todo volumen.
 */
class OidoVolumen(private val context: Context, private val alMover: (antes: Int, ahora: Int) -> Unit) {
    private val hilo = HandlerThread("volumen", Process.THREAD_PRIORITY_URGENT_AUDIO).apply { start() }
    private val audio = context.getSystemService(AudioManager::class.java)

    private val receptor = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // El [URGENTE] no lo trae: ya hizo lo suyo con llegar.
            if (intent.getIntExtra("android.media.EXTRA_VOLUME_STREAM_TYPE", -1) != AudioManager.STREAM_MUSIC) return
            alMover(
                intent.getIntExtra("android.media.EXTRA_PREV_VOLUME_STREAM_VALUE", -1),
                intent.getIntExtra("android.media.EXTRA_VOLUME_STREAM_VALUE", -1),
            )
        }
    }

    private val turno = Handler(hilo.looper)

    /** Cuándo salió el último [URGENTE]. Solo en [hilo]. */
    private var ultimo = 0L

    private val apurar = Runnable {
        ultimo = SystemClock.uptimeMillis()
        context.sendBroadcast(Intent(URGENTE).setPackage(context.packageName).addFlags(Intent.FLAG_RECEIVER_FOREGROUND))
    }

    /**
     * Con la app detrás, Android guarda medio segundo el aviso del volumen. Esto
     * llega antes, sin decir qué cambió: un aviso urgente propio hace que
     * entregue ya los que esperaban. Una app que abre y cierra sonidos lo llama
     * sin parar: el primero sale ya y los siguientes se juntan. Si el celular
     * suena, fue la tecla de subir, y no espera.
     */
    private val alSonar = object : AudioManager.AudioPlaybackCallback() {
        override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>?) {
            val suena = audio.getStreamVolume(AudioManager.STREAM_MUSIC) > 0
            turno.removeCallbacks(apurar)
            turno.postAtTime(apurar, if (suena) 0 else ultimo + JUNTAR_MS)
        }
    }

    init {
        // Android los usa desde siempre, aunque sus nombres no están en la interfaz pública.
        val filtro = IntentFilter("android.media.VOLUME_CHANGED_ACTION").apply {
            addAction("android.media.STREAM_MUTE_CHANGED_ACTION")
            addAction(URGENTE)
        }
        if (Build.VERSION.SDK_INT >= 33) {
            context.registerReceiver(receptor, filtro, null, turno, Context.RECEIVER_NOT_EXPORTED)
        } else {
            // Los del volumen solo los manda Android, y el propio no hace nada.
            @SuppressLint("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(receptor, filtro, null, turno)
        }
        audio.registerAudioPlaybackCallback(alSonar, turno)
    }

    fun parar() {
        audio.unregisterAudioPlaybackCallback(alSonar)
        context.unregisterReceiver(receptor)
        hilo.quit()
    }

    private companion object {
        const val URGENTE = "pe.rustwaves.VOLUMEN_YA"
        const val JUNTAR_MS = 50L
    }
}
