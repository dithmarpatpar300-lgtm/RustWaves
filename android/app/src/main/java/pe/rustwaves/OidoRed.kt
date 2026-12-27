package pe.rustwaves

import android.content.Context
import android.net.ConnectivityManager
import android.net.InetAddresses
import android.net.LinkAddress
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.PowerManager
import android.os.SystemClock
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface
import java.nio.ByteBuffer

/** Qué le pasa al wifi por el que se llegaba a la PC. */
enum class Red { BIEN, SIN_WIFI, OTRA }

/**
 * El wifi de este celular, sin preguntar nada a la persona: ni cómo se llama ni
 * dónde está. Lo cuenta Android desde un hilo suyo, y al registrarse dice los que
 * ya hay. `alVolver`: llegó uno después.
 */
class OidoRed(context: Context, private val alVolver: () -> Unit) : ConnectivityManager.NetworkCallback() {
    private val redes = context.getSystemService(ConnectivityManager::class.java)
    private val pantalla = context.getSystemService(PowerManager::class.java)
    private val desde = SystemClock.elapsedRealtime()

    /** Cada wifi abierto y las direcciones de este celular en él; vacío hasta que lo diga. */
    private val wifis = mutableMapOf<Network, List<LinkAddress>>()

    /** La última que se supo, en dBm. Perdido el wifi se queda: es la de justo antes. */
    private var fuerza = NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED

    init {
        redes.registerNetworkCallback(NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build(), this)
    }

    fun parar() = redes.unregisterNetworkCallback(this)

    /** Si no hay ninguno, Android no avisa: se sabe porque ya tuvo tiempo de decirlo. */
    private val asentado get() = SystemClock.elapsedRealtime() - desde >= ASIENTO

    override fun onAvailable(network: Network) {
        synchronized(this) { wifis.putIfAbsent(network, emptyList()) }
        if (asentado) alVolver()
    }

    @Synchronized
    override fun onCapabilitiesChanged(network: Network, networkCapabilities: NetworkCapabilities) {
        fuerza = networkCapabilities.signalStrength
    }

    @Synchronized
    override fun onLinkPropertiesChanged(network: Network, linkProperties: LinkProperties) {
        wifis[network] = linkProperties.linkAddresses.filter { it.address is Inet4Address }
    }

    @Synchronized
    override fun onLost(network: Network) {
        wifis.remove(network)
    }

    /** El wifi llega débil. Con la pantalla apagada Android deja de medirlo: no se sabe. */
    val debil: Boolean
        @Synchronized get() = fuerza != NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED && fuerza < DEBIL && pantalla.isInteractive

    /** Si esa dirección está en la red de alguno de los wifis. */
    @Synchronized
    fun cabe(ip: String) = wifis.values.any { cabe(it, ip) }

    private fun cabe(suyas: List<LinkAddress>, ip: String): Boolean {
        if (!InetAddresses.isNumericAddress(ip)) return false
        val otra = InetAddresses.parseNumericAddress(ip) as? Inet4Address ?: return false
        return suyas.any { it.prefixLength > 0 && (numero(it.address) xor numero(otra)) ushr (32 - it.prefixLength) == 0 }
    }

    private fun numero(ip: InetAddress) = ByteBuffer.wrap(ip.address).int

    /** Cómo está para quien llegaba por wifi a esa dirección. */
    @Synchronized
    fun como(ip: String) = when {
        wifis.isEmpty() -> if (asentado && !comparte()) Red.SIN_WIFI else Red.BIEN
        // Uno que aún no dice sus direcciones puede ser el bueno.
        wifis.values.any { it.isEmpty() || cabe(it, ip) } -> Red.BIEN
        else -> Red.OTRA
    }

    /** Este celular da su propia red (zona wifi, cable): la PC puede estar en ella. Android no la cuenta como wifi. */
    private fun comparte(): Boolean {
        val activa = redes.activeNetwork
        val datos = redes.getNetworkCapabilities(activa)?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
        // Las operadoras también dan direcciones privadas.
        val deDatos = if (datos) redes.getLinkProperties(activa)?.interfaceName else null
        return runCatching {
            NetworkInterface.getNetworkInterfaces().asSequence().any { red ->
                red.name != deDatos && red.isUp && !red.isLoopback && !red.isPointToPoint && red.supportsMulticast() &&
                    red.inetAddresses.asSequence().any { it is Inet4Address && it.isSiteLocalAddress }
            }
        }.getOrDefault(false)
    }

    private companion object {
        const val ASIENTO = 500L

        /** En dBm. */
        const val DEBIL = -75
    }
}
