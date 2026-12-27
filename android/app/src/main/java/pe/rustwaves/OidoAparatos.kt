package pe.rustwaves

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock

/**
 * Las baterías de lo que está unido a este celular por Bluetooth: los que dicen
 * su carga primero, de menos a más. No busca aparatos: mira los emparejados que
 * están conectados. Preguntar puede tardar, así que todo pasa en un hilo suyo y
 * `al` se llama desde él. La dirección de un aparato no sale de aquí, y nada de
 * esto va a registros.
 */
@SuppressLint("MissingPermission")
class OidoAparatos(private val context: Context, private val al: (List<BateriaAqui>) -> Unit) {
    private val hilo = HandlerThread("aparatos").apply { start() }
    private val turno = Handler(hilo.looper)

    private class Aparato(val direccion: String, val clase: Int, val nombre: String, val carga: Int)

    /** Lo último que dijo un reloj, y las subidas desde que se le vio cargando. */
    private class Dicho(
        val direccion: String,
        val bateria: Bateria,
        val cuando: Long,
        val subidas: List<Pair<Long, Int>>,
    )

    // Lo de aquí abajo, solo en [hilo].
    private var conectados = emptyList<Aparato>()
    private val estuches = mutableMapOf<String, Bateria>()
    private var leido = 0L

    private val lectura = Runnable { leer() }

    /** Hace cuánto habló el reloj y lo que le falta cambian solos; lo demás se relee de vez en cuando. */
    private val vuelta = object : Runnable {
        override fun run() {
            if (SystemClock.elapsedRealtime() - leido >= RELEER) leer() else contar()
            turno.postDelayed(this, MINUTO)
        }
    }

    private val receptor = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // Lo puede mandar cualquier app, con cualquier cosa dentro.
            runCatching { atender(intent) }
        }
    }

    init {
        turno.post {
            dudar()
            leer()
        }
        turno.postDelayed(vuelta, MINUTO)
        val filtro = IntentFilter(BATERIA).apply {
            addAction(BluetoothDevice.ACTION_ACL_CONNECTED)
            addAction(BluetoothDevice.ACTION_ACL_DISCONNECTED)
            addAction(BluetoothAdapter.ACTION_STATE_CHANGED)
            addAction(SAMSUNG)
            addAction(RELOJ)
        }
        if (Build.VERSION.SDK_INT >= 33) {
            // Con el otro valor los del Bluetooth no llegan, y sin decir nada.
            context.registerReceiver(receptor, filtro, Context.RECEIVER_EXPORTED)
        } else {
            @SuppressLint("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(receptor, filtro)
        }
    }

    fun parar() {
        context.unregisterReceiver(receptor)
        hilo.quit()
    }

    /** Vuelve a preguntar ya; varias seguidas se juntan. */
    fun releer() {
        turno.removeCallbacks(lectura)
        turno.post(lectura)
    }

    private fun atender(intent: Intent) {
        when (intent.action) {
            RELOJ -> {
                val carga = intent.getIntExtra("batterylevel", -1)
                val cargando = intent.getIntExtra("chargingmode", 0) == 1
                val cuando = SystemClock.elapsedRealtime()
                if (carga in 0..100) turno.post { anotarReloj(Bateria(carga, cargando), cuando) }
            }
            SAMSUNG -> {
                val datos = intent.getByteArrayExtra("com.samsung.bluetooth.device.extra.META_DATA") ?: return
                @Suppress("DEPRECATION")
                val de = intent.getParcelableExtra<BluetoothDevice>(BluetoothDevice.EXTRA_DEVICE)?.address ?: return
                turno.post { anotarEstuche(de, datos) }
            }
            else -> {
                releer()
                // Recién conectado, a veces aún no dice su carga.
                turno.postDelayed(lectura, OTRA_VEZ)
            }
        }
    }

    // --- Lo que cuentan los aparatos. ---

    /** El único reloj conectado: con dos no se sabe cuál habló. */
    private fun reloj() = conectados.filter { it.clase == BateriaAqui.RELOJ }.singleOrNull()

    private fun anotarReloj(ahora: Bateria, cuando: Long) {
        // Puede hablar nada más conectarse, y después callar horas.
        if (reloj() == null) leer()
        val suyo = reloj() ?: return
        val antes = dicho?.takeIf { it.bateria.cargando && it.bateria.carga <= ahora.carga }
        val subidas = when {
            !ahora.cargando -> emptyList()
            antes == null -> listOf(cuando to ahora.carga)
            antes.bateria.carga == ahora.carga -> antes.subidas
            else -> antes.subidas + (cuando to ahora.carga)
        }
        dicho = Dicho(suyo.direccion, ahora, cuando, subidas)
        contar()
    }

    /** Sin nadie que lo oyera, el reloj pudo salir del cargador: queda su carga y se duda de lo demás. */
    private fun dudar() {
        val suyo = dicho ?: return
        if (SystemClock.elapsedRealtime() - suyo.cuando < RELEER) return
        dicho = Dicho(suyo.direccion, suyo.bateria.copy(cargando = false), suyo.cuando, emptyList())
    }

    private fun anotarEstuche(direccion: String, datos: ByteArray) {
        if (conectados.none { it.direccion == direccion }) leer()
        if (conectados.none { it.direccion == direccion }) return
        val suyo = Nativo.estucheDeSamsung(datos)
        if (suyo == -1) return
        val bateria = Bateria.de(suyo)
        if (bateria == null) estuches.remove(direccion) else estuches[direccion] = bateria
        contar()
    }

    // --- Preguntar a Android. ---

    private fun leer() {
        leido = SystemClock.elapsedRealtime()
        conectados = runCatching { mirar() }.getOrDefault(emptyList())
        // De lo que se desconectó no queda nada.
        estuches.keys.retainAll(conectados.map { it.direccion }.toSet())
        if (dicho?.direccion != reloj()?.direccion) dicho = null
        contar()
    }

    private fun mirar(): List<Aparato> {
        if (!conPermiso(context)) return emptyList()
        val adaptador = context.getSystemService(BluetoothManager::class.java)?.adapter
        if (adaptador?.isEnabled != true) return emptyList()
        return adaptador.bondedDevices.orEmpty().sortedBy { it.address }.mapNotNull { runCatching { mirar(it) }.getOrNull() }
    }

    /** `null`, no está conectado o no es de los que se cuentan. */
    private fun mirar(cual: BluetoothDevice): Aparato? {
        val clase = cual.bluetoothClass?.let(::claseDe) ?: return null
        if (oculto(cual, "isConnected") != true) return null
        val nombre = if (Build.VERSION.SDK_INT >= 30) cual.alias else cual.name
        return Aparato(cual.address, clase, nombre.orEmpty(), oculto(cual, "getBatteryLevel") as? Int ?: -1)
    }

    /** No están en la interfaz pública de Android: donde falten, `null`. */
    private fun oculto(cual: BluetoothDevice, metodo: String): Any? =
        runCatching { BluetoothDevice::class.java.getMethod(metodo).invoke(cual) }.getOrNull()

    /** Ni celulares, ni PC, ni carros: `null`. */
    private fun claseDe(suya: BluetoothClass) = when (suya.majorDeviceClass) {
        BluetoothClass.Device.Major.WEARABLE -> BateriaAqui.RELOJ
        BluetoothClass.Device.Major.PERIPHERAL -> periferico(suya.deviceClass)
        BluetoothClass.Device.Major.AUDIO_VIDEO -> when (suya.deviceClass) {
            BluetoothClass.Device.AUDIO_VIDEO_CAR_AUDIO, BluetoothClass.Device.AUDIO_VIDEO_HANDSFREE -> null
            BluetoothClass.Device.AUDIO_VIDEO_UNCATEGORIZED,
            BluetoothClass.Device.AUDIO_VIDEO_WEARABLE_HEADSET,
            BluetoothClass.Device.AUDIO_VIDEO_HEADPHONES,
            -> BateriaAqui.AUDIFONOS
            else -> BateriaAqui.OTRO
        }
        else -> null
    }

    /** Los números del Bluetooth: Android no les da nombre. */
    private fun periferico(clase: Int) = when {
        clase and 0x40 != 0 -> BateriaAqui.TECLADO
        clase and 0x80 != 0 -> BateriaAqui.MOUSE
        clase and 0x3C == 0x04 || clase and 0x3C == 0x08 -> BateriaAqui.MANDO
        clase and 0x3C == 0x1C -> BateriaAqui.LAPIZ
        else -> BateriaAqui.OTRO
    }

    // --- Contarlo. ---

    private fun contar() {
        val todas = conectados.map(::bateriaDe)
        al(todas.sortedWith(compareBy({ it.bateria == null }, { it.bateria?.carga })).take(CABEN))
    }

    private fun bateriaDe(cual: Aparato): BateriaAqui {
        val suyo = dicho?.takeIf { it.direccion == cual.direccion }
        if (suyo == null) {
            val bateria = if (cual.carga in 0..100) Bateria(cual.carga, false) else null
            return BateriaAqui(cual.clase, cual.nombre, bateria, estuche = estuches[cual.direccion])
        }
        val ahora = SystemClock.elapsedRealtime()
        val falta = if (suyo.bateria.cargando && suyo.bateria.carga < 100) {
            Nativo.faltaDeCarga(suyo.subidas.map { it.first }.toLongArray(), suyo.subidas.map { it.second }.toIntArray(), ahora)
        } else {
            0
        }
        val hace = ((ahora - suyo.cuando) / MINUTO).toInt()
        return BateriaAqui(cual.clase, cual.nombre, suyo.bateria, falta, estimada = falta > 0, hace = hace)
    }

    companion object {
        private const val BATERIA = "android.bluetooth.device.action.BATTERY_LEVEL_CHANGED"

        // Estos dos los manda Samsung y no están documentados: sin ellos, lo demás sigue igual.
        private const val SAMSUNG = "com.samsung.bluetooth.device.action.META_DATA_CHANGED"
        private const val RELOJ = "com.samsung.android.app.watchmanager.widget.getwearablebatterystatus.LEVEL"

        private const val MINUTO = 60_000L
        private const val RELEER = 5 * MINUTO
        private const val OTRA_VEZ = 3_000L

        /** Con la de este celular, las que admite la PC. */
        private const val CABEN = 4

        /** El reloj solo habla cuando su carga cambia: se recuerda mientras viva la app. */
        @Volatile private var dicho: Dicho? = null

        /** Antes de Android 12 no se pregunta. */
        fun conPermiso(context: Context) = Build.VERSION.SDK_INT < 31 ||
            context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED
    }
}
