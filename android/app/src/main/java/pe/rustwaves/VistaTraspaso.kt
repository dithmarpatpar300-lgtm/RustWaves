package pe.rustwaves

import java.nio.ByteBuffer

// Lo que cuenta Rust de un envío (`traspaso.rs`), sin Android para poder probarlo solo. Los `enum` van en el mismo orden
// que sus números de allá: no se reordenan.

enum class FaseTraspaso {
    /** Recién llegado: aún no se enseña. */
    Mirando,

    /** De la PC: hay que contestar. */
    Preguntando,

    /** De aquí: se espera a que contesten en la PC. */
    Esperando,
    Pasando,

    /** Ya pasó entero y quien recibe lo guarda. */
    Guardando,

    /** Un enlace o un texto de la PC, hasta que se cierra. */
    ALaVista,
    Fin,
}

enum class FinalTraspaso {
    /** Llegó a su fin; cada archivo tiene su resultado. */
    Listo,

    /** No se aceptó: por qué, en [VistaTraspaso.respuesta]. */
    Contesto,
    CanceladoAqui,
    CanceladoEnLaPc,

    /** Dos minutos sin avanzar. */
    SinAvance,

    /** Se fue la conexión: por qué, en [VistaTraspaso.corte]. */
    Corte,
    Fallo,
}

enum class RespuestaTraspaso {
    Acepta,
    Recibido,
    Rechazado,
    NadieContesto,
    Ocupado,

    /** Quien recibe lo tiene apagado. */
    NoRecibo,

    /** Tres rechazos seguidos; [VistaTraspaso.dato], los segundos que faltan. */
    EnPausa,

    /** [VistaTraspaso.dato], los bytes que faltan. */
    SinEspacio,
    NoALaVista,
    NoValida,
    NoEntiendo,
}

enum class CorteTraspaso { Otro, Reemplazado, Olvidado, PcCerrada }

enum class ResultadoTraspaso {
    Guardado,
    NoAceptado,
    NoPermitido,
    Antivirus,
    SinProteger,
    NoLoDejo,
    NoSeLeyo,
    SinEspacio,
    Fallo,
}

/** Lo que es en el celular, por el final de su nombre. */
enum class TipoTraspaso {
    Programa,
    App,
    DeOtroSistema,
    Macros,
    Comprimido,
    Foto,
    Video,
    Musica,
    Pdf,
    Documento,
    Desconocido,
    AccesoDirecto,

    /** Un `.url`: se puede enviar su dirección ([Nativo.traspasoDeUrl]). */
    EsEnlace,
    EsteTipoNo,
    ;

    /** Estos no se envían ni se reciben. */
    val pasa get() = this < AccesoDirecto
}

/** `nombre` ya viene limpio. `resultado`, `null` mientras no se sabe. */
class ArchivoTraspaso(
    val nombre: String,
    val bytes: Long,
    val tipo: TipoTraspaso,
    val pasa: Boolean,
    val aceptado: Boolean,
    /** Con la pregunta aparte: puede instalar algo, o no se sabe qué es. */
    val fuerte: Boolean,
    val resultado: ResultadoTraspaso?,
)

/** Lo que va en un envío. Sin `data`: su contenido no debe salir en ningún registro. */
sealed interface ContenidoTraspaso {
    class Archivos(val lista: List<ArchivoTraspaso>) : ContenidoTraspaso

    class Texto(val texto: String, val privado: Boolean) : ContenidoTraspaso

    /** `raro`: su dominio se parece a otro; se enseña sin «Abrir». */
    class Enlace(val dominio: String, val entera: String, val raro: Boolean) : ContenidoTraspaso

    companion object {
        /** Qué sería un texto antes de enviarlo, como lo da [Nativo.traspasoMirarTexto]. */
        fun de(bytes: ByteArray) = ByteBuffer.wrap(bytes).run { contenido(get().toInt()) }
    }
}

/** El envío en marcha, el que acaba de terminar o el que está a la vista, como lo da [Nativo.traspasoVer]. */
class VistaTraspaso private constructor(datos: ByteBuffer) {
    val n = datos.int

    /** Lo envía este celular. */
    val sale = datos.si()

    /** Va más despacio porque suena algo entre los dos. */
    val lento = datos.si()
    private val clase = datos.get().toInt()
    val fase = datos.de(FaseTraspaso.entries)

    /** El archivo que va, en [FaseTraspaso.Pasando] y [FaseTraspaso.Guardando]. */
    val indice = datos.get().toInt()

    /** Los tres siguientes, `null` si no toca. */
    val fin = datos.de(FinalTraspaso.entries).takeIf { fase == FaseTraspaso.Fin }
    val respuesta = datos.de(RespuestaTraspaso.entries).takeIf { fin == FinalTraspaso.Contesto }
    val dato = datos.long
    val corte = if (fin == FinalTraspaso.Corte) CorteTraspaso.entries[dato.toInt()] else null

    /** En bytes. `total`, solo lo aceptado; 0 mientras no se acepta. */
    val van = datos.long
    val total = datos.long

    /** Bytes por segundo; 0, aún no se sabe. */
    val porSegundo = datos.long

    /** Los segundos que faltan; `null`, no se sabe. */
    val quedan = datos.long.takeIf { it >= 0 }
    val contenido = datos.contenido(clase)

    /** La PC espera una respuesta: sin conexión ya no se le puede dar. */
    val sinContestar get() = !sale && (fase == FaseTraspaso.Mirando || fase == FaseTraspaso.Preguntando)

    val archivos get() = (contenido as? ContenidoTraspaso.Archivos)?.lista.orEmpty()

    /** Ya se ofreció o se aceptó, y no ha acabado. */
    val enMarcha get() = fase in FaseTraspaso.Esperando..FaseTraspaso.Guardando

    /** De 0 a 1000. */
    val avance get() = if (total > 0) (van * 1000 / total).toInt().coerceIn(0, 1000) else 0

    /** Cuál va de los aceptados, desde 1, y cuántos son. */
    val cuenta get() = archivos.take(indice + 1).count { it.aceptado } to archivos.count { it.aceptado }

    companion object {
        /** `null` si no hay ninguno. */
        fun de(bytes: ByteArray) = if (bytes.isEmpty()) null else VistaTraspaso(ByteBuffer.wrap(bytes))
    }
}

private fun ByteBuffer.si() = get().toInt() != 0

private fun <T> ByteBuffer.de(todos: List<T>) = todos[get().toInt()]

private fun ByteBuffer.texto() = ByteArray(short.toInt() and 0xFFFF).also { get(it) }.toString(Charsets.UTF_8)

private fun ByteBuffer.contenido(clase: Int): ContenidoTraspaso = when (clase) {
    1 -> ContenidoTraspaso.Archivos(
        List(get().toInt()) {
            val bytes = long
            val tipo = de(TipoTraspaso.entries)
            val senas = get().toInt()
            val resultado = ResultadoTraspaso.entries.getOrNull(get().toInt())
            ArchivoTraspaso(texto(), bytes, tipo, senas and 1 == 0, senas and 2 != 0, senas and 4 != 0, resultado)
        },
    )
    2 -> si().let { privado -> ContenidoTraspaso.Texto(texto(), privado) }
    else -> si().let { raro -> ContenidoTraspaso.Enlace(texto(), texto(), raro) }
}

/**
 * Qué falta por enviar de una lista, para «Otra vez» y «Enviar el resto». Lo que en la PC no se quiso o no se permite no se
 * vuelve a ofrecer.
 */
class Resto(cuantos: Int) {
    /** Sus índices en la lista entera, en el orden en que van en el siguiente envío. */
    var faltan = List(cuantos) { it }
        private set

    /** Los que ya están en la PC. */
    var llegaron = 0
        private set

    private var vistos = emptyList<ResultadoTraspaso?>()

    /** Cómo va el envío que lleva los [faltan]. Según pasa: en cuanto acaba, una oferta de la PC puede ocupar su sitio. */
    fun mirar(resultados: List<ResultadoTraspaso?>) {
        vistos = resultados
    }

    /** Ese envío acabó como se vio la última vez. */
    fun anotar() {
        llegaron += vistos.count { it == ResultadoTraspaso.Guardado }
        faltan = faltan.filterIndexed { i, _ ->
            when (vistos.getOrNull(i)) {
                ResultadoTraspaso.Guardado, ResultadoTraspaso.NoAceptado, ResultadoTraspaso.NoPermitido -> false
                else -> true
            }
        }
        vistos = emptyList()
    }
}

/** Cómo se avisa de algo que llega con la app fuera de la vista. */
enum class ModoAviso {
    /** Sin decir qué es ni poder aceptarlo desde el aviso. */
    Generico,
    SinBotones,
    ConBotones,
    ;

    companion object {
        fun de(contenido: ContenidoTraspaso, bloqueado: Boolean, android: Int): ModoAviso {
            val fuerte = contenido is ContenidoTraspaso.Archivos && contenido.lista.any { it.fuerte }
            return when {
                bloqueado || fuerte -> Generico
                // Antes de Android 12 no se puede exigir el desbloqueo para «Aceptar».
                contenido is ContenidoTraspaso.Archivos && android >= 31 -> ConBotones
                else -> SinBotones
            }
        }
    }
}
