package pe.rustwaves

import android.annotation.SuppressLint
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

/**
 * Copia lo que suena en el celular y lo envía a la PC, con su notificación
 * fija. Solo lo arranca el botón de la pantalla, tras el permiso de Android; si
 * algo lo corta, no vuelve solo. Nunca crea una pantalla virtual, no guarda
 * nada y no pide el foco de audio.
 *
 * Todo pasa en el hilo principal, menos abrir, leer y soltar la grabadora
 * ([Toma]) y atender las teclas de volumen ([OidoVolumen]).
 */
class Envio : Service() {
    /** De qué se copia. [uids]: `null`, de todo; vacío, de nada. */
    private data class Fuente(val uids: List<Int>?, val nombres: List<String>) {
        /** Para la PC: vacío es todo. */
        val texto: String
            get() = when {
                uids == null -> ""
                uids.isEmpty() -> tx("Nada", "Nothing")
                else -> nombres.joinToString(", ")
            }

        companion object {
            fun elegida(context: Context): Fuente {
                if (Ajustes.todo) return Fuente(null, emptyList())
                val paquetes = context.packageManager
                // Las que ya no están instaladas no cuentan, y RustWaves nunca se copia.
                val apps = Ajustes.apps.mapNotNull { paquete ->
                    try {
                        val app = paquetes.getApplicationInfo(paquete, 0)
                        app.uid to paquetes.getApplicationLabel(app).toString()
                    } catch (_: PackageManager.NameNotFoundException) {
                        null
                    }
                }.filter { (uid, _) -> uid != Process.myUid() }.sortedBy { (_, nombre) -> nombre }
                return Fuente(apps.map { it.first }.distinct(), apps.map { it.second })
            }
        }
    }

    /**
     * Una grabadora con su hilo. Se para y se tira entera; no se reutiliza. Se
     * abre y se suelta en el turno de [Enlace.sonido]: nunca hay dos a la vez.
     */
    private class Toma(private val abrir: () -> AudioRecord, private val alFallar: (Toma) -> Unit) {
        private val seguir = AtomicBoolean(true)
        private val oido = AtomicInteger(0)

        // Solo se tocan en ese turno.
        private var grabadora: AudioRecord? = null
        private var hilo: Thread? = null

        fun empezar() = Enlace.sonido.execute {
            // Se paró antes de que le tocara.
            if (!seguir.get()) return@execute
            try {
                val nueva = abrir()
                grabadora = nueva
                hilo = Thread({ copiar(nueva) }, "envio").apply { start() }
            } catch (_: RuntimeException) {
                if (seguir.get()) alFallar(this)
            }
        }

        /** Deja de enviar ya; lo que tarde Android en soltarla no se espera. */
        fun parar() {
            seguir.set(false)
            Enlace.sonido.execute {
                // Suelta la lectura en curso; si el hilo ya acabó, no admite el stop.
                runCatching { grabadora?.stop() }
                hilo?.join(500)
            }
        }

        /** Lo leído desde la vez anterior: 0, nada; si no, [MUESTRAS] y [SONIDO]. */
        fun cortar() = oido.getAndSet(0)

        private fun copiar(grabadora: AudioRecord) {
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
            val trama = ShortArray(TRAMA)
            var llenas = 0
            try {
                grabadora.startRecording()
                while (seguir.get()) {
                    val leidas = grabadora.read(trama, llenas, TRAMA - llenas)
                    if (leidas <= 0) break
                    // Lo que falte llega en la siguiente lectura: no salen tramas a medias.
                    llenas += leidas
                    if (llenas < TRAMA) continue
                    llenas = 0
                    if (!seguir.get()) break
                    Nativo.enviarMusica(Enlace.id, trama)
                    val nuevo = if (trama.any { it.toInt() != 0 }) MUESTRAS or SONIDO else MUESTRAS
                    oido.updateAndGet { it or nuevo }
                    // Lo que se dibuja solo se calcula si alguien lo está viendo.
                    Enlace.ondaEnvio = if (Enlace.visible) Nativo.ondaPc(trama, TRAMA) else 0L
                }
            } catch (_: RuntimeException) {
                // Se cuenta abajo, como una lectura que falla.
            } finally {
                grabadora.release()
                Enlace.ondaEnvio = 0L
            }
            if (seguir.get()) alFallar(this)
        }

        companion object {
            const val MUESTRAS = 1
            const val SONIDO = 2
        }
    }

    private var proyeccion: MediaProjection? = null
    private var toma: Toma? = null
    private var fuente = Fuente(null, emptyList())
    private var inicio = 0
    private var despierto: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    private var vueltas = 0
    private var sinCliente = 0

    /** Lo que [Nativo.vigilarCaptura] recuerda de una vuelta a otra. */
    private var vigilia = 0

    /** Con esta fuente ya se copió algún sonido. */
    private var copiado = false

    /**
     * El volumen de antes de silenciar ([SIN_NOTA], [NO_TOCAR], [SU_SILENCIO];
     * con [MUDO], estaba en silencio) y en qué salida.
     */
    private var anotado = SIN_NOTA
    private var salidaAnotada = 0

    /** Con [SU_SILENCIO]: no es de la persona, quedó de los audífonos que se quitaron. */
    private var heredado = false

    /** Las teclas de volumen mueven la PC: lo último que ella dijo saber. */
    private var teclas = false

    /** Con las teclas para la PC, escucha mientras el celular tiene que callar. */
    private var oido: OidoVolumen? = null

    /**
     * Dónde queda callado con las teclas para la PC: en 1 y en silencio, porque
     * desde 0 la de bajar no se ve.
     */
    private var reposo = EN_SILENCIO

    /** La última salida vista (0, ninguna aún) y desde cuándo. */
    private var salidaVista = 0
    private var vistaDesde = 0L

    /** Lo último visto en [Ajustes.silenciar]. */
    private var silenciar: Boolean? = null

    /** Segundos seguidos sin nada elegido que enviar. */
    private var sinFuente = 0

    private val principal = Handler(Looper.getMainLooper())
    private val audio by lazy { getSystemService(AudioManager::class.java) }

    /** Android o la persona, desde la barra, cortaron la copia. */
    private val alTerminar = object : MediaProjection.Callback() {
        override fun onStop() = cortar()
    }

    private val latido = object : Runnable {
        override fun run() {
            if (mirar()) principal.postDelayed(this, PASO)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        inicio = startId
        when (intent?.action) {
            ENCENDER -> empezar(intent)
            FUENTE -> if (proyeccion != null) cambiar() else parar()
            // «Parar» desde la notificación.
            else -> {
                Enlace.paroAqui = true
                parar()
            }
        }
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes apaga el envío. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!Toque.esSuya(rootIntent)) parar()
    }

    override fun onDestroy() {
        terminar()
        // «Parar» desde la notificación, con la app cerrada.
        if (!Enlace.visible) Enlace.cerrar()
    }

    // --- Encender y apagar. ---

    private fun empezar(intent: Intent) {
        porLlegar--
        if (proyeccion != null) terminar()
        Enlace.enviando = querido
        fuente = Fuente.elegida(this)
        try {
            // Android 14+ exige el servicio en primer plano antes de pedir la copia.
            startForeground(AVISO, notificacion(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
            // Se apagó antes de que Android lo arrancara.
            if (!querido) return parar()
            @Suppress("DEPRECATION")
            val datos = intent.getParcelableExtra<Intent>(DATOS)
            val nueva = datos?.let {
                getSystemService(MediaProjectionManager::class.java)
                    .getMediaProjection(intent.getIntExtra(CODIGO, Activity.RESULT_CANCELED), it)
            }
            if (nueva == null) return cortar()
            nueva.registerCallback(alTerminar, principal)
            proyeccion = nueva
            grabar()
        } catch (_: RuntimeException) {
            return cortar()
        }
        despierto = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:envio")
            .apply { acquire(TOPE_MS) }
        wifi = getSystemService(WifiManager::class.java)
            .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "rustwaves:envio")
            .apply { acquire() }
        vueltas = 0
        sinCliente = 0
        anotado = SIN_NOTA
        teclas = false
        reposo = EN_SILENCIO
        salidaVista = 0
        silenciar = null
        vigilia = 0
        sinFuente = 0
        contar()
        // Si un envío anterior murió en silencio, ese volumen es el que se anota.
        devolver(audio, teclas)
        latido.run()
    }

    /** Lo deja todo como estaba. Vale repetirla. */
    private fun terminar() {
        principal.removeCallbacks(latido)
        Enlace.enviando = false
        Enlace.contarEnvio(null, null)
        // Lo primero, que el celular vuelva a sonar.
        synchronized(VOLUMEN) {
            oirTeclas(false)
            quitarSilencio()
            devolver(audio, teclas)
        }
        toma?.parar()
        toma = null
        proyeccion?.let {
            it.unregisterCallback(alTerminar)
            // En su turno: la grabadora aún puede estar copiando con ella.
            Enlace.sonido.execute { it.stop() }
        }
        proyeccion = null
        despierto?.release()
        despierto = null
        wifi?.release()
        wifi = null
        Enlace.envioSilenciado = false
    }

    /** Lo pidió una persona. */
    private fun parar() {
        terminar()
        // Con el número de arranque, un «enviar» recién llegado no se pierde.
        stopSelfResult(inicio)
    }

    /** Nadie lo pidió: la pantalla lo cuenta. */
    private fun cortar() {
        if (Enlace.enviando) {
            Enlace.envioCortado = true
            Enlace.paroAqui = true
        }
        parar()
    }

    // --- La copia. ---

    /** La persona cambió qué se envía: se rehace la grabadora con el mismo permiso. */
    private fun cambiar() {
        val nueva = Fuente.elegida(this)
        if (nueva == fuente) return
        fuente = nueva
        grabar()
        if (nueva.uids?.isEmpty() != true) {
            // Hay algo que enviar otra vez: se silencia ya, sin esperar al segundo.
            sinFuente = 0
            ajustarVolumen()
        }
        contar()
        getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
    }

    // La pantalla pide el permiso antes de encender; sin él, falla y se corta.
    @SuppressLint("MissingPermission")
    private fun grabar() {
        toma?.parar()
        toma = null
        vigilia = vigilia and DE_LA_FUENTE.inv()
        copiado = false
        val uids = fuente.uids
        val actual = proyeccion
        if (actual == null || uids?.isEmpty() == true) return
        val abrir = {
            val config = AudioPlaybackCaptureConfiguration.Builder(actual)
            USOS.forEach(config::addMatchingUsage)
            // Android no deja mezclar «solo estas» con «todas menos esta».
            if (uids == null) config.excludeUid(Process.myUid()) else uids.forEach(config::addMatchingUid)
            val formato = AudioFormat.Builder()
                .setSampleRate(FRECUENCIA)
                .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .build()
            // Sin pedir tamaño: al copiar lo que suena, Android pone siempre el mínimo.
            AudioRecord.Builder()
                .setAudioPlaybackCaptureConfig(config.build())
                .setAudioFormat(formato)
                .build()
        }
        toma = Toma(abrir) { suya -> principal.post { if (toma === suya) cortar() } }.apply { empezar() }
    }

    // --- Cada cuarto de segundo. ---

    /** `false` si el envío se acabó. */
    private fun mirar(): Boolean {
        // La pantalla ya dice que no se envía: aquí tampoco puede seguir. Un
        // arranque por llegar no se pierde.
        if (!Enlace.enviando) {
            parar()
            return false
        }
        val estado = Enlace.estado
        // Sin conexión ninguna apenas un instante es normal; si dura, se corta.
        sinCliente = if (estado == Nativo.SIN_CLIENTE) sinCliente + 1 else 0
        if (estado == Nativo.SIN_PC || estado == Nativo.REEMPLAZADO || estado == Nativo.OLVIDADO ||
            estado == Nativo.PC_CERRADA || sinCliente > VUELTAS_SIN_CLIENTE || Enlace.hayLlamada(this)
        ) {
            cortar()
            return false
        }
        // En la PC tocaron «Parar» o encendieron el parlante.
        if (Enlace.pideParar || Enlace.parlante == 1) {
            parar()
            return false
        }
        comprobarCopia()
        mirarTeclas()
        val quiere = Ajustes.silenciar
        // Si la salida está cambiando, se atiende en la siguiente vuelta.
        if (quiere != silenciar) mirarSalida()?.let { (salida, _) ->
            silenciar = quiere
            // Pedirlo otra vez vale aunque la persona hubiera tocado el volumen o ya
            // se hubiera devuelto, y vale para la salida de ahora; la nota de la
            // otra sigue en disco.
            if (quiere) vigilia = vigilia and QUE_SUENE.inv()
            if (anotado == NO_TOCAR || (quiere && anotado >= 0 && salida != salidaAnotada)) anotado = SIN_NOTA
            ajustarVolumen()
        }
        if (++vueltas % VUELTAS_POR_SEGUNDO == 0) segundo()
        return true
    }

    /** Si llega sonido con el celular callado y, si no, si tiene que sonar. */
    private fun comprobarCopia() {
        val oido = toma?.cortar() ?: return
        if (oido and Toma.SONIDO != 0) copiado = true
        val callado = anotado >= 0 && mirarSalida() == (salidaAnotada to 0)
        val antes = vigilia
        vigilia = Nativo.vigilarCaptura(antes, oido, oido == Toma.MUESTRAS && hayMedios(), callado, fuente.uids == null)
        // Ya, sin esperar al segundo: la vuelta que viene lo comprueba.
        if ((antes xor vigilia) and QUE_SUENE != 0) ajustarVolumen()
    }

    private fun segundo() {
        sinFuente = if (fuente.uids?.isEmpty() == true) sinFuente + 1 else 0
        ajustarVolumen()
        contar()
    }

    /**
     * Si algo de lo que se copia está sonando. Con el volumen en 0, Android quita
     * de la lista lo que suena.
     */
    private fun hayMedios() = if (audio.getStreamVolume(AudioManager.STREAM_MUSIC) == 0) {
        audio.isMusicActive
    } else {
        audio.activePlaybackConfigurations.any { it.audioAttributes.usage in USOS }
    }

    /** Le cuenta a la PC y a la pantalla de qué se envía y si no llega sonido. */
    private fun contar() {
        val negada = when {
            !Enlace.enviando || vigilia and NO_LLEGA == 0 -> null
            // De todo, Android no dice cuál es.
            fuente.uids == null -> ""
            // Con varias no se sabe; y si ya se copió algo, sí se deja.
            fuente.nombres.size == 1 && !copiado -> fuente.nombres[0]
            else -> null
        }
        Enlace.contarEnvio(if (Enlace.enviando) fuente.texto else null, negada)
    }

    // --- El volumen. ---

    private fun ajustarVolumen() {
        synchronized(VOLUMEN) {
            val (salida, actual) = mirarSalida() ?: return
            // Sin nada que enviar no tiene sentido callar; se espera un poco, por si
            // se está cambiando de app.
            val quiero = Enlace.enviando && Ajustes.silenciar && vigilia and QUE_SUENE == 0 &&
                !audio.isVolumeFixed && sinFuente < ESPERA_SIN_FUENTE
            oirTeclas(quiero && teclas)
            // Los audífonos que se callaron volvieron.
            if (quiero && teclas && salida != salidaAnotada && (anotado >= 0 || anotado == SU_SILENCIO)) {
                Ajustes.volumenes[salida]?.let {
                    anotado = it
                    salidaAnotada = salida
                }
            }
            // Con notas, el silencio de ahora puede ser el que puso el envío.
            val suSilencio = Ajustes.volumenes.isEmpty() && audio.isStreamMute(AudioManager.STREAM_MUSIC)
            when (Nativo.volumenEnvio(anotado, salidaAnotada, actual, salida, quiero, teclas, suSilencio)) {
                // Primero la nota, en disco; si no se pudo, no se silencia.
                SILENCIAR -> if (Ajustes.anotarVolumen(salida, actual)) {
                    anotado = actual
                    salidaAnotada = salida
                    if (teclas) callar(actual) else poner(audio, 0)
                }
                DEVOLVER -> {
                    devolver(audio, teclas)
                    if (salidaAnotada !in Ajustes.volumenes) anotado = SIN_NOTA
                }
                OLVIDAR -> {
                    if (anotado >= 0) Ajustes.olvidarVolumen(salidaAnotada)
                    anotado = NO_TOCAR
                }
                CONTAR -> atenderVolumen(-1, -1)
                ESPERAR -> {
                    anotado = SU_SILENCIO
                    salidaAnotada = salida
                    heredado = false
                }
                HEREDAR -> {
                    if (anotado >= 0) heredado = anotado and MUDO == 0
                    anotado = SU_SILENCIO
                    salidaAnotada = salida
                }
            }
            // Este envío pudo silenciar más de una salida: la de ahora también vuelve.
            if (!quiero) {
                quitarSilencio()
                // Lo que la persona haga desde aquí es suyo.
                if (anotado == SU_SILENCIO) anotado = SIN_NOTA
                devolver(audio, teclas)
            }
            Enlace.envioSilenciado = audio.getStreamVolume(AudioManager.STREAM_MUSIC) == 0
        }
    }

    /**
     * Si la PC deja que las teclas muevan su volumen. Mientras no hay conexión
     * vale lo último que dijo: un corte no hace sonar el celular.
     */
    private fun mirarTeclas() {
        val sabe = Enlace.sabeVolumen
        if (sabe < 0 || (sabe == 1) == teclas) return
        synchronized(VOLUMEN) {
            teclas = sabe == 1
            if (teclas) {
                // Lo que se calló sin saberlo está en 0.
                if (anotado >= 0 && mirarSalida() == (salidaAnotada to 0)) callar(0)
                if (anotado < 0) anotado = SIN_NOTA
            }
            ajustarVolumen()
        }
    }

    private fun oirTeclas(si: Boolean) {
        if (si == (oido != null)) return
        oido?.parar()
        oido = if (si) OidoVolumen(this, ::atenderVolumen) else null
    }

    /**
     * Algo movió el volumen: si fueron las teclas, se le pasa a la PC, y el
     * celular vuelve a callar. En el hilo de [OidoVolumen].
     */
    private fun atenderVolumen(antes: Int, ahora: Int) {
        synchronized(VOLUMEN) {
            // Ya no se envía o el volumen ya se devolvió: es lo último de antes.
            val suSilencio = anotado == SU_SILENCIO
            val conNota = anotado >= 0 && salidaAnotada in Ajustes.volumenes
            if (!Enlace.enviando || oido == null || !(suSilencio || conNota)) return
            val (salida, actual) = mirarSalida() ?: return
            val salidaMs = SystemClock.elapsedRealtime() - vistaDesde
            val desde = if (suSilencio) -1 else reposo
            val dicho = Nativo.teclaVolumen(desde, actual, antes, ahora, salida, salidaAnotada, salidaMs)
            when (dicho and 3) {
                // En el silencio de la persona no se baja: su volumen aún no se sabe.
                CALLAR -> if (suSilencio) mover(AudioManager.ADJUST_MUTE) else reposar(actual)
                REPONER -> reposar(0)
                ANOTAR -> {
                    // Antes que el disco, para que no suene mientras tanto.
                    mover(AudioManager.ADJUST_MUTE)
                    val nota = if (heredado) antes else antes or MUDO
                    if (Ajustes.anotarVolumen(salida, nota)) {
                        anotado = nota
                        callar(actual)
                    }
                }
            }
            val pasos = dicho shr 2
            if (pasos != 0) Enlace.moverVolumen(pasos)
        }
    }

    /** La primera vez, desde `actual`. Si aquí no calla en 1, en 0: solo se pierde la tecla de bajar. */
    private fun callar(actual: Int) {
        reposar(actual)
        if (audio.isStreamMute(AudioManager.STREAM_MUSIC)) return
        reposo = 0
        reposar(0)
    }

    /**
     * Calla y deja el volumen en [reposo], desde `actual` (0, en silencio). Baja
     * los pasos de más en vez de poner el número, que pisaría los que lleguen en
     * medio; bajar no quita el silencio.
     */
    private fun reposar(actual: Int) {
        if (reposo == 0) {
            poner(audio, 0)
            return
        }
        // Poner 1 quita el silencio; por eso va antes de callar.
        if (actual == 0) poner(audio, reposo)
        mover(AudioManager.ADJUST_MUTE)
        repeat(actual - reposo) { mover(AudioManager.ADJUST_LOWER) }
    }

    private fun mover(como: Int) = mover(audio, como)

    /** [salidaDeAhora], recordando desde cuándo es esa. */
    private fun mirarSalida() = synchronized(VOLUMEN) {
        salidaDeAhora(audio)?.also { (salida, _) ->
            if (salida != salidaVista) {
                // La primera no es un cambio.
                vistaDesde = if (salidaVista == 0) 0 else SystemClock.elapsedRealtime()
                salidaVista = salida
            }
        }
    }

    /**
     * Poner una salida en 0 deja muda la música en todas, y Android solo lo
     * quita al conectar un aparato, no al quitarlo. Si se silenciaron unos
     * audífonos y ya no están, la salida de ahora vuelve a sonar con el volumen
     * que tenía. Una sola vez: después, su silencio es de la persona.
     */
    private fun quitarSilencio() {
        if (anotado == SU_SILENCIO && heredado) {
            mover(AudioManager.ADJUST_UNMUTE)
            anotado = SIN_NOTA
        }
        if (anotado < 0 || anotado and MUDO != 0) return
        val (salida, _) = salidaDeAhora(audio) ?: return
        // La que sí tiene nota vuelve con [devolver].
        if (salida == salidaAnotada || salida in Ajustes.volumenes || !audio.isStreamMute(AudioManager.STREAM_MUSIC)) return
        mover(AudioManager.ADJUST_UNMUTE)
        anotado = SIN_NOTA
    }

    private fun notificacion(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CANAL, tx("Enviar a la PC", "Send to the PC"), NotificationManager.IMPORTANCE_LOW),
        )
        val abrir = PendingIntent.getActivity(this, 0, Intent(this, Pantalla::class.java), PendingIntent.FLAG_IMMUTABLE)
        val parar = PendingIntent.getService(
            this,
            3,
            Intent(this, Envio::class.java).setAction(PARAR),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CANAL)
            .setSmallIcon(R.drawable.ic_enviar)
            .setContentTitle(tx("Enviando el sonido a la PC", "Sending the sound to the PC"))
            .setContentText(fuente.texto.ifEmpty { tx("Todo el sonido de este celular.", "All the sound on this phone.") })
            .setContentIntent(abrir)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, tx("Parar", "Stop"), parar).build())
            .build()
    }

    companion object {
        private const val ENCENDER = "pe.rustwaves.ENVIAR"
        private const val FUENTE = "pe.rustwaves.FUENTE"
        private const val PARAR = "pe.rustwaves.PARAR_ENVIO"
        private const val CODIGO = "codigo"
        private const val DATOS = "datos"
        private const val CANAL = "envio"
        private const val AVISO = 3
        private const val FRECUENCIA = 48_000

        /** 10 ms de dos lados. */
        private const val TRAMA = 960
        private const val TOPE_MS = 12 * 60 * 60 * 1000L

        private const val PASO = 250L
        private const val VUELTAS_POR_SEGUNDO = 4

        /** 1,5 s, como el micrófono. */
        private const val VUELTAS_SIN_CLIENTE = 6

        /** Segundos con «Nada» elegido hasta que el celular vuelve a sonar. */
        private const val ESPERA_SIN_FUENTE = 5

        /** El volumen, como lo entiende y lo responde [Nativo.volumenEnvio]. */
        private const val SIN_NOTA = -1
        private const val NO_TOCAR = -2
        private const val SU_SILENCIO = -3
        private const val SILENCIAR = 1
        private const val DEVOLVER = 2
        private const val OLVIDAR = 3
        private const val CONTAR = 4
        private const val ESPERAR = 5
        private const val HEREDAR = 6

        /** En la nota de una salida: la persona la tenía en silencio, y así vuelve. */
        private const val MUDO = 1 shl 8

        /** Lo que responde [Nativo.teclaVolumen] en los dos bits bajos. */
        private const val CALLAR = 1
        private const val REPONER = 2
        private const val ANOTAR = 3

        /** El [reposo] de casi todos los celulares. */
        private const val EN_SILENCIO = 1

        /** El turno para tocar el volumen y sus notas, entre la pantalla y las teclas. */
        private val VOLUMEN = Any()

        /** En lo que devuelve [Nativo.vigilarCaptura]; [DE_LA_FUENTE] no vale para la siguiente. */
        private const val QUE_SUENE = 1 shl 9
        private const val NO_LLEGA = 1 shl 10
        private const val DE_LA_FUENTE = 0x65FF

        /** Lo que Android deja copiar: ni llamadas, ni avisos, ni alarmas. */
        private val USOS = listOf(AudioAttributes.USAGE_MEDIA, AudioAttributes.USAGE_GAME, AudioAttributes.USAGE_UNKNOWN)

        /** Arranques que Android aún no entrega y si se siguen queriendo. Solo en el hilo principal. */
        private var porLlegar = 0
        private var querido = false

        /** [codigo] y [datos] son la respuesta del diálogo de Android. */
        fun encender(context: Context, codigo: Int, datos: Intent) {
            querido = true
            // Antes de callar el parlante: la pantalla no debe volver a encenderlo.
            Enlace.enviando = true
            Enlace.envioCortado = false
            Parlante.callar(context)
            Enlace.paroAqui = false
            // El diálogo tapó la pantalla y pudo soltarse la conexión.
            Enlace.conectar(context)
            context.startForegroundService(
                Intent(context, Envio::class.java).setAction(ENCENDER).putExtra(CODIGO, codigo).putExtra(DATOS, datos),
            )
            porLlegar++
        }

        fun apagar(context: Context) {
            querido = false
            Enlace.paroAqui = true
            // La PC lo sabe ya, antes de lo que se le pida después.
            Enlace.enviando = false
            Enlace.envioCortado = false
            Enlace.contarEnvio(null, null)
            // Parar un arranque que aún no llega cierra la app: ese se para solo, al llegar.
            if (porLlegar == 0) context.stopService(Intent(context, Envio::class.java))
        }

        /** Cómo se llaman las apps elegidas que siguen instaladas; `null`, todo. */
        fun nombres(context: Context): List<String>? = Fuente.elegida(context).run { if (uids == null) null else nombres }

        /** Tras cambiar [Ajustes.todo] o [Ajustes.apps]. Sin enviar, no hace nada. */
        fun cambiarFuente(context: Context) {
            if (Enlace.enviando) context.startService(Intent(context, Envio::class.java).setAction(FUENTE))
        }

        /**
         * Devuelve el volumen que un envío dejó en 0, si la salida de ahora es la
         * que silenció. Barata: la pantalla la repite, porque esa salida puede
         * volver más tarde o la app pudo morir enviando.
         */
        fun devolverVolumen(context: Context) {
            if (!Enlace.enviando) devolver(context.getSystemService(AudioManager::class.java), teclas = false)
        }

        /** `teclas`: lo que haya subido era para la PC, no para el celular. */
        private fun devolver(audio: AudioManager, teclas: Boolean) {
            synchronized(VOLUMEN) {
                val notas = Ajustes.volumenes
                if (notas.isEmpty()) return
                val (salida, actual) = salidaDeAhora(audio) ?: return
                val nota = notas[salida] ?: return
                val listo = when (Nativo.volumenEnvio(nota, salida, actual, salida, false, teclas, false)) {
                    DEVOLVER -> poner(audio, nota and MUDO.inv()).also {
                        if (nota and MUDO != 0) mover(audio, AudioManager.ADJUST_MUTE)
                    }
                    OLVIDAR -> true
                    else -> false
                }
                // Si no se dejó cambiar, la nota queda para la próxima vez.
                if (listo) Ajustes.olvidarVolumen(salida)
            }
        }

        private fun mover(audio: AudioManager, como: Int) {
            runCatching { audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, como, 0) }
        }

        /** `false` si el sistema no lo dejó. */
        private fun poner(audio: AudioManager, volumen: Int): Boolean {
            runCatching { audio.setStreamVolume(AudioManager.STREAM_MUSIC, volumen, 0) }
            return (audio.getStreamVolume(AudioManager.STREAM_MUSIC) > 0) == (volumen > 0)
        }

        /** Por dónde suena la música y su volumen; `null` si está cambiando. */
        private fun salidaDeAhora(audio: AudioManager): Pair<Int, Int>? {
            val salida = salida(audio)
            val volumen = audio.getStreamVolume(AudioManager.STREAM_MUSIC)
            // Cada salida tiene su volumen: no se mezcla el de una con otra.
            return if (salida == salida(audio)) salida?.let { it to volumen } else null
        }

        /**
         * La clase de salida ([AudioDeviceInfo.getType]). Antes de Android 13 no
         * se puede preguntar por dónde suena: se supone por las conectadas.
         */
        private fun salida(audio: AudioManager): Int? {
            val tipos = if (Build.VERSION.SDK_INT >= 33) {
                val medios = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build()
                audio.getAudioDevicesForAttributes(medios).map { it.type }
            } else {
                audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).map { it.type }
            }
            return tipos.minByOrNull(::orden)
        }

        private fun orden(tipo: Int) = when (tipo) {
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
            AudioDeviceInfo.TYPE_BLE_SPEAKER,
            AudioDeviceInfo.TYPE_HEARING_AID,
            -> 0
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_USB_DEVICE,
            -> 1
            AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> 2
            else -> 3
        }
    }
}
