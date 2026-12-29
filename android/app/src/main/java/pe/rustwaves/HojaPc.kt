package pe.rustwaves

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Paint
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * «Tu PC»: lo que suena allí, sus volúmenes y qué enviarle. Lo que cambia a
 * menudo (la canción, la pausa, las barras) cambia en su sitio; la página solo se
 * rehace si cambian sus filas. Nada de esto enciende el micrófono ni el sonido.
 */
@SuppressLint("ViewConstructor")
class HojaPc(
    context: Context,
    private val baile: Baile,
    private val alEnviar: (Entrada) -> Unit,
    private val cerrar: () -> Unit,
) : HojaPaginas(context, Pagina.PC, cerrar) {
    private enum class Estado { ESPERA, SIN_SENAL, ANTERIOR, NO_TIENE, SIN_PERMISO, QUITADO, PUEDE }

    private var estado = Estado.ESPERA

    /** La PC está y sabe recibir archivos, aunque ahora haya otro envío. No depende del permiso de controlarla. */
    private var recibe = false

    /** La PC dio permiso con la hoja abierta: si falta después, es que lo quitó. */
    private var tuvo = false

    /** Los programas, siempre en el orden en que aparecieron: ninguno salta de sitio. */
    private var orden = emptyList<Int>()

    private var tarjeta: Tarjeta? = null
    private var laptop: FilaBateria? = null
    private val barras = mutableMapOf<Int, BarraVolumen>()

    /** Se sabe cuánto dura lo que suena, y cuándo se supo por última vez. */
    private var conBarra = false
    private var supo = 0L

    /** Donde va la carátula: allí llega la del disco, y de allí vuelve. */
    val tapa: View? get() = tarjeta?.tapa

    /** El dibujo de «Toda la PC»: la PC o, en silencio, el altavoz tachado. */
    private var dibujoPc: ImageView? = null
    private var tachado = false

    /** La última orden sin respuesta que ya se dijo o que ya no viene al caso, y lo que sonaba entonces. */
    private var callada = Enlace.control?.takeIf { it.resultado == EnControl.SIN_RESPUESTA }?.numero ?: 0
    private var fallida = 0
    private var sonaba: Any? = null

    init {
        seguir()
        abrir()
    }

    // --- Qué se ve. ---

    private fun seguir() {
        val c = Enlace.control
        if (c?.permiso == 1) tuvo = true
        estado = when {
            c == null -> Estado.SIN_SENAL
            c.sabe == 0 -> if (c.motivo == 1) Estado.ANTERIOR else Estado.NO_TIENE
            // Al volver la señal aún no se sabe: sigue diciendo lo de antes.
            c.sabe < 0 || c.permiso < 0 -> if (estado == Estado.ESPERA) estado else Estado.SIN_SENAL
            c.permiso == 1 -> Estado.PUEDE
            tuvo -> Estado.QUITADO
            else -> Estado.SIN_PERMISO
        }
        val no = NoSalio.entries.getOrNull(Nativo.traspasoPuede(Enlace.id) - 1)
        recibe = estado != Estado.ESPERA && estado != Estado.SIN_SENAL && no != NoSalio.SinConexion && no != NoSalio.PcAntigua
        val ids = if (estado == Estado.PUEDE) c?.programas.orEmpty().map { it.id } else emptyList()
        orden = orden.filter { it in ids } + ids.filter { it !in orden }
        // Entre dos canciones la PC se queda un instante sin decirlo: la tarjeta no encoge por eso.
        val ahora = SystemClock.elapsedRealtime()
        if ((c?.medio?.dura ?: 0) > 0) supo = ahora
        conBarra = supo != 0L && ahora - supo < ESPERA
        seguirOrden(c)
    }

    /** Si la barra de la canción se ve bailar. */
    fun baila() = !seVa && tarjeta?.cancion?.seVe() == true

    fun bailar() {
        tarjeta?.cancion?.invalidate()
    }

    /** «No respondió» se ve hasta el siguiente toque o hasta que cambie lo que suena. */
    private fun seguirOrden(c: EnControl?) {
        val ahora = c?.medio?.let { listOf(it.id, it.titulo, it.suena) }
        val falla = c?.resultado == EnControl.SIN_RESPUESTA && c.numero != callada
        if (!falla) {
            fallida = 0
        } else if (fallida != c.numero) {
            fallida = c.numero
            sonaba = ahora
        } else if (ahora != sonaba) {
            callada = c.numero
            fallida = 0
        }
    }

    private fun programas() = Enlace.control?.programas.orEmpty().associateBy { it.id }.let { hay -> orden.mapNotNull(hay::get) }

    private fun varios() = (Enlace.control?.fuentes?.size ?: 0) > 1

    override fun clave(): Any {
        val c = Enlace.control
        return when {
            // De la batería, solo si la hay: el número cambia en su sitio.
            estado != Estado.PUEDE -> listOf(estado, recibe, Ajustes.ingles, Enlace.bateriaPc != null)
            pagina == Pagina.FUENTES -> listOf(c?.fuentes, c?.medio?.id, Ajustes.ingles)
            else -> listOf(estado, recibe, Ajustes.ingles, Enlace.bateriaPc != null, conBarra, c?.pc?.soloCelular, programas().map { Triple(it.id, it.enCelular, it.nombre) })
        }
    }

    override fun ocupada() = barras.values.any { it.sujeta } || tarjeta?.cancion?.sujeta == true

    override fun mirar() {
        // Con otra PC, o sin ninguna, no hay a qué volver.
        if (Enlace.pc == null || Enlace.estado == Nativo.OLVIDADO || Enlace.estado == Nativo.REEMPLAZADO) return cerrar()
        seguir()
        // Cambia en su sitio, al final: no mueve las barras.
        Enlace.bateriaPc?.let(::pintarLaptop)
        if (pagina == Pagina.FUENTES && (estado != Estado.PUEDE || !varios())) {
            if (tranquila()) volver()
            return
        }
        if (estado == Estado.PUEDE) {
            pintar()
        } else if (tarjeta != null) {
            // Lo que ya no se puede controlar se va al momento, aunque un dedo lleve una barra.
            for (barra in barras.values) barra.isEnabled = false
            tarjeta?.cancion?.poner(null)
            if (tranquila()) crecer { rehacer() }
            return
        }
        super.mirar()
    }

    /** Lo que cambia en su sitio. */
    private fun pintar() {
        val c = Enlace.control ?: return
        tarjeta?.pintar(c.medio, varios(), fallida != 0)
        c.pc?.let {
            barras[0]?.poner(it.valor, it.mudo)
            if (it.mudo != tachado) {
                tachado = it.mudo
                dibujoPc?.setImageResource(if (tachado) R.drawable.ic_sin_sonido else R.drawable.ic_pc)
            }
        }
        for (programa in c.programas) barras[programa.id]?.poner(programa.valor, programa.mudo)
    }

    override fun contenido(): Contenido {
        tarjeta = null
        laptop = null
        barras.clear()
        if (pagina == Pagina.FUENTES) return Contenido(tx("¿Qué controlas?", "What do you control?"), listOf(fuentes()))
        val cuerpo = if (estado == Estado.PUEDE) mandos() else conEnviar(aviso())
        if (estado == Estado.PUEDE) pintar()
        return Contenido(tx("Tu PC", "Your PC"), conBaterias(cuerpo))
    }

    /** Al final, y sin permiso también: para verla no hace falta. Sin dato, ni el rótulo. */
    private fun conBaterias(cuerpo: List<View>): List<View> {
        val suya = Enlace.bateriaPc ?: return cuerpo
        // Sin el aire de fábrica: ya lo pone el rótulo.
        cuerpo.last().layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        val fila = FilaBateria(context, R.drawable.ic_laptop, tx("Esta laptop", "This laptop")).also { laptop = it }
        pintarLaptop(suya)
        return cuerpo + context.rotulo(tx("Baterías", "Batteries"), 16) + Bloque(context, recorta = true).apply { apilar(listOf(fila)) }
    }

    private fun pintarLaptop(suya: Bateria) {
        laptop?.pintar(suya, if (suya.cargando) tx("Cargando", "Charging") else null, suya.dichaDeLaPc())
    }

    private fun mandos(): List<View> {
        val suya = Tarjeta(context, if (conBarra) BarraCancion(context, baile) else null) { ir(Pagina.FUENTES) }.also { tarjeta = it }
        val filas = volumenes()
        val arriba = conEnviar(suya)
        if (filas.isEmpty()) return arriba
        arriba.last().layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        val bloque = Bloque(context, recorta = true).apply { apilar(filas) }
        return arriba + context.rotulo(tx("Volumen", "Volume"), 16) + bloque
    }

    /** Debajo de lo que suena, o de por qué no se puede controlar. */
    private fun conEnviar(arriba: View): List<View> {
        if (!recibe) return listOf(arriba)
        arriba.layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        return listOf(arriba, context.rotulo(tx("Archivos y enlaces", "Files and links"), 16), context.entradas(alEnviar))
    }

    // --- El volumen. ---

    private fun volumenes(): List<View> {
        val pc = Enlace.control?.pc
        val toda = tx("Toda la PC", "Whole PC")
        val ancho = context.texto(14f).apply { text = toda }.let { max(context.dp(80), it.paint.measureText(toda).roundToInt() + 1) }
        dibujoPc = null
        tachado = false
        val primera = pc?.let {
            val dibujo = context.icono(R.drawable.ic_pc, 16, 0xFFCFCFCF.toInt()).also { suyo -> dibujoPc = suyo }
            fila(0, dibujo, toda, ancho, if (it.soloCelular) tx("Suena solo en el celular", "Plays only on the phone") else null)
        }
        return listOfNotNull(primera) + programas().map {
            val nota = if (it.enCelular) tx("Suena en tu celular", "Plays on your phone") else null
            fila(it.id, letra(it.nombre, 13f), it.nombre, ancho, nota)
        }
    }

    /** Un volumen: su dibujo, su nombre y su barra o, si no se puede mover, por qué. */
    private fun fila(id: Int, dibujo: View, nombre: String, ancho: Int, nota: String?) = LinearLayout(context).apply {
        val enColumna = context.letraGrande
        orientation = if (enColumna) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(56)
        if (enColumna) setPadding(0, context.dp(12), 0, context.dp(if (nota == null) 4 else 12))
        val quien = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            addView(
                FrameLayout(context).apply {
                    background = context.fondo(0xFF2B2B2B.toInt(), 7f)
                    val lado = context.dp(if (dibujo is ImageView) 16 else 28)
                    addView(dibujo, FrameLayout.LayoutParams(lado, lado, Gravity.CENTER))
                },
                context.dp(28), context.dp(28),
            )
            addView(
                context.texto(14f).apply {
                    text = nombre
                    isSingleLine = true
                    ellipsize = TextUtils.TruncateAt.END
                },
                LinearLayout.LayoutParams(if (enColumna) MATCH_PARENT else ancho, WRAP_CONTENT).apply { marginStart = context.dp(12) },
            )
        }
        addView(quien, if (enColumna) MATCH_PARENT else WRAP_CONTENT, WRAP_CONTENT)
        if (nota != null) {
            contentDescription = "$nombre, $nota"
            isFocusable = true
            val dicha = context.nota(nota, tamano = 12.5f).apply {
                if (!enColumna) gravity = Gravity.END
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            addView(
                dicha,
                LinearLayout.LayoutParams(if (enColumna) MATCH_PARENT else 0, WRAP_CONTENT, if (enColumna) 0f else 1f).apply {
                    if (enColumna) topMargin = context.dp(8) else marginStart = context.dp(12)
                },
            )
        } else {
            val barra = BarraVolumen(context) { Enlace.moverPc(id, it) }
            barra.contentDescription = tx("Volumen de $nombre", "$nombre volume")
            barras[id] = barra
            // La bola sobresale 7 de cada punta de la barra.
            addView(
                barra,
                LinearLayout.LayoutParams(if (enColumna) MATCH_PARENT else 0, WRAP_CONTENT, if (enColumna) 0f else 1f).apply {
                    marginStart = context.dp(if (enColumna) -BarraVolumen.BOLA else 12 - BarraVolumen.BOLA)
                },
            )
        }
    }

    // --- Elegir qué se controla. ---

    private fun fuentes(): View {
        val c = Enlace.control
        val hay = c?.fuentes.orEmpty()
        val opciones = hay.map {
            val como = if (it.suena) tx("sonando", "playing") else tx("en pausa", "paused")
            if (it.titulo.isEmpty()) it.programa to como.replaceFirstChar(Char::uppercase) else it.titulo to "${it.programa} · $como"
        }
        val aros = Aros(context, opciones, hay.indexOfFirst { it.id == c?.medio?.id }) {}
        for ((fila, fuente) in aros.filas.zip(hay)) {
            fila.minimumHeight = context.dp(64)
            fila.filterTouchesWhenObscured = true
            // También la que ya estaba marcada vuelve a los controles.
            fila.setOnClickListener {
                Enlace.elegirPrograma(fuente.id)
                volver()
            }
        }
        return Bloque(context, recorta = true).apply { apilar(aros.filas) }
    }

    // --- Cuando no se puede. ---

    private fun aviso(): View {
        val (dibujo, titulo, detalle) = when (estado) {
            Estado.SIN_PERMISO -> Triple(
                R.drawable.ic_mando,
                tx("Tu PC no lo permite todavía", "Your PC doesn't allow it yet"),
                tx(
                    "En la PC, abre «Celulares», toca este celular y enciende «Puede controlar esta PC».",
                    "On the PC, open “Phones”, tap this phone and turn on “Can control this PC”.",
                ),
            )
            Estado.QUITADO -> Triple(
                R.drawable.ic_mando,
                tx("La PC quitó el permiso", "The PC removed permission"),
                tx(
                    "Ya no puedes controlarla desde aquí. Tu micrófono y el sonido siguen igual.",
                    "You can't control it from here anymore. Your microphone and the sound stay the same.",
                ),
            )
            Estado.ANTERIOR -> Triple(
                R.drawable.ic_pc,
                tx("Actualiza la PC", "Update the PC"),
                tx("Para controlarla, necesita RustWaves 0.6.0.", "To control it, it needs RustWaves 0.6.0."),
            )
            Estado.NO_TIENE -> Triple(
                R.drawable.ic_pc,
                tx("Esta PC no lo tiene", "Not on this PC"),
                tx("Por ahora, solo Windows.", "Windows only, for now."),
            )
            Estado.SIN_SENAL -> Triple(
                R.drawable.ic_conexion,
                tx("Sin señal", "No signal"),
                tx("Reintentando. Los controles vuelven solos.", "Retrying. Controls come back on their own."),
            )
            // Un instante, al abrir recién conectado: no se dice nada que no se sepa.
            else -> Triple(0, "", "")
        }
        return Bloque(context).apply {
            gravity = Gravity.CENTER
            minimumHeight = context.dp(192)
            setPadding(context.dp(24), context.dp(16), context.dp(24), context.dp(16))
            if (dibujo == 0) return@apply
            val tapa = FrameLayout(context).apply {
                background = context.fondo(0xFF262626.toInt(), 12f)
                addView(context.icono(dibujo, 24, 0xFFB5B5B5.toInt()), FrameLayout.LayoutParams(context.dp(24), context.dp(24), Gravity.CENTER))
            }
            addView(tapa, context.dp(48), context.dp(48))
            fun linea(vista: TextView, dicho: String, arriba: Int) {
                vista.text = dicho
                vista.gravity = Gravity.CENTER
                addView(vista, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(arriba) })
            }
            linea(context.texto(18f, grueso = true).renglon(24f / 18), titulo, 16)
            // Entre renglones, 20 por cada 14 de letra.
            linea(context.texto(14f, 0xFFB5B5B5.toInt()).apply { lineHeight = (textSize * 20 / 14).roundToInt() }, detalle, 8)
        }
    }

    private fun letra(nombre: String, tamano: Float) = context.inicial(nombre, tamano).apply { setTextColor(0xFFCFCFCF.toInt()) }

    private companion object {
        /** Lo que se espera a saber cuánto dura la canción nueva, como con su carátula. */
        const val ESPERA = 1_000L
    }
}

/** Lo que suena, su barra si se sabe cuánto dura, y anterior, pausa y siguiente. */
@SuppressLint("ViewConstructor")
private class Tarjeta(context: Context, val cancion: BarraCancion?, private val alElegir: () -> Unit) : LinearLayout(context) {
    val tapa = Relevo(context, esTexto = false)
    private val textos = Relevo(context, esTexto = true)
    private val anterior = redondo(R.drawable.ic_anterior, OrdenPc.ANTERIOR)
    private val siguiente = redondo(R.drawable.ic_proxima, OrdenPc.SIGUIENTE)
    private val pausa = BotonPausa(context, 24, 0x33808080, ::pedir)

    /** Lo que se ve ahora: solo se toca si cambia. */
    private var pintado: Any? = null

    init {
        orientation = VERTICAL
        background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
        val aire = context.dp(16)
        setPadding(aire, aire, aire, aire)
        val arriba = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = context.dp(72)
            addView(tapa, context.dp(72), context.dp(72))
            addView(textos, LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = aire })
        }
        val mandos = LinearLayout(context).apply {
            gravity = Gravity.CENTER
            addView(anterior, context.dp(56), context.dp(56))
            addView(pausa, LayoutParams(context.dp(72), context.dp(72)).apply { setMargins(context.dp(24), 0, context.dp(24), 0) })
            addView(siguiente, context.dp(56), context.dp(56))
        }
        addView(arriba, MATCH_PARENT, WRAP_CONTENT)
        if (cancion != null) {
            // La bola sobresale en las puntas, sobre el margen de la tarjeta.
            clipToPadding = false
            val sobra = -context.dp(BarraCancion.AIRE)
            addView(cancion, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(sobra, 0, sobra, 0) })
        }
        addView(mandos, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = if (cancion != null) aire / 2 else aire })
    }

    /** A lo que se ve en la tarjeta, y no a otra cosa que haya empezado después. */
    private fun pedir(orden: OrdenPc) {
        Enlace.control?.medio?.let { Enlace.mandarPc(it.id, orden) }
    }

    private fun redondo(dibujo: Int, orden: OrdenPc) = context.icono(dibujo, 24).apply {
        val aire = context.dp(16)
        setPadding(aire, aire, aire, aire)
        foreground = context.alTocar(28f)
        comoBoton()
        setOnClickListener { pedir(orden) }
    }

    fun pintar(medio: MedioPc?, varios: Boolean, falla: Boolean) {
        // Por dónde va la canción cambia siempre, y solo lo enseña su barra.
        cancion?.poner(medio)
        val ahora = listOf(medio?.copy(va = 0), Caratula.imagen, varios, falla, Ajustes.ingles)
        if (ahora == pintado) return
        pintado = ahora
        tapa.ponerTapa(medio, 72, 28f)
        pintarTextos(medio, varios, falla)
        habilitar(anterior, medio?.anterior == true)
        habilitar(siguiente, medio?.siguiente == true)
        anterior.contentDescription = tx("Anterior", "Previous")
        siguiente.contentDescription = tx("Siguiente", "Next")
        val puede = medio?.pausa == true
        pausa.background = context.fondo(if (puede) 0xFFFFFFFF.toInt() else 0xFF2A2A2A.toInt(), 36f)
        pausa.pintar(medio?.suena == true, puede, if (puede) 0xFF000000.toInt() else 0xFF777777.toInt())
    }

    private fun habilitar(cual: ImageView, si: Boolean) {
        cual.isEnabled = si
        cual.imageTintList = ColorStateList.valueOf(if (si) 0xFFFFFFFF.toInt() else 0xFF555555.toInt())
        cual.background = context.fondo(if (si) 0x14FFFFFF else 0x08FFFFFF, 28f)
    }

    private fun pintarTextos(medio: MedioPc?, varios: Boolean, falla: Boolean) {
        val sinTitulo = medio != null && medio.titulo.isEmpty()
        val titulo = when {
            medio == null -> tx("No suena nada", "Nothing is playing")
            sinTitulo -> medio.programa
            else -> medio.titulo
        }
        val programa = when {
            medio == null -> tx("Pon música o un video en la PC.", "Play music or a video on the PC.")
            falla -> tx("${medio.programa} no respondió. Toca otra vez.", "${medio.programa} didn't respond. Tap again.")
            // Con varios, aquí va el nombre que se toca para elegir.
            varios -> medio.programa
            sinTitulo -> tx("No dice qué está sonando", "Doesn't say what's playing")
            medio.pausa && !medio.anterior && !medio.siguiente -> medio.programa + tx(" · solo pausa", " · pause only")
            else -> medio.programa
        }
        val artista = medio?.artista.orEmpty().takeUnless { sinTitulo }.orEmpty()
        textos.poner(listOf(titulo, artista, programa, varios, falla, Ajustes.ingles)) {
            lineas(titulo, artista, programa, propio = medio == null, varios = varios && medio != null, falla)
        }
    }

    private fun lineas(titulo: String, artista: String, programa: String, propio: Boolean, varios: Boolean, falla: Boolean) =
        context.columna().apply {
            // Lo que cuenta un programa se corta con puntos; lo que dice RustWaves, nunca.
            fun TextView.enLinea(corta: Boolean) = apply {
                if (corta) isSingleLine = true else maxLines = 4
                ellipsize = TextUtils.TruncateAt.END
            }
            addView(context.texto(18f, grueso = true).enLinea(!propio).renglon(24f / 18).apply { text = titulo }, MATCH_PARENT, WRAP_CONTENT)
            val pie = context.texto(12.5f, if (varios && !falla) 0xFFFFFFFF.toInt() else SUAVE).apply { text = programa }
            // Los márgenes: 8 la pantalla, 12 la hoja y 16 la tarjeta, a cada lado; la carátula y su aire, 88.
            val cabe = context.dp(resources.configuration.screenWidthDp - 72 - 88)
            // Si lo que no respondió ocupa dos renglones, toma también el del artista: la tarjeta no crece.
            val conArtista = artista.isNotEmpty() && !(falla && pie.paint.measureText(programa) > cabe)
            if (conArtista) {
                val suyo = context.texto(14f, 0xFFCFCFCF.toInt()).enLinea(true).renglon(20f / 14)
                addView(suyo.apply { text = artista }, MATCH_PARENT, WRAP_CONTENT)
            }
            pie.enLinea(conArtista || varios && !falla).renglon(20f / 12.5f)
            if (varios && !falla) {
                addView(LinearLayout(context).apply {
                    gravity = Gravity.CENTER_VERTICAL
                    // El nombre cede sitio a la flecha solo si no caben los dos.
                    addView(pie.apply { maxWidth = cabe - context.dp(18) }, WRAP_CONTENT, WRAP_CONTENT)
                    val flecha = context.icono(R.drawable.ic_siguiente, 14).apply { rotation = 90f }
                    addView(flecha, LayoutParams(context.dp(14), context.dp(14)).apply { marginStart = context.dp(4) })
                }, MATCH_PARENT, WRAP_CONTENT)
            } else {
                addView(pie, MATCH_PARENT, WRAP_CONTENT)
            }
            contentDescription = listOf(titulo, artista, programa).filter { it.isNotEmpty() }.distinct().joinToString(", ") +
                if (varios) ". " + tx("Elegir qué controlas", "Choose what you control") else ""
            isFocusable = true
            for (i in 0 until childCount) getChildAt(i).importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            if (falla) accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
            if (varios) {
                // Se toca todo el texto: el nombre solo mide 20 de alto.
                minimumHeight = context.dp(72)
                gravity = Gravity.CENTER_VERTICAL
                background = context.alTocar(12f)
                comoBoton()
                setOnClickListener { alElegir() }
            }
        }
}

/**
 * La barra de un volumen, con su cifra. Sigue al dedo al momento; lo que cambia
 * en la PC llega en 0,15 s y nunca le quita la barra al dedo. Como la lista se
 * desplaza, solo la mueve un toque o un dedo que va de lado.
 */
@SuppressLint("ViewConstructor")
private class BarraVolumen(context: Context, private val alMover: (Int) -> Unit) : View(context) {
    private val pintura = Paint(Paint.ANTI_ALIAS_FLAG)
    private val cifra = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = SUAVE
        textAlign = Paint.Align.RIGHT
        vestir(context, Parte.NOTAS, 12.5f)
    }
    private val roce = ViewConfiguration.get(context).scaledTouchSlop
    private val bola = context.dp(BOLA)

    /** Lo que ocupa la cifra a la derecha: 24, o más si «100» crece con la letra. */
    private val lugar = max(context.dp(24f), cifra.measureText("100"))

    private var valor = -1
    private var mudo = false

    /** Dónde se dibuja la bola: va camino de [valor]. */
    private var donde = 0f
    private var yendo: ValueAnimator? = null
    private var tocada = 0f

    /** Un dedo la lleva. */
    var sujeta = false
        private set

    init {
        isFocusable = true
        filterTouchesWhenObscured = true
    }

    /** Hasta dónde llega el centro de la bola. */
    private fun largo() = width - 2 * bola - lugar - context.dp(12 - BOLA)

    /** Lo que dice la PC. */
    fun poner(nuevo: Int, callado: Boolean) {
        if (callado != mudo) {
            mudo = callado
            contar()
            invalidate()
        }
        if (sujeta || nuevo == valor) return
        val primera = valor < 0
        ir(nuevo)
        yendo?.cancel()
        if (primera || !ValueAnimator.areAnimatorsEnabled()) {
            donde = nuevo.toFloat()
            return
        }
        yendo = ValueAnimator.ofFloat(donde, nuevo.toFloat()).apply {
            duration = 150
            addUpdateListener {
                donde = it.animatedValue as Float
                invalidate()
            }
            start()
        }
    }

    private fun ir(nuevo: Int) {
        valor = nuevo
        contar()
        invalidate()
    }

    private fun contar() {
        if (Build.VERSION.SDK_INT >= 30) stateDescription = "$valor %" + if (mudo) tx(", en silencio", ", muted") else ""
    }

    private fun mover(nuevo: Int) {
        val vale = nuevo.coerceIn(0, 100)
        yendo?.cancel()
        donde = vale.toFloat()
        if (vale == valor) return invalidate()
        ir(vale)
        alMover(vale)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(resolveSize(context.dp(160), widthMeasureSpec), context.dp(48))
    }

    override fun onDraw(canvas: Canvas) {
        val medio = height / 2f
        val fin = bola + largo()
        val x = bola + largo() * donde / 100f
        val grosor = context.dp(2f)
        // En silencio, la barra entera al 35 %; la cifra no.
        fun tono(alfa: Int) = (if (mudo) alfa * 35 / 100 else alfa) shl 24 or 0xFFFFFF
        pintura.color = tono(0x33)
        canvas.drawRoundRect(bola.toFloat(), medio - grosor, fin, medio + grosor, grosor, grosor, pintura)
        // Opaca hasta la bola, para que en silencio no se vea una encima de otra.
        pintura.color = if (mudo) 0xFF595959.toInt() else 0xFFFFFFFF.toInt()
        canvas.drawRoundRect(bola.toFloat(), medio - grosor, x, medio + grosor, grosor, grosor, pintura)
        canvas.drawCircle(x, medio, bola.toFloat(), pintura)
        canvas.drawText(valor.toString(), width.toFloat(), medio - (cifra.ascent() + cifra.descent()) / 2, cifra)
    }

    private fun enDedo(x: Float) = ((x - bola) / largo() * 100).roundToInt()

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled) return false
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> tocada = event.x
            MotionEvent.ACTION_MOVE -> {
                if (!sujeta && abs(event.x - tocada) > roce) {
                    sujeta = true
                    parent.requestDisallowInterceptTouchEvent(true)
                }
                if (sujeta) mover(enDedo(event.x))
            }
            MotionEvent.ACTION_UP -> {
                mover(enDedo(event.x))
                sujeta = false
            }
            MotionEvent.ACTION_CANCEL -> sujeta = false
        }
        return true
    }

    // --- Para el lector de pantalla. ---

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.comoBarra(valor)
    }

    override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean {
        mover(barraMovida(action, arguments, valor) ?: return super.performAccessibilityAction(action, arguments))
        return true
    }

    companion object {
        /** El radio de la bola, en dp. */
        const val BOLA = 7
    }
}
