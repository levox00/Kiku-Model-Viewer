import java.awt.image.BufferedImage
import java.awt.image.DataBufferInt
import java.nio.ByteBuffer
import kotlin.math.*
import kotlinx.serialization.json.*
import org.lwjgl.opengl.GL33C.*
import org.umamo.format.png.PngCodec
import org.umamo.format.raster.RasterImage
import org.umamo.render.*
import org.umamo.render.device.*
import org.umamo.render.gl.GlRenderDevice
import org.umamo.render.puppet.PuppetRenderer

data class View(
    val zoom: Float = 1f, val x: Float = 0f, val y: Float = 0f, val rotation: Float = 0f,
    val mirror: Boolean = false, val grid: Boolean = true, val background: String = "#23252B"
) {
    fun edit(req: JsonObject): View {
        val base = if (req.bool("fit")) View() else this
        val color = if ("background" in req) req.str("background") else background
        require(Regex("#[0-9a-fA-F]{6}").matches(color)) { "Use #RRGGBB for background" }
        return View(req.number("zoom",base.zoom,0.1f..12f),req.number("x",base.x,-32768f..32768f),
            req.number("y",base.y,-32768f..32768f),req.number("rotation",base.rotation,-360f..360f),
            req.bool("mirror",base.mirror),req.bool("grid",grid),color.uppercase())
    }

    fun json() = buildJsonObject {
        put("zoom",zoom); put("x",x); put("y",y); put("rotation",rotation)
        put("mirror",mirror); put("grid",grid); put("background",background)
    }
    fun colors(matte: Float?): GridColors {
        val rgb = background.substring(1).chunked(2).map { matte ?: (it.toInt(16) / 255f) }
        fun line(i: Int, delta: Float): Float {
            val value = rgb[i]
            return if (!grid || matte != null) value else value + (if (value < 0.6f) delta else -delta)
        }
        return GridColors(rgb[0],rgb[1],rgb[2],line(0,.075f),line(1,.075f),line(2,.075f),
            line(0,.026f),line(1,.026f),line(2,.026f))
    }
}

// The display and camera have different aspect ratios. Keep independent targets and share
// the same loaded model, pose, physics and textures.
private class SceneTarget(private val device: GlRenderDevice): AutoCloseable {
    private var target: RenderTarget? = null
    private var texture = 0
    private var tw = 0
    private var th = 0

    fun render(renderer: PuppetRenderer, w: Int, h: Int): Int {
        if (tw != w || th != h) {
            close()
            target = device.createRenderTarget(RenderTargetSpec(w,h,TextureFormat.Rgba8,true))
            texture = glGetFramebufferAttachmentParameteri(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,
                GL_FRAMEBUFFER_ATTACHMENT_OBJECT_NAME)
            check(texture != 0 && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE)
            tw = w; th = h
        }
        renderer.render(checkNotNull(target),w,h)
        return texture
    }

    override fun close() {
        target?.let(device::destroyRenderTarget)
        target = null
        tw = 0; th = 0
    }
}

class Stage(val device: GlRenderDevice): AutoCloseable {
    private val vao = glGenVertexArrays()
    private val ui = glGenTextures()
    private val program = glCreateProgram()
    private val screen = SceneTarget(device)
    private val video = SceneTarget(device)
    private val previewScene = SceneTarget(device)
    private var previewFbo = 0
    private var previewTexture = 0
    private var previewWidth = 0
    private var previewHeight = 0
    private var videoFbo = 0
    private var videoTexture = 0
    private var screenWidth = 0
    private var screenHeight = 0
    var width = 0
        private set
    var height = 0
        private set
    val sidebar get() = screenWidth - width
    var view = View()

    init {
        fun shader(type: Int, source: String) {
            val obj = glCreateShader(type)
            glShaderSource(obj,source)
            glCompileShader(obj)
            check(glGetShaderi(obj, GL_COMPILE_STATUS) == GL_TRUE) { glGetShaderInfoLog(obj) }
            glAttachShader(program,obj)
            glDeleteShader(obj)
        }
        shader(GL_VERTEX_SHADER, """
            #version 330 core
            out vec2 tex;
            uniform mat2 transform;
            void main() {
                vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2) * 2.0 - 1.0;
                gl_Position = vec4(p, 0.0, 1.0);
                tex = 0.5 + 0.5 * (transform * p);
            }
        """.trimIndent())
        shader(GL_FRAGMENT_SHADER, """
            #version 330 core
            in vec2 tex;
            out vec4 color;
            uniform sampler2D src;
            uniform vec2 videoSize;
            uniform mat2 transform;
            vec3 rgb(vec2 pos) {
                vec2 p = (pos/videoSize - 0.5) * vec2(1.0,-1.0);
                return texture(src, 0.5 + transform * p).rgb;
            }
            void main() {
                if (videoSize.y == 0.0) {
                    color = vec4(texture(src,tex).rgb,1.0);
                    return;
                }
                // R8 framebuffer in memory order: top-down Y, then interleaved Cb Cr.
                // BT.601 limited range, chroma averaged across each 2x2 source block.
                vec2 p = gl_FragCoord.xy;
                vec3 weights = vec3(0.299,0.587,0.114);
                float value;
                if (p.y < videoSize.y) {
                    value = 16.0 + 219.0 * dot(rgb(p),weights);
                } else {
                    vec2 a = 2.0*floor(vec2(p.x*0.5,p.y-videoSize.y)) + 0.5;
                    vec3 c = (rgb(a)+rgb(a+vec2(1,0))+rgb(a+vec2(0,1))+rgb(a+vec2(1,1)))*0.25;
                    float y = dot(c,weights);
                    value = 128.0 + 112.0 * (mod(p.x,2.0) < 1.0 ? (c.b-y)/0.886 : (c.r-y)/0.701);
                }
                color = vec4(value/255.0,0,0,1);
            }
        """.trimIndent())
        glLinkProgram(program)
        check(glGetProgrami(program,GL_LINK_STATUS) == GL_TRUE) { glGetProgramInfoLog(program) }
        glBindTexture(GL_TEXTURE_2D,ui)
        glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_LINEAR)
        glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_LINEAR)
    }

    fun resize(w: Int,h: Int) {
        require(w in 1..8192 && h in 1..8192) { "Invalid framebuffer size" }
        screenWidth = w
        screenHeight = h
        width = (w - 340).coerceAtLeast(1)
        height = h
    }

    fun model(bundle: Bundle, matte: Float? = null) {
        render(bundle,screen,view,width,height,matte,0)
    }

    private fun render(bundle: Bundle, target: SceneTarget, view: View, width: Int, height: Int,
                       matte: Float?, output: Int) {
        val r = Math.toRadians(view.rotation.toDouble())
        val c = cos(r).toFloat()
        val s = sin(r).toFloat()
        val flip = if (view.mirror) -1f else 1f
        val w = ceil(abs(c)*width + abs(s)*height).toInt()
        val h = ceil(abs(c)*height + abs(s)*width).toInt()
        val renderer = bundle.renderer
        val fit = ViewportCamera.fit(bundle.bounds,width,height)
        val camera = fit.copy(zoom = fit.zoom * view.zoom)
        renderer.setCamera(camera.panByScreen((c*view.x + s*view.y)*flip,c*view.y - s*view.x))
        renderer.setGrid(view.colors(matte),96f / fit.zoom,4)
        val texture = target.render(renderer,w,h)
        draw(texture,0,width,floatArrayOf(flip*c*width/w,s*width/h,-flip*s*height/w,c*height/h),height,output)
    }

    private fun draw(src: Int, left: Int, w: Int, matrix: FloatArray, h: Int = height, output: Int = 0) {
        val nv12 = output != 0 && output == videoFbo
        glBindFramebuffer(GL_FRAMEBUFFER,output)
        glDrawBuffer(if (output == 0) GL_BACK else GL_COLOR_ATTACHMENT0)
        glViewport(left,0,w,if (nv12) h*3/2 else h)
        glDisable(GL_BLEND); glDisable(GL_SCISSOR_TEST); glDisable(GL_CULL_FACE); glDisable(GL_DEPTH_TEST)
        glColorMask(true,true,true,true)
        glBindVertexArray(vao)
        glUseProgram(program)
        glActiveTexture(GL_TEXTURE0)
        glBindTexture(GL_TEXTURE_2D,src)
        glUniform1i(glGetUniformLocation(program,"src"),0)
        glUniform2f(glGetUniformLocation(program,"videoSize"),w.toFloat(),if (nv12) h.toFloat() else 0f)
        glUniformMatrix2fv(glGetUniformLocation(program,"transform"),false,matrix)
        glDrawArrays(GL_TRIANGLES,0,3)
        glBindVertexArray(0)
        glUseProgram(0)
    }

    fun videoFrame(bundle: Bundle, bytes: ByteBuffer) {
        val w = VideoFormat.width
        val h = VideoFormat.height
        try {
            if (videoFbo == 0) {
                videoTexture = glGenTextures()
                glBindTexture(GL_TEXTURE_2D,videoTexture)
                glTexImage2D(GL_TEXTURE_2D,0,GL_R8,w,h*3/2,0,GL_RED,GL_UNSIGNED_BYTE,0L)
                videoFbo = glGenFramebuffers()
                glBindFramebuffer(GL_FRAMEBUFFER,videoFbo)
                glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,videoTexture,0)
                check(videoFbo != 0 && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE) {
                    "Camera framebuffer unavailable"
                }
            }
            val scale = ViewportCamera.fit(bundle.bounds,w,h).zoom /
                ViewportCamera.fit(bundle.bounds,width,height).zoom
            val frame = view.copy(grid=false,x=view.x*scale,y=view.y*scale)
            bundle.withoutHighlight { render(bundle,video,frame,w,h,null,videoFbo) }
            glReadBuffer(GL_COLOR_ATTACHMENT0)
            glReadPixels(0,0,w,h*3/2,GL_RED,GL_UNSIGNED_BYTE,bytes)
            check(glGetError() == GL_NO_ERROR) { "Camera render failed" }
        } finally { glBindFramebuffer(GL_FRAMEBUFFER,0) }
    }

    fun releaseVideo() {
        video.close()
        if (videoFbo != 0) glDeleteFramebuffers(videoFbo)
        if (videoTexture != 0) glDeleteTextures(videoTexture)
        videoFbo = 0; videoTexture = 0
    }

    fun panel(image: BufferedImage?) {
        if (image != null) {
            glActiveTexture(GL_TEXTURE0)
            glBindTexture(GL_TEXTURE_2D,ui)
            glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA8,image.width,image.height,0,GL_BGRA,GL_UNSIGNED_BYTE,
                (image.raster.dataBuffer as DataBufferInt).data)
        }
        draw(ui,width,sidebar,floatArrayOf(1f,0f,0f,-1f))
    }

    private fun pixels(w: Int, height: Int = this.height, output: Int = 0): ByteArray {
        glBindFramebuffer(GL_READ_FRAMEBUFFER,output)
        glReadBuffer(if (output == 0) GL_BACK else GL_COLOR_ATTACHMENT0)
        val stride = w*4
        val buf = org.lwjgl.system.MemoryUtil.memAlloc(stride*height)
        try {
            glReadPixels(0,0,w,height,GL_RGBA,GL_UNSIGNED_BYTE,buf)
            val bytes = ByteArray(stride*height)
            for (row in 0 until height) buf.get((height-row-1)*stride,bytes,row*stride,stride)
            return bytes
        } finally { org.lwjgl.system.MemoryUtil.memFree(buf) }
    }

    private fun png(w: Int, h: Int, transparent: Boolean, read: (Float?) -> ByteArray): ByteArray {
        val rgba = if (!transparent) read(null) else {
            // Recover straight alpha from identical poses on black and white. Non-normal blend
            // modes can depend on the backdrop and are only an approximation on transparency.
            val black = read(0f)
            val white = read(1f)
            for (i in black.indices step 4) {
                var sum = 0
                for (j in i..i+2) sum += (white[j].toInt() and 255) - (black[j].toInt() and 255)
                val a = (255 - (sum+1)/3).coerceIn(0,255)
                if (a > 0) for (j in i..i+2) {
                    black[j] = (((black[j].toInt() and 255)*255+a/2)/a).coerceAtMost(255).toByte()
                }
                black[i+3] = a.toByte()
            }
            black
        }
        return PngCodec.write(RasterImage(w,h,rgba))
    }

    fun capture(bundle: Bundle, transparent: Boolean = false, window: Boolean = false): ByteArray {
        require(!window || !transparent) { "Choose either a window capture or transparency" }
        val w = if (window) screenWidth else width
        return png(w,height,transparent) { matte ->
            model(bundle,matte)
            if (window) panel(null)
            pixels(w)
        }
    }

    // Independent preview for Studio. Never resize the desktop window or read its panel.
    fun preview(bundle: Bundle, w: Int, h: Int, transparent: Boolean): ByteArray {
        try {
            if (previewFbo == 0) {
                previewFbo = glGenFramebuffers()
                previewTexture = glGenTextures()
            }
            if (previewWidth != w || previewHeight != h) {
                glBindTexture(GL_TEXTURE_2D,previewTexture)
                glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA8,w,h,0,GL_RGBA,GL_UNSIGNED_BYTE,0L)
                glBindFramebuffer(GL_FRAMEBUFFER,previewFbo)
                glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,previewTexture,0)
                check(previewFbo != 0 && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE)
                previewWidth = w; previewHeight = h
            }
            val scale = ViewportCamera.fit(bundle.bounds,w,h).zoom /
                ViewportCamera.fit(bundle.bounds,width,height).zoom
            val frame = view.copy(grid=false,x=view.x*scale,y=view.y*scale)
            return png(w,h,transparent) { matte ->
                bundle.withoutHighlight { render(bundle,previewScene,frame,w,h,matte,previewFbo) }
                pixels(w,h,previewFbo)
            }
        } finally { glBindFramebuffer(GL_FRAMEBUFFER,0) }
    }

    override fun close() {
        previewScene.close()
        if (previewFbo != 0) glDeleteFramebuffers(previewFbo)
        if (previewTexture != 0) glDeleteTextures(previewTexture)
        releaseVideo()
        screen.close()
        glDeleteTextures(ui)
        glDeleteVertexArrays(vao)
        glDeleteProgram(program)
    }
}
