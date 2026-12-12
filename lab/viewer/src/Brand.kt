import java.awt.BasicStroke
import java.awt.Color
import java.awt.Graphics2D
import java.awt.RenderingHints
import java.awt.geom.Path2D
import java.awt.image.BufferedImage
import java.nio.file.Path
import kotlin.io.path.*
import kotlin.math.*
import kotlinx.serialization.json.*
import org.lwjgl.glfw.GLFW.glfwSetWindowIcon
import org.lwjgl.glfw.GLFWImage
import org.lwjgl.system.MemoryStack

/** Gerono's lemniscate. Derivatives give smooth cubic segments at every scale. */
object Brand {
    val name = Json.parseToJsonElement(Path.of("lab/viewer/brand.json").readText()).jsonObject.str("name")
    val cream = Color(0xF1F0EB)
    private val line = Path2D.Double()
    private const val segments = 32
    private val commands = StringBuilder()
    init {
        val angle = -PI/6
        val dt = 2*PI/segments
        fun point(t: Double, tangent: Double = 0.0): Pair<Double,Double> {
            val x = 37 * (cos(t) - tangent * sin(t))
            val y = 18.5 * (sin(2*t) + tangent * 2*cos(2*t))
            return Pair(48 + x*cos(angle) - y*sin(angle),48 + x*sin(angle) + y*cos(angle))
        }
        fun coords(p: Pair<Double,Double>) = "%.4f %.4f".format(java.util.Locale.ROOT,p.first,p.second)
        val start = point(0.0)
        line.moveTo(start.first,start.second)
        commands.append("M ${coords(start)}")
        for (i in 0 until segments) {
            val a = point(i*dt,dt/3)
            val b = point((i+1)*dt,-dt/3)
            val c = point((i+1)*dt)
            line.curveTo(a.first,a.second,b.first,b.second,c.first,c.second)
            commands.append(" C ${coords(a)} ${coords(b)} ${coords(c)}")
        }
        line.closePath()
    }
    fun svg() = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96">
  <title>Gerono ∞</title>
  <path d="$commands Z" fill="none" stroke="#f1f0eb" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"""
    fun paint(g: Graphics2D, x: Int, y: Int, size: Int) {
        val ctx = g.create() as Graphics2D
        try {
            ctx.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON)
            ctx.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL,RenderingHints.VALUE_STROKE_PURE)
            ctx.translate(x,y)
            ctx.scale(size / 96.0,size / 96.0)
            ctx.color = cream
            ctx.stroke = BasicStroke(when { size < 24 -> 7.5f; size < 48 -> 5.5f; else -> 4.2f },
                BasicStroke.CAP_ROUND,BasicStroke.JOIN_ROUND)
            ctx.draw(line)
        } finally { ctx.dispose() }
    }
    fun icon(size: Int, tile: Boolean): BufferedImage {
        val image = BufferedImage(size,size,BufferedImage.TYPE_INT_ARGB)
        val g = image.createGraphics()
        try {
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON)
            if (tile) {
                g.color = Color(0x202126)
                g.fillRoundRect(0,0,size,size,size*2/5,size*2/5)
            }
            paint(g,0,0,size)
        } finally { g.dispose() }
        return image
    }
    fun setIcon(window: Long) {
        MemoryStack.stackPush().use { stack ->
            val sizes = listOf(16,24,32,48,64)
            val icons = GLFWImage.malloc(sizes.size,stack)
            for ((i,size) in sizes.withIndex()) {
                val image = icon(size,true)
                val data = stack.malloc(4*size*size)
                for (y in 0 until size) for (x in 0 until size) {
                    val pixel = image.getRGB(x,y)
                    data.put((pixel shr 16).toByte()).put((pixel shr 8).toByte())
                    data.put(pixel.toByte()).put((pixel ushr 24).toByte())
                }
                icons[i].set(size,size,data.flip())
            }
            glfwSetWindowIcon(window,icons)
        }
    }
}
