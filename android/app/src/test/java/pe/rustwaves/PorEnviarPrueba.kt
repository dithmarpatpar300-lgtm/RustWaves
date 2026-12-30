package pe.rustwaves

import android.net.Uri

// La prueba de lo que se decide en PorEnviar.kt sin llamar a Android. Se corre como la de MusicaDeAqui.kt, con el
// `android.jar` del SDK en el classpath: aquí solo hacen falta sus nombres.

private fun espero(cual: String, si: Boolean) {
    if (!si) throw AssertionError(cual)
}

/** Direcciones de mentira: solo se cuentan. */
@Suppress("UNCHECKED_CAST")
private fun direcciones(cuantas: Int) = List(cuantas) { "content://$it" } as List<Uri>

private fun compartido() {
    fun texto(que: PorEnviar) = (que as? PorEnviar.Texto)?.texto
    fun cuantos(que: PorEnviar) = (que as? PorEnviar.Archivos)?.uris?.size
    espero("un texto va como texto", texto(PorEnviar.elegir(direcciones(0), "Hola")) == "Hola")
    espero("un enlace también: quien envía mira si lo es", texto(PorEnviar.elegir(direcciones(0), "https://a.pe/x")) == "https://a.pe/x")
    espero("con archivos, su texto es un pie", cuantos(PorEnviar.elegir(direcciones(2), "Mira esto")) == 2)
    espero("vacío no se calla: se dice que no se pudo leer", cuantos(PorEnviar.elegir(direcciones(0), null)) == 0)
    espero("y en blanco, igual", cuantos(PorEnviar.elegir(direcciones(0), " \n\t")) == 0)
    espero("uno enorme pasa entero: su tope lo pone quien envía", texto(PorEnviar.elegir(direcciones(0), "a".repeat(500_000)))?.length == 500_000)
    espero("mil archivos también: el lote dice que son demasiados", cuantos(PorEnviar.elegir(direcciones(1000), null)) == 1000)
}

/** Un envío como lo cuenta Rust. `guardado`: con un archivo que llegó; si no, sin ninguno. */
private fun vista(sale: Boolean, fase: FaseTraspaso, fin: FinalTraspaso? = null, guardado: Boolean = false): VistaTraspaso {
    val cabeza = byteArrayOf(0, 0, 0, 7, if (sale) 1 else 0, 0, 1, fase.ordinal.toByte(), 0, (fin?.ordinal ?: 0).toByte(), 2)
    // Sus bytes, el tipo, las marcas, el resultado y un nombre vacío.
    val lista = if (guardado) byteArrayOf(1) + ByteArray(8) + byteArrayOf(5, 2, 0, 0, 0) else byteArrayOf(0)
    return VistaTraspaso.de(cabeza + ByteArray(40) + lista)!!
}

private fun alVolver() {
    fun de(vista: VistaTraspaso?, llegaron: Int = 0) = AlVolver.de(vista, llegaron)
    espero("sin nada, nada", de(null) == AlVolver.Nada)
    espero("la pregunta de la PC, siempre", de(vista(false, FaseTraspaso.Preguntando)) == AlVolver.Pregunta)
    espero("un enlace suyo sin cerrar, también", de(vista(false, FaseTraspaso.ALaVista)) == AlVolver.Pregunta)
    espero("aún mirándola no: ya avisará", de(vista(false, FaseTraspaso.Mirando)) == AlVolver.Nada)
    for (fase in listOf(FaseTraspaso.Pasando, FaseTraspaso.Guardando)) {
        espero("cómo va: $fase", de(vista(true, fase)) == AlVolver.ComoVa && de(vista(false, fase)) == AlVolver.ComoVa)
    }
    espero("esperando a la PC", de(vista(true, FaseTraspaso.Esperando)) == AlVolver.ComoVa)
    espero("cómo acabó lo enviado", de(vista(true, FaseTraspaso.Fin, FinalTraspaso.Contesto)) == AlVolver.ComoVa)
    espero("y lo recibido", de(vista(false, FaseTraspaso.Fin, FinalTraspaso.Listo)) == AlVolver.ComoVa)
    espero("lo que no se aceptó aquí no se cuenta", de(vista(false, FaseTraspaso.Fin, FinalTraspaso.Contesto)) == AlVolver.Nada)
    espero("lo que cancelé sin que llegara nada, tampoco", de(vista(true, FaseTraspaso.Fin, FinalTraspaso.CanceladoAqui)) == AlVolver.Nada)
    espero("ni al recibir", de(vista(false, FaseTraspaso.Fin, FinalTraspaso.CanceladoAqui), llegaron = 3) == AlVolver.Nada)
    espero("si llegó algo, sí", de(vista(true, FaseTraspaso.Fin, FinalTraspaso.CanceladoAqui, guardado = true)) == AlVolver.ComoVa)
    espero("o si llegó antes de «Enviar el resto»", de(vista(true, FaseTraspaso.Fin, FinalTraspaso.CanceladoAqui), llegaron = 3) == AlVolver.ComoVa)
}

private fun elTurno() {
    val fotos = PorEnviar.Archivos(direcciones(3))
    val miradas = PorEnviar.Mirados(Armado.NoSeLeyo(emptyList()))
    fun espera(que: PorEnviar, vista: VistaTraspaso?, llevando: Boolean = false, detras: Boolean = false, conHoja: Boolean = false) =
        PorEnviar.espera(que, vista, llevando, detras, conHoja)
    espero("sin nada delante, ya", !espera(fotos, null))
    espero("también sobre la hoja que hubiera", !espera(fotos, null, conHoja = true))
    for (fase in listOf(FaseTraspaso.Mirando, FaseTraspaso.Preguntando, FaseTraspaso.ALaVista)) {
        espero("lo de la PC va antes: $fase", espera(fotos, vista(false, fase)))
    }
    val recibe = vista(false, FaseTraspaso.Pasando)
    espero("al aceptarlo, lo compartido antes sigue esperando", espera(fotos, recibe, llevando = true, detras = true, conHoja = true))
    val llego = vista(false, FaseTraspaso.Fin, FinalTraspaso.Listo)
    espero("hasta que se ve cómo acabó", espera(fotos, llego, detras = true, conHoja = true))
    espero("aunque su hoja se cerrara antes", espera(fotos, llego, detras = true))
    espero("y hasta que su hilo vuelve", espera(fotos, null, llevando = true, detras = true))
    espero("entonces, ya", !espera(fotos, null, detras = true))
    espero("lo compartido con uno en marcha no espera: se dice", !espera(fotos, recibe, llevando = true))
    espero("la foto recién tomada no se pierde", espera(PorEnviar.Foto, recibe, llevando = true))
    espero("ni lo que ya se había mirado", espera(miradas, recibe, llevando = true))
    espero("ni lo leído de un código", espera(PorEnviar.Texto("9786123045678", leido = Leido(ClaseCodigo.Barras)), recibe, llevando = true))
    espero("ni lo que se dice de él", espera(PorEnviar.Dicho(AvisoTraspaso.Codigo.SinTexto), recibe, llevando = true))
    espero("un texto compartido, como los archivos", !espera(PorEnviar.Texto("Hola"), recibe, llevando = true))
    espero("sin nada en marcha, lo leído sale ya", !espera(PorEnviar.Texto("Hola", leido = Leido(ClaseCodigo.Qr)), null))
}

fun main() {
    compartido()
    alVolver()
    elTurno()
    println("bien")
}
