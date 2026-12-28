package pe.rustwaves

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.view.KeyEvent
import java.util.concurrent.atomic.AtomicBoolean

/**
 * La PC maneja la música de este celular, si la persona lo permitió: es el
 * sentido contrario de [Mando]. Lo arranca la pantalla, porque desde el fondo
 * Android no deja, y tampoco dejaría mover el volumen. Sabe si suena algo, y qué
 * solo si la otra app lo cuenta ([QueSuena]). Manda las mismas teclas que unos
 * audífonos.
 */
class Obediencia : Service() {
    /** Una pausa o un seguir que ya se mandó: se cumplió cuando la música hace caso. */
    private class Pendiente(val id: Long, val encargo: Long, val suena: Boolean)

    // Todo lo que se cuenta sale del hilo principal, para que llegue en orden.
    private val reloj = Handler(Looper.getMainLooper())
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val volumen by lazy { VolumenAqui(audio) }
    private val boveda by lazy { Boveda(this) }
    private var despierto: PowerManager.WakeLock? = null
    private val seguir = AtomicBoolean(true)

    private val musica = MusicaDeAqui()
    private val queSuena = QueSuena()
    private var avisos: AvisosDeMusica? = null
    private val ondas = OndasDeAqui(this) { onda, milihercios -> if (seMide()) Nativo.obedeceOnda(cliente, onda, milihercios) }
    private val sinPc = SinPc()
    private var pendiente: Pendiente? = null

    /** El cliente al que se le contó, y lo último que se le dijo: solo se repite si cambia. */
    private var cliente = 0L
    private var musicaDicha: Pair<Int, Boolean>? = null
    private var cancionDicha: QueSuena.Cancion? = null
    private var volumenDicho: Pair<Int, Boolean>? = null
    private var aparatoDicho: Pair<Int, Boolean>? = null

    /** El último paquete del que se buscó el nombre, y su nombre. */
    private var app = "" to ""

    /** Lo que dice el aviso ahora. */
    private var avisado: String? = null

    private val latido = object : Runnable {
        override fun run() {
            if (mirar()) reloj.postDelayed(this, PASO) else stopSelf()
        }
    }

    private val mirarMusica = Runnable { contarMusica() }

    /** Una app que abre y cierra sonidos lo llama sin parar: se juntan. */
    private fun mirarPronto() {
        if (!reloj.hasCallbacks(mirarMusica)) reloj.postDelayed(mirarMusica, JUNTAR)
    }

    private val alSonar = object : AudioManager.AudioPlaybackCallback() {
        override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>?) = mirarPronto()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ENCENDER) {
            startForeground(AVISO, notificacion(), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
            if (!vivo) empezar()
        } else {
            // «Dejar de hacerlo»: no vuelve hasta abrir la app otra vez.
            quitada = true
            // Con la app delante, o debajo del bloqueo, nadie la «abre otra vez»: se quita el permiso.
            if (Enlace.visible || Enlace.debajo) {
                boveda.musica = false
                conTitulo = false
            }
            negar()
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes lo apaga. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!Toque.esSuya(rootIntent)) stopSelf()
    }

    override fun onDestroy() {
        // Desde ya la PC sabe que no puede, y lo que esté en camino no se cumple.
        negar()
        seguir.set(false)
        if (vivo) audio.unregisterAudioPlaybackCallback(alSonar)
        avisos?.parar()
        ondas.medir(false)
        // El permiso era de otra PC: a la nueva aún no le ha llegado ninguno.
        if (!boveda.musica) conTitulo = false
        vivo = false
        reloj.removeCallbacksAndMessages(null)
        dormir()
        Enlace.obedeciendo = false
        // En una llamada, ya nadie diría que acabó.
        if (!Enlace.visible && !Enlace.hablando) Enlace.contar(Nativo.MIC_APAGADO)
        if (!Enlace.visible) Enlace.cerrar()
    }

    private fun empezar() {
        vivo = true
        audio.registerAudioPlaybackCallback(alSonar, reloj)
        avisos = AvisosDeMusica(this, reloj, queSuena, ::mirarPronto)
        val anterior = hilo
        hilo = Thread({ obedecer(anterior) }, "obediencia").apply { start() }
        reloj.post(latido)
    }

    /** `false` cuando le toca irse. */
    private fun mirar(): Boolean {
        val estado = Enlace.estado
        if (!boveda.musica || Enlace.pc == null) return false
        // Ese cliente ya no busca a la PC: hay que soltarlo para que al abrir la app haya otro.
        if (estado == Nativo.OLVIDADO || estado == Nativo.REEMPLAZADO) return false
        val conectada = estado == Nativo.CONECTADO
        // Volvió con una versión de antes: seguir conectado no serviría de nada.
        if (conectada && Enlace.versionPc.let { it.isNotEmpty() && anterior(it, SABE_MANEJAR) }) return false
        // Sin la pantalla nadie más le diría que la llamada acabó.
        if (!Enlace.visible && !Enlace.hablando) {
            Enlace.contar(if (Enlace.hayLlamada(this)) Nativo.MIC_LLAMADA else Nativo.MIC_APAGADO)
        }
        val lleva = sinPc.mirar(conectada, SystemClock.elapsedRealtime())
        if (lleva >= SinPc.ESPERA) return false
        // Dormido del todo, el celular dejaría de oír a la PC.
        if (lleva < SinPc.DESPIERTO) despertar() else dormir()
        contar()
        if (textoAviso() != avisado) getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
        return true
    }

    private fun despertar() {
        if (despierto?.isHeld == true) return
        despierto = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:obediencia")
            .apply { acquire(TOPE_MS) }
    }

    private fun dormir() {
        despierto?.takeIf { it.isHeld }?.release()
        despierto = null
    }

    // --- Lo que se le cuenta a la PC. En el hilo principal. ---

    private fun contar() {
        val id = Enlace.id
        if (id != cliente) {
            cliente = id
            musicaDicha = null
            cancionDicha = null
            volumenDicho = null
            aparatoDicho = null
            pendiente = null
            // Cada cliente nace sin permiso, y sin él no guarda lo demás. Se mira
            // después de saber cuál es: al emparejar se apaga antes de abrirlo.
            if (id != 0L && boveda.musica) Nativo.obedecePermiso(id, true)
        }
        contarMusica()
        contarVolumen()
        ondas.medir(seMide() && Nativo.obedeceMide(cliente) && volumen.paso() > 0)
    }

    /** Suena algo de aquí y solo eso: ni la PC, ni lo que ya se le envía entero. */
    private fun seMide() = musica.suena && !Parlante.sonando && !Enlace.enviando

    private fun contarMusica() {
        val callado = volumen.paso() == 0
        val sonidos = audio.activePlaybackConfigurations.count { it.audioAttributes.usage == AudioAttributes.USAGE_MEDIA }
        val ahora = SystemClock.elapsedRealtime()
        musica.mirar(sonidos, audio.isMusicActive, callado, Parlante.sonando, ahora, tarjeta = Enlace.controlando)
        queSuena.mirar(musica.suena, ahora)
        if (queSuena.conTitulo && boveda.musica) conTitulo = true
        if (cliente == 0L) return
        // Antes de que suena, para que la PC no enseñe un instante que no se sabe qué es.
        contarCancion(ahora)
        val nueva = musica.que to leLlegan()
        if (nueva != musicaDicha) {
            musicaDicha = nueva
            Nativo.obedeceSuena(cliente, nueva.first, nueva.second)
        }
        // Si no hace caso en 2 s, lo dice Rust.
        pendiente?.takeIf { it.suena == musica.suena }?.let {
            pendiente = null
            Nativo.obedeceResultado(it.id, it.encargo, true)
        }
    }

    private fun contarCancion(ahora: Long) {
        val nueva = queSuena.que
        if (nueva == cancionDicha) return
        cancionDicha = nueva
        if (nueva == null) return Nativo.obedeceCancion(cliente, "", "", "", 0, 0)
        Nativo.obedeceCancion(cliente, nombre(nueva.paquete), nueva.titulo, nueva.artista, nueva.dura, nueva.vaEn(ahora))
    }

    /** Como se llama esa app en el celular; vacío si no está: entonces no se cuenta nada suyo. */
    private fun nombre(paquete: String): String {
        if (paquete != app.first) {
            app = paquete to runCatching {
                packageManager.getApplicationLabel(packageManager.getApplicationInfo(paquete, 0)).toString()
            }.getOrDefault("")
        }
        return app.second
    }

    private fun contarVolumen() {
        if (cliente == 0L) return
        // Primero el paso: al leerlo se puede descubrir que la escala fina no sirve.
        val paso = volumen.paso()
        val pasos = volumen.maximo
        val aparato = pasos to ondas.puede
        if (aparato != aparatoDicho) {
            aparatoDicho = aparato
            Nativo.obedeceAparato(cliente, aparato.first, aparato.second)
        }
        val nuevo = if (seMueve()) {
            aValor(paso, pasos) to volumen.enSilencio()
        } else {
            -1 to false
        }
        if (nuevo == volumenDicho) return
        volumenDicho = nuevo
        Nativo.obedeceVolumen(cliente, nuevo.first, nuevo.second)
    }

    // --- Lo que pide la PC. En su hilo. ---

    private fun obedecer(anterior: Thread?) {
        // Dos esperando a la vez se repartirían los encargos.
        anterior?.join()
        while (seguir.get()) {
            val id = Enlace.id
            val encargo = if (id == 0L) SIN_CLIENTE else Nativo.obedeceEsperar(id)
            when {
                encargo == SIN_CLIENTE -> Thread.sleep(PASO)
                encargo != 0L && seguir.get() -> cumplir(id, encargo)
            }
        }
    }

    private fun cumplir(id: Long, encargo: Long) {
        when ((encargo and 0xFF).toInt()) {
            Nativo.OBEDECE_PAUSAR -> tocar(id, encargo, KeyEvent.KEYCODE_MEDIA_PAUSE, suena = false)
            Nativo.OBEDECE_SEGUIR -> tocar(id, encargo, KeyEvent.KEYCODE_MEDIA_PLAY, suena = true)
            Nativo.OBEDECE_ANTERIOR -> tocar(id, encargo, KeyEvent.KEYCODE_MEDIA_PREVIOUS)
            Nativo.OBEDECE_SIGUIENTE -> tocar(id, encargo, KeyEvent.KEYCODE_MEDIA_NEXT)
            Nativo.OBEDECE_VOLUMEN -> mover(id, encargo)
        }
    }

    /** `suena`, cómo se sabrá que hizo caso; `null`, no hay cómo: vale con mandarla. */
    private fun tocar(id: Long, encargo: Long, tecla: Int, suena: Boolean? = null) {
        // Sin nada que haya sonado, la tecla podría abrir una app cualquiera.
        if (!musica.sono || !leLlegan()) return Nativo.obedeceResultado(id, encargo, false)
        if (!Nativo.obedeceVale(id, encargo)) return
        TeclaNuestra.mandar(SystemClock.elapsedRealtime())
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, tecla))
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, tecla))
        if (suena == null) return Nativo.obedeceResultado(id, encargo, true)
        reloj.post {
            pendiente = Pendiente(id, encargo, suena)
            contarMusica()
        }
    }

    private fun mover(id: Long, encargo: Long) {
        val puede = seMueve()
        if (puede) {
            if (!Nativo.obedeceVale(id, encargo)) return
            // Después se cuenta el que quedó, no el pedido.
            volumen.poner((encargo shr 8 and 0xFF).toInt())
        }
        reloj.post {
            contarVolumen()
            Nativo.obedeceResultado(id, encargo, puede)
        }
    }

    /** Oyendo la PC y con su tarjeta puesta, las teclas le llegan a RustWaves y no a la otra app. */
    private fun leLlegan() = musica.llegan && !(Enlace.controlando && Parlante.sonando)

    /** Mientras se envía la música, el volumen es cosa de [Envio]: lo tiene en 0. */
    private fun seMueve() = !Enlace.enviando && !audio.isVolumeFixed

    // --- El aviso. ---

    private fun textoAviso(): String {
        val nombre = Enlace.nombrePc
        return when {
            Enlace.estado != Nativo.CONECTADO -> tx("Buscando la PC", "Looking for the PC")
            nombre.isEmpty() -> tx("Conectado con tu PC", "Connected to your PC")
            else -> tx("Conectado con ", "Connected to ") + nombre
        }
    }

    private fun notificacion(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CANAL, tx("Manejar mi música", "Control my music"), NotificationManager.IMPORTANCE_LOW),
        )
        val texto = textoAviso().also { avisado = it }
        val abrir = PendingIntent.getActivity(this, 0, Intent(this, Pantalla::class.java), PendingIntent.FLAG_IMMUTABLE)
        val dejar = PendingIntent.getService(
            this,
            5,
            Intent(this, Obediencia::class.java).setAction(DEJAR),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CANAL)
            .setSmallIcon(R.drawable.ic_nota)
            .setContentTitle(tx("Tu PC puede manejar tu música", "Your PC can control your music"))
            .setContentText(texto)
            .setContentIntent(abrir)
            .setShowWhen(false)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, tx("Dejar de hacerlo", "Stop"), dejar).build())
            .build()
    }

    companion object {
        private const val ENCENDER = "pe.rustwaves.OBEDECER"
        private const val DEJAR = "pe.rustwaves.DEJAR"
        private const val CANAL = "obediencia"
        private const val AVISO = 5
        private const val PASO = 500L
        private const val JUNTAR = 100L
        private const val TOPE_MS = 12 * 60 * 60 * 1000L
        private const val SIN_CLIENTE = Nativo.SIN_CLIENTE.toLong()

        /** Ya en primer plano. Entre pedirlo y llegar Android tarda un instante. */
        private var vivo = false

        /** Se tocó «Dejar de hacerlo» desde que se abrió la app. */
        private var quitada = false

        /** Llegó algún título de Spotify desde que se dio el permiso. En el hilo principal. */
        var conTitulo = false
            private set

        /** El que espera las órdenes, o el último que lo hizo. */
        private var hilo: Thread? = null

        /** La app se abrió, o se acaba de permitir: puede volver. */
        fun abierta() {
            quitada = false
        }

        /** La pantalla lo enciende en cuanto hay PC. Barato: lo repite en cada mirada. */
        fun encender(context: Context) {
            if (Enlace.obedeciendo || quitada || !Enlace.visible || Enlace.estado != Nativo.CONECTADO) return
            if (Enlace.pc == null || !Boveda(context).musica) return
            // Vacía, aún no la dijo.
            if (Enlace.versionPc.let { it.isEmpty() || anterior(it, SABE_MANEJAR) }) return
            Enlace.obedeciendo = true
            runCatching { context.startForegroundService(Intent(context, Obediencia::class.java).setAction(ENCENDER)) }
                .onFailure { Enlace.obedeciendo = false }
        }

        fun apagar(context: Context) {
            // Primero esto, sin esperar a que el servicio acabe.
            negar()
            conTitulo = false
            // Parar un arranque que aún no llega cierra la app: ese se va solo, al llegar.
            if (vivo) context.stopService(Intent(context, Obediencia::class.java))
        }

        private fun negar() {
            val id = Enlace.id
            if (id != 0L) Nativo.obedecePermiso(id, false)
        }
    }
}
