package pe.rustwaves

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.util.Locale

/**
 * «Actualizaciones»: qué versión hay, lo que trae y la búsqueda de cada día.
 * Se entra desde «Aspecto» y la flecha vuelve allí.
 */
@SuppressLint("ViewConstructor")
class HojaActualizar(context: Context, private val volver: () -> Unit, private val cerrar: () -> Unit) :
    FrameLayout(context) {
    private val caja = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(context.dp(12), 0, context.dp(12), context.dp(12))
    }
    private var armada: List<Any?>? = null
    /** Lo que va de la descarga, mientras está a la vista. */
    private var avance: TextView? = null
    private val propia = context.packageManager.getPackageInfo(context.packageName, 0).versionName!!

    init {
        // Tocar fuera cierra.
        setOnClickListener { cerrar() }
        val hoja = ScrollView(context).apply {
            background = context.fondo(if (Build.VERSION.SDK_INT >= 31) 0xE0121213.toInt() else 0xF5121213.toInt(), 32f, RAYA)
            clipToOutline = true
            isClickable = true
            isFillViewport = true
            addView(caja, MATCH_PARENT, WRAP_CONTENT)
        }
        addView(hoja, LayoutParams(MATCH_PARENT, context.dp(ALTO_HOJA), Gravity.BOTTOM).apply {
            setMargins(context.dp(8), context.dp(8), context.dp(8), context.dp(8))
        })
        // Si Android se calló al confirmar, no se queda esperando.
        if (Actualizar.paso == "instalando") Actualizar.soltar(context)
        // Se sabe de una nueva pero no cuál es: se busca.
        if (Actualizar.nueva.isNotEmpty() && Actualizar.oferta == null && !Actualizar.buscando) Actualizar.buscar(context)
        armar()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val libre = MeasureSpec.getSize(heightMeasureSpec) - paddingTop - paddingBottom - context.dp(16)
        getChildAt(0).layoutParams.height = minOf(context.dp(ALTO_HOJA), libre)
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }

    private fun clave() = listOf(
        Actualizar.buscando,
        Actualizar.aviso,
        Actualizar.oferta?.version,
        Actualizar.oferta?.omitida,
        Actualizar.sola,
        Actualizar.ultima,
        Enlace.estado == Nativo.CONECTADO,
        Enlace.versionPc,
        Actualizar.paso,
        Enlace.hablando || Enlace.oyendo,
        context.packageManager.canRequestPackageInstalls(),
    )

    fun mirar() {
        // Lo bajado cambia en su sitio: rehacer la hoja perdería los toques.
        if (clave() != armada) armar() else avanzar()
    }

    private fun avanzar() {
        val cuanto = avance ?: return
        val ocupa = Actualizar.oferta?.ocupa ?: return
        cuanto.text = "${enMegas(Actualizar.bajado)} " + tx("de", "of") + " ${enMegas(ocupa)} MB"
    }

    private fun armar() {
        armada = clave()
        avance = null
        caja.removeAllViews()
        val asa = View(context).apply { background = context.fondo(0xFF666666.toInt(), 2f) }
        val toque = FrameLayout(context).apply {
            contentDescription = tx("Cerrar ajustes", "Close settings")
            setOnClickListener { cerrar() }
            addView(asa, LayoutParams(context.dp(40), context.dp(4), Gravity.CENTER))
        }
        caja.addView(toque, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(24)))
        val titulo = context.texto(16f, grueso = true).apply {
            text = tx("Actualizaciones", "Updates")
            setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_atras, 0, 0, 0)
            compoundDrawablePadding = context.dp(8)
            gravity = Gravity.CENTER_VERTICAL
            setPadding(context.dp(6), 0, context.dp(12), 0)
            contentDescription = tx("Volver", "Back")
            setOnClickListener { volver() }
        }
        caja.addView(titulo, LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(40)))

        val estado = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            setPadding(context.dp(16), context.dp(14), context.dp(16), context.dp(14))
        }
        caja.addView(estado, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        val oferta = Actualizar.oferta
        when {
            oferta != null && Actualizar.paso in listOf("bajando", "bajada", "instalando") -> enMarcha(estado, oferta)
            Actualizar.paso == "no_llego" -> noSePudo(estado, tx("La descarga no llegó bien. Sigue la $propia, sin cambios.", "The download did not arrive well. $propia stays, unchanged."))
            Actualizar.paso == "no_instalo" -> noSePudo(
                estado,
                tx("Sigue la $propia, sin cambios.", "$propia stays, unchanged."),
                tx(
                    "Si Android la bloqueó, reintenta y elige «Más detalles» → «Instalar de todas formas».",
                    "If Android blocked it, try again and choose “More details” → “Install anyway”.",
                ),
            )
            Actualizar.buscando -> {
                sello(estado, R.drawable.ic_lupa, BLANCO)
                titular(estado, tx("Buscando…", "Checking…"))
                nota(estado, tx("Se lee un archivo de GitHub. No se manda nada tuyo.", "One file is read from GitHub. Nothing of yours is sent."))
                boton(tx("Cancelar", "Cancel")) { Actualizar.cancelar() }
            }
            Actualizar.aviso == "sin_red" -> fallo(estado, tx("No se pudo buscar", "Could not check"))
            Actualizar.aviso == "no_valida" -> fallo(estado, tx("No se pudo comprobar", "Could not verify"))
            Actualizar.aviso == "pagina" -> {
                sello(estado, R.drawable.ic_web, VOZ)
                titular(estado, tx("Hay una versión nueva", "There is a new version"))
                nota(estado, tx("Ábrela en la página.", "Open it on the page."))
                boton(tx("Abrir la página", "Open the page"), principal = true) { context.abrirWeb(PAGINA) }
            }
            oferta != null -> ofrecer(estado, oferta)
            Actualizar.aviso == "al_dia" -> {
                sello(estado, R.drawable.ic_bien, BUENA)
                titular(estado, tx("Tienes la última versión", "You have the latest version"))
                versiones(estado)
                buscar()
            }
            else -> {
                sello(estado, R.drawable.ic_lupa, BLANCO)
                titular(estado, "RustWaves $propia")
                diaria(estado)
                buscar()
            }
        }
    }

    private fun fallo(estado: LinearLayout, que: String) {
        sello(estado, R.drawable.ic_alerta, OJO)
        titular(estado, que)
        diaria(estado)
        buscar()
    }

    private fun buscar() = boton(tx("Buscar actualizaciones", "Check for updates")) { Actualizar.buscar(context) }

    private fun ofrecer(estado: LinearLayout, oferta: Actualizar.Oferta) {
        // Sin la app entre los archivos publicados, solo queda la página.
        if (oferta.ocupa == 0L) return porLaPagina(estado, oferta)
        // Actualizar cierra la app: no se ofrece con el sonido en marcha.
        if (Enlace.hablando || Enlace.oyendo) return primeroApagar(estado, oferta)
        if (Actualizar.paso == "permiso" && !context.packageManager.canRequestPackageInstalls()) return pedirPermiso(estado)
        sello(estado, R.drawable.ic_bajar, VOZ)
        titular(estado, "RustWaves ${oferta.version}")
        nota(estado, "${enMegas(oferta.ocupa)} MB · " + tx("comprobada con nuestra firma", "verified with our signature"))
        for (linea in oferta.notas) {
            val texto = context.texto(13f).apply { text = "•  $linea" }
            estado.addView(texto, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(10) })
        }
        boton(tx("Actualizar", "Update"), principal = true) {
            Actualizar.actualizar(context)
            armar()
        }
        if (Actualizar.paso == "cancelada") {
            boton(tx("Mejor desde la página", "Use the page instead"), plano = true) { context.abrirWeb(PAGINA) }
        }
        if (!oferta.omitida) {
            boton(tx("Omitir esta versión", "Skip this version"), plano = true) {
                Actualizar.omitir(context)
                armar()
            }
        }
    }

    private fun porLaPagina(estado: LinearLayout, oferta: Actualizar.Oferta) {
        sello(estado, R.drawable.ic_web, VOZ)
        titular(estado, "RustWaves ${oferta.version}")
        boton(tx("Abrir la página", "Open the page"), principal = true) { context.abrirWeb(PAGINA) }
    }

    private fun primeroApagar(estado: LinearLayout, oferta: Actualizar.Oferta) {
        sello(estado, R.drawable.ic_mic, OJO)
        titular(estado, "RustWaves ${oferta.version}")
        nota(estado, tx("Apaga el micrófono y deja de escuchar la PC para actualizar.", "Turn off the microphone and stop listening to the PC to update."))
        boton(tx("Apagar y actualizar", "Turn off and update"), principal = true) {
            Microfono.silenciar(context)
            Parlante.callar(context)
            Actualizar.actualizar(context)
            armar()
        }
        boton(tx("Después", "Later"), plano = true) { volver() }
    }

    private fun pedirPermiso(estado: LinearLayout) {
        sello(estado, R.drawable.ic_alerta, OJO)
        titular(estado, tx("Falta un permiso", "A permission is missing"))
        nota(
            estado,
            tx(
                "Android pide permitir que RustWaves instale su propia actualización. Puedes quitarlo cuando quieras.",
                "Android asks you to allow RustWaves to install its own update. You can remove it whenever you like.",
            ),
        )
        boton(tx("Abrir el permiso", "Open the permission"), principal = true) {
            val suyo = Uri.parse("package:" + context.packageName)
            try {
                context.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, suyo))
            } catch (_: ActivityNotFoundException) {
                context.abrirWeb(PAGINA)
            }
        }
        boton(tx("Mejor desde la página", "Use the page instead"), plano = true) { context.abrirWeb(PAGINA) }
    }

    private fun enMarcha(estado: LinearLayout, oferta: Actualizar.Oferta) {
        sello(estado, R.drawable.ic_bajar, VOZ)
        if (Actualizar.paso != "bajando") {
            titular(estado, tx("Lista para instalar", "Ready to install"))
            nota(estado, tx("RustWaves se cerrará un momento.", "RustWaves will close for a moment."))
            // Si el diálogo de Android no llegó a verse, hay que poder salir.
            boton(tx("Reintentar", "Try again")) {
                Actualizar.soltar(context)
                armar()
            }
            return
        }
        titular(estado, tx("Descargando la ${oferta.version}", "Downloading ${oferta.version}"))
        avance = nota(estado, "")
        estado.addView(
            BarraHilos(context, oferta.ocupa),
            LinearLayout.LayoutParams(MATCH_PARENT, context.dp(48)).apply { topMargin = context.dp(10) },
        )
        avanzar()
        boton(tx("Cancelar", "Cancel")) {
            Actualizar.soltar(context)
            armar()
        }
    }

    private fun noSePudo(estado: LinearLayout, que: String, salida: String? = null) {
        sello(estado, R.drawable.ic_alerta, OJO)
        titular(estado, tx("No se pudo actualizar", "Could not update"))
        nota(estado, que)
        salida?.let { nota(estado, it, arriba = 14) }
        boton(tx("Reintentar", "Try again"), principal = true) {
            val noLlego = Actualizar.paso == "no_llego"
            Actualizar.soltar(context)
            // Si no llegó, puede que ya haya otra; con sonido, primero se apaga.
            if (noLlego) {
                Actualizar.buscar(context)
            } else if (!Enlace.hablando && !Enlace.oyendo) {
                Actualizar.actualizar(context)
            }
            armar()
        }
        boton(tx("Abrir la página", "Open the page")) {
            Actualizar.soltar(context)
            context.abrirWeb(PAGINA)
        }
    }

    private fun enMegas(bytes: Long): String =
        String.format(if (Ajustes.ingles) Locale.US else Locale.forLanguageTag("es-ES"), "%.1f", bytes / 1e6)

    /** Las dos versiones; si la PC es más vieja, qué hacer, y si no, la búsqueda. */
    private fun versiones(estado: LinearLayout) {
        val conectado = Enlace.estado == Nativo.CONECTADO
        // Una PC 0.4.0 o anterior nunca dice su versión.
        val suya = if (conectado) Enlace.versionPc else ""
        val callada = conectado && suya.isEmpty() && Enlace.mirarPc() and Nativo.PC_DICHO != 0L
        val vieja = callada || suya.isNotEmpty() && anterior(suya, propia)
        var linea = tx("Celular", "Phone") + " $propia"
        if (suya.isNotEmpty()) linea += " · PC $suya"
        nota(estado, linea)
        if (vieja) {
            val aviso = tx(
                "Actualiza la PC para usar lo nuevo. El micrófono sigue funcionando.",
                "Update the PC to use what is new. The microphone keeps working.",
            )
            nota(estado, aviso, OJO, arriba = 14)
        } else {
            diaria(estado)
        }
    }

    private fun diaria(estado: LinearLayout) {
        nota(estado, tx("Última búsqueda: ", "Last check: ") + Actualizar.cuandoFue())
        val raya = View(context).apply { setBackgroundColor(RAYA) }
        estado.addView(raya, LinearLayout.LayoutParams(MATCH_PARENT, context.dp(1)).apply { topMargin = context.dp(18) })
        val titulo = tx("Buscar una vez al día", "Check once a day")
        val llave = Llave(context, Actualizar.sola) { Actualizar.automatica(context, it) }
        llave.contentDescription = titulo
        val fila = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = context.dp(52)
            addView(context.texto(14f).apply { text = titulo }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(llave)
            setOnClickListener { llave.performClick() }
        }
        estado.addView(fila, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun sello(estado: LinearLayout, icono: Int, color: Int) {
        val sello = ImageView(context).apply {
            setImageResource(icono)
            imageTintList = ColorStateList.valueOf(color)
            scaleType = ImageView.ScaleType.CENTER
            val borde = if (color == BLANCO) 0x29FFFFFF else color and 0x00FFFFFF or 0x80000000.toInt()
            background = context.fondo(0xFF0E0E0E.toInt(), 20f, borde)
        }
        estado.addView(sello, LinearLayout.LayoutParams(context.dp(72), context.dp(72)).apply { bottomMargin = context.dp(12) })
    }

    private fun titular(estado: LinearLayout, que: String) {
        val texto = context.texto(17f, grueso = true).apply {
            text = que
            gravity = Gravity.CENTER
        }
        estado.addView(texto, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun nota(estado: LinearLayout, que: String, color: Int = SUAVE, arriba: Int = 6): TextView {
        val texto = context.texto(13f, color).apply {
            text = que
            gravity = Gravity.CENTER
        }
        estado.addView(texto, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(arriba) })
        return texto
    }

    private fun boton(texto: String, principal: Boolean = false, plano: Boolean = false, accion: () -> Unit) {
        val boton = context.texto(14f, if (principal) 0xFF000000.toInt() else BLANCO, grueso = !plano).apply {
            text = texto
            gravity = Gravity.CENTER
            if (!plano) background = context.fondo(if (principal) VOZ else 0x14FFFFFF, 22f, if (principal) 0 else RAYA)
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            setOnClickListener { accion() }
        }
        val alto = context.dp(if (plano) 32 else 44)
        caja.addView(boton, LinearLayout.LayoutParams(MATCH_PARENT, alto).apply { topMargin = context.dp(8) })
    }

    /** Si la versión `a` es anterior a `b`, número a número. */
    private fun anterior(a: String, b: String): Boolean {
        val suyos = a.split('.').map { it.toIntOrNull() ?: 0 }
        val propios = b.split('.').map { it.toIntOrNull() ?: 0 }
        for (i in 0 until 3) {
            val x = suyos.getOrElse(i) { 0 }
            val y = propios.getOrElse(i) { 0 }
            if (x != y) return x < y
        }
        return false
    }

    private companion object {
        const val BLANCO = 0xFFFFFFFF.toInt()
        const val BUENA = 0xFF3DDC84.toInt()
        const val PAGINA = "https://github.com/dithmarpatpar300-lgtm/RustWaves/releases"
    }
}
