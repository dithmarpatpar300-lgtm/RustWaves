package pe.rustwaves

/** Qué se le dice a la PC que se está mirando, en el orden de [Nativo.controlMirar]. */
enum class Mira { NADA, BARRA, HOJA }

/** Lo que se le puede pedir a la música, en el orden de [Nativo.controlMandar]. */
enum class OrdenPc { PAUSAR, SEGUIR, ANTERIOR, SIGUIENTE }

/** Lo que suena en la PC, o está en pausa, y qué deja hacer su programa. */
data class MedioPc(
    val id: Int,
    val suena: Boolean,
    val pausa: Boolean,
    val anterior: Boolean,
    val siguiente: Boolean,
    /** Si deja moverse por la canción. Solo con `dura`. */
    val salta: Boolean,
    /** El número de su carátula; 0, no tiene. */
    val caratula: Int,
    /** Por dónde va y cuánto dura, en ms; `dura` 0 si no se sabe. */
    val va: Long,
    val dura: Long,
    val programa: String,
    val titulo: String,
    val artista: String,
)

/** Un programa con música, para elegir cuál se controla. */
data class FuentePc(val id: Int, val suena: Boolean, val programa: String, val titulo: String)

/** El volumen de toda la PC. */
data class VolumenPc(val valor: Int, val mudo: Boolean, val soloCelular: Boolean)

/** Una fila del mezclador de la PC. */
data class ProgramaPc(val id: Int, val valor: Int, val mudo: Boolean, val enCelular: Boolean, val nombre: String)

/**
 * Lo que cuenta la PC de lo que se controla, como lo da [Nativo.control]. Vive
 * en memoria: ni a registros ni a archivos. Sin Android, para poder probarlo solo.
 */
data class EnControl(
    /** -1 la PC no ha dicho, 0 no sabe, 1 sí. */
    val sabe: Int,
    /** Por qué no sabe: 1, es anterior a esto. */
    val motivo: Int,
    /** -1 sin saber, 0 no lo da, 1 sí. */
    val permiso: Int,
    /** Cómo va la última orden, y su número. */
    val resultado: Int,
    val numero: Int,
    val medio: MedioPc?,
    val fuentes: List<FuentePc>,
    val pc: VolumenPc?,
    val programas: List<ProgramaPc>,
) {
    companion object {
        /** La PC, o su programa, no contestó a la última orden. */
        const val SIN_RESPUESTA = 3

        /** `null` sin conexión. Una línea que no se entiende se salta. */
        fun de(texto: String): EnControl? {
            val lineas = texto.split('\n').map { it.split('\t') }
            val cabeza = lineas[0].map { it.toIntOrNull() ?: return null }
            if (cabeza.size < 5) return null
            fun <T : Any> cada(clase: String, campos: Int, leer: (List<String>) -> T?) =
                lineas.drop(1).filter { it[0] == clase && it.size > campos }.mapNotNull { leer(it) }
            val medios = cada("medio", 12) { c ->
                MedioPc(
                    c[1].toIntOrNull() ?: return@cada null,
                    c[2] == "1", c[3] == "1", c[4] == "1", c[5] == "1", c[6] == "1",
                    c[7].toIntOrNull() ?: 0,
                    c[8].toLongOrNull() ?: 0,
                    c[9].toLongOrNull() ?: 0,
                    c[10], c[11], c[12],
                )
            }
            val fuentes = cada("fuente", 4) { c ->
                c[1].toIntOrNull()?.let { FuentePc(it, c[2] == "1", c[3], c[4]) }
            }
            val pc = cada("pc", 3) { c -> valor(c[1])?.let { VolumenPc(it, c[2] == "1", c[3] == "1") } }
            val programas = cada("programa", 5) { c ->
                val id = c[1].toIntOrNull()
                val valor = valor(c[2])
                if (id != null && valor != null) ProgramaPc(id, valor, c[3] == "1", c[4] == "1", c[5]) else null
            }
            return EnControl(
                cabeza[0], cabeza[1], cabeza[2], cabeza[3], cabeza[4],
                medios.firstOrNull(), fuentes.distinctBy { it.id }, pc.firstOrNull(), programas.distinctBy { it.id },
            )
        }

        private fun valor(texto: String) = texto.toIntOrNull()?.coerceIn(0, 100)
    }
}
