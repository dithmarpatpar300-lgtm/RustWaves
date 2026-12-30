package pe.rustwaves

import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.os.SystemClock
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityManager
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.concurrent.thread

/** Lo que se dice sin que haya un envío en marcha. */
sealed interface AvisoTraspaso {
    data object NadaCopiado : AvisoTraspaso

    /** Ninguno de lo elegido o compartido se pudo leer. Sin nombres, la foto recién tomada. */
    class NoSeLeyo(val nombres: List<String>) : AvisoTraspaso

    class NoCabe(val porQue: Tope) : AvisoTraspaso

    /** Se sabe antes de elegir nada. */
    class NoSalio(val porQue: pe.rustwaves.NoSalio) : AvisoTraspaso

    /** Se tocó el aviso de algo que venció o se fue ([AvisoPregunta.seFue]). */
    data object YaNoEsta : AvisoTraspaso

    /** De «Leer un código»: no hay nada que enviar. */
    sealed interface Codigo : AvisoTraspaso {
        /** Es la invitación de una PC, o lo parece. */
        data object DeEmparejar : Codigo

        data object SinTexto : Codigo

        /** De un wifi abierto, o que no se entendió. */
        data object SinClave : Codigo

        data object SinLector : Codigo
    }
}

/**
 * Enviar y recibir: lo que se confirma, la pregunta de la PC, el avance y cómo acabó. Pasa de una cosa a otra sin cerrarse.
 *
 * Nada se acepta sin querer: lo recién puesto no hace caso medio segundo; lo peligroso, uno entero; ningún toque vale con otra
 * app dibujada encima, y la respuesta lleva el número de la oferta que se pintó.
 *
 * `trasPedirAvisos`: sin poder avisar, fuera de la app no se ve el avance ni se puede cancelar.
 */
@SuppressLint("ViewConstructor")
class HojaTraspaso(
    context: Context,
    private val trasPedirAvisos: (() -> Unit) -> Unit,
    private val alCerrar: () -> Unit,
) : HojaMovil(context, 0x1A1A1A, 24, alCerrar) {
    private sealed interface Modo {
        /** `armado`, lo elegido; `pasan`, lo que se enviaría; `fuera`, por qué no va lo demás. */
        class Confirma(val armado: Armado.Listo, val pasan: List<ArchivoTraspaso>, val fuera: List<Contratiempo>) : Modo

        class ConfirmaTexto(val texto: String, val privado: Boolean, val copiado: Boolean, val leido: Leido?) : Modo

        /** `url`: el acceso cuya página se puede enviar. */
        class Dice(val que: Contratiempo, val url: Pieza? = null) : Modo

        /** Solo se dice, sin dibujo: no hay nada que enviar. */
        class Sencillo(val titulo: String, val nota: String) : Modo

        /** Lo que diga [Traspaso.ver]. */
        data object Sigue : Modo
    }

    /** Lo que se ve ahora. Lo de `clave` se rehace; el título, los segundos y la nota cambian en su sitio. */
    private class Cara(
        val clave: Any,
        /** Vacío si lo lleva el cuerpo. */
        val titulo: String,
        val nota: String = "",
        val quedan: Long? = null,
        /** El borde y el dibujo de peligro. */
        val fuerte: Boolean = false,
        val conCerrar: Boolean = false,
        /** Se cierra a los pocos segundos. */
        val seVaSola: Boolean = false,
        /** Para el lector de pantalla, si el título no lo dice. */
        val ventana: String = titulo,
        val pie: () -> List<View>,
        val cuerpo: () -> List<View>,
    )

    private var modo: Modo = Modo.Sigue

    /** Lo que se envía, para enseñarlo mientras espera y mientras va. */
    private var lote: Lote? = null

    /** Lo confirmado, hasta que el motor tenga su lista. */
    private var confirmados = emptyList<ArchivoTraspaso>()
    private var textoQueSale: ContenidoTraspaso? = null

    /** De qué código salió [textoQueSale]; `null`, de ninguno. */
    private var leidoQueSale: Leido? = null
    private val miniaturas = Miniaturas(context)

    /** El envío que se pintó; 0, ninguno. */
    private var pintado = 0
    private var puestaClave: Any? = null

    /** Lo de ahora aún no se ha dibujado, y desde cuándo se ve. */
    private var sinVer = true
    private var visto = 0L

    /** El toque de ahora empezó antes de tiempo. */
    private var sordo = false

    // De la pregunta puesta.
    private var pregunta: PreguntaTraspaso? = null
    private var primera = false
    private val encendidas = mutableSetOf<TipoTraspaso>()
    private var conLista = false
    private var respondida = 0

    /** Desde cuándo esperan los botones de lo peligroso; 0, no hay que esperar. */
    private var peligroDesde = 0L
    private var esperan = emptyList<View>()

    /** «Enviar» se tocó con otro envío sin acabar. */
    private var ocupado = false

    /** Desde cuándo contesta la PC, si se vio empezar. */
    private var esperaDe = 0
    private var esperaDesde = 0L
    private var veniaDeBuscar = false

    /** Cómo va lo que se pinta en el hilo naranja, y cuándo se miró. */
    private var van = 0L
    private var vanEn = 0L

    /** El que la PC está guardando, por su envío y su sitio en la lista, y desde cuándo se vio. */
    private var guarda: Pair<Int, Int>? = null
    private var guardaDesde = 0L

    private val peligro = context.icono(R.drawable.ic_alerta, 22, 0xFFFF6B6B.toInt())
    private val titulo = context.texto(18f, grueso = true)
    private val segundos = context.texto(13f, SUAVE, parte = Parte.NOTAS).apply { fontFeatureSettings = "tnum" }
    private val cruz = ImageView(context).apply {
        setImageResource(R.drawable.ic_cerrar)
        scaleType = ImageView.ScaleType.FIT_CENTER
        val aire = context.dp(14)
        setPadding(aire, aire, aire, aire)
        background = context.alTocar(24f)
        comoBoton()
        setOnClickListener { alCerrar() }
    }
    private val cabecera = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(context.dp(16), context.dp(4), context.dp(16), 0)
        addView(peligro, LinearLayout.LayoutParams(context.dp(22), context.dp(22)).apply { marginEnd = context.dp(10) })
        addView(titulo, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(segundos, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(10) })
        // Se toca en 48 sin separar los renglones.
        addView(cruz, LinearLayout.LayoutParams(context.dp(48), context.dp(48)).apply { setMargins(0, -context.dp(12), -context.dp(14), -context.dp(12)) })
    }
    private var nota: TextView? = null
    private val pie = context.columna().apply { setPadding(context.dp(4), 0, context.dp(4), context.dp(4)) }
    private val pagina = Vista(deLista = true)

    init {
        filterTouchesWhenObscured = true
        cabeza.addView(cabecera, MATCH_PARENT, WRAP_CONTENT)
        pagina.dentro.setPadding(context.dp(16), 0, context.dp(16), context.dp(16))
        pasar(pagina, 0)
    }

    // --- Lo que pide la pantalla. ---

    /** Otra oferta puede ocupar su sitio: no se está confirmando nada ni hay nada en marcha. */
    val sePuedeQuitar: Boolean
        get() = when (modo) {
            is Modo.Confirma, is Modo.ConfirmaTexto -> false
            is Modo.Dice, is Modo.Sencillo -> true
            Modo.Sigue -> !Traspaso.buscando && Traspaso.ver().let { v ->
                // La que llega ya está en su sitio, sin presentar.
                v == null || v.fase == FaseTraspaso.Fin || !v.sale && v.fase == FaseTraspaso.Mirando
            }
        }

    /** Lo que se está confirmando, para volver a enseñarlo si algo ocupa su sitio. */
    val porConfirmar: PorEnviar?
        get() = when (val m = modo) {
            is Modo.Confirma -> PorEnviar.Mirados(m.armado)
            is Modo.ConfirmaTexto -> PorEnviar.Texto(m.texto, m.privado, m.copiado, m.leido)
            is Modo.Dice, is Modo.Sencillo, Modo.Sigue -> null
        }

    /** Antes de enviar. Lo que no pasa se aparta aquí. */
    fun confirmar(armado: Armado.Listo) {
        val lote = armado.lote
        val todos = lote.piezas.map { pieza ->
            val tipo = TipoTraspaso.entries[Nativo.traspasoTipo(pieza.nombre)]
            // En la PC puede ser otra cosa; aquí solo se dice qué es.
            ArchivoTraspaso(pieza.nombre, pieza.bytes, tipo, tipo.pasa, aceptado = true, fuerte = false, resultado = null)
        }
        val (pasan, no) = todos.partition { it.pasa }
        if (pasan.isEmpty()) {
            val solo = lote.piezas.singleOrNull()
            return empezar(Modo.Dice(TextosTraspaso.noPasa(no.first().tipo, solo != null), solo))
        }
        val fuera = no.map { it.tipo }.distinct().map { TextosTraspaso.noPasa(it, solo = false) }
        empezar(Modo.Confirma(armado, pasan, fuera), Lote(lote.piezas.filterIndexed { i, _ -> todos[i].pasa }))
    }

    /** `copiado`: viene de «Lo copiado»; con `leido`, de un código; si no, de «Compartir». */
    fun confirmarTexto(texto: String, privado: Boolean, copiado: Boolean = false, leido: Leido? = null) {
        // Uno larguísimo viaja como archivo: basta con ver cómo empieza.
        val corto = texto.codePointCount(0, texto.length) <= LETRAS
        val visto = when {
            !corto -> ContenidoTraspaso.Texto(texto.substring(0, texto.offsetByCodePoints(0, LETRAS)) + "…", privado)
            privado -> ContenidoTraspaso.Texto(texto, true)
            else -> ContenidoTraspaso.de(Nativo.traspasoMirarTexto(texto))
        }
        empezar(Modo.ConfirmaTexto(texto, privado, copiado, leido), sale = visto)
    }

    fun avisar(que: AvisoTraspaso) = empezar(
        when (que) {
            AvisoTraspaso.NadaCopiado ->
                Modo.Sencillo(tx("No hay nada copiado", "Nothing is copied"), tx("Copia algo y vuelve a tocar.", "Copy something and tap again."))
            is AvisoTraspaso.Codigo -> TextosTraspaso.delCodigo(que).let { (titulo, nota) -> Modo.Sencillo(titulo, nota) }
            AvisoTraspaso.YaNoEsta -> Modo.Dice(TextosTraspaso.yaNoEsta())
            is AvisoTraspaso.NoCabe -> Modo.Dice(TextosTraspaso.noCabe(que.porQue))
            is AvisoTraspaso.NoSalio -> Modo.Dice(TextosTraspaso.noSalio(que.porQue, otraVez = false))
            is AvisoTraspaso.NoSeLeyo -> Modo.Dice(TextosTraspaso.nadaSeLeyo(que.nombres))
        },
    )

    /** Lo que esté pasando; si ya se veía, sigue igual. `lote`, si se acaba de enviar sin confirmar: la foto recién tomada. */
    fun seguir(lote: Lote? = null) = if (lote == null && modo == Modo.Sigue) pintar() else empezar(Modo.Sigue, lote)

    private fun empezar(nuevo: Modo, lote: Lote? = null, sale: ContenidoTraspaso? = null) {
        modo = nuevo
        this.lote = lote
        confirmados = (nuevo as? Modo.Confirma)?.pasan.orEmpty()
        textoQueSale = sale
        leidoQueSale = (nuevo as? Modo.ConfirmaTexto)?.leido
        ocupado = false
        pintar()
    }

    /** En cada mirada de la pantalla. Si nada cambió, no toca nada. */
    fun pintar() {
        if (!tranquila()) return
        val cara = cara() ?: return alCerrar()
        val clave = listOf(cara.clave, Ajustes.ingles)
        if (clave != puestaClave) {
            puestaClave = clave
            crecer { armar(cara) }
        }
        titulo.decir(cara.titulo)
        segundos.decir(cara.quedan?.let { "$it s" }.orEmpty())
        nota?.decir(cara.nota)
        val listos = peligroDesde == 0L || !sinVer && SystemClock.elapsedRealtime() - peligroDesde >= ESPERA_PELIGRO
        for (boton in esperan) if (boton.isEnabled != listos) {
            boton.isEnabled = listos
            boton.alpha = if (listos) 1f else 0.45f
        }
        if (cara.seVaSola && !sinVer && SystemClock.elapsedRealtime() - visto >= plazoDeLeer()) alCerrar()
    }

    /** Al irse, lo que no se contestó queda rechazado, y lo que ya acabó, olvidado. En marcha no se corta nada. */
    override fun irse(alFin: () -> Unit) {
        val v = Traspaso.ver()
        when {
            v == null -> Traspaso.cerrar(context)
            // Bajo otra cosa no se vio cómo acabó: lo enseña la pantalla.
            v.fase == FaseTraspaso.Fin -> if (modo == Modo.Sigue || Traspaso.noSalio != null) Traspaso.cerrar(context)
            // Lo que llegó después de lo que se veía no es de esta hoja.
            v.n != pintado -> Unit
            v.sinContestar -> if (respondida != v.n) Traspaso.cancelar(v.n)
            v.fase == FaseTraspaso.ALaVista -> Traspaso.cerrar(context)
        }
        super.irse(alFin)
    }

    // --- Los toques. ---

    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        if (!sinVer) return
        sinVer = false
        visto = SystemClock.elapsedRealtime()
        if (peligroDesde != 0L) peligroDesde = visto
    }

    /** Al volver a la app, lo puesto aparece otra vez. */
    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == VISIBLE) reciente()
    }

    /** Cuenta desde que se dibuje, no desde ahora: la pantalla puede ir con retraso. */
    private fun reciente() {
        sinVer = true
        invalidate()
    }

    private fun vale() = !sinVer && ReglasTraspaso.valeElToque(visto, SystemClock.elapsedRealtime())

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) sordo = !vale() && !seVa
        // El toque entero, también si acaba más tarde.
        return sordo || super.dispatchTouchEvent(event)
    }

    // --- Armar. ---

    private fun armar(cara: Cara) {
        esperan = emptyList()
        peligroDesde = 0L
        reciente()
        cabecera.visibility = if (cara.titulo.isEmpty()) GONE else VISIBLE
        peligro.visibility = if (cara.fuerte) VISIBLE else GONE
        cruz.visibility = if (cara.conCerrar) VISIBLE else GONE
        cruz.contentDescription = tx("Cerrar", "Close")
        (getChildAt(0).background as GradientDrawable).setStroke(context.dp(1), if (cara.fuerte) 0xFF7A2F2F.toInt() else RAYA)
        nombrar(tx("Cerrar", "Close"), cara.ventana)
        val suya = context.nota("").debajo(12).also { nota = it }
        pie.removeAllViews()
        cara.pie().forEach(pie::addView)
        pagina.poner(cara.cuerpo() + suya, pie)
    }

    /** Un texto que cambia en su sitio: vacío no ocupa lugar, e igual no se toca. */
    private fun TextView.decir(dicho: String) {
        if (text.toString() != dicho) text = dicho
        visibility = if (dicho.isEmpty()) GONE else VISIBLE
    }

    private fun cancelar(accion: () -> Unit) = context.boton(tx("Cancelar", "Cancel"), accion = accion)

    /** Cierra sin más. Con otro botón al lado no es el principal. */
    private fun listo(solo: Boolean) = tx("Listo", "Done").let {
        if (solo) context.botonPrincipal(it, ::dejar) else context.boton(it, accion = ::dejar)
    }

    /** Lo que se dijo encima de un envío en marcha le deja otra vez el sitio. */
    private fun dejar() = if (modo is Modo.Dice && Traspaso.enMarcha) seguir() else alCerrar()

    // --- Qué toca. ---

    /** `null`: no hay nada que enseñar, y la hoja se cierra. */
    private fun cara(): Cara? = when (val m = modo) {
        is Modo.Confirma -> confirma(m)
        is Modo.ConfirmaTexto -> confirmaTexto(m)
        is Modo.Dice -> dice(m.que, m.url)
        is Modo.Sencillo -> Cara(listOf(m.titulo, m.nota), m.titulo, m.nota, pie = { listOf(listo(solo = true)) }) { emptyList() }
        Modo.Sigue -> sigue()
    }

    private fun confirma(m: Modo.Confirma) = Cara(
        m,
        tx("Enviar a tu PC", "Send to your PC"),
        listOfNotNull(
            TextosTraspaso.notaDeConfirmar(m.pasan, Enlace.nombrePc),
            m.armado.sinLeer.takeIf { it.isNotEmpty() }?.let(TextosTraspaso::noSeLeyo),
            esperaTurno(),
        ).joinToString("\n"),
        pie = {
            val enviar = context.botonPrincipal(tx("Enviar", "Send")) { alEnviar(m) { lote?.let { salir(Traspaso.enviar(context, it)) } } }
            listOf(context.botones(listOf(cancelar(alCerrar), enviar)))
        },
    ) {
        loQueSale(m.pasan) + m.fuera.map { context.cosa(FilaTraspaso(it.dibujo, it.titulo, it.nota)).debajo(8) }
    }

    private fun confirmaTexto(m: Modo.ConfirmaTexto) = Cara(
        m,
        TextosTraspaso.tituloDeTexto(m.privado, m.copiado, m.leido),
        listOfNotNull(
            textoQueSale?.let { TextosTraspaso.notaDeTexto(it, m.privado, m.leido) }?.ifEmpty { null },
            esperaTurno(),
        ).joinToString("\n"),
        pie = {
            val dicho = TextosTraspaso.siDeTexto(m.privado, m.leido)
            val enviar = context.botonPrincipal(dicho) { alEnviar(m) { salir(Traspaso.enviarTexto(context, m.texto, m.privado)) } }
            listOf(context.botones(listOf(cancelar(alCerrar), enviar)))
        },
    ) { loQueSale(emptyList()) }

    private fun esperaTurno() = tx("Espera a que termine este envío.", "Wait for this transfer to finish.").takeIf { ocupado }

    /** Con la pregunta de Android delante, la hoja pudo cerrarse o decir otra cosa. */
    private fun alEnviar(m: Modo, enviar: () -> Unit) = trasPedirAvisos { if (modo === m && !seVa) enviar() }

    /** Tras tocar «Enviar». Con otro sin acabar, lo elegido sigue puesto. */
    private fun salir(no: NoSalio?) {
        ocupado = no == NoSalio.Ocupado
        if (!ocupado) modo = if (no == null) Modo.Sigue else Modo.Dice(TextosTraspaso.noSalio(no, otraVez = false))
        pintar()
    }

    private fun dice(que: Contratiempo, url: Pieza? = null) = Cara(
        listOf(que.titulo, que.nota, que.remedio), "", ventana = que.titulo, pie = { listOf(listo(solo = que.remedio == null)) },
    ) {
        listOf(context.contratiempo(que) { if (it == Remedio.LaPagina) url?.let(::leerPagina) else otraVez() }.debajo(4))
    }

    private fun otraVez() {
        Traspaso.otraVez(context)
        // Van solo los que faltan.
        confirmados = emptyList()
        modo = Modo.Sigue
        pintar()
    }

    /** La dirección de un `.url`: se enseña antes de enviarla, como cualquier texto. */
    private fun leerPagina(pieza: Pieza) {
        val lector = context.applicationContext.contentResolver
        thread(name = "pagina") {
            val direccion = try {
                lector.openInputStream(pieza.uri)?.use { de ->
                    val bytes = ByteArray(MAS_URL)
                    var hay = 0
                    while (hay < MAS_URL) {
                        val mas = de.read(bytes, hay, MAS_URL - hay)
                        if (mas < 0) break
                        hay += mas
                    }
                    Nativo.traspasoDeUrl(bytes.copyOf(hay))
                }.orEmpty()
            } catch (_: Exception) {
                // Lo entrega otra app: puede fallar de cualquier forma.
                ""
            }
            post {
                when {
                    seVa || (modo as? Modo.Dice)?.url !== pieza -> Unit
                    direccion.isEmpty() -> avisar(AvisoTraspaso.NoSeLeyo(listOf(pieza.nombre)))
                    else -> confirmarTexto(direccion, privado = false)
                }
            }
        }
    }

    // --- Un envío. ---

    private fun sigue(): Cara? {
        val v = Traspaso.ver()
        val buscaba = veniaDeBuscar
        veniaDeBuscar = Traspaso.buscando
        // Mientras se busca, el que cuente Rust es el de antes.
        if (Traspaso.buscando) return esperando(null).also { pintado = 0 }
        pintado = v?.n ?: 0
        if (v != null && v.fase != FaseTraspaso.Fin) {
            if (buscaba) {
                esperaDe = v.n
                esperaDesde = SystemClock.elapsedRealtime()
            }
            return enMarcha(v)
        }
        Traspaso.noSalio?.let { return dice(TextosTraspaso.noSalio(it, Traspaso.hayOtraVez)) }
        return v?.let(::acabado)
    }

    private fun enMarcha(v: VistaTraspaso): Cara = when (v.fase) {
        FaseTraspaso.Pasando, FaseTraspaso.Guardando -> pasando(v)
        else -> if (v.sale) esperando(v) else if (v.contenido is ContenidoTraspaso.Archivos) pregunta(v) else aLaVista(v)
    }

    /** `v`, `null`: aún no se le ha dicho a la PC. */
    private fun esperando(v: VistaTraspaso?): Cara {
        val queda = if (v != null && v.n == esperaDe) MINUTO - (SystemClock.elapsedRealtime() - esperaDesde) / 1000 else 0
        val conArchivos = v?.archivos?.isNotEmpty() ?: (lote != null)
        val nota = when {
            v == null && Enlace.estado != Nativo.CONECTADO -> tx("Conectando…", "Connecting…")
            // Un enlace o un texto no espera a nadie.
            !conArchivos -> ""
            else -> listOfNotNull(
                tx("Acepta en la PC para empezar.", "Accept on the PC to start."),
                tx("RustWaves borra su copia al terminar.", "RustWaves deletes its copy when done.").takeIf { conFotoPropia() },
            ).joinToString(" ")
        }
        val archivos = v?.archivos ?: confirmados
        // Al empezar a esperar, la lista suele ser la misma: no se rehace.
        val clave = listOf("espera", archivos.map { it.nombre }, v?.contenido?.takeIf { textoQueSale == null && archivos.isEmpty() } != null)
        return Cara(clave, tx("Esperando a tu PC", "Waiting for your PC"), nota, queda.takeIf { it > 0 }, pie = { listOf(cortar()) }) {
            loQueSale(archivos, v?.contenido)
        }
    }

    private fun conFotoPropia() = lote?.piezas.orEmpty().any { ReglasTraspaso.esPropia(it.uri.authority, context.packageName) }

    private fun cortar() = cancelar {
        // Sin haber salido no queda nada que contar.
        val sinSalir = Traspaso.buscando
        Traspaso.cancelar(pintado)
        if (sinSalir) alCerrar() else pintar()
    }

    private fun pasando(v: VistaTraspaso) =
        Cara(listOf("pasa", v.n), TextosTraspaso.pasando(v), TextosTraspaso.notaDePasando(v, tardaEnGuardar(v)), pie = { listOf(cortar()) }) {
            val hilo = BarraHilos(context, v.total, ::cuantoVa).apply {
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, context.dp(48)).apply { topMargin = context.dp(4) }
            }
            van = v.van
            vanEn = 0L
            val aceptados = v.archivos.filter { it.aceptado }
            (if (v.sale) loQueSale(aceptados, v.contenido) else apilar(TextosTraspaso.filas(aceptados))) + hilo
        }

    /** Si la PC lleva un rato guardando el mismo. Los que guarda enseguida no se dicen: la nota parpadearía en cada foto. */
    private fun tardaEnGuardar(v: VistaTraspaso): Boolean {
        val ahora = SystemClock.elapsedRealtime()
        val cual = (v.n to v.indice).takeIf { v.sale && v.fase == FaseTraspaso.Guardando }
        if (cual != guarda) {
            guarda = cual
            guardaDesde = ahora
        }
        return cual != null && ahora - guardaDesde >= RATO_GUARDANDO
    }

    /** Lo pide el hilo en cada cuadro; se mira 20 veces por segundo. */
    private fun cuantoVa(): Long {
        val ahora = SystemClock.elapsedRealtime()
        if (ahora - vanEn >= 50) {
            vanEn = ahora
            Traspaso.ver()?.takeIf { it.n == pintado }?.let { van = it.van }
        }
        return van
    }

    // --- Las cosas. ---

    private fun apilar(filas: List<FilaTraspaso>) = filas.mapIndexed { i, fila -> context.cosa(fila).debajo(if (i == 0) 16 else 8) }

    /** Las fotos, en pequeño; lo demás, con su nombre. Sin el lote a mano, solo los nombres. */
    private fun loQueSale(archivos: List<ArchivoTraspaso>, contenido: ContenidoTraspaso? = null): List<View> {
        val texto = textoQueSale ?: contenido?.takeIf { it !is ContenidoTraspaso.Archivos }
        if (texto != null) return listOf(loDicho(texto, leidoQueSale))
        val uris = lote?.piezas.orEmpty().map { it.uri }
        val aLaVista = uris.size in 1..TextosTraspaso.A_LA_VISTA
        val sonFotos = if (archivos.isEmpty()) conFotoPropia() else archivos.size == uris.size && archivos.all { it.tipo == TipoTraspaso.Foto }
        if (aLaVista && sonFotos) return listOf(miniaturas.fila(context, uris).debajo(16))
        return apilar(TextosTraspaso.filas(archivos))
    }

    /** `leido`: de qué código salió. Lo de la PC no lo dice. */
    private fun loDicho(que: ContenidoTraspaso, leido: Leido? = null): View = when (que) {
        is ContenidoTraspaso.Enlace ->
            context.cosa(FilaTraspaso(if (que.raro) Dibujo.Alerta else Dibujo.Enlace, que.dominio, TextosTraspaso.resto(que))).debajo(16)
        is ContenidoTraspaso.Texto -> {
            val esNumero = leido?.clase == ClaseCodigo.Barras && !que.privado
            (if (esNumero) context.cajaDeNumero(que.texto) else context.cajaDeTexto(que.texto, que.privado)).debajo(16)
        }
        is ContenidoTraspaso.Archivos -> throw IllegalArgumentException()
    }

    // --- La pregunta. ---

    private fun pregunta(v: VistaTraspaso): Cara {
        val p = pregunta?.takeIf { puestaN == v.n } ?: run {
            puestaN = v.n
            primera = !Boveda(context).yaRecibio
            encendidas.clear()
            conLista = false
            PreguntaTraspaso(v.archivos, primera).also { pregunta = it }
        }
        val quedan = (AvisoPregunta.quedan + 999) / 1000
        return Cara(
            listOf("pregunta", v.n, conLista),
            p.titulo,
            p.nota,
            // Recién llegada, el minuto que cuenta es el de la anterior.
            quedan.takeIf { it > 0 && v.fase == FaseTraspaso.Preguntando },
            fuerte = p.fuerte,
            pie = { pieDePregunta(v.n, p) },
        ) {
            val filas = if (conLista) p.normales.map { TextosTraspaso.fila(it) } else p.filas
            val partes = p.partes.map { parte ->
                context.parteFuerte(parte, parte.tipo in encendidas) { si ->
                    if (si) encendidas += parte.tipo else encendidas -= parte.tipo
                    // El principal cambia de sitio: con lo peligroso puesto, otro segundo.
                    responder(v.n, p)
                    pintar()
                }.debajo(8)
            }
            apilar(filas) + listOfNotNull(verLista().takeIf { p.hayLista }) + partes
        }
    }

    private var puestaN = 0
    private val respuestas = context.columna()

    private fun verLista(): View {
        val dicho = if (conLista) tx("Ver el resumen", "See the summary") else tx("Ver la lista", "See the list")
        return context.enlaceDeHoja(dicho, NARANJA_CLARO) {
            conLista = !conLista
            pintar()
        }.apply { layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT) }
    }

    private fun pieDePregunta(n: Int, p: PreguntaTraspaso): List<View> {
        responder(n, p)
        if (!primera) return listOf(respuestas)
        val baja = context.enlaceDeHoja(tx("No recibir de esta PC", "Don't receive from this PC"), SUAVE) {
            if (sePuedeContestar(n)) {
                Enlace.recibir(context, false)
                contestar(n, null)
            }
        }
        baja.gravity = Gravity.CENTER
        baja.paintFlags = baja.paintFlags or Paint.UNDERLINE_TEXT_FLAG
        return listOf(respuestas, baja)
    }

    /** Los dos botones. Con algo peligroso, el principal es «Rechazar» y esperan un segundo. */
    private fun responder(n: Int, p: PreguntaTraspaso) {
        val cuidado = p.fuerte || encendidas.isNotEmpty()
        val siempre = tx("Rechazar", "Decline")
        val no = if (cuidado) context.botonPrincipal(siempre) { contestar(n, null) } else context.boton(siempre) { contestar(n, null) }
        val acepta = { contestar(n, p.aceptados(encendidas)) }
        val si = if (cuidado) context.boton(p.si(encendidas), accion = acepta) else context.botonPrincipal(p.si(encendidas), acepta)
        respuestas.removeAllViews()
        respuestas.addView(
            // Sin nada que se pueda recibir, solo queda decir que no.
            context.botones(if (p.pasan.isEmpty()) listOf(no) else if (cuidado) listOf(si, no) else listOf(no, si)),
        )
        esperan = listOf(no, si)
        peligroDesde = if (cuidado) SystemClock.elapsedRealtime() else 0L
    }

    /** Un lector de pantalla o un teclado tocan sin pasar por el dedo. Lo que ya no pregunta no se da por contestado. */
    private fun sePuedeContestar(n: Int): Boolean {
        val espera = peligroDesde != 0L && SystemClock.elapsedRealtime() - peligroDesde < ESPERA_PELIGRO
        val pregunta = Traspaso.ver()?.let { it.n == n && it.fase == FaseTraspaso.Preguntando } == true
        return vale() && !espera && respondida != n && pregunta
    }

    /** `n` es la oferta que se pintó: a otra que haya ocupado su sitio no le llega. */
    private fun contestar(n: Int, cuales: IntArray?) {
        if (!sePuedeContestar(n)) return
        respondida = n
        if (cuales == null) {
            Traspaso.rechazar(n)
        } else if (Traspaso.aceptar(context, n, cuales)) {
            // Hasta que la PC empiece a enviar, los botones quedan puestos y sin efecto.
            // Se pide ya contestado: la pregunta de Android no gasta el minuto.
            trasPedirAvisos {}
        } else {
            modo = Modo.Dice(TextosTraspaso.noEmpezo())
        }
        pintar()
    }

    // --- Un enlace o un texto. ---

    private fun aLaVista(v: VistaTraspaso): Cara {
        val que = v.contenido
        val enlace = que as? ContenidoTraspaso.Enlace
        val texto = que as? ContenidoTraspaso.Texto
        return Cara(
            listOf("vista", v.n),
            if (enlace != null) tx("Tu PC te envió un enlace", "Your PC sent you a link") else tx("Tu PC te envió un texto", "Your PC sent you a text"),
            when {
                enlace != null -> TextosTraspaso.notaDeEnlace(enlace.raro)
                texto?.privado == true -> tx("Parece una clave. No se guarda.", "It looks like a password. It isn't saved.")
                else -> tx("No se guarda. Si lo quieres, cópialo.", "It isn't saved. If you want it, copy it.")
            },
            conCerrar = true,
            pie = {
                val copiar = {
                    Copiado.copiar(context, enlace?.entera ?: texto?.texto.orEmpty(), texto?.privado == true)
                    alCerrar()
                }
                val dicho = tx("Copiar", "Copy")
                listOf(
                    if (enlace == null || enlace.raro) {
                        context.botonPrincipal(dicho, copiar)
                    } else {
                        val abrir = context.botonPrincipal(tx("Abrir", "Open")) {
                            context.abrirWeb(enlace.entera)
                            alCerrar()
                        }
                        context.botones(listOf(context.boton(dicho, accion = copiar), abrir))
                    },
                )
            },
        ) { listOf(loDicho(que)) }
    }

    // --- Cómo acabó. ---

    private fun acabado(v: VistaTraspaso): Cara? {
        val ahora = v.archivos.count { it.resultado == ResultadoTraspaso.Guardado }
        // Con «Enviar el resto» cuentan también los de antes. El motor suma los de ahora cuando suelta el envío.
        val antes = if (v.sale) Traspaso.llegaron - (if (Enlace.traspasando) 0 else ahora) else 0
        val van = antes + ahora
        val son = antes + v.archivos.size
        val otraVez = Traspaso.hayOtraVez
        return when {
            v.sale && v.fin == FinalTraspaso.Listo && van == son -> llego(v, son)
            v.fin != FinalTraspaso.Listo -> TextosTraspaso.final(v, van, son, otraVez)?.let { dice(it) }
            v.sale -> if (son == 1) dice(TextosTraspaso.soloUno(v, otraVez)) else aMedias(v, van, son, otraVez)
            van == son -> guardado(v)
            son == 1 -> dice(TextosTraspaso.soloUno(v, otraVez))
            else -> aMedias(v, van, son, otraVez = false)
        }
    }

    private fun llego(v: VistaTraspaso, son: Int): Cara {
        val nota = when {
            v.archivos.isEmpty() -> textoQueSale?.let { TextosTraspaso.rotulo(it, leidoQueSale) }.orEmpty()
            // Lo de antes ya no está en la lista: se cuentan todos.
            son > v.archivos.size -> tx("$son archivos en Descargas.", "$son files in Downloads.")
            else -> TextosTraspaso.enDescargas(v.archivos)
        }
        return Cara(listOf("llego", v.n), tx("Llegó a tu PC", "It reached your PC"), nota, seVaSola = true, pie = { listOf(listo(solo = true)) }) {
            loQueSale(v.archivos, v.contenido)
        }
    }

    /** Llegaron unos sí y otros no, y la conexión no tuvo la culpa. */
    private fun aMedias(v: VistaTraspaso, van: Int, son: Int, otraVez: Boolean) = Cara(
        listOf("medias", v.n, otraVez),
        TextosTraspaso.llegaron(van, son),
        TextosTraspaso.motivos(v).joinToString("\n"),
        pie = {
            val resto = (if (van > 0) Remedio.ElResto else Remedio.OtraVez).dicho()
            listOf(
                when {
                    v.sale && otraVez -> context.botones(listOf(listo(solo = false), context.botonPrincipal(resto, ::otraVez)))
                    !v.sale && van > 0 -> context.botones(listOf(listo(solo = false), verDescargas()))
                    else -> listo(solo = true)
                },
            )
        },
    ) { emptyList() }

    private fun guardado(v: VistaTraspaso): Cara {
        val apps = v.archivos.count { it.tipo == TipoTraspaso.App }
        val uno = v.archivos.singleOrNull()
        val suyo = Traspaso.recibidos[0]
        return Cara(
            listOf("guardado", v.n),
            TextosTraspaso.guardado(v.archivos),
            if (apps > 0) TextosTraspaso.noLaInstala(apps) else "",
            pie = {
                val abre = uno != null && suyo != null && TextosTraspaso.seAbre(uno.tipo)
                listOf(
                    if (abre) {
                        val abrir = context.botonPrincipal(tx("Abrir", "Open")) { abrir(suyo) }
                        context.botones(listOf(context.boton(tx("Cerrar", "Close"), accion = alCerrar), abrir))
                    } else {
                        context.botones(listOf(listo(solo = false), verDescargas()))
                    },
                )
            },
        ) {
            // Android pudo numerarlo: se enseña cómo se llama de verdad.
            val nombre = { i: Int -> Traspaso.recibidos[i]?.nombre ?: v.archivos[i].nombre }
            apilar(
                if (v.archivos.size > TextosTraspaso.A_LA_VISTA) {
                    TextosTraspaso.resumen(v.archivos)
                } else {
                    v.archivos.mapIndexed { i, archivo -> TextosTraspaso.fila(archivo, nombre = nombre(i)) }
                },
            )
        }
    }

    private fun verDescargas() = context.botonPrincipal(tx("Ver Descargas", "See Downloads"), ::irADescargas)

    private fun irADescargas() {
        try {
            context.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS))
        } catch (_: ActivityNotFoundException) {
            // Un celular sin esa pantalla: el archivo está igual en su carpeta.
        }
    }

    /** Con permiso de leer solo ese archivo, y mientras dure quien lo abra. */
    private fun abrir(suyo: Recibido) {
        val tipo = context.contentResolver.getType(suyo.uri)
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(suyo.uri, tipo).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        } catch (_: ActivityNotFoundException) {
            irADescargas()
        }
    }

    /** Quien usa ayudas para leer puede pedir más tiempo a Android. */
    private fun plazoDeLeer() = context.getSystemService(AccessibilityManager::class.java)
        .getRecommendedTimeoutMillis(POCOS_SEGUNDOS, AccessibilityManager.FLAG_CONTENT_TEXT or AccessibilityManager.FLAG_CONTENT_CONTROLS)

    private companion object {
        /** Lo que dura la pregunta en la PC, en segundos. */
        const val MINUTO = 60L
        const val ESPERA_PELIGRO = 1000L
        const val POCOS_SEGUNDOS = 4000
        const val RATO_GUARDANDO = 1000L

        /** Las que viajan como texto. */
        const val LETRAS = 1000
        const val MAS_URL = 64 * 1024
    }
}
