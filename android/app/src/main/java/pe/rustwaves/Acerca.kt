package pe.rustwaves

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView
import java.util.Locale

/**
 * «Acerca de RustWaves»: quién lo hizo, qué versión es y, dentro, las
 * actualizaciones. Es la misma página desde la ayuda y desde Ajustes.
 */
class Acerca(private val context: Context, private val repintar: () -> Unit) {
    /** Lo que va de la descarga, mientras está a la vista. */
    private var avance: TextView? = null

    /** Se tocó «Actualizar» con el sonido en marcha: falta decir que se cortará. */
    private var corta = false
    private val propia = context.packageManager.getPackageInfo(context.packageName, 0).versionName!!

    /** Al entrar en la página. */
    fun entrar() {
        corta = false
        // Si Android se calló al confirmar, no se queda esperando.
        if (Actualizar.paso == "instalando") Actualizar.soltar(context)
        // Se sabe de una nueva pero no cuál es: se busca.
        if (Actualizar.nueva.isNotEmpty() && Actualizar.oferta == null && !Actualizar.buscando) Actualizar.buscar(context)
    }

    fun clave(): Any = listOf(
        Actualizar.buscando,
        Actualizar.aviso,
        Actualizar.oferta?.version,
        Actualizar.oferta?.omitida,
        Actualizar.sola,
        Actualizar.ultima,
        Enlace.estado == Nativo.CONECTADO,
        Enlace.versionPc,
        pcVieja(),
        Actualizar.paso,
        Enlace.enMarcha,
        corta,
        context.packageManager.canRequestPackageInstalls(),
        Ajustes.ingles,
    )

    /** Lo bajado cambia en su sitio: rehacer la página perdería los toques. */
    fun avanzar() {
        val cuanto = avance ?: return
        val ocupa = Actualizar.oferta?.ocupa ?: return
        cuanto.text = "${enMegas(Actualizar.bajado)} " + tx("de", "of") + " ${enMegas(ocupa)} MB"
    }

    fun contenido(): Contenido {
        avance = null
        if (!Enlace.enMarcha) corta = false
        val conectado = Enlace.estado == Nativo.CONECTADO
        val suya = if (conectado) Enlace.versionPc else ""
        val dePc = if (!pcVieja()) null else tx(
            "Actualiza la PC para usar lo nuevo. El micrófono sigue funcionando.",
            "Update the PC to use what is new. The microphone keeps working.",
        )
        val filas = listOf(
            novedad(),
            context.filaLlave(
                tx("Buscar una vez al día", "Check once a day"),
                tx("Última búsqueda: ", "Last check: ") + Actualizar.cuandoFue(),
                Actualizar.sola,
            ) { Actualizar.automatica(context, it) },
            context.fila(tx("Este celular", "This phone"), valor = propia),
            context.fila(
                tx("Tu PC", "Your PC"),
                dePc,
                valor = if (conectado) suya.ifEmpty { "—" } else tx("Sin conexión", "Not connected"),
            ),
        )
        return Contenido(titulo(), listOf(context.bloque(listOf(marca(), autor())), context.bloque(filas)))
    }

    /** Si la PC es anterior a este celular. Una 0.4.0 o más vieja nunca dice su versión. */
    private fun pcVieja(): Boolean {
        if (Enlace.estado != Nativo.CONECTADO) return false
        val suya = Enlace.versionPc
        return if (suya.isEmpty()) Enlace.mirarPc() and Nativo.PC_DICHO != 0L else anterior(suya, propia)
    }

    // --- Quién lo hizo. ---

    private fun marca() = centrado(16, 12).apply {
        val signo = context.icono(R.drawable.ic_hilo, 56)
        addView(signo)
        renglon(context.texto(20f, grueso = true).apply { text = "RustWaves" }, 7)
        renglon(context.nota(context.codigo(propia, antes = tx("Versión", "Version") + " "), tamano = 13f))
        renglon(
            context.nota(
                tx("Gratis y de código abierto · Licencia MIT", "Free and open source · MIT License"),
                tamano = 13f,
            ),
        )
    }

    private fun autor() = centrado(16, 4).apply {
        renglon(context.nota(tx("Desarrollado por", "Developed by"), tamano = 13f))
        renglon(context.texto(17f, grueso = true).apply { text = "Dithmar Pat Par" }, 7)
        // Si no cabe, baja tras una barra y no a mitad de un nombre.
        renglon(context.enlaceWeb(WEB.removePrefix("https://").replace("/", "/\u200B"), WEB))
    }

    private fun centrado(arriba: Int, abajo: Int) = context.columna().apply {
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(0, context.dp(arriba), 0, context.dp(abajo))
    }

    private fun LinearLayout.renglon(texto: TextView, arriba: Int = 5) {
        texto.gravity = Gravity.CENTER
        addView(texto, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            if (childCount > 0) topMargin = context.dp(arriba)
        })
    }

    // --- Las actualizaciones. ---

    private fun novedad(): View {
        val caja = context.columna().apply { setPadding(0, context.dp(16), 0, context.dp(16)) }
        val oferta = Actualizar.oferta
        when {
            oferta != null && Actualizar.paso in listOf("bajando", "bajada", "instalando") -> enMarcha(caja, oferta)
            Actualizar.paso == "no_llego" -> noSePudo(
                caja,
                tx("La descarga no llegó bien. Sigue la $propia, sin cambios.", "The download did not arrive well. $propia stays, unchanged."),
            )
            Actualizar.paso == "no_instalo" -> noSePudo(
                caja,
                tx(
                    "Sigue la $propia, sin cambios. Si Android la bloqueó, reintenta y elige «Más detalles» → «Instalar de todas formas».",
                    "$propia stays, unchanged. If Android blocked it, try again and choose “More details” → “Install anyway”.",
                ),
            )
            Actualizar.buscando -> {
                cabeza(
                    caja,
                    R.drawable.ic_lupa,
                    tx("Buscando…", "Checking…"),
                    tx("Se lee un archivo de GitHub. No se manda nada tuyo.", "One file is read from GitHub. Nothing of yours is sent."),
                )
                boton(caja, tx("Cancelar", "Cancel")) {
                    Actualizar.cancelar()
                    repintar()
                }
            }
            Actualizar.aviso == "sin_red" -> {
                cabeza(caja, R.drawable.ic_alerta, tx("No se pudo buscar", "Could not check"), color = OJO)
                buscar(caja)
            }
            Actualizar.aviso == "no_valida" -> {
                cabeza(caja, R.drawable.ic_alerta, tx("No se pudo comprobar", "Could not verify"), color = OJO)
                buscar(caja)
            }
            Actualizar.aviso == "pagina" -> {
                cabeza(
                    caja,
                    R.drawable.ic_web,
                    tx("Hay una versión nueva", "There is a new version"),
                    tx("Ábrela en la página.", "Open it on the page."),
                )
                boton(caja, tx("Abrir la página", "Open the page"), Tono.BLANCO) { context.abrirWeb(PAGINA) }
            }
            oferta != null -> ofrecer(caja, oferta)
            Actualizar.aviso == "al_dia" -> {
                val titulo = tx("Tienes la última versión", "You have the latest version")
                cabeza(caja, R.drawable.ic_bien, titulo, "RustWaves $propia", 0xFF3DDC84.toInt())
                buscar(caja)
            }
            else -> {
                cabeza(caja, R.drawable.ic_lupa, tx("Tienes la $propia", "You have $propia"))
                buscar(caja)
            }
        }
        return caja
    }

    private fun buscar(caja: LinearLayout) = boton(caja, tx("Buscar actualizaciones", "Check for updates")) {
        Actualizar.buscar(context)
        repintar()
    }

    private fun ofrecer(caja: LinearLayout, oferta: Actualizar.Oferta) {
        val permiso = context.packageManager.canRequestPackageInstalls()
        // Actualizar cierra la app: con el sonido en marcha, primero se dice.
        if (corta) return seCortara(caja)
        if (Actualizar.paso == "permiso" && !permiso) return pedirPermiso(caja)
        val titulo = tx("Hay una versión nueva: ", "There is a new version: ") + oferta.version
        // Sin la app entre los archivos publicados, solo queda la página.
        if (oferta.ocupa == 0L) {
            cabeza(caja, R.drawable.ic_web, titulo, tx("Tienes la $propia", "You have $propia"))
            boton(caja, tx("Abrir la página", "Open the page"), Tono.BLANCO) { context.abrirWeb(PAGINA) }
            return
        }
        cabeza(
            caja,
            R.drawable.ic_bajar,
            titulo,
            tx("Tienes la $propia", "You have $propia") + " · ${enMegas(oferta.ocupa)} MB · " +
                tx("comprobada con nuestra firma", "verified with our signature"),
        )
        if (oferta.notas.isNotEmpty()) {
            val lista = context.columna()
            for (linea in oferta.notas) {
                val punto = LinearLayout(context).apply {
                    addView(context.texto(13f).apply { text = "•" }, LinearLayout.LayoutParams(context.dp(14), WRAP_CONTENT))
                    addView(
                        context.nota(linea, 0xFFFFFFFF.toInt(), 13f),
                        LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f),
                    )
                }
                lista.addView(punto, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(2) })
            }
            lista.setPadding(context.dp(if (context.letraGrande) 10 else 38), 0, 0, 0)
            poner(caja, lista)
        }
        boton(caja, tx("Actualizar", "Update"), Tono.BLANCO) {
            if (Enlace.enMarcha) corta = true else Actualizar.actualizar(context)
            repintar()
        }
        if (!oferta.omitida) {
            boton(caja, tx("Omitir esta versión", "Skip this version"), Tono.PLANO) {
                Actualizar.omitir(context)
                repintar()
            }
        }
        boton(caja, tx("Mejor desde la página", "Use the page instead"), Tono.PLANO) { context.abrirWeb(PAGINA) }
    }

    private fun seCortara(caja: LinearLayout) {
        cabeza(
            caja,
            R.drawable.ic_mic,
            tx("Se cortará el sonido", "The sound will stop"),
            if (Enlace.enviando) {
                tx("Apaga el micrófono y deja de enviar el sonido para actualizar.", "Turn off the microphone and stop sending the sound to update.")
            } else {
                tx("Apaga el micrófono y deja de escuchar la PC para actualizar.", "Turn off the microphone and stop listening to the PC to update.")
            },
            AMARILLO,
        )
        boton(caja, tx("Apagar y actualizar", "Turn off and update"), Tono.BLANCO) {
            corta = false
            Microfono.silenciar(context)
            Parlante.callar(context)
            Envio.apagar(context)
            Actualizar.actualizar(context)
            repintar()
        }
        boton(caja, tx("Después", "Later"), Tono.PLANO) {
            corta = false
            repintar()
        }
    }

    private fun pedirPermiso(caja: LinearLayout) {
        cabeza(
            caja,
            R.drawable.ic_alerta,
            tx("Falta un permiso", "A permission is missing"),
            tx(
                "Android pide permitir que RustWaves instale su propia actualización. Puedes quitarlo cuando quieras.",
                "Android asks you to allow RustWaves to install its own update. You can remove it whenever you like.",
            ),
            OJO,
        )
        boton(caja, tx("Abrir el permiso", "Open the permission"), Tono.BLANCO) {
            val suyo = Uri.parse("package:" + context.packageName)
            try {
                context.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, suyo))
            } catch (_: ActivityNotFoundException) {
                context.abrirWeb(PAGINA)
            }
        }
        boton(caja, tx("Mejor desde la página", "Use the page instead"), Tono.PLANO) { context.abrirWeb(PAGINA) }
    }

    private fun enMarcha(caja: LinearLayout, oferta: Actualizar.Oferta) {
        if (Actualizar.paso != "bajando") {
            cabeza(
                caja,
                R.drawable.ic_bajar,
                tx("Lista para instalar", "Ready to install"),
                tx("Android te pedirá confirmar.", "Android will ask you to confirm."),
            )
            // Si el diálogo de Android no llegó a verse, hay que poder salir.
            boton(caja, tx("Reintentar", "Try again")) {
                Actualizar.soltar(context)
                repintar()
            }
            return
        }
        avance = cabeza(caja, R.drawable.ic_bajar, tx("Descargando la ${oferta.version}", "Downloading ${oferta.version}"), " ")
        poner(caja, BarraHilos(context, oferta.ocupa), context.dp(48))
        avanzar()
        boton(caja, tx("Cancelar", "Cancel")) {
            Actualizar.soltar(context)
            repintar()
        }
    }

    private fun noSePudo(caja: LinearLayout, que: String) {
        cabeza(caja, R.drawable.ic_alerta, tx("No se pudo actualizar", "Could not update"), que, OJO)
        boton(caja, tx("Reintentar", "Try again"), Tono.BLANCO) {
            val noLlego = Actualizar.paso == "no_llego"
            Actualizar.soltar(context)
            // Si no llegó, puede que ya haya otra; con sonido, primero se apaga.
            if (noLlego) {
                Actualizar.buscar(context)
            } else if (!Enlace.enMarcha) {
                Actualizar.actualizar(context)
            }
            repintar()
        }
        boton(caja, tx("Abrir la página", "Open the page"), Tono.PLANO) {
            Actualizar.soltar(context)
            context.abrirWeb(PAGINA)
        }
    }

    /** Qué pasa, con su icono; devuelve la nota. */
    private fun cabeza(caja: LinearLayout, icono: Int, titulo: String, nota: String? = null, color: Int = 0xFFCFCFCF.toInt()): TextView? {
        val dicha = nota?.let { context.nota(it) }
        val textos = context.columna().apply {
            addView(context.texto(15f, grueso = true).apply { text = titulo }, MATCH_PARENT, WRAP_CONTENT)
            if (dicha != null) {
                addView(dicha, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(2) })
            }
        }
        val fila = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(context.icono(icono, 26, color))
            addView(textos, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(12) })
        }
        poner(caja, fila)
        return dicha
    }

    private fun boton(caja: LinearLayout, dicho: String, tono: Tono = Tono.SUAVE, accion: () -> Unit) =
        poner(caja, context.boton(dicho, tono, accion))

    private fun poner(caja: LinearLayout, vista: View, alto: Int = WRAP_CONTENT) {
        caja.addView(vista, LinearLayout.LayoutParams(MATCH_PARENT, alto).apply {
            if (caja.childCount > 0) topMargin = context.dp(12)
        })
    }

    private fun enMegas(bytes: Long): String =
        String.format(if (Ajustes.ingles) Locale.US else Locale.forLanguageTag("es-ES"), "%.1f", bytes / 1e6)

    /** Si la versión `a` es anterior a `b`, número a número. */
    private fun anterior(a: String, b: String): Boolean {
        val suyos = a.split('.').map { it.toIntOrNull() ?: 0 }
        val propios = b.split('.').map { it.toIntOrNull() ?: 0 }
        for (i in 0 until 3) {
            val x = suyos.getOrElse(i) { 0 }
            val y = propios.getOrElse(i) { 0 }
            if (x != y) return x < y
        }
        return false
    }

    companion object {
        private const val WEB = "https://github.com/dithmarpatpar300-lgtm/RustWaves"
        private const val PAGINA = "$WEB/releases"

        fun titulo() = tx("Acerca de RustWaves", "About RustWaves")
    }
}
