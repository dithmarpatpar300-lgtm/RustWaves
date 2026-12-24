package pe.rustwaves

/** Una app que suena en la PC y si se manda aquí. */
data class AppPc(val id: Int, val elegida: Boolean, val nombre: String)

/** Si la PC manda solo algunas apps, y las que suenan allí. */
data class ListaPc(val porApp: Boolean, val apps: List<AppPc>) {
    val elegidas: List<AppPc> get() = apps.filter { it.elegida }

    /** Lo que dice la pastilla: qué se escucha. */
    fun resumen(): String = when {
        !porApp -> tx("Todo", "All")
        elegidas.isEmpty() -> tx("Nada", "Nothing")
        elegidas.size == 1 -> elegidas[0].nombre
        else -> "${elegidas.size} apps"
    }

    companion object {
        /** El texto de [Nativo.apps]; vacío es que la PC no sabe. */
        fun de(texto: String): ListaPc? {
            if (texto.isEmpty()) return null
            val lineas = texto.split('\n')
            val apps = lineas.drop(1).mapNotNull { linea ->
                val partes = linea.split('\t')
                val id = partes[0].toIntOrNull()
                if (partes.size == 3 && id != null) AppPc(id, partes[1] == "1", partes[2]) else null
            }
            return ListaPc(lineas[0] == "1", apps)
        }
    }
}
