package pe.rustwaves

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** La identidad de este celular, cifrada con una clave que no sale de Android. */
class Boveda(context: Context) {
    /** `pc`, «huella dirección»; `direcciones`, eso y las demás, como las entiende Rust. */
    class Guardado(val identidad: ByteArray, val pc: String, val direcciones: String)

    private val datos = context.getSharedPreferences("pc", Context.MODE_PRIVATE)

    fun guardar(identidad: ByteArray, direcciones: String) {
        val cifra = Cipher.getInstance(FORMA)
        cifra.init(Cipher.ENCRYPT_MODE, clave())
        val todo = cifra.iv + cifra.doFinal(identidad)
        datos.edit()
            .putString("identidad", Base64.encodeToString(todo, Base64.NO_WRAP))
            .poner(direcciones)
            .apply()
    }

    fun recordar(direcciones: String) {
        datos.edit().poner(direcciones).apply()
    }

    /**
     * La primera línea va en «pc», como la guardaba una versión anterior, que
     * así la sigue leyendo; las demás, aparte.
     */
    private fun SharedPreferences.Editor.poner(direcciones: String) =
        putString("pc", direcciones.substringBefore('\n'))
            .putString("otras", direcciones.substringAfter('\n', ""))

    /**
     * Si esta PC puede manejar la música de aquí ([Obediencia]). Va junto a su
     * huella porque el permiso es para ella: se va con [borrar] y al emparejar.
     */
    var musica: Boolean
        get() = datos.getBoolean("musica", false)
        set(valor) = datos.edit().putBoolean("musica", valor).apply()

    /** «Recibir de tu PC». Se cambia con [Enlace.recibir], que también se lo dice a Rust. Como [musica], es de esta PC. */
    var recibir: Boolean
        get() = datos.getBoolean("recibir", true)
        set(valor) = datos.edit().putBoolean("recibir", valor).apply()

    /** Ya se guardó algo de esta PC: la primera vez se dice. */
    var yaRecibio: Boolean
        get() = datos.getBoolean("yaRecibio", false)
        set(valor) = datos.edit().putBoolean("yaRecibio", valor).apply()

    /** Olvida la PC y la identidad: la próxima vez hay que leer el código. */
    fun borrar() {
        datos.edit().clear().apply()
    }

    /**
     * La PC guardada, sin abrir la identidad: hacerlo espera a otro proceso, y
     * esto se pregunta en el hilo de la pantalla. Si ya no se puede abrir lo
     * descubre [Enlace.conectar], y queda en [Enlace.sinLlave].
     */
    val pc: String?
        get() = datos.getString("pc", null)?.takeIf { datos.contains("identidad") }

    /** `null` si no hay nada o ya no se puede abrir (hay que emparejar). */
    fun leer(): Guardado? {
        val texto = datos.getString("identidad", null) ?: return null
        val pc = datos.getString("pc", null) ?: return null
        return runCatching {
            val todo = Base64.decode(texto, Base64.NO_WRAP)
            val cifra = Cipher.getInstance(FORMA)
            cifra.init(Cipher.DECRYPT_MODE, clave(), GCMParameterSpec(128, todo, 0, IV))
            val otras = datos.getString("otras", "").orEmpty()
            Guardado(cifra.doFinal(todo, IV, todo.size - IV), pc, if (otras.isEmpty()) pc else "$pc\n$otras")
        }.getOrNull()
    }

    private fun clave(): SecretKey {
        val almacen = KeyStore.getInstance(ALMACEN).apply { load(null) }
        (almacen.getKey(ALIAS, null) as SecretKey?)?.let { return it }
        val generador = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ALMACEN)
        generador.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generador.generateKey()
    }

    private companion object {
        const val ALMACEN = "AndroidKeyStore"
        const val ALIAS = "rustwaves"
        const val FORMA = "AES/GCM/NoPadding"
        const val IV = 12
    }
}
