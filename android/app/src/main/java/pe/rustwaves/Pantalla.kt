package pe.rustwaves

import android.Manifest
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Rect
import android.graphics.RenderEffect
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.graphics.drawable.LayerDrawable
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.os.ext.SdkExtensions
import android.provider.MediaStore
import android.provider.Settings
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextUtils
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import kotlin.concurrent.thread
import kotlin.math.roundToInt

/** En qué situación está el celular. */
private enum class Cara {
    SIN_EMPAREJAR, EMPAREJANDO, NUMERO, LISTO, BUSCANDO, NO_ENCUENTRO, SILENCIO, HABLANDO, MUDO, PRUEBA,
    PERDIDA, SE_APAGO, PC_CERRADA, LLAMADA, OTRA_APP, REEMPLAZADO, OLVIDADO, SIN_CONECTAR,
}

/** Todo lo que decide qué se ve: solo se repinta cuando cambia. */
private data class Foto(
    val cara: Cara,
    val hablando: Boolean,
    val enlazado: Boolean,
    val senal: Int,
    val segundos: Int,
    val aviso: Aviso?,
    val faltaMicrofono: Boolean,
    val apps: Boolean,
    val perfil: Int,
    val ingles: Boolean,
    val micro: Micro,
    val oyendo: Boolean,
    /** -1 la PC no sabe mandar su sonido, 0 no lo manda, 1 sí. */
    val parlante: Int,
    /** -1 la PC no ha dicho qué es, 0 no tiene parlante, 1 sí. */
    val sabeParlante: Int,
    /** -1 la PC no sabe callarse, 0 suena en los dos, 1 solo aquí. */
    val soloCelular: Int,
    /** `null` la PC no sabe mandar solo algunas apps. */
    val listaPc: ListaPc?,
    val auriculares: Boolean,
    val envio: FotoEnvio,
    /** La versión nueva por la que poner el punto, o vacío. */
    val nueva: String,
    /** `null`, no hay. */
    val llamada: Llamada?,
    /** La PC se oye con menos calidad: la llamada va por Bluetooth. */
    val peor: Boolean,
    /** `null`, la PC no dice ninguna. */
    val bateriaPc: Bateria?,
    val busca: Busca,
    /** El de la PC, si se la busca o cambió la red; vacío, no se sabe y no se puede buscar. */
    val nombrePc: String,
    /** El micrófono estaba encendido y se apagó solo al no volver la señal. */
    val seApago: Boolean,
    /** Por qué se había ido; `null`, nada que decir. */
    val motivo: Motivo?,
) {
    /** Hay algo que apagar desde aquí. */
    val enMarcha get() = hablando || oyendo || envio.enviando
}

/** Sin la PC, qué se dice y qué ofrece el botón. */
private enum class Busca { NADA, OFRECE, BUSCANDO, NO_ESTA, SIN_WIFI, OTRA_RED }

/** Timbra, o ya se habla por una app o por número. */
private enum class Llamada { TIMBRA, APP, NUMERO }

/** Lo de enviar a la PC lo que suena aquí. */
private data class FotoEnvio(
    /** El botón de la izquierda envía; si no, oye la PC. */
    val elegido: Boolean,
    val enviando: Boolean,
    val cortado: Boolean,
    /** Aquí no suena. */
    val silenciado: Boolean,
    /** La app que no llega; vacío, no se sabe cuál. */
    val negada: String?,
    /** Las apps que se envían; `null`, todo. */
    val apps: List<String>?,
    /** -1 la PC no ha dicho qué es, 0 no sabe recibirlo, 1 sí. */
    val sabeRecibir: Int,
) {
    val nada get() = apps?.isEmpty() == true

    /** Lo que dice la pastilla. */
    fun resumen(): String = when {
        apps == null -> tx("Todo", "All")
        apps.isEmpty() -> tx("Nada", "Nothing")
        apps.size == 1 -> apps[0]
        else -> "${apps.size} apps"
    }
}

/** Lo que dice la pastilla del micrófono: el que entra o, en silencio, el que se usará. */
private data class Micro(
    val clase: Int,
    val nombre: String,
    val respaldo: Boolean,
    val volver: Boolean,
    val avisoBt: Boolean,
    /** Lo caído ([Nativo.CABLE] o [Nativo.BLUETOOTH]); 0, nada. */
    val caido: Int,
    val sinSonido: Boolean,
    /** El Bluetooth al que se puede volver. */
    val vuelveA: String,
)

/** La única pantalla. */
class Pantalla : Activity(), Hoja.Acciones {
    private val pulso = Pulso()
    private lateinit var raiz: FrameLayout
    private lateinit var fondo: FrameLayout
    private lateinit var columna: LinearLayout
    private lateinit var luz: Luz
    private lateinit var vinculo: Vinculo
    private lateinit var enlace: FrameLayout
    private lateinit var sinPar: LinearLayout
    private lateinit var hueco: ImageView
    private lateinit var ajustes: ImageView
    private lateinit var ayuda: TextView
    /** Lo de cada día: estado, enlace y perfiles. */
    private lateinit var diario: LinearLayout
    private lateinit var primeros: PrimerosPasos
    private lateinit var paginaNumero: PaginaNumero

    /** Se ve el número que hay que escribir en la PC. */
    private var conNumero = false
    private lateinit var titulo: Rotulo
    private lateinit var detalle: TextView

    /** El título y su línea: se tocan juntos cuando la línea pregunta «¿Por qué?». */
    private lateinit var encabezado: LinearLayout
    private lateinit var quien: TextView
    private lateinit var nodo: ImageView

    /** Lo que suena en la PC, a su lado: abre «Tu PC». */
    private lateinit var disco: DiscoPc
    private val baile = Baile()

    /** La carátula que va del disco a la hoja, o vuelve. */
    private var viaje: Viaje? = null
    private lateinit var mic: ImageView
    private lateinit var pildora: TextView

    /** Buscar la PC, parar o abrir el wifi: entre la PC y los botones. */
    private lateinit var buscar: Rotulo
    private lateinit var noContesta: NoContesta
    private lateinit var tarjeta: TarjetaMotivo
    private lateinit var pista: Rotulo
    private lateinit var pastilla: LinearLayout
    private lateinit var pastillaIcono: ImageView
    private lateinit var pastillaNombre: TextView
    private lateinit var pastillaNota: TextView
    private lateinit var volver: LinearLayout
    private lateinit var volverTexto: TextView
    private lateinit var volverNombre: TextView
    private lateinit var sentido: Sentido
    private lateinit var conQueHablas: TextView
    private lateinit var donde: LinearLayout
    private lateinit var dondeNombre: TextView
    private lateinit var dondeAbrir: ImageView
    private lateinit var tono: LinearLayout
    private lateinit var tonoNombre: TextView
    private lateinit var escuchar: ImageView
    private lateinit var pistaOir: Rotulo
    private lateinit var sonido: LinearLayout
    private lateinit var sonidoIcono: ImageView
    private lateinit var sonidoNombre: Rotulo
    private lateinit var sonidoAbrir: ImageView

    /** Lo que tapa la pantalla: los ajustes o la lista de micrófonos. */
    private var encima: HojaMovil? = null

    /** La hoja que aún se está yendo. */
    private var saliendo: HojaMovil? = null

    /** Cuánto se desenfoca ahora lo de detrás, en dp. */
    private var desenfoque = 0
    private var atras: Any? = null

    /** Los aros de «Ver dónde». */
    private val aros = mutableListOf<View>()

    private val reloj = Handler(Looper.getMainLooper())
    private var foto: Foto? = null
    private var mirado = 0L
    private var ultimoCuadro = 0L

    /** Desde cuándo se perdió la señal; 0 si no se ha perdido. */
    private var perdida = 0L

    /** Si se hablaba en la última mirada sin señal. */
    private var hablaba = false

    /** Desde cuándo está conectando por primera vez; 0 si no. */
    private var conectando = 0L

    /** El sentido de lo que sonaba en la mirada anterior (`true`, hacia la PC); `null`, nada. */
    private var sonaba: Boolean? = null

    /** Qué se envía y con qué ajustes se preguntó: los nombres no se piden en cada mirada. */
    private var apps: List<String>? = null
    private var appsDe: Any? = null

    /** Lo compartido o elegido que aún no se ha enseñado. */
    private var porEnviar: PorEnviar? = null
        set(que) {
            if (field == null) paraPc = pcDeAhora()
            field = que
        }

    /** La PC a la que iba [porEnviar]: emparejar otra puede durar un minuto, y no era para ella. */
    private var paraPc: String? = null

    /** [porEnviar] espera a que se cierre lo que tiene delante. */
    private var detras = false

    /** El último lote pedido: si llega otra cosa antes de acabar de mirarlo, ya no vale. */
    private var mirando: PorEnviar.Archivos? = null

    /** Se tocó el aviso de algo que ya no está. */
    private var seFue = false

    /** Se tocó el aviso del avance. */
    private var comoVa = false

    /** Se abrió la cámara y no ha vuelto: su foto no se borra, tampoco si Android cierra la app mientras tanto. */
    private var enCamara = false

    /** El lector de códigos está abierto: uno a la vez. */
    private var leyendo = false

    /** Su número en [duena], de la última vez que se vio. */
    private var numero = 0

    /** Si la luz y el enlace cambian de un cuadro al siguiente. */
    private val enLuz = Redibujo()
    private val enVinculo = Redibujo()
    private var colorNodo: Int? = null

    /** Mientras algo se mueve, 30 cuadros por segundo; quieto, 4 miradas. */
    private val latido = object : Runnable {
        override fun run() {
            val ahora = SystemClock.elapsedRealtime()
            if (ahora - mirado >= LENTO) mirar(ahora)
            val moviendo = (pulso.animando || Enlace.oyendo || Enlace.enviando || vinculo.moviendo) && encima == null
            if (moviendo) {
                pulso.avanzar(minOf(0.1f, (ahora - ultimoCuadro) / 1000f))
                // En silencio todo sigue avanzando, pero el dibujo sería el mismo: no se pide.
                if (enLuz.toca(luz.pinta)) luz.invalidate()
                if (enVinculo.toca(vinculo.cambia)) vinculo.invalidate()
                vinculo.avanzar()
                pintarNodo()
            }
            // Si solo suena la PC, se dibuja el disco, o la barra de la canción, y nada más.
            val bailando = baile.moviendo && seVeBailar()
            if (bailando && baile.avanzar()) (encima as? HojaPc)?.bailar() ?: disco.invalidate()
            ultimoCuadro = ahora
            // Una hoja que se cerró sola en esta mirada ya puso otro: serían dos para siempre.
            reloj.removeCallbacks(this)
            reloj.postDelayed(this, if (moviendo || bailando) CUADRO else LENTO)
        }
    }

    /** Si está a la vista lo que baila: el disco o, en su hoja, la barra de la canción. */
    private fun seVeBailar() = encima == null || (encima as? HojaPc)?.baila() == true

    /** La voz ya llegó arriba: lo más viejo de la onda suena. */
    private fun llega() = pulso.vivo && (0 until 5).sumOf { pulso.pico(it).toDouble() } > 0.3

    /** La PC, del color de lo que le llega: la voz, el sonido de aquí o la búsqueda. */
    private fun pintarNodo() {
        val color = when {
            llega() -> VOZ
            vinculo.sube -> CLARO
            vinculo.buscando -> NARANJA_CLARO
            else -> GRIS
        }
        // Ponerle el mismo también la redibuja.
        if (color == colorNodo) return
        colorNodo = color
        nodo.imageTintList = ColorStateList.valueOf(color)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Ajustes.abrir(this)
        // Las teclas de volumen mandan en el sonido de la PC también antes de que suene.
        volumeControlStream = AudioManager.STREAM_MUSIC
        armar()
        enCamara = savedInstanceState?.getBoolean(EN_CAMARA) == true
        porEnviar = lastNonConfigurationInstance as? PorEnviar
        detras = porEnviar != null
        limpiar()
        // Con estado guardado Android solo la rehace: su `Intent` ya se atendió.
        if (savedInstanceState == null) recibir(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        recibir(intent)
        // Con la app a la vista no pasa por `onStart`.
        reloj.post(::alVolver)
    }

    /** Android la rehace (el tema, la letra, el tamaño): lo que faltaba confirmar pasa a la nueva, por la memoria. */
    override fun onRetainNonConfigurationInstance(): Any? {
        aparcar()
        return porEnviar
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(EN_CAMARA, enCamara)
    }

    override fun onStart() {
        super.onStart()
        numero = duena.tomar()
        Enlace.visible = true
        Enlace.debajo = false
        // Si algo quitó el lector de en medio, puede no contestar nunca.
        leyendo = false
        // El permiso pudo darse en Ajustes mientras tanto; si aún falta, se vuelve a pedir.
        if (Enlace.aviso in PERMISOS) Enlace.aviso = null
        // Mientras tanto se pudo quitar o poner una app.
        appsDe = null
        Mando.abierta()
        Obediencia.abierta()
        Enlace.mirarAparatos()
        Enlace.pc = Boveda(this).pc
        if (Enlace.pc != null) conRed { Enlace.conectar(this) }
        pantallaEncendida()
        foto = null
        AvisoPregunta.pantalla = ::preguntar
        Microfono.alCambiar = ::refrescar
        AvisoPregunta.quitar(this)
        // Después de lo que traiga el `Intent` o la cámara, que llega enseguida.
        reloj.post(::alVolver)
        refrescar()
    }

    override fun onStop() {
        reloj.removeCallbacks(latido)
        viaje?.acabar()
        baile.soltar()
        disco.soltar()
        // Con otra ya delante, lo de todos es suyo.
        if (duena.es(numero)) dejarDeVerse()
        super.onStop()
    }

    /** Suelta lo que comparten todas las pantallas. */
    private fun dejarDeVerse() {
        AvisoPregunta.pantalla = null
        Microfono.alCambiar = null
        // Salir de la app (atrás, inicio) no la destruye: hay que despedirse aquí.
        if (!isChangingConfigurations) {
            Enlace.visible = false
            Enlace.debajo = !getSystemService(PowerManager::class.java).isInteractive
            // Lo que la PC preguntó o dejó a la vista sigue en un aviso.
            AvisoPregunta.poner(this)
            if (!Enlace.hablando) Enlace.cerrar()
        }
        // En la barra del sistema se sigue viendo, pero nada baila.
        if (Enlace.controlando) Enlace.mirarControl(Mira.BARRA) else Mando.olvidarTodo()
        // Se dice una vez: al volver ya no, si se llegó a ver.
        if (Enlace.motivo?.visto != 0L) Enlace.motivo = null
    }

    /** Vuelve a mirar ya, sin esperar al siguiente latido. */
    private fun refrescar() {
        reloj.removeCallbacks(latido)
        mirado = 0
        ultimoCuadro = SystemClock.elapsedRealtime()
        latido.run()
    }

    // --- Qué se ve. ---

    private fun mirar(ahora: Long) {
        mirado = ahora
        val estado = Enlace.estado
        val llamada = llamada()
        val hablando = Enlace.hablando
        if (!hablando) Enlace.contar(if (llamada != null) Nativo.MIC_LLAMADA else Nativo.MIC_APAGADO)
        val pc = Enlace.mirarPc()
        val modo = (pc and 15).toInt()
        when (estado) {
            Nativo.PERDIDA -> {
                if (perdida == 0L) perdida = ahora
                hablaba = hablando
            }
            Nativo.CONECTADO, Nativo.PC_CERRADA, Nativo.REEMPLAZADO, Nativo.OLVIDADO -> perdida = 0
        }
        val numero = Enlace.numero
        val cara = when {
            numero >= 0 -> Cara.NUMERO
            Enlace.emparejando -> Cara.EMPAREJANDO
            Enlace.pc == null -> Cara.SIN_EMPAREJAR
            llamada != null -> Cara.LLAMADA
            estado == Nativo.REEMPLAZADO -> Cara.REEMPLAZADO
            estado == Nativo.OLVIDADO -> Cara.OLVIDADO
            estado == Nativo.PC_CERRADA -> Cara.PC_CERRADA
            estado == Nativo.PERDIDA -> Cara.PERDIDA
            estado == Nativo.SIN_PC -> if (perdida != 0L) Cara.SE_APAGO else Cara.NO_ENCUENTRO
            estado == Nativo.SIN_CLIENTE && Enlace.aviso != null -> Cara.SIN_CONECTAR
            estado != Nativo.CONECTADO -> Cara.BUSCANDO
            hablando && Enlace.silenciado -> Cara.OTRA_APP
            hablando && modo == Nativo.PC_SILENCIA -> Cara.MUDO
            hablando && modo == Nativo.PC_PRUEBA -> Cara.PRUEBA
            hablando -> Cara.HABLANDO
            Enlace.recien -> Cara.LISTO
            else -> Cara.SILENCIO
        }
        // Aparte de la foto: el número no debe acabar en nada que se pueda escribir entero.
        if (cara == Cara.NUMERO) paginaNumero.pintar(numero)
        if (conNumero != (cara == Cara.NUMERO)) {
            conNumero = !conNumero
            pantallaEncendida()
            pedirAtras()
        }
        if (hablando) Enlace.recien = false
        val parlante = Enlace.parlante
        // La PC puede encenderlo; aquí solo arranca con la app a la vista. Si se
        // está enviando, primero se apaga solo el envío.
        if (parlante == 1 && !Enlace.oyendo && !Enlace.enviando && Enlace.visible) Parlante.oir(this)
        seguirSentido()
        // La salida que silenció un envío pudo volver después de apagarlo.
        Envio.devolverVolumen(this)
        val segundos = if (cara == Cara.PERDIDA) maxOf(0, GRACIA - ((ahora - perdida) / 1000).toInt()) else 0
        val motivo = Enlace.motivo
        if (motivo != null) {
            // Bajo una hoja no se ve.
            if (motivo.visto == 0L && encima == null) motivo.visto = ahora
            val dicho = motivo.visto != 0L && ahora - motivo.visto >= DICHO
            if (dicho || !motivo.vale && motivo.visto == ahora || Enlace.estado != Nativo.CONECTADO) Enlace.motivo = null
        }
        val busca = busca(cara, ahora)
        val nueva = Foto(
            cara,
            hablando,
            estado == Nativo.CONECTADO,
            (pc shr 4).toInt() and 15,
            segundos,
            Enlace.aviso,
            falta(Manifest.permission.RECORD_AUDIO),
            Enlace.apps,
            Ajustes.voz.perfil,
            Ajustes.ingles,
            micro(hablando),
            Enlace.oyendo,
            parlante,
            Enlace.sabeParlante,
            Enlace.soloCelular,
            Enlace.listaPc,
            auriculares(),
            envio(),
            Actualizar.nueva,
            llamada,
            cara == Cara.LLAMADA && llamada != Llamada.TIMBRA && Enlace.oyendo && Enlace.porBluetooth(this),
            Enlace.bateriaPc,
            busca,
            if (busca == Busca.BUSCANDO || busca == Busca.OTRA_RED) Enlace.nombrePc else "",
            cara == Cara.SE_APAGO && hablaba,
            Enlace.motivo,
        )
        // Buscar versiones solo con la app a la vista.
        if (Enlace.visible) Actualizar.mirar(this)
        // El baile solo se pide si se va a ver y el celular no está oyendo ya la PC.
        Enlace.mirarControl(if (encima is HojaPc) Mira.HOJA else Mira.BARRA, baile.baila && seVeBailar() && !Enlace.oyendo)
        val medio = Sonando.mirar(Enlace.control, nueva.enlazado, ahora)
        Caratula.mirar(medio)
        baile.mirar(medio?.suena == true)
        if (encima == null) disco.mirar(medio, nueva.enlazado)
        Mando.encender(this)
        Obediencia.encender(this)
        (encima as? HojaPaginas)?.mirar()
        (encima as? ListaMic)?.mirar()
        (encima as? ListaOir)?.mirar()
        (encima as? Elegir)?.mirar()
        (encima as? HojaTraspaso)?.pintar()
        // Fuera de esta mirada: cambian de hoja, y eso vuelve a mirar.
        if (encima !is HojaTraspaso) reloj.post(::contarFinal)
        if (porEnviar != null) reloj.post(::ensenarPendiente)
        if (Enlace.noEntro != null) reloj.post(::decirNoEntro)
        if (nueva == foto) return
        if (nueva.enlazado && foto?.let { it.cara in SIN_ELLA || it.busca == Busca.BUSCANDO } == true) vinculo.unir()
        foto = nueva
        BotonRapido.reflejar()
        pintar(nueva)
    }

    private fun busca(cara: Cara, ahora: Long): Busca {
        if (cara != Cara.BUSCANDO) conectando = 0 else if (conectando == 0L) conectando = ahora
        if (cara != Cara.BUSCANDO && (cara !in SIN_ELLA || cara == Cara.PC_CERRADA)) return Busca.NADA
        val red = Enlace.red
        val busqueda = Enlace.busqueda
        return when {
            red == Red.SIN_WIFI -> Busca.SIN_WIFI
            // Sin saber cómo se llama no hay por quién preguntar.
            Enlace.nombrePc.isEmpty() -> if (red == Red.OTRA) Busca.OTRA_RED else Busca.NADA
            // Antes que la otra red: la PC puede haberse mudado a ella.
            busqueda == 1 -> Busca.BUSCANDO
            busqueda == 2 -> Busca.NO_ESTA
            red == Red.OTRA -> Busca.OTRA_RED
            cara == Cara.NO_ENCUENTRO -> Busca.NO_ESTA
            // Al abrir la app casi siempre entra enseguida: el botón solo parpadearía.
            cara == Cara.BUSCANDO && ahora - conectando < 1_000 -> Busca.NADA
            else -> Busca.OFRECE
        }
    }

    /**
     * El selector pasa a lo que empieza a sonar, venga de aquí o de la PC, y ahí
     * se queda al parar. Solo al empezar: lo que se está apagando no lo mueve.
     */
    private fun seguirSentido() {
        val suena = if (Enlace.enviando) true else if (Enlace.oyendo) false else null
        if (suena != null && suena != sonaba) {
            Ajustes.enviar = suena
            Enlace.envioCortado = false
        }
        sonaba = suena
    }

    private fun envio(): FotoEnvio {
        val clave = Ajustes.todo to Ajustes.apps
        if (clave != appsDe) {
            appsDe = clave
            apps = Envio.nombres(this)
        }
        return FotoEnvio(
            Ajustes.enviar,
            Enlace.enviando,
            Enlace.envioCortado && Ajustes.enviar,
            Enlace.envioSilenciado,
            Enlace.negada,
            apps,
            Enlace.sabeRecibir,
        )
    }

    private fun llamada() = when (getSystemService(AudioManager::class.java).mode) {
        AudioManager.MODE_NORMAL -> null
        AudioManager.MODE_RINGTONE -> Llamada.TIMBRA
        AudioManager.MODE_IN_COMMUNICATION -> Llamada.APP
        else -> Llamada.NUMERO
    }

    /** Si lo que suena en el celular lo oye solo quien los lleva puestos. */
    private fun auriculares() = getSystemService(AudioManager::class.java)
        .getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        .any { it.type in AURICULARES }

    private fun micro(hablando: Boolean): Micro {
        val audio = getSystemService(AudioManager::class.java)
        val elegido = Enlace.eleccion(this)
        val enUso = Enlace.enUso
        val clase = if (hablando && enUso >= 0) enUso else elegido and 3
        val respaldo = elegido and 4 != 0
        val vuelve = elegido and 8 != 0
        // Hablando lo cuenta el micrófono; en silencio, esta pantalla.
        if (!hablando) {
            val bluetooth = if (clase == Nativo.BLUETOOTH) Entradas.nombreBluetooth(audio) else ""
            Enlace.contarMicrofono(clase, respaldo, bluetooth)
        }
        return Micro(
            clase,
            Entradas.nombre(clase, audio),
            respaldo,
            vuelve,
            elegido and 16 != 0,
            Enlace.caido,
            hablando && Enlace.sinSonido,
            if (vuelve) Entradas.nombre(Nativo.BLUETOOTH, audio) else "",
        )
    }

    private fun pintar(f: Foto) {
        val (nombre, suNota) = deBuscar(f) ?: textos(f)
        // Con el micrófono abierto y la voz llegando, manda lo que pasa con él.
        val mudo = f.cara == Cara.HABLANDO && f.micro.sinSonido
        val deRespaldo = f.cara == Cara.HABLANDO && f.micro.respaldo
        val falla = !mudo && f.cara in CON_VOZ && (f.envio.cortado || f.envio.negada != null)
        val nota = when {
            falla -> suNota
            mudo -> tx("Si hablas y no se mueve, cambia de micrófono.", "If you talk and it stays flat, switch mic.")
            deRespaldo && f.micro.volver ->
                tx("Volvió el Bluetooth. Sigue el celular.", "Bluetooth is back. Still on the phone.")
            deRespaldo -> Entradas.caida(f.micro.caido)
            else -> suNota
        }
        // A lo ancho, menos los 20 dp de cada lado.
        ajustar(titulo, if (mudo) tx("No se oye nada", "No sound yet") else nombre, resources.configuration.screenWidthDp - 40)
        // Al abrir la app el título ya decía «Buscando la PC»: solo así se anuncia el toque.
        titulo.contentDescription = if (f.busca == Busca.BUSCANDO) "$nombre. ${preguntando(f)}" else null
        // Durante la llamada manda el texto de la llamada; el aviso se ve al terminar.
        val aviso = f.aviso?.takeUnless { f.cara == Cara.LLAMADA && it == Aviso.LLAMADA }
        val punto = when (f.cara) {
            Cara.PERDIDA, Cara.SE_APAGO -> if (f.busca == Busca.BUSCANDO) MEDIA else MALA
            else -> when {
                f.busca == Busca.BUSCANDO -> MEDIA
                f.busca != Busca.NADA && f.busca != Busca.OFRECE -> MALA
                mudo -> NADA
                falla -> OJO
                deRespaldo && !f.micro.volver -> OJO
                !f.enlazado -> NADA
                f.senal == 1 -> MALA
                f.peor -> OJO
                f.senal == 2 -> MEDIA
                else -> BUENA
            }
        }
        val linea = SpannableStringBuilder("●  ")
        linea.setSpan(ForegroundColorSpan(punto), 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        linea.append(aviso?.let { texto(it) } ?: nota)
        val explica = f.peor && aviso == null
        if (explica) {
            val desde = linea.length
            linea.append(tx("¿Por qué?", "Why?"))
            linea.setSpan(ForegroundColorSpan(NARANJA_CLARO), desde, linea.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            linea.setSpan(StyleSpan(Typeface.BOLD), desde, linea.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        encabezado.isClickable = explica
        encabezado.isFocusable = explica
        detalle.text = linea
        detalle.setTextColor(if (falla && aviso == null) OJO else SUAVE)

        pulso.vivo = f.cara == Cara.HABLANDO || f.cara == Cara.PRUEBA
        pulso.desde = when (f.cara) {
            Cara.MUDO, Cara.PC_CERRADA -> Desde.PC
            Cara.PERDIDA, Cara.SE_APAGO -> Desde.AMBOS
            else -> Desde.CELULAR
        }
        vinculo.enlazado = f.enlazado
        vinculo.buscando = f.busca == Busca.BUSCANDO
        vinculo.encendido = f.hablando
        vinculo.oyendo = f.oyendo
        vinculo.enviando = f.envio.enviando
        vinculo.sube = f.envio.enviando && f.enlazado && !f.envio.nada
        val cortaSonido = when {
            f.cara == Cara.PC_CERRADA -> Desde.PC
            !f.enlazado -> Desde.AMBOS
            // Sin nada elegido que enviar tampoco lo cortó la PC.
            Enlace.paroAqui || f.envio.enviando -> Desde.CELULAR
            else -> Desde.PC
        }
        pulso.sonar(f.oyendo, vinculo.sube, cortaSonido)
        luz.invalidate()
        vinculo.invalidate()

        rotularPc(f.bateriaPc)
        pintarNodo()
        pintarBoton(f)
        sentido.pintar(f.envio.elegido)
        if (f.envio.elegido) pintarEnviar(f) else pintarEscuchar(f)
        pintarMicro(f)
        pintarComo(f)
        tarjeta.mirar(f.motivo, if (vinculo.moviendo) UNIR else 0)
        hacerSitio()
        pintarPrimeros(f, aviso)
        ajustes.foreground = if (f.nueva.isEmpty()) null else puntoDeNueva()
        ajustes.contentDescription = tx("Ajustes", "Settings") +
            if (f.nueva.isEmpty()) "" else ". " + tx("Hay una versión nueva: ", "There is a new version: ") + f.nueva
        ayuda.contentDescription = tx("Cómo se usa", "How to use it")
    }

    /** «Tu PC» y, si ella la dice, su batería. La pila no hace más alto el rótulo: nada salta. */
    private fun rotularPc(suya: Bateria?) {
        quien.contentDescription = suya?.dichaDeLaPc()
        if (suya == null) {
            quien.text = tx("Tu PC", "Your PC")
            return
        }
        val dicho = SpannableStringBuilder(tx("Tu PC · ", "Your PC · "))
        val en = dicho.length
        // El primer blanco es el sitio de la pila.
        dicho.append(" ${suya.carga} %")
        dicho.setSpan(DibujoEnTexto(Pila(this, suya, SUAVE), dp(4)), en, en + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        quien.text = dicho
    }

    /**
     * La primera vez: sin emparejar, los pasos ocupan el lugar de lo de cada
     * día; recién emparejado, se abre sola «Cómo se usa», una vez.
     */
    private fun pintarPrimeros(f: Foto, aviso: Aviso?) {
        val pasos = f.cara == Cara.SIN_EMPAREJAR
        val numero = f.cara == Cara.NUMERO
        diario.visibility = if (pasos || numero) View.GONE else View.VISIBLE
        primeros.visibility = if (pasos) View.VISIBLE else View.GONE
        paginaNumero.visibility = if (numero) View.VISIBLE else View.GONE
        if (pasos) primeros.pintar(Enlace.noLlego(), aviso?.takeUnless { Enlace.noLlego() }?.let { texto(it) })
        if (Enlace.recien && !Enlace.guiaPuesta && encima == null) {
            Enlace.guiaPuesta = true
            abrirAyuda()
        }
    }

    /** Lo que se dice de buscarla; `null`, lo de siempre. */
    private fun deBuscar(f: Foto): Pair<String, String>? {
        val (titulo, nota) = when (f.busca) {
            Busca.NADA, Busca.OFRECE -> return null
            Busca.BUSCANDO -> tx("Buscando la PC", "Looking for PC") to preguntando(f)
            Busca.NO_ESTA -> tx("No encuentro la PC", "PC not found") to
                tx("Puede estar apagada, dormida o en otra red.", "It may be off, asleep or on another network.")
            Busca.SIN_WIFI -> tx("Sin wifi", "No Wi-Fi") to
                tx("Conecta este celular a la red de tu PC.", "Connect this phone to your PC's network.")
            Busca.OTRA_RED -> tx("Este celular cambió de red", "This phone changed network") to
                tx("Vuelve a la red de tu PC.", "Go back to your PC's network.")
        }
        val corte = when {
            f.envio.cortado -> tx("Se cortó el envío. ", "Sending stopped. ")
            f.seApago -> tx("Micrófono apagado. ", "Mic off. ")
            else -> ""
        }
        if (!f.hablando || f.cara != Cara.PERDIDA) return titulo to corte + nota
        val queda = tx("El micrófono se apaga en ${f.segundos} s.", "Mic off in ${f.segundos} s.")
        // En un renglón: con dos, al tocar el botón bajaría todo.
        return titulo to when (f.busca) {
            Busca.BUSCANDO -> tx("Preguntando. ", "Asking. ") + queda
            Busca.NO_ESTA -> queda
            else -> "$nota $queda"
        }
    }

    private fun preguntando(f: Foto) = tx("Preguntando por ${f.nombrePc}.", "Asking for ${f.nombrePc}.")

    private fun textos(f: Foto): Pair<String, String> = when (f.cara) {
        // Se ven [PrimerosPasos] y [PaginaNumero], con su propio título.
        Cara.SIN_EMPAREJAR, Cara.NUMERO -> "" to ""
        Cara.EMPAREJANDO -> tx("Emparejando…", "Pairing…") to ""
        Cara.LISTO, Cara.SILENCIO -> when {
            f.envio.cortado -> seCorto()
            f.envio.enviando && !f.envio.nada -> tx("Suena en tu PC", "Playing on your PC") to notaEnvio(f.envio)
            f.envio.enviando -> tx("Listo para enviar", "Ready to send") to notaEnvio(f.envio)
            f.oyendo -> tx("Escuchas tu PC", "Hearing your PC") to
                if (f.soloCelular == 1 && f.listaPc?.porApp != true) {
                    tx("La PC está en silencio.", "The PC is muted.")
                } else {
                    tx("Sube o baja con las teclas de volumen.", "Use the volume keys.")
                }
            f.envio.elegido && f.envio.sabeRecibir == 1 -> tx("Listo para enviar", "Ready to send") to
                tx("Música y podcasts de este celular.", "Music and podcasts from this phone.")
            else -> {
                val estado = if (f.cara == Cara.LISTO) tx("Emparejado", "Paired") else tx("Conectado", "Connected")
                estado to tocar(f)
            }
        }
        Cara.BUSCANDO -> tx("Buscando la PC", "Looking for PC") to
            tx("La PC debe estar en la misma red.", "The PC must be on the same network.")
        Cara.NO_ENCUENTRO -> tx("No encuentro la PC", "PC not found") to
            tx("Ábrela, o empareja de nuevo si cambió su dirección.", "Open it, or pair again if its address changed.")
        Cara.HABLANDO -> if (f.envio.cortado) {
            seCorto()
        } else {
            val que = if (f.oyendo) {
                tx("Escuchas y hablas", "Hearing and talking")
            } else {
                tx("Te escuchan", "They hear you")
            }
            que to when {
                f.envio.negada != null -> notaEnvio(f.envio)
                f.oyendo && !f.auriculares ->
                    tx("Con audífonos no se cuela lo que oyes.", "Headphones keep the PC out of your mic.")
                !f.apps -> tx("Suena en los altavoces de la PC.", "Playing on the PC speakers.")
                f.envio.enviando -> notaEnvio(f.envio)
                f.oyendo -> tx("Puedes apagar la pantalla.", "You can turn the screen off.")
                else -> tx("Toca el micrófono para parar.", "Tap the microphone to stop.")
            }
        }
        Cara.MUDO -> tx("La PC te silenció", "Muted by PC") to
            tx("Tu voz no llega a las aplicaciones.", "Your voice isn't reaching the apps.")
        Cara.PRUEBA -> tx("Prueba de micrófono", "Microphone test") to
            tx("Habla y escucha en la PC.", "Talk and listen on the PC.")
        Cara.PERDIDA -> tx("Sin señal", "No signal") to
            if (f.hablando) {
                tx("Reintentando. Se apaga en ${f.segundos} s.", "Retrying. Mic off in ${f.segundos} s.")
            } else {
                tx("Reintentando.", "Retrying.")
            }
        // El envío no vuelve solo: si esto lo cortó, se dice.
        Cara.SE_APAGO -> tx("Sin señal", "No signal") to
            if (f.envio.cortado) {
                tx("Se cortó el envío. Reintentando.", "Sending stopped. Retrying.")
            } else {
                tx("Micrófono apagado. Reintentando.", "Mic off. Retrying.")
            }
        Cara.PC_CERRADA -> tx("La PC se cerró", "PC closed") to
            if (f.envio.cortado) {
                tx("Se cortó el envío. Ábrela y vuelve a enviar.", "Sending stopped. Open it and send again.")
            } else {
                tx("Micrófono apagado. Vuelve al abrirla.", "Mic off. Back when it opens.")
            }
        Cara.LLAMADA -> (if (f.llamada == Llamada.TIMBRA) tx("Te están llamando", "Incoming call") else tx("Hay una llamada", "On a call")) to
            if (f.envio.cortado) {
                tx("Se cortó el envío. Toca para volver a enviar.", "Sending stopped. Tap to send again.")
            } else if (f.oyendo && f.llamada == Llamada.TIMBRA) {
                tx("La PC se calla mientras timbra y vuelve sola.", "The PC goes quiet while it rings, then comes back.")
            } else if (f.peor) {
                tx("Sigues oyendo la PC, con menos calidad. ", "You still hear the PC, at lower quality. ")
            } else {
                val sigue = when {
                    f.oyendo -> tx("Sigues oyendo la PC. ", "You still hear the PC. ")
                    f.envio.enviando -> tx("Sigues enviando. ", "Still sending. ")
                    else -> ""
                }
                sigue + tx("Cuando termine, toca el micrófono.", "When it ends, tap the microphone.")
            }
        Cara.OTRA_APP -> tx("Otra app usa el micrófono", "Another app has the mic") to
            tx("Vuelve solo cuando lo suelte.", "Comes back when it lets go.")
        Cara.REEMPLAZADO -> tx("Otro celular tomó el lugar", "Another phone took over") to
            tx("La PC escucha a uno a la vez.", "The PC listens to one at a time.")
        Cara.OLVIDADO -> tx("La PC ya no te reconoce", "The PC forgot you") to
            tx("Empareja de nuevo.", "Pair again.")
        Cara.SIN_CONECTAR -> tx("Sin conexión", "Not connected") to ""
    }

    private fun seCorto() = tx("Se cortó el envío", "Sending stopped") to tx("Toca para volver a enviar.", "Tap to send again.")

    /** Mientras se envía, dónde suena o qué no llega. */
    private fun notaEnvio(e: FotoEnvio) = when {
        e.nada -> tx("Elige qué envías a la PC.", "Choose what you send to the PC.")
        // Android no distingue una app callada de una que se niega.
        e.negada == "" ->
            tx("Una app no suena o no deja copiar su sonido.", "An app isn't playing or won't let its sound be copied.") +
                if (e.silenciado) " " + enSilencio() else ""
        e.negada != null ->
            tx("${e.negada} no suena o no deja copiar su sonido.", "${e.negada} isn't playing or won't let its sound be copied.")
        e.silenciado -> enSilencio()
        else -> tx("Suena aquí y en la PC.", "Playing here and on the PC.")
    }

    private fun enSilencio() = tx("Este celular está en silencio.", "This phone is muted.")

    private fun tocar(f: Foto) = if (f.faltaMicrofono) {
        tx("Al tocar el micrófono, permite usarlo.", "Tap the microphone and allow it.")
    } else if (f.parlante >= 0) {
        tx("Elige qué encender.", "Choose what to turn on.")
    } else {
        tx("Toca el micrófono para hablar.", "Tap the microphone to talk.")
    }

    private fun texto(aviso: Aviso) = when (aviso) {
        Aviso.LLAMADA -> tx("Se silenció por una llamada. Toca para volver.", "Muted by a call. Tap to come back.")
        Aviso.MICROFONO -> tx("El micrófono falló; tócalo otra vez.", "The microphone failed; tap again.")
        Aviso.EMPAREJAR -> tx("No se pudo conectar: ", "Couldn't connect: ") + (Enlace.detalle ?: "")
        Aviso.LECTOR -> tx("No se pudo abrir el lector de QR: ", "Couldn't open the QR reader: ") + (Enlace.detalle ?: "")
        Aviso.PERMISO_RED -> tx(
            "Sin permiso de red local no se llega a la PC. Dalo en Ajustes.",
            "Without local network permission the PC can't be reached. Allow it in Settings.",
        )
        Aviso.PERMISO_MICROFONO -> tx(
            "Sin permiso de micrófono no se puede hablar. Dalo en Ajustes.",
            "Without microphone permission you can't talk. Allow it in Settings.",
        )
        Aviso.PERMISO_COPIAR -> tx(
            "Sin permiso de micrófono, Android no deja copiar el sonido. Dalo en Ajustes.",
            "Without microphone permission Android won't let the sound be copied. Allow it in Settings.",
        )
        Aviso.PARLANTE -> tx("No se pudo abrir el sonido; toca otra vez.", "Couldn't open the sound; tap again.")
    }

    private fun pintarBoton(f: Foto) {
        val leer = f.cara == Cara.OLVIDADO
        val conectar = f.cara == Cara.REEMPLAZADO || f.cara == Cara.SIN_CONECTAR
        // Con algo encendido, sus botones siguen a la vista para apagarlo.
        val sinElla = f.busca == Busca.NO_ESTA && !f.enMarcha
        if (sinElla) noContesta.pintar()
        noContesta.visibility = if (sinElla) View.VISIBLE else View.GONE
        enlace.visibility = if (leer || conectar || sinElla) View.GONE else View.VISIBLE
        val dicho = when (f.busca) {
            Busca.OFRECE -> tx("Buscar mi PC", "Find my PC")
            Busca.BUSCANDO -> tx("Parar", "Stop")
            Busca.NO_ESTA -> tx("Buscar otra vez", "Search again")
            Busca.SIN_WIFI -> tx("Abrir el wifi", "Open Wi-Fi")
            Busca.OTRA_RED -> if (f.nombrePc.isEmpty()) null else tx("Buscar mi PC", "Find my PC")
            Busca.NADA -> null
        }
        buscar.visibility = if (dicho == null) View.GONE else View.VISIBLE
        buscar.text = dicho
        buscar.tono(suave = f.busca == Busca.BUSCANDO)
        sinPar.visibility = if (leer || conectar) View.VISIBLE else View.GONE
        hueco.visibility = if (leer) View.VISIBLE else View.GONE
        pildora.text = if (leer) tx("Leer código QR", "Scan QR code") else tx("Conectar de nuevo", "Reconnect")
        pildora.setOnClickListener {
            Enlace.aviso = null
            Enlace.envioCortado = false
            if (leer) conRed { leerQr() } else conRed { Enlace.conectar(this, denuevo = true) }
        }

        // Con el micrófono encendido siempre se puede apagar.
        val puede = f.hablando || f.cara == Cara.LISTO || f.cara == Cara.SILENCIO
        val buscando = f.hablando && f.cara == Cara.PERDIDA
        mic.isEnabled = puede
        mic.imageTintList = ColorStateList.valueOf(
            when {
                f.hablando -> VOZ
                puede -> 0xFFFFFFFF.toInt()
                else -> 0xFF555555.toInt()
            },
        )
        val accion = when {
            buscando -> tx("Toca para apagar", "Tap to turn off")
            f.hablando -> tx("Toca para silenciar", "Tap to mute")
            puede -> tx("Toca para hablar", "Tap to talk")
            else -> tx("No disponible ahora", "Not available now")
        }
        mic.contentDescription = accion
        ajustar(pista, accion, 150, 26)
    }

    /**
     * Un texto en una línea, que se achica hasta caber en su ancho y en su alto,
     * en dp. Bajo un botón hay 150 por 26, y hasta el 125 % cabe todo a su
     * tamaño: «No disponible ahora», el más largo, mide 145. No es el tamaño automático de Android porque
     * redondea la letra al píxel y cambiaría también lo que ya cabe.
     */
    private fun ajustar(rotulo: Rotulo, dicho: String, ancho: Int, alto: Int = Int.MAX_VALUE) {
        // Sin tocar lo que no cambió: el lector de pantalla lo diría otra vez.
        if (rotulo.text.toString() != dicho) rotulo.text = dicho
        rotulo.vestir()
        // De a un píxel y midiendo cada vez: hay textos que caben por décimas.
        while (rotulo.paint.measureText(dicho) > dp(ancho) || rotulo.lineHeight / dp(1f) > alto) {
            rotulo.setTextSize(TypedValue.COMPLEX_UNIT_PX, rotulo.textSize - 1)
        }
    }

    /**
     * El sitio del botón de buscar y del motivo, bajo la PC. En pantallas bajas el
     * botón sube, y si no basta se esconde lo que sin la PC no hace falta; el
     * motivo, que dura poco, tapa la PC. Lo que apaga algo no se tapa nunca.
     */
    private fun hacerSitio() {
        val alto = (enlace.height / dp(1f)).toInt()
        if (alto == 0) return
        val vuelve = foto?.micro?.volver == true
        // Lo que ocupan desde abajo los mandos: todos, sin el selector y solo los botones.
        val mandos = listOf(if (vuelve) 320 else 288, 240, 180)
        val debajoDeLaPc = vinculo.bajada + 52
        val ocupan = if (buscar.visibility == View.VISIBLE) {
            mandos.firstOrNull { alto - it - 64 >= debajoDeLaPc } ?: mandos.last()
        } else {
            mandos[0]
        }
        fun ver(cual: View, si: Boolean) {
            cual.visibility = if (si) View.VISIBLE else View.INVISIBLE
        }
        ver(sentido, ocupan == mandos[0])
        ver(conQueHablas, ocupan == mandos[0])
        if (vuelve) ver(volver, ocupan == mandos[0])
        ver(sonido, ocupan >= mandos[1])
        ver(pastilla, ocupan >= mandos[1])
        colocar(buscar, dp(minOf(160, alto - ocupan - 64)))
        if (tarjeta.visibility != View.VISIBLE) return
        val suyo = tarjeta.caber(enlace.width - dp(40), dp(alto - mandos.last() - 8))
        colocar(tarjeta, minOf(dp(136), dp(alto - mandos[0] - 8) - suyo))
    }

    private fun colocar(cual: View, arriba: Int) {
        val suyo = cual.layoutParams as FrameLayout.LayoutParams
        if (suyo.topMargin == maxOf(0, arriba)) return
        suyo.topMargin = maxOf(0, arriba)
        cual.requestLayout()
    }

    /** El botón de la izquierda, en el sentido que toque. */
    private fun pintarSonido(icono: Int, nombre: String, vivo: Boolean, puede: Boolean, accion: String) {
        escuchar.setImageResource(icono)
        escuchar.isEnabled = puede
        escuchar.imageTintList = ColorStateList.valueOf(
            when {
                vivo -> CLARO
                puede -> 0xFFFFFFFF.toInt()
                else -> 0xFF555555.toInt()
            },
        )
        escuchar.contentDescription = "$nombre. $accion"
        ajustar(pistaOir, accion, 150, 26)
    }

    /** El botón de enviar y qué se envía. */
    private fun pintarEnviar(f: Foto) {
        val e = f.envio
        val puede = e.enviando || (f.enlazado && e.sabeRecibir == 1 && f.cara in CON_SONIDO)
        val accion = when {
            e.enviando -> tx("Toca para parar", "Tap to stop")
            puede -> tx("Toca para enviar", "Tap to send")
            // Toda PC desde esta versión sabe recibirlo: si no, es una de antes.
            f.enlazado && e.sabeRecibir != 1 -> tx("Actualiza la PC", "Update the PC")
            else -> tx("No disponible ahora", "Not available now")
        }
        pintarSonido(R.drawable.ic_enviar, tx("Enviar a la PC", "Send to the PC"), e.enviando, puede, accion)
        sonidoIcono.setImageResource(R.drawable.ic_enviar)
        sonidoNombre.text = e.resumen()
        // Se elige también sin conexión: es de este celular.
        sonidoAbrir.visibility = View.VISIBLE
        sonido.isEnabled = true
        sonido.isClickable = true
        sonido.contentDescription = tx("Qué envías", "What you send") + ", " + sonidoNombre.text
    }

    /** El botón de escuchar y qué se escucha. */
    private fun pintarEscuchar(f: Foto) {
        val puede = f.oyendo || (f.enlazado && f.parlante >= 0 && f.cara in CON_SONIDO)
        val accion = when {
            f.oyendo -> tx("Toca para parar", "Tap to stop")
            puede -> tx("Toca para escuchar", "Tap to listen")
            f.enlazado && f.parlante < 0 && f.sabeParlante == 0 -> tx("Esta PC no lo tiene", "Not on this PC")
            // Una PC con una versión anterior nunca dice qué es ni que sabe mandarlo.
            f.enlazado && f.parlante < 0 && f.sabeParlante < 0 -> tx("Actualiza la PC", "Update the PC")
            else -> tx("No disponible ahora", "Not available now")
        }
        pintarSonido(R.drawable.ic_altavoz, tx("Oír la PC", "Hear the PC"), f.oyendo, puede, accion)
        sonidoIcono.setImageResource(if (f.auriculares) R.drawable.ic_audifonos else R.drawable.ic_altavoz)
        // Con una PC que sabe mandar por app, la pastilla abre qué se escucha.
        val abre = f.listaPc != null
        sonidoNombre.text = f.listaPc?.resumen() ?: tx("Todo el sonido", "All sound")
        sonidoAbrir.visibility = if (abre) View.VISIBLE else View.GONE
        // «Todo el sonido» cabe entero siempre; sin la flecha, más grande.
        sonidoNombre.maxWidth = dp(if (abre) 94 else 115)
        sonidoNombre.hasta(if (abre) 14.5f else 17f)
        sonido.isEnabled = abre
        sonido.isClickable = abre
        sonido.contentDescription = tx("Qué escuchas", "What you hear") + ", " + sonidoNombre.text
    }

    /** La pastilla con el micrófono y, si hay a qué, el botón de volver. */
    private fun pintarMicro(f: Foto) {
        val m = f.micro
        val (nota, alerta) = when {
            // Con «Volver a …» a la vista la pastilla dice solo «Celular».
            m.respaldo && !m.volver -> tx("de respaldo", "backup") to true
            // Sin que llegue nada no se presume de calidad.
            m.sinSonido -> "" to false
            m.clase == Nativo.BLUETOOTH -> tx("calidad de llamada", "call quality") to true
            m.avisoBt -> tx("no el Bluetooth", "not Bluetooth") to true
            else -> "" to false
        }
        pastillaIcono.setImageResource(Entradas.icono(m.clase))
        pastillaNombre.text = m.nombre
        pastillaNota.text = nota
        pastillaNota.setTextColor(if (alerta) OJO else SUAVE)
        pastillaNota.visibility = if (nota.isEmpty()) View.GONE else View.VISIBLE
        pastilla.background = fondo(0xFF141414.toInt(), 20f, if (alerta) 0x8CFFB347.toInt() else 0xFF2C2C2C.toInt())
        pastilla.contentDescription = listOf(tx("Micrófono", "Microphone"), m.nombre, nota)
            .filter { it.isNotEmpty() }.joinToString(", ")
        volver.visibility = if (m.volver) View.VISIBLE else View.GONE
        volverTexto.text = tx("Volver a", "Back to")
        volverNombre.text = m.vuelveA
    }

    /** El «cómo» de cada lado: dónde suena la PC y cómo suena tu voz. */
    private fun pintarComo(f: Foto) {
        conQueHablas.text = tx("Con qué hablas", "What you talk with")
        // «Dónde suena» es de oír la PC; al enviar lo decide «Silenciar este celular».
        donde.visibility = if (f.envio.elegido) View.GONE else View.VISIBLE

        // Con «Por app» lo elegido suena solo aquí: no hay qué preguntar.
        val porApp = f.listaPc?.porApp == true
        dondeNombre.text = when {
            porApp -> tx("Solo aquí", "Only here")
            f.soloCelular == 1 -> tx("Solo el celular", "Phone only")
            else -> tx("PC y celular", "PC and phone")
        }
        val preguntable = !porApp && f.soloCelular >= 0
        dondeAbrir.visibility = if (preguntable) View.VISIBLE else View.GONE
        habilitar(donde, preguntable)
        donde.contentDescription = tx("Dónde suena", "Where it plays") + ", " + dondeNombre.text
        // Con letra muy grande no cabe; el lector sigue diciendo el nombre entero.
        val ambos = !porApp && f.soloCelular != 1
        if (ambos && dondeNombre.run { paint.measureText(text.toString()) } > dp(156 - 2 * 12 - 21)) dondeNombre.text = tx("Ambos", "Both")

        tonoNombre.text = tonos().getOrNull(f.perfil)?.first ?: tonos().last().first
        habilitar(tono, f.enlazado)
        tono.contentDescription = tx("Cómo suena tu voz", "How your voice sounds") + ", " + tonoNombre.text
    }

    private fun habilitar(pastilla: View, si: Boolean) {
        pastilla.isEnabled = si
        pastilla.isClickable = si
        pastilla.alpha = if (si) 1f else 0.45f
    }

    /** Los tres tipos de voz, cada uno con para qué es. */
    private fun tonos() = listOf(
        tx("Llamada", "Call") to tx("Limpia y pareja, sin ruido de fondo", "Clean and even, no background noise"),
        tx("Grabación", "Recording") to tx("Sin tratar y con más calidad", "Untouched and higher quality"),
        tx("Mi ajuste", "Custom") to tx("Lo que elegiste en Ajustes", "What you chose in Settings"),
    )

    private fun abrirDonde() = poner(
        Elegir(
            this,
            { tx("¿Dónde suena?", "Where does it play?") },
            {
                val solo = Enlace.soloCelular
                if (solo < 0) {
                    emptyList()
                } else {
                    listOf(
                        Opcion(tx("PC y celular", "PC and phone"), tx("La PC sigue sonando", "The PC keeps playing"), solo == 0, 0),
                        Opcion(tx("Solo el celular", "Phone only"), tx("La PC queda en silencio", "The PC goes quiet"), solo == 1, 1),
                    )
                }
            },
            { Enlace.callar(it == 1) },
            ::cerrarHoja,
        ),
    )

    private fun abrirTono() = poner(
        Elegir(
            this,
            { tx("¿Cómo suena tu voz?", "How does your voice sound?") },
            {
                if (Enlace.estado != Nativo.CONECTADO) {
                    emptyList()
                } else {
                    tonos().mapIndexed { i, (nombre, nota) -> Opcion(nombre, nota, i == Ajustes.voz.perfil, i) }
                }
            },
            { Enlace.pedir(Voz.PERFIL, Ajustes.voz.copy(perfil = it)) },
            ::cerrarHoja,
        ),
    )

    private fun tocarMicrofono() {
        Enlace.aviso = null
        // «Se cortó el envío» se ve hasta el siguiente toque.
        Enlace.envioCortado = false
        // Mientras se abre, otro toque es para apagarlo.
        if (Enlace.hablando || Enlace.abriendo) {
            Microfono.silenciar(this)
        } else {
            conMicrofono { Microfono.hablar(this) }
        }
        // Al encender, [Microfono.alCambiar] vuelve a mirar en cuanto esté abierto.
        refrescar()
    }

    /** Buscar no enciende el micrófono ni vuelve a enviar nada. */
    private fun tocarBuscar() {
        when (foto?.busca) {
            Busca.BUSCANDO -> Enlace.pararBusqueda()
            Busca.SIN_WIFI -> abrirWifi()
            else -> buscarPc()
        }
        refrescar()
    }

    private fun buscarPc() {
        Enlace.aviso = null
        conRed { Enlace.buscar() }
        refrescar()
    }

    private fun abrirWifi() {
        try {
            startActivity(Intent(Settings.Panel.ACTION_WIFI))
        } catch (_: ActivityNotFoundException) {
            startActivity(Intent(Settings.ACTION_WIFI_SETTINGS))
        }
    }

    /** El botón de la izquierda: oír la PC o enviarle, según el selector. */
    private fun tocarSonido() {
        Enlace.aviso = null
        if (Ajustes.enviar) {
            if (Enlace.enviando) Envio.apagar(this) else pedirEnvio()
        } else {
            if (Enlace.oyendo) Parlante.callar(this) else conAvisos { Parlante.oir(this) }
        }
        refrescar()
    }

    /** Cambiar de sentido no enciende nada: apaga lo que suene. */
    private fun elegirSentido(enviar: Boolean) {
        if (enviar == Ajustes.enviar) return
        if (Enlace.oyendo) Parlante.callar(this)
        Envio.apagar(this)
        Ajustes.enviar = enviar
        refrescar()
    }

    /**
     * Qué se envía, los permisos, el aviso propio y el diálogo de Android. Lo
     * que se cancele aquí no cambia nada: tampoco calla lo que se oye.
     */
    private fun pedirEnvio() {
        Enlace.envioCortado = false
        if (Envio.nombres(this)?.isEmpty() == true) return abrirEnviar()
        // Android pide el permiso del micrófono también para copiar el sonido.
        conMicrofono(PEDIDO_COPIAR) {
            if (Ajustes.avisoVisto) return@conMicrofono pedirCopia()
            val seguir = {
                Ajustes.avisoVisto = true
                cerrarHoja()
                pedirCopia()
            }
            poner(AntesDeEnviar(this, seguir, ::cerrarHoja))
        }
    }

    private fun pedirCopia() {
        val permiso = getSystemService(MediaProjectionManager::class.java)
        val pregunta = if (Build.VERSION.SDK_INT >= 34) {
            // Sin ofrecer «una sola app»: el sonido se elige aquí.
            permiso.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
        } else {
            permiso.createScreenCaptureIntent()
        }
        startActivityForResult(pregunta, PEDIDO_COPIAR)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == PEDIDO_CAMARA) {
            enCamara = false
            // La cámara puede contestar sin datos: la foto está en su sitio.
            if (resultCode == RESULT_OK) porEnviar = PorEnviar.Foto else FotoPropia.borrar(this)
            return
        }
        if (resultCode != RESULT_OK || data == null) return
        if (requestCode == PEDIDO_FUENTE || requestCode == PEDIDO_ENVIAR) {
            val varias = data.clipData?.let { suyas -> List(suyas.itemCount) { suyas.getItemAt(it).uri } }
            val elegidas = (varias ?: listOf(data.data)).filterNotNull()
            if (requestCode == PEDIDO_FUENTE) {
                TusFuentes.abrir(this, elegidas) { (encima as? Hoja)?.abierta(it) }
            } else {
                porEnviar = PorEnviar.Archivos(elegidas)
            }
            return
        }
        if (requestCode != PEDIDO_COPIAR) return
        Envio.encender(this, resultCode, data)
    }

    private fun abrirEnviar() = poner(ListaEnviar(this, ::cerrarHoja))

    // --- Enviar a la PC, y lo que ella envía. ---

    /** Al abrir la app, fuera del hilo de la pantalla: lo que otra vez quedó a medias. */
    private fun limpiar() {
        val app = applicationContext
        val conFoto = enCamara || Enlace.traspasando || Traspaso.hayOtraVez || porEnviar == PorEnviar.Foto
        thread(name = "limpieza") {
            // Primero la foto: enseguida se puede tomar otra.
            if (!conFoto) FotoPropia.borrar(app)
            Descargas(app).limpiar()
        }
    }

    /** Lo que trae el `Intent` con que se abrió. Puede ser de cualquier app: nada de lo que traiga la cierra. */
    private fun recibir(pide: Intent) {
        PorEnviar.de(pide)?.let {
            porEnviar = it
            return
        }
        try {
            seFue = AvisoPregunta.seFue(pide)
            comoVa = pide.getBooleanExtra(Traspaso.COMO_VA, false)
        } catch (_: RuntimeException) {
            // Mal hecho: no era un aviso nuestro.
        }
    }

    /** [Enlace.visible] no distingue: al rehacerla Android, lo que la de antes dejó pendiente en el reloj no debe enviar ni enseñar nada. */
    private fun seVe() = Enlace.visible && !isDestroyed

    /**
     * Al verse otra vez: la pregunta de la PC, o cómo va si se tocó su aviso, sobre cualquier hoja; cómo va o cómo acabó un
     * envío, solo si no hay ninguna.
     */
    private fun alVolver() {
        if (!seVe()) return
        val vencida = seFue
        val pedida = comoVa
        seFue = false
        comoVa = false
        val que = AlVolver.de(Traspaso.ver(), Traspaso.llegaron)
        val hayQueVer = que == AlVolver.ComoVa || Traspaso.buscando || Traspaso.noSalio != null
        when {
            que == AlVolver.Pregunta || pedida && hayQueVer -> taparCon { seguir() }
            vencida -> taparCon { avisar(AvisoTraspaso.YaNoEsta) }
            // Lo que se acaba de compartir va antes.
            encima == null && (porEnviar == null || detras) && hayQueVer -> conTraspaso { seguir() }
        }
    }

    /** Con la app a la vista: cómo acabó lo que ya no se miraba, si no hay ninguna hoja. Lo que no hay que contar se olvida. */
    private fun contarFinal() {
        if (!seVe() || Enlace.traspasando || encima is HojaTraspaso) return
        val vista = Traspaso.ver()
        if (Traspaso.noSalio != null || AlVolver.de(vista, Traspaso.llegaron) == AlVolver.ComoVa) {
            // Si algo espera detrás, no se queda bajo otra hoja.
            if (if (porEnviar == null) encima == null else detras) conTraspaso { seguir() }
        } else if (vista?.fase == FaseTraspaso.Fin) {
            Traspaso.cerrar(this)
        }
    }

    /** Lo que se estaba confirmando, mirando o por enseñar espera a que se cierre lo que se pone delante. */
    private fun aparcar() {
        porEnviar = porEnviar ?: (encima as? HojaTraspaso)?.porConfirmar ?: mirando
        detras = porEnviar != null
    }

    private fun taparCon(que: HojaTraspaso.() -> Unit) {
        aparcar()
        conTraspaso(que)
    }

    /** La PC ofrece algo con la app a la vista. `false`: no se puede enseñar ahora, y a la PC se le dice que está ocupado. */
    private fun preguntar(n: Int): Boolean {
        val vista = Traspaso.ver()?.takeIf { it.n == n } ?: return false
        val puede = when (val puesta = encima) {
            is HojaTraspaso -> puesta.sePuedeQuitar
            // Un enlace o un texto no interrumpe los ajustes.
            is Hoja -> vista.contenido is ContenidoTraspaso.Archivos
            else -> true
        }
        // Se puede contestar al volver de aquí.
        if (puede) reloj.post { if (seVe()) taparCon { seguir() } }
        return puede
    }

    /** En la hoja de enviar y recibir. Si ya está puesta, en la misma; cualquier otra se cierra. */
    private fun conTraspaso(que: HojaTraspaso.() -> Unit) {
        (encima as? HojaTraspaso)?.let { return it.que() }
        cerrarHoja()
        poner(HojaTraspaso(this, ::trasPedirAvisos, ::cerrarHoja).apply(que))
    }

    /** Por qué no se puede enviar nada ahora. Sin conexión se sigue: puede estar volviendo. */
    private fun impide(): NoSalio? {
        if (Enlace.traspasando) return NoSalio.Ocupado
        return NoSalio.entries.getOrNull(Nativo.traspasoPuede(Enlace.id) - 1).takeIf { it != NoSalio.SinConexion }
    }

    /** Su huella: la dirección puede cambiar y ser la misma. */
    private fun pcDeAhora() = Enlace.pc?.substringBefore(' ')

    private fun ensenarPendiente() {
        val que = porEnviar ?: return
        if (!seVe() || Enlace.emparejando) return
        if (paraPc != pcDeAhora()) {
            porEnviar = null
            detras = false
            return
        }
        if (PorEnviar.espera(que, Traspaso.ver(), Enlace.traspasando, detras, encima is HojaTraspaso)) {
            val empieza = !detras
            detras = true
            // Una vez se enseña qué tiene delante.
            if (empieza && Traspaso.enMarcha) conTraspaso { seguir() }
            return
        }
        porEnviar = null
        detras = false
        mirando = null
        // Sin PC no hay a quién: se ven los primeros pasos.
        if (Enlace.pc == null) return
        val no = impide()
        when {
            // Si no sale, lo dice la hoja al seguirla.
            que is PorEnviar.Foto -> enviarFoto()
            que is PorEnviar.Dicho -> conTraspaso { avisar(que.que) }
            no != null -> conTraspaso { avisar(AvisoTraspaso.NoSalio(no)) }
            que is PorEnviar.Archivos -> mirarLote(que)
            que is PorEnviar.Mirados -> conTraspaso { ensenar(que.armado) }
            que is PorEnviar.Texto -> conTraspaso { confirmarTexto(que.texto, que.privado, que.copiado, que.leido) }
        }
    }

    /** Puede tardar: contesta la app que lo comparte. */
    private fun mirarLote(suyo: PorEnviar.Archivos) {
        mirando = suyo
        Lote.armar(this, suyo.uris) { armado ->
            if (suyo !== mirando || isDestroyed) return@armar
            mirando = null
            porEnviar = PorEnviar.Mirados(armado)
            ensenarPendiente()
        }
    }

    private fun HojaTraspaso.ensenar(armado: Armado) = when (armado) {
        is Armado.Listo -> confirmar(armado)
        is Armado.NoSeLeyo -> avisar(AvisoTraspaso.NoSeLeyo(armado.nombres.ifEmpty { listOf("") }))
        is Armado.NoCabe -> avisar(AvisoTraspaso.NoCabe(armado.porQue))
    }

    /** Usarla en la cámara ya fue decir que sí. */
    private fun enviarFoto() {
        val pieza = FotoPropia.pieza(this) ?: return conTraspaso { avisar(AvisoTraspaso.NoSeLeyo(emptyList())) }
        val lote = Lote(listOf(pieza))
        Traspaso.enviar(this, lote)
        conTraspaso { seguir(lote) }
        trasPedirAvisos {}
    }

    /** Uno de los botones de «Archivos y enlaces». Con un envío en marcha, cómo va, con su «Cancelar». */
    private fun elegirPara(cual: Entrada) {
        if (Traspaso.enMarcha) return conTraspaso { seguir() }
        impide()?.let { no -> return conTraspaso { avisar(AvisoTraspaso.NoSalio(no)) } }
        when (cual) {
            Entrada.FOTOS -> elegirFotos()
            Entrada.ARCHIVOS -> preguntarPor(explorador(), PEDIDO_ENVIAR)
            Entrada.CAMARA -> tomarFoto()
            Entrada.COPIADO -> {
                // Solo ahora se lee: Android lo cuenta en pantalla.
                val suyo = Copiado.leer(this)
                conTraspaso {
                    if (suyo == null) avisar(AvisoTraspaso.NadaCopiado) else confirmarTexto(suyo.texto, suyo.privado, copiado = true)
                }
            }
            Entrada.CODIGO -> leerCodigo()
        }
    }

    /** El mismo lector con que se empareja, pero nada de lo leído empareja: solo se enseña, para enviarlo. */
    private fun leerCodigo() {
        if (leyendo) return
        leyendo = true
        val opciones = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(
            Barcode.FORMAT_QR_CODE,
            // Los de barras.
            Barcode.FORMAT_EAN_13, Barcode.FORMAT_EAN_8, Barcode.FORMAT_UPC_A, Barcode.FORMAT_UPC_E, Barcode.FORMAT_CODE_128,
            Barcode.FORMAT_CODE_39, Barcode.FORMAT_CODE_93, Barcode.FORMAT_CODABAR, Barcode.FORMAT_ITF,
        ).build()
        GmsBarcodeScanning.getClient(this, opciones).startScan()
            .addOnSuccessListener { codigo ->
                val clase = if (codigo.format == Barcode.FORMAT_QR_CODE) ClaseCodigo.Qr else ClaseCodigo.Barras
                leido(LeerCodigo.de(codigo.rawValue, clase, codigo.wifi?.let { RedLeida(it.ssid, it.password) }))
            }
            // El error no se mira ni se apunta. Salir sin leer no es un fallo: no pasa por aquí.
            .addOnFailureListener { leido(PorEnviar.Dicho(AvisoTraspaso.Codigo.SinLector)) }
            .addOnCompleteListener { leyendo = false }
    }

    /**
     * La app aún no se ve: lo enseña [ensenarPendiente]. Si ya había algo por enviar, también lo que se está confirmando, eso va
     * antes y el código se lee otra vez.
     */
    private fun leido(que: PorEnviar) {
        val confirmando = (encima as? HojaTraspaso)?.porConfirmar
        if (!isDestroyed && porEnviar == null && mirando == null && confirmando == null) porEnviar = que
    }

    /** El de Android, que no pide permisos y solo presta lo elegido; donde no está, el explorador. */
    private fun elegirFotos() {
        val hay = Build.VERSION.SDK_INT >= 33 ||
            Build.VERSION.SDK_INT >= 30 && SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) >= 2
        if (hay) {
            val cuantas = minOf(ReglasTraspaso.MAS_ARCHIVOS, MediaStore.getPickImagesMaxLimit())
            val pide = Intent(MediaStore.ACTION_PICK_IMAGES).putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, cuantas)
            if (preguntarPor(pide, PEDIDO_ENVIAR)) return
        }
        preguntarPor(explorador().putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("image/*", "video/*")), PEDIDO_ENVIAR)
    }

    private fun tomarFoto() {
        val donde = FotoPropia.preparar(this)
        val pide = Intent(MediaStore.ACTION_IMAGE_CAPTURE)
            .putExtra(MediaStore.EXTRA_OUTPUT, donde)
            // A mano: Android dejará de ponerlos solo.
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        pide.clipData = ClipData.newRawUri("", donde)
        enCamara = preguntarPor(pide, PEDIDO_CAMARA)
    }

    /** Abre otra app para elegir algo. `false`: el celular no tiene ninguna para eso. */
    private fun preguntarPor(pide: Intent, pedido: Int): Boolean = try {
        startActivityForResult(pide, pedido)
        true
    } catch (_: ActivityNotFoundException) {
        false
    }

    // --- La hoja de ajustes. ---

    private fun abrirHoja() = poner(Hoja(this, this))

    /** Abre también sin permiso: dentro dice cómo darlo. Se avisa ya a la PC, para que cuente los volúmenes. */
    private fun abrirPc() {
        if (encima != null) return
        val hoja = HojaPc(this, baile, ::elegirPara, ::cerrarHoja)
        poner(hoja)
        refrescar()
        // Hasta que la hoja no tenga su tamaño no se sabe a dónde va la carátula.
        hoja.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                hoja.viewTreeObserver.removeOnPreDrawListener(this)
                val llega = hoja.tapa
                if (llega == null || encima !== hoja) return true
                // Donde va a quedar, sin contar lo que la hoja aún está bajada.
                val quieta = Rect(0, 0, llega.width, llega.height)
                raiz.offsetDescendantRectToMyCoords(llega, quieta)
                viajar(disco.tapa to sitioDe(disco.tapa), llega to quieta, abre = true)
                return true
            }
        })
    }

    /** Al cerrar, la carátula vuelve al disco, si se estaba viendo entera. */
    private fun volverAlDisco(hoja: HojaPc) {
        val sale = hoja.tapa?.takeIf { it.isShown } ?: return
        val visible = Rect()
        if (!sale.getGlobalVisibleRect(visible) || visible.height() < sale.height) return
        viajar(sale to sitioDe(sale), disco.tapa to sitioDe(disco.tapa), abre = false)
    }

    /** Dónde se ve ahora, dentro de la pantalla. */
    private fun sitioDe(cual: View): Rect {
        val propio = IntArray(2)
        val suyo = IntArray(2)
        raiz.getLocationInWindow(propio)
        cual.getLocationInWindow(suyo)
        return Rect(0, 0, cual.width, cual.height).apply { offset(suyo[0] - propio[0], suyo[1] - propio[1]) }
    }

    private fun viajar(de: Pair<View, Rect>, a: Pair<View, Rect>, abre: Boolean) {
        val imagen = Caratula.imagen ?: return
        if (ValueAnimator.areAnimatorsEnabled()) viaje = Viaje(raiz, imagen, de, a, abre) { viaje = null }
    }

    private fun abrirAyuda() = poner(ComoSeUsa(this, ::cerrarHoja, ::senalar))

    /** «Ver dónde»: cierra la ayuda y pone un aro en lo que falta tocar, hasta el toque siguiente. */
    private fun senalar(que: List<Senal>) {
        cerrarHoja()
        val donde = que.mapNotNull {
            when (it) {
                Senal.HABLAR -> if (Enlace.hablando) null else mic
                // Con el selector en «Enviar», primero se vuelve a «Oír la PC».
                Senal.OIR -> if (Enlace.oyendo) null else if (Ajustes.enviar) sentido.lado(false) else escuchar
                Senal.ENVIAR -> sentido.lado(true)
            }
        }
        raiz.post { if (encima == null) donde.forEach(::rodear) }
    }

    private fun rodear(cual: View) {
        val suyo = IntArray(2)
        val propio = IntArray(2)
        cual.getLocationInWindow(suyo)
        raiz.getLocationInWindow(propio)
        // El selector se dibuja más bajo de lo que se toca.
        val mitad = cual.parent == sentido
        val aire = dp(if (mitad) 6 else 8)
        val sobra = if (mitad) dp(11) else 0
        val x = suyo[0] - propio[0]
        val y = suyo[1] - propio[1]
        val aro = View(this).apply {
            background = GradientDrawable().apply {
                cornerRadius = dp(80f)
                setStroke(dp(3), 0xFFFFFFFF.toInt())
            }
            layout(x - aire, y + sobra - aire, x + cual.width + aire, y + cual.height - sobra + aire)
        }
        raiz.overlay.add(aro)
        aros.add(aro)
        if (!ValueAnimator.areAnimatorsEnabled()) return
        ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 280
            startDelay = 140
            repeatCount = 1
            aro.alpha = 0f
            addUpdateListener {
                val t = it.animatedFraction
                aro.alpha = minOf(1f, t * 2)
                aro.scaleX = 1.35f - 0.35f * t
                aro.scaleY = aro.scaleX
                raiz.invalidate()
            }
            start()
        }
    }

    private fun quitarAros() {
        for (aro in aros) raiz.overlay.remove(aro)
        aros.clear()
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) quitarAros()
        return super.dispatchTouchEvent(event)
    }

    /** El punto de la tuerca, arriba a la derecha. */
    private fun puntoDeNueva() = LayerDrawable(arrayOf(circulo(VOZ))).apply {
        setLayerSize(0, dp(10), dp(10))
        setLayerGravity(0, Gravity.TOP or Gravity.RIGHT)
        setLayerInset(0, 0, dp(10), dp(10), 0)
    }

    private fun abrirLista() = poner(ListaMic(this, ::elegirMicrofono, ::cerrarHoja))

    /** Elegir no enciende nada: si se está hablando, la captura se pasa sola. */
    private fun elegirMicrofono(preferencia: Int) {
        Ajustes.microfono = preferencia
        Enlace.levantar()
        cerrarHoja()
    }

    private fun poner(nueva: HojaMovil) {
        if (encima != null) return
        saliendo?.acabarDeIrse()
        viaje?.acabar()
        quitarAros()
        nueva.setPadding(columna.paddingLeft, columna.paddingTop, columna.paddingRight, columna.paddingBottom)
        nueva.alTapar = ::desenfocar
        encima = nueva
        raiz.addView(nueva, MATCH_PARENT, MATCH_PARENT)
        pedirAtras()
    }

    /** El «atrás» es nuestro mientras haya una hoja o el número; si no, de Android. */
    private fun pedirAtras() {
        if (Build.VERSION.SDK_INT < 33) return
        val puesto = atras as OnBackInvokedCallback?
        val toca = encima != null || conNumero
        if (toca && puesto == null) {
            val volver = OnBackInvokedCallback { retroceder() }
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, volver)
            atras = volver
        } else if (!toca && puesto != null) {
            onBackInvokedDispatcher.unregisterOnBackInvokedCallback(puesto)
            atras = null
        }
    }

    override fun cerrarHoja() {
        val abierta = encima ?: return
        encima = null
        saliendo = abierta
        viaje?.acabar()
        (abierta as? HojaPc)?.let(::volverAlDisco)
        // Ya se leyó.
        if (abierta is HojaNoEntro) Enlace.noEntro = null
        abierta.irse {
            saliendo = null
            raiz.removeView(abierta)
        }
        pedirAtras()
        refrescar()
    }

    /** Lo de detrás de la hoja, según cuánto lo tape ella, de 0 a 1. De a 1 dp: menos no se nota y cuesta. */
    private fun desenfocar(tapa: Float) {
        val pasos = (28 * tapa).roundToInt()
        if (Build.VERSION.SDK_INT < 31 || pasos == desenfoque) return
        desenfoque = pasos
        val radio = dp(pasos.toFloat())
        fondo.setRenderEffect(if (pasos == 0) null else RenderEffect.createBlurEffect(radio, radio, Shader.TileMode.CLAMP))
    }

    // Hasta Android 12; desde el 13 el sistema usa el aviso de arriba.
    @Deprecated("Deprecated in Java")
    @SuppressLint("GestureBackNavigation")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (encima != null || conNumero) retroceder() else super.onBackPressed()
    }

    /** El «atrás» de Android: en una hoja con páginas sube un nivel, como su flecha; si no, cierra. Con el número, cancela. */
    private fun retroceder() {
        if (encima == null) return cancelarNumero()
        (encima as? HojaPaginas)?.volver() ?: cerrarHoja()
    }

    private fun cancelarNumero() {
        Enlace.cancelarIntento()
        refrescar()
    }

    /** Por qué no se emparejó, cuando no hay otra hoja ni nada por enseñar. */
    private fun decirNoEntro() {
        val que = Enlace.noEntro ?: return
        if (!seVe() || encima != null || porEnviar != null || mirando != null) return
        // Como desde «Ajustes»: el micrófono y el sonido se paran antes de leer otro.
        poner(HojaNoEntro(this, que, ::otraPc, ::cerrarHoja))
    }

    override fun olvidar() {
        Parlante.callar(this)
        Envio.apagar(this)
        Microfono.silenciar(this)
        Mando.apagar(this)
        Obediencia.apagar(this)
        Traspaso.olvidar(this)
        Enlace.olvidar(this)
        Enlace.aviso = null
        cerrarHoja()
    }

    override fun otraPc() {
        Parlante.callar(this)
        Envio.apagar(this)
        Microfono.silenciar(this)
        Enlace.aviso = null
        cerrarHoja()
        conRed { leerQr() }
    }

    override fun cambioIdioma() {
        foto = null
        mirar(SystemClock.elapsedRealtime())
    }

    override fun cambioAjustes() {
        pantallaEncendida()
        luz.invalidate()
        vinculo.invalidate()
    }

    override fun cambioLetras() {
        window.decorView.revestir()
        cambioIdioma()
    }

    /** Se enseñan todos: muchos celulares no saben que un .ttf es una fuente. */
    override fun abrirFuente() {
        preguntarPor(explorador(), PEDIDO_FUENTE)
    }

    /** El explorador del celular, con varios a la vez: no hace falta ningún permiso. */
    private fun explorador() = Intent(Intent.ACTION_OPEN_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("*/*")
        .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)

    private fun pantallaEncendida() {
        if (Ajustes.pantalla || conNumero) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    // --- Armado. ---

    private fun armar() {
        window.decorView.setBackgroundColor(0xFF000000.toInt())
        luz = Luz(this, pulso)
        vinculo = Vinculo(this, pulso)

        val marca = texto(15f, grueso = true, crece = false).apply {
            text = "RustWaves"
            setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_hilo, 0, 0, 0)
            compoundDrawablePadding = dp(8)
            gravity = Gravity.CENTER_VERTICAL
        }
        ajustes = ImageView(this).apply {
            setImageResource(R.drawable.ic_ajustes)
            scaleType = ImageView.ScaleType.CENTER
            background = circulo(0x12FFFFFF)
            setOnClickListener { abrirHoja() }
        }
        ayuda = texto(20f, 0xFFCFCFCF.toInt(), crece = false).apply {
            text = "?"
            gravity = Gravity.CENTER
            background = circulo(0x12FFFFFF)
            setOnClickListener { abrirAyuda() }
        }
        val arriba = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(marca, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(ayuda, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(8) })
            addView(ajustes, dp(48), dp(48))
        }

        titulo = texto(26f, grueso = true).apply {
            gravity = Gravity.CENTER
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
            // Solo el título: su línea puede ir contando segundos.
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        detalle = texto(13f, SUAVE, parte = Parte.NOTAS).apply {
            gravity = Gravity.CENTER
            minLines = 1
            maxLines = 4
        }
        encabezado = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            minimumHeight = dp(56)
            addView(titulo, MATCH_PARENT, WRAP_CONTENT)
            addView(detalle, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })
            setOnClickListener { poner(PorQue(this@Pantalla, foto?.llamada != Llamada.NUMERO, ::cerrarHoja)) }
        }

        quien = texto(12f, SUAVE).apply {
            gravity = Gravity.CENTER
            hasta(15f)
            // Cifras del mismo ancho: el rótulo no tiembla cuando cambia el número.
            fontFeatureSettings = "tnum"
        }
        nodo = ImageView(this).apply { scaleType = ImageView.ScaleType.CENTER }
        nodo.setImageResource(R.drawable.ic_pc)
        // El dibujo de la PC abre lo mismo que su disco; quien usa un lector ya tiene el disco.
        nodo.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        nodo.filterTouchesWhenObscured = true
        nodo.setOnClickListener { if (disco.isEnabled) disco.performClick() }
        disco = DiscoPc(this, baile, ::abrirPc).apply { translationX = -dp(DiscoPc.LADO.toFloat()) }
        fun redondo(recurso: Int, alTocar: () -> Unit) = ImageView(this).apply {
            setImageResource(recurso)
            scaleType = ImageView.ScaleType.FIT_CENTER
            setPadding(dp(32), dp(32), dp(32), dp(32))
            setOnClickListener { alTocar() }
        }
        mic = redondo(R.drawable.ic_mic, ::tocarMicrofono)
        escuchar = redondo(R.drawable.ic_altavoz, ::tocarSonido)
        pista = texto(LETRA_ROTULO, SUAVE, crece = false).apply { gravity = Gravity.CENTER }
        pistaOir = texto(LETRA_ROTULO, SUAVE, crece = false).apply { gravity = Gravity.CENTER }

        fun icono(recurso: Int, color: Int) = ImageView(this).apply {
            setImageResource(recurso)
            scaleType = ImageView.ScaleType.FIT_CENTER
            imageTintList = ColorStateList.valueOf(color)
        }
        fun recortado(color: Int, tamano: Float = 13f) = texto(tamano, color, crece = false).apply {
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        fun junto(separa: Int, peso: Float = 0f) =
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, peso).apply { marginStart = dp(separa) }
        pastillaIcono = icono(R.drawable.ic_celular, 0xFFFFFFFF.toInt())
        pastillaNombre = recortado(0xFFFFFFFF.toInt())
        // Cabe media pantalla: la nota va debajo del nombre.
        pastillaNota = recortado(SUAVE, 11f)
        val pastillaTexto = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            // Del ancho de su texto: en una columna el de fábrica es «todo», y
            // entonces un nombre más largo se recorta al ancho del anterior.
            addView(pastillaNombre, WRAP_CONTENT, WRAP_CONTENT)
            addView(pastillaNota, WRAP_CONTENT, WRAP_CONTENT)
        }
        pastilla = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            setPadding(dp(8), 0, dp(8), 0)
            addView(pastillaIcono, dp(17), dp(17))
            addView(pastillaTexto, junto(6))
            addView(icono(R.drawable.ic_abajo, 0xFFFFFFFF.toInt()), LinearLayout.LayoutParams(dp(17), dp(17)).apply { marginStart = dp(4) })
            setOnClickListener { abrirLista() }
        }
        pastillaNombre.maxWidth = dp(94)
        pastillaNota.maxWidth = dp(94)
        sonidoIcono = icono(R.drawable.ic_altavoz, 0xFFFFFFFF.toInt())
        sonidoNombre = recortado(0xFFFFFFFF.toInt())
        sonidoAbrir = icono(R.drawable.ic_abajo, 0xFFFFFFFF.toInt())
        sonido = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            // Se dibuja de 40 dp y se toca en 48: lo que sobra queda debajo.
            background = InsetDrawable(fondo(0xFF141414.toInt(), 20f, 0xFF2C2C2C.toInt()), 0, 0, 0, dp(8))
            setPadding(dp(8), 0, dp(8), dp(8))
            addView(sonidoIcono, dp(17), dp(17))
            addView(sonidoNombre, junto(6))
            addView(sonidoAbrir, LinearLayout.LayoutParams(dp(17), dp(17)).apply { marginStart = dp(4) })
            setOnClickListener { if (Ajustes.enviar) abrirEnviar() else poner(ListaOir(this@Pantalla, ::cerrarHoja)) }
        }
        // El rótulo tapa el hilo que pasa por detrás.
        conQueHablas = texto(12f, SUAVE).apply {
            hasta(16f)
            background = fondo(0xCC000000.toInt(), 8f)
            setPadding(dp(8), dp(2), dp(8), dp(2))
            // Con letra muy grande se recorta antes de tocar el selector.
            maxWidth = dp(156)
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        sentido = Sentido(this, ::elegirSentido)
        dondeNombre = recortado(0xFFFFFFFF.toInt())
        dondeAbrir = icono(R.drawable.ic_abajo, 0xFFFFFFFF.toInt())
        tonoNombre = recortado(0xFFFFFFFF.toInt())
        fun como(nombre: TextView, abrir: ImageView, alTocar: () -> Unit) = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            setPadding(dp(12), 0, dp(12), 0)
            background = fondo(0xFF141414.toInt(), 20f, 0xFF2C2C2C.toInt())
            addView(nombre)
            addView(abrir, LinearLayout.LayoutParams(dp(17), dp(17)).apply { marginStart = dp(4) })
            setOnClickListener { alTocar() }
        }
        donde = como(dondeNombre, dondeAbrir, ::abrirDonde)
        tono = como(tonoNombre, icono(R.drawable.ic_abajo, 0xFFFFFFFF.toInt()), ::abrirTono)
        volverTexto = texto(13f, NARANJA_CLARO).apply { hasta(13f) }
        volverNombre = recortado(NARANJA_CLARO).apply { hasta(13f) }
        volver = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), 0, dp(8), 0)
            background = fondo(0xFF141414.toInt(), 20f, VOZ)
            visibility = View.GONE
            addView(icono(R.drawable.ic_bluetooth, NARANJA_CLARO), dp(17), dp(17))
            addView(volverTexto, junto(6))
            addView(volverNombre, junto(4, 1f))
            setOnClickListener {
                Enlace.levantar()
                refrescar()
            }
        }
        // Todo va centrado y se corre a su lado: el sonido a la izquierda, la voz a la derecha.
        fun abajo(ancho: Int, alto: Int, margen: Int) =
            FrameLayout.LayoutParams(ancho, alto, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL)
                .apply { bottomMargin = dp(margen) }
        val izquierda = -dp(80f)
        val derecha = dp(80f)
        for (vista in listOf(escuchar, pistaOir, sonido, sentido, donde)) vista.translationX = izquierda
        for (vista in listOf(mic, pista, pastilla, volver, conQueHablas, tono)) vista.translationX = derecha

        buscar = pildora(alTocar = ::tocarBuscar)
        tarjeta = TarjetaMotivo(this) {
            Enlace.motivo = null
            refrescar()
        }
        noContesta = NoContesta(this, ::buscarPc) {
            Enlace.aviso = null
            conRed { leerQr() }
        }
        enlace = object : FrameLayout(this) {
            override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
                colocarPc(View.MeasureSpec.getSize(heightMeasureSpec))
                super.onMeasure(widthMeasureSpec, heightMeasureSpec)
            }

            override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
                // Aquí Android ya no atiende un cambio de sitio.
                post { hacerSitio() }
            }
        }.apply {
            addView(vinculo, MATCH_PARENT, MATCH_PARENT)
            addView(quien, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP))
            addView(nodo, FrameLayout.LayoutParams(dp(72), dp(72), Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = dp(24) })
            addView(disco, FrameLayout.LayoutParams(dp(DiscoPc.ANCHO), dp(DiscoPc.ALTO), Gravity.TOP or Gravity.CENTER_HORIZONTAL))
            // De abajo arriba, en cada lado: cómo, el botón y qué.
            addView(donde, abajo(dp(156), dp(40), 0))
            addView(tono, abajo(dp(156), dp(40), 0))
            addView(pistaOir, abajo(dp(150), WRAP_CONTENT, 50))
            addView(pista, abajo(dp(150), WRAP_CONTENT, 50))
            addView(escuchar, abajo(dp(104), dp(104), 76))
            addView(mic, abajo(dp(104), dp(104), 76))
            addView(sonido, abajo(dp(156), dp(48), 192))
            addView(pastilla, abajo(dp(156), dp(40), 200))
            // El selector y el rótulo, a la misma altura; «Volver a…», por encima de los dos.
            addView(sentido, abajo(dp(164), dp(48), 240))
            addView(conQueHablas, abajo(WRAP_CONTENT, WRAP_CONTENT, 255))
            addView(volver, abajo(dp(156), dp(40), 280))
            addView(buscar, FrameLayout.LayoutParams(WRAP_CONTENT, dp(56), Gravity.TOP or Gravity.CENTER_HORIZONTAL))
            val aLoAncho = FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP)
            addView(tarjeta, aLoAncho.apply { setMargins(dp(20), 0, dp(20), 0) })
        }

        hueco = ImageView(this).apply {
            setImageResource(R.drawable.ic_qr)
            scaleType = ImageView.ScaleType.CENTER
            imageTintList = ColorStateList.valueOf(0xFF555555.toInt())
            scaleX = 2f
            scaleY = 2f
            background = GradientDrawable().apply {
                cornerRadius = dp(12f)
                setStroke(dp(1), 0xFF3A3A3A.toInt(), dp(4f), dp(3f))
            }
        }
        pildora = pildora()
        // La caja se dibuja a la mitad y se agranda: así el icono crece con ella.
        sinPar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            addView(hueco, LinearLayout.LayoutParams(dp(56), dp(56)).apply { bottomMargin = dp(52) })
            addView(pildora, LinearLayout.LayoutParams(WRAP_CONTENT, dp(56)))
        }
        // Ningún toque vale con otra app dibujada encima.
        mic.filterTouchesWhenObscured = true
        escuchar.filterTouchesWhenObscured = true
        pastilla.filterTouchesWhenObscured = true
        volver.filterTouchesWhenObscured = true
        sonido.filterTouchesWhenObscured = true
        donde.filterTouchesWhenObscured = true
        tono.filterTouchesWhenObscured = true

        val medio = FrameLayout(this).apply {
            addView(enlace, MATCH_PARENT, MATCH_PARENT)
            addView(sinPar, MATCH_PARENT, MATCH_PARENT)
            addView(noContesta, MATCH_PARENT, MATCH_PARENT)
        }
        fun margenes(alto: Int, arribaDe: Int = 0, peso: Float = 0f) =
            LinearLayout.LayoutParams(MATCH_PARENT, alto, peso).apply {
                setMargins(dp(20), arribaDe, dp(20), 0)
            }
        columna = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            clipChildren = false
            clipToPadding = false
        }
        diario = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(encabezado, margenes(WRAP_CONTENT, dp(16)))
            addView(medio, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { topMargin = dp(16) })
        }
        primeros = PrimerosPasos(this) {
            Enlace.aviso = null
            conRed { leerQr() }
        }
        primeros.visibility = View.GONE
        paginaNumero = PaginaNumero(this, ::cancelarNumero)
        paginaNumero.visibility = View.GONE
        val dentro = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(20), 0, dp(20))
            addView(arriba, margenes(WRAP_CONTENT))
            addView(diario, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(primeros, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { setMargins(dp(24), dp(24), dp(24), 0) })
            addView(paginaNumero, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { setMargins(dp(20), 0, dp(20), 0) })
        }
        columna.addView(dentro, MATCH_PARENT, MATCH_PARENT)
        fondo = FrameLayout(this).apply {
            addView(luz, MATCH_PARENT, MATCH_PARENT)
            addView(columna, MATCH_PARENT, MATCH_PARENT)
        }
        raiz = FrameLayout(this).apply { addView(fondo, MATCH_PARENT, MATCH_PARENT) }
        // La luz llega hasta los bordes; lo demás deja libres las barras del sistema.
        columna.setOnApplyWindowInsetsListener { vista, margenes ->
            if (Build.VERSION.SDK_INT >= 30) {
                val barras = margenes.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                vista.setPadding(barras.left, barras.top, barras.right, barras.bottom)
            } else {
                @Suppress("DEPRECATION")
                vista.setPadding(
                    margenes.systemWindowInsetLeft,
                    margenes.systemWindowInsetTop,
                    margenes.systemWindowInsetRight,
                    margenes.systemWindowInsetBottom,
                )
            }
            // Si se abrió con algo compartido, la hoja se puso antes de saberlos.
            encima?.setPadding(vista.paddingLeft, vista.paddingTop, vista.paddingRight, vista.paddingBottom)
            margenes
        }
        setContentView(raiz)
    }

    /** La PC y el disco, a la misma altura, según el alto del enlace. */
    private fun colocarPc(alto: Int) {
        // Con menos sitio, el dibujo cede unos puntos para que quepan el nombre del disco y «Volver a…».
        val (medio, bajada) = if (alto >= dp(424)) 36 to 60 else if (alto >= dp(408)) 32 to 52 else 24 to 44
        vinculo.medio = medio
        vinculo.bajada = bajada
        (nodo.layoutParams as FrameLayout.LayoutParams).topMargin = dp(vinculo.bajada - 36)
        (disco.layoutParams as FrameLayout.LayoutParams).topMargin = dp(vinculo.bajada - DiscoPc.CENTRO)
    }

    private fun circulo(color: Int) = GradientDrawable().apply {
        shape = GradientDrawable.OVAL
        setColor(color)
    }

    private fun leerQr() {
        val opciones = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(this, opciones).startScan()
            .addOnSuccessListener { codigo ->
                codigo.rawValue?.let {
                    // Puede ser otra PC: lo que quedó por enviar no era para ella.
                    Traspaso.olvidar(this)
                    porEnviar = null
                    mirando = null
                    // El de antes pudo acabar con el lector abierto: lo que dice ya no vale y taparía el número.
                    if (encima is HojaNoEntro) cerrarHoja()
                    Enlace.emparejar(this, it)
                }
            }
            .addOnFailureListener { Enlace.fallo(Aviso.LECTOR, it) }
    }

    // --- Permisos: se piden al usarse, y lo pedido continúa al concederse. ---

    private var pendiente: (() -> Unit)? = null

    private fun faltaRed() = Build.VERSION.SDK_INT >= 37 && falta(RED_LOCAL)

    private fun falta(permiso: String) = checkSelfPermission(permiso) != PackageManager.PERMISSION_GRANTED

    private fun conRed(accion: () -> Unit) {
        if (!faltaRed()) return accion()
        pendiente = accion
        requestPermissions(arrayOf(RED_LOCAL), PEDIDO_RED)
    }

    /** `pedido` dice para qué: hablar o copiar el sonido. */
    private fun conMicrofono(pedido: Int = PEDIDO_MICROFONO, accion: () -> Unit) {
        val faltan = buildList {
            if (falta(Manifest.permission.RECORD_AUDIO)) add(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 33 && falta(Manifest.permission.POST_NOTIFICATIONS)) {
                add(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        if (faltan.isEmpty()) return accion()
        pendiente = accion
        requestPermissions(faltan.toTypedArray(), pedido)
    }

    /** Se pide poder avisar, para que se vea el «Parar»; sin eso suena igual. */
    private fun conAvisos(accion: () -> Unit) {
        if (Build.VERSION.SDK_INT < 33 || !falta(Manifest.permission.POST_NOTIFICATIONS)) return accion()
        pendiente = accion
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), PEDIDO_AVISOS)
    }

    override fun trasPedirAvisos(accion: () -> Unit) {
        val negado = Build.VERSION.SDK_INT >= 33 && shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)
        if (negado) accion() else conAvisos(accion)
    }

    /** Cuándo se pidió [Manifest.permission.BLUETOOTH_CONNECT] sin que Android pidiera explicarlo; 0, pidiéndolo. */
    private var cercanosPedido = 0L

    override fun pedirCercanos() {
        if (OidoAparatos.conPermiso(this)) return
        if (Build.VERSION.SDK_INT < 31) {
            // Android ya lo concedió al instalar: el permiso es este toque.
            Ajustes.aparatos = true
            return Enlace.mirarAparatos()
        }
        if (Ajustes.sinCercanos) return darCercanos()
        val explicar = shouldShowRequestPermissionRationale(Manifest.permission.BLUETOOTH_CONNECT)
        cercanosPedido = if (explicar) 0L else SystemClock.elapsedRealtime()
        requestPermissions(arrayOf(Manifest.permission.BLUETOOTH_CONNECT), PEDIDO_CERCANOS)
    }

    private fun trasCercanos() {
        if (OidoAparatos.conPermiso(this)) {
            Ajustes.sinCercanos = false
            return Enlace.mirarAparatos()
        }
        if (shouldShowRequestPermissionRationale(Manifest.permission.BLUETOOTH_CONNECT)) return
        // Pedía explicarlo y ya no: es el segundo no. La próxima vez, directo a los ajustes.
        if (cercanosPedido == 0L) Ajustes.sinCercanos = true
        // Un no tan rápido lo dio Android sin preguntar.
        if (SystemClock.elapsedRealtime() - cercanosPedido <= SIN_PREGUNTAR) darCercanos()
    }

    /** Android ya no pregunta: solo queda darlo en sus ajustes. */
    private fun darCercanos() {
        try {
            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
        } catch (_: ActivityNotFoundException) {
            // Sin esa pantalla no hay dónde darlo.
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        if (requestCode == PEDIDO_CERCANOS) {
            // Vacío, algo lo interrumpió: no contestó nadie.
            if (grantResults.isNotEmpty()) trasCercanos()
            return
        }
        val accion = pendiente
        pendiente = null
        if (requestCode == PEDIDO_AVISOS) {
            accion?.invoke()
            return
        }
        val concedido = when (requestCode) {
            PEDIDO_RED -> !faltaRed()
            // Sin notificaciones se puede hablar igual; sin micrófono, no.
            else -> !falta(Manifest.permission.RECORD_AUDIO)
        }
        if (concedido) {
            Enlace.aviso = null
            accion?.invoke()
        } else {
            Enlace.aviso = when (requestCode) {
                PEDIDO_RED -> Aviso.PERMISO_RED
                PEDIDO_COPIAR -> Aviso.PERMISO_COPIAR
                else -> Aviso.PERMISO_MICROFONO
            }
        }
    }

    private companion object {
        /** Cuál de las pantallas está a la vista. Un número: guardarla a ella la retendría en memoria. */
        val duena = Duena()

        const val RED_LOCAL = "android.permission.ACCESS_LOCAL_NETWORK"
        const val PEDIDO_RED = 1
        const val PEDIDO_MICROFONO = 2
        const val PEDIDO_AVISOS = 3
        const val PEDIDO_COPIAR = 4
        const val PEDIDO_FUENTE = 5
        const val PEDIDO_CERCANOS = 6
        const val PEDIDO_ENVIAR = 7
        const val PEDIDO_CAMARA = 8

        /** En el estado guardado. */
        const val EN_CAMARA = "enCamara"

        /** Nadie alcanza a leer la pregunta y contestarla en menos. */
        const val SIN_PREGUNTAR = 500L

        val PERMISOS = setOf(Aviso.PERMISO_RED, Aviso.PERMISO_MICROFONO, Aviso.PERMISO_COPIAR)

        /** Cuándo se cuenta lo que pasa con el envío: en las demás manda otra cosa. */
        val CON_VOZ = setOf(Cara.LISTO, Cara.SILENCIO, Cara.HABLANDO)

        /** Cuándo se había perdido la PC. */
        val SIN_ELLA = setOf(Cara.PERDIDA, Cara.SE_APAGO, Cara.NO_ENCUENTRO, Cara.PC_CERRADA)

        /** Cuándo se puede pedir el sonido de la PC, o enviarle el de aquí. */
        val CON_SONIDO = setOf(Cara.LISTO, Cara.SILENCIO, Cara.HABLANDO, Cara.MUDO, Cara.PRUEBA, Cara.OTRA_APP, Cara.LLAMADA)

        val AURICULARES = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
            AudioDeviceInfo.TYPE_HEARING_AID,
        )

        /** La letra de lo que dice bajo cada botón. */
        const val LETRA_ROTULO = 12.5f

        const val CUADRO = 33L
        const val LENTO = 250L

        /** Lo que queda, al notarse la pérdida, antes de apagar el micrófono. */
        const val GRACIA = 28

        /** Lo que se ve el motivo antes de irse solo. */
        const val DICHO = 8_000L

        const val GRIS = 0xFF8A8A8A.toInt()
        const val BUENA = 0xFF3DDC84.toInt()
        const val MEDIA = 0xFFFFC83D.toInt()
        const val MALA = 0xFFFF5252.toInt()
        const val NADA = 0xFF6B6B6B.toInt()
    }
}
