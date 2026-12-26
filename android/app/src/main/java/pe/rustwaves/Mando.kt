package pe.rustwaves

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import kotlin.math.abs

/**
 * La música de la PC en la barra del sistema, si la persona lo encendió. Lo
 * arranca la pantalla cuando algo suena; Android decide dónde se ve. No abre la
 * conexión, no toca sonido y no enciende el micrófono. Los títulos y la carátula
 * solo van en la sesión y en la notificación.
 */
class Mando : Service() {
    private val reloj = Handler(Looper.getMainLooper())
    private lateinit var sesion: MediaSession
    private var despierto: PowerManager.WakeLock? = null

    /** Desde cuándo no llega la PC; 0, llega. */
    private var perdida = 0L

    /** Cuándo sonaba por última vez. */
    private var sonaba = 0L

    /** Lo que Android tiene puesto: solo se le avisa si cambia. */
    private var dicho: Dicho? = null

    /** Por dónde se le dijo que iba, y cuándo: con eso él mueve la línea solo. */
    private var iba = 0L
    private var cuando = 0L

    /** Sin `medio`, o se `busca` la PC o en ella no suena nada. `callado`: los botones sí, qué suena no. */
    private data class Dicho(val medio: MedioPc?, val busca: Boolean, val tapa: Bitmap?, val callado: Boolean, val ingles: Boolean)

    private val latido = object : Runnable {
        override fun run() {
            if (mirar()) reloj.postDelayed(this, PASO) else stopSelf()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
        sesion = MediaSession(this, "RustWaves").apply {
            setSessionActivity(abrir())
            setCallback(
                object : MediaSession.Callback() {
                    override fun onPlay() = pedir(OrdenPc.SEGUIR)
                    override fun onPause() = pedir(OrdenPc.PAUSAR)
                    override fun onSkipToPrevious() = pedir(OrdenPc.ANTERIOR)
                    override fun onSkipToNext() = pedir(OrdenPc.SIGUIENTE)
                },
                reloj,
            )
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val accion = intent?.action
        if (accion == ENCENDER) {
            contar(Sonando.medio)
            startForeground(AVISO, notificacion(), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
            if (!vivo) empezar()
            return START_NOT_STICKY
        }
        val orden = OrdenPc.entries.firstOrNull { it.name == accion }
        if (vivo && orden != null) {
            pedir(orden)
        } else {
            // La quitaron de la barra: no vuelve hasta abrir la app otra vez.
            if (accion == QUITAR) quitada = true
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes se lleva la tarjeta. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!Toque.esSuya(rootIntent)) stopSelf()
    }

    override fun onDestroy() {
        vivo = false
        reloj.removeCallbacksAndMessages(null)
        sesion.isActive = false
        sesion.release()
        despierto?.release()
        Enlace.controlando = false
        if (!Enlace.visible) {
            olvidarTodo()
            Enlace.cerrar()
        }
    }

    private fun empezar() {
        vivo = true
        sonaba = SystemClock.elapsedRealtime()
        sesion.isActive = true
        // Dormido del todo, el celular dejaría de oír a la PC.
        despierto = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:mando")
            .apply { acquire(TOPE_MS) }
        reloj.post(latido)
    }

    /** `false` cuando le toca irse. */
    private fun mirar(): Boolean {
        val ahora = SystemClock.elapsedRealtime()
        // Con la app a la vista, la pantalla dice qué se mira; sin ella, solo esto, y sin baile.
        if (!Enlace.visible) Enlace.mirarControl(Mira.BARRA)
        val estado = Enlace.estado
        if (Enlace.pc == null || estado == Nativo.OLVIDADO || estado == Nativo.REEMPLAZADO) return false
        // La persona la apagó, aquí o en los ajustes de Android.
        if (!Ajustes.tarjeta || !seVe(this)) return false
        val enlazado = estado == Nativo.CONECTADO
        val permiso = Enlace.control?.permiso ?: -1
        val medio = Sonando.mirar(Enlace.control, enlazado, ahora)
        if (!Enlace.visible) Caratula.mirar(medio)
        if (enlazado && permiso == 0) return false
        // Recién vuelta la conexión, la PC aún no ha dicho nada.
        if (!enlazado || permiso < 0) {
            if (perdida == 0L) perdida = ahora
            if (ahora - perdida >= SIN_SENAL) return false
        } else {
            perdida = 0L
        }
        if (medio?.suena == true) sonaba = ahora
        val callada = ahora - sonaba
        // Enviándole música, la de la PC solo cuenta si suena otra cosa.
        if (callada >= PAUSA || Enlace.enviando && perdida == 0L && callada >= Sonando.HUECO) return false
        contar(medio)
        return true
    }

    /** Se lo dice a Android solo si cambió, o si la canción saltó de sitio. */
    private fun contar(medio: MedioPc?) {
        val callado = medio != null && oculto()
        val tapa = Caratula.imagen.takeIf { medio != null && !callado }
        val nuevo = Dicho(medio?.copy(va = 0), perdida != 0L, tapa, callado, Ajustes.ingles)
        val ahora = SystemClock.elapsedRealtime()
        val va = medio?.va ?: 0L
        val deberia = if (medio?.suena == true) iba + ahora - cuando else iba
        val cambio = nuevo != dicho
        if (!cambio && abs(va - deberia) < SALTO) return
        iba = va
        cuando = ahora
        dicho = nuevo
        sesion.setPlaybackState(estado(medio, nuevo.busca))
        if (!cambio) return
        sesion.setMetadata(datos(nuevo))
        if (vivo) getSystemService(NotificationManager::class.java).notify(AVISO, notificacion())
    }

    /** De aquí salen los botones desde Android 13. */
    private fun estado(medio: MedioPc?, busca: Boolean): PlaybackState {
        if (medio == null) {
            val como = if (busca) PlaybackState.STATE_CONNECTING else PlaybackState.STATE_PAUSED
            return PlaybackState.Builder().setState(como, 0, 0f).build()
        }
        var deja = 0L
        if (medio.pausa) deja = PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE
        if (medio.anterior) deja = deja or PlaybackState.ACTION_SKIP_TO_PREVIOUS
        if (medio.siguiente) deja = deja or PlaybackState.ACTION_SKIP_TO_NEXT
        val como = if (medio.suena) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
        return PlaybackState.Builder().setActions(deja).setState(como, medio.va, if (medio.suena) 1f else 0f).build()
    }

    private fun datos(dicho: Dicho) = MediaMetadata.Builder().run {
        putString(MediaMetadata.METADATA_KEY_TITLE, titulo(dicho))
        putString(MediaMetadata.METADATA_KEY_ARTIST, detalle(dicho))
        val dura = dicho.medio?.dura ?: 0L
        if (dura > 0) putLong(MediaMetadata.METADATA_KEY_DURATION, dura)
        dicho.tapa?.let { putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
        build()
    }

    /**
     * Bloqueado, y la persona eligió que ahí no se vean los avisos o lo que dicen,
     * en todos o en los de la música. En la tarjeta Android no lo tapa solo: lo hace esto.
     */
    private fun oculto(): Boolean {
        if (!getSystemService(KeyguardManager::class.java).isDeviceLocked) return false
        val suyos = getSystemService(NotificationManager::class.java).getNotificationChannel(CANAL)?.lockscreenVisibility
        return suyos == Notification.VISIBILITY_SECRET || suyos == Notification.VISIBILITY_PRIVATE || EN_BLOQUEO.any {
            runCatching { Settings.Secure.getInt(contentResolver, it, 1) }.getOrDefault(1) == 0
        }
    }

    private fun titulo(dicho: Dicho): String {
        val medio = dicho.medio
        return when {
            medio != null -> if (dicho.callado) nombreCanal() else medio.titulo.ifEmpty { medio.programa }
            dicho.busca -> tx("Buscando la PC", "Looking for the PC")
            else -> tx("No suena nada", "Nothing is playing")
        }
    }

    /** De quién es y dónde suena: a veces al lado hay música de este celular. */
    private fun detalle(dicho: Dicho): String {
        val medio = dicho.medio
        return when {
            dicho.busca || dicho.callado -> "RustWaves"
            medio == null || medio.artista.isEmpty() -> tx("En tu PC", "On your PC")
            else -> medio.artista + tx(" · en tu PC", " · on your PC")
        }
    }

    /** A la canción que se ve. El dibujo cambia cuando la PC lo confirma. */
    private fun pedir(orden: OrdenPc) {
        dicho?.medio?.let { Enlace.mandarPc(it.id, orden) }
    }

    private fun abrir() =
        PendingIntent.getActivity(this, 0, Intent(this, Pantalla::class.java), PendingIntent.FLAG_IMMUTABLE)

    private fun suyo(accion: String) =
        PendingIntent.getService(this, 4, Intent(this, Mando::class.java).setAction(accion), PendingIntent.FLAG_IMMUTABLE)

    private fun notificacion(): Notification {
        crearCanal(this)
        val puesto = requireNotNull(dicho)
        val medio = puesto.medio
        val estilo = Notification.MediaStyle().setMediaSession(sesion.sessionToken)
        // Con el contenido oculto en el bloqueo no se dice qué suena.
        val sinDecir = Notification.Builder(this, CANAL)
            .setSmallIcon(R.drawable.ic_nota)
            .setContentTitle("RustWaves")
            .setContentText(nombreCanal())
            .build()
        val nueva = Notification.Builder(this, CANAL)
            .setSmallIcon(if (puesto.busca) R.drawable.ic_pc else R.drawable.ic_nota)
            .setContentTitle(titulo(puesto))
            .setContentText(detalle(puesto))
            .setLargeIcon(puesto.tapa)
            .setContentIntent(abrir())
            .setDeleteIntent(suyo(QUITAR))
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(sinDecir)
            .setShowWhen(false)
            .setOngoing(true)
        // Desde Android 13 los botones salen de [estado]; antes, de aquí.
        if (Build.VERSION.SDK_INT < 33 && medio != null) estilo.setShowActionsInCompactView(*botones(nueva, medio))
        return nueva.setStyle(estilo).build()
    }

    /** Pone los que el programa deja usar y devuelve cuáles se ven con la tarjeta plegada: todos. */
    private fun botones(nueva: Notification.Builder, medio: MedioPc): IntArray {
        val hay = listOfNotNull(
            Triple(OrdenPc.ANTERIOR, R.drawable.ic_anterior, tx("Anterior", "Previous")).takeIf { medio.anterior },
            when {
                !medio.pausa -> null
                medio.suena -> Triple(OrdenPc.PAUSAR, R.drawable.ic_pausa, tx("Pausar", "Pause"))
                else -> Triple(OrdenPc.SEGUIR, R.drawable.ic_seguir, tx("Reproducir", "Play"))
            },
            Triple(OrdenPc.SIGUIENTE, R.drawable.ic_proxima, tx("Siguiente", "Next")).takeIf { medio.siguiente },
        )
        for ((orden, dibujo, nombre) in hay) {
            nueva.addAction(Notification.Action.Builder(Icon.createWithResource(this, dibujo), nombre, suyo(orden.name)).build())
        }
        return hay.indices.toList().toIntArray()
    }

    companion object {
        private const val ENCENDER = "pe.rustwaves.TARJETA"
        private const val QUITAR = "pe.rustwaves.QUITAR"
        private const val CANAL = "mando"
        private const val AVISO = 4
        private const val PASO = 500L

        /** Lo que Android guarda de los avisos con la pantalla bloqueada: si se ven y si dicen algo. */
        private val EN_BLOQUEO = listOf("lock_screen_show_notifications", "lock_screen_allow_private_notifications")

        /** Cuánto se busca la PC, y cuánto puede estar en pausa. */
        private const val SIN_SENAL = 30_000L
        private const val PAUSA = 10 * 60 * 1000L

        /** Menos que esto es lo que tarda en llegar, no un salto. */
        private const val SALTO = 2_000L
        private const val TOPE_MS = 12 * 60 * 60 * 1000L

        /** Ya en primer plano. Entre pedirlo y llegar Android tarda un instante. */
        private var vivo = false

        /** La quitaron de la barra desde que se abrió la app. */
        private var quitada = false

        /** La app se abrió: puede volver. */
        fun abierta() {
            quitada = false
        }

        /** La pantalla la pone cuando algo empieza a sonar: desde el fondo Android no deja. */
        fun encender(context: Context) {
            if (Enlace.controlando || quitada || !Ajustes.tarjeta || Enlace.pc == null) return
            if (Sonando.medio?.suena != true || !seVe(context)) return
            Enlace.controlando = true
            runCatching { context.startForegroundService(Intent(context, Mando::class.java).setAction(ENCENDER)) }
                .onFailure { Enlace.controlando = false }
        }

        fun apagar(context: Context) {
            // Parar un arranque que aún no llega cierra la app: ese se va solo, al llegar.
            if (vivo) context.stopService(Intent(context, Mando::class.java))
        }

        /** Sin nadie mirando, la PC deja de contar y aquí no queda ni un título. */
        fun olvidarTodo() {
            Enlace.mirarControl(Mira.NADA)
            Caratula.soltar()
            Sonando.soltar()
        }

        /**
         * Si Android la va a enseñar. Desde Android 13 la de la música sale sin
         * el permiso de avisar; solo la esconde quien apagó la suya.
         */
        fun seVe(context: Context): Boolean {
            val avisos = context.getSystemService(NotificationManager::class.java)
            val apagada = avisos.getNotificationChannel(CANAL)?.importance == NotificationManager.IMPORTANCE_NONE
            return !apagada && (Build.VERSION.SDK_INT >= 33 || avisos.areNotificationsEnabled())
        }

        private fun nombreCanal() = tx("Música de la PC", "PC music")

        private fun crearCanal(context: Context) {
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CANAL, nombreCanal(), NotificationManager.IMPORTANCE_LOW),
            )
        }
    }
}
