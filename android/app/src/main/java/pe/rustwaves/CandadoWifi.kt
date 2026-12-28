package pe.rustwaves

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build

/**
 * Que el wifi no ahorre energía mientras pasa sonido. El de baja latencia solo actúa
 * con la app delante y la pantalla encendida; hasta Android 13 hace falta otro para
 * el resto, y desde el 14 son el mismo.
 */
class CandadoWifi(context: Context, nombre: String) {
    @Suppress("DEPRECATION")
    private val candados = listOfNotNull(
        WifiManager.WIFI_MODE_FULL_LOW_LATENCY,
        if (Build.VERSION.SDK_INT < 34) WifiManager.WIFI_MODE_FULL_HIGH_PERF else null,
    ).map { context.getSystemService(WifiManager::class.java).createWifiLock(it, "rustwaves:$nombre").apply { acquire() } }

    fun soltar() = candados.forEach { it.release() }
}
