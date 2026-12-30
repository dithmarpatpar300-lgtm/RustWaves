package pe.rustwaves

import java.nio.ByteBuffer

// La prueba de TextosTraspaso.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun igual(cual: String, es: Any?, debe: Any?) = espero("$cual: «$es» y no «$debe»", es == debe)

private const val MB = 1_000_000L

private fun archivo(nombre: String, mb: Long, tipo: TipoTraspaso, resultado: ResultadoTraspaso? = null) = ArchivoTraspaso(
    nombre, mb * MB, tipo, tipo.pasa, aceptado = tipo.pasa, fuerte = tipo == TipoTraspaso.App || tipo == TipoTraspaso.Desconocido, resultado,
)

private fun fotos(cuantas: Int) = List(cuantas) { archivo("IMG_$it.jpg", 4, TipoTraspaso.Foto) }

private val JUEGO = archivo("juego.apk", 86, TipoTraspaso.App)

/** Como lo cuenta Rust. */
private fun vista(
    sale: Boolean,
    fase: FaseTraspaso,
    archivos: List<ArchivoTraspaso>,
    fin: FinalTraspaso = FinalTraspaso.Listo,
    respuesta: RespuestaTraspaso = RespuestaTraspaso.Acepta,
    dato: Long = 0,
    van: Long = 0,
    indice: Int = 0,
    lento: Boolean = false,
): VistaTraspaso {
    val datos = ByteBuffer.allocate(20_000).putInt(7)
    for (uno in listOf(if (sale) 1 else 0, if (lento) 1 else 0, 1, fase.ordinal, indice, fin.ordinal, respuesta.ordinal)) datos.put(uno.toByte())
    datos.putLong(dato).putLong(van).putLong(archivos.filter { it.aceptado }.sumOf { it.bytes }).putLong(0).putLong(-1)
    datos.put(archivos.size.toByte())
    for (a in archivos) {
        val marcas = (if (a.pasa) 0 else 1) + (if (a.aceptado) 2 else 0) + (if (a.fuerte) 4 else 0)
        val nombre = a.nombre.toByteArray()
        datos.putLong(a.bytes).put(a.tipo.ordinal.toByte()).put(marcas.toByte()).put((a.resultado?.ordinal ?: -1).toByte())
        datos.putShort(nombre.size.toShort()).put(nombre)
    }
    return VistaTraspaso.de(datos.array().copyOf(datos.position()))!!
}

private fun contesto(respuesta: RespuestaTraspaso, dato: Long = 0, sale: Boolean = true, lista: List<ArchivoTraspaso> = fotos(3)) =
    vista(sale, FaseTraspaso.Fin, lista, FinalTraspaso.Contesto, respuesta, dato)

private fun antesDeEnviar() {
    igual(
        "tres fotos",
        TextosTraspaso.notaDeConfirmar(fotos(3), "PC-ESCRITORIO"),
        "3 fotos · 12 MB. Llegan a Descargas de PC-ESCRITORIO.",
    )
    igual("sin el nombre de la PC", TextosTraspaso.notaDeConfirmar(fotos(3), ""), "3 fotos · 12 MB. Llegan a Descargas de tu PC.")
    val programa = archivo("Instalador.exe", 48, TipoTraspaso.DeOtroSistema)
    igual("un programa avisa", TextosTraspaso.notaDeConfirmar(listOf(programa), "PC"), "Es un programa. Tu PC te pedirá confirmarlo aparte.")
    igual("y dice qué es", TextosTraspaso.fila(programa).nota, "Programa de Windows · 48 MB")
    igual("uno de Linux no es de Windows", TextosTraspaso.fila(archivo("a.deb", 1, TipoTraspaso.DeOtroSistema)).nota, "Programa de Linux · 1 MB")
    igual("el dibujo es el del tipo", TextosTraspaso.fila(archivo("a.mp4", 1, TipoTraspaso.Video)).dibujo, Dibujo.Video)
    igual("uno que no se leyó", TextosTraspaso.nadaSeLeyo(listOf("Playa.jpg")).titulo, "No se pudo leer Playa.jpg")
    igual("la otra app no dijo el nombre", TextosTraspaso.nadaSeLeyo(listOf("")).titulo, "No se pudo leer el archivo")
    igual("ninguno tiene nombre", TextosTraspaso.nadaSeLeyo(emptyList()).titulo, "No se pudo leer la foto")
    igual("un acceso", TextosTraspaso.noPasa(TipoTraspaso.AccesoDirecto, true).titulo, "Los accesos directos no se envían")
    igual("la página, si va sola", TextosTraspaso.noPasa(TipoTraspaso.EsEnlace, true).remedio, Remedio.LaPagina)
    igual("entre otros no", TextosTraspaso.noPasa(TipoTraspaso.EsEnlace, false).remedio, null)
}

private fun laPregunta() {
    val video = PreguntaTraspaso(listOf(archivo("Cumple.mp4", 86, TipoTraspaso.Video)), primera = false)
    igual("un video", video.titulo, "Tu PC te envía un video")
    igual("dónde queda", video.nota, "Se guarda en Descargas › RustWaves de este celular.")
    igual("aceptar", video.si(emptySet()), "Aceptar")
    espero("sin nada fuerte", !video.fuerte && video.partes.isEmpty() && !video.hayLista)

    val app = PreguntaTraspaso(listOf(JUEGO), primera = false)
    espero("una app es fuerte entera", app.fuerte && app.partes.isEmpty() && app.filas.single().fuerte)
    igual("una app", app.titulo, "Tu PC te envía una app")
    igual("qué es", app.filas.single().nota, "App de Android · 86 MB")
    igual("el peligro", app.nota, "Puede dañar tu celular. Guárdala solo si la enviaste tú.")
    igual("guardar igual", app.si(emptySet()), "Guardar igual")
    igual("se acepta ella", app.aceptados(emptySet()).toList(), listOf(0))

    val raro = PreguntaTraspaso(listOf(archivo("cosa.xyz", 1, TipoTraspaso.Desconocido)), primera = false)
    igual("poco común", raro.titulo, "Tu PC te envía un archivo poco común")
    igual("no sabe qué es", raro.nota, "RustWaves no sabe qué es. Guárdalo solo si lo enviaste tú.")

    // 18 fotos y videos, 2 documentos y la app en medio, con un acceso que no se puede recibir.
    val mezcla = fotos(17) + archivo("Cumple.mp4", 40, TipoTraspaso.Video) + JUEGO +
        archivo("x.lnk", 1, TipoTraspaso.AccesoDirecto) + archivo("a.pdf", 1, TipoTraspaso.Pdf) + archivo("b.docx", 1, TipoTraspaso.Documento)
    val muchos = PreguntaTraspaso(mezcla, primera = false)
    igual("lo que no pasa no se cuenta", muchos.titulo, "Tu PC te envía 21 archivos")
    igual("el resumen", muchos.filas.map { it.nombre }, listOf("18 fotos y videos", "2 documentos"))
    val parte = muchos.partes.single()
    igual("la parte", parte.titulo to parte.nota, "1 app de Android: juego.apk" to "Puede dañar tu celular. Guardarla también")
    igual("apagada, no entra", muchos.aceptados(emptySet()).toList(), (0..17) + listOf(20, 21))
    igual("encendida, sí", muchos.aceptados(setOf(TipoTraspaso.App)).toList(), (0..18) + listOf(20, 21))
    igual("todo igual", muchos.si(setOf(TipoTraspaso.App)), "Guardar todo igual")
    val dos = PreguntaTraspaso(mezcla + archivo("cosa.xyz", 1, TipoTraspaso.Desconocido), primera = false)
    igual("no es todo", dos.si(setOf(TipoTraspaso.App)), "Guardar igual")
    igual("cada tipo con lo suyo", dos.aceptados(setOf(TipoTraspaso.Desconocido)).toList(), (0..17) + listOf(20, 21, 22))

    val primera = PreguntaTraspaso(fotos(3), primera = true)
    igual("la primera vez", primera.nota.substringBefore(". "), "Es la primera vez que esta PC te envía algo")
    igual("dentro puede haber más", PreguntaTraspaso(listOf(archivo("a.zip", 1, TipoTraspaso.Comprimido)), false).nota.substringBefore('.'), "Puede traer programas dentro")
    igual("macros", PreguntaTraspaso(listOf(archivo("a.xlsm", 1, TipoTraspaso.Macros)), false).nota.substringBefore('.'), "Puede traer macros")
    igual("nada que recibir", PreguntaTraspaso(listOf(archivo("x.lnk", 1, TipoTraspaso.AccesoDirecto)), false).aceptados(emptySet()).size, 0)
}

private fun elAvance() {
    val v = vista(true, FaseTraspaso.Pasando, fotos(3), van = 8 * MB, indice = 2)
    igual("cuál va", TextosTraspaso.pasando(v), "Enviando 3 de 3")
    igual("cuánto va", TextosTraspaso.notaDePasando(v, guarda = false), "8 de 12 MB. Puedes salir de la app.")
    val uno = vista(false, FaseTraspaso.Pasando, fotos(1), van = 2 * MB, lento = true)
    igual("uno solo no se cuenta", TextosTraspaso.pasando(uno), "Recibiendo")
    igual("lento", TextosTraspaso.notaDePasando(uno, guarda = false), "2 de 4 MB. Más lento, por el sonido. Puedes salir de la app.")
    val entero = vista(true, FaseTraspaso.Guardando, fotos(1), van = 4 * MB, lento = true)
    igual("quieto porque la PC lo guarda", TextosTraspaso.notaDePasando(entero, guarda = true), "4 de 4 MB. Tu PC lo está guardando. Puedes salir de la app.")
    igual("el aviso de uno", TextosTraspaso.enElAviso(1), "Se guarda en Descargas.")
    igual("y el de varios", TextosTraspaso.enElAviso(3), "Se guardan en Descargas.")
    igual("un decimal de verdad se queda", TextosTraspaso.peso(12_400_000, 7_900_000), "7,9 de 12,4 MB")
    igual("los primeros megas de un giga se ven", TextosTraspaso.peso(1_073_741_824, 121_000_000), "121 MB de 1,1 GB")
    igual("recién empieza", TextosTraspaso.peso(1_073_741_824, 0), "0 de 1,1 GB")
    igual("10 no pierde el cero", TextosTraspaso.peso(10 * MB), "10 MB")
}

private fun comoAcabo() {
    fun titulo(v: VistaTraspaso, van: Int = 0, son: Int = 3, otraVez: Boolean = true) = TextosTraspaso.final(v, van, son, otraVez)?.titulo
    val no = TextosTraspaso.final(contesto(RespuestaTraspaso.Rechazado), 0, 3, otraVez = true)!!
    igual("no lo aceptó", no.titulo to no.nota, "Tu PC no lo aceptó" to "No se envió nada.")
    igual("a un no, no se insiste", no.remedio, null)
    val nadie = TextosTraspaso.final(contesto(RespuestaTraspaso.NadieContesto), 0, 3, otraVez = true)!!
    igual("nadie contestó", nadie.titulo to nadie.remedio, "Nadie contestó en la PC" to Remedio.OtraVez)
    igual("sin nada que repetir", TextosTraspaso.final(contesto(RespuestaTraspaso.NadieContesto), 0, 3, otraVez = false)!!.remedio, null)
    igual("en pausa", TextosTraspaso.final(contesto(RespuestaTraspaso.EnPausa, 541), 0, 3, true)!!.nota, "Rechazó 3 seguidos. Prueba en 10 minutos.")
    igual("un minuto", TextosTraspaso.final(contesto(RespuestaTraspaso.EnPausa, 12), 0, 3, true)!!.nota, "Rechazó 3 seguidos. Prueba en 1 minuto.")
    igual("espacio", TextosTraspaso.final(contesto(RespuestaTraspaso.SinEspacio, 2100 * MB), 0, 3, true)!!.nota, "Faltan 2,1 GB.")
    igual("apagado allá", titulo(contesto(RespuestaTraspaso.NoRecibo)), "Tu PC no recibe de este celular")

    igual("lo que rechacé yo no se cuenta", titulo(contesto(RespuestaTraspaso.Rechazado, sale = false)), null)
    igual("lo que venció, sí", titulo(contesto(RespuestaTraspaso.NadieContesto, sale = false)), "Tu PC quiso enviarte 3 fotos")

    val corte = vista(true, FaseTraspaso.Fin, fotos(100), FinalTraspaso.Corte)
    igual("sin nada entregado", titulo(corte, 0, 100), "Se cortó la conexión")
    val resto = TextosTraspaso.final(corte, 62, 100, otraVez = true)!!
    igual("con algo", Triple(resto.titulo, resto.nota, resto.remedio), Triple("Llegaron 62 de 100", "Se cortó la conexión.", Remedio.ElResto))
    igual("de la PC no se repite", TextosTraspaso.final(vista(false, FaseTraspaso.Fin, fotos(9), FinalTraspaso.Corte), 2, 9, true)!!.remedio, null)
    igual("otro celular", titulo(vista(true, FaseTraspaso.Fin, fotos(3), FinalTraspaso.Corte, dato = 1)), "Otro celular tomó el lugar")
    igual("la PC se cerró", titulo(vista(true, FaseTraspaso.Fin, fotos(3), FinalTraspaso.Corte, dato = 3)), "La PC se cerró")
    val alla = TextosTraspaso.final(vista(true, FaseTraspaso.Fin, fotos(100), FinalTraspaso.CanceladoEnLaPc), 12, 100, true)!!
    igual("cancelado allá", Triple(alla.titulo, alla.nota, alla.remedio), Triple("Lo cancelaron en la PC", "Llegaron 12 de 100.", null))
    igual("cancelado aquí sin nada", titulo(vista(true, FaseTraspaso.Fin, fotos(3), FinalTraspaso.CanceladoAqui)), null)
}

private fun loQueQuedo() {
    igual("en Descargas", TextosTraspaso.enDescargas(fotos(3)), "3 fotos en Descargas.")
    igual("una", TextosTraspaso.enDescargas(fotos(1)), "Una foto en Descargas.")
    igual("una app es guardada", TextosTraspaso.guardado(listOf(JUEGO)), "Guardada en Descargas")
    igual("lo demás, guardado", TextosTraspaso.guardado(fotos(1)), "Guardado en Descargas")
    espero("se abre lo que se mira", TextosTraspaso.seAbre(TipoTraspaso.Pdf) && TextosTraspaso.seAbre(TipoTraspaso.Musica))
    espero("y nada más", TipoTraspaso.entries.count(TextosTraspaso::seAbre) == 4)

    fun motivos(vararg malos: ArchivoTraspaso, sale: Boolean = true) =
        TextosTraspaso.motivos(vista(sale, FaseTraspaso.Fin, List(20) { archivo("$it.jpg", 1, TipoTraspaso.Foto, ResultadoTraspaso.Guardado) } + malos))
    val exe = archivo("a.exe", 1, TipoTraspaso.DeOtroSistema, ResultadoTraspaso.NoAceptado)
    igual("el programa", motivos(exe), listOf("El programa no se guardó: no lo aceptaste en la PC."))
    val app = archivo("juego.apk", 1, TipoTraspaso.App, ResultadoTraspaso.NoAceptado)
    igual("la app", motivos(app, sale = false), listOf("La app no se guardó: no la aceptaste."))
    igual("dos", motivos(exe, exe), listOf("2 archivos no se guardaron: no los aceptaste en la PC."))
    igual(
        "un renglón por motivo",
        motivos(archivo("a.exe", 1, TipoTraspaso.DeOtroSistema, ResultadoTraspaso.Antivirus), archivo("b.jpg", 1, TipoTraspaso.Foto, ResultadoTraspaso.NoSeLeyo)),
        listOf("Tu antivirus lo quitó: a.exe.", "No se pudo leer b.jpg."),
    )
    val solo = vista(true, FaseTraspaso.Fin, listOf(archivo("a.exe", 1, TipoTraspaso.DeOtroSistema, ResultadoTraspaso.NoPermitido)))
    igual("no lo permite", TextosTraspaso.soloUno(solo, true).run { titulo to nota }, "Tu PC no permite este tipo" to "Lo decide la configuración de Windows.")
}

private fun unEnlace() {
    fun resto(entera: String) = TextosTraspaso.resto(ContenidoTraspaso.Enlace("a.pe", entera, false))
    igual("lo que sigue", resto("https://a.pe/maps/place?q=1"), "/maps/place?q=1")
    igual("nada", resto("https://a.pe"), "")
    igual("una barra sola", resto("https://a.pe/"), "")
    igual("sin barra", resto("https://a.pe?q=1"), "?q=1")
}

private val QR = Leido(ClaseCodigo.Qr)
private val BARRAS = Leido(ClaseCodigo.Barras)
private val DE_CASA = Leido(ClaseCodigo.Qr, "Casa")
private val DE_UN_WIFI = Leido(ClaseCodigo.Qr, "")
private val NUMERO = ContenidoTraspaso.Texto("9786123045678", false)
private val CLAVE = ContenidoTraspaso.Texto("secreta", true)

private fun unCodigo() {
    fun titulo(privado: Boolean, leido: Leido?, copiado: Boolean = false) = TextosTraspaso.tituloDeTexto(privado, copiado, leido)
    igual("un código cualquiera", titulo(false, BARRAS), "Enviar a tu PC")
    igual("la clave de una red", titulo(true, DE_CASA), "Clave del wifi «Casa»")
    igual("si no dice cuál", titulo(true, DE_UN_WIFI), "Clave de un wifi")
    igual("la de dos pasos", titulo(true, QR), "Parece una clave")
    igual("lo copiado, como siempre", titulo(false, null, copiado = true), "Enviar lo copiado")
    igual("una clave copiada, también", titulo(true, null, copiado = true), "Parece una clave")
    igual("y lo compartido", titulo(false, null), "Enviar a tu PC")

    val si = TextosTraspaso::siDeTexto
    igual("se envía sin más", listOf(si(false, QR), si(false, null), si(true, DE_CASA), si(true, DE_UN_WIFI)), List(4) { "Enviar" })
    igual("una clave que nadie dijo de qué es", listOf(si(true, QR), si(true, null)), List(2) { "Enviar igual" })

    val nota = TextosTraspaso::notaDeTexto
    val solo = "Solo se envía la clave. En tu PC también llegará tapada."
    igual("la de un wifi", listOf(nota(CLAVE, true, DE_CASA), nota(CLAVE, true, DE_UN_WIFI)), listOf(solo, solo))
    igual("otra clave", listOf(nota(CLAVE, true, QR), nota(CLAVE, true, null)), List(2) { "En tu PC también llegará tapada." })
    igual("de qué código salió", nota(NUMERO, false, BARRAS), "Código de barras")
    igual("un QR", nota(NUMERO, false, QR), "Código QR")
    igual("lo que no es de un código no dice nada", nota(NUMERO, false, null), "")
    val raro = ContenidoTraspaso.Enlace("аpple.com", "https://аpple.com", true)
    igual("el enlace raro sigue avisando", nota(raro, false, QR), TextosTraspaso.notaDeEnlace(raro = true))
    val enlace = ContenidoTraspaso.Enlace("museo.gob.pe", "https://museo.gob.pe/sala-3/audio", false)
    igual("uno normal no lleva nota", nota(enlace, false, QR), "")

    val rotulo = TextosTraspaso::rotulo
    igual("al llegar, el mismo rótulo", listOf(rotulo(NUMERO, BARRAS), rotulo(NUMERO, QR)), listOf("Código de barras", "Código QR"))
    igual("ni en un enlace, ni en una clave, ni sin código", listOf(rotulo(enlace, QR), rotulo(CLAVE, QR), rotulo(NUMERO, null)), listOf(null, null, null))

    val dice = TextosTraspaso::delCodigo
    igual(
        "el de otra PC", dice(AvisoTraspaso.Codigo.DeEmparejar),
        "Este código es para emparejar" to "No se envió nada. Para unir otra PC, usa «Emparejar otra PC» en Ajustes.",
    )
    igual("sin texto", dice(AvisoTraspaso.Codigo.SinTexto), "Este código no trae texto" to "No se envió nada.")
    igual("sin clave", dice(AvisoTraspaso.Codigo.SinClave), "Este código no trae la clave" to "No se envió nada.")
    igual(
        "sin lector", dice(AvisoTraspaso.Codigo.SinLector),
        "No se pudo abrir el lector" to "Lo pone Google, y este celular no lo tiene listo. Prueba con internet.",
    )
}

/** Cada texto cambia de idioma: ninguno se quedó en español. */
private fun enIngles() {
    val ingles = Ajustes::class.java.getDeclaredField("ingles").apply { isAccessible = true }
    ingles.setBoolean(null, true)
    igual("peso", TextosTraspaso.peso(12_400_000, 7_900_000), "7.9 of 12.4 MB")
    igual("título", PreguntaTraspaso(listOf(JUEGO), false).titulo, "Your PC is sending you an app")
    igual("uno del resumen", TextosTraspaso.resumen(fotos(3) + archivo("a.pdf", 1, TipoTraspaso.Pdf)).map { it.nombre }, listOf("3 photos", "1 document"))
    igual("cuenta", TextosTraspaso.llegaron(62, 100), "62 of 100 arrived")
    igual("la clave de una red", TextosTraspaso.tituloDeTexto(true, false, DE_CASA), "Password for “Casa”")
    igual("de una que no se dice", TextosTraspaso.tituloDeTexto(true, false, DE_UN_WIFI), "Wi-Fi password")
    igual("su nota", TextosTraspaso.notaDeTexto(CLAVE, true, DE_CASA), "Only the password is sent. It will arrive hidden on your PC too.")
    igual("los rótulos", listOf(QR, BARRAS).map { TextosTraspaso.rotulo(NUMERO, it) }, listOf("QR code", "Barcode"))
    val dice = TextosTraspaso::delCodigo
    igual(
        "el de otra PC", dice(AvisoTraspaso.Codigo.DeEmparejar),
        "This code is for pairing" to "Nothing was sent. To pair another PC, use “Pair another PC” in Settings.",
    )
    igual("sin texto", dice(AvisoTraspaso.Codigo.SinTexto), "This code has no text" to "Nothing was sent.")
    igual("sin clave", dice(AvisoTraspaso.Codigo.SinClave), "This code has no password" to "Nothing was sent.")
    igual(
        "sin lector", dice(AvisoTraspaso.Codigo.SinLector),
        "Couldn't open the scanner" to "It comes from Google, and this phone doesn't have it ready. Connect to the internet and try again.",
    )
    ingles.setBoolean(null, false)
}

fun main() {
    antesDeEnviar()
    laPregunta()
    elAvance()
    comoAcabo()
    loQueQuedo()
    unEnlace()
    unCodigo()
    enIngles()
    println("TextosTraspaso: bien")
}
