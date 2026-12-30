package pe.rustwaves

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Size
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import kotlin.concurrent.thread
import kotlin.math.roundToInt

// Las piezas de la hoja de enviar y recibir.

private const val ROJO = 0xFFFF6B6B.toInt()

private fun Dibujo.recurso() = when (this) {
    Dibujo.Foto -> R.drawable.ic_foto
    Dibujo.Video -> R.drawable.ic_video
    Dibujo.Nota -> R.drawable.ic_nota
    Dibujo.Archivo -> R.drawable.ic_archivo
    Dibujo.Programa -> R.drawable.ic_programa
    Dibujo.Enlace -> R.drawable.ic_enlace
    Dibujo.Alerta -> R.drawable.ic_alerta
    Dibujo.Cerrar -> R.drawable.ic_cerrar
    Dibujo.Hora -> R.drawable.ic_hora
    Dibujo.Wifi -> R.drawable.ic_wifi
    Dibujo.Escudo -> R.drawable.ic_escudo
    Dibujo.Ajustes -> R.drawable.ic_ajustes
    Dibujo.Celular -> R.drawable.ic_celular
    Dibujo.Subir -> R.drawable.ic_subir
    Dibujo.Cambio -> R.drawable.ic_cambio
}

/** A `arriba` dp de lo anterior: cada pieza de la hoja trae su aire. */
fun <V : View> V.debajo(arriba: Int) = apply {
    layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(arriba) }
}

/** Un nombre o una dirección de fuera: de izquierda a derecha, aunque traiga letras que darían la vuelta a su final. */
private fun TextView.deFuera(dicho: String) = apply {
    textDirection = View.TEXT_DIRECTION_LTR
    text = dicho
}

private fun Context.cuadrito(dibujo: Dibujo, fondo: Int, color: Int) = icono(dibujo.recurso(), 40, color).apply {
    val aire = dp(10)
    setPadding(aire, aire, aire, aire)
    background = fondo(fondo, 12f)
}

/** El dibujo, dos renglones y, a la derecha, lo que se ponga. Con la letra muy grande, lo de la derecha baja. */
private fun Context.renglones(dibujo: View, nombre: View, nota: View?, fin: View? = null) = LinearLayout(this).apply {
    gravity = Gravity.CENTER_VERTICAL
    addView(dibujo)
    val textos = columna().apply {
        addView(nombre, MATCH_PARENT, WRAP_CONTENT)
        if (nota != null) addView(nota, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(2) })
        if (fin != null && letraGrande) addView(fin, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(8) })
    }
    addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(12) })
    if (fin != null && !letraGrande) addView(fin, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(12) })
}

/** Una cosa que se envía o llega. `mal`: va en rojo. */
fun Context.cosa(fila: FilaTraspaso): View {
    val nombre = texto(15f, grueso = true, parte = Parte.TEXTO).deFuera(fila.nombre)
    val nota = nota(fila.nota, if (fila.fuerte) 0xFFFF8080.toInt() else SUAVE).apply {
        // Aquí va también lo que sigue al dominio de un enlace.
        textDirection = View.TEXT_DIRECTION_LTR
        engrosar(fila.fuerte)
    }
    val dibujo = cuadrito(fila.dibujo, if (fila.fuerte) 0xFF3A1616.toInt() else 0xFF2A2A2A.toInt(), if (fila.fuerte) ROJO else 0xFFFFFFFF.toInt())
    return renglones(dibujo, nombre, nota.takeIf { fila.nota.isNotEmpty() }).apply {
        val aire = dp(12)
        setPadding(aire, aire, aire, aire)
        background = fondo(0xFF0D0D0D.toInt(), 16f)
        // El lector de pantalla lo dice de una vez.
        isScreenReaderFocusable = true
    }
}

/** Lo que no salió: su dibujo en rojo, el motivo y lo que se puede hacer. */
fun Context.contratiempo(que: Contratiempo, alRemediar: (Remedio) -> Unit): View {
    val titulo = texto(15f, grueso = true, parte = Parte.TEXTO).deFuera(que.titulo)
    val remedio = que.remedio?.let { suyo ->
        texto(13f, NARANJA_CLARO, grueso = true, parte = Parte.TEXTO).apply {
            text = suyo.dicho()
            gravity = Gravity.CENTER
            minHeight = dp(48)
            comoBoton()
            setOnClickListener { alRemediar(suyo) }
        }
    }
    return renglones(cuadrito(que.dibujo, 0xFF2A1212.toInt(), 0xFFFF5252.toInt()), titulo, nota(que.nota), remedio)
}

/** Lo fuerte que viene entre otras cosas. Toda la fila mueve el interruptor. */
fun Context.parteFuerte(parte: ParteFuerte, puesta: Boolean, alCambiar: (Boolean) -> Unit): View {
    val llave = Llave(this, puesta, alCambiar).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    val titulo = texto(15f, grueso = true, parte = Parte.TEXTO).deFuera(parte.titulo)
    return renglones(icono(R.drawable.ic_alerta, 18, ROJO), titulo, nota(parte.nota, 0xFFB0B0B0.toInt()), llave).apply {
        val aire = dp(12)
        setPadding(aire, aire, aire, aire)
        background = fondo(0xFF2A1A1A.toInt(), 16f)
        foreground = alTocar(16f)
        filterTouchesWhenObscured = true
        setOnClickListener { llave.performClick() }
        seMarca(Switch::class.java) { llave.puesta }
    }
}

/** Un texto, en su caja. `tapado`: puntos, hasta tocar «Ver». */
fun Context.cajaDeTexto(dicho: String, tapado: Boolean): View {
    val caja = LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(16), dp(12), dp(16), dp(12))
        background = fondo(0xFF0D0D0D.toInt(), 16f)
    }
    val letras = texto(15f).apply { setLineSpacing(0f, 1.15f) }
    caja.addView(letras, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    if (!tapado) {
        letras.text = dicho
        return caja
    }
    letras.text = TAPADO
    letras.contentDescription = tx("Clave tapada", "Hidden password")
    val ver = texto(13f, NARANJA_CLARO).apply {
        text = tx("Ver", "Show")
        gravity = Gravity.CENTER
        minHeight = dp(48)
        setPadding(dp(16), 0, dp(16), 0)
        comoBoton()
    }
    ver.setOnClickListener {
        caja.removeView(ver)
        letras.contentDescription = null
        letras.text = dicho
    }
    // Ocupa los 48 que se tocan sin agrandar la caja.
    caja.addView(ver, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { setMargins(0, -dp(12), -dp(16), -dp(12)) })
    return caja
}

/** El número de un código de barras, grande para compararlo con el impreso. */
fun Context.cajaDeNumero(dicho: String): View = texto(22f, grueso = true, parte = Parte.TEXTO).deFuera(dicho).apply {
    fontFeatureSettings = "tnum"
    // Medio punto entre cifras y renglones de 28, por cada 22 de letra.
    letterSpacing = 0.5f / 22
    lineHeight = (textSize * 28 / 22).roundToInt()
    val aire = dp(16)
    setPadding(aire, aire, aire, aire)
    background = fondo(0xFF0D0D0D.toInt(), 16f)
}

/** Siempre los mismos puntos: no dicen cuánto mide la clave. */
private const val TAPADO = "••••••••••••"

/** Un texto que se toca, de 48 dp: «Ver la lista». */
fun Context.enlaceDeHoja(dicho: String, color: Int, accion: () -> Unit) = texto(13f, color, parte = Parte.TEXTO).apply {
    text = dicho
    gravity = Gravity.CENTER_VERTICAL
    minHeight = dp(48)
    comoBoton()
    setOnClickListener { accion() }
}

/** El botón naranja: lo que se espera que se toque. */
fun Context.botonPrincipal(dicho: String, accion: () -> Unit) = boton(dicho, accion = accion).apply {
    background = fondo(VOZ, 24f)
    setTextColor(0xFF000000.toInt())
}

/** Uno, o dos lado a lado; con la letra muy grande, uno debajo de otro. */
fun Context.botones(cuales: List<View>) = LinearLayout(this).apply {
    val enColumna = letraGrande
    orientation = if (enColumna) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
    for ((i, boton) in cuales.withIndex()) {
        val lugar = if (enColumna) LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT) else LinearLayout.LayoutParams(0, MATCH_PARENT, 1f)
        if (i > 0) if (enColumna) lugar.topMargin = dp(8) else lugar.marginStart = dp(8)
        addView(boton, lugar)
    }
}

/** Las fotos que se envían, en pequeño. Se piden a la app que las tiene, fuera del hilo de la pantalla y una sola vez. */
class Miniaturas(context: Context) {
    private val app = context.applicationContext
    private val pantalla = Handler(Looper.getMainLooper())
    private val listas = mutableMapOf<Uri, Bitmap>()

    fun fila(context: Context, uris: List<Uri>): View = LinearLayout(context).apply {
        val alto = context.dp(if (uris.size == 1) 200 else 88)
        for ((i, uri) in uris.withIndex()) {
            val sitio = ImageView(context).apply {
                background = context.fondo(0xFF262626.toInt(), 12f)
                clipToOutline = true
                scaleType = ImageView.ScaleType.CENTER
                setImageResource(R.drawable.ic_foto)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            addView(sitio, LinearLayout.LayoutParams(0, alto, 1f).apply { if (i > 0) marginStart = context.dp(8) })
            pedir(uri, alto * 2) {
                sitio.scaleType = ImageView.ScaleType.CENTER_CROP
                sitio.setImageBitmap(it)
            }
        }
    }

    private fun pedir(uri: Uri, lado: Int, alLlegar: (Bitmap) -> Unit) {
        listas[uri]?.let { return alLlegar(it) }
        thread(name = "miniatura") {
            val imagen = try {
                app.contentResolver.loadThumbnail(uri, Size(lado, lado), null)
            } catch (_: Exception) {
                // La entrega otra app: puede fallar de cualquier forma. Se queda el dibujo.
                return@thread
            }
            pantalla.post {
                listas[uri] = imagen
                alLlegar(imagen)
            }
        }
    }
}
