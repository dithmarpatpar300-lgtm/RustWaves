package pe.rustwaves

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.Typeface
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.text.style.StyleSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.Switch
import android.widget.TextView
import kotlin.concurrent.thread

/**
 * Una hoja al pie de la pantalla, sobre lo del envío. Lo de [caja] se desplaza
 * si no cabe; el título y [pie] quedan siempre a la vista.
 */
@SuppressLint("ViewConstructor")
abstract class HojaEnvio(context: Context, titulo: String, cerrar: () -> Unit) :
    // La barrita se dibuja en 24 dp y se toca en 48: tapa el alto del título.
    HojaDeLista(context, 48, cerrar, aire = 0) {
    protected val caja = pagina.dentro
    private val pie = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }

    init {
        nombre.text = titulo
        nombrar(tx("Cerrar", "Close"))
        pagina.poner(emptyList(), pie)
    }

    protected fun boton(dicho: String, principal: Boolean, accion: () -> Unit) {
        val boton = context.texto(14f, if (principal) 0xFF000000.toInt() else SUAVE, grueso = principal, parte = Parte.TEXTO).apply {
            text = dicho
            gravity = Gravity.CENTER
            if (principal) background = context.fondo(0xFFF2F2F2.toInt(), 24f)
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            setOnClickListener { accion() }
        }
        pie.addView(boton, MATCH_PARENT, context.dp(48))
    }
}

/** Antes del diálogo de Android, la primera vez: por qué habla de la pantalla. */
@SuppressLint("ViewConstructor")
class AntesDeEnviar(context: Context, seguir: () -> Unit, cerrar: () -> Unit) :
    HojaEnvio(context, tx("Antes de enviar", "Before you send"), cerrar) {
    init {
        val clave = tx("compartir la pantalla", "share your screen")
        val dicho = tx(
            "Android va a preguntar si quieres $clave. RustWaves solo toma el sonido: nunca la imagen, y no guarda nada.",
            "Android will ask if you want to $clave. RustWaves only takes the sound: never the picture, and it saves nothing.",
        )
        val linea = SpannableString(dicho)
        val desde = dicho.indexOf(clave)
        linea.setSpan(StyleSpan(Typeface.BOLD), desde, desde + clave.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        val texto = context.texto(13.5f, 0xFFCFCFCF.toInt()).apply {
            text = linea
            setLineSpacing(0f, 1.24f)
            setPadding(context.dp(6), 0, context.dp(6), context.dp(14))
        }
        caja.addView(texto, MATCH_PARENT, WRAP_CONTENT)
        boton(tx("Continuar", "Continue"), principal = true, seguir)
        boton(tx("Cancelar", "Cancel"), principal = false, cerrar)
    }
}

/** Una app de este celular. */
internal data class AppAqui(val paquete: String, val nombre: String, val reproductor: Boolean)

/** Cuándo se arman las filas de las demás apps, y cuáles. `todas`: las recordadas, si las hay. */
internal class LasDemas(var todas: List<AppAqui>?) {
    /** Se tocó «Ver todas las apps». */
    var pedidas = false

    /** Los paquetes que ya salen arriba; `null` si aún no se sabe. */
    var arriba: Set<String>? = null
    private var armadas: List<AppAqui>? = null

    /** Las que hay que armar ahora; `null` si no se pidieron, no llegaron o ya están así. */
    fun queArmar(): List<AppAqui>? {
        val puestas = arriba
        if (!pedidas || puestas == null) return null
        val tocan = todas?.filter { it.paquete !in puestas }
        if (tocan == armadas) return null
        armadas = tocan
        return tocan
    }
}

/** Si una casilla va marcada, recordando cómo se pintó. */
internal class Marca(private val toca: () -> Boolean) {
    private var pintada: Boolean? = null

    /** Cómo pintarla ahora; `null` si ya está así. */
    fun cambio(): Boolean? = toca().takeIf { it != pintada }?.also { pintada = it }
}

/** Qué se envía a la PC. Cada toque vale al momento, también enviando. */
@SuppressLint("ViewConstructor")
class ListaEnviar(context: Context, cerrar: () -> Unit) :
    HojaEnvio(context, tx("¿Qué envías a la PC?", "What do you send to the PC?"), cerrar) {
    /** Los reproductores y lo ya elegido; debajo, las demás si se piden. */
    private val cortas = columna()
    private val demas = columna()
    private val lasDemas = LasDemas(recordadas)

    private class Casilla(val donde: LinearLayout, val vista: TextView, val marca: Marca)

    private val casillas = mutableListOf<Casilla>()

    init {
        val todo = Bloque(context)
        casilla(todo, tx("Todo el sonido", "All the sound"), tx("Lo que suene en este celular", "Whatever plays on this phone"), RadioButton::class.java, { Ajustes.todo }) {
            Ajustes.todo = true
        }
        bloque(todo)

        val apps = Bloque(context)
        apps.addView(cortas, MATCH_PARENT, WRAP_CONTENT)
        val ver = context.texto(14f, NARANJA_CLARO).apply {
            text = tx("Ver todas las apps", "See all apps")
            gravity = Gravity.CENTER_VERTICAL
            minHeight = context.dp(52)
            filterTouchesWhenObscured = true
            setOnClickListener {
                crecer {
                    visibility = GONE
                    demas.visibility = VISIBLE
                    lasDemas.pedidas = true
                    lasDemas.queArmar()?.let(::armar)
                }
            }
        }
        apps.addView(ver, MATCH_PARENT, WRAP_CONTENT)
        demas.visibility = GONE
        apps.addView(demas, MATCH_PARENT, WRAP_CONTENT)
        bloque(apps)

        val silencio = Bloque(context)
        val llave = Llave(context, Ajustes.silenciar) { Ajustes.silenciar = it }
        val nota = if (Enlace.sabeVolumen == 1) {
            tx(
                "Suena solo en la PC. Las teclas de volumen suben y bajan la PC.",
                "Plays only on the PC. The volume keys turn the PC up and down.",
            )
        } else {
            tx("Suena solo en la PC", "Plays only on the PC")
        }
        fila(silencio, tx("Silenciar este celular", "Mute this phone"), nota, llave).apply {
            seMarca(Switch::class.java) { Ajustes.silenciar }
            setOnClickListener { llave.performClick() }
        }
        bloque(silencio)

        boton(tx("Listo", "Done"), principal = false, cerrar)
        pintar()
        cargar(Ajustes.apps)
    }

    /** Preguntar los nombres tarda: va en su hilo y las filas llegan al estar. */
    private fun cargar(elegidas: Set<String>) {
        val paquetes = context.packageManager
        thread(name = "apps") {
            fun app(info: ApplicationInfo, reproductor: Boolean) =
                AppAqui(info.packageName, paquetes.getApplicationLabel(info).toString(), reproductor)
            val reproductores = paquetes.queryIntentServices(Intent("android.media.browse.MediaBrowserService"), 0)
                .map { it.serviceInfo.applicationInfo }
                .distinctBy { it.packageName }
                // Sin icono es una pieza del sistema, como el Bluetooth, y no un reproductor.
                .filter { it.packageName != context.packageName && paquetes.getLaunchIntentForPackage(it.packageName) != null }
            val suenan = reproductores.map { it.packageName }.toSet()
            val puestas = (elegidas - suenan).mapNotNull {
                try {
                    paquetes.getApplicationInfo(it, 0)
                } catch (_: PackageManager.NameNotFoundException) {
                    null
                }
            }
            val primeras = reproductores.map { app(it, true) } + puestas.map { app(it, false) }
            post {
                alSoltar {
                    lasDemas.arriba = primeras.map { it.paquete }.toSet()
                    crecer(soloSiCrece = true) {
                        for (app in primeras.sortedBy { it.nombre.lowercase() }) fila(cortas, app)
                        // Si ya se pidieron, las recordadas salen con ellas.
                        lasDemas.queArmar()?.let(::armar)
                    }
                    pintar()
                }
            }

            // Con las de arriba también: la próxima vez pueden no estar elegidas.
            val todas = paquetes.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
                .map { it.activityInfo.applicationInfo }
                .distinctBy { it.packageName }
                .filter { it.packageName != context.packageName }
                .map { app(it, false) }
                .sortedBy { it.nombre.lowercase() }
            recordadas = todas
            post {
                alSoltar {
                    lasDemas.todas = todas
                    // Si ya se pidieron, aparecen al llegar.
                    lasDemas.queArmar()?.let { apps -> crecer(soloSiCrece = true) { armar(apps) } }
                }
            }
        }
    }

    /** Pone las demás en lugar de las que hubiera. */
    private fun armar(apps: List<AppAqui>) {
        demas.removeAllViews()
        casillas.removeAll { it.donde === demas }
        for (app in apps) fila(demas, app)
        pintar()
    }

    private fun fila(donde: LinearLayout, app: AppAqui) {
        val nota = if (app.reproductor) tx("Reproductor", "Player") else null
        casilla(donde, app.nombre, nota, CheckBox::class.java, { !Ajustes.todo && app.paquete in Ajustes.apps }) {
            // Desde «Todo», marcar una app es querer solo esa.
            val antes = if (Ajustes.todo) emptySet() else Ajustes.apps
            Ajustes.apps = if (app.paquete in antes) antes - app.paquete else antes + app.paquete
            Ajustes.todo = false
        }
        // «Ver todas las apps» va detrás de las primeras.
        if (donde === cortas) raya(donde)
    }

    private fun pintar() {
        for (casilla in casillas) {
            val si = casilla.marca.cambio() ?: continue
            casilla.vista.text = if (si) "✓" else ""
            casilla.vista.background =
                if (si) context.fondo(0xFFF2F2F2.toInt(), 6f) else context.fondo(0x00000000, 6f, 0xFF666666.toInt())
        }
    }

    // --- Las piezas. ---

    private fun columna() = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }

    private fun bloque(dentro: Bloque) {
        dentro.setPadding(context.dp(16), 0, context.dp(16), 0)
        caja.addView(dentro, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(8) })
    }

    private fun raya(donde: LinearLayout) =
        donde.addView(View(context).apply { setBackgroundColor(RAYA) }, MATCH_PARENT, context.dp(1))

    private fun casilla(
        donde: LinearLayout,
        nombre: String,
        nota: String?,
        clase: Class<*>,
        marcada: () -> Boolean,
        tocar: () -> Unit,
    ) {
        val casilla = context.texto(13f, 0xFF000000.toInt(), grueso = true).apply {
            hasta(13f)
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(context.dp(20), context.dp(20))
        }
        casillas += Casilla(donde, casilla, Marca(marcada))
        if (donde === demas && donde.childCount > 0) raya(donde)
        fila(donde, nombre, nota, casilla).apply {
            seMarca(clase, marcada)
            setOnClickListener {
                tocar()
                pintar()
                Envio.cambiarFuente(context)
            }
        }
    }

    /** `mando` solo se ve: se toca la fila entera, y es ella la que dice su estado. */
    private fun fila(donde: LinearLayout, nombre: String, nota: String?, mando: View) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(52)
        filterTouchesWhenObscured = true
        val textos = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, context.dp(7), 0, context.dp(7))
            addView(context.texto(14f).apply {
                text = nombre
                isSingleLine = true
                ellipsize = TextUtils.TruncateAt.END
            }, MATCH_PARENT, WRAP_CONTENT)
            if (nota != null) {
                addView(
                    context.texto(12f, SUAVE).apply { text = nota },
                    LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(3) },
                )
            }
        }
        mando.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(10) })
        addView(mando)
        donde.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    private companion object {
        /** Todas las apps que se abren aquí, mientras viva la app. Cada hoja las refresca. */
        @Volatile var recordadas: List<AppAqui>? = null
    }
}
