package pe.rustwaves

import android.Manifest
import android.annotation.SuppressLint
import android.annotation.TargetApi
import android.app.Activity
import android.app.PendingIntent
import android.app.StatusBarManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** Lo que dice el botón bajo su nombre. */
enum class CaraBoton { CONECTANDO, TE_OYEN, EN_SILENCIO, SIN_SENAL, SIN_PC, TOCA }

/** Lo que hace un toque. */
enum class Gesto { APAGAR, NADA, ABRIR, ENCENDER }

/**
 * Lo que se sabe al pintar o tocar el botón. Sin Android, para poder probarlo
 * solo. `conectado`: la PC está al otro lado ahora mismo. `silenciado`: la PC
 * silencia u otra app tiene el micrófono. `sinPc`: el último intento falló o la
 * conexión está caída.
 */
data class Boton(
    val hablando: Boolean,
    val conectado: Boolean,
    val silenciado: Boolean,
    val conectando: Boolean,
    val emparejado: Boolean,
    val sinPc: Boolean,
) {
    fun cara() = when {
        hablando -> when {
            !conectado -> CaraBoton.SIN_SENAL
            silenciado -> CaraBoton.EN_SILENCIO
            else -> CaraBoton.TE_OYEN
        }
        conectando -> CaraBoton.CONECTANDO
        !emparejado || sinPc -> CaraBoton.SIN_PC
        else -> CaraBoton.TOCA
    }

    /** Solo [Gesto.ENCENDER] puede llevar a encender el micrófono. */
    fun gesto(permisos: Boolean, llamada: Boolean, recienApagado: Boolean) = when {
        hablando -> Gesto.APAGAR
        conectando || recienApagado -> Gesto.NADA
        cara() == CaraBoton.SIN_PC || !permisos || llamada -> Gesto.ABRIR
        else -> Gesto.ENCENDER
    }
}

/**
 * El botón de los ajustes rápidos. Apaga por sí mismo; para encender abre
 * [Toque], porque Android no deja arrancar el micrófono desde aquí.
 */
class BotonRapido : TileService() {
    override fun onCreate() {
        super.onCreate()
        Ajustes.abrir(this)
    }

    override fun onTileAdded() {
        Ajustes.botonPuesto = true
    }

    override fun onTileRemoved() {
        Ajustes.botonPuesto = false
    }

    override fun onStartListening() {
        // Android solo escucha a los botones puestos.
        Ajustes.botonPuesto = true
        escuchando = this
        // Al abrir la barra se ve lo último que se pintó. Si ahí el micrófono
        // seguía encendido y ya no lo está, un toque ahora quería apagarlo.
        if (!Enlace.hablando && qsTile?.subtitle?.toString() in ENCENDIDAS.map(::dice)) anotarApagado()
        pintar()
    }

    override fun onStopListening() {
        escuchando = null
    }

    override fun onDestroy() {
        if (escuchando === this) escuchando = null
        super.onDestroy()
    }

    override fun onClick() {
        val recienApagado = apagado != 0L && SystemClock.elapsedRealtime() - apagado < PAUSA
        when (mirar().gesto(permisos(this), Enlace.hayLlamada(this), recienApagado)) {
            Gesto.APAGAR -> {
                anotarApagado()
                Microfono.silenciar(this)
            }
            Gesto.ENCENDER -> alDesbloquear {
                // Mientras se desbloqueaba pudo llegar otro toque.
                if (conectando || Enlace.hablando) return@alDesbloquear
                tocado = SystemClock.elapsedRealtime()
                porAtender = true
                pintar()
                // Si Android no llega a abrirla, no se queda en «Conectando…».
                principal.postDelayed({ escuchando?.pintar() }, TOPE_TOQUE)
                lanzar(Toque::class.java)
            }
            Gesto.ABRIR -> alDesbloquear { lanzar(Pantalla::class.java) }
            Gesto.NADA -> Unit
        }
    }

    /** Bloqueado, espera el desbloqueo. Si tarda mucho, el toque ya no vale. */
    private fun alDesbloquear(accion: () -> Unit) {
        if (!isLocked) return accion()
        val desde = SystemClock.elapsedRealtime()
        unlockAndRun { if (SystemClock.elapsedRealtime() - desde < TOPE_DESBLOQUEO) accion() }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    private fun lanzar(cual: Class<out Activity>) {
        val intento = Intent(this, cual).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 2, intento, PendingIntent.FLAG_IMMUTABLE))
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intento)
        }
    }

    private fun mirar(): Boton {
        val estado = Enlace.estado
        return Boton(
            Enlace.hablando,
            estado == Nativo.CONECTADO,
            Enlace.silenciado || Enlace.mudo,
            conectando,
            Boveda(this).pc != null && !Enlace.sinLlave,
            Ajustes.sinPc || estado in CAIDA,
        )
    }

    private fun pintar() {
        val boton = qsTile ?: return
        val cara = mirar().cara()
        boton.label = "RustWaves"
        boton.subtitle = dice(cara)
        boton.icon = Icon.createWithResource(
            this,
            if (cara == CaraBoton.EN_SILENCIO) R.drawable.ic_mic_callado else R.drawable.ic_mic,
        )
        // «Sin PC» no puede ir como no disponible: tocarlo abre la app.
        boton.state = if (cara == CaraBoton.TE_OYEN) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        boton.updateTile()
    }

    companion object {
        private const val RED_LOCAL = "android.permission.ACCESS_LOCAL_NETWORK"

        /** Lo más que puede tardar [Toque] en resolver un toque. */
        private const val TOPE_TOQUE = 10_000L

        /** Tras apagarse, un toque tan seguido no vuelve a encender. */
        private const val PAUSA = 1_000L

        /** Lo que se espera a que ponga el PIN. */
        private const val TOPE_DESBLOQUEO = 30_000L

        /** Las que se ven con el micrófono encendido: tocarlas es apagarlo. */
        private val ENCENDIDAS = listOf(CaraBoton.TE_OYEN, CaraBoton.EN_SILENCIO, CaraBoton.SIN_SENAL)

        private val CAIDA =
            setOf(Nativo.SIN_PC, Nativo.REEMPLAZADO, Nativo.OLVIDADO, Nativo.PC_CERRADA, Nativo.PERDIDA)

        private val principal = Handler(Looper.getMainLooper())

        /** Con la barra abierta Android no vuelve a llamar: se pinta desde aquí. */
        @SuppressLint("StaticFieldLeak")
        private var escuchando: BotonRapido? = null

        /** Cuándo se tocó para hablar; 0, no hay nada pendiente. */
        private var tocado = 0L

        /** El toque que [Toque] aún no ha tomado. Solo en memoria: no sobrevive al proceso. */
        private var porAtender = false

        private var apagado = 0L

        private val conectando
            get() = tocado != 0L && SystemClock.elapsedRealtime() - tocado < TOPE_TOQUE

        /** `true` una sola vez por cada toque recién dado. */
        fun tomarToque(): Boolean {
            val vale = porAtender && conectando
            porAtender = false
            return vale
        }

        fun soltarToque() {
            tocado = 0L
            porAtender = false
        }

        /** El micrófono se acaba de apagar, por la causa que sea. */
        fun anotarApagado() {
            apagado = SystemClock.elapsedRealtime()
        }

        private fun dice(cara: CaraBoton) = when (cara) {
            CaraBoton.CONECTANDO -> tx("Conectando…", "Connecting…")
            CaraBoton.TE_OYEN -> tx("Te oyen", "They hear you")
            CaraBoton.EN_SILENCIO -> tx("En silencio", "Muted")
            CaraBoton.SIN_SENAL -> tx("Sin señal", "No signal")
            CaraBoton.SIN_PC -> tx("Sin PC", "No PC")
            CaraBoton.TOCA -> tx("Toca para hablar", "Tap to talk")
        }

        /** Lo que hace falta para hablar. Sin el permiso de avisos se habla igual. */
        fun permisos(context: Context) =
            context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED &&
                (Build.VERSION.SDK_INT < 37 || context.checkSelfPermission(RED_LOCAL) == PackageManager.PERMISSION_GRANTED)

        /** Algo cambió: se repinta si el botón está a la vista. */
        fun reflejar() {
            principal.post {
                if (Enlace.estado == Nativo.CONECTADO && Ajustes.sinPc) Ajustes.sinPc = false
                escuchando?.pintar()
            }
        }

        /** Pide a Android que ofrezca añadir el botón. */
        @TargetApi(33)
        fun anadir(context: Context) {
            context.getSystemService(StatusBarManager::class.java).requestAddTileService(
                ComponentName(context, BotonRapido::class.java),
                "RustWaves",
                Icon.createWithResource(context, R.drawable.ic_mic),
                context.mainExecutor,
            ) { respuesta ->
                if (respuesta == StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ADDED ||
                    respuesta == StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED
                ) {
                    Ajustes.botonPuesto = true
                }
            }
        }
    }
}
