package pe.rustwaves

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.RenderEffect
import android.graphics.Shader
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.media.AudioDeviceInfo
import android.media.AudioManager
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
    /** La versión nueva por la que poner el punto, o vacío. */
    val nueva: String,
)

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
    private var guiaPuesta = false
    private lateinit var titulo: TextView
    private lateinit var detalle: TextView
    private lateinit var quien: TextView
    private lateinit var nodo: ImageView
    private lateinit var mic: ImageView
    private lateinit var pildora: TextView
    private lateinit var pista: TextView
    private lateinit var pastilla: LinearLayout
    private lateinit var pastillaIcono: ImageView
    private lateinit var pastillaNombre: TextView
    private lateinit var pastillaNota: TextView
    private lateinit var volver: LinearLayout
    private lateinit var volverTexto: TextView
    private lateinit var volverNombre: TextView
    private lateinit var queEscuchas: TextView
    private lateinit var conQueHablas: TextView
    private lateinit var donde: LinearLayout
    private lateinit var dondeNombre: TextView
    private lateinit var dondeAbrir: ImageView
    private lateinit var tono: LinearLayout
    private lateinit var tonoNombre: TextView
    private lateinit var escuchar: ImageView
    private lateinit var pistaOir: TextView
    private lateinit var sonido: LinearLayout
    private lateinit var sonidoIcono: ImageView
    private lateinit var sonidoNombre: TextView
    private lateinit var sonidoAbrir: ImageView

    /** Lo que tapa la pantalla: los ajustes o la lista de micrófonos. */
    private var encima: View? = null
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
            val moviendo = (pulso.animando || Enlace.oyendo) && encima == null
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
        // Las teclas de volumen mandan en el sonido de la PC también antes de que suene.
        volumeControlStream = AudioManager.STREAM_MUSIC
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
        val parlante = Enlace.parlante
        // La PC puede encenderlo; aquí solo arranca con la app a la vista.
        if (parlante == 1 && !Enlace.oyendo && !llamada && Enlace.visible) Parlante.oir(this)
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
            micro(hablando),
            Enlace.oyendo,
            parlante,
            Enlace.sabeParlante,
            Enlace.soloCelular,
            Enlace.listaPc,
            auriculares(),
            Actualizar.nueva,
        )
        // Buscar versiones solo con la app a la vista.
        if (Enlace.visible) Actualizar.mirar(this)
        (encima as? Hoja)?.mirar()
        (encima as? HojaActualizar)?.mirar()
        (encima as? ListaMic)?.mirar()
        (encima as? ListaOir)?.mirar()
        (encima as? Elegir)?.mirar()
        if (nueva == foto) return
        foto = nueva
        pintar(nueva)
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
        val (nombre, suNota) = textos(f)
        // Con el micrófono abierto y la voz llegando, manda lo que pasa con él.
        val mudo = f.cara == Cara.HABLANDO && f.micro.sinSonido
        val deRespaldo = f.cara == Cara.HABLANDO && f.micro.respaldo
        val nota = when {
            mudo -> tx("Si hablas y no se mueve, cambia de micrófono.", "If you talk and it stays flat, switch mic.")
            deRespaldo && f.micro.volver ->
                tx("Volvió el Bluetooth. Sigue el celular.", "Bluetooth is back. Still on the phone.")
            deRespaldo -> Entradas.caida(f.micro.caido)
            else -> suNota
        }
        titulo.text = if (mudo) tx("No se oye nada", "No sound yet") else nombre
        // Durante la llamada manda el texto de la llamada; el aviso se ve al terminar.
        val aviso = f.aviso?.takeUnless { f.cara == Cara.LLAMADA && it == Aviso.LLAMADA }
        val punto = when (f.cara) {
            Cara.PERDIDA, Cara.SE_APAGO -> MALA
            else -> when {
                mudo -> NADA
                deRespaldo && !f.micro.volver -> OJO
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
        vinculo.oyendo = f.oyendo
        luz.invalidate()
        vinculo.invalidate()

        quien.text = tx("Tu PC", "Your PC")
        nodo.imageTintList = ColorStateList.valueOf(if (llega()) VOZ else GRIS)
        pintarBoton(f)
        pintarEscuchar(f)
        pintarMicro(f)
        pintarComo(f)
        pintarPrimeros(f, aviso)
        ajustes.foreground = if (f.nueva.isEmpty()) null else puntoDeNueva()
        ajustes.contentDescription = tx("Ajustes", "Settings") +
            if (f.nueva.isEmpty()) "" else ". " + tx("Hay una versión nueva: ", "There is a new version: ") + f.nueva
        ayuda.contentDescription = tx("Cómo se usa", "How to use it")
    }

    /**
     * La primera vez: sin emparejar, los pasos ocupan el lugar de lo de cada
     * día; recién emparejado, se abre sola «Cómo se usa», una vez.
     */
    private fun pintarPrimeros(f: Foto, aviso: Aviso?) {
        val pasos = f.cara == Cara.SIN_EMPAREJAR
        diario.visibility = if (pasos) View.GONE else View.VISIBLE
        primeros.visibility = if (pasos) View.VISIBLE else View.GONE
        if (pasos) primeros.pintar(Enlace.noLlego(), aviso?.takeUnless { Enlace.noLlego() }?.let { texto(it) })
        if (Enlace.recien && !guiaPuesta && encima == null) {
            guiaPuesta = true
            poner(ComoSeUsa(this, ::cerrarHoja))
        }
    }

    private fun textos(f: Foto): Pair<String, String> = when (f.cara) {
        // Se ve [PrimerosPasos], con su propio título.
        Cara.SIN_EMPAREJAR -> "" to ""
        Cara.EMPAREJANDO -> tx("Emparejando…", "Pairing…") to ""
        Cara.LISTO, Cara.SILENCIO -> if (f.oyendo) {
            tx("Escuchas tu PC", "Hearing your PC") to
                if (f.soloCelular == 1 && f.listaPc?.porApp != true) {
                    tx("La PC está en silencio.", "The PC is muted.")
                } else {
                    tx("Sube o baja con las teclas de volumen.", "Use the volume keys.")
                }
        } else {
            val estado = if (f.cara == Cara.LISTO) tx("Emparejado", "Paired") else tx("Conectado", "Connected")
            estado to tocar(f)
        }
        Cara.BUSCANDO -> tx("Buscando la PC", "Looking for PC") to
            tx("La PC debe estar en la misma red.", "The PC must be on the same network.")
        Cara.NO_ENCUENTRO -> tx("No encuentro la PC", "PC not found") to
            tx("Ábrela, o empareja de nuevo si cambió su dirección.", "Open it, or pair again if its address changed.")
        Cara.HABLANDO -> {
            val que = if (f.oyendo) {
                tx("Escuchas y hablas", "Hearing and talking")
            } else {
                tx("Te escuchan", "They hear you")
            }
            que to when {
                f.oyendo && !f.auriculares ->
                    tx("Con audífonos no se cuela lo que oyes.", "Headphones keep the PC out of your mic.")
                !f.apps -> tx("Suena en los altavoces de la PC.", "Playing on the PC speakers.")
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
        Aviso.PARLANTE -> tx("No se pudo abrir el sonido; toca otra vez.", "Couldn't open the sound; tap again.")
    }

    private fun pintarBoton(f: Foto) {
        val leer = f.cara == Cara.OLVIDADO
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

    /** El botón de escuchar y qué se escucha. */
    private fun pintarEscuchar(f: Foto) {
        val puede = f.oyendo || (f.enlazado && f.parlante >= 0 && f.cara in CON_SONIDO)
        escuchar.isEnabled = puede
        escuchar.imageTintList = ColorStateList.valueOf(
            when {
                f.oyendo -> CLARO
                puede -> 0xFFFFFFFF.toInt()
                else -> 0xFF555555.toInt()
            },
        )
        val accion = when {
            f.oyendo -> tx("Toca para parar", "Tap to stop")
            puede -> tx("Toca para escuchar", "Tap to listen")
            f.enlazado && f.parlante < 0 && f.sabeParlante == 0 -> tx("Esta PC no lo tiene", "Not on this PC")
            // Una PC con una versión anterior nunca dice qué es ni que sabe mandarlo.
            f.enlazado && f.parlante < 0 && f.sabeParlante < 0 -> tx("Actualiza la PC", "Update the PC")
            else -> tx("No disponible ahora", "Not available now")
        }
        escuchar.contentDescription = accion
        pistaOir.text = accion
        sonidoIcono.setImageResource(if (f.auriculares) R.drawable.ic_audifonos else R.drawable.ic_altavoz)
        // Con una PC que sabe mandar por app, la pastilla abre qué se escucha.
        val abre = f.listaPc != null
        sonidoNombre.text = f.listaPc?.resumen() ?: tx("Todo el sonido", "All sound")
        sonidoAbrir.visibility = if (abre) View.VISIBLE else View.GONE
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
        queEscuchas.text = tx("Qué escuchas", "What you hear")
        conQueHablas.text = tx("Con qué hablas", "What you talk with")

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
        if (Enlace.hablando) {
            Microfono.silenciar(this)
        } else {
            conMicrofono { Microfono.hablar(this) }
        }
        // El servicio tarda un instante en arrancar o parar.
        reloj.postDelayed({ if (Enlace.visible) refrescar() }, 80)
    }

    private fun tocarEscuchar() {
        Enlace.aviso = null
        if (Enlace.oyendo) Parlante.callar(this) else conAvisos { Parlante.oir(this) }
        reloj.postDelayed({ if (Enlace.visible) refrescar() }, 80)
    }

    // --- La hoja de ajustes. ---

    private fun abrirHoja(pestana: Int = 0) = poner(Hoja(this, this, pestana))

    override fun actualizaciones() {
        cerrarHoja()
        poner(HojaActualizar(this, ::volverAAspecto, ::cerrarHoja))
    }

    private fun volverAAspecto() {
        cerrarHoja()
        abrirHoja(pestana = 4)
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

    private fun poner(nueva: View) {
        if (encima != null) return
        nueva.setPadding(columna.paddingLeft, columna.paddingTop, columna.paddingRight, columna.paddingBottom)
        encima = nueva
        if (Build.VERSION.SDK_INT >= 31) {
            val radio = dp(28f)
            fondo.setRenderEffect(RenderEffect.createBlurEffect(radio, radio, Shader.TileMode.CLAMP))
        }
        raiz.addView(nueva, MATCH_PARENT, MATCH_PARENT)
        if (Build.VERSION.SDK_INT >= 33) {
            val volver = OnBackInvokedCallback { retroceder() }
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, volver)
            atras = volver
        }
    }

    override fun cerrarHoja() {
        val abierta = encima ?: return
        encima = null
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
        if (encima != null) retroceder() else super.onBackPressed()
    }

    /** El «atrás» de Android: desde «Actualizaciones», a «Aspecto»; si no, cierra. */
    private fun retroceder() = if (encima is HojaActualizar) volverAAspecto() else cerrarHoja()

    override fun olvidar() {
        Parlante.callar(this)
        Microfono.silenciar(this)
        Enlace.olvidar(this)
        Enlace.aviso = null
        cerrarHoja()
    }

    override fun otraPc() {
        Parlante.callar(this)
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
            setOnClickListener { abrirHoja(0) }
        }
        ayuda = texto(20f, 0xFFCFCFCF.toInt()).apply {
            text = "?"
            gravity = Gravity.CENTER
            background = circulo(0x12FFFFFF)
            setOnClickListener { poner(ComoSeUsa(this@Pantalla, ::cerrarHoja)) }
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
        nodo.setImageResource(R.drawable.ic_pc)
        fun redondo(recurso: Int, alTocar: () -> Unit) = ImageView(this).apply {
            setImageResource(recurso)
            scaleType = ImageView.ScaleType.FIT_CENTER
            setPadding(dp(32), dp(32), dp(32), dp(32))
            setOnClickListener { alTocar() }
        }
        mic = redondo(R.drawable.ic_mic, ::tocarMicrofono)
        escuchar = redondo(R.drawable.ic_altavoz, ::tocarEscuchar)
        pista = texto(12.5f, SUAVE).apply { gravity = Gravity.CENTER }
        pistaOir = texto(12.5f, SUAVE).apply { gravity = Gravity.CENTER }

        fun icono(recurso: Int, color: Int) = ImageView(this).apply {
            setImageResource(recurso)
            scaleType = ImageView.ScaleType.FIT_CENTER
            imageTintList = ColorStateList.valueOf(color)
        }
        fun recortado(color: Int) = texto(13f, color).apply {
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        fun junto(separa: Int, peso: Float = 0f) =
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, peso).apply { marginStart = dp(separa) }
        pastillaIcono = icono(R.drawable.ic_celular, 0xFFFFFFFF.toInt())
        pastillaNombre = recortado(0xFFFFFFFF.toInt())
        // Cabe media pantalla: la nota va debajo del nombre.
        pastillaNota = recortado(SUAVE).apply { textSize = 11f }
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
        sonidoNombre = recortado(0xFFFFFFFF.toInt()).apply { maxWidth = dp(94) }
        sonidoAbrir = icono(R.drawable.ic_abajo, 0xFFFFFFFF.toInt())
        sonido = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            setPadding(dp(12), 0, dp(12), 0)
            background = fondo(0xFF141414.toInt(), 20f, 0xFF2C2C2C.toInt())
            addView(sonidoIcono, dp(17), dp(17))
            addView(sonidoNombre, junto(8))
            addView(sonidoAbrir, LinearLayout.LayoutParams(dp(17), dp(17)).apply { marginStart = dp(4) })
            setOnClickListener { poner(ListaOir(this@Pantalla, ::cerrarHoja)) }
        }
        // El rótulo tapa el hilo que pasa por detrás.
        fun rotulo() = texto(12f, SUAVE).apply {
            background = fondo(0xCC000000.toInt(), 8f)
            setPadding(dp(8), dp(2), dp(8), dp(2))
        }
        queEscuchas = rotulo()
        conQueHablas = rotulo()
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
        volverTexto = texto(13f, NARANJA_CLARO)
        volverNombre = recortado(NARANJA_CLARO)
        volver = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16), 0, dp(16), 0)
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
        for (vista in listOf(escuchar, pistaOir, sonido, queEscuchas, donde)) vista.translationX = izquierda
        for (vista in listOf(mic, pista, pastilla, volver, conQueHablas, tono)) vista.translationX = derecha

        enlace = FrameLayout(this).apply {
            addView(vinculo, MATCH_PARENT, MATCH_PARENT)
            addView(quien, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP))
            addView(nodo, FrameLayout.LayoutParams(dp(72), dp(72), Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = dp(24) })
            // De abajo arriba, en cada lado: cómo, el botón y qué.
            addView(donde, abajo(dp(156), dp(40), 0))
            addView(tono, abajo(dp(156), dp(40), 0))
            addView(pistaOir, abajo(dp(150), WRAP_CONTENT, 50))
            addView(pista, abajo(dp(150), WRAP_CONTENT, 50))
            addView(escuchar, abajo(dp(104), dp(104), 76))
            addView(mic, abajo(dp(104), dp(104), 76))
            addView(sonido, abajo(dp(156), dp(40), 200))
            addView(pastilla, abajo(dp(156), dp(40), 200))
            addView(queEscuchas, abajo(WRAP_CONTENT, WRAP_CONTENT, 244))
            addView(conQueHablas, abajo(WRAP_CONTENT, WRAP_CONTENT, 244))
            addView(volver, abajo(dp(156), dp(40), 270))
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
        escuchar.filterTouchesWhenObscured = true
        pildora.filterTouchesWhenObscured = true
        pastilla.filterTouchesWhenObscured = true
        volver.filterTouchesWhenObscured = true
        sonido.filterTouchesWhenObscured = true
        donde.filterTouchesWhenObscured = true
        tono.filterTouchesWhenObscured = true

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
        val dentro = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(20), 0, dp(20))
            addView(arriba, margenes(WRAP_CONTENT))
            addView(diario, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(primeros, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { setMargins(dp(24), dp(24), dp(24), 0) })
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

    /** Se pide poder avisar, para que se vea el «Parar»; sin eso suena igual. */
    private fun conAvisos(accion: () -> Unit) {
        if (Build.VERSION.SDK_INT < 33 || !falta(Manifest.permission.POST_NOTIFICATIONS)) return accion()
        pendiente = accion
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), PEDIDO_AVISOS)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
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
            Enlace.aviso = if (requestCode == PEDIDO_RED) Aviso.PERMISO_RED else Aviso.PERMISO_MICROFONO
        }
    }

    private companion object {
        const val RED_LOCAL = "android.permission.ACCESS_LOCAL_NETWORK"
        const val PEDIDO_RED = 1
        const val PEDIDO_MICROFONO = 2
        const val PEDIDO_AVISOS = 3

        /** Cuándo se puede pedir el sonido de la PC. */
        val CON_SONIDO = setOf(Cara.LISTO, Cara.SILENCIO, Cara.HABLANDO, Cara.MUDO, Cara.PRUEBA, Cara.OTRA_APP)

        val AURICULARES = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
            AudioDeviceInfo.TYPE_HEARING_AID,
        )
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
