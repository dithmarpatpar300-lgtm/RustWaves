package pe.rustwaves

import pe.rustwaves.TipoTraspaso.App
import pe.rustwaves.TipoTraspaso.Comprimido
import pe.rustwaves.TipoTraspaso.DeOtroSistema
import pe.rustwaves.TipoTraspaso.Desconocido
import pe.rustwaves.TipoTraspaso.Documento
import pe.rustwaves.TipoTraspaso.Foto
import pe.rustwaves.TipoTraspaso.Macros
import pe.rustwaves.TipoTraspaso.Musica
import pe.rustwaves.TipoTraspaso.Pdf
import pe.rustwaves.TipoTraspaso.Programa
import pe.rustwaves.TipoTraspaso.Video

// Qué dice la hoja de enviar y recibir en cada momento, sin Android para poder probarlo solo.

/** Lo que se dibuja a la izquierda de una fila o de un aviso. */
enum class Dibujo { Foto, Video, Nota, Archivo, Programa, Enlace, Alerta, Cerrar, Hora, Wifi, Escudo, Ajustes, Celular, Subir, Cambio }

/** Una cosa, o un montón del mismo tipo, con lo que pesa. */
class FilaTraspaso(val dibujo: Dibujo, val nombre: String, val nota: String, val fuerte: Boolean = false)

/** Lo que un aviso ofrece hacer. */
enum class Remedio {
    /** El mismo envío, desde lo que faltaba. */
    OtraVez,

    /** Lo mismo, cuando algo ya llegó. */
    ElResto,

    /** La página de un `.url`, en vez de su archivo. */
    LaPagina,
    ;

    fun dicho() = when (this) {
        OtraVez -> tx("Otra vez", "Try again")
        ElResto -> tx("Enviar el resto", "Send the rest")
        LaPagina -> tx("Enviarla", "Send it")
    }
}

/** Algo que no salió: por qué de verdad y, si se puede, qué hacer. */
class Contratiempo(val dibujo: Dibujo, val titulo: String, val nota: String, val remedio: Remedio? = null)

object TextosTraspaso {
    /** Con más, un resumen por tipo en vez de cada nombre. */
    const val A_LA_VISTA = 3

    /** `DE_LINUX` de `tipo.rs`: lo demás que no se abre aquí es de Windows. */
    val DE_LINUX = "appimage deb rpm run flatpak flatpakref flatpakrepo snap bash zsh out bin so ko".split(' ')

    private fun carpeta() = tx("Descargas › RustWaves", "Downloads › RustWaves")

    fun peso(bytes: Long, van: Long? = null) = Traspaso.enTamano(bytes, van)

    private fun peso(lista: List<ArchivoTraspaso>) = peso(lista.sumOf { it.bytes })

    // --- Qué son. ---

    private fun deLinux(archivo: ArchivoTraspaso) = ReglasTraspaso.finalDe(archivo.nombre) in DE_LINUX

    /** Los que se cuentan juntos, y el nombre de uno y de varios. */
    private enum class Clase(val dibujo: Dibujo) {
        Fotos(Dibujo.Foto),
        Videos(Dibujo.Video),
        FotosYVideos(Dibujo.Foto),
        Canciones(Dibujo.Nota),
        Documentos(Dibujo.Archivo),
        Apps(Dibujo.Programa),
        DeWindows(Dibujo.Programa),
        DeLinux(Dibujo.Programa),
        PocoComunes(Dibujo.Archivo),
        Archivos(Dibujo.Archivo),
        ;

        fun uno() = when (this) {
            Fotos -> tx("una foto", "a photo")
            Videos -> tx("un video", "a video")
            Canciones -> tx("una canción", "a song")
            Documentos -> tx("un documento", "a document")
            Apps -> tx("una app", "an app")
            DeWindows -> tx("un programa de Windows", "a Windows program")
            DeLinux -> tx("un programa de Linux", "a Linux program")
            PocoComunes -> tx("un archivo poco común", "an unusual file")
            FotosYVideos, Archivos -> tx("un archivo", "a file")
        }

        /** Sin la cifra. */
        fun varios() = when (this) {
            Fotos -> tx("fotos", "photos")
            Videos -> tx("videos", "videos")
            FotosYVideos -> tx("fotos y videos", "photos and videos")
            Canciones -> tx("canciones", "songs")
            Documentos -> tx("documentos", "documents")
            Apps -> tx("apps", "apps")
            DeWindows -> tx("programas de Windows", "Windows programs")
            DeLinux -> tx("programas de Linux", "Linux programs")
            PocoComunes -> tx("archivos poco comunes", "unusual files")
            Archivos -> tx("archivos", "files")
        }
    }

    private fun clase(archivo: ArchivoTraspaso) = when (archivo.tipo) {
        Foto -> Clase.Fotos
        Video -> Clase.Videos
        Musica -> Clase.Canciones
        Pdf, Documento, Macros -> Clase.Documentos
        App -> Clase.Apps
        Programa, DeOtroSistema -> if (deLinux(archivo)) Clase.DeLinux else Clase.DeWindows
        Desconocido -> Clase.PocoComunes
        else -> Clase.Archivos
    }

    /** «3 fotos», «un video», «21 archivos». */
    fun cuantos(lista: List<ArchivoTraspaso>): String {
        val clases = lista.map(::clase).toSet()
        val una = clases.singleOrNull()
            // En un título, «un documento» es «un archivo»: así lo dice la PC.
            ?.takeIf { it == Clase.Fotos || it == Clase.Videos || it == Clase.Apps || it == Clase.PocoComunes }
            ?: if (clases == setOf(Clase.Fotos, Clase.Videos)) Clase.FotosYVideos else Clase.Archivos
        return if (lista.size == 1) una.uno() else "${lista.size} ${una.varios()}"
    }

    /** Lo que es de verdad, si conviene decirlo. */
    fun queEs(archivo: ArchivoTraspaso) = when (clase(archivo)) {
        Clase.Apps -> tx("App de Android", "Android app")
        Clase.DeWindows -> tx("Programa de Windows", "Windows program")
        Clase.DeLinux -> tx("Programa de Linux", "Linux program")
        Clase.PocoComunes -> tx("Tipo desconocido", "Unknown type")
        else -> null
    }

    /** Uno solo, con su nombre entero. `nombre`: el que tiene de verdad, si ya se guardó. */
    fun fila(archivo: ArchivoTraspaso, fuerte: Boolean = false, nombre: String = archivo.nombre) =
        FilaTraspaso(clase(archivo).dibujo, nombre, listOfNotNull(queEs(archivo), peso(archivo.bytes)).joinToString(" · "), fuerte)

    /** Cada uno si son pocos; si no, un montón por tipo. */
    fun filas(lista: List<ArchivoTraspaso>) = if (lista.size <= A_LA_VISTA) lista.map { fila(it) } else resumen(lista)

    fun resumen(lista: List<ArchivoTraspaso>): List<FilaTraspaso> {
        val deTodo = lista.map(::clase).toSet()
        val juntas = deTodo.containsAll(listOf(Clase.Fotos, Clase.Videos))
        val grupos = lista.groupBy {
            when (val suya = clase(it)) {
                Clase.Fotos, Clase.Videos -> if (juntas) Clase.FotosYVideos else suya
                Clase.PocoComunes -> Clase.Archivos
                else -> suya
            }
        }
        return grupos.toSortedMap().map { (clase, suyos) ->
            val nombre = if (suyos.size == 1) "1 " + clase.uno().substringAfter(' ') else "${suyos.size} ${clase.varios()}"
            FilaTraspaso(clase.dibujo, nombre, peso(suyos))
        }
    }

    // --- Antes de enviar. ---

    /** `pc`, su nombre; vacío si aún no se sabe. */
    fun notaDeConfirmar(lista: List<ArchivoTraspaso>, pc: String): String {
        val uno = lista.singleOrNull()
        val suPc = pc.ifEmpty { tx("tu PC", "your PC") }
        return when {
            uno != null && clase(uno) == Clase.DeWindows ->
                tx("Es un programa. Tu PC te pedirá confirmarlo aparte.", "It's a program. Your PC will ask you about it separately.")
            // Su nombre y su peso ya están en la fila.
            uno != null && uno.tipo != Foto -> tx("Llega a Descargas de $suPc.", "It goes to Downloads on $suPc.")
            uno != null -> tx("Una foto · ${peso(lista)}. Llega a Descargas de $suPc.", "A photo · ${peso(lista)}. It goes to Downloads on $suPc.")
            else -> "${cuantos(lista)} · ${peso(lista)}. " + tx("Llegan a Descargas de $suPc.", "They go to Downloads on $suPc.")
        }
    }

    fun noSeLeyo(nombres: List<String>) = when (val uno = nombres.singleOrNull()) {
        null -> tx("No se pudieron leer ${nombres.size} archivos.", "${nombres.size} files couldn't be read.")
        // La otra app no dijo ni su nombre.
        "" -> tx("No se pudo leer el archivo.", "Couldn't read the file.")
        else -> tx("No se pudo leer $uno.", "Couldn't read $uno.")
    }

    /** Sin nombres, la foto recién tomada. */
    fun nadaSeLeyo(nombres: List<String>) = Contratiempo(
        Dibujo.Archivo,
        if (nombres.isEmpty()) tx("No se pudo leer la foto", "Couldn't read the photo") else noSeLeyo(nombres).dropLast(1),
        nadaSalio(),
    )

    /** Los que no pasan, por su motivo. */
    fun noPasa(tipo: TipoTraspaso, solo: Boolean) = when (tipo) {
        TipoTraspaso.AccesoDirecto -> Contratiempo(
            Dibujo.Cambio,
            tx("Los accesos directos no se envían", "Shortcuts can't be sent"),
            tx("Solo sirven en su PC. Envía el original.", "They only work on their own PC. Send the original."),
        )
        TipoTraspaso.EsEnlace -> Contratiempo(
            Dibujo.Enlace,
            tx("Esto es un enlace", "This is a link"),
            tx("El archivo no pasa, pero la página sí.", "The file can't be sent, but the page can."),
            if (solo) Remedio.LaPagina else null,
        )
        else -> Contratiempo(
            Dibujo.Alerta,
            tx("Este tipo no se envía", "This type can't be sent"),
            tx("Windows puede usarlo sin que lo abras.", "Windows can use it without you opening it."),
        )
    }

    // --- Un texto, antes de enviarlo. ---

    /** `copiado`: viene de «Lo copiado»; con `leido`, de un código; si no, de «Compartir». */
    fun tituloDeTexto(privado: Boolean, copiado: Boolean, leido: Leido?) = when {
        leido?.wifi == "" -> tx("Clave de un wifi", "Wi-Fi password")
        leido?.wifi != null -> tx("Clave del wifi «${leido.wifi}»", "Password for “${leido.wifi}”")
        privado -> tx("Parece una clave", "This looks like a password")
        copiado -> tx("Enviar lo copiado", "Send what I copied")
        else -> tx("Enviar a tu PC", "Send to your PC")
    }

    fun notaDeTexto(que: ContenidoTraspaso, privado: Boolean, leido: Leido?) = when {
        leido?.wifi != null ->
            tx("Solo se envía la clave. En tu PC también llegará tapada.", "Only the password is sent. It will arrive hidden on your PC too.")
        privado -> tx("En tu PC también llegará tapada.", "It will arrive hidden on your PC too.")
        que is ContenidoTraspaso.Enlace && que.raro -> notaDeEnlace(raro = true)
        else -> rotulo(que, leido).orEmpty()
    }

    /** La de un wifi ya se sabe que es una clave: no hay de qué dudar. */
    fun siDeTexto(privado: Boolean, leido: Leido?) =
        if (privado && leido?.wifi == null) tx("Enviar igual", "Send anyway") else tx("Enviar", "Send")

    /** De qué código salió un texto. Un enlace y una clave ya dicen lo que son. */
    fun rotulo(que: ContenidoTraspaso, leido: Leido?) = leido?.clase?.dicho().takeIf { que is ContenidoTraspaso.Texto && !que.privado }

    /** El título y la nota de lo leído que no se envía. */
    fun delCodigo(que: AvisoTraspaso.Codigo) = when (que) {
        AvisoTraspaso.Codigo.DeEmparejar -> Pair(
            tx("Este código es para emparejar", "This code is for pairing"),
            nadaSalio() + tx(" Para unir otra PC, usa «Emparejar otra PC» en Ajustes.", " To pair another PC, use “Pair another PC” in Settings."),
        )
        AvisoTraspaso.Codigo.SinTexto -> Pair(tx("Este código no trae texto", "This code has no text"), nadaSalio())
        AvisoTraspaso.Codigo.SinClave -> Pair(tx("Este código no trae la clave", "This code has no password"), nadaSalio())
        AvisoTraspaso.Codigo.SinLector -> Pair(
            tx("No se pudo abrir el lector", "Couldn't open the scanner"),
            tx(
                "Lo pone Google, y este celular no lo tiene listo. Prueba con internet.",
                "It comes from Google, and this phone doesn't have it ready. Connect to the internet and try again.",
            ),
        )
    }

    // --- Por qué no salió. ---

    fun noCabe(porQue: Tope) = when (porQue) {
        Tope.MuyGrande -> Contratiempo(
            Dibujo.Video,
            tx("Es demasiado grande", "It's too big"),
            tx("Hasta 2 GB por archivo y 4 GB por envío.", "Up to 2 GB per file and 4 GB in total."),
        )
        Tope.Demasiados -> Contratiempo(
            Dibujo.Foto,
            tx("Son demasiados", "Too many"),
            tx("Hasta 100 archivos por envío.", "Up to 100 files at a time."),
        )
    }

    private fun nadaSalio() = tx("No se envió nada.", "Nothing was sent.")

    private fun nadaEntro() = tx("No se guardó nada.", "Nothing was saved.")

    private fun actualiza() = Contratiempo(
        Dibujo.Subir,
        tx("Actualiza RustWaves en tu PC", "Update RustWaves on your PC"),
        tx("Su versión todavía no recibe archivos.", "Its version can't receive files yet."),
    )

    /** `otraVez`: si hay algo que volver a enviar. */
    fun noSalio(porQue: NoSalio, otraVez: Boolean) = when (porQue) {
        NoSalio.SinConexion -> Contratiempo(
            Dibujo.Wifi, tx("Tu PC no está conectada", "Your PC isn't connected"), nadaSalio(), Remedio.OtraVez.takeIf { otraVez },
        )
        NoSalio.PcAntigua -> actualiza()
        NoSalio.Ocupado -> Contratiempo(
            Dibujo.Subir, tx("Espera a que termine este envío", "Wait for this transfer to finish"), nadaSalio(), Remedio.OtraVez.takeIf { otraVez },
        )
        NoSalio.NoVale -> noSePudo(otraVez)
        NoSalio.ClaveLarga -> Contratiempo(Dibujo.Alerta, tx("Es una clave demasiado larga", "This password is too long"), tx("No se envió.", "It wasn't sent."))
    }

    private fun noSePudo(otraVez: Boolean) =
        Contratiempo(Dibujo.Alerta, tx("No se pudo enviar", "Couldn't send"), nadaSalio(), Remedio.OtraVez.takeIf { otraVez })

    /** «Llegaron 62 de 100». */
    fun llegaron(cuantos: Int, de: Int) =
        if (cuantos == 1) tx("Llegó 1 de $de", "1 of $de arrived") else tx("Llegaron $cuantos de $de", "$cuantos of $de arrived")

    /**
     * Un envío que acabó sin llegar a su fin; `null`, no hay nada que contar: lo quiso así la persona. `van` de `son` ya habían
     * llegado, contando los de antes de «Otra vez». `otraVez`: si queda algo que enviar.
     */
    fun final(v: VistaTraspaso, van: Int, son: Int, otraVez: Boolean): Contratiempo? {
        val repite = if (van > 0) Remedio.ElResto else Remedio.OtraVez
        val remedio = repite.takeIf { otraVez && v.sale }
        val nada = if (v.sale) nadaSalio() else nadaEntro()

        /** Con algo ya entregado, la cuenta es lo primero y la causa va debajo. */
        fun cortado(dibujo: Dibujo, causa: String, nota: String) =
            if (van > 0) Contratiempo(dibujo, llegaron(van, son), "$causa.", remedio) else Contratiempo(dibujo, causa, nota, remedio)
        val limpio = tx("No quedó nada a medias.", "Nothing was left half done.")
        return when (v.fin) {
            FinalTraspaso.Contesto -> if (v.sale) rechazo(v, otraVez) else noContestado(v)
            FinalTraspaso.CanceladoAqui -> if (van > 0) Contratiempo(Dibujo.Cerrar, llegaron(van, son), tx("Lo cancelaste.", "You canceled it.")) else null
            FinalTraspaso.CanceladoEnLaPc -> Contratiempo(
                Dibujo.Cerrar,
                tx("Lo cancelaron en la PC", "It was canceled on the PC"),
                if (van > 0) llegaron(van, son) + "." else nada,
            )
            FinalTraspaso.SinAvance ->
                cortado(Dibujo.Hora, tx("El envío dejó de avanzar", "The transfer stopped moving"), limpio)
            FinalTraspaso.Corte -> when (v.corte) {
                CorteTraspaso.Reemplazado -> Contratiempo(
                    Dibujo.Celular, tx("Otro celular tomó el lugar", "Another phone took over"), tx("El envío se cortó.", "The transfer stopped."),
                )
                CorteTraspaso.Olvidado -> Contratiempo(
                    Dibujo.Celular, tx("La PC ya no te reconoce", "The PC forgot you"), tx("El envío se cortó.", "The transfer stopped."),
                )
                CorteTraspaso.PcCerrada -> cortado(Dibujo.Wifi, tx("La PC se cerró", "PC closed"), limpio)
                else -> cortado(Dibujo.Wifi, tx("Se cortó la conexión", "The connection dropped"), limpio)
            }
            else -> if (van > 0) {
                Contratiempo(Dibujo.Alerta, llegaron(van, son), tx("El resto no se pudo pasar.", "The rest couldn't be sent."), remedio)
            } else if (v.sale) {
                noSePudo(otraVez)
            } else {
                Contratiempo(Dibujo.Alerta, tx("No se pudo recibir", "Couldn't receive"), nada)
            }
        }
    }

    private fun noLoAcepto() = Contratiempo(Dibujo.Cerrar, tx("Tu PC no lo aceptó", "Your PC didn't accept it"), nadaSalio())

    /** La PC contestó que no. */
    private fun rechazo(v: VistaTraspaso, otraVez: Boolean): Contratiempo {
        val remedio = Remedio.OtraVez.takeIf { otraVez }
        return when (v.respuesta) {
            RespuestaTraspaso.Rechazado -> noLoAcepto()
            RespuestaTraspaso.NadieContesto ->
                Contratiempo(Dibujo.Hora, tx("Nadie contestó en la PC", "No one answered on the PC"), nadaSalio(), remedio)
            RespuestaTraspaso.Ocupado ->
                Contratiempo(Dibujo.Hora, tx("Tu PC está ocupada", "Your PC is busy"), nadaSalio(), remedio)
            RespuestaTraspaso.NoRecibo -> Contratiempo(
                Dibujo.Escudo,
                tx("Tu PC no recibe de este celular", "Your PC doesn't receive from this phone"),
                tx("Actívalo en la PC: Celulares.", "Turn it on, on the PC: Phones."),
            )
            RespuestaTraspaso.EnPausa -> {
                val minutos = maxOf(1, (v.dato + 59) / 60)
                Contratiempo(
                    Dibujo.Hora,
                    tx("Tu PC no acepta envíos por ahora", "Your PC isn't accepting transfers right now"),
                    tx("Rechazó 3 seguidos. Prueba en $minutos ", "It declined 3 in a row. Try in $minutos ") +
                        if (minutos == 1L) tx("minuto.", "minute.") else tx("minutos.", "minutes."),
                )
            }
            RespuestaTraspaso.SinEspacio -> Contratiempo(
                Dibujo.Archivo, tx("No hay espacio en la PC", "Not enough space on the PC"), faltan(v.dato),
            )
            else -> noSePudo(otraVez)
        }
    }

    private fun faltan(bytes: Long) = tx("Faltan ${peso(bytes)}.", "${peso(bytes)} short.")

    /** Lo de la PC que no llegó a aceptarse. */
    private fun noContestado(v: VistaTraspaso) = when (v.respuesta) {
        RespuestaTraspaso.NadieContesto -> Contratiempo(
            Dibujo.Hora,
            cuantos(v.archivos.filter { it.pasa }).let { tx("Tu PC quiso enviarte $it", "Your PC wanted to send you $it") },
            tx("Pasó el minuto. No se guardó nada.", "The minute ran out. Nothing was saved."),
        )
        RespuestaTraspaso.SinEspacio ->
            Contratiempo(Dibujo.Archivo, tx("No hay espacio en tu celular", "Not enough space on your phone"), faltan(v.dato))
        else -> null
    }

    fun yaNoEsta() = Contratiempo(
        Dibujo.Hora,
        tx("Ya no está", "It's gone"),
        tx("Pasó el minuto o se cortó. Envíalo otra vez desde la PC.", "The minute ran out or it was cut off. Send it again from the PC."),
    )

    /** Android no dejó encender el servicio que recibe. */
    fun noEmpezo() = Contratiempo(
        Dibujo.Alerta,
        tx("Android no dejó empezar", "Android didn't let it start"),
        tx("No se guardó nada. Envíalo otra vez desde la PC.", "Nothing was saved. Send it again from the PC."),
    )

    // --- Mientras y al final. ---

    /** «Enviando 3 de 3». */
    fun pasando(v: VistaTraspaso): String {
        val (va, son) = v.cuenta
        val que = if (v.sale) tx("Enviando", "Sending") else tx("Recibiendo", "Receiving")
        return if (son > 1) "$que " + tx("$va de $son", "$va of $son") else que
    }

    /** `guarda`: la PC lleva un rato con uno que ya pasó entero. */
    fun notaDePasando(v: VistaTraspaso, guarda: Boolean) = "${peso(v.total, v.van)}. " +
        when {
            guarda -> tx("Tu PC lo está guardando. ", "Your PC is saving it. ")
            v.lento -> tx("Más lento, por el sonido. ", "Slower, to protect sound. ")
            else -> ""
        } + tx("Puedes salir de la app.", "You can leave the app.")

    /** En el aviso de lo que ofrece la PC. */
    fun enElAviso(cuantos: Int) = tx(if (cuantos == 1) "Se guarda en Descargas." else "Se guardan en Descargas.", "Saved to Downloads.")

    /** «3 fotos en Descargas.» */
    fun enDescargas(lista: List<ArchivoTraspaso>) =
        cuantos(lista).replaceFirstChar { it.uppercase() } + tx(" en Descargas.", " in Downloads.")

    /** Por qué falta cada uno de los que no quedaron, un renglón por motivo. */
    fun motivos(v: VistaTraspaso): List<String> = v.archivos.filter { it.resultado != ResultadoTraspaso.Guardado }
        .groupBy { it.resultado ?: ResultadoTraspaso.Fallo }.toSortedMap().map { (motivo, cuales) -> motivo(v.sale, motivo, cuales) }

    private fun motivo(sale: Boolean, motivo: ResultadoTraspaso, cuales: List<ArchivoTraspaso>): String {
        val uno = cuales.singleOrNull()
        val app = cuales.all { it.tipo == App }
        val quien = when {
            uno == null && app -> tx("${cuales.size} apps", "${cuales.size} apps")
            uno == null -> tx("${cuales.size} archivos", "${cuales.size} files")
            app && !sale -> tx("La app", "The app")
            clase(uno) == Clase.DeWindows || clase(uno) == Clase.DeLinux -> tx("El programa", "The program")
            else -> uno.nombre
        }
        fun plural(es: String, eses: String) = if (uno == null) eses else es
        fun de(que: String) = "$que: ${uno?.nombre ?: quien}."
        return when (motivo) {
            ResultadoTraspaso.NoAceptado -> {
                val lo = plural(if (app && !sale) "la" else "lo", if (app && !sale) "las" else "los")
                val donde = if (sale) tx(" en la PC", " on the PC") else ""
                tx(
                    "$quien no se ${plural("guardó", "guardaron")}: no $lo aceptaste$donde.",
                    "$quien ${plural("wasn't", "weren't")} saved: you didn't accept ${plural("it", "them")}$donde.",
                )
            }
            ResultadoTraspaso.NoSeLeyo -> noSeLeyo(cuales.map { it.nombre })
            ResultadoTraspaso.SinEspacio -> "${causa(sale, motivo)}."
            else -> de(causa(sale, motivo))
        }
    }

    /** Lo que pasó con uno, sin decir cuál. */
    private fun causa(sale: Boolean, motivo: ResultadoTraspaso?) = when (motivo) {
        ResultadoTraspaso.NoPermitido ->
            if (sale) tx("Tu PC no permite este tipo", "Your PC doesn't allow this type") else tx("Este tipo no se recibe", "This type can't be received")
        ResultadoTraspaso.Antivirus -> tx("Tu antivirus lo quitó", "Your antivirus removed it")
        ResultadoTraspaso.SinProteger -> tx("No se pudo proteger", "Couldn't protect it")
        ResultadoTraspaso.NoLoDejo ->
            if (sale) tx("Windows no dejó guardarlo", "Windows didn't let it be saved") else tx("Android no dejó guardarlo", "Android didn't let it be saved")
        ResultadoTraspaso.SinEspacio ->
            if (sale) tx("No hay espacio en la PC", "Not enough space on the PC") else tx("No hay espacio en tu celular", "Not enough space on your phone")
        else -> tx("No se pudo guardar", "Couldn't save")
    }

    /** El único que había no quedó: el motivo es el título. */
    fun soloUno(v: VistaTraspaso, otraVez: Boolean): Contratiempo {
        val remedio = Remedio.OtraVez.takeIf { otraVez && v.sale }
        val nada = if (v.sale) tx("No quedó nada en la PC.", "Nothing was left on the PC.") else nadaEntro()
        val archivo = v.archivos.first()
        val causa = causa(v.sale, archivo.resultado)
        return when (archivo.resultado) {
            ResultadoTraspaso.NoAceptado -> noLoAcepto()
            ResultadoTraspaso.NoPermitido -> Contratiempo(
                Dibujo.Ajustes, causa, if (v.sale) tx("Lo decide la configuración de Windows.", "Windows settings decide this.") else nada,
            )
            ResultadoTraspaso.Antivirus -> Contratiempo(Dibujo.Escudo, causa, nada)
            ResultadoTraspaso.SinProteger -> Contratiempo(Dibujo.Escudo, causa, tx("Se borró.", "It was deleted."))
            ResultadoTraspaso.NoSeLeyo -> Contratiempo(Dibujo.Archivo, noSeLeyo(listOf(archivo.nombre)).dropLast(1), nada, remedio)
            ResultadoTraspaso.SinEspacio -> Contratiempo(Dibujo.Archivo, causa, nada, remedio)
            else -> Contratiempo(Dibujo.Alerta, causa, nada, remedio)
        }
    }

    fun guardado(lista: List<ArchivoTraspaso>) =
        if (lista.singleOrNull()?.tipo == App) tx("Guardada en Descargas", "Saved to Downloads") else tx("Guardado en Descargas", "Saved to Downloads")

    fun noLaInstala(cuantas: Int) = if (cuantas == 1) {
        tx("RustWaves no la instala. Si quieres hacerlo, ábrela desde Archivos.", "RustWaves doesn't install it. If you want to, open it from Files.")
    } else {
        tx("RustWaves no las instala. Si quieres hacerlo, ábrelas desde Archivos.", "RustWaves doesn't install them. If you want to, open them from Files.")
    }

    /** Lo demás se abre fuera de RustWaves. */
    fun seAbre(tipo: TipoTraspaso) = tipo == Foto || tipo == Video || tipo == Musica || tipo == Pdf

    /** Lo de después del dominio: «/maps/place». */
    fun resto(enlace: ContenidoTraspaso.Enlace) = enlace.entera.substringAfter("://").dropWhile { it !in "/?#" }.takeIf { it != "/" }.orEmpty()

    fun notaDeEnlace(raro: Boolean) = if (raro) {
        tx("Esta dirección usa letras poco comunes. Puede imitar a otra página.", "This address uses unusual letters. It may imitate another page.")
    } else {
        tx("No se abre solo.", "It doesn't open on its own.")
    }

    // --- La pregunta de la PC. ---

    fun primeraVez() = tx("Es la primera vez que esta PC te envía algo.", "This is the first time this PC sends you something.")

    fun seGuarda(cuantos: Int) = if (cuantos == 1) {
        tx("Se guarda en ${carpeta()} de este celular.", "Saved to ${carpeta()} on this phone.")
    } else {
        tx("Se guardan en ${carpeta()} de este celular.", "Saved to ${carpeta()} on this phone.")
    }
}

/** Lo fuerte que viene entre otras cosas: va aparte, apagado y con su interruptor. */
class ParteFuerte(val tipo: TipoTraspaso, val titulo: String, val nota: String, val indices: List<Int>)

/** Lo que ofrece la PC, para preguntarlo. `primera`: aún no se guardó nada de ella. */
class PreguntaTraspaso(private val archivos: List<ArchivoTraspaso>, primera: Boolean) {
    /** Los que se pueden aceptar: de los demás no se habla, porque la PC ya no los ofrece. */
    val pasan = archivos.filter { it.pasa }
    private val fuertes = pasan.filter { it.fuerte }

    /** Todo es una app o algo que no se sabe qué es: la pregunta entera es la fuerte. */
    val fuerte = pasan.isNotEmpty() && fuertes.size == pasan.size

    /** Lo que se guarda con «Aceptar». */
    val normales = if (fuerte) pasan else pasan - fuertes.toSet()

    val partes = if (fuerte) emptyList() else fuertes.groupBy { it.tipo }.toSortedMap().map { (tipo, suyos) -> parte(tipo, suyos) }

    val titulo = tx("Tu PC te envía ", "Your PC is sending you ") + TextosTraspaso.cuantos(pasan)

    val filas = if (fuerte) pasan.map { TextosTraspaso.fila(it, fuerte = true) } else TextosTraspaso.filas(normales)

    val hayLista = !fuerte && normales.size > TextosTraspaso.A_LA_VISTA

    val nota = listOfNotNull(
        TextosTraspaso.primeraVez().takeIf { primera },
        when {
            pasan.isEmpty() -> null
            fuerte -> peligro()
            // Lo de cada parte ya lo dice su fila.
            partes.isNotEmpty() -> null
            else -> donde()
        },
    ).joinToString(" ")

    private fun donde(): String {
        val uno = normales.singleOrNull() ?: return tx("${total()} en total. ", "${total()} in total. ") + TextosTraspaso.seGuarda(normales.size)
        val dentro = when (uno.tipo) {
            Comprimido -> tx("Puede traer programas dentro. ", "It may have programs inside. ")
            Macros -> tx("Puede traer macros. ", "It may have macros. ")
            else -> ""
        }
        return dentro + TextosTraspaso.seGuarda(1)
    }

    private fun total() = TextosTraspaso.peso(normales.sumOf { it.bytes })

    private fun peligro(): String {
        val una = pasan.size == 1
        val apps = pasan.all { it.tipo == App }
        return when {
            pasan.all { it.tipo == Desconocido } -> if (una) {
                tx("RustWaves no sabe qué es. Guárdalo solo si lo enviaste tú.", "RustWaves doesn't know what it is. Save it only if you sent it.")
            } else {
                tx("RustWaves no sabe qué son. Guárdalos solo si los enviaste tú.", "RustWaves doesn't know what they are. Save them only if you sent them.")
            }
            una -> tx("Puede dañar tu celular. Guárdala solo si la enviaste tú.", "It can harm your phone. Save it only if you sent it.")
            apps -> tx("Pueden dañar tu celular. Guárdalas solo si las enviaste tú.", "They can harm your phone. Save them only if you sent them.")
            else -> tx("Pueden dañar tu celular. Guárdalos solo si los enviaste tú.", "They can harm your phone. Save them only if you sent them.")
        }
    }

    private fun parte(tipo: TipoTraspaso, suyos: List<ArchivoTraspaso>): ParteFuerte {
        val uno = suyos.singleOrNull()
        val app = tipo == App
        val titulo = when {
            app && uno != null -> tx("1 app de Android: ", "1 Android app: ") + uno.nombre
            app -> tx("${suyos.size} apps de Android", "${suyos.size} Android apps")
            uno != null -> tx("1 archivo poco común: ", "1 unusual file: ") + uno.nombre
            else -> tx("${suyos.size} archivos poco comunes", "${suyos.size} unusual files")
        }
        val nota = when {
            app && uno != null -> tx("Puede dañar tu celular. Guardarla también", "It can harm your phone. Save it too")
            app -> tx("Pueden dañar tu celular. Guardarlas también", "They can harm your phone. Save them too")
            uno != null -> tx("RustWaves no sabe qué es. Guardarlo también", "RustWaves doesn't know what it is. Save it too")
            else -> tx("RustWaves no sabe qué son. Guardarlos también", "RustWaves doesn't know what they are. Save them too")
        }
        return ParteFuerte(tipo, titulo, nota, archivos.indices.filter { archivos[it] in suyos })
    }

    /** Lo que se acepta, por su índice en la lista entera: lo normal y las partes `encendidas`. */
    fun aceptados(encendidas: Set<TipoTraspaso>): IntArray {
        val dentro = normales.toSet()
        val aparte = partes.filter { it.tipo in encendidas }.flatMap { it.indices }.toSet()
        return archivos.indices.filter { archivos[it] in dentro || it in aparte }.toIntArray()
    }

    /** «Guardar todo igual» solo si de verdad es todo. */
    fun si(encendidas: Set<TipoTraspaso>) = when {
        partes.isNotEmpty() && partes.all { it.tipo in encendidas } -> tx("Guardar todo igual", "Save all anyway")
        fuerte || encendidas.isNotEmpty() -> tx("Guardar igual", "Save anyway")
        else -> tx("Aceptar", "Accept")
    }
}
