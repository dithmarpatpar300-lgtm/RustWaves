package pe.rustwaves

import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build

/** Los micrófonos que hay: se leen las entradas, no lo que suena por ellas. */
object Entradas {
    /** [Nativo.CELULAR], [Nativo.CABLE] o [Nativo.BLUETOOTH]; `null`, lo demás. */
    fun clase(d: AudioDeviceInfo): Int? = when {
        d.type == AudioDeviceInfo.TYPE_BUILTIN_MIC -> Nativo.CELULAR
        d.type == AudioDeviceInfo.TYPE_WIRED_HEADSET || d.type == AudioDeviceInfo.TYPE_USB_HEADSET ||
            d.type == AudioDeviceInfo.TYPE_USB_DEVICE -> Nativo.CABLE
        // Antes de Android 12 el Bluetooth solo se pide por el camino antiguo: no se ofrece.
        Build.VERSION.SDK_INT >= 31 && (
            d.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO || d.type == AudioDeviceInfo.TYPE_BLE_HEADSET
            ) -> Nativo.BLUETOOTH
        else -> null
    }

    /** La entrada de esa clase. Del celular, la de abajo: la de arriba casi no recoge. */
    fun buscar(audio: AudioManager, clase: Int): AudioDeviceInfo? {
        val hay = audio.getDevices(AudioManager.GET_DEVICES_INPUTS).filter { clase(it) == clase }
        return hay.firstOrNull { it.address == "bottom" } ?: hay.firstOrNull()
    }

    /** Lo que se dice cuando se cae el micrófono en uso. */
    fun caida(clase: Int) = if (clase == Nativo.BLUETOOTH) {
        tx("Se cayó el Bluetooth. Te oye el celular.", "Bluetooth dropped. The phone hears you.")
    } else {
        tx("Se desconectó el cable. Te oye el celular.", "Cable unplugged. The phone hears you.")
    }

    /** Cómo se le llama en la pantalla. */
    fun nombre(clase: Int, audio: AudioManager) = when (clase) {
        Nativo.CABLE -> tx("Micrófono con cable", "Wired mic")
        Nativo.BLUETOOTH -> nombreBluetooth(audio).ifEmpty { tx("Audífonos Bluetooth", "Bluetooth headset") }
        else -> tx("Celular", "Phone")
    }

    fun icono(clase: Int) = when (clase) {
        Nativo.CABLE -> R.drawable.ic_mic_cable
        Nativo.BLUETOOTH -> R.drawable.ic_bluetooth
        else -> R.drawable.ic_celular
    }

    /** El nombre que el celular da al Bluetooth; vacío si no da ninguno propio. */
    fun nombreBluetooth(audio: AudioManager): String {
        val nombre = buscar(audio, Nativo.BLUETOOTH)?.productName?.toString()?.trim().orEmpty()
        return if (nombre == Build.MODEL) "" else nombre
    }
}
