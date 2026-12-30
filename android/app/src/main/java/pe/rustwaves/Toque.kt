package pe.rustwaves

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.WindowManager

/**
 * Lo que Android exige para encender el micrófono desde el botón rápido: una
 * pantalla a la vista, aquí transparente. Conecta, enciende y se va. No es
 * pública, y solo obedece al toque que la persona acaba de dar.
 */
class Toque : Activity() {
    private val reloj = Handler(Looper.getMainLooper())

    /** Cuándo empezó lo que se está esperando: la conexión o el micrófono. */
    private var desde = 0L

    /** El toque es de esta pantalla y aún no lo ha soltado. */
    private var mio = false
    private var aLaVista = false
    private var pedido = false

    private val mirar = object : Runnable {
        override fun run() {
            val tarde = SystemClock.elapsedRealtime() - desde >= TOPE
            when {
                Enlace.hablando -> irse()
                pedido -> if (tarde || Enlace.aviso == Aviso.MICROFONO) abrir() else reloj.postDelayed(this, PASO)
                Enlace.estado == Nativo.CONECTADO -> encender()
                Enlace.sinLlave -> abrir()
                tarde || Enlace.aviso == Aviso.EMPAREJAR -> {
                    Ajustes.sinPc = true
                    abrir()
                }
                else -> reloj.postDelayed(this, PASO)
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE)
        // Recreada, restaurada o abierta sin un toque recién dado, no hace nada.
        if (savedInstanceState != null || !BotonRapido.tomarToque()) return irse()
        mio = true
        Ajustes.abrir(this)
        if (!BotonRapido.permisos(this) || Boveda(this).pc == null || Enlace.hayLlamada(this)) return abrir()
        // Este toque es para la PC de siempre: la voz no empieza en la que se está emparejando.
        if (Enlace.emparejando) return abrir()
        Enlace.aviso = null
        Enlace.sostenida = true
        desde = SystemClock.elapsedRealtime()
        Enlace.conectar(this)
    }

    override fun onStart() {
        super.onStart()
        aLaVista = true
        if (mio) {
            reloj.removeCallbacks(mirar)
            reloj.post(mirar)
        }
    }

    override fun onStop() {
        aLaVista = false
        // Si ya no está y aún no pidió el micrófono, no se enciende nada.
        if (!pedido) irse()
        super.onStop()
    }

    override fun onDestroy() {
        soltar()
        super.onDestroy()
    }

    private fun encender() {
        if (!aLaVista) return irse()
        if (Enlace.hayLlamada(this)) return abrir()
        pedido = true
        desde = SystemClock.elapsedRealtime()
        if (runCatching { Microfono.hablar(this) }.isFailure) return abrir()
        reloj.postDelayed(mirar, PASO)
    }

    /** No se pudo: la app dirá por qué. No enciende nada. */
    private fun abrir() {
        startActivity(Intent(this, Pantalla::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        irse()
    }

    private fun irse() {
        soltar()
        finish()
        @Suppress("DEPRECATION")
        overridePendingTransition(0, 0)
    }

    /** Deja de sostener la conexión; si nadie más la usa, se cierra. */
    private fun soltar() {
        reloj.removeCallbacks(mirar)
        if (!mio) return
        mio = false
        Enlace.sostenida = false
        Enlace.cerrar()
        BotonRapido.soltarToque()
        BotonRapido.reflejar()
    }

    companion object {
        /** Cuánto se espera a la PC, y luego al micrófono. */
        private const val TOPE = 3_000L
        private const val PASO = 50L

        /**
         * Si la tarea que Android retiró es la de esta pantalla. Puede hacerlo
         * cuando quiera, y eso no apaga nada de lo que esté en marcha.
         */
        fun esSuya(tarea: Intent?) = tarea?.component?.className == Toque::class.java.name
    }
}
