package pe.rustwaves

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioRecordingConfiguration
import android.media.MediaRecorder
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.sqrt

/**
 * Captura mientras se habla, con su notificación fija. Solo lo arranca el
 * botón de la pantalla; si el sistema lo mata, no vuelve solo.
 */
class Microfono : Service() {
    /** Cada hilo de captura tiene la suya: uno atascado no revive con el siguiente. */
    private var seguir = AtomicBoolean(false)
    private var inicio = 0
    @Volatile private var llamada = false
    private var hilo: Thread? = null
    private var despierto: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null
    private var escuchaDeModo: Any? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action != HABLAR) {
            stopSelf()
            return START_NOT_STICKY
        }
        // El tipo «micrófono» existe desde Android 11.
        if (Build.VERSION.SDK_INT >= 30) {
            startForeground(AVISO, notificacion(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        } else {
            startForeground(AVISO, notificacion())
        }
        inicio = startId
        if (hilo == null) empezar()
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes apaga el micrófono. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        stopSelf()
    }

    override fun onDestroy() {
        detener()
        despierto?.release()
        wifi?.release()
        if (Build.VERSION.SDK_INT >= 31) {
            (escuchaDeModo as AudioManager.OnModeChangedListener?)?.let {
                getSystemService(AudioManager::class.java).removeOnModeChangedListener(it)
            }
        }
        Enlace.hablando = false
        Enlace.silenciado = false
        Enlace.contar(if (llamada) Nativo.MIC_LLAMADA else Nativo.MIC_APAGADO)
        // «Silenciar» desde la notificación, con la app cerrada.
        if (!Enlace.visible) Enlace.cerrar()
    }

    private fun detener() {
        seguir.set(false)
        hilo?.join(500)
        hilo = null
    }

    /** `null` si el sistema no la abre. */
    // Sin permiso no se llega aquí: la pantalla lo pide antes.
    @SuppressLint("MissingPermission")
    private fun grabadora(captura: Int): AudioRecord? {
        val minimo = AudioRecord.getMinBufferSize(FRECUENCIA, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        val grabadora = AudioRecord(
            when (captura) {
                Voz.NATURAL -> MediaRecorder.AudioSource.VOICE_RECOGNITION
                Voz.SIN_TRATAR -> MediaRecorder.AudioSource.UNPROCESSED
                else -> MediaRecorder.AudioSource.VOICE_COMMUNICATION
            },
            FRECUENCIA,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            maxOf(minimo, MUESTRAS * 4),
        )
        if (grabadora.state != AudioRecord.STATE_INITIALIZED) {
            grabadora.release()
            return null
        }
        grabadora.registerAudioRecordingCallback(mainExecutor, object : AudioManager.AudioRecordingCallback() {
            override fun onRecordingConfigChanged(configs: MutableList<AudioRecordingConfiguration>) {
                val callado = configs.any { it.isClientSilenced }
                if (callado == Enlace.silenciado) return
                Enlace.silenciado = callado
                // La notificación no debe decir que envía voz si no envía nada.
                if (seguir.get()) getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
            }
        })
        return grabadora
    }

    private fun empezar() {
        val captura = Ajustes.voz.captura
        val grabadora = grabadora(captura)
        if (grabadora == null) {
            Enlace.aviso = Aviso.MICROFONO
            stopSelf()
            return
        }
        vigilarLlamadas()
        if (despierto == null) {
            despierto = getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:voz")
                .apply { acquire(TOPE_MS) }
            wifi = getSystemService(WifiManager::class.java)
                .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "rustwaves:voz")
                .apply { acquire() }
        }
        llamada = false
        val sigue = AtomicBoolean(true)
        seguir = sigue
        Enlace.hablando = true
        Enlace.contar(Nativo.MIC_ENCENDIDO)
        val suyo = inicio
        hilo = Thread({ capturar(grabadora, captura, sigue, suyo) }, "voz").apply { start() }
    }

    /** Desde Android 12 el sistema avisa; antes hay que preguntar cada tanto. */
    private fun vigilarLlamadas() {
        if (Build.VERSION.SDK_INT < 31 || escuchaDeModo != null) return
        val escucha = AudioManager.OnModeChangedListener { modo ->
            if (modo != AudioManager.MODE_NORMAL) llamada = true
        }
        getSystemService(AudioManager::class.java).addOnModeChangedListener(mainExecutor, escucha)
        escuchaDeModo = escucha
    }

    private fun capturar(primera: AudioRecord, captura: Int, sigue: AtomicBoolean, suyo: Int) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val trama = ShortArray(MUESTRAS)
        var grabadora = primera
        var abierta = captura
        var fallo = false
        var tramas = 0
        var sinCliente = 0
        // Un filtro de un polo para separar los agudos.
        var medio = 0f
        if (Enlace.hayLlamada(this)) llamada = true
        try {
            grabadora.startRecording()
            while (sigue.get() && !fallo) {
                var llenas = 0
                while (sigue.get() && llenas < MUESTRAS) {
                    val leidas = grabadora.read(trama, llenas, MUESTRAS - llenas)
                    if (leidas <= 0) {
                        fallo = true
                        break
                    }
                    llenas += leidas
                }
                if (llenas < MUESTRAS) break
                if (tramas++ % 25 == 0) {
                    if (Build.VERSION.SDK_INT < 31 && Enlace.hayLlamada(this)) llamada = true
                    // La PC manda en la voz también con la pantalla apagada. La
                    // captura se reabre aquí, sin arrancar nada desde la red.
                    Enlace.mirarPc()
                    val pedida = Ajustes.voz.captura
                    // Apagado o con llamada no se reabre nada.
                    if (pedida != abierta && sigue.get() && !llamada) {
                        grabadora.release()
                        if (Enlace.silenciado) {
                            Enlace.silenciado = false
                            // La notificación no debe decir que otra app lo tiene.
                            getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
                        }
                        grabadora = grabadora(pedida) ?: run {
                            fallo = true
                            break
                        }
                        grabadora.startRecording()
                        abierta = pedida
                        continue
                    }
                }
                // Con una llamada se calla. Solo vuelve con otro toque.
                if (llamada) {
                    Enlace.aviso = Aviso.LLAMADA
                    break
                }
                val ganancia = Enlace.ganancia
                if (ganancia != 1f) {
                    for (i in trama.indices) {
                        trama[i] = (trama[i] * ganancia).toInt().coerceIn(-32768, 32767).toShort()
                    }
                }
                Nativo.enviar(Enlace.id, trama)
                // Lo que se dibuja solo se calcula si alguien lo está viendo.
                if (Enlace.visible) {
                    var suma = 0f
                    var altos = 0f
                    var cima = 0
                    for (muestra in trama) {
                        val x = muestra / 32768f
                        cima = maxOf(cima, abs(muestra.toInt()))
                        medio += 0.26f * (x - medio)
                        suma += x * x
                        altos += (x - medio) * (x - medio)
                    }
                    val total = sqrt(suma / MUESTRAS)
                    Enlace.rms = total
                    Enlace.pico = cima / 32768f
                    Enlace.agudos = if (total > 0f) sqrt(altos / MUESTRAS) / total else 0f
                }
                // Si la PC ya no está para escuchar, el micrófono se apaga.
                val estado = Enlace.estado
                // Sin conexión ninguna apenas un instante es normal; si dura, se apaga.
                sinCliente = if (estado == Nativo.SIN_CLIENTE) sinCliente + 1 else 0
                if (estado == Nativo.REEMPLAZADO || estado == Nativo.OLVIDADO ||
                    estado == Nativo.PC_CERRADA || estado == Nativo.SIN_PC || sinCliente > TRAMAS_SIN_CLIENTE
                ) {
                    break
                }
            }
        } catch (e: RuntimeException) {
            fallo = true
        } finally {
            grabadora.release()
        }
        if (fallo && sigue.get()) Enlace.aviso = Aviso.MICROFONO
        // Con el número de arranque, un «hablar» recién llegado no se pierde.
        if (sigue.get()) Handler(Looper.getMainLooper()).post { stopSelfResult(suyo) }
    }

    private fun notificacion(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CANAL, tx("Micrófono", "Microphone"), NotificationManager.IMPORTANCE_LOW),
        )
        val abrir = PendingIntent.getActivity(this, 0, Intent(this, Pantalla::class.java), PendingIntent.FLAG_IMMUTABLE)
        val callar = PendingIntent.getService(
            this,
            1,
            Intent(this, Microfono::class.java).setAction(SILENCIAR),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CANAL)
            .setSmallIcon(R.drawable.ic_mic)
            .setContentTitle(
                if (Enlace.silenciado) {
                    tx("Otra app tiene el micrófono", "Another app has the microphone")
                } else {
                    tx("RustWaves está enviando tu voz", "RustWaves is sending your voice")
                },
            )
            .setContentIntent(abrir)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, tx("Silenciar", "Mute"), callar).build())
            .build()
    }

    companion object {
        private const val HABLAR = "pe.rustwaves.HABLAR"
        private const val SILENCIAR = "pe.rustwaves.SILENCIAR"
        private const val CANAL = "microfono"
        private const val AVISO = 1
        private const val FRECUENCIA = 48_000
        private const val MUESTRAS = 480
        private const val TOPE_MS = 12 * 60 * 60 * 1000L

        /** 1,5 s. */
        private const val TRAMAS_SIN_CLIENTE = 150

        fun hablar(context: Context) {
            context.startForegroundService(Intent(context, Microfono::class.java).setAction(HABLAR))
        }

        fun silenciar(context: Context) {
            context.stopService(Intent(context, Microfono::class.java))
        }
    }
}
