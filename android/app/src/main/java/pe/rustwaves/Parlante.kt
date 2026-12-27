package pe.rustwaves

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Toca el sonido de la PC, con su notificación fija. Lo arranca el botón de la
 * pantalla, o la PC mientras la app está a la vista; nunca solo al conectar.
 */
class Parlante : Service() {
    /** Cada hilo tiene la suya: uno atascado no revive con el siguiente. */
    private var seguir = AtomicBoolean(false)
    private var hilo: Thread? = null
    private var inicio = 0

    /** Hasta qué «escuchar» de [pedidos] llegó a este servicio. */
    private var atendido = 0

    /** Otra app pidió el sonido un momento (una llamada, un aviso hablado). */
    @Volatile private var pausa = false
    private var foco: AudioFocusRequest? = null
    private var despierto: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    private val audio by lazy { getSystemService(AudioManager::class.java) }

    /** Al sacar los audífonos, la PC no debe sonar de golpe en el altavoz. */
    private val desconexion = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = callar(context)
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
        registerReceiver(desconexion, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action != OIR) {
            // «Parar» desde la notificación.
            Enlace.paroAqui = true
            Enlace.oir(false)
            stopSelf()
            return START_NOT_STICKY
        }
        startForeground(AVISO, notificacion(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        inicio = startId
        atendido = pedidos
        if (hilo == null) empezar()
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes apaga el sonido. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!Toque.esSuya(rootIntent)) stopSelf()
    }

    override fun onDestroy() {
        seguir.set(false)
        // Un «escuchar» pedido después es de otro servicio: no se deshace.
        if (atendido == pedidos) {
            Enlace.oyendo = false
            Enlace.oir(false)
        }
        unregisterReceiver(desconexion)
        despierto?.release()
        wifi?.release()
        // Android tarda en soltar la pista y el foco: la pantalla no lo espera.
        val (viejo, suyo) = hilo to foco
        Enlace.sonido.execute {
            viejo?.join(500)
            suyo?.let(audio::abandonAudioFocusRequest)
        }
        if (!Enlace.visible) Enlace.cerrar()
    }

    private fun atributos() = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
        .build()

    private fun empezar() {
        val sigue = AtomicBoolean(true)
        val pedido = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(atributos())
            .setOnAudioFocusChangeListener { cambio ->
                // Ya apagado, quien le quita el foco puede ser el siguiente parlante.
                if (sigue.get()) when (cambio) {
                    // Otra app se queda con el sonido: se apaga, no se pelea.
                    AudioManager.AUDIOFOCUS_LOSS -> callar(this)
                    AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> pausa = true
                    AudioManager.AUDIOFOCUS_GAIN -> pausa = false
                }
            }
            .build()
        val pista = if (audio.requestAudioFocus(pedido) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) pista() else null
        if (pista == null) {
            Enlace.aviso = Aviso.PARLANTE
            Enlace.oir(false)
            stopSelf()
            return
        }
        foco = pedido
        despierto = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:parlante")
            .apply { acquire(TOPE_MS) }
        wifi = getSystemService(WifiManager::class.java)
            .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "rustwaves:parlante")
            .apply { acquire() }
        pausa = false
        seguir = sigue
        Enlace.oyendo = true
        val suyo = inicio
        // Suena cuando acabe el anterior: dos hilos a la vez se quitarían las tramas.
        hilo = Thread({ tocar(pista, sigue, suyo) }, "parlante").also { Enlace.sonido.execute(it::start) }
    }

    /** `null` si el sistema no la abre. */
    private fun pista(): AudioTrack? {
        val formato = AudioFormat.Builder()
            .setSampleRate(FRECUENCIA)
            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .build()
        val minimo = AudioTrack.getMinBufferSize(FRECUENCIA, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT)
        if (minimo <= 0) return null
        return runCatching {
            AudioTrack.Builder()
                .setAudioAttributes(atributos())
                .setAudioFormat(formato)
                .setBufferSizeInBytes(maxOf(minimo, TRAMA * 2 * 4))
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                .build()
        }.getOrNull()
    }

    private fun tocar(pista: AudioTrack, sigue: AtomicBoolean, suyo: Int) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        // Cabe la trama más larga que entrega el reloj.
        val trama = ShortArray(1200)
        val silencio = ShortArray(TRAMA)
        try {
            // Se empieza con la pista llena de silencio: desde aquí ella marca el
            // paso y se pide una trama por cada una que suena.
            val lleno = ShortArray(pista.bufferSizeInFrames * 2)
            pista.write(lleno, 0, lleno.size, AudioTrack.WRITE_NON_BLOCKING)
            pista.play()
            // La PC o un corte lo apagan: se deja de tocar.
            while (sigue.get() && Enlace.parlante == 1) {
                val salen = if (pausa) 0 else Nativo.sonido(Enlace.id, trama)
                val escritas = if (salen > 0) pista.write(trama, 0, salen) else pista.write(silencio, 0, TRAMA)
                if (escritas < 0) {
                    Enlace.aviso = Aviso.PARLANTE
                    break
                }
                // Lo que se dibuja solo se calcula si alguien lo está viendo.
                Enlace.ondaPc = if (Enlace.visible && salen > 0) Nativo.ondaPc(trama, salen) else 0L
            }
        } catch (e: RuntimeException) {
            Enlace.aviso = Aviso.PARLANTE
        } finally {
            pista.release()
            Enlace.ondaPc = 0L
        }
        // Con el número de arranque, un «escuchar» recién llegado no se pierde.
        if (sigue.get()) Handler(Looper.getMainLooper()).post { stopSelfResult(suyo) }
    }

    private fun notificacion(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CANAL, tx("Parlante", "Speaker"), NotificationManager.IMPORTANCE_LOW),
        )
        val abrir = PendingIntent.getActivity(this, 0, Intent(this, Pantalla::class.java), PendingIntent.FLAG_IMMUTABLE)
        val parar = PendingIntent.getService(
            this,
            2,
            Intent(this, Parlante::class.java).setAction(PARAR),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CANAL)
            .setSmallIcon(R.drawable.ic_altavoz)
            .setContentTitle(tx("RustWaves está sonando tu PC", "RustWaves is playing your PC"))
            .setContentIntent(abrir)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, tx("Parar", "Stop"), parar).build())
            .build()
    }

    companion object {
        private const val OIR = "pe.rustwaves.OIR"
        private const val PARAR = "pe.rustwaves.PARAR"
        private const val CANAL = "parlante"
        private const val AVISO = 2
        private const val FRECUENCIA = 48_000

        /** 10 ms de dos lados. */
        private const val TRAMA = 960
        private const val TOPE_MS = 12 * 60 * 60 * 1000L

        /** Cuántas veces se pidió escuchar. Solo en el hilo principal. */
        private var pedidos = 0

        fun oir(context: Context) {
            pedidos++
            // Oír la PC y enviarle lo de aquí no van a la vez.
            if (Enlace.enviando) Envio.apagar(context)
            Enlace.paroAqui = false
            Enlace.oir(true)
            Enlace.oyendo = true
            context.startForegroundService(Intent(context, Parlante::class.java).setAction(OIR))
        }

        fun callar(context: Context) {
            Enlace.paroAqui = true
            // Primero se le dice a la PC: la pantalla no debe volver a encenderlo.
            Enlace.oir(false)
            // La pantalla lo muestra ya, sin esperar a que el servicio acabe.
            Enlace.oyendo = false
            context.stopService(Intent(context, Parlante::class.java))
        }
    }
}
