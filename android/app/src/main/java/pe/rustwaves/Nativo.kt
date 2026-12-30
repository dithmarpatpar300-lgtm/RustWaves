package pe.rustwaves

import android.os.Build

/** La parte en Rust. Los fallos llegan como [RuntimeException]. */
object Nativo {
    init {
        System.loadLibrary("rustwaves")
        android(Build.VERSION.RELEASE.substringBefore('.').toIntOrNull() ?: 0)
    }

    const val SIN_CLIENTE = -1
    const val CONECTANDO = 0
    const val CONECTADO = 1
    const val SIN_PC = 2
    const val REEMPLAZADO = 3
    const val OLVIDADO = 4
    const val PC_CERRADA = 5
    const val PERDIDA = 6

    /** Lo que la PC hace con la voz (los 4 bits bajos de [pc]). */
    const val PC_SILENCIA = 1
    const val PC_PRUEBA = 2

    /** En [pc]: la voz suena en las aplicaciones, y la PC ya habló. */
    const val PC_APPS = 1L shl 8
    const val PC_DICHO = 1L shl 9

    /** Sabe limpiar la voz y acercarla. */
    const val PC_MEJORA = 1L shl 10

    const val MIC_APAGADO = 0
    const val MIC_ENCENDIDO = 1
    const val MIC_LLAMADA = 2

    /** De dónde entra la voz. */
    const val CELULAR = 0
    const val CABLE = 1
    const val BLUETOOTH = 2

    /**
     * Qué micrófono toca. `preferencia`: 0 automático, 1 celular, 2 cable, 3
     * Bluetooth. Bits 0-1 lo que hay que usar, 2 respaldo, 3 volver, 4 aviso
     * del Bluetooth, 5-6 lo caído. `pendiente`: el Bluetooth elegido no estaba
     * al empezar a hablar.
     */
    external fun elegirMicrofono(preferencia: Int, cable: Boolean, bluetooth: Boolean, caido: Int, pendiente: Boolean): Int

    /**
     * Si el micrófono pedido se dio por caído. `estado` es lo que devolvió la
     * mirada anterior (0 al abrir): bit 4, cayó. `ruta`, la clase por la que
     * entra la voz, o -1.
     */
    external fun vigilarMicrofono(
        estado: Int,
        pedido: Int,
        presente: Boolean,
        ruta: Int,
        silenciado: Boolean,
        llamada: Boolean,
        desdeMs: Long,
    ): Int

    /**
     * Qué hace el sonido de la PC si otra app se queda con el del celular: 0
     * suena, 1 espera, 2 para, 3 lo pide otra vez. `modo`, el de AudioManager;
     * `foco`: 0 propio, 1 prestado, 2 perdido. `venia`: había una llamada.
     */
    external fun enLlamada(modo: Int, foco: Int, venia: Boolean, desdeMs: Long): Int

    /** Nombre, peso, si es cursiva, y desde y hasta qué peso, en renglones; vacío, no sirve. */
    external fun leerFuente(datos: ByteArray): String

    external fun identidadNueva(): ByteArray

    /** Un intento de emparejar, para poder cancelarlo aun antes de que empiece. Hay que llamar siempre a [emparejar] con él. */
    external fun intento(): Long

    /** El número que se escribe en la PC, en los 16 bits de abajo, y encima los milisegundos que quedan; -1, no hay. */
    external fun intentoNumero(intento: Long): Long

    external fun intentoCancelar(intento: Long)

    /**
     * Devuelve «número huella dirección» y, si recuerda más, otras líneas con
     * las demás y el nombre. Espera a la PC y a que allí escriban el número. `anterior`: lo guardado, o
     * vacío; si es la misma PC, sus direcciones se conservan. `nombre`: el de este celular.
     * Si no entró, «0» y por qué, como lo lee [NoEntro.de]; 7 es que se canceló.
     */
    external fun emparejar(intento: Long, identidad: ByteArray, qr: String, anterior: String, nombre: String): String

    external fun reconectar(identidad: ByteArray, pc: String): Long

    /**
     * Lo que hay que guardar ahora de la PC: la dirección que sirvió va primero y
     * su nombre, si se sabe, al final.
     */
    external fun pcGuardada(id: Long): String

    external fun enviar(id: Long, pcm: ShortArray): Boolean

    external fun estado(id: Long): Int

    /**
     * Busca la PC ya: pregunta por su nombre y vuelve a probar sus direcciones.
     * Con la conexión sana no hace nada. Nunca enciende el micrófono.
     */
    external fun buscar(id: Long)

    /** Termina la búsqueda; los reintentos de siempre siguen. */
    external fun pararBusqueda(id: Long)

    /**
     * 0, nada que contar; 1, buscando por un toque; 2, el toque terminó sin
     * encontrarla, hasta que conecte o se busque otra vez. La búsqueda que
     * empieza sola no se cuenta.
     */
    external fun busqueda(id: Long): Int

    /** El nombre de la PC en la red; vacío si no se sabe. */
    external fun nombrePc(id: Long): String

    /**
     * Volvió la red: otra búsqueda como la que empieza sola, sin que cuente en
     * [busqueda]. Con la sesión abierta, sin nombre o con la de un toque en marcha
     * no hace nada.
     */
    external fun volvioLaRed(id: Long)

    /** Cuántos milisegundos hace que no se oye a la PC: al ver [PERDIDA] ya van unos segundos. */
    external fun callada(id: Long): Long

    /**
     * Lo que dijo la PC en esta conexión, en segundos: «encendida duró hace», cuánto
     * duró su última suspensión y hace cuánto despertó (`-1 -1`, no hubo). Vacío si
     * aún no lo dijo.
     */
    external fun dePc(id: Long): String

    /**
     * Por qué se había ido la PC. `antes` y `ahora`, como los da [pcGuardada];
     * `dePc`, lo de [dePc]; `corteMs`, hace cuánto empezó el corte (-1, no hubo);
     * `medido`, había conexión y se vio volver; `debil`, el wifi llegaba débil al
     * empezar; `volvioMs`, hace cuánto volvió. Bits 0 a 7: 0 nada, 1 preguntar otra
     * vez, 2 cambió de dirección, 3 dormía, 4 se reinició, 5 un corte, 6 un corte y
     * sigue en la misma dirección, 7 un corte con el wifi débil; 8 a 15, la unidad
     * del tiempo (0 segundos, 1 minutos, 2 horas); desde el 16, cuántos.
     */
    external fun motivo(
        antes: String,
        ahora: String,
        dePc: String,
        corteMs: Long,
        medido: Boolean,
        debil: Boolean,
        volvioMs: Long,
    ): Long

    /** Qué Android corre este celular, para el informe de la PC. */
    external fun android(version: Int)

    /** Cómo está el micrófono y cómo se llama este celular, para la PC. */
    external fun avisar(id: Long, mic: Int, nombre: String)

    /** Con qué micrófono se escucha; `nombre`, el del Bluetooth. */
    external fun avisarMicrofono(id: Long, clase: Int, respaldo: Boolean, nombre: String)

    /**
     * Las baterías para la PC, todas cada vez: la de este celular, que va siempre
     * la primera, y las de sus aparatos; caben 5. Por cada una, un nombre (el de este
     * celular no se usa) y ocho números: clase (0 este celular, 1 audífonos, 2 mouse,
     * 3 teclado, 4 mando, 5 lápiz, 6 reloj; otra, sin decir qué es), carga (-1 sin
     * dato), cargando (0 o 1), minutos que faltan (0 sin dato), si son una estimación
     * (0 o 1), carga del estuche (-1 sin dato), si está cargando (0 o 1) y hace cuántos
     * minutos se supo. Lo imposible es que no hay dato; si los largos no
     * cuadran, no hay ninguna.
     */
    external fun avisarBaterias(id: Long, numeros: IntArray, nombres: Array<String>)

    /**
     * Los minutos que le faltan al reloj para llenarse, de 5 en 5; 0, no se sabe. Las
     * lecturas, desde que se vio cargando (la primera es esa): cuándo, en
     * milisegundos y con el mismo reloj que `ahora`, y la carga.
     */
    external fun faltaDeCarga(tiempos: LongArray, cargas: IntArray, ahora: Long): Int

    /**
     * El estuche, en el aviso de Samsung: -1, no lo trae y todo sigue igual; -2, ya no
     * se sabe; si no, la carga en los bits 0 a 7 y, en el 8, si está cargando.
     */
    external fun estucheDeSamsung(datos: ByteArray): Int

    /**
     * La batería de la PC: -1 sin dato o sin conexión buena; si no, la carga en
     * los bits 0 a 7 y, en el 8, si está cargando.
     */
    external fun bateriaPc(id: Long): Int

    /**
     * El modo de la PC (bits 0 a 3), la señal (4 a 7, de 0 a 3), [PC_APPS],
     * [PC_DICHO], [PC_MEJORA] y, desde el 16, los ajustes de la voz. 0 si aún no dijo nada.
     */
    external fun pc(id: Long): Long

    /** Pide a la PC cambiar los `campos` de los ajustes de la voz. */
    external fun pedir(id: Long, campos: Int, voz: Long)

    /** Bits por segundo de la voz. */
    external fun calidad(id: Long, bits: Int)

    /** Pide oír la PC, o dejar de oírla. */
    external fun oir(id: Long, quiere: Boolean)

    /** Lo que la PC dice saber del parlante: -1 no ha dicho qué es, 0 no lo tiene, 1 sí. */
    external fun sabeParlante(id: Long): Int

    /** Si la PC manda su sonido: -1 no sabe hacerlo, 0 no, 1 sí. */
    external fun parlante(id: Long): Int

    /** Si la PC calla mientras se la oye: -1 no sabe hacerlo, 0 no, 1 sí. */
    external fun soloCelular(id: Long): Int

    /** Pide a la PC que calle mientras se la oye, o que no. */
    external fun callar(id: Long, quiere: Boolean)

    /**
     * Las apps que suenan en la PC: en la primera línea 1 o 0 (si manda solo
     * algunas) y luego `id`, 1 o 0 y nombre de cada una, con tabuladores. Vacío
     * si la PC no sabe.
     */
    external fun apps(id: Long): String

    /** Pide oír todo, o solo las apps de esos `ids`, separados por comas. */
    external fun elegir(id: Long, porApp: Boolean, ids: String)

    /** Unos 10 ms de la PC, en dos lados entrelazados; cuántas muestras puso. */
    external fun sonido(id: Long, pcm: ShortArray): Int

    /**
     * Las primeras `hasta` muestras de la voz, para dibujarla, en bytes (el de
     * más abajo primero): las alturas de graves, medios y agudos, de 0 a 255, y
     * los ritmos de cada uno, en sextos de vaivén por segundo.
     */
    external fun ondaVoz(pcm: ShortArray, hasta: Int): Long

    /** Lo mismo de lo de la PC, que viene en dos lados entrelazados. */
    external fun ondaPc(pcm: ShortArray, hasta: Int): Long

    /** 10 ms de lo que suena en el celular: 960 muestras de dos lados entrelazados. */
    external fun enviarMusica(id: Long, pcm: ShortArray): Boolean

    /**
     * Si se envía lo que suena, de qué (`fuente` vacía, de todo) y, con
     * `hayNegada`, qué app no deja copiar (`negada` vacía, no se sabe cuál).
     */
    external fun avisarEnvio(id: Long, enviando: Boolean, fuente: String, hayNegada: Boolean, negada: String)

    /** Si la PC sabe tocar lo del celular: -1 no ha dicho, 0 no, 1 sí. */
    external fun sabeRecibir(id: Long): Int

    /** Bit 0, la PC está sonando lo del celular; bit 1, pide parar. */
    external fun recibe(id: Long): Int

    /**
     * Qué hacer con el volumen: 0 nada, 1 anotarlo y silenciar, 2 devolverlo, 3
     * olvidar la nota, 4 contarlo con [teclaVolumen], 5 esperar a la primera
     * tecla sin tocarlo, 6 lo mismo en la salida de ahora, que heredó el
     * silencio de la anotada. `anotado`: el de antes de silenciar, -1 sin nota, -2 no
     * tocarlo más, -3 el silencio es de la persona. `teclas`, mueven la PC.
     * `suSilencio`: está en silencio y no lo puso el envío.
     */
    external fun volumenEnvio(
        anotado: Int,
        salidaAnotada: Int,
        actual: Int,
        salida: Int,
        quiero: Boolean,
        teclas: Boolean,
        suSilencio: Boolean,
    ): Int

    /**
     * Algo movió el volumen estando callado en `reposo` (1 y en silencio, o 0;
     * -1, en el silencio de la persona, sin saberlo). `antes` y `ahora`, los del
     * aviso, o -1. Bits 0 y 1: 0 nada, 1 callar y bajar lo que pase del reposo,
     * 2 volver a ponerlo, 3 anotar `antes`, que es el de la persona, y callar;
     * desde el 2 y con signo, los pasos para la PC.
     */
    external fun teclaVolumen(
        reposo: Int,
        actual: Int,
        antes: Int,
        ahora: Int,
        salida: Int,
        salidaCallada: Int,
        salidaMs: Long,
    ): Int

    /** Si la PC deja que el celular mueva su volumen: -1 no ha dicho, 0 no, 1 sí. */
    external fun sabeVolumen(id: Long): Int

    /** Sube o baja esos pasos lo que suena en la PC. */
    external fun moverVolumen(id: Long, pasos: Int)

    /**
     * Cada 250 ms, con lo copiado (`oido`: 0 nada, 1 solo ceros, 3 sonido).
     * `estado` es lo que devolvió la vez anterior (0 al empezar a enviar): bit 9,
     * el celular no debe callar; bit 10, no llega sonido; y al cambiar de fuente
     * se borran los bits 0 a 8, 10, 13 y 14. `callado`, el envío tiene el volumen
     * en 0; `todo`, se envía todo lo que suene.
     */
    external fun vigilarCaptura(estado: Int, oido: Int, hayMedios: Boolean, callado: Boolean, todo: Boolean): Int

    external fun cerrar(id: Long)

    /** De dónde se lee la versión publicada. */
    external fun direccionVersion(): String

    /** Si hay que buscar sin que nadie lo pida; `ahora`, en segundos. */
    external fun tocaBuscar(memoria: String, ahora: Long): Boolean

    /** «sola ultima nueva», con «-» si no hay nueva. */
    external fun resumenVersion(memoria: String): String

    /**
     * La memoria nueva, un salto de página y el aviso. `texto`, lo bajado;
     * `aMano`, si la persona lo pidió.
     */
    external fun buscado(memoria: String, texto: ByteArray?, ahora: Long, aMano: Boolean): String

    /** Igual, con el archivo guardado vuelto a comprobar; sin él, no hay aviso. */
    external fun recordado(memoria: String, texto: ByteArray): String

    external fun omitirVersion(memoria: String): String

    /** De dónde se baja la app de `version`; vacío si no es una versión. */
    external fun direccionApk(version: String): String

    /**
     * Si el archivo de `ruta` es exactamente la app que anuncia `texto`,
     * firmado, y más nueva que esta. Lo demás no se instala.
     */
    external fun comprobarApk(ruta: String, texto: ByteArray): Boolean

    external fun buscarSola(memoria: String, sola: Boolean): String

    /** La versión de la PC, o vacío si no la ha dicho. */
    external fun versionPc(id: Long): String

    // --- Controlar la PC. Lo imposible se ignora. ---

    /**
     * Qué se está mirando (`que`: 0 nada, 1 la barra, 2 la hoja), si se quiere
     * el baile y qué `programa` de la música se acaba de elegir: -1, el que ya
     * estaba; 0, el que diga la PC. Solo lo recuerda Rust, y vuelve a 0 al
     * cortarse la conexión o cuando la PC ya no lo trae entre sus fuentes.
     */
    external fun controlMirar(id: Long, que: Int, baile: Boolean, programa: Int)

    /** `orden`: 0 pausar, 1 seguir, 2 anterior, 3 siguiente. Va de una en una. */
    external fun controlMandar(id: Long, programa: Int, orden: Int)

    /**
     * Mueve la canción de ese programa a `ms`. Vale lo mismo que para una orden,
     * salvo que otro salto reemplaza al que va en camino. Mientras la PC no
     * contesta, y hasta que alcanza, `va` ya es el pedido; si no hizo caso, vuelve.
     */
    external fun controlSaltar(id: Long, programa: Int, ms: Long)

    /** La barra de un programa (`programa` 0, toda la PC), de 0 a 100. */
    external fun controlMover(id: Long, programa: Int, valor: Int)

    /**
     * Lo que se enseña, una línea por cosa y los campos separados por
     * tabuladores; vacío sin conexión. Sí es 1 y no es 0.
     *
     * La primera: sabe (-1 la PC no ha dicho, 0 no, 1 sí), por qué no (1 es
     * anterior a esto, -1 no se sabe), permiso (-1 sin saber, 0, 1), la última
     * orden (0 ninguna, 1 esperando, 2 hecha, 3 sin respuesta) y su número.
     * Después, las que haya:
     * - `medio` id suena pausa anterior siguiente salta carátula va dura
     *   programa título artista (de pausa a salta, si se permite; `va` y
     *   `dura` en ms, `dura` 0 si no se sabe; carátula 0, no tiene)
     * - `fuente` id suena programa título (cero o más, para elegir)
     * - `pc` valor mudo soloCelular
     * - `programa` id valor mudo enCelular nombre (cero o más)
     */
    external fun control(id: Long): String

    /** La carátula de ese `numero` (JPEG), o `null` si no ha llegado. */
    external fun controlCaratula(id: Long, numero: Int): ByteArray?

    /** Lo que baila en la PC, empaquetado como [ondaPc]; 0 si no llega. */
    external fun controlBaile(id: Long): Long

    // --- Que la PC controle la música de aquí. Lo imposible se ignora. ---

    /** Qué pide un encargo de [obedeceEsperar] (sus bits 0 a 7). */
    const val OBEDECE_PAUSAR = 1
    const val OBEDECE_SEGUIR = 2
    const val OBEDECE_ANTERIOR = 3
    const val OBEDECE_SIGUIENTE = 4
    const val OBEDECE_VOLUMEN = 5

    /**
     * Si la PC puede. Apagado en cada cliente nuevo; se conserva si la conexión se
     * corta y vuelve. Al quitarlo no queda nada en cola y se olvida lo contado: al
     * darlo, primero esto y después lo demás: [obedeceSuena], [obedeceCancion],
     * [obedeceVolumen] y [obedeceAparato].
     */
    external fun obedecePermiso(id: Long, puede: Boolean)

    /** Lo que suena (`que`: 0 nada, 1 en pausa, 2 sonando) y si las teclas le llegarían. */
    external fun obedeceSuena(id: Long, que: Int, botones: Boolean)

    /**
     * Qué app suena y qué canción, lo que se sepa; con `programa` vacío, nada. `dura`
     * (0, no se sabe) y `va`, por dónde va ahora, en milisegundos: desde ahí avanza
     * sola mientras [obedeceSuena] diga que suena.
     */
    external fun obedeceCancion(id: Long, programa: String, titulo: String, artista: String, dura: Long, va: Long)

    /** Cuántos pasos tiene el volumen de aquí, y si se pueden medir las ondas de lo que suena. */
    external fun obedeceAparato(id: Long, pasos: Int, ondas: Boolean)

    /** Si hay que medir las ondas de lo que suena: hay permiso, suena y la PC las está viendo. */
    external fun obedeceMide(id: Long): Boolean

    /**
     * Un trozo de lo que suena, como lo da Visualizer: 8 bits sin signo, a `milihercios`.
     * A la PC solo le llegan seis cifras.
     */
    external fun obedeceOnda(id: Long, onda: ByteArray, milihercios: Int)

    /** El volumen de la música, de 0 a 100; -1, ahora no se puede mover. */
    external fun obedeceVolumen(id: Long, valor: Int, mudo: Boolean)

    /**
     * Lo siguiente que cumplir. Bloquea su hilo medio segundo como mucho: nunca el
     * principal. 0, nada todavía; [SIN_CLIENTE], ya no hay cliente. Si no, bits 0 a
     * 7, qué ([OBEDECE_PAUSAR] y los que siguen); 8 a 15, el volumen, de 0 a 100; el
     * número entero es el `encargo` de [obedeceVale] y [obedeceResultado].
     */
    external fun obedeceEsperar(id: Long): Long

    /** Si todavía hay que cumplirlo: se pregunta justo antes de tocar nada. */
    external fun obedeceVale(id: Long, encargo: Long): Boolean

    /**
     * Qué pasó. Si a los 2 s nadie lo dijo, es que no hizo caso. En un volumen,
     * primero [obedeceVolumen] con el que quedó y después esto.
     */
    external fun obedeceResultado(id: Long, encargo: Long, hecho: Boolean)

    // --- Enviar y recibir archivos, textos y enlaces. Hay un solo envío a la vez en toda la app, y no es de ningún cliente:
    // sobrevive a la conexión. Un número de envío que ya no existe no hace nada. ---

    /** En [traspasoPresentar]: que conteste la persona. */
    const val TRASPASO_PREGUNTAR = -1

    /** Lo que devuelve [traspasoSiguiente] cuando no es un archivo. */
    const val TRASPASO_ESPERA = -1
    const val TRASPASO_FIN = -2

    /** Si se recibe de esa PC, que va como la da [pcGuardada]. Antes de abrir su cliente. Sin decirlo, sí. */
    external fun traspasoPermitir(pc: String, recibe: Boolean)

    /** 0, se puede enviar; si no, por qué: el número de [NoSalio], desde 1. */
    external fun traspasoPuede(id: Long): Int

    /** El número del envío, desde 1; si no salió, el porqué de [traspasoPuede] en negativo. */
    external fun traspasoOfrecer(nombres: Array<String>, tamanos: LongArray): Int

    /** Igual. Si todo el texto es un enlace y no es `privado`, va como enlace. Hasta 1000 letras. */
    external fun traspasoOfrecerTexto(texto: String, privado: Boolean): Int

    /** Los que se aceptan, por su índice; `null` lo rechaza. */
    external fun traspasoContestar(n: Int, aceptados: IntArray?)

    external fun traspasoCancelar(n: Int)

    /** Olvida lo que ya acabó, o el enlace o el texto que está a la vista. */
    external fun traspasoVisto(n: Int)

    /** El envío que hay, para [VistaTraspaso.de]; vacío, ninguno. No espera a nada: vale desde la pantalla. */
    external fun traspasoVer(): ByteArray

    /**
     * Bloquea su hilo hasta que [traspasoVer] enseñe otra cosa que cuando se devolvió `visto` (0, la primera vez). El avance
     * no cuenta. [SIN_CLIENTE], ese cliente ya se cerró. Nunca en el hilo principal.
     */
    external fun traspasoEsperar(id: Long, visto: Long): Long

    /** Qué es un archivo aquí, por su nombre ya limpio: el número de [TipoTraspaso]. */
    external fun traspasoTipo(nombre: String): Int

    /** Si un texto iría como enlace, y cómo se enseña: para [ContenidoTraspaso.de]. */
    external fun traspasoMirarTexto(texto: String): ByteArray

    /** La dirección que guarda un `.url`, para enviarla como texto; vacío si no la hay. */
    external fun traspasoDeUrl(contenido: ByteArray): String

    /**
     * Contesta a [FaseTraspaso.Mirando], antes de 5 s: [TRASPASO_PREGUNTAR] o el número de una [RespuestaTraspaso], con los
     * bytes que faltan en `dato`.
     */
    external fun traspasoPresentar(n: Int, no: Int, dato: Long)

    /**
     * Bloquea su hilo hasta que haya algo que hacer: en los 8 bits bajos, el índice del archivo que toca leer o escribir;
     * [TRASPASO_ESPERA], se vuelve a preguntar; [TRASPASO_FIN], ya nada. Cada archivo se da una vez.
     */
    external fun traspasoSiguiente(n: Int): Int

    /** Lee y envía. Bloquea su hilo. El descriptor (`detachFd`) pasa a ser de Rust, que lo cierra siempre. */
    external fun traspasoLeer(n: Int, i: Int, fd: Int): Boolean

    /** Lo mismo con algo que no está en el disco. */
    external fun traspasoLeerDeMemoria(n: Int, i: Int, bytes: ByteArray): Boolean

    /** No se pudo abrir para enviarlo. */
    external fun traspasoNoSeLeyo(n: Int, i: Int)

    /**
     * Escribe según llega y vuelve con el archivo cerrado. Bloquea su hilo. El descriptor pasa a ser de Rust. Devuelve el
     * número del [ResultadoTraspaso]: con otro que [ResultadoTraspaso.Guardado] hay que borrarlo.
     */
    external fun traspasoEscribir(n: Int, i: Int, fd: Int): Int

    /** Cómo quedó uno recibido, siempre: `Guardado`, solo con el archivo ya en su sitio. */
    external fun traspasoGuardado(n: Int, i: Int, como: Int)
}
