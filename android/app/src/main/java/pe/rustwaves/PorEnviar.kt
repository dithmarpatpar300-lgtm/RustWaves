package pe.rustwaves

import android.content.Intent
import android.net.Uri
import android.os.Parcelable

/** Lo que espera a que la pantalla pueda enseñarlo. Sin `data`: ni nombres ni textos deben salir en ningún registro. */
sealed interface PorEnviar {
    /** Compartidos o elegidos, sin mirar todavía. */
    class Archivos(val uris: List<Uri>) : PorEnviar

    class Mirados(val armado: Armado) : PorEnviar

    /** `copiado`: viene de «Lo copiado». `leido`: de «Leer un código». */
    class Texto(val texto: String, val privado: Boolean = false, val copiado: Boolean = false, val leido: Leido? = null) : PorEnviar

    /** Un código que no se envía, o que no se pudo leer: espera a que la app se vea para decirlo. */
    class Dicho(val que: AvisoTraspaso) : PorEnviar

    /** La que dejó la cámara en [FotoPropia]. */
    data object Foto : PorEnviar

    companion object {
        /** Lo que otra app quiere enviar con «Compartir»; `null`, el `Intent` no era para eso. */
        fun de(pide: Intent): PorEnviar? {
            if (pide.action != Intent.ACTION_SEND && pide.action != Intent.ACTION_SEND_MULTIPLE) return null
            // Al volver desde recientes, Android repite el último: ya se atendió.
            if (pide.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
            return try {
                elegir(archivos(pide), pide.getCharSequenceExtra(Intent.EXTRA_TEXT))
            } catch (_: RuntimeException) {
                // Lo armó otra app: puede venir mal hecho de cualquier forma.
                Archivos(emptyList())
            }
        }

        /** Con archivos, el texto es su pie y no se envía. Sin nada, una lista vacía: se dice que no se pudo leer. */
        fun elegir(archivos: List<Uri>, texto: CharSequence?): PorEnviar =
            if (archivos.isEmpty() && !texto.isNullOrBlank()) Texto(texto.toString()) else Archivos(archivos)

        /**
         * Si espera a que se cierre lo que hay delante. Lo que se comparte con un envío ya en marcha no espera: se dice que
         * no sale. `llevando`, [Enlace.traspasando]; `detras`, si ya esperaba; `conHoja`, la de enviar y recibir está puesta.
         */
        fun espera(que: PorEnviar, vista: VistaTraspaso?, llevando: Boolean, detras: Boolean, conHoja: Boolean) = when {
            // Lo de la PC, también recién llegado.
            vista != null && (vista.sinContestar || vista.fase == FaseTraspaso.ALaVista) -> true
            // Mientras Rust cuente alguno, falta ver cómo acabó.
            detras -> llevando || conHoja || vista != null
            // Se eligió o se leyó antes de que el otro empezara, y la foto no se puede compartir otra vez.
            else -> llevando && (que is Mirados || que is Foto || que is Dicho || que is Texto && que.leido != null)
        }

        /** Sin fiarse de que cada cosa sea una dirección. */
        @Suppress("DEPRECATION")
        private fun archivos(pide: Intent): List<Uri> {
            val varios: List<Any?> = if (pide.action == Intent.ACTION_SEND_MULTIPLE) {
                pide.getParcelableArrayListExtra<Parcelable>(Intent.EXTRA_STREAM).orEmpty()
            } else {
                listOf(pide.getParcelableExtra<Parcelable>(Intent.EXTRA_STREAM))
            }
            return varios.filterIsInstance<Uri>()
        }
    }
}

/** Qué se enseña de un envío al volver a la app. */
enum class AlVolver {
    Nada,

    /** Algo de la PC sin contestar o sin cerrar: va antes que cualquier hoja. */
    Pregunta,
    ComoVa,
    ;

    companion object {
        /** `llegaron`, [Traspaso.llegaron]. */
        fun de(vista: VistaTraspaso?, llegaron: Int): AlVolver = when (vista?.fase) {
            // Recién llegado: en cuanto se mire si cabe, llama AvisoPregunta.
            null, FaseTraspaso.Mirando -> Nada
            FaseTraspaso.Preguntando, FaseTraspaso.ALaVista -> Pregunta
            // Lo que no se aceptó o se canceló aquí ya lo sabe quien lo hizo, salvo lo que alcanzó a llegar.
            FaseTraspaso.Fin -> when (vista.fin) {
                FinalTraspaso.Contesto -> if (vista.sale) ComoVa else Nada
                FinalTraspaso.CanceladoAqui -> {
                    val algo = vista.sale && llegaron > 0 || vista.archivos.any { it.resultado == ResultadoTraspaso.Guardado }
                    if (algo) ComoVa else Nada
                }
                else -> ComoVa
            }
            FaseTraspaso.Esperando, FaseTraspaso.Pasando, FaseTraspaso.Guardando -> ComoVa
        }
    }
}
