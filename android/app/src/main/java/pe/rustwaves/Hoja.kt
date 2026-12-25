package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Paint
import android.media.AudioManager
import android.os.Build
import android.os.SystemClock
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Space

/**
 * La hoja de ajustes, encima de la pantalla. Lo de la voz se comparte con la
 * PC; sin conexión se ve apagado.
 */
@SuppressLint("ViewConstructor")
class Hoja(context: Context, private val acciones: Acciones, private var pestana: Int = 0) : FrameLayout(context) {
    interface Acciones {
        fun cerrarHoja()
        fun actualizaciones()
        fun olvidar()
        fun otraPc()
        fun cambioIdioma()
        fun cambioAjustes()
    }

    private val caja = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(context.dp(12), 0, context.dp(12), context.dp(12))
    }
    /** Lo que va bajo las pestañas: se rehace solo, sin cortar su deslizamiento. */
    private val cuerpo = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }

    /** Cuándo se preguntó por olvidar; 0 si no se está preguntando. */
    private var pregunta = 0L
    private var armada: Any? = null
    private var tocada = 0L
    private val barras = mutableListOf<Deslizante>()

    init {
        // Tocar fuera cierra.
        setOnClickListener { acciones.cerrarHoja() }
        val hoja = ScrollView(context).apply {
            // Sin desenfoque detrás (Android 10 y 11) la hoja es más opaca.
            background = context.fondo(if (Build.VERSION.SDK_INT >= 31) 0xE0121213.toInt() else 0xF5121213.toInt(), 32f, RAYA)
            clipToOutline = true
            isClickable = true
            isFillViewport = true
            addView(caja, MATCH_PARENT, WRAP_CONTENT)
        }
        addView(hoja, LayoutParams(MATCH_PARENT, context.dp(ALTO_HOJA), Gravity.BOTTOM).apply {
            setMargins(context.dp(8), context.dp(8), context.dp(8), context.dp(8))
        })
        armar()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        // En pantallas bajas la hoja no se sale: se desplaza por dentro.
        val libre = MeasureSpec.getSize(heightMeasureSpec) - paddingTop - paddingBottom - context.dp(16)
        getChildAt(0).layoutParams.height = minOf(context.dp(ALTO_HOJA), libre)
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        tocada = SystemClock.elapsedRealtime()
        return super.dispatchTouchEvent(event)
    }

    /** Todo lo que cambia lo que se ve aquí. */
    private fun clave() =
        listOf(
            Ajustes.voz,
            Enlace.estado == Nativo.CONECTADO,
            Enlace.pc,
            Ajustes.ingles,
            pestana,
            pregunta != 0L,
            porBluetooth(),
            Actualizar.nueva,
        )

    /** Si la voz entra, o entrará, por un Bluetooth. */
    private fun porBluetooth(): Boolean {
        val enUso = Enlace.enUso
        val clase = if (Enlace.hablando && enUso >= 0) enUso else Enlace.eleccion(context) and 3
        return clase == Nativo.BLUETOOTH
    }

    /** Rearma si algo cambió, sin estorbar a un dedo ni cortar una animación. */
    fun mirar() {
        if (barras.any { it.sujeta } || SystemClock.elapsedRealtime() - tocada < 340) return
        if (clave() != armada) armar()
    }

    private fun armar() {
        caja.removeAllViews()
        val asa = View(context).apply { background = context.fondo(0xFF666666.toInt(), 2f) }
        val toque = FrameLayout(context).apply {
            contentDescription = tx("Cerrar ajustes", "Close settings")
            setOnClickListener { acciones.cerrarHoja() }
            addView(asa, LayoutParams(context.dp(40), context.dp(4), Gravity.CENTER))
        }
        caja.addView(toque, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(24)))
        val nombres = listOf(
            tx("Sonido", "Sound"),
            tx("Filtros", "Filters"),
            tx("Efectos", "Effects"),
            tx("Enlace", "Link"),
            tx("Aspecto", "Look"),
        )
        caja.addView(Segmento(context, nombres, pestana) {
            pestana = it
            pregunta = 0L
            // Ya, mientras la pieza aún se desliza.
            llenar()
        }, MATCH_PARENT, WRAP_CONTENT)
        caja.addView(cuerpo, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        llenar()
    }

    private fun llenar() {
        armada = clave()
        barras.clear()
        cuerpo.removeAllViews()
        // Se enseña lo que de verdad se le hace a la voz.
        val voz = Ajustes.voz.protegida()
        val enlazado = Enlace.estado == Nativo.CONECTADO
        when (pestana) {
            0 -> compartido(enlazado) { b -> sonido(b, voz) }
            1 -> compartido(enlazado) { b -> filtros(b, voz) }
            2 -> compartido(enlazado) { b -> efectos(b, voz) }
            3 -> {
                compartido(enlazado, corto = true) { b -> enlace(b, voz) }
                propio { b -> pc(b) }
            }
            else -> {
                propio(acerca()) { b -> aspecto(b) }
                entradaActualizar()
            }
        }
    }

    /** Al pie de «Aspecto», con un punto si hay una versión nueva. */
    private fun entradaActualizar() {
        val nueva = Actualizar.nueva
        val fila = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = context.dp(52)
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            setPadding(context.dp(16), context.dp(8), context.dp(16), context.dp(8))
            filterTouchesWhenObscured = true
            setOnClickListener { acciones.actualizaciones() }
        }
        if (nueva.isNotEmpty()) {
            val punto = View(context).apply { background = context.fondo(VOZ, 5f) }
            fila.addView(punto, LinearLayout.LayoutParams(context.dp(10), context.dp(10)).apply { marginEnd = context.dp(12) })
        }
        val textos = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(context.texto(14f, grueso = true).apply { text = tx("Actualizaciones", "Updates") })
            if (nueva.isNotEmpty()) {
                val dicho = tx("Hay una versión nueva: ", "There is a new version: ") + nueva
                addView(context.texto(12f, SUAVE).apply { text = dicho })
            }
        }
        fila.addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        fila.addView(context.texto(18f, SUAVE).apply { text = "›" })
        cuerpo.addView(fila, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(8) })
    }

    // --- Las pestañas. ---

    private fun sonido(b: LinearLayout, voz: Voz) {
        barra(b, tx("Volumen", "Volume"), voz.volumen, { "$it%" }) { Enlace.pedir(Voz.VOLUMEN, Ajustes.voz.copy(volumen = it)) }
        val sinTratar = context.getSystemService(AudioManager::class.java)
            .getProperty(AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED) == "true"
        // Por Bluetooth, «Sin tratar» entrega solo silencio: se usa «Natural».
        val porBluetooth = porBluetooth()
        grupo(
            b,
            tx("Captura del celular", "Phone capture"),
            listOf(tx("Limpia", "Clean"), tx("Natural", "Natural"), tx("Sin tratar", "Raw")),
            if (porBluetooth && voz.captura == Voz.SIN_TRATAR) Voz.NATURAL else voz.captura,
            { it != Voz.SIN_TRATAR || sinTratar && !porBluetooth },
        ) { Enlace.pedir(Voz.CAPTURA, Ajustes.voz.copy(captura = it)) }
        if (porBluetooth) {
            val nota = context.texto(12f, OJO).apply {
                text = tx("«Sin tratar» no funciona con Bluetooth.", "«Raw» doesn't work over Bluetooth.")
                gravity = Gravity.CENTER
            }
            b.addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(10) })
        }
        llave(b, tx("Nivelar la voz", "Level the voice"), voz.nivelar) {
            Enlace.pedir(Voz.NIVELAR, Ajustes.voz.copy(nivelar = it))
        }
        if (voz.cruda) {
            val nota = context.texto(12f, SUAVE).apply {
                text = tx("Protección puesta. Se ajusta en «Filtros».", "Protection is on. Adjust it in «Filters».")
            }
            b.addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(10) })
        }
    }

    private fun filtros(b: LinearLayout, voz: Voz) {
        // Con captura cruda «No» queda apagado.
        val puede = { i: Int -> !voz.cruda || i != 0 }
        val no = tx("No", "Off")
        grupo(b, tx("Corte de graves", "Low cut"), listOf(no, "80", "100", "150"), voz.graves, puede, "Hz") {
            Enlace.pedir(Voz.GRAVES, Ajustes.voz.copy(graves = it))
        }
        grupo(b, tx("Corte de agudos", "High cut"), listOf(no, "8", "12", "16"), voz.agudos, puede, "kHz") {
            Enlace.pedir(Voz.AGUDOS, Ajustes.voz.copy(agudos = it))
        }
        val minimo = if (voz.cruda) " · ${tx("mínimo", "min")} ${Voz.RUIDO_MINIMO}%" else ""
        val escrito = { v: Int -> if (v == 0) "0" else "$v%$minimo" }
        barra(b, tx("Ruido de fondo", "Background noise"), voz.ruido, escrito, if (voz.cruda) Voz.RUIDO_MINIMO else 0) {
            Enlace.pedir(Voz.RUIDO, Ajustes.voz.copy(ruido = it))
        }
        val nota = if (voz.cruda) {
            tx("apaga el pitido", "stops howling")
        } else {
            tx("lo hace el celular", "done by the phone")
        }
        val suyo = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
        val cual = if (voz.cruda) voz.acople else -1
        grupo(suyo, tx("Anti-acople", "Anti-howl"), listOf(tx("Suave", "Gentle"), tx("Firme", "Firm")), cual, lado = nota) {
            Enlace.pedir(Voz.ACOPLE, Ajustes.voz.copy(acople = it))
        }
        if (!voz.cruda) {
            suyo.alpha = 0.4f
            apagar(suyo)
        }
        raya(b)
        b.addView(suyo, MATCH_PARENT, WRAP_CONTENT)
        val siempre = context.texto(12f, SUAVE).apply { text = tx("siempre puesto", "always on") }
        fila(b, tx("Limitador", "Limiter"), siempre)
    }

    private fun efectos(b: LinearLayout, voz: Voz) {
        val nombres = listOf(
            tx("Ninguno", "None"),
            tx("Radio", "Radio"),
            tx("Voz grave", "Deep voice"),
            tx("Voz aguda", "High voice"),
            tx("Eco", "Echo"),
        )
        for ((i, nombre) in nombres.withIndex()) {
            val aro = View(context).apply {
                background = context.fondo(0, 9f).apply {
                    val (ancho, color) = if (voz.efecto == i) 5 to 0xFFF2F2F2.toInt() else 1 to 0xFF666666.toInt()
                    setStroke(context.dp(ancho), color)
                }
                layoutParams = LinearLayout.LayoutParams(context.dp(18), context.dp(18))
            }
            fila(b, nombre, aro).apply {
                isSelected = voz.efecto == i
                setOnClickListener {
                    Enlace.pedir(Voz.EFECTO, Ajustes.voz.copy(efecto = i))
                    llenar()
                }
            }
        }
    }

    private fun enlace(b: LinearLayout, voz: Voz) {
        grupo(b, tx("Calidad", "Quality"), listOf(tx("Ahorro", "Saver"), tx("Normal", "Normal"), tx("Alta", "High")), voz.calidad) {
            Enlace.pedir(Voz.CALIDAD, Ajustes.voz.copy(calidad = it))
        }
        val notas = listOf(
            tx("Menos retraso. Puede cortarse con wifi floja.", "Less delay. May drop on weak Wi-Fi."),
            tx("Equilibra retraso y cortes.", "Balances delay and dropouts."),
            tx("Aguanta la wifi floja, con algo más de retraso.", "Handles weak Wi-Fi, with a bit more delay."),
        )
        val nota = context.texto(12f, SUAVE).apply { text = notas[voz.respuesta.coerceIn(0, 2)] }
        grupo(
            b,
            tx("Respuesta", "Response"),
            listOf(tx("Rápida", "Fast"), tx("Media", "Medium"), tx("Estable", "Stable")),
            voz.respuesta,
        ) {
            Enlace.pedir(Voz.RESPUESTA, Ajustes.voz.copy(respuesta = it))
            nota.text = notas[it]
        }
        b.addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(10) })
    }

    private fun pc(b: LinearLayout) {
        val direccion = Enlace.pc?.substringAfter(' ')?.substringBeforeLast(':')
        if (direccion == null) {
            fila(b, tx("Sin PC emparejada", "No paired PC"), boton(tx("Leer QR", "Scan QR")) { acciones.otraPc() })
            return
        }
        if (pregunta != 0L) {
            val dos = LinearLayout(context).apply {
                addView(boton(tx("Cancelar", "Cancel")) {
                    pregunta = 0L
                    llenar()
                })
                addView(
                    boton(tx("Olvidar", "Forget"), ROJO) {
                        // Un doble toque no olvida sin haber leído la pregunta.
                        if (SystemClock.elapsedRealtime() - pregunta >= 500) acciones.olvidar()
                    },
                    LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(36)).apply { marginStart = context.dp(8) },
                )
            }
            fila(b, tx("¿Olvidar esta PC?", "Forget this PC?"), dos)
        } else {
            val olvidar = boton(tx("Olvidar", "Forget")) {
                pregunta = SystemClock.elapsedRealtime()
                llenar()
            }
            fila(b, tx("PC emparejada", "Paired PC") + "\n" + direccion, olvidar)
        }
        fila(b, tx("Emparejar otra PC", "Pair another PC"), boton(tx("Leer QR", "Scan QR")) { acciones.otraPc() })
    }

    private fun aspecto(b: LinearLayout) {
        llave(b, tx("Luz al hablar", "Glow while talking"), Ajustes.luz) {
            Ajustes.luz = it
            acciones.cambioAjustes()
        }
        llave(b, tx("Bordes que bailan", "Dancing borders"), Ajustes.bordes) {
            Ajustes.bordes = it
            acciones.cambioAjustes()
        }
        llave(b, tx("Pantalla siempre encendida", "Keep screen on"), Ajustes.pantalla) {
            Ajustes.pantalla = it
            acciones.cambioAjustes()
        }
        grupo(
            b,
            tx("Reacción de la onda", "Wave reaction"),
            listOf(tx("Suave", "Soft"), tx("Normal", "Normal"), tx("Viva", "Lively")),
            Ajustes.reaccion,
        ) { Ajustes.reaccion = it }
        val idioma = Segmento(context, listOf("ES", "EN"), if (Ajustes.ingles) 1 else 0) {
            Ajustes.ingles = it == 1
            acciones.cambioIdioma()
        }
        fila(b, tx("Idioma", "Language"), idioma.apply { layoutParams = LinearLayout.LayoutParams(context.dp(112), WRAP_CONTENT) })
    }

    // --- Las piezas. ---

    /** Un bloque con lo que la PC guarda, y al pie que se comparte. */
    private fun compartido(enlazado: Boolean, corto: Boolean = false, llenar: (LinearLayout) -> Unit) {
        val dentro = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
        llenar(dentro)
        if (!enlazado) {
            dentro.alpha = 0.38f
            apagar(dentro)
        }
        val pie = if (enlazado) {
            tx("También cambia en la PC", "Also changes on the PC")
        } else {
            tx("Conéctate para cambiarlos", "Connect to change them")
        }
        bloque(dentro, R.drawable.ic_compartido, pie, corto)
    }

    /** Un bloque con lo que es solo de este celular. */
    private fun propio(final: View? = null, llenar: (LinearLayout) -> Unit) {
        val dentro = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
        llenar(dentro)
        bloque(dentro, R.drawable.ic_celular, tx("Solo en este celular", "Only on this phone"), false, final)
    }

    /** Qué versión es y quién la hizo, con el enlace a su GitHub. */
    private fun acerca(): View = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(0, context.dp(10), 0, context.dp(2))
        val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName
        val linea = context.texto(12f, SUAVE).apply {
            text = "RustWaves $version · " + tx("Licencia MIT", "MIT License")
        }
        addView(linea, WRAP_CONTENT, WRAP_CONTENT)
        val enlace = context.texto(12f).apply {
            text = WEB.removePrefix("https://")
            paintFlags = paintFlags or Paint.UNDERLINE_TEXT_FLAG
            gravity = Gravity.CENTER
            setOnClickListener { context.abrirWeb(WEB) }
        }
        addView(enlace, WRAP_CONTENT, context.dp(32))
    }

    private fun apagar(vista: View) {
        vista.isEnabled = false
        vista.isClickable = false
        if (vista is ViewGroup) for (i in 0 until vista.childCount) apagar(vista.getChildAt(i))
    }

    private fun bloque(dentro: LinearLayout, icono: Int, pie: String, corto: Boolean, final: View? = null) {
        val bloque = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            setPadding(context.dp(16), 0, context.dp(16), 0)
            addView(dentro, MATCH_PARENT, WRAP_CONTENT)
            if (!corto) addView(Space(context), LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
            val alcance = context.texto(12f, SUAVE).apply {
                text = pie
                setCompoundDrawablesRelativeWithIntrinsicBounds(icono, 0, 0, 0)
                compoundDrawablePadding = context.dp(8)
                gravity = Gravity.CENTER_VERTICAL
            }
            addView(
                alcance,
                LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(36)).apply { gravity = Gravity.CENTER_HORIZONTAL },
            )
            if (final != null) {
                addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
                addView(final, MATCH_PARENT, WRAP_CONTENT)
            }
        }
        cuerpo.addView(
            bloque,
            LinearLayout.LayoutParams(MATCH_PARENT, if (corto) WRAP_CONTENT else 0, if (corto) 0f else 1f)
                .apply { topMargin = context.dp(8) },
        )
    }

    private fun raya(bloque: LinearLayout) {
        if (bloque.childCount == 0) return
        bloque.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))
    }

    private fun fila(bloque: LinearLayout, titulo: String, mando: View): LinearLayout {
        raya(bloque)
        val fila = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = context.dp(52)
            val texto = context.texto(14f).apply { text = titulo }
            addView(texto, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(10) })
            addView(mando)
        }
        bloque.addView(fila, MATCH_PARENT, WRAP_CONTENT)
        return fila
    }

    private fun llave(bloque: LinearLayout, titulo: String, puesta: Boolean, alCambiar: (Boolean) -> Unit) {
        val llave = Llave(context, puesta, alCambiar).apply { contentDescription = titulo }
        // Toda la fila la cambia: es un blanco más fácil.
        fila(bloque, titulo, llave).setOnClickListener { llave.performClick() }
    }

    private fun barra(
        bloque: LinearLayout,
        titulo: String,
        valor: Int,
        escrito: (Int) -> String,
        minimo: Int = 0,
        alCambiar: (Int) -> Unit,
    ) {
        raya(bloque)
        val cifra = context.texto(12f, SUAVE).apply {
            text = escrito(valor)
            gravity = Gravity.END
        }
        val arriba = LinearLayout(context).apply {
            addView(context.texto(14f).apply { text = titulo })
            addView(cifra, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        }
        bloque.addView(arriba, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(10) })
        val mando = Deslizante(context, valor, minimo) {
            cifra.text = escrito(it)
            alCambiar(it)
        }
        mando.contentDescription = titulo
        barras.add(mando)
        bloque.addView(
            mando,
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                topMargin = context.dp(2)
                bottomMargin = context.dp(6)
            },
        )
    }

    private fun grupo(
        bloque: LinearLayout,
        titulo: String,
        opciones: List<String>,
        elegida: Int,
        permitida: (Int) -> Boolean = { true },
        lado: String = "",
        alElegir: (Int) -> Unit,
    ) {
        raya(bloque)
        val arriba = LinearLayout(context).apply {
            addView(context.texto(14f).apply { text = titulo })
            val derecha = context.texto(12f, SUAVE).apply {
                text = lado
                gravity = Gravity.END
            }
            addView(derecha, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        }
        bloque.addView(arriba, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(10) })
        bloque.addView(
            Segmento(context, opciones, elegida, permitida, alElegir),
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                topMargin = context.dp(6)
                bottomMargin = context.dp(10)
            },
        )
    }

    private fun boton(texto: String, color: Int = 0x14FFFFFF, accion: () -> Unit) =
        context.texto(13f, grueso = true).apply {
            text = texto
            gravity = Gravity.CENTER
            background = context.fondo(color, 18f, RAYA)
            minWidth = context.dp(48)
            setPadding(context.dp(16), 0, context.dp(16), 0)
            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(36))
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            setOnClickListener { accion() }
        }

    private companion object {
        const val WEB = "https://github.com/dithmarpatpar300-lgtm"
        const val ROJO = 0xFFB3261E.toInt()
    }
}
