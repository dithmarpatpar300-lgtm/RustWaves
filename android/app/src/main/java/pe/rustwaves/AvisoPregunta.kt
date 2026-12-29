package pe.rustwaves

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import kotlin.concurrent.thread

/**
 * Lo que ofrece la PC: mira si cabe y lo presenta la pantalla o, si no está a la vista, un aviso que asoma. Quien escucha vive
 * lo que el cliente de [Enlace] y duerme hasta que cambia algo.
 */
object AvisoPregunta {
    private const val CANAL = "preguntas"
    private const val AVISO = 7
    private const val CUAL = "cual"
    private const val ARRANQUE = "arranque"

    /** Lo que Rust espera la respuesta, desde que se presenta. */
    private const val PLAZO = 60_000L
    private const val MARGEN = 1000L

    private val reloj = Handler(Looper.getMainLooper())

    // Lo demás, solo en el hilo de la pantalla.

    /**
     * Quien enseña las ofertas con la app a la vista: la pantalla lo pone al verse y lo quita al dejar de verse. Recibe el
     * número y dice si puede; con otra hoja que no se puede cerrar, `false`, y a la PC se le dice que está ocupado. La oferta
     * pasa a [FaseTraspaso.Preguntando], o a [FaseTraspaso.ALaVista], al volver de aquí.
     */
    var pantalla: ((Int) -> Boolean)? = null

    /** El envío del que habla el aviso puesto; 0, no hay. */
    private var puesto = 0

    /** Desde cuándo está puesto. */
    private var desde = 0L
    private var hasta = 0L

    /** Llegó algo y aún no se ha visto cómo acabó. */
    private var pendiente = false
    private val soltar = Runnable { if (!Enlace.visible) Enlace.cerrar() }

    /** Lo que queda para contestar, en milisegundos. */
    val quedan get() = maxOf(0, hasta - SystemClock.elapsedRealtime())

    /** El aviso de ese envío acaba de salir, quizá en el sitio de otro: el toque puede que no fuera para él. */
    fun reciente(n: Int) = n == puesto && !ReglasTraspaso.valeElToque(desde, SystemClock.elapsedRealtime())

    /** Lo llama [Enlace] con cada cliente nuevo. */
    fun oir(context: Context, id: Long) {
        val app = context.applicationContext
        thread(name = "ofertas") {
            var visto = 0L
            while (visto != Nativo.SIN_CLIENTE.toLong()) {
                visto = Nativo.traspasoEsperar(id, visto)
                // También al cerrarse el cliente: lo que se preguntaba ya no se puede contestar.
                revisar(app)
            }
        }
    }

    private fun revisar(app: Context) {
        val vista = Traspaso.ver()
        if (vista == null || vista.fase != FaseTraspaso.Mirando) {
            reloj.post { repasar(app) }
            return
        }
        reloj.post { pendiente = true }
        // Aquí, porque toca el disco.
        val falta = if (vista.archivos.isEmpty()) 0 else Descargas(app).falta(vista.archivos.filter { it.pasa }.sumOf { it.bytes })
        if (falta > 0) {
            Nativo.traspasoPresentar(vista.n, RespuestaTraspaso.SinEspacio.ordinal, falta)
        } else {
            reloj.post { presentar(app, vista.n) }
        }
    }

    private fun presentar(app: Context, n: Int) {
        // Pudo mirarse dos veces.
        if (Traspaso.ver()?.takeIf { it.n == n }?.fase != FaseTraspaso.Mirando) return
        val suya = pantalla.takeIf { Enlace.visible }
        val no = when {
            suya != null -> if (suya(n)) null else RespuestaTraspaso.Ocupado
            sePuedeAvisar(app) -> null
            // Nadie la vería: la PC lo sabe ya, sin esperar un minuto.
            else -> RespuestaTraspaso.NoALaVista
        }
        hasta = SystemClock.elapsedRealtime() + PLAZO
        Nativo.traspasoPresentar(n, no?.ordinal ?: Nativo.TRASPASO_PREGUNTAR, 0)
        if (no == null && suya == null) poner(app)
    }

    /** Se retira al contestar, al vencer y al cortarse. */
    private fun repasar(app: Context) {
        val vista = Traspaso.ver()
        if (pendiente && vista?.sinContestar != true) {
            pendiente = false
            // Pudo sostener ella sola la conexión. Con un margen, para que la respuesta llegue a la PC.
            reloj.postDelayed(soltar, MARGEN)
        }
        if (puesto == 0 || sirve(vista) && vista?.n == puesto) return
        // Nadie llegó a verla: al abrir la app no hay nada que contar.
        if (vista?.n == puesto && vista.fin == FinalTraspaso.Contesto) Nativo.traspasoVisto(puesto)
        quitar(app)
    }

    private fun sirve(vista: VistaTraspaso?) =
        vista?.sale == false && (vista.fase == FaseTraspaso.Preguntando || vista.fase == FaseTraspaso.ALaVista)

    /**
     * Pone el aviso de lo que esté sin contestar o sin cerrar; si no hay nada, no hace nada. La pantalla lo llama al dejar de
     * verse con esa hoja puesta, en `onStop`: desde ahí Android aún deja sostener la pregunta.
     */
    fun poner(context: Context) {
        val vista = Traspaso.ver()?.takeIf(::sirve) ?: return
        // También sin permiso de avisos: la persona puede volver dentro del minuto.
        if (vista.sinContestar) Traspaso.sostener(context)
        if (!sePuedeAvisar(context)) return
        puesto = vista.n
        desde = SystemClock.elapsedRealtime()
        avisos(context).notify(AVISO, notificacion(context, vista))
    }

    /** La pantalla lo llama al verse: desde ahí lo enseña ella. */
    fun quitar(context: Context) {
        puesto = 0
        avisos(context).cancel(AVISO)
    }

    /**
     * Se tocó el aviso de algo que ya no está: venció, o Android cerró la app, que solo lo tenía en la memoria. La pantalla
     * lo mira al abrirse y al llegarle otro `Intent`; cada toque se cuenta una vez.
     */
    fun seFue(intent: Intent): Boolean {
        val n = intent.getIntExtra(CUAL, 0)
        // Al volver desde recientes, Android repite el del último toque.
        if (n == 0 || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
        val nuestro = intent.getLongExtra(ARRANQUE, 0) == Process.getStartElapsedRealtime()
        intent.removeExtra(CUAL)
        // El número empieza otra vez con cada arranque.
        return !nuestro || Traspaso.ver()?.n != n
    }

    private fun avisos(context: Context) = context.getSystemService(NotificationManager::class.java)

    private fun sePuedeAvisar(context: Context): Boolean {
        val avisos = avisos(context)
        avisos.createNotificationChannel(
            NotificationChannel(CANAL, tx("Tu PC te envía algo", "Your PC sends you something"), NotificationManager.IMPORTANCE_HIGH),
        )
        // La persona pudo apagar solo este canal.
        return avisos.areNotificationsEnabled() &&
            avisos.getNotificationChannel(CANAL)?.importance != NotificationManager.IMPORTANCE_NONE
    }

    private fun notificacion(context: Context, vista: VistaTraspaso): Notification {
        val bloqueado = context.getSystemService(KeyguardManager::class.java).isDeviceLocked
        val modo = ModoAviso.de(vista.contenido, bloqueado, Build.VERSION.SDK_INT)
        val generico = base(context, vista)
            .setContentTitle(tx("Tu PC quiere enviarte algo", "Your PC wants to send you something"))
            .setContentText(tx("Toca para responder.", "Tap to answer."))
            .build()
        if (modo == ModoAviso.Generico) return generico
        val (titulo, texto) = textos(vista.contenido)
        val aviso = base(context, vista)
            .setContentTitle(titulo)
            .setContentText(texto)
            // Por si se bloquea con el aviso ya puesto.
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(generico)
        if (modo == ModoAviso.ConBotones && Build.VERSION.SDK_INT >= 31) {
            val rechazar = Traspaso.boton(context, Traspaso.RECHAZAR, vista.n)
            val aceptar = Traspaso.boton(context, Traspaso.ACEPTAR, vista.n, delante = true)
            aviso.addAction(Notification.Action.Builder(null, tx("Rechazar", "Decline"), rechazar).build())
            aviso.addAction(
                Notification.Action.Builder(null, tx("Aceptar", "Accept"), aceptar).setAuthenticationRequired(true).build(),
            )
        }
        return aviso.build()
    }

    private fun base(context: Context, vista: VistaTraspaso): Notification.Builder {
        val pide = Intent(context, Pantalla::class.java).putExtra(CUAL, vista.n).putExtra(ARRANQUE, Process.getStartElapsedRealtime())
        // Con número propio: los demás avisos abren la pantalla sin decir nada.
        val abrir = PendingIntent.getActivity(context, AVISO, pide, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val aviso =Notification.Builder(context, CANAL)
            .setSmallIcon(R.drawable.ic_bajar)
            .setContentIntent(abrir)
            .setShowWhen(false)
            .setOnlyAlertOnce(true)
        // Una pregunta se va con su minuto. Un enlace o un texto se queda, y quitarlo es haberlo visto.
        return if (vista.fase == FaseTraspaso.Preguntando) {
            aviso.setTimeoutAfter(maxOf(1, quedan))
        } else {
            aviso.setDeleteIntent(Traspaso.boton(context, Traspaso.VISTO, vista.n))
        }
    }

    /** Sin nombres ni contenido. */
    private fun textos(contenido: ContenidoTraspaso): Pair<String, String> = when (contenido) {
        is ContenidoTraspaso.Enlace ->
            tx("Tu PC te envió un enlace", "Your PC sent you a link") to tx("Toca para verlo.", "Tap to see it.")
        is ContenidoTraspaso.Texto ->
            tx("Tu PC te envió un texto", "Your PC sent you a text") to tx("Toca para verlo.", "Tap to see it.")
        is ContenidoTraspaso.Archivos -> {
            val pasan = contenido.lista.filter { it.pasa }
            tx("Tu PC te envía ", "Your PC is sending you ") + cuantos(pasan) to
                Traspaso.enTamano(pasan.sumOf { it.bytes }) + ". " + TextosTraspaso.enElAviso(pasan.size)
        }
    }

    private fun cuantos(lista: List<ArchivoTraspaso>): String {
        val son = lista.size
        return when (lista.map { it.tipo }.distinct().singleOrNull()) {
            TipoTraspaso.Foto -> if (son == 1) tx("una foto", "a photo") else tx("$son fotos", "$son photos")
            TipoTraspaso.Video -> if (son == 1) tx("un video", "a video") else tx("$son videos", "$son videos")
            else -> if (son == 1) tx("un archivo", "a file") else tx("$son archivos", "$son files")
        }
    }
}
