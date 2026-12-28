package pe.rustwaves

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.audiofx.Visualizer

/**
 * La onda de lo que suena en este celular, a trozos, para que Rust la reduzca a seis
 * cifras. No se guarda. Pide el permiso del micrófono, aunque no lo use: aquí solo se
 * mira si ya está dado. Todo en el hilo principal.
 */
class OndasDeAqui(private val context: Context, private val alLlegar: (ByteArray, Int) -> Unit) {
    private var medidor: Visualizer? = null

    /** Este celular no deja: no se vuelve a intentar. */
    private var fallo = false

    val puede
        get() = !fallo && context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private val oido = object : Visualizer.OnDataCaptureListener {
        override fun onWaveFormDataCapture(visualizer: Visualizer?, waveform: ByteArray?, samplingRate: Int) {
            // Puede quedar uno en camino después de soltarlo.
            if (visualizer === medidor && waveform != null) alLlegar(waveform, samplingRate)
        }

        override fun onFftDataCapture(visualizer: Visualizer?, fft: ByteArray?, samplingRate: Int) = Unit
    }

    /** Empieza o para. Barato si no cambia nada: se repite en cada mirada. */
    fun medir(si: Boolean) {
        if (!si || !puede) return soltar()
        if (medidor == null && runCatching(::abrir).isFailure) {
            fallo = true
            soltar()
        }
    }

    private fun abrir() {
        // El 0 es todo lo que suena.
        val nuevo = Visualizer(0).also { medidor = it }
        fun bien(como: Int) = check(como == Visualizer.SUCCESS)
        bien(nuevo.setCaptureSize(Visualizer.getCaptureSizeRange()[1]))
        bien(nuevo.setDataCaptureListener(oido, Visualizer.getMaxCaptureRate(), true, false))
        bien(nuevo.setEnabled(true))
    }

    private fun soltar() {
        medidor?.release()
        medidor = null
    }
}
