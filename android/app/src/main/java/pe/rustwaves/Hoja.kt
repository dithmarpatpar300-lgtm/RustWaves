package pe.rustwaves

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout

/**
 * Los ajustes: una portada que dice cómo está todo y una página por tema. Lo de
 * la voz se comparte con la PC; sin conexión se ve apagado.
 */
@SuppressLint("ViewConstructor")
class Hoja(context: Context, private val acciones: Acciones) :
    HojaPaginas(context, Pagina.AJUSTES, acciones::cerrarHoja) {
    interface Acciones {
        fun cerrarHoja()
        fun olvidar()
        fun otraPc()
        fun cambioIdioma()
        fun cambioAjustes()
        fun cambioLetras()
        fun abrirFuente()
        fun pedirCercanos()

        /** Sigue siempre, se puedan dar avisos o no. Si ya dijo que no, no se vuelve a preguntar. */
        fun trasPedirAvisos(accion: () -> Unit)
    }

    /** Cuándo se preguntó por olvidar; 0 si no se está preguntando. */
    private var pregunta = 0L

    /** «Ajuste fino», desplegado. */
    private var fino = false

    /** La flecha de «Ajuste fino» acaba de cambiar. */
    private var gira = false

    /** El bloque de «Ajuste fino», para dejarlo a la vista al desplegarlo. */
    private var suBloque: View? = null

    /** La parte abierta en «Por partes», y la que acaba de abrirse o cerrarse. */
    private var abierta: Parte? = Parte.TITULOS
    private var girada: Parte? = null

    /** Para qué parte se eligen «Tus fuentes», y si lo último que se abrió no sirve. */
    private var suParte = Parte.TITULOS
    private var mala = false
    private val deshacer = Deshacer()
    private val barras = mutableListOf<Deslizante>()
    private val acerca = Acerca(context) { crecer { rehacer() } }

    init {
        abrir()
    }

    private fun conectado() = Enlace.estado == Nativo.CONECTADO

    /** La PC es de antes: no sabe limpiar la voz ni acercarla. */
    private fun pcVieja() = conectado() && !Enlace.mejora

    override fun clave(): Any = when (pagina) {
        Pagina.ACERCA -> acerca.clave()
        // Hace cuánto se supo solo se dice en horas.
        Pagina.DESDE_PC -> listOf(
            conectado(), puedeTocarMusica(), Boveda(context).musica, Boveda(context).recibir, Enlace.pc == null, Obediencia.conTitulo,
            Enlace.pcAnteriorA(SABE_MANEJAR), Enlace.pcAnteriorA(SABE_TITULOS),
            Ajustes.ingles, Ajustes.letras, OidoAparatos.conPermiso(context),
            Enlace.baterias.map { it.copy(hace = it.hace / 60) },
        )
        else -> listOf(
            Ajustes.voz, conectado(), Enlace.mejora, Enlace.pc, Ajustes.ingles, Ajustes.luz, pregunta != 0L, fino, porBluetooth(),
            deshacer.hay, Actualizar.nueva, Ajustes.botonPuesto, conTarjeta(), Ajustes.letras, abierta,
            TusFuentes.todas, mala, Boveda(context).musica,
        )
    }

    /** Solo con el permiso de la PC. Encendida y sin señal se sigue viendo, para poder apagarla. */
    private fun conTarjeta(): Boolean {
        val permiso = Enlace.control?.permiso ?: -1
        return permiso == 1 || permiso < 0 && Ajustes.tarjeta
    }

    /** Si la voz entra, o entrará, por un Bluetooth. */
    private fun porBluetooth(): Boolean {
        val enUso = Enlace.enUso
        val clase = if (Enlace.hablando && enUso >= 0) enUso else Enlace.eleccion(context) and 3
        return clase == Nativo.BLUETOOTH
    }

    override fun ocupada() = barras.any { it.sujeta }

    /** Un resbalón al contestar no cierra la pregunta de «Olvidar». */
    override fun sujeta() = pregunta != 0L

    override fun mirar() {
        deshacer.mirar(Ajustes.voz, conectado())
        super.mirar()
    }

    override fun avanzar() {
        if (pagina == Pagina.ACERCA) acerca.avanzar()
    }

    override fun contenido(): Contenido {
        barras.clear()
        if (pagina != Pagina.CONEXION) pregunta = 0L
        // Se enseña lo que de verdad se le hace a la voz.
        val voz = Ajustes.voz.protegida()
        return when (pagina) {
            Pagina.VOZ -> comoSuena(voz)
            Pagina.RUIDO -> ruido(voz)
            Pagina.EFECTOS -> efectos(voz)
            Pagina.CONEXION -> conexion(voz)
            Pagina.PANTALLA -> pantalla()
            Pagina.LETRAS -> letras()
            Pagina.PARTES -> partes()
            Pagina.TUYAS -> tusFuentes()
            Pagina.DESDE_PC -> desdeLaPc()
            Pagina.CERCANOS -> cercanos()
            Pagina.ACERCA -> acerca.contenido()
            else -> portada(voz)
        }
    }

    // --- La portada. ---

    private fun portada(voz: Voz): Contenido {
        val deRuido = when {
            voz.limpiar -> tx("Limpia mientras hablas", "Cleans up while you talk")
            voz.ruido == 0 -> tx("Sin quitar ruido", "Noise not removed")
            else -> tx("Límite de ruido: ", "Noise limit: ") + "${voz.ruido}%"
        }
        val efecto = nombresDeEfectos().getOrNull(voz.efecto)?.first
        val deEfecto = if (voz.efecto == 0 || efecto == null) tx("Sin efecto", "No effect") else efecto
        val calidad = calidades()[voz.calidad.coerceIn(0, 2)].lowercase()
        val fichas = listOf(
            ficha(
                Pagina.VOZ, R.drawable.ic_mic, nombreVoz(),
                "${perfiles()[voz.perfil.coerceIn(0, 2)].first} · " + tx("volumen", "volume") + " ${voz.volumen}%",
            ),
            ficha(Pagina.RUIDO, R.drawable.ic_ruido, nombreRuido(), deRuido),
            ficha(Pagina.EFECTOS, R.drawable.ic_efecto, nombreEfectos(), deEfecto),
            ficha(
                Pagina.CONEXION, R.drawable.ic_conexion, nombreConexion(),
                "${respuestas()[voz.respuesta.coerceIn(0, 2)].first} · " + tx("calidad $calidad", "$calidad quality"),
            ),
        )
        val porFila = if (context.letraGrande) 1 else 2
        val rejilla = context.columna()
        for ((n, par) in fichas.chunked(porFila).withIndex()) {
            val fila = LinearLayout(context)
            for ((i, una) in par.withIndex()) {
                fila.addView(una, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f).apply { if (i > 0) marginStart = context.dp(8) })
            }
            rejilla.addView(fila, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { if (n > 0) topMargin = context.dp(8) })
        }
        val nueva = Actualizar.nueva
        val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName
        val alcance = if (conectado()) Alcance.COMPARTIDO.dicho() else tx("Conéctate para cambiarlos", "Connect to change them")
        return Contenido(
            tx("Ajustes", "Settings"),
            listOfNotNull(
                rotulo(tx("Tu voz", "Your voice"), Alcance.COMPARTIDO.icono, alcance, 0),
                rejilla,
                rotulo("RustWaves", Alcance.PROPIO.icono, Alcance.PROPIO.dicho(), 12),
                ficha(
                    Pagina.PANTALLA, R.drawable.ic_idioma, nombrePantalla(),
                    tx("Español", "English") + " · " +
                        if (Ajustes.luz) tx("con luz al hablar", "glow while talking") else tx("sin luz al hablar", "no glow"),
                    ancha = true,
                ),
                ficha(Pagina.LETRAS, R.drawable.ic_letras, nombreLetras(), comoLetras(), ancha = true),
                ficha(
                    Pagina.DESDE_PC, R.drawable.ic_pc, nombreDesdeLaPc(),
                    if (Boveda(context).musica) tx("Encendido", "On") else tx("Apagado", "Off"),
                    ancha = true,
                ),
                botonRapido(),
                if (conTarjeta()) tarjeta() else null,
                ficha(
                    Pagina.ACERCA, R.drawable.ic_info, Acerca.titulo(),
                    if (nueva.isEmpty()) {
                        tx("Versión", "Version") + " $version"
                    } else {
                        tx("Hay una versión nueva: ", "There is a new version: ") + nueva
                    },
                    ancha = true,
                    punto = nueva.isNotEmpty(),
                ),
            ),
        )
    }

    /** El nombre de una parte de la portada y a quién le cambia. */
    private fun rotulo(nombre: String, icono: Int, alcance: String, arriba: Int) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        // Con la letra muy grande no caben lado a lado.
        if (context.letraGrande) {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.START
        }
        minimumHeight = context.dp(20)
        setPadding(context.dp(8), 0, context.dp(8), 0)
        val peso = if (context.letraGrande) LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT) else LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
        val titulo = context.texto(14f, grueso = true).apply {
            text = nombre
            isAccessibilityHeading = true
        }
        addView(titulo, peso)
        val dicho = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(context.icono(icono, 14))
            addView(context.nota(alcance), LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(6) })
        }
        addView(dicho)
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            topMargin = context.dp(arriba)
            bottomMargin = context.dp(8)
        }
    }

    /** Una entrada de la portada: qué es y cómo está ahora. */
    private fun ficha(
        a: Pagina,
        icono: Int,
        nombre: String,
        como: String,
        ancha: Boolean = false,
        punto: Boolean = false,
    ): View {
        val enFila = ancha || context.letraGrande
        val dibujo = context.icono(icono, 24, 0xFFCFCFCF.toInt())
        val textos = context.columna().apply {
            addView(context.texto(15f, grueso = true).apply { text = nombre }, MATCH_PARENT, WRAP_CONTENT)
            addView(context.nota(como), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(4) })
        }
        val dentro = LinearLayout(context).apply {
            if (enFila) {
                gravity = Gravity.CENTER_VERTICAL
                val alto = context.dp(if (ancha) 12 else 16)
                setPadding(context.dp(16), alto, context.dp(if (ancha) 40 else 16), alto)
                addView(dibujo)
                addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(16) })
            } else {
                orientation = LinearLayout.VERTICAL
                setPadding(context.dp(16), context.dp(16), context.dp(16), context.dp(16))
                addView(dibujo)
                // El icono arriba y los textos abajo.
                addView(View(context), LinearLayout.LayoutParams(0, context.dp(12), 1f))
                addView(textos, MATCH_PARENT, WRAP_CONTENT)
            }
            minimumHeight = context.dp(if (ancha) 72 else if (enFila) 0 else 128)
        }
        return FrameLayout(context).apply {
            tag = a
            background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
            foreground = context.alTocar(20f)
            addView(dentro, MATCH_PARENT, MATCH_PARENT)
            if (punto) {
                val lugar = FrameLayout.LayoutParams(context.dp(10), context.dp(10), Gravity.END or Gravity.CENTER_VERTICAL)
                addView(context.puntoDeNueva(), lugar.apply { marginEnd = context.dp(16) })
            }
            // Ningún toque vale con otra app dibujada encima.
            filterTouchesWhenObscured = true
            setOnClickListener {
                if (a == Pagina.ACERCA) acerca.entrar()
                ir(a)
            }
        }
    }

    /** No lleva a otra página: dice si el botón rápido está puesto y, si Android deja, lo ofrece. */
    private fun botonRapido() = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(72)
        background = context.fondo(0xFF000000.toInt(), 20f, RAYA)
        setPadding(context.dp(16), context.dp(12), context.dp(16), context.dp(12))
        addView(context.icono(R.drawable.ic_mic, 24, 0xFFCFCFCF.toInt()))
        val puesto = Ajustes.botonPuesto
        val como = when {
            puesto -> tx("Puesto en la barra del celular", "Added to quick settings")
            Build.VERSION.SDK_INT >= 33 -> tx("En la barra del celular", "In quick settings")
            else -> tx("Edita la barra del celular y arrastra RustWaves", "Edit quick settings and drag RustWaves in")
        }
        val textos = context.columna().apply {
            addView(context.texto(15f, grueso = true).apply { text = tx("Botón rápido", "Quick button") }, MATCH_PARENT, WRAP_CONTENT)
            addView(context.nota(como), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(4) })
        }
        addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(16) })
        if (puesto) {
            addView(context.icono(R.drawable.ic_bien, 20, 0xFF3DDC84.toInt()))
        } else if (Build.VERSION.SDK_INT >= 33) {
            val anadir = context.botonCorto(tx("Añadir", "Add")) { BotonRapido.anadir(context) }
            (anadir.layoutParams as LinearLayout.LayoutParams).marginStart = context.dp(10)
            addView(anadir)
        }
    }

    /** La música de la PC en la barra del sistema. La pone la pantalla cuando algo suena. */
    private fun tarjeta(): View {
        val como = if (Mando.seVe(context)) {
            tx("Sigue conectado aunque salgas de la app. Gasta algo de batería.", "Stays connected when you leave the app. Uses some battery.")
        } else {
            tx("Apagaste sus avisos en Android: así no se ve.", "You turned off its notifications in Android, so it won't show.")
        }
        val llave = context.filaLlave(tx("Música de la PC en la barra del sistema", "PC music in the system bar"), como, Ajustes.tarjeta) {
            Ajustes.tarjeta = it
            if (it) Mando.abierta() else Mando.apagar(context)
        }
        return context.bloque(listOf(llave))
    }

    // --- Lo de la voz. ---

    private fun comoSuena(voz: Voz): Contenido {
        val perfiles = Aros(context, perfiles(), voz.perfil) { elegido ->
            val antes = Ajustes.voz
            Enlace.pedir(Voz.PERFIL, antes.copy(perfil = elegido))
            deshacer.eligio(antes, Ajustes.voz)
        }
        // Mover un ajuste suelto pasa a «Mi ajuste».
        val suelto = { perfiles.marcar(Deshacer.PROPIO) }
        val volumen = barra(
            tx("Volumen", "Volume"),
            tx(
                "En 50% suena como la capta el celular. Si la voz se rompe, bájalo.",
                "At 50% it sounds as the phone hears it. If your voice breaks up, turn it down.",
            ),
            voz.volumen,
        ) {
            Enlace.pedir(Voz.VOLUMEN, Ajustes.voz.copy(volumen = it))
            suelto()
        }
        val deLejos = if (voz.cruda) {
            val captura = capturas()[voz.captura.coerceIn(0, 2)]
            tx("Con «$captura» sube menos, para que no pite.", "With “$captura” it raises less, to avoid howling.")
        } else {
            tx("Para hablar lejos del celular, o si te oyen bajito.", "For talking away from the phone, or if you sound quiet.")
        }
        val notas = listOf(
            tx("Tu voz sale como la capta el celular.", "Your voice comes out as the phone hears it."),
            tx("Sube lo que dices bajito y baja los gritos.", "Raises quiet words and lowers shouts."),
            deLejos,
        )
        val nivelar = context.grupo(
            tx("Igualar la voz", "Even out the voice"),
            listOf(tx("No", "Off"), tx("Normal", "Normal"), tx("De lejos", "Far away")),
            voz.nivel,
            { it != 2 || !pcVieja() },
            notas = { notas[it] },
        ) {
            Enlace.pedir(Voz.NIVELAR or Voz.LEJOS, Ajustes.voz.copy(nivelar = it > 0, lejos = it == 2))
            suelto()
        }
        if (pcVieja()) {
            nivelar.anotar(tx("«De lejos»: actualiza RustWaves en la PC para usarlo.", "“Far away”: update RustWaves on the PC to use it."))
        }
        return Contenido(
            nombreVoz(),
            listOfNotNull(
                aviso(),
                deLaVoz(perfiles.filas),
                if (deshacer.hay) barraDeDeshacer(voz) else null,
                deLaVoz(listOf(volumen, nivelar), ultimo = true),
            ),
        )
    }

    private fun barraDeDeshacer(voz: Voz) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(56)
        background = context.fondo(0x14FFFFFF, 20f)
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        val cual = perfiles()[voz.perfil.coerceIn(0, 2)].first
        val dicho = context.nota(tx("«$cual» cambió tus ajustes.", "“$cual” changed your settings."), 0xFFFFFFFF.toInt(), 13f)
        val boton = context.botonCorto(tx("Deshacer", "Undo")) {
            deshacer.pedido()?.let { (campos, antes) -> Enlace.pedir(campos, antes) }
            crecer { rehacer() }
        }
        if (context.letraGrande) {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.START
            setPadding(context.dp(16), context.dp(12), context.dp(16), context.dp(12))
            addView(dicho)
            addView(boton)
        } else {
            setPadding(context.dp(16), context.dp(4), context.dp(8), context.dp(4))
            addView(dicho, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = context.dp(12) })
            addView(boton)
        }
    }

    /** Una línea ámbar al pie de un grupo. */
    private fun LinearLayout.anotar(dicho: String) =
        addView(context.nota(dicho, OJO), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            topMargin = context.dp(6)
            bottomMargin = context.dp(2)
        })

    private fun limpiar(voz: Voz): View {
        val titulo = tx("Limpiar mientras hablas", "Clean up while you talk")
        if (voz.lejos) {
            val porque = tx("Puesto por «De lejos», en «Cómo suena tu voz».", "Turned on by “Far away”, in “How your voice sounds”.")
            return context.fila(titulo, porque, valor = tx("puesto", "on"))
        }
        val nota = if (pcVieja()) {
            tx("Actualiza RustWaves en la PC para usarlo.", "Update RustWaves on the PC to use it.")
        } else {
            tx("Quita ventiladores y calle. Puede cambiar un poco tu voz.", "Removes fans and street noise. May change your voice a little.")
        }
        return context.filaLlave(titulo, nota, voz.limpiar) { Enlace.pedir(Voz.LIMPIAR, Ajustes.voz.copy(limpiar = it)) }.apply {
            if (pcVieja()) {
                alpha = 0.55f
                apagar()
            }
        }
    }

    private fun ruido(voz: Voz): Contenido {
        val fondo = barra(
            tx("Quitar ruido de fondo", "Remove background noise"),
            tx("Si se come tus palabras, bájalo.", "If it eats your words, turn it down."),
            voz.ruido,
            if (voz.cruda) Voz.RUIDO_MINIMO else 0,
        ) { Enlace.pedir(Voz.RUIDO, Ajustes.voz.copy(ruido = it)) }

        // Con captura cruda «No» queda apagado.
        val puede = { i: Int -> !voz.cruda || i != 0 }
        val cuanto = listOf(tx("No", "Off"), tx("Poco", "Low"), tx("Medio", "Medium"), tx("Mucho", "High"))
        val graves = context.grupo(
            tx("Quitar zumbidos graves", "Remove low hum"),
            cuanto,
            voz.graves,
            puede,
            listOf("", "80 Hz", "100 Hz", "150 Hz")[voz.graves.coerceIn(0, 3)],
            { tx("Golpes en la mesa, aire y motores.", "Desk bumps, air and engines.") },
        ) { Enlace.pedir(Voz.GRAVES, Ajustes.voz.copy(graves = it)) }
        val agudos = context.grupo(
            tx("Quitar siseo", "Remove hiss"),
            cuanto,
            AGUDOS.indexOf(voz.agudos),
            puede,
            listOf("", "8 kHz", "12 kHz", "16 kHz")[voz.agudos.coerceIn(0, 3)],
            { tx("Con mucho, la voz se oye más apagada.", "With a lot of it, your voice sounds duller.") },
        ) { Enlace.pedir(Voz.AGUDOS, Ajustes.voz.copy(agudos = AGUDOS[it])) }
        val limitador = context.fila(
            tx("Limitador", "Limiter"),
            tx("Frena los picos antes de que suenen en la PC.", "Holds back peaks before they play on the PC."),
            valor = tx("siempre puesto", "always on"),
        )
        val plegable = context.fila(
            tx("Ajuste fino", "Fine tuning"),
            tx("Zumbidos, siseo y picos", "Hum, hiss and peaks"),
            mando = context.flecha(fino, gira),
        ) {
            fino = !fino
            gira = true
            crecer { rehacer() }
            gira = false
            if (fino) suBloque?.let(::dejarVer)
        }
        val bloqueFino = deLaVoz(listOf(plegable) + if (fino) listOf(graves, agudos, limitador) else emptyList(), ultimo = true)
        suBloque = bloqueFino
        return Contenido(
            nombreRuido(),
            listOfNotNull(
                aviso(),
                deLaVoz(listOf(limpiar(voz))),
                deLaVoz(listOf(fondo, captura(voz))),
                deLaVoz(listOf(pitidos(voz))),
                bloqueFino,
            ),
        )
    }

    private fun captura(voz: Voz): View {
        val sinTratar = context.getSystemService(AudioManager::class.java)
            .getProperty(AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED) == "true"
        // Por Bluetooth, «Sin tratar» entrega solo silencio: se usa «Natural».
        val porBluetooth = porBluetooth()
        val porque = when {
            !sinTratar -> "\n" + tx("Sin tratar: tu celular no lo permite.", "Raw: your phone doesn't allow it.")
            porBluetooth -> "\n" + tx("Sin tratar: no va con Bluetooth.", "Raw: doesn't work over Bluetooth.")
            else -> ""
        }
        val notas = listOf(
            tx("El celular quita el eco y parte del ruido.", "The phone removes echo and some of the noise."),
            tx("Con menos filtros del celular.", "With fewer phone filters."),
            tx("Como entra al micrófono, sin filtros.", "As it enters the microphone, no filters."),
        )
        val grupo = context.grupo(
            tx("Cómo te oye el celular", "How the phone hears you"),
            capturas(),
            if (porBluetooth && voz.captura == Voz.SIN_TRATAR) Voz.NATURAL else voz.captura.coerceIn(0, 2),
            { it != Voz.SIN_TRATAR || sinTratar && !porBluetooth },
            notas = { notas[it] + porque },
        ) { Enlace.pedir(Voz.CAPTURA, Ajustes.voz.copy(captura = it)) }
        if (voz.cruda) {
            grupo.anotar(tx("Protección contra pitidos puesta: ruido desde 20%.", "Howling protection is on: noise from 20%."))
        }
        return grupo
    }

    private fun pitidos(voz: Voz) = context.columna().apply {
        setPadding(0, context.dp(14), 0, context.dp(14))
        fun junto(arriba: Int) = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(arriba) }
        addView(context.texto(14f).apply { text = tx("Apagar pitidos", "Stop howling") }, junto(0))
        val pasa = tx(
            "Pasa cuando el celular oye al altavoz. Usa audífonos o aleja el celular del altavoz.",
            "It happens when the phone hears the speaker. Use headphones or move the phone away from the speaker.",
        )
        addView(context.nota(pasa), junto(8))
        val selector = Segmento(context, listOf(tx("Suave", "Gentle"), tx("Firme", "Firm")), voz.acople) {
            Enlace.pedir(Voz.ACOPLE, Ajustes.voz.copy(acople = it))
        }
        if (!voz.cruda) {
            selector.alpha = 0.55f
            selector.apagar()
        }
        // El selector ya deja 4 dp arriba y abajo.
        addView(selector, junto(4))
        val nota = when {
            !voz.cruda -> tx("Con «Limpia» lo hace el celular.", "With “Clean”, the phone does it.")
            voz.acople == 1 -> tx("También los más graves, y antes.", "Lower ones too, and sooner.")
            else -> tx("Solo los pitidos agudos.", "Only high howls.")
        }
        addView(context.nota(nota), junto(4))
    }

    private fun efectos(voz: Voz): Contenido {
        val aros = Aros(context, nombresDeEfectos(), voz.efecto) { Enlace.pedir(Voz.EFECTO, Ajustes.voz.copy(efecto = it)) }
        return Contenido(nombreEfectos(), listOfNotNull(aviso(), deLaVoz(aros.filas, ultimo = true)))
    }

    private fun conexion(voz: Voz): Contenido {
        val titulo = context.texto(14f, grueso = true).apply {
            text = tx("¿Menos retraso o menos cortes?", "Less delay or fewer dropouts?")
            isAccessibilityHeading = true
            setPadding(context.dp(8), context.dp(4), context.dp(8), 0)
        }
        val aros = Aros(context, respuestas(), voz.respuesta) { Enlace.pedir(Voz.RESPUESTA, Ajustes.voz.copy(respuesta = it)) }
        val notas = listOf(
            tx("Ocupa menos wifi, con menos detalle.", "Uses less Wi-Fi, with less detail."),
            tx("Equilibra detalle y wifi.", "Balances detail and Wi-Fi."),
            tx("Más detalle; ocupa más wifi.", "More detail; uses more Wi-Fi."),
        )
        val calidad = context.grupo(
            tx("Calidad del sonido", "Sound quality"),
            calidades(),
            voz.calidad.coerceIn(0, 2),
            notas = { notas[it] },
        ) { Enlace.pedir(Voz.CALIDAD, Ajustes.voz.copy(calidad = it)) }
        val deVoz = listOfNotNull(aviso(), titulo, deLaVoz(aros.filas), deLaVoz(listOf(calidad), ultimo = true))
        val suya = context.bloque(pc())
        // Sin conexión, lo que sí se puede tocar va primero.
        return Contenido(nombreConexion(), if (conectado()) deVoz + suya else listOf(suya) + deVoz)
    }

    private fun pc(): List<View> {
        val leer = { context.botonCorto(tx("Leer QR", "Scan QR")) { acciones.otraPc() } }
        val direccion = Enlace.pc?.substringAfter(' ')?.substringBeforeLast(':')
            ?: return listOf(context.fila(tx("Sin PC emparejada", "No paired PC"), mando = leer()))
        if (pregunta != 0L) {
            val dicha = context.fila(
                tx("¿Olvidar esta PC?", "Forget this PC?"),
                tx("Para volver a usarla tendrás que leer su código.", "To use it again you'll have to scan its code."),
            )
            val dejar = context.boton(tx("Cancelar", "Cancel")) {
                pregunta = 0L
                crecer { rehacer() }
            }
            val olvidar = context.boton(tx("Olvidar", "Forget"), Tono.ROJO) {
                // Un doble toque no olvida sin haber leído la pregunta.
                if (SystemClock.elapsedRealtime() - pregunta >= 500) acciones.olvidar()
            }
            return listOf(dicha, par(dejar, olvidar).apply { setPadding(0, context.dp(12), 0, context.dp(16)) })
        }
        val olvidar = context.botonCorto(tx("Olvidar", "Forget")) {
            pregunta = SystemClock.elapsedRealtime()
            crecer { rehacer() }
        }
        val estado = if (conectado()) tx("conectada", "connected") else tx("buscándola", "looking for it")
        return listOf(
            context.fila(tx("PC emparejada", "Paired PC"), context.codigo(direccion, " · $estado"), mando = olvidar),
            context.fila(
                tx("Emparejar otra PC", "Pair another PC"),
                tx("Apaga el micrófono y el sonido.", "Turns off the microphone and the sound."),
                mando = leer(),
            ),
        )
    }

    // --- Lo de este celular. ---

    private fun pantalla(): Contenido {
        val piezas = listOf(
            context.grupo(tx("Idioma", "Language"), listOf("Español", "English"), if (Ajustes.ingles) 1 else 0) {
                Ajustes.ingles = it == 1
                acciones.cambioIdioma()
            },
            context.filaLlave(
                tx("Pantalla siempre encendida", "Keep screen on"),
                tx("Gasta más batería.", "Uses more battery."),
                Ajustes.pantalla,
            ) {
                Ajustes.pantalla = it
                acciones.cambioAjustes()
            },
            context.filaLlave(
                tx("Luz al hablar", "Glow while talking"),
                tx("El fondo se ilumina con tu voz.", "The background lights up with your voice."),
                Ajustes.luz,
            ) {
                Ajustes.luz = it
                acciones.cambioAjustes()
            },
            context.filaLlave(
                tx("Bordes que bailan", "Dancing borders"),
                tx("Los recuadros se mueven con el sonido.", "The boxes move with the sound."),
                Ajustes.bordes,
            ) {
                Ajustes.bordes = it
                acciones.cambioAjustes()
            },
            context.grupo(
                tx("Reacción de la onda", "Wave reaction"),
                listOf(tx("Suave", "Calm"), tx("Normal", "Normal"), tx("Viva", "Lively")),
                Ajustes.reaccion,
                notas = { tx("Con cuánta prisa sigue a tu voz.", "How quickly it follows your voice.") },
            ) { Ajustes.reaccion = it },
        )
        return Contenido(nombrePantalla(), listOf(context.bloque(piezas, Alcance.PROPIO)))
    }

    private fun poner(letras: Letras) {
        Ajustes.letras = letras
        acciones.cambioLetras()
    }

    private fun comoLetras() = estilos()[Ajustes.letras.elegida].first

    private fun letras(): Contenido {
        val aros = Aros(context, estilos(), Ajustes.letras.elegida) {
            poner(if (it == 2) Ajustes.letras.tuya() else Ajustes.letras.conEstilo(serifa = it == 1))
        }
        val cambiar = context.botonCorto(tx("Cambiarlo", "Change it")) {
            try {
                context.startActivity(Intent(Settings.ACTION_DISPLAY_SETTINGS))
            } catch (_: ActivityNotFoundException) {
                // Sin esos ajustes no hay a dónde ir.
            }
        }
        val porPartes = context.fila(
            tx("Ajustar por partes", "Adjust by part"),
            tx("Fuente, tamaño, grosor y cursiva", "Font, size, weight and italics"),
            mando = context.icono(R.drawable.ic_siguiente, 18, SUAVE),
        ) { ir(Pagina.PARTES) }
        porPartes.tag = Pagina.PARTES
        val tamano = context.fila(
            tx("Tamaño", "Size"), tx("Sigue al de tu celular.", "Follows your phone's setting."), mando = cambiar,
        )
        return Contenido(
            nombreLetras(),
            listOf(context.bloque(aros.filas, Alcance.PROPIO), context.bloque(listOf(tamano, porPartes))),
        )
    }

    private fun partes(): Contenido {
        val deFabrica = context.boton(tx("Volver a lo de fábrica", "Reset to defaults")) {
            poner(Ajustes.letras.deFabrica())
        }
        return Contenido(
            tx("Por partes", "By part"),
            Parte.entries.map { context.bloque(parte(it)) } + if (Ajustes.letras.cambiada) listOf(deFabrica) else emptyList(),
        )
    }

    /** Una parte: su nombre y cómo está y, abierta, cómo se ve y lo que se le puede cambiar. */
    private fun parte(cual: Parte): List<View> {
        // Se ajusta siempre la personalizada: su primer cambio la pone.
        val letras = Ajustes.letras.tuya()
        val (nombre, ejemplo) = when (cual) {
            Parte.TITULOS -> tx("Títulos", "Titles") to tx("Micrófono", "Microphone")
            Parte.SUBTITULOS -> tx("Subtítulos", "Subtitles") to tx("Cómo suena tu voz", "How your voice sounds")
            Parte.TEXTO -> tx("Texto", "Body") to tx("Volumen", "Volume")
            Parte.NOTAS -> tx("Notas", "Notes") to tx("Si la voz se rompe, bájalo.", "If it breaks up, lower it.")
            Parte.CODIGOS -> tx("Códigos", "Codes") to "192.168.1.20"
        }
        val suya = letras.fuente(cual)
        val plegable = context.fila(
            nombre, "${deFuente(suya)} · ${cual.base + letras.mas(cual)}", mando = context.flecha(abierta == cual, girada == cual),
        ) {
            abierta = if (abierta == cual) null else cual
            girada = cual
            crecer { rehacer() }
            girada = null
        }
        if (abierta != cual) return listOf(plegable)

        val muestra = context.texto(cual.base.toFloat(), parte = cual).apply {
            text = ejemplo
            muestra = true
            setPadding(0, context.dp(8), 0, context.dp(12))
        }
        val fuentes = if (cual == Parte.CODIGOS) listOf(Fuente.FIJA, Fuente.CELULAR) else listOf(Fuente.CELULAR, Fuente.SERIFA)
        val nombres = fuentes.map {
            when (it) {
                Fuente.CELULAR -> tx("Celular", "Phone")
                Fuente.SERIFA -> tx("Serifa", "Serif")
                else -> tx("Fija", "Fixed")
            }
        } + if (suya.propia) corto(suya.nombre) else tx("Otra…", "Other…")
        val otra = fuentes.size
        val fuente = context.grupo(tx("Fuente", "Font"), nombres, if (suya.propia) otra else fuentes.indexOf(suya), abre = otra) {
            if (it < otra) {
                poner(Ajustes.letras.tuya().conFuente(cual, fuentes[it]))
            } else {
                suParte = cual
                mala = false
                ir(Pagina.TUYAS)
            }
        }
        val tamano = context.grupo(
            tx("Tamaño", "Size"), listOf("−1", "0", "+1", "+2"), letras.mas(cual) - Letras.PASOS.first,
        ) { poner(Ajustes.letras.tuya().conMas(cual, it + Letras.PASOS.first)) }
        val rotulos = grosores()
        // Con un solo grosor no hay nada que elegir.
        val grosor = if (suya.pesos.size < 2) null else context.grupo(
            tx("Grosor", "Weight"), suya.pesos.map(rotulos::getValue), suya.pesos.indexOf(letras.peso(cual)),
        ) { poner(Ajustes.letras.tuya().conPeso(cual, suya.pesos[it])) }
        val cursiva = context.filaLlave(
            tx("Cursiva", "Italics"),
            tx("En textos largos cansa más la vista.", "Harder to read in long texts."),
            letras.cursiva(cual),
        ) { poner(Ajustes.letras.tuya().conCursiva(cual, it)) }
        return listOfNotNull(plegable, muestra, fuente, tamano, grosor, cursiva)
    }

    private fun deFuente(cual: Fuente) = when (cual) {
        Fuente.CELULAR -> tx("Del celular", "Phone font")
        Fuente.SERIFA -> tx("Con serifa", "Serif")
        Fuente.FIJA -> tx("Fija", "Fixed")
        else -> cual.nombre
    }

    private fun grosores() = mapOf(400 to tx("Normal", "Regular"), 600 to tx("Semi", "Semi"), 700 to tx("Negrita", "Bold"))

    private fun corto(nombre: String) = if (nombre.length > 11) nombre.take(10).trim() + "…" else nombre

    /** Las que la persona abrió, para la parte de la que se viene. */
    private fun tusFuentes(): Contenido {
        val todas = TusFuentes.todas
        val puesta = Ajustes.letras.fuente(suParte)
        val abrir = context.boton(tx("Abrir un archivo", "Open a file")) {
            mala = false
            acciones.abrirFuente()
        }
        val cuerpo = mutableListOf<View>()
        if (mala) {
            cuerpo += context.bloque(listOf(context.fila(
                tx("Ese archivo no sirve", "That file won't work"),
                tx("Tiene que ser una fuente .ttf u .otf.", "It has to be a .ttf or .otf font."),
            )))
        }
        if (todas.isNotEmpty()) {
            val filas = todas.map {
                it.nombre to if (it.pesos.size > 1) tx("Normal y negrita", "Regular and bold") else grosores().getValue(it.pesos[0])
            }
            val aros = Aros(context, filas, todas.indexOf(puesta), todas.map { it.tipo(it.peso(400)) }) {
                poner(Ajustes.letras.tuya().conFuente(suParte, todas[it]))
            }
            cuerpo += context.bloque(aros.filas, Alcance.PROPIO)
        } else if (!mala) {
            cuerpo += context.bloque(listOf(context.fila(
                tx("Todavía no abriste ninguna", "You haven't opened any yet"),
                tx(
                    "Elige un archivo .ttf u .otf de tu celular. Si tiene normal y negrita por separado, marca los dos.",
                    "Pick a .ttf or .otf file on your phone. If regular and bold are separate files, select both.",
                ),
            )))
        }
        cuerpo += abrir
        if (puesta in todas) {
            cuerpo += context.boton(tx("Quitar ${puesta.nombre}", "Remove ${puesta.nombre}"), Tono.PLANO) {
                poner(Ajustes.letras.sin(puesta))
                TusFuentes.quitar(puesta.nombre)
            }
        }
        return Contenido(tx("Tus fuentes", "Your fonts"), cuerpo)
    }

    /** Lo que se acaba de abrir se usa ya; `null`, no sirve. */
    fun abierta(fuente: Fuente?) {
        mala = fuente == null
        // Otra parte pudo tener la de antes, con otros grosores.
        if (fuente != null) poner(Letras.leer(Ajustes.letras.escribir()).tuya().conFuente(suParte, fuente))
    }

    // --- Desde la PC. ---

    /** Qué puede hacer la PC aquí y qué ve: la música y las baterías. */
    private fun desdeLaPc() = Contenido(nombreDesdeLaPc(), listOf(recibirArchivos()) + manejarMusica() + lasBaterias())

    /** El permiso es para esta PC: sin ninguna no hay a quién darlo. Sin conexión se puede cambiar igual. */
    private fun recibirArchivos(): View {
        val llave = context.filaLlave(
            tx("Recibir de tu PC", "Receive from your PC"),
            tx("Archivos y enlaces. Los archivos siempre preguntan.", "Files and links. Files always ask first."),
            Boveda(context).recibir,
        ) { Enlace.recibir(context, it) }
        // Es un permiso: ningún toque vale con otra app dibujada encima.
        llave.filterTouchesWhenObscured = true
        return context.bloque(listOf(llave), apagado = Enlace.pc == null)
    }

    /** El permiso es para esta PC: darlo pide estar conectado; quitarlo, no. */
    private fun puedeTocarMusica() = conectado() || Boveda(context).musica

    private fun manejarMusica(): List<View> {
        val llave = context.filaLlave(
            tx("Manejar mi música", "Control my music"),
            tx("Solo pausa, cambio de canción y volumen.", "Only pause, song change and volume."),
            Boveda(context).musica,
        ) {
            if (it) {
                // Antes de encenderlo, para que su aviso ya se vea.
                acciones.trasPedirAvisos {
                    Boveda(context).musica = true
                    // Lo enciende la pantalla, en su siguiente mirada.
                    Obediencia.abierta()
                }
            } else {
                Boveda(context).musica = false
                Obediencia.apagar(context)
            }
        }
        // Es un permiso: ningún toque vale con otra app dibujada encima.
        llave.filterTouchesWhenObscured = true
        val puede = puedeTocarMusica()
        val dicho = when {
            !puede -> tx("Conéctate a la PC para encenderlo.", "Connect to the PC to turn it on.")
            Enlace.pcAnteriorA(SABE_MANEJAR) -> tx("Antes, actualiza RustWaves en la PC.", "First, update RustWaves on the PC.")
            else -> tx(
                "Sigue conectado aunque salgas de la app. Gasta algo de batería.",
                "Stays connected when you leave the app. Uses some battery.",
            )
        }
        // Una PC de antes recibe el título y no lo enseña: ahí la fila mentiría.
        val conTitulos = Boveda(context).musica && !Enlace.pcAnteriorA(SABE_TITULOS)
        val filas = if (conTitulos) listOf(llave, deSpotify()) else listOf(llave)
        return listOf(context.bloque(filas, apagado = !puede), alPie(dicho))
    }

    /** Spotify no cuenta qué suena hasta que se lo piden en sus ajustes: aquí se ve si ya lo hace. */
    private fun deSpotify(): View {
        val llega = Obediencia.conTitulo
        val nota = if (llega) {
            tx("Tu PC ve el título, el artista y el tiempo.", "Your PC sees the title, the artist and the time.")
        } else {
            tx(
                "En Spotify, abre sus ajustes y enciende «Device Broadcast Status».",
                "In Spotify, open its settings and turn on “Device Broadcast Status”.",
            )
        }
        val visto = if (llega) context.icono(R.drawable.ic_bien, 20, 0xFF3DDC84.toInt()) else null
        // El lector de pantalla la lee entera, como a la de arriba.
        return context.fila(tx("El título, con Spotify", "The title, with Spotify"), nota, mando = visto)
            .apply { isScreenReaderFocusable = true }
    }

    private fun alPie(dicho: String) =
        context.nota(dicho, tamano = 13f).apply { setPadding(context.dp(16), context.dp(4), context.dp(16), context.dp(4)) }

    /** Lo mismo que ve la PC de este celular: sin ella no hay lista. */
    private fun lasBaterias(): List<View> {
        val rotulo = context.rotulo(queVeLaPc(), 8)
        aviso(tx("Conéctate a la PC para verlas.", "Connect to the PC to see them."))?.let { return listOf(rotulo, it) }
        val (propias, suyas) = Enlace.baterias.partition { it.clase == BateriaAqui.CELULAR }
        val propia = propias.firstOrNull() ?: BateriaAqui(BateriaAqui.CELULAR, "", null)
        val filas = if (OidoAparatos.conPermiso(context)) suyas.map(::deBateria) else listOf(sinPermiso())
        val pie = alPie(
            tx(
                "Solo mientras están conectados. Salen los aparatos unidos a este celular.",
                "Only while connected. Shows the devices linked to this phone.",
            ),
        )
        return listOf(rotulo, context.bloque(listOf(deBateria(propia)) + filas), pie)
    }

    private fun deBateria(cual: BateriaAqui): View {
        val nombre = when {
            cual.clase == BateriaAqui.CELULAR -> tx("Este celular", "This phone")
            else -> cual.nombre.ifEmpty { tx("Sin nombre", "No name") }
        }
        val nota = cual.nota(context)
        return FilaBateria(context, cual.dibujo, nombre).apply { pintar(cual.bateria, nota, cual.dicha(nombre, nota)) }
    }

    private fun sinPermiso(): View {
        val nombre = tx("Audífonos y reloj", "Headphones and watch")
        val nota = tx("Tu PC todavía no las ve.", "Your PC doesn't see them yet.")
        val ver = context.botonCorto(tx("Ver batería", "See battery")) { ir(Pagina.CERCANOS) }
        return FilaBateria(context, R.drawable.ic_audifonos, nombre, ver).apply { pintar(null, nota, "$nombre, $nota") }
    }

    /** Antes de que pregunte Android: para qué es el permiso. Hasta Android 11 no pregunta y basta con «Seguir». */
    private fun cercanos(): Contenido {
        val dicho = if (Build.VERSION.SDK_INT >= 31) {
            tx(
                "Android pide el permiso «Dispositivos cercanos» para leerla. RustWaves no busca otros aparatos.",
                "Android asks for the “Nearby devices” permission to read it. RustWaves doesn't look for other devices.",
            )
        } else {
            tx(
                "Tu PC verá su nombre y su batería. RustWaves no busca otros aparatos.",
                "Your PC will see their name and battery. RustWaves doesn't look for other devices.",
            )
        }
        val texto = context.nota(dicho, 0xFFCFCFCF.toInt(), 13.5f).apply { setPadding(context.dp(8), context.dp(4), context.dp(8), context.dp(8)) }
        val dejar = context.boton(tx("Ahora no", "Not now")) { volver() }
        val seguir = context.boton(tx("Seguir", "Continue"), Tono.BLANCO) {
            volver()
            acciones.pedirCercanos()
        }
        return Contenido(
            tx("Ver la batería de tus audífonos y tu reloj", "See the battery of your headphones and watch"),
            listOf(texto),
            par(dejar, seguir),
        )
    }

    // --- Las piezas. ---

    /** Dos botones, lado a lado si caben. */
    private fun par(uno: View, otro: View) = LinearLayout(context).apply {
        if (context.letraGrande) {
            orientation = LinearLayout.VERTICAL
            addView(uno, MATCH_PARENT, WRAP_CONTENT)
            addView(otro, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(8) })
        } else {
            addView(uno, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(otro, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(8) })
        }
    }

    /** El motivo, arriba y no al pie: sin la PC, lo de la voz no se puede cambiar. `null`, está conectada. */
    private fun aviso(
        dicho: String = tx("Conéctate a la PC para cambiarlos.", "Connect to the PC to change them."),
    ): View? = if (conectado()) null else LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(44)
        background = context.fondo(0x1FFFB347, 20f)
        setPadding(context.dp(16), context.dp(8), context.dp(16), context.dp(8))
        addView(context.icono(R.drawable.ic_alerta, 18, OJO))
        addView(context.nota(dicho, OJO, 13f), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(10) })
    }

    /** Un bloque con lo que la PC guarda; el último dice que se comparte. */
    private fun deLaVoz(piezas: List<View>, ultimo: Boolean = false) =
        context.bloque(piezas, if (ultimo && conectado()) Alcance.COMPARTIDO else null, apagado = !conectado())

    private fun barra(titulo: String, nota: String, valor: Int, minimo: Int = 0, alCambiar: (Int) -> Unit): View {
        val cifra = context.texto(13f, SUAVE).apply { text = "$valor%" }
        val mando = Deslizante(context, valor, minimo) {
            cifra.text = "$it%"
            alCambiar(it)
        }
        barras.add(mando)
        return context.barra(titulo, nota, mando, cifra)
    }

    // --- Los nombres. ---

    private fun nombreVoz() = tx("Cómo suena tu voz", "How your voice sounds")

    private fun nombreRuido() = tx("Ruido y pitidos", "Noise and howling")

    private fun capturas() = listOf(tx("Limpia", "Clean"), tx("Natural", "Natural"), tx("Sin tratar", "Raw"))

    private fun nombreEfectos() = tx("Efectos de voz", "Voice effects")

    private fun nombreConexion() = tx("Conexión", "Connection")

    private fun nombrePantalla() = tx("Idioma y pantalla", "Language and screen")

    private fun nombreLetras() = tx("Letras", "Text")

    private fun nombreDesdeLaPc() = tx("Desde la PC", "From the PC")

    private fun queVeLaPc() = tx("Las baterías que ve tu PC", "Batteries your PC sees")

    /** En el orden de `Letras.elegida`. La personalizada, solo si se cambió algo por partes. */
    private fun estilos() = listOfNotNull(
        tx("Del equipo", "System") to tx("La letra de tu celular.", "Your phone's own font."),
        tx("Con serifa", "Serif") to tx("Títulos con remates.", "Titles with serifs."),
        if (Ajustes.letras.cambiada) tx("Personalizado", "Custom") to hechaCon() else null,
    )

    /** Las fuentes de la personalizada. La de los códigos, que casi siempre va aparte, no se cuenta. */
    private fun hechaCon(): String {
        val partes = Parte.entries - Parte.CODIGOS
        val fuentes = partes.map { deFuente(Ajustes.letras.fuente(it)) }.distinct()
        return fuentes[0] + when {
            partes.none(Ajustes.letras::cambiaLaFuente) -> tx(", a tu medida", ", your way")
            fuentes.size > 1 -> tx(" y ", " and ") + (fuentes.size - 1) + tx(" más", " more")
            else -> ""
        }
    }

    private fun perfiles() = listOf(
        tx("Llamada", "Call") to
            tx("Voz limpia y pareja, con menos ruido de fondo.", "Clean, even voice with less background noise."),
        tx("Grabación", "Recording") to
            tx("Tu voz casi sin retocar. Mejor en un sitio callado.", "Your voice almost untouched. Best in a quiet place."),
        tx("Mi ajuste", "Custom") to
            tx("Lo que hay ahora, para cambiarlo a tu gusto.", "What's set now, to change as you like."),
    )

    /** En el orden en que los guarda la PC. */
    private fun nombresDeEfectos() = listOf(
        tx("Ninguno", "None") to tx("Tu voz, tal cual.", "Your voice, as it is."),
        tx("Radio", "Radio") to tx("Como por un teléfono viejo.", "Like an old telephone."),
        tx("Voz grave", "Deep voice") to tx("Más gruesa que la tuya.", "Lower than yours."),
        tx("Voz aguda", "High voice") to tx("Más fina que la tuya.", "Higher than yours."),
        tx("Eco", "Echo") to tx("Repite lo que dices un instante después.", "Repeats what you say a moment later."),
    )

    private fun respuestas() = listOf(
        tx("Rápida", "Fast") to tx("Menos retraso. Puede cortarse con wifi floja.", "Less delay. May drop on weak Wi-Fi."),
        tx("Media", "Medium") to tx("Equilibra retraso y cortes.", "Balances delay and dropouts."),
        tx("Estable", "Stable") to
            tx("Aguanta la wifi floja, con algo más de retraso.", "Handles weak Wi-Fi, with a bit more delay."),
    )

    private fun calidades() = listOf(tx("Ahorro", "Saver"), tx("Normal", "Normal"), tx("Alta", "High"))

    private companion object {
        /** De menos a más siseo quitado: el valor que se guarda en cada opción. */
        val AGUDOS = listOf(0, 3, 2, 1)
    }
}
