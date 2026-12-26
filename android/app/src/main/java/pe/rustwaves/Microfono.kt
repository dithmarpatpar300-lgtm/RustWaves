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
import android.media.AudioAttributes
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
import android.os.SystemClock
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.sqrt

/**
 * Captura mientras se habla, con su notificación fija. Solo lo arranca el
 * botón de la pantalla; si el sistema lo mata, no vuelve solo.
 */
class Microfono : Service() {
    /** Con qué se graba: la clase de micrófono y el tipo de captura. */
    private class Toma(val grabadora: AudioRecord, val clase: Int, val captura: Int) {
        val desde = SystemClock.elapsedRealtime()

        /** Lo que [Nativo.vigilarMicrofono] recuerda de una mirada a otra. */
        var vigilia = 0
    }

    /** Cada hilo de captura tiene la suya: uno atascado no revive con el siguiente. */
    private var seguir = AtomicBoolean(false)
    private var inicio = 0
    @Volatile private var llamada = false
    private var hilo: Thread? = null
    private var despierto: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null
    private var escuchaDeModo: Any? = null

    /** La caída que ya dice la notificación. */
    private var avisada = 0

    private val audio by lazy { getSystemService(AudioManager::class.java) }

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
        if (!Toque.esSuya(rootIntent)) stopSelf()
    }

    override fun onDestroy() {
        detener()
        despierto?.release()
        wifi?.release()
        if (Build.VERSION.SDK_INT >= 31) {
            (escuchaDeModo as AudioManager.OnModeChangedListener?)?.let(audio::removeOnModeChangedListener)
            // Los audífonos Bluetooth vuelven a lo suyo.
            audio.clearCommunicationDevice()
        }
        Enlace.levantar()
        Enlace.enUso = -1
        Enlace.sinSonido = false
        Enlace.hablando = false
        Enlace.silenciado = false
        Enlace.contar(if (llamada) Nativo.MIC_LLAMADA else Nativo.MIC_APAGADO)
        BotonRapido.anotarApagado()
        BotonRapido.reflejar()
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
                if (seguir.get()) avisar()
            }
        })
        return grabadora
    }

    /** La captura que pide la persona, salvo la que ese micrófono no puede. */
    private fun captura(clase: Int): Int {
        val pedida = Ajustes.voz.captura
        // Por Bluetooth, «Sin tratar» entrega solo silencio.
        return if (clase == Nativo.BLUETOOTH && pedida == Voz.SIN_TRATAR) Voz.NATURAL else pedida
    }

    /** Prepara la ruta hacia ese micrófono y abre la grabadora. */
    private fun abrir(clase: Int): Toma? {
        if (Build.VERSION.SDK_INT >= 31) {
            // El Bluetooth hay que pedirlo aparte; con los demás se suelta.
            val bluetooth = if (clase == Nativo.BLUETOOTH) {
                audio.availableCommunicationDevices.firstOrNull { Entradas.clase(it) == clase }
            } else {
                null
            }
            if (bluetooth != null) audio.setCommunicationDevice(bluetooth) else audio.clearCommunicationDevice()
        }
        val captura = captura(clase)
        val grabadora = grabadora(captura) ?: return null
        grabadora.preferredDevice = Entradas.buscar(audio, clase)
        return Toma(grabadora, clase, captura)
    }

    private fun empezar() {
        Enlace.levantar()
        // El Bluetooth elegido que no está ahora no tomará la voz solo al aparecer.
        if (Ajustes.microfono == 3 && Entradas.buscar(audio, Nativo.BLUETOOTH) == null) Enlace.aplazar()
        val clase = Enlace.eleccion(this) and 3
        var toma = abrir(clase)
        if (toma == null && clase != Nativo.CELULAR) {
            Enlace.caer(clase)
            toma = abrir(Nativo.CELULAR)
        }
        if (toma == null) {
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
        BotonRapido.reflejar()
        val suyo = inicio
        val primera = toma
        hilo = Thread({ capturar(primera, sigue, suyo) }, "voz").apply { start() }
    }

    /** Desde Android 12 el sistema avisa; antes hay que preguntar cada tanto. */
    private fun vigilarLlamadas() {
        if (Build.VERSION.SDK_INT < 31 || escuchaDeModo != null) return
        val escucha = AudioManager.OnModeChangedListener { modo ->
            if (modo != AudioManager.MODE_NORMAL) llamada = true
        }
        audio.addOnModeChangedListener(mainExecutor, escucha)
        escuchaDeModo = escucha
    }

    /** Si el micrófono en uso desapareció, se anota y se avisa. */
    private fun vigilarCaida(toma: Toma) {
        toma.vigilia = Nativo.vigilarMicrofono(
            toma.vigilia,
            toma.clase,
            Entradas.buscar(audio, toma.clase) != null,
            toma.grabadora.routedDevice?.let(Entradas::clase) ?: -1,
            Enlace.silenciado,
            Enlace.hayLlamada(this),
            SystemClock.elapsedRealtime() - toma.desde,
        )
        if (toma.vigilia and 16 == 0) return
        Enlace.caer(toma.clase)
        vibrar()
    }

    /** El micrófono pedido falló: se sigue por el celular. `null`, no hay cómo. */
    private fun respaldar(clase: Int): Toma? {
        if (clase == Nativo.CELULAR || llamada || Enlace.hayLlamada(this)) return null
        Enlace.caer(clase)
        vibrar()
        return abrir(Nativo.CELULAR)?.also { it.grabadora.startRecording() }
    }

    /** Dos toques, como aviso para que se sientan con la pantalla apagada. */
    private fun vibrar() {
        val vibrador = getSystemService(Vibrator::class.java)
        val toques = VibrationEffect.createWaveform(longArrayOf(0, 300, 150, 300), -1)
        if (Build.VERSION.SDK_INT >= 33) {
            vibrador.vibrate(toques, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_NOTIFICATION))
        } else {
            @Suppress("DEPRECATION")
            vibrador.vibrate(toques, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).build())
        }
    }

    /** Dice a la pantalla, a la PC y a la notificación por dónde entra la voz. */
    private fun contar(toma: Toma) {
        val clase = toma.grabadora.routedDevice?.let(Entradas::clase) ?: toma.clase
        Enlace.enUso = clase
        val nombre = if (clase == Nativo.BLUETOOTH) Entradas.nombreBluetooth(audio) else ""
        Enlace.contarMicrofono(clase, Enlace.caido != 0, nombre)
        if (Enlace.caido != avisada) {
            avisada = Enlace.caido
            avisar()
        }
    }

    private fun capturar(primera: Toma, sigue: AtomicBoolean, suyo: Int) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val trama = ShortArray(MUESTRAS)
        var toma = primera
        var elegida = Ajustes.microfono
        var fallo = false
        var tramas = 0
        var sinCliente = 0
        var enlace = Enlace.estado
        var mudas = 0
        if (Enlace.hayLlamada(this)) llamada = true
        try {
            toma.grabadora.startRecording()
            while (sigue.get() && !fallo) {
                var llenas = 0
                while (sigue.get() && llenas < MUESTRAS) {
                    val leidas = toma.grabadora.read(trama, llenas, MUESTRAS - llenas)
                    if (leidas <= 0) break
                    llenas += leidas
                }
                if (llenas < MUESTRAS) {
                    if (!sigue.get()) break
                    // Un cable o un Bluetooth pueden fallar al irse, antes de la siguiente mirada.
                    toma.grabadora.release()
                    toma = respaldar(toma.clase) ?: run {
                        fallo = true
                        break
                    }
                    continue
                }
                if (tramas++ % 25 == 0) {
                    if (Build.VERSION.SDK_INT < 31 && Enlace.hayLlamada(this)) llamada = true
                    // La PC manda en la voz también con la pantalla apagada.
                    Enlace.mirarPc()
                    // Apagado o con llamada no se reabre nada.
                    if (sigue.get() && !llamada) {
                        val preferencia = Ajustes.microfono
                        // Si la persona acaba de elegir otro, este no se ha caído.
                        if (preferencia == elegida) vigilarCaida(toma)
                        elegida = preferencia
                        // La grabadora se reabre aquí, sin arrancar nada desde la red.
                        val clase = Enlace.eleccion(this) and 3
                        if (clase != toma.clase || captura(clase) != toma.captura) {
                            toma.grabadora.release()
                            if (Enlace.silenciado) {
                                Enlace.silenciado = false
                                // La notificación no debe decir que otra app lo tiene.
                                avisar()
                            }
                            toma = abrir(clase)?.also { it.grabadora.startRecording() } ?: respaldar(clase) ?: run {
                                fallo = true
                                break
                            }
                            mudas = 0
                            Enlace.sinSonido = false
                            continue
                        }
                        contar(toma)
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
                    var cima = 0
                    for (muestra in trama) {
                        val x = muestra / 32768f
                        cima = maxOf(cima, abs(muestra.toInt()))
                        suma += x * x
                    }
                    Enlace.rms = sqrt(suma / MUESTRAS)
                    Enlace.ondaVoz = Nativo.ondaVoz(trama, MUESTRAS)
                    mudas = if (cima < NADA * ganancia) mudas + 1 else 0
                    Enlace.sinSonido = mudas >= TRAMAS_MUDAS
                } else {
                    // Sin nadie mirando no se mide; lo medido antes no vale.
                    mudas = 0
                    Enlace.sinSonido = false
                }
                // Si la PC ya no está para escuchar, el micrófono se apaga.
                val estado = Enlace.estado
                if (estado != enlace) {
                    enlace = estado
                    BotonRapido.reflejar()
                }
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
            toma.grabadora.release()
        }
        if (fallo && sigue.get()) Enlace.aviso = Aviso.MICROFONO
        // Con el número de arranque, un «hablar» recién llegado no se pierde.
        if (sigue.get()) Handler(Looper.getMainLooper()).post { stopSelfResult(suyo) }
    }

    private fun avisar() {
        getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
        // Lo que cambia la notificación cambia también el botón rápido.
        BotonRapido.reflejar()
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
                when {
                    Enlace.silenciado -> tx("Otra app tiene el micrófono", "Another app has the microphone")
                    Enlace.caido != 0 -> Entradas.caida(Enlace.caido)
                    else -> tx("RustWaves está enviando tu voz", "RustWaves is sending your voice")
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

        /** 8 s con la cima por debajo de [NADA] (unos -60 dB): no entra nada. */
        private const val TRAMAS_MUDAS = 800
        private const val NADA = 33

        fun hablar(context: Context) {
            context.startForegroundService(Intent(context, Microfono::class.java).setAction(HABLAR))
        }

        fun silenciar(context: Context) {
            context.stopService(Intent(context, Microfono::class.java))
        }
    }
}
