package pe.rustwaves

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ClipData
import android.content.ClipDescription
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import java.util.Locale

/** Por qué no salió un envío. Los cuatro primeros, en el orden de [Nativo.traspasoPuede]. */
enum class NoSalio {
    SinConexion,

    /** La PC es de una versión que no sabe recibir. */
    PcAntigua,

    /** Hay otro en marcha, o un enlace o un texto sin cerrar. */
    Ocupado,

    /** Vacío, o algo que no se envía. */
    NoVale,

    /** Una clave de más de 1000 letras: en un archivo quedaría a la vista en el disco. */
    ClaveLarga,
}

/** Un archivo que ya está en Descargas › RustWaves, con el nombre que tiene de verdad. */
class Recibido(val uri: Uri, val nombre: String)

/**
 * Envía o recibe con la pantalla apagada o en otra app. Se enciende al enviar o al aceptar y se apaga al terminar. Sostiene la
 * conexión mientras tanto, pero no la abre. Lo que se ve sale de [ver]; esto solo mueve los archivos entre el disco y Rust, en
 * su propio hilo: el de la voz no espera al disco.
 *
 * Todo lo de fuera se llama desde el hilo de la pantalla.
 */
class Traspaso : Service() {
    private val reloj = Handler(Looper.getMainLooper())
    private var despierto: PowerManager.WakeLock? = null
    private var renovado = 0L
    private var wifi: CandadoWifi? = null

    /** Entre encenderse y [terminar]. */
    private var vivo = false
    private var orden = 0

    /** El envío que se lleva; 0, aún se espera a la PC. */
    private var n = 0

    /** Hasta cuándo se espera a la PC. */
    private var limite = 0L

    /** Desde cuándo acabó sin que su hilo haya vuelto, o sin que haya salido la respuesta; 0, sigue. */
    private var acabado = 0L

    /** Aún no se envía ni se recibe nada: solo se espera a que la persona conteste, con la app fuera de la vista. */
    private var sosteniendo = false

    /** Lo que dice el aviso ahora. */
    private var avisado: Pair<String, Int>? = null

    private val latido = object : Runnable {
        override fun run() {
            if (mirar()) reloj.postDelayed(this, if (n == 0 && !sosteniendo) PASO_BUSCANDO else PASO) else terminar()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        orden = startId
        val cual = intent?.getIntExtra(CUAL, 0) ?: 0
        when (intent?.action) {
            ENVIAR -> {
                sosteniendo = false
                empezar()
                reloj.post(latido)
            }
            SOSTENER -> esperar()
            ACEPTAR -> {
                val cuales = intent.getIntArrayExtra(CUALES)
                // Desde el aviso, que pudo cambiar de oferta bajo el dedo: la pregunta sigue puesta.
                if (cuales == null && AvisoPregunta.reciente(cual)) {
                    esperar()
                } else {
                    sosteniendo = false
                    empezar()
                    aceptar(cual, cuales)
                    reloj.post(latido)
                }
            }
            CANCELAR -> cancelar(n)
            RECHAZAR -> if (!AvisoPregunta.reciente(cual)) rechazar(cual)
            VISTO -> Nativo.traspasoVisto(cual)
        }
        // Un botón del aviso puede llegar sin nada en marcha.
        if (!vivo) stopSelf(startId)
        return START_NOT_STICKY
    }

    /** Quitar la app de la lista de recientes lo corta; su hilo borra lo que quedó a medias. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (vivo && !Toque.esSuya(rootIntent)) cancelar(n)
    }

    override fun onDestroy() {
        if (!vivo) return
        // Android lo quitó: su hilo se entera por Rust y acaba solo.
        if (!sosteniendo) cancelar(n)
        terminar()
    }

    private fun esperar() {
        // Con un envío que aún no se soltó, ya lo sostiene ese.
        sosteniendo = n == 0 && !buscando
        empezar()
        reloj.post(latido)
    }

    private fun empezar() {
        // Antes que nada: si tarda, Android cierra la app.
        startForeground(AVISO, notificacion(ver()), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        vivo = true
        // «Aceptar» en el aviso no pasa por [encender].
        if (!sosteniendo) Enlace.traspasando = true
        limite = SystemClock.elapsedRealtime() + ESPERA
        despertar()
        if (wifi == null) wifi = CandadoWifi(this, "traspaso")
        reloj.removeCallbacks(latido)
    }

    private fun terminar() {
        vivo = false
        reloj.removeCallbacksAndMessages(null)
        apuntar(ver())
        saliente?.resto?.anotar()
        n = 0
        acabado = 0
        // Sosteniendo no eran suyas: las pudo poner un envío que viene detrás.
        if (!sosteniendo) {
            buscando = false
            Enlace.traspasando = false
        }
        sosteniendo = false
        val suyo = cerrado
        cerrado = null
        if (suyo != null && suyo == (ver()?.n ?: 0)) cerrar(this)
        despierto?.takeIf { it.isHeld }?.release()
        despierto = null
        wifi?.soltar()
        wifi = null
        if (!Enlace.visible) Enlace.cerrar()
        stopForeground(STOP_FOREGROUND_REMOVE)
        // Si ya se pidió otro, Android no hace caso y ese sigue.
        stopSelf(orden)
    }

    /** `false` cuando ya no queda nada que hacer. */
    private fun mirar(): Boolean {
        val ahora = SystemClock.elapsedRealtime()
        if (n == 0 && !sosteniendo) return buscando && buscar(ahora)
        val vista = ver()
        if (sosteniendo) {
            if (vista?.sinContestar == true) {
                acabado = 0
                return !Enlace.visible
            }
            // Un poco más, para que la respuesta llegue a la PC antes de soltar la conexión.
            if (acabado == 0L) acabado = ahora
            return ahora - acabado < PASO
        }
        apuntar(vista)
        if (vista == null || vista.n != n || vista.fase == FaseTraspaso.Fin) {
            // Su hilo avisa al volver. Si está esperando a otra app que no contesta, no retiene el aviso ni los candados.
            if (acabado == 0L) acabado = ahora
            return ahora - acabado < TOPE_HILO
        }
        // Rust lo corta si deja de avanzar, así que esto no se renueva para siempre.
        if (ahora - renovado > TOPE_DESPIERTO / 3) despertar()
        if (textos(vista) != avisado) getSystemService(NotificationManager::class.java).notify(AVISO, notificacion(vista))
        return true
    }

    /** Cómo va lo que se envía, para [Resto]. */
    private fun apuntar(vista: VistaTraspaso?) {
        if (vista != null && n != 0 && vista.n == n && vista.sale) saliente?.resto?.mirar(vista.archivos.map { it.resultado })
    }

    private fun despertar() {
        val candado = despierto ?: getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "rustwaves:traspaso")
            .apply { setReferenceCounted(false) }
        candado.acquire(TOPE_DESPIERTO)
        despierto = candado
        renovado = SystemClock.elapsedRealtime()
    }

    // --- Empezar. ---

    /** Al volver de la cámara la conexión puede tardar un poco: se la espera. */
    private fun buscar(ahora: Long): Boolean {
        val no = Nativo.traspasoPuede(Enlace.id)
        if (no == 0) return ofrecer()
        val porQue = NoSalio.entries[no - 1]
        if (porQue == NoSalio.SinConexion && ahora < limite) return true
        noSalio = porQue
        return false
    }

    private fun ofrecer(): Boolean {
        val suyo = saliente ?: return false
        val cuales = suyo.resto.faltan.map { suyo.piezas[it] }
        val salio = if (suyo.texto != null) {
            Nativo.traspasoOfrecerTexto(suyo.texto, suyo.privado)
        } else {
            Nativo.traspasoOfrecer(cuales.map { it.nombre }.toTypedArray(), cuales.map { it.bytes }.toLongArray())
        }
        if (salio < 0) {
            noSalio = NoSalio.entries[-salio - 1]
            return false
        }
        buscando = false
        trabajar(salio) { i -> leer(salio, i, cuales[i].uri, suyo.memoria) }
        return true
    }

    /** `cuales`, `null`: todos los que se pueden aceptar sin la pregunta aparte. */
    private fun aceptar(cual: Int, cuales: IntArray?) {
        val vista = ver()?.takeIf { it.n == cual && it.fase == FaseTraspaso.Preguntando } ?: return
        val archivos = vista.archivos
        Nativo.traspasoContestar(cual, cuales ?: archivos.indices.filter { archivos[it].pasa && !archivos[it].fuerte }.toIntArray())
        recibidos = emptyMap()
        val descargas = Descargas(this)
        val boveda = Boveda(this)
        trabajar(cual) { i ->
            val como = guardar(cual, i, archivos[i], descargas)
            if (como == ResultadoTraspaso.Guardado) boveda.yaRecibio = true
            Nativo.traspasoGuardado(cual, i, como.ordinal)
        }
    }

    // --- En su hilo. ---

    private fun trabajar(cual: Int, uno: (Int) -> Unit) {
        // El anterior pudo acabar sin que volviera su hilo.
        saliente?.resto?.anotar()
        acabado = 0
        n = cual
        Thread({
            try {
                while (true) {
                    val que = Nativo.traspasoSiguiente(cual)
                    if (que == Nativo.TRASPASO_FIN) break
                    if (que != Nativo.TRASPASO_ESPERA) uno(que and 0xFF)
                }
            } catch (_: RuntimeException) {
                Nativo.traspasoCancelar(cual)
            }
            reloj.post { if (vivo && n == cual) terminar() }
        }, "traspaso").start()
    }

    private fun leer(cual: Int, i: Int, uri: Uri, memoria: ByteArray?) {
        if (memoria != null) {
            Nativo.traspasoLeerDeMemoria(cual, i, memoria)
            return
        }
        val fd = try {
            contentResolver.openFileDescriptor(uri, "r")?.detachFd()
        } catch (_: Exception) {
            // Quien lo entrega es otra app: puede fallar de cualquier forma.
            null
        }
        // Desde aquí el descriptor es de Rust, que lo cierra.
        if (fd == null) Nativo.traspasoNoSeLeyo(cual, i) else Nativo.traspasoLeer(cual, i, fd)
    }

    private fun guardar(cual: Int, i: Int, archivo: ArchivoTraspaso, descargas: Descargas): ResultadoTraspaso {
        if (descargas.falta(archivo.bytes) > 0) return ResultadoTraspaso.SinEspacio
        val uri = descargas.crear(archivo.nombre) ?: return ResultadoTraspaso.NoLoDejo
        val como = try {
            descargas.abrir(uri)?.let { ResultadoTraspaso.entries[Nativo.traspasoEscribir(cual, i, it)] } ?: ResultadoTraspaso.NoLoDejo
        } catch (_: RuntimeException) {
            ResultadoTraspaso.Fallo
        }
        val nombre = if (como == ResultadoTraspaso.Guardado) descargas.terminar(uri) else null
        if (nombre == null) {
            descargas.descartar(uri)
            // Llegó entero, pero no se pudo dejar a la vista.
            return if (como == ResultadoTraspaso.Guardado) ResultadoTraspaso.Fallo else como
        }
        recibidos = recibidos + (i to Recibido(uri, nombre))
        return ResultadoTraspaso.Guardado
    }

    // --- El aviso. Sin nombres: se ve con el celular bloqueado. ---

    /** El título, y cuánto va de 0 a 1000; -1, no se sabe. */
    private fun textos(cual: VistaTraspaso?): Pair<String, Int> {
        if (sosteniendo) return tx("Tu PC quiere enviarte algo", "Your PC wants to send you something") to -1
        val espera = tx("Esperando a tu PC", "Waiting for your PC") to -1
        val vista = cual?.takeIf { n != 0 && it.n == n } ?: return espera
        val (va, son) = vista.cuenta
        val cuenta = if (son > 1) " " + tx("$va de $son", "$va of $son") else ""
        return when (vista.fase) {
            FaseTraspaso.Pasando, FaseTraspaso.Guardando ->
                (if (vista.sale) tx("Enviando", "Sending") else tx("Recibiendo", "Receiving")) + cuenta to vista.avance
            else -> espera
        }
    }

    private fun notificacion(vista: VistaTraspaso?): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CANAL, tx("Enviar y recibir archivos", "Send and receive files"), NotificationManager.IMPORTANCE_LOW),
        )
        val (titulo, avance) = textos(vista).also { avisado = it }
        // Con número propio: los demás avisos abren la pantalla sin decir nada.
        val pide = Intent(this, Pantalla::class.java).putExtra(COMO_VA, true)
        val abrir = PendingIntent.getActivity(this, AVISO, pide, PendingIntent.FLAG_IMMUTABLE)
        val aviso = Notification.Builder(this, CANAL)
            .setSmallIcon(if (vista?.sale == false) R.drawable.ic_bajar else R.drawable.ic_compartido)
            .setContentTitle(titulo)
            .setContentIntent(abrir)
            .setShowWhen(false)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
        // Se contesta en el otro aviso, o en la app.
        if (sosteniendo) return aviso.build()
        return aviso
            .setContentText(vista?.takeIf { avance >= 0 }?.let { enTamano(it.total, it.van) })
            .setProgress(1000, maxOf(avance, 0), avance < 0)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .addAction(Notification.Action.Builder(null, tx("Cancelar", "Cancel"), boton(this, CANCELAR)).build())
            .build()
    }

    /** Lo que se envía. Se conserva para enviarlo otra vez; por eso no lleva `data`, que lo escribiría en un registro. */
    private class Saliente(
        val piezas: List<Pieza> = emptyList(),
        val texto: String? = null,
        val privado: Boolean = false,
        /** Lo de la única pieza, si no está en el disco. */
        val memoria: ByteArray? = null,
    ) {
        val resto = Resto(piezas.size)
    }

    companion object {
        private const val ENVIAR = "pe.rustwaves.ENVIAR_ARCHIVOS"
        private const val SOSTENER = "pe.rustwaves.SOSTENER_PREGUNTA"
        const val ACEPTAR ="pe.rustwaves.ACEPTAR_ARCHIVOS"
        private const val CANCELAR = "pe.rustwaves.CANCELAR_ARCHIVOS"
        const val RECHAZAR = "pe.rustwaves.RECHAZAR_ARCHIVOS"
        const val VISTO = "pe.rustwaves.VISTO"

        /** Se tocó el aviso del avance: la pantalla enseña cómo va. */
        const val COMO_VA = "comoVa"
        private const val CUAL = "cual"
        private const val CUALES = "cuales"
        private const val CANAL = "traspaso"
        private const val AVISO = 6
        private const val PASO = 1000L
        private const val PASO_BUSCANDO = 250L
        private const val ESPERA = 30_000L
        private const val TOPE_HILO = 10_000L

        /** Más que los 2 minutos que Rust espera a que algo avance. */
        private const val TOPE_DESPIERTO = 180_000L

        /** Como `MAX_LETRAS` en Rust. */
        private const val MAS_LETRAS = 1000

        private var saliente: Saliente? = null

        /** Se pidió enviar y aún no se le ha dicho a la PC: se espera la conexión hasta 30 s. */
        var buscando = false
            private set

        /** Por qué no salió lo último que se quiso enviar; `null`, salió o no se ha dicho. */
        var noSalio: NoSalio? = null
            private set

        /** El que contaba Rust (0, ninguno) al cerrarse su hoja sin que hubiera vuelto su hilo: se olvida al [terminar]. */
        private var cerrado: Int? = null

        /** Lo recibido en el último envío, por su índice en la lista. */
        @Volatile var recibidos = emptyMap<Int, Recibido>()
            private set

        /** El envío en marcha, el último que acabó o lo que está a la vista; `null`, nada. Barato. */
        fun ver() = VistaTraspaso.de(Nativo.traspasoVer())

        /** Se busca a la PC, se espera su respuesta o ya va: se puede ver cómo y cancelarlo. */
        val enMarcha get() = buscando || ver()?.enMarcha == true

        /** Cuántos quedan por enviar con [otraVez], y cuántos llegaron ya. Un texto no cuenta. */
        val faltan get() = saliente?.resto?.faltan?.size ?: 0
        val llegaron get() = saliente?.resto?.llegaron ?: 0

        /** Si hay algo que [otraVez] pueda enviar. */
        val hayOtraVez get() = !Enlace.traspasando && saliente?.let { it.texto != null || it.resto.faltan.isNotEmpty() } == true

        /** `null`: ya va, o espera la conexión; si luego no sale, lo dice [noSalio]. */
        fun enviar(context: Context, lote: Lote) = salir(context, Saliente(lote.piezas))

        /** Un enlace va como enlace, y un texto de más de 1000 letras, como archivo. */
        fun enviarTexto(context: Context, texto: String, privado: Boolean): NoSalio? {
            if (texto.codePointCount(0, texto.length) <= MAS_LETRAS) return salir(context, Saliente(texto = texto, privado = privado))
            if (privado) return NoSalio.ClaveLarga.also { noSalio = it }
            // Sin pasar por el disco: no queda ninguna copia.
            val bytes = texto.toByteArray()
            val pieza = Pieza(Uri.EMPTY, tx("Texto.txt", "Text.txt"), bytes.size.toLong())
            return salir(context, Saliente(listOf(pieza), memoria = bytes))
        }

        /** «Otra vez» y «Enviar el resto»: lo mismo, sin lo que ya llegó ni lo que no se quiso. */
        fun otraVez(context: Context): NoSalio? = saliente?.takeIf { hayOtraVez }?.let { salir(context, it) }

        private fun salir(context: Context, suyo: Saliente): NoSalio? {
            val no = if (Enlace.traspasando) NoSalio.Ocupado else NoSalio.entries.getOrNull(Nativo.traspasoPuede(Enlace.id) - 1)
            // Lo dice quien lo pide: apuntado, taparía cómo acaba el otro.
            if (no == NoSalio.Ocupado) return no
            // Sin conexión se intenta: puede estar volviendo.
            if (no != null && no != NoSalio.SinConexion) return no.also { noSalio = it }
            saliente = suyo
            noSalio = null
            buscando = true
            val pide = Intent(context, Traspaso::class.java).setAction(ENVIAR)
            // El permiso de leer lo que prestó otra app dura lo que el servicio, aunque se cierre la pantalla.
            val prestados = suyo.piezas.filter { it.uri != Uri.EMPTY }.map { ClipData.Item(it.uri) }
            if (prestados.isNotEmpty()) {
                val tipos = ClipDescription("", arrayOf("*/*"))
                pide.clipData = ClipData(tipos, prestados[0]).apply { prestados.drop(1).forEach(::addItem) }
                pide.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            if (encender(context, pide)) return null
            // Android no deja pasar el permiso de alguno: con la app abierta aún se puede leer.
            pide.clipData = null
            pide.flags = 0
            if (encender(context, pide)) return null
            buscando = false
            return NoSalio.SinConexion.also { noSalio = it }
        }

        /** Los que se aceptan de la oferta `n`, por su índice. `false` si Android no dejó empezar: queda rechazada. */
        fun aceptar(context: Context, n: Int, cuales: IntArray): Boolean {
            val pide = Intent(context, Traspaso::class.java).setAction(ACEPTAR).putExtra(CUAL, n).putExtra(CUALES, cuales)
            return encender(context, pide).also { if (!it) rechazar(n) }
        }

        /** Que Android no duerma la app mientras espera una respuesta fuera de la vista. Al salir; más tarde ya no deja. */
        fun sostener(context: Context) {
            if (Enlace.conServicio) return
            try {
                context.startForegroundService(Intent(context, Traspaso::class.java).setAction(SOSTENER))
            } catch (_: RuntimeException) {
                // La pregunta sigue puesta lo que Android quiera.
            }
        }

        fun rechazar(n: Int) =Nativo.traspasoContestar(n, null)

        /** «Cancelar», también si aún se espera a la PC (con `n` 0). */
        fun cancelar(n: Int) {
            buscando = false
            if (n != 0) Nativo.traspasoCancelar(n)
        }

        /** Se cerró la hoja de lo que ya acabó, o un enlace o un texto: se olvida todo, también la foto. Si su hilo no ha vuelto, después. */
        fun cerrar(context: Context) {
            if (Enlace.traspasando) {
                // Buscando, el que cuenta Rust es el de antes: este aún tiene que decir cómo acaba.
                if (!buscando) cerrado = ver()?.n ?: 0
                return
            }
            ver()?.let { Nativo.traspasoVisto(it.n) }
            val conFoto = saliente?.piezas.orEmpty().any { ReglasTraspaso.esPropia(it.uri.authority, context.packageName) }
            if (conFoto) FotoPropia.borrar(context)
            saliente = null
            noSalio = null
            recibidos = emptyMap()
        }

        /**
         * Se deja esta PC: se corta lo que haya y se suelta lo que se enviaba, también en marcha, que su hilo tarda en volver.
         * Así «Otra vez» nunca va a otra PC.
         */
        fun olvidar(context: Context) {
            val n = ver()?.n ?: 0
            cancelar(n)
            if (n != 0) Nativo.traspasoVisto(n)
            cerrar(context)
            saliente = null
        }

        private fun encender(context: Context, pide: Intent): Boolean {
            Enlace.traspasando = true
            return try {
                context.startForegroundService(pide)
                true
            } catch (_: RuntimeException) {
                Enlace.traspasando = false
                false
            }
        }

        /** Un botón de un aviso. `delante`: enciende el envío. */
        fun boton(context: Context, accion: String, n: Int = 0, delante: Boolean = false): PendingIntent {
            // La acción distingue uno de otro; el número se cambia por el último.
            val pide = Intent(context, Traspaso::class.java).setAction(accion).putExtra(CUAL, n)
            val como = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            if (delante) return PendingIntent.getForegroundService(context, 0, pide, como)
            return PendingIntent.getService(context, 0, pide, como)
        }

        /** «12,4 MB» y «86 MB»; con `van`, «7,9 de 12,4 MB» o «121 MB de 1,1 GB». */
        fun enTamano(bytes: Long, van: Long? = null): String {
            // En GB, los primeros megas se verían como «0».
            if (van != null && bytes >= 1_000_000_000 && van in 1_000_000 until 1_000_000_000) {
                return enTamano(van) + tx(" de ", " of ") + enTamano(bytes)
            }
            val (unidad, nombre, forma) = when {
                bytes >= 1_000_000_000 -> Triple(1e9, "GB", "%.1f")
                bytes >= 1_000_000 -> Triple(1e6, "MB", "%.1f")
                bytes >= 1000 -> Triple(1e3, "KB", "%.0f")
                else -> Triple(1.0, "bytes", "%.0f")
            }
            val idioma = if (Ajustes.ingles) Locale.US else Locale.forLanguageTag("es-ES")
            val numero = { cuantos: Long -> String.format(idioma, forma, cuantos / unidad).replace(Regex("[.,]0$"), "") }
            return (if (van == null) "" else "${numero(van)} " + tx("de", "of") + " ") + "${numero(bytes)} $nombre"
        }
    }
}
