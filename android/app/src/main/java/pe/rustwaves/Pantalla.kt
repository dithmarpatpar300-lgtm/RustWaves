package pe.rustwaves

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.RenderEffect
import android.graphics.Shader
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextUtils
import android.text.style.ForegroundColorSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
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

/** En qué situación está el celular. */
private enum class Cara {
    SIN_EMPAREJAR, EMPAREJANDO, LISTO, BUSCANDO, NO_ENCUENTRO, SILENCIO, HABLANDO, MUDO, PRUEBA,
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
    private lateinit var titulo: TextView
    private lateinit var detalle: TextView
    private lateinit var quien: TextView
    private lateinit var nodo: ImageView
    private lateinit var mic: ImageView
    private lateinit var pildora: TextView
    private lateinit var pista: TextView
    private lateinit var pie: FrameLayout
    private var modos: Segmento? = null
    private var hoja: Hoja? = null
    private var atras: Any? = null

    private val reloj = Handler(Looper.getMainLooper())
    private var foto: Foto? = null
    private var mirado = 0L
    private var ultimoCuadro = 0L

    /** Desde cuándo se perdió la señal; 0 si no se ha perdido. */
    private var perdida = 0L

    /** Mientras algo se mueve, 30 cuadros por segundo; quieto, 4 miradas. */
    private val latido = object : Runnable {
        override fun run() {
            val ahora = SystemClock.elapsedRealtime()
            if (ahora - mirado >= LENTO) mirar(ahora)
            val moviendo = pulso.animando && hoja == null
            if (moviendo) {
                pulso.avanzar(minOf(0.1f, (ahora - ultimoCuadro) / 1000f))
                luz.invalidate()
                vinculo.invalidate()
                nodo.imageTintList = ColorStateList.valueOf(if (llega()) VOZ else GRIS)
            }
            ultimoCuadro = ahora
            reloj.postDelayed(this, if (moviendo) CUADRO else LENTO)
        }
    }

    /** La voz ya llegó arriba: lo más viejo de la onda suena. */
    private fun llega() = pulso.vivo && (0 until 5).sumOf { pulso.pico(it).toDouble() } > 0.3

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Ajustes.abrir(this)
        armar()
    }

    override fun onStart() {
        super.onStart()
        Enlace.visible = true
        // El permiso pudo darse en Ajustes mientras tanto; si aún falta, se vuelve a pedir.
        if (Enlace.aviso == Aviso.PERMISO_RED || Enlace.aviso == Aviso.PERMISO_MICROFONO) Enlace.aviso = null
        Enlace.pc = Boveda(this).leer()?.pc
        if (Enlace.pc != null) conRed { Enlace.conectar(this) }
        pantallaEncendida()
        foto = null
        refrescar()
    }

    override fun onStop() {
        reloj.removeCallbacks(latido)
        // Salir de la app (atrás, inicio) no la destruye: hay que despedirse aquí.
        if (!isChangingConfigurations) {
            Enlace.visible = false
            if (!Enlace.hablando) Enlace.cerrar()
        }
        super.onStop()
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
        val llamada = Enlace.hayLlamada(this)
        val hablando = Enlace.hablando
        if (!hablando) Enlace.contar(if (llamada) Nativo.MIC_LLAMADA else Nativo.MIC_APAGADO)
        val pc = Enlace.mirarPc()
        val modo = (pc and 15).toInt()
        when (estado) {
            Nativo.PERDIDA -> if (perdida == 0L) perdida = ahora
            Nativo.CONECTADO, Nativo.PC_CERRADA, Nativo.REEMPLAZADO, Nativo.OLVIDADO -> perdida = 0
        }
        val cara = when {
            Enlace.ocupado -> Cara.EMPAREJANDO
            Enlace.pc == null -> Cara.SIN_EMPAREJAR
            llamada -> Cara.LLAMADA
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
        if (hablando) Enlace.recien = false
        val segundos = if (cara == Cara.PERDIDA) maxOf(0, GRACIA - ((ahora - perdida) / 1000).toInt()) else 0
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
        )
        hoja?.mirar()
        if (nueva == foto) return
        foto = nueva
        pintar(nueva)
    }

    private fun pintar(f: Foto) {
        val (nombre, nota) = textos(f)
        titulo.text = nombre
        // Durante la llamada manda el texto de la llamada; el aviso se ve al terminar.
        val aviso = f.aviso?.takeUnless { f.cara == Cara.LLAMADA && it == Aviso.LLAMADA }
        val punto = when (f.cara) {
            Cara.PERDIDA, Cara.SE_APAGO -> MALA
            else -> when {
                !f.enlazado -> NADA
                f.senal == 1 -> MALA
                f.senal == 2 -> MEDIA
                else -> BUENA
            }
        }
        val linea = SpannableStringBuilder("●  ")
        linea.setSpan(ForegroundColorSpan(punto), 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        linea.append(aviso?.let { texto(it) } ?: nota)
        detalle.text = linea

        pulso.vivo = f.cara == Cara.HABLANDO || f.cara == Cara.PRUEBA
        pulso.desde = when (f.cara) {
            Cara.MUDO, Cara.PC_CERRADA -> Desde.PC
            Cara.PERDIDA, Cara.SE_APAGO -> Desde.AMBOS
            else -> Desde.CELULAR
        }
        vinculo.enlazado = f.enlazado
        vinculo.encendido = f.hablando
        luz.invalidate()
        vinculo.invalidate()

        quien.text = if (f.apps) tx("Tus apps", "Your apps") else tx("Altavoces", "Speakers")
        nodo.setImageResource(if (f.apps) R.drawable.ic_apps else R.drawable.ic_altavoz)
        nodo.imageTintList = ColorStateList.valueOf(if (llega()) VOZ else GRIS)
        pintarBoton(f)
        pintarModos(f)
        ajustes.contentDescription = tx("Ajustes", "Settings")
    }

    private fun textos(f: Foto): Pair<String, String> = when (f.cara) {
        Cara.SIN_EMPAREJAR -> tx("Sin emparejar", "Not paired") to
            tx("Lee el código que muestra la PC.", "Scan the code shown on the PC.")
        Cara.EMPAREJANDO -> tx("Emparejando…", "Pairing…") to ""
        Cara.LISTO -> tx("Emparejado", "Paired") to tocar(f)
        Cara.SILENCIO -> tx("Conectado", "Connected") to tocar(f)
        Cara.BUSCANDO -> tx("Buscando la PC", "Looking for PC") to
            tx("La PC debe estar en la misma red.", "The PC must be on the same network.")
        Cara.NO_ENCUENTRO -> tx("No encuentro la PC", "PC not found") to
            tx("Ábrela, o empareja de nuevo si cambió su dirección.", "Open it, or pair again if its address changed.")
        Cara.HABLANDO -> {
            val donde = if (f.apps) tx("Llega a tus apps", "Reaching your apps") else tx("Suena en la PC", "Playing on the PC")
            donde to tx("Puedes apagar la pantalla.", "You can turn the screen off.")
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
        Cara.SE_APAGO -> tx("Sin señal", "No signal") to
            tx("Micrófono apagado. Reintentando.", "Mic off. Retrying.")
        Cara.PC_CERRADA -> tx("La PC se cerró", "PC closed") to
            tx("Micrófono apagado. Vuelve al abrirla.", "Mic off. Back when it opens.")
        Cara.LLAMADA -> tx("Hay una llamada", "On a call") to
            tx("Cuando termine, toca el micrófono.", "When it ends, tap the microphone.")
        Cara.OTRA_APP -> tx("Otra app usa el micrófono", "Another app has the mic") to
            tx("Vuelve solo cuando lo suelte.", "Comes back when it lets go.")
        Cara.REEMPLAZADO -> tx("Otro celular tomó el lugar", "Another phone took over") to
            tx("La PC escucha a uno a la vez.", "The PC listens to one at a time.")
        Cara.OLVIDADO -> tx("La PC ya no te reconoce", "The PC forgot you") to
            tx("Empareja de nuevo.", "Pair again.")
        Cara.SIN_CONECTAR -> tx("Sin conexión", "Not connected") to ""
    }

    private fun tocar(f: Foto) = if (f.faltaMicrofono) {
        tx("Al tocar el micrófono, permite usarlo.", "Tap the microphone and allow it.")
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
    }

    private fun pintarBoton(f: Foto) {
        val leer = f.cara == Cara.SIN_EMPAREJAR || f.cara == Cara.OLVIDADO
        val conectar = f.cara == Cara.REEMPLAZADO || f.cara == Cara.SIN_CONECTAR
        enlace.visibility = if (leer || conectar) View.GONE else View.VISIBLE
        sinPar.visibility = if (leer || conectar) View.VISIBLE else View.GONE
        hueco.visibility = if (leer) View.VISIBLE else View.GONE
        pildora.text = if (leer) tx("Leer código QR", "Scan QR code") else tx("Conectar de nuevo", "Reconnect")
        pildora.setOnClickListener {
            Enlace.aviso = null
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
        pista.text = accion
    }

    /** Los perfiles de la voz, al pie. Sin conexión se ven apagados. */
    private fun pintarModos(f: Foto) {
        pie.visibility = if (Enlace.pc == null) View.INVISIBLE else View.VISIBLE
        val nombres = listOf(tx("Llamada", "Call"), tx("Grabación", "Recording"), tx("Mi ajuste", "Custom"))
        var segmento = modos
        if (segmento == null || segmento.tag != f.ingles) {
            segmento = Segmento(this, nombres, f.perfil) {
                Enlace.pedir(Voz.PERFIL, Ajustes.voz.copy(perfil = it))
            }
            segmento.tag = f.ingles
            pie.removeAllViews()
            pie.addView(segmento, MATCH_PARENT, WRAP_CONTENT)
            modos = segmento
        }
        segmento.fijar(f.perfil)
        segmento.isEnabled = f.enlazado
        segmento.alpha = if (f.enlazado) 1f else 0.38f
    }

    private fun tocarMicrofono() {
        Enlace.aviso = null
        if (Enlace.hablando) {
            Microfono.silenciar(this)
        } else {
            conMicrofono { Microfono.hablar(this) }
        }
        // El servicio tarda un instante en arrancar o parar.
        reloj.postDelayed({ if (Enlace.visible) refrescar() }, 80)
    }

    // --- La hoja de ajustes. ---

    private fun abrirHoja() {
        if (hoja != null) return
        val nueva = Hoja(this, this)
        nueva.setPadding(columna.paddingLeft, columna.paddingTop, columna.paddingRight, columna.paddingBottom)
        hoja = nueva
        if (Build.VERSION.SDK_INT >= 31) {
            val radio = dp(28f)
            fondo.setRenderEffect(RenderEffect.createBlurEffect(radio, radio, Shader.TileMode.CLAMP))
        }
        raiz.addView(nueva, MATCH_PARENT, MATCH_PARENT)
        if (Build.VERSION.SDK_INT >= 33) {
            val volver = OnBackInvokedCallback { cerrarHoja() }
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, volver)
            atras = volver
        }
    }

    override fun cerrarHoja() {
        val abierta = hoja ?: return
        hoja = null
        raiz.removeView(abierta)
        if (Build.VERSION.SDK_INT >= 31) fondo.setRenderEffect(null)
        if (Build.VERSION.SDK_INT >= 33) {
            (atras as OnBackInvokedCallback?)?.let { onBackInvokedDispatcher.unregisterOnBackInvokedCallback(it) }
        }
        refrescar()
    }

    // Hasta Android 12; desde el 13 el sistema usa el aviso de arriba.
    @Deprecated("Deprecated in Java")
    @SuppressLint("GestureBackNavigation")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (hoja != null) cerrarHoja() else super.onBackPressed()
    }

    override fun olvidar() {
        Microfono.silenciar(this)
        Enlace.olvidar(this)
        Enlace.aviso = null
        cerrarHoja()
    }

    override fun otraPc() {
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

    private fun pantallaEncendida() {
        if (Ajustes.pantalla) {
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

        val marca = texto(15f, grueso = true).apply {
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
        val arriba = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(marca, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(ajustes, dp(48), dp(48))
        }

        titulo = texto(26f, grueso = true).apply {
            gravity = Gravity.CENTER
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        detalle = texto(13f, SUAVE).apply {
            gravity = Gravity.CENTER
            minLines = 1
            maxLines = 3
        }
        val encabezado = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            minimumHeight = dp(56)
            addView(titulo, MATCH_PARENT, WRAP_CONTENT)
            addView(detalle, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })
        }

        quien = texto(12f, SUAVE).apply { gravity = Gravity.CENTER }
        nodo = ImageView(this).apply { scaleType = ImageView.ScaleType.CENTER }
        mic = ImageView(this).apply {
            setImageResource(R.drawable.ic_mic)
            scaleType = ImageView.ScaleType.FIT_CENTER
            setPadding(dp(36), dp(36), dp(36), dp(36))
            setOnClickListener { tocarMicrofono() }
        }
        pista = texto(12.5f, SUAVE).apply { gravity = Gravity.CENTER }
        enlace = FrameLayout(this).apply {
            addView(vinculo, MATCH_PARENT, MATCH_PARENT)
            addView(quien, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP))
            addView(nodo, FrameLayout.LayoutParams(dp(72), dp(72), Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = dp(24) })
            addView(mic, FrameLayout.LayoutParams(dp(112), dp(112), Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(32) })
            addView(pista, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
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
        pildora = texto(15f, 0xFF000000.toInt(), grueso = true).apply {
            gravity = Gravity.CENTER
            background = fondo(VOZ, 28f)
            setPadding(dp(28), 0, dp(28), 0)
        }
        // La caja se dibuja a la mitad y se agranda: así el icono crece con ella.
        sinPar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            addView(hueco, LinearLayout.LayoutParams(dp(56), dp(56)).apply { bottomMargin = dp(52) })
            addView(pildora, LinearLayout.LayoutParams(WRAP_CONTENT, dp(56)))
        }
        // Ningún toque vale con otra app dibujada encima.
        mic.filterTouchesWhenObscured = true
        pildora.filterTouchesWhenObscured = true

        pie = FrameLayout(this)
        val medio = FrameLayout(this).apply {
            addView(enlace, MATCH_PARENT, MATCH_PARENT)
            addView(sinPar, MATCH_PARENT, MATCH_PARENT)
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
        val dentro = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(20), 0, dp(20))
            addView(arriba, margenes(WRAP_CONTENT))
            addView(encabezado, margenes(WRAP_CONTENT, dp(16)))
            addView(medio, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { topMargin = dp(16) })
            addView(pie, margenes(dp(44), dp(16)))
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
            margenes
        }
        setContentView(raiz)
    }

    private fun circulo(color: Int) = GradientDrawable().apply {
        shape = GradientDrawable.OVAL
        setColor(color)
    }

    private fun leerQr() {
        val opciones = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(this, opciones).startScan()
            .addOnSuccessListener { codigo -> codigo.rawValue?.let { Enlace.emparejar(this, it) } }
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

    private fun conMicrofono(accion: () -> Unit) {
        val faltan = buildList {
            if (falta(Manifest.permission.RECORD_AUDIO)) add(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 33 && falta(Manifest.permission.POST_NOTIFICATIONS)) {
                add(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        if (faltan.isEmpty()) return accion()
        pendiente = accion
        requestPermissions(faltan.toTypedArray(), PEDIDO_MICROFONO)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        val accion = pendiente
        pendiente = null
        val concedido = when (requestCode) {
            PEDIDO_RED -> !faltaRed()
            // Sin notificaciones se puede hablar igual; sin micrófono, no.
            else -> !falta(Manifest.permission.RECORD_AUDIO)
        }
        if (concedido) {
            Enlace.aviso = null
            accion?.invoke()
        } else {
            Enlace.aviso = if (requestCode == PEDIDO_RED) Aviso.PERMISO_RED else Aviso.PERMISO_MICROFONO
        }
    }

    private companion object {
        const val RED_LOCAL = "android.permission.ACCESS_LOCAL_NETWORK"
        const val PEDIDO_RED = 1
        const val PEDIDO_MICROFONO = 2
        const val CUADRO = 33L
        const val LENTO = 250L

        /** Lo que queda, al notarse la pérdida, antes de apagar el micrófono. */
        const val GRACIA = 28

        const val GRIS = 0xFF8A8A8A.toInt()
        const val BUENA = 0xFF3DDC84.toInt()
        const val MEDIA = 0xFFFFC83D.toInt()
        const val MALA = 0xFFFF5252.toInt()
        const val NADA = 0xFF6B6B6B.toInt()
    }
}
