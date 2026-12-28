package pe.rustwaves

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.audiofx.AudioEffect
import android.os.Build
import android.os.Handler
import android.os.SystemClock

/**
 * Los avisos con que otras apps cuentan qué suena, para [QueSuena]. Los puede
 * mandar cualquiera: solo sirven para enseñar un texto en la PC. Llegan en `reloj`.
 */
class AvisosDeMusica(private val context: Context, reloj: Handler, private val que: QueSuena, private val alLlegar: () -> Unit) {
    private val receptor = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // Lo que trae puede no poderse ni abrir.
            if (runCatching { leer(intent) }.isSuccess) alLlegar()
        }
    }

    init {
        val filtro = IntentFilter(CANCION).apply {
            addAction(ESTADO)
            addAction(AudioEffect.ACTION_OPEN_AUDIO_EFFECT_CONTROL_SESSION)
            addAction(AudioEffect.ACTION_CLOSE_AUDIO_EFFECT_CONTROL_SESSION)
        }
        if (Build.VERSION.SDK_INT >= 33) {
            // Vienen de otras apps: con el otro valor no llegarían.
            context.registerReceiver(receptor, filtro, null, reloj, Context.RECEIVER_EXPORTED)
        } else {
            @SuppressLint("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(receptor, filtro, null, reloj)
        }
    }

    fun parar() = context.unregisterReceiver(receptor)

    private fun leer(intent: Intent) {
        val ahora = SystemClock.elapsedRealtime()
        if (intent.action == CANCION || intent.action == ESTADO) {
            // Uno que no es del tipo que toca sale como si faltara. El de la canción, sin ella, viene vacío.
            que.aviso(
                id = intent.getStringExtra("id") ?: if (intent.action == CANCION) "" else null,
                titulo = intent.getStringExtra("track"),
                artista = intent.getStringExtra("artist"),
                dura = numero(intent, "length"),
                va = numero(intent, "playbackPosition"),
                suena = if (intent.hasExtra("playing")) intent.getBooleanExtra("playing", false) else null,
                tarde = System.currentTimeMillis() - intent.getLongExtra("timeSent", 0),
                ahora = ahora,
            )
            return
        }
        val paquete = intent.getStringExtra(AudioEffect.EXTRA_PACKAGE_NAME)?.takeIf { it.length in 1..NOMBRE } ?: return
        val sesion = intent.getIntExtra(AudioEffect.EXTRA_AUDIO_SESSION, 0)
        if (intent.action == AudioEffect.ACTION_OPEN_AUDIO_EFFECT_CONTROL_SESSION) {
            que.abre(paquete, sesion, ahora)
        } else {
            que.cierra(paquete, sesion)
        }
    }

    private fun numero(intent: Intent, cual: String) = intent.getIntExtra(cual, -1).takeIf { it >= 0 }?.toLong()

    private companion object {
        /** Los dos de Spotify, si la persona encendió «Device Broadcast Status». */
        const val CANCION = "com.spotify.music.metadatachanged"
        const val ESTADO = "com.spotify.music.playbackstatechanged"

        /** Lo más largo que puede ser el nombre de un paquete. */
        const val NOMBRE = 255
    }
}
