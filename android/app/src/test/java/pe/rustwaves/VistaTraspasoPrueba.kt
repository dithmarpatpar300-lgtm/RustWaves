package pe.rustwaves

// La prueba de VistaTraspaso.kt, que no usa Android. Se corre como la de MusicaDeAqui.kt.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

private fun bytes(letras: String) = letras.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

private const val SIN_CUENTAS = "000000000000000000000000000000000000000000000000ffffffffffffffff"

/** Los mismos bytes están en `traspaso.rs`: si cambia uno, cambian los dos. */
private fun losBytesDeRust() {
    val archivos = VistaTraspaso.de(
        bytes(
            "00000007" + "01" + "01" + "01" + "03" + "01" + "00" + "00" + "0000000000000000" +
                "0000000000000102" + "000000000000012c" + "0000000000000015" + "0000000000000002" +
                "03" +
                "0000000000000102" + "05" + "02" + "00" + "0009" + "6109c3b10a2e6a7067" +
                "0000000000000000" + "01" + "06" + "ff" + "0009" + "6a7565676f2e61706b" +
                "0000000000000001" + "0b" + "01" + "02" + "0005" + "782e6c6e6b",
        ),
    )!!
    espero("la cabeza", archivos.n == 7 && archivos.sale && archivos.lento)
    espero("la fase", archivos.fase == FaseTraspaso.Pasando && archivos.indice == 1)
    espero("sin acabar no hay final", archivos.fin == null && archivos.respuesta == null && archivos.corte == null)
    espero("las cuentas", archivos.van == 258L && archivos.total == 300L && archivos.porSegundo == 21L && archivos.quedan == 2L)
    espero("lo que se pinta", archivos.avance == 860 && archivos.cuenta == (2 to 2))
    val (foto, app, acceso) = archivos.archivos
    espero("un nombre con tabulador y salto llega igual", foto.nombre == "a\tñ\n.jpg" && foto.bytes == 258L)
    espero("la foto", foto.tipo == TipoTraspaso.Foto && foto.pasa && foto.aceptado && !foto.fuerte)
    espero("ya guardada", foto.resultado == ResultadoTraspaso.Guardado)
    espero("la app", app.tipo == TipoTraspaso.App && app.fuerte && app.aceptado && app.resultado == null)
    espero("lo que no pasa", acceso.tipo == TipoTraspaso.AccesoDirecto && !acceso.pasa && !acceso.tipo.pasa && !acceso.aceptado)
    espero("y por qué", acceso.resultado == ResultadoTraspaso.NoPermitido)

    val texto = VistaTraspaso.de(
        bytes("00000007" + "00" + "00" + "02" + "06" + "00" + "01" + "07" + "0000000000000102" + SIN_CUENTAS + "01" + "0002" + "c3b1"),
    )!!
    espero("no cabe", texto.fin == FinalTraspaso.Contesto && texto.respuesta == RespuestaTraspaso.SinEspacio && texto.dato == 258L)
    espero("sin cuentas", texto.quedan == null && texto.avance == 0 && texto.archivos.isEmpty())
    espero("el texto", (texto.contenido as ContenidoTraspaso.Texto).run { this.texto == "ñ" && privado })

    val enlace = VistaTraspaso.de(
        bytes(
            "00000007" + "00" + "00" + "03" + "05" + "00" + "00" + "00" + "0000000000000000" + SIN_CUENTAS +
                "00" + "0004" + "612e7065" + "000e" + "68747470733a2f2f612e70652f62",
        ),
    )!!
    espero("a la vista", enlace.fase == FaseTraspaso.ALaVista && enlace.fin == null)
    espero("el enlace", (enlace.contenido as ContenidoTraspaso.Enlace).run { dominio == "a.pe" && entera == "https://a.pe/b" && !raro })

    val corte = bytes("00000007" + "00" + "00" + "03" + "06" + "00" + "05" + "00" + "0000000000000003" + SIN_CUENTAS + "0000000000")
    espero("por qué se cortó", VistaTraspaso.de(corte)!!.corte == CorteTraspaso.PcCerrada)
    espero("sin envío", VistaTraspaso.de(ByteArray(0)) == null)
}

private fun antesDeEnviar() {
    val hola = ContenidoTraspaso.de(bytes("02000004686f6c61"))
    espero("un texto", (hola as ContenidoTraspaso.Texto).texto == "hola")
    val enlace = ContenidoTraspaso.de(bytes("03000004612e7065000b687474703a2f2f612e7065"))
    espero("un enlace", (enlace as ContenidoTraspaso.Enlace).entera == "http://a.pe")
}

private fun elResto() {
    val guardado = ResultadoTraspaso.Guardado
    val resto = Resto(5)
    // Se cortó en el tercero; el segundo no lo quisieron.
    resto.mirar(listOf(guardado, null, null, null, null))
    resto.mirar(listOf(guardado, ResultadoTraspaso.NoAceptado, ResultadoTraspaso.Fallo, null, null))
    espero("mientras va no cambia lo que se ofreció", resto.faltan.size == 5 && resto.llegaron == 0)
    // Una oferta de la PC ya ocupa su sitio: vale lo último que se vio.
    resto.anotar()
    espero("quedan tres", resto.faltan == listOf(2, 3, 4) && resto.llegaron == 1)
    resto.anotar()
    espero("no se cuenta dos veces", resto.faltan == listOf(2, 3, 4) && resto.llegaron == 1)
    resto.mirar(listOf(guardado, null, guardado))
    resto.anotar()
    espero("los números son los de la lista entera", resto.faltan == listOf(3) && resto.llegaron == 3)
    resto.mirar(emptyList())
    resto.anotar()
    espero("si ni contestaron, sigue igual", resto.faltan == listOf(3))
}

/** Lo que sostiene la conexión con la app fuera de la vista. */
private fun sinContestar() {
    fun pendiente(sale: String, fase: FaseTraspaso) = VistaTraspaso.de(
        bytes("00000007" + sale + "00" + "02" + "0${fase.ordinal}" + "00" + "00" + "00" + "0000000000000000" + SIN_CUENTAS + "00" + "0000"),
    )!!.sinContestar
    espero("lo que ofrece la PC", pendiente("00", FaseTraspaso.Mirando) && pendiente("00", FaseTraspaso.Preguntando))
    val otras = FaseTraspaso.entries - FaseTraspaso.Mirando - FaseTraspaso.Preguntando
    espero("contestado, visto o acabado ya no", otras.none { pendiente("00", it) })
    espero("ni lo que sale de aquí", FaseTraspaso.entries.none { pendiente("01", it) })
}

private fun elAviso() {
    fun lista(fuerte: Boolean) = ContenidoTraspaso.Archivos(
        listOf(ArchivoTraspaso("a", 1, TipoTraspaso.Foto, pasa = true, aceptado = false, fuerte, null)),
    )
    val foto = lista(false)
    val texto = ContenidoTraspaso.Texto("a", false)
    espero("con botones desde Android 12", ModoAviso.de(foto, false, 31) == ModoAviso.ConBotones)
    espero("antes, sin ellos", ModoAviso.de(foto, false, 30) == ModoAviso.SinBotones)
    espero("bloqueado no dice qué es", ModoAviso.de(foto, true, 36) == ModoAviso.Generico && ModoAviso.de(texto, true, 36) == ModoAviso.Generico)
    espero("un programa tampoco", ModoAviso.de(lista(true), false, 36) == ModoAviso.Generico)
    espero("en un texto no hay nada que aceptar", ModoAviso.de(texto, false, 36) == ModoAviso.SinBotones)
}

fun main() {
    losBytesDeRust()
    antesDeEnviar()
    elResto()
    sinContestar()
    elAviso()
    println("bien")
}
