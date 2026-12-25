package pe.rustwaves

import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.Calendar
import javax.net.ssl.HttpsURLConnection

/**
 * Buscar versiones nuevas. Aquí solo se baja el archivo y se guarda lo que
 * diga Rust, que es quien comprueba la firma y decide.
 */
object Actualizar {
    /** La versión nueva que anuncia el aviso. */
    class Oferta(
        val version: String,
        var omitida: Boolean,
        val ocupa: Long,
        private val es: List<String>,
        private val en: List<String>,
    ) {
        val notas get() = if (Ajustes.ingles) en else es
    }

    private const val MEMORIA = "memoria"
    /** El último archivo que ofreció algo: se vuelve a comprobar al abrir. */
    private const val ANUNCIADA = "anunciada.txt"
    private const val TOPE = 8 * 1024
    private const val PLAZO = 20_000
    private const val HORA = 3_600_000L

    private val principal = Handler(Looper.getMainLooper())

    /** «al_dia», «pagina», «no_valida», «sin_red», «hay» o vacío. */
    var aviso = ""
        private set
    var oferta: Oferta? = null
        private set
    var buscando = false
        private set
    var sola = true
        private set
    /** En segundos; 0, todavía no. */
    var ultima = 0L
        private set
    /** La versión por la que hay que poner el punto, o vacío. */
    var nueva = ""
        private set

    /**
     * Por dónde va la actualización: vacío, «permiso», «bajando», «bajada»,
     * «instalando», «no_llego», «no_instalo» o «cancelada» en el diálogo de
     * Android.
     */
    var paso = ""
        private set
    /** Bytes de la app que ya llegaron. */
    @Volatile var bajado = 0L
        private set

    private const val CARPETA = "actualizar"
    private var lista: File? = null
    /** La entrega a Android que está en marcha: los avisos de otra no cuentan. */
    @Volatile private var sesion = -1
    /** Cuándo quedó lista para instalar. */
    private var bajadaEn = 0L
    /** Lo que se espera a que el micrófono o el parlante terminen de apagarse. */
    private const val APAGANDO = 2_000L
    /** Cambia al cancelar o volver a bajar: lo de antes se suelta. */
    @Volatile private var descarga = 0

    /** Cambia al cancelar o volver a buscar: lo que llegue de antes no vale. */
    private var turno = 0
    private var mirada = 0L
    private var abierto = false

    private fun datos(context: Context) = context.getSharedPreferences("novedades", Context.MODE_PRIVATE)

    private fun memoria(context: Context) = datos(context).getString(MEMORIA, "")!!

    private fun guardar(context: Context, memoria: String) {
        datos(context).edit().putString(MEMORIA, memoria).apply()
        resumir(memoria)
    }

    private fun resumir(memoria: String) {
        val (s, u, n) = Nativo.resumenVersion(memoria).split(' ')
        sola = s == "1"
        ultima = u.toLong()
        nueva = if (n == "-") "" else n
    }

    /** Con la app a la vista: al abrirla y luego como mucho cada hora. */
    fun mirar(context: Context) {
        val app = context.applicationContext
        val ahora = SystemClock.elapsedRealtime()
        // Ya bajada y comprobada: Android solo deja confirmar con la app a la vista.
        if (paso == "bajada") instalar(app, ahora)
        // Con el diálogo pendiente se encendió algo: confirmarlo lo cortaría.
        if (paso == "instalando" && (Enlace.hablando || Enlace.oyendo)) abandonar(app)
        if (!abierto) {
            abierto = true
            // Lo que quedó de una actualización anterior.
            File(app.filesDir, CARPETA).deleteRecursively()
            val memoria = memoria(app)
            resumir(memoria)
            if (nueva.isNotEmpty()) {
                // Sin su archivo firmado, lo recordado no se anuncia.
                val (comprobada, dicho) =
                    Nativo.recordado(memoria, leerAnunciada(app)).split('\u000C', limit = 2)
                guardar(app, comprobada)
                entender(dicho)
            }
        } else if (ahora - mirada < HORA) {
            return
        }
        mirada = ahora
        if (!buscando && Nativo.tocaBuscar(memoria(app), segundos())) bajar(app, aMano = false)
    }

    fun buscar(context: Context) {
        buscando = true
        bajar(context.applicationContext, aMano = true)
    }

    fun cancelar() {
        turno++
        buscando = false
    }

    fun omitir(context: Context) {
        guardar(context, Nativo.omitirVersion(memoria(context)))
        oferta?.omitida = true
    }

    fun automatica(context: Context, si: Boolean) = guardar(context, Nativo.buscarSola(memoria(context), si))

    /**
     * Baja la app anunciada, la comprueba y la instala. Sin el permiso de
     * Android, queda en «permiso».
     */
    fun actualizar(context: Context) {
        val app = context.applicationContext
        val nuevaVersion = oferta ?: return
        if (!app.packageManager.canRequestPackageInstalls()) {
            paso = "permiso"
            return
        }
        val mio = ++descarga
        paso = "bajando"
        bajado = 0L
        val destino = File(File(app.filesDir, CARPETA).apply { mkdirs() }, "rustwaves-$mio.apk")
        val direccion = Nativo.direccionApk(nuevaVersion.version)
        val guardada = lista
        lista = null
        Thread {
            val bien = try {
                // Lo ya bajado que sigue siendo lo anunciado no se baja otra vez.
                val anunciada = leerAnunciada(app)
                (guardada?.renameTo(destino) == true && Nativo.comprobarApk(destino.path, anunciada)) ||
                    (traer(direccion, destino, nuevaVersion.ocupa, mio) && Nativo.comprobarApk(destino.path, anunciada))
            } catch (_: IOException) {
                false
            } catch (_: RuntimeException) {
                false
            }
            principal.post {
                if (mio != descarga) {
                    destino.delete()
                    return@post
                }
                if (bien) {
                    lista = destino
                    bajadaEn = SystemClock.elapsedRealtime()
                    paso = "bajada"
                } else {
                    destino.delete()
                    paso = "no_llego"
                }
            }
        }.start()
    }

    /** Cancela la descarga o la entrega, o deja de mostrar cómo terminó. */
    fun soltar(context: Context) {
        if (paso == "instalando") abandonar(context.applicationContext)
        descarga++
        paso = ""
    }

    /** Lo que Android dijo al terminar la entrega `de`. */
    fun instalacion(como: String, de: Int) {
        if (de == sesion) paso = como
    }

    /** Deshace las entregas a Android que sigan sin confirmar. */
    private fun abandonar(app: Context) {
        // La que se esté preparando en otro hilo tampoco llega a entregarse.
        descarga++
        sesion = -1
        paso = ""
        val instalador = app.packageManager.packageInstaller
        try {
            instalador.mySessions.forEach { instalador.abandonSession(it.sessionId) }
        } catch (_: SecurityException) {
            // Ya no estaba.
        }
    }

    private fun traer(direccion: String, destino: File, ocupa: Long, mio: Int): Boolean {
        val conexion = URL(direccion).openConnection() as? HttpsURLConnection ?: return false
        return conexion.run {
            connectTimeout = PLAZO
            readTimeout = PLAZO
            useCaches = false
            setRequestProperty("User-Agent", "RustWaves")
            try {
                responseCode == HttpURLConnection.HTTP_OK && inputStream.use { entrada ->
                    destino.outputStream().use { salida ->
                        val trozo = ByteArray(64 * 1024)
                        var hay = 0L
                        while (true) {
                            val leido = entrada.read(trozo)
                            if (leido < 0) break
                            hay += leido
                            // Ni un byte más de lo anunciado, ni nada tras cancelar.
                            if (hay > ocupa || mio != descarga) return@use false
                            salida.write(trozo, 0, leido)
                            bajado = hay
                        }
                        hay == ocupa
                    }
                }
            } finally {
                disconnect()
            }
        }
    }

    private fun instalar(app: Context, ahora: Long) {
        val apk = lista ?: return
        if (Enlace.hablando || Enlace.oyendo) {
            // Puede estar apagándose tras «Apagar y actualizar». Si sigue, se
            // encendió mientras bajaba: se vuelve a ofrecer y lo bajado queda.
            if (ahora - bajadaEn > APAGANDO) paso = ""
            return
        }
        lista = null
        paso = "instalando"
        val mio = descarga
        fun fallo() {
            principal.post { if (mio == descarga) paso = "no_instalo" }
        }
        Thread {
            try {
                entregar(app, apk, mio)
            } catch (_: IOException) {
                fallo()
            } catch (_: RuntimeException) {
                fallo()
            } finally {
                apk.delete()
            }
        }.start()
    }

    /** Le pasa la app al instalador de Android, que pide confirmar. */
    private fun entregar(app: Context, apk: File, mio: Int) {
        val instalador = app.packageManager.packageInstaller
        // Las que quedaron sin confirmar; sus avisos ya no cuentan.
        sesion = -1
        instalador.mySessions.forEach { instalador.abandonSession(it.sessionId) }
        val datos = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        datos.setAppPackageName(app.packageName)
        val id = instalador.createSession(datos)
        sesion = id
        instalador.openSession(id).use { sesion ->
            apk.inputStream().use { entrada ->
                sesion.openWrite("base.apk", 0, apk.length()).use { salida ->
                    entrada.copyTo(salida)
                    sesion.fsync(salida)
                }
            }
            // La persona soltó la entrega mientras se copiaba.
            if (mio != descarga) {
                sesion.abandon()
                return
            }
            var como = PendingIntent.FLAG_UPDATE_CURRENT
            // Android escribe en el aviso lo que pasó.
            if (Build.VERSION.SDK_INT >= 31) como = como or PendingIntent.FLAG_MUTABLE
            val aviso = PendingIntent.getBroadcast(app, id, Intent(app, Instalacion::class.java), como)
            sesion.commit(aviso.intentSender)
        }
    }

    private fun segundos() = System.currentTimeMillis() / 1000

    private fun bajar(app: Context, aMano: Boolean) {
        val mio = ++turno
        val direccion = Nativo.direccionVersion()
        Thread {
            val texto = descargar(direccion)
            principal.post {
                if (mio == turno) llego(app, texto, aMano)
            }
        }.start()
    }

    private fun llego(app: Context, texto: ByteArray?, aMano: Boolean) {
        buscando = false
        val (memoria, dicho) =
            Nativo.buscado(memoria(app), texto, segundos(), aMano).split('\u000C', limit = 2)
        guardar(app, memoria)
        // Sin que nadie lo pidiera, ni sin red ni con una respuesta mala se dice nada.
        if (dicho.isEmpty() || (texto == null && !aMano)) return
        entender(dicho)
        if (texto != null && oferta != null) guardarAnunciada(app, texto)
    }

    private fun leerAnunciada(app: Context) = try {
        File(app.filesDir, ANUNCIADA).readBytes()
    } catch (_: IOException) {
        ByteArray(0)
    }

    /** Sin sitio en el celular no se guarda, y la app sigue. */
    private fun guardarAnunciada(app: Context, texto: ByteArray) {
        try {
            File(app.filesDir, ANUNCIADA).writeBytes(texto)
        } catch (_: IOException) {
        }
    }

    private fun entender(dicho: String) {
        val lineas = dicho.split('\n')
        aviso = lineas[0]
        oferta = if (lineas[0] != "hay") {
            null
        } else {
            val notas = lineas.drop(4)
            fun de(idioma: String) = notas.filter { it.startsWith("$idioma ") }.map { it.substring(3) }
            Oferta(lineas[1], lineas[2] == "1", lineas[3].toLong(), de("es"), de("en"))
        }
    }

    /**
     * Solo por https; `null` si no llegó en [PLAZO]. Un byte de más ya es
     * demasiado.
     */
    private fun descargar(direccion: String): ByteArray? = try {
        // Una red que suelta los bytes de uno en uno no alarga el plazo.
        val fin = SystemClock.elapsedRealtime() + PLAZO
        val conexion = URL(direccion).openConnection() as? HttpsURLConnection
        conexion?.run {
            connectTimeout = PLAZO
            readTimeout = PLAZO
            useCaches = false
            // Sin esto se diría el modelo del celular y su Android.
            setRequestProperty("User-Agent", "RustWaves")
            try {
                if (responseCode != HttpURLConnection.HTTP_OK) {
                    null
                } else {
                    inputStream.use { entrada ->
                        val caja = ByteArray(TOPE + 1)
                        var hay = 0
                        while (hay < caja.size) {
                            val leido = entrada.read(caja, hay, caja.size - hay)
                            if (leido < 0) break
                            hay += leido
                            if (SystemClock.elapsedRealtime() > fin) throw IOException("plazo")
                        }
                        caja.copyOf(hay)
                    }
                }
            } finally {
                disconnect()
            }
        }
    } catch (_: IOException) {
        null
    } catch (_: SecurityException) {
        // El sistema puede quitarle la red a la app.
        null
    }

    /** «hoy, 14:05», «ayer, 9:12», «12 dic» o «todavía no». */
    fun cuandoFue(): String {
        if (ultima == 0L) return tx("todavía no", "not yet")
        val fue = Calendar.getInstance().apply { timeInMillis = ultima * 1000 }
        val hoy = Calendar.getInstance()
        val ayer = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -1) }
        fun mismoDia(otro: Calendar) = fue[Calendar.YEAR] == otro[Calendar.YEAR] &&
            fue[Calendar.DAY_OF_YEAR] == otro[Calendar.DAY_OF_YEAR]
        val hora = "%d:%02d".format(fue[Calendar.HOUR_OF_DAY], fue[Calendar.MINUTE])
        val meses = tx("ene feb mar abr may jun jul ago sep oct nov dic", "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec")
        return when {
            mismoDia(hoy) -> tx("hoy", "today") + ", $hora"
            mismoDia(ayer) -> tx("ayer", "yesterday") + ", $hora"
            else -> "${fue[Calendar.DAY_OF_MONTH]} ${meses.split(' ')[fue[Calendar.MONTH]]}"
        }
    }
}

/** Lo que Android responde sobre la instalación. No lo puede llamar otra app. */
class Instalacion : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val de = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1)
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> mostrar(context, intent)
            // Al instalarse, Android cierra la app.
            PackageInstaller.STATUS_SUCCESS -> Unit
            // Aquí llega el «no» de la persona, pero también un bloqueo de
            // Android: entonces hay que decirlo, y Android puede explicarlo.
            PackageInstaller.STATUS_FAILURE_ABORTED ->
                if (bloqueada(intent)) {
                    Actualizar.instalacion("no_instalo", de)
                    mostrar(context, intent)
                } else {
                    Actualizar.instalacion("cancelada", de)
                }
            else -> Actualizar.instalacion("no_instalo", de)
        }
    }

    private fun bloqueada(intent: Intent) =
        intent.hasExtra("android.content.pm.extra.DEVELOPER_VERIFICATION_FAILURE_REASON") ||
            intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE).orEmpty().contains("VERIFICATION")

    /** La pantalla de Android que venga con el aviso, si viene alguna. */
    private fun mostrar(context: Context, intent: Intent) {
        @Suppress("DEPRECATION")
        val pantalla = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
        try {
            context.startActivity(pantalla.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            // Queda lo que dice la app.
        }
    }
}
