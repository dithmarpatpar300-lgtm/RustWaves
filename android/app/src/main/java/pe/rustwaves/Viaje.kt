package pe.rustwaves

import android.animation.ValueAnimator
import android.graphics.Bitmap
import android.graphics.Outline
import android.graphics.Rect
import android.view.View
import android.view.ViewOutlineProvider
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.ImageView

/**
 * La carátula, del disco a su sitio en «Tu PC» o de vuelta: pasa de redonda a
 * cuadrada por encima de todo. Mientras tanto no se ven ni la vista de donde sale
 * ni la de donde llega.
 */
class Viaje(
    private val raiz: FrameLayout,
    imagen: Bitmap,
    sale: Pair<View, Rect>,
    llega: Pair<View, Rect>,
    abre: Boolean,
    private val alAcabar: () -> Unit,
) {
    private val puntas = listOf(sale.first, llega.first)
    private val de = sale.second
    private val a = llega.second

    /** El radio de las esquinas, con la imagen a su tamaño mayor. */
    private var radio = 0f
    private val lado = maxOf(de.width(), a.width())
    private val vista = ImageView(raiz.context).apply {
        setImageBitmap(imagen)
        scaleType = ImageView.ScaleType.CENTER_CROP
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        outlineProvider = object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) = outline.setRoundRect(0, 0, lado, lado, radio)
        }
        clipToOutline = true
        pivotX = 0f
        pivotY = 0f
    }
    private val paso = ValueAnimator.ofFloat(0f, 1f)

    init {
        for (punta in puntas) punta.visibility = View.INVISIBLE
        raiz.addView(vista, lado, lado)
        val esquina = raiz.context.dp(12f)
        val redonda = lado / 2f
        fun entre(desde: Float, hasta: Float, t: Float) = desde + (hasta - desde) * t
        paso.apply {
            duration = if (abre) 300 else 220
            interpolator = PathInterpolator(0.2f, 0.8f, 0.2f, 1f)
            addUpdateListener {
                val t = it.animatedValue as Float
                vista.translationX = entre(de.left.toFloat(), a.left.toFloat(), t)
                vista.translationY = entre(de.top.toFloat(), a.top.toFloat(), t)
                vista.scaleX = entre(de.width().toFloat(), a.width().toFloat(), t) / lado
                vista.scaleY = vista.scaleX
                radio = if (abre) entre(redonda, esquina, t) else entre(esquina, redonda, t)
                vista.invalidateOutline()
                if (it.animatedFraction >= 1f) acabar()
            }
            start()
        }
    }

    /** Ya: se ve cada una en su sitio. */
    fun acabar() {
        if (vista.parent == null) return
        paso.cancel()
        raiz.removeView(vista)
        for (punta in puntas) punta.visibility = View.VISIBLE
        alAcabar()
    }
}
