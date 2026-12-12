import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardOpenOption.*
import java.util.Base64
import kotlin.math.*
import kotlinx.serialization.json.*
import org.lwjgl.glfw.Callbacks.glfwFreeCallbacks
import org.lwjgl.glfw.GLFW.*
import org.lwjgl.opengl.GL
import org.umamo.render.gl.GlRenderDevice

private val fields = mapOf(
    "status" to "", "open" to "path", "inspect" to "section offset limit filter",
    "view" to "x y zoom rotation fit mirror background grid", "layers" to "hidden selected",
    "capture" to "window transparent", "pose" to "values reset", "track" to "values",
    "motion" to "name loop", "expression" to "active weight name", "hotkey" to "name",
    "playback" to "playing speed time idle physics", "reset" to "", "stop" to "",
    "replay" to "frames hashes", "camera" to "enabled", "close" to "",
    "frame" to "width height transparent", "window" to "visible"
)

private class Viewer(
    val window: Long, val api: LocalApi, val stage: Stage, initial: Path, val roots: List<Path>,
    val session: String, val observer: Boolean, val service: Boolean
) : AutoCloseable {
    private var bundle = Bundle(initial,stage.device)
    private var fps = 0f
    private var camera: ObsCamera? = null
    private var cameraError: String? = null
    private var cameraDirty = false
    private var cachedFrame: JsonObject? = null
    private var dirty = true
        set(value) {
            field = value
            if (value) {
                cameraDirty = true
                cachedFrame = null
            }
        }
    private var banner: String? = null
    private val controls = Controls(::local)
    private var mouseX = 0.0
    private var mouseY = 0.0
    private var pan = false
    private var slider = false
    private var gaze = false

    private fun title() {
        val indicator = if (camera == null) "" else " [CAM]"
        glfwSetWindowTitle(window,"${Brand.name}$indicator   ·   ${bundle.name}   /   Dev · $session")
    }

    private fun stopCamera(error: String? = null) {
        cameraError = error
        val current = camera
        camera = null
        current?.close()
        stage.releaseVideo()
        title()
        dirty = true
    }

    private fun startCamera() {
        if (camera != null) return
        try {
            val output = ObsCamera.open()
            camera = output
            output.update(true) { stage.videoFrame(bundle,it) }
            cameraError = null
            title()
        } catch (e: Exception) {
            stopCamera(e.message ?: "Camera unavailable")
            throw e
        }
    }

    private fun visible() = glfwGetWindowAttrib(window,GLFW_VISIBLE) == GLFW_TRUE &&
        glfwGetWindowAttrib(window,GLFW_ICONIFIED) == GLFW_FALSE

    private fun setWindow(show: Boolean) {
        require(service) { "Window control requires a service session" }
        if (show) {
            if (glfwGetWindowAttrib(window,GLFW_ICONIFIED) == GLFW_TRUE) glfwRestoreWindow(window)
            if (!visible()) {
                resize()
                paint(true)
                glfwShowWindow(window)
            }
            if (!observer) glfwFocusWindow(window)
        } else glfwHideWindow(window)
        dirty = true
    }

    private fun state() = buildJsonObject {
        put("app",Brand.name); put("version",1); put("developmentOnly",true)
        put("session",session); put("observer",observer)
        put("modelId",bundle.id); put("name",bundle.name); put("path",bundle.path.toString())
        put("pid",ProcessHandle.current().pid()); put("port",api.port)
        put("service",service); put("visible",visible())
        put("width",stage.width); put("height",stage.height); put("fps",fps)
        put("drawables",bundle.model.drawables.size); put("parameters",bundle.model.parameters.size)
        put("playback",bundle.playback.status()); put("values",valuesJson(bundle.values))
        put("view",stage.view.json()); put("layers",bundle.layerState())
        put("camera",cameraStatus(camera,cameraError))
        put("warnings",bundle.info.getValue("warnings"))
    }
    private fun panel() {
        val note = if (observer) "API only  ·  $session" else banner
        stage.panel(controls.draw(stage.sidebar,stage.height,state(),bundle.info,bundle.parameters,note))
    }
    private fun paint(updatePanel: Boolean) {
        stage.model(bundle)
        if (updatePanel) panel() else stage.panel(null)
        glfwSwapBuffers(window)
        dirty = false
    }
    private fun capture(req: JsonObject): JsonObject {
        val windowImage = req.bool("window")
        val transparent = req.bool("transparent")
        if (windowImage) panel()
        val png = stage.capture(bundle,transparent,windowImage)
        dirty = true
        return buildJsonObject {
            put("modelId",bundle.id); put("sha256",digestHex(png))
            put("width",stage.width + if (windowImage) stage.sidebar else 0); put("height",stage.height)
            put("view",stage.view.json()); put("values",valuesJson(bundle.values))
            put("transparent",transparent); put("window",windowImage)
            put("png",Base64.getEncoder().encodeToString(png))
        }
    }

    private fun frame(req: JsonObject): JsonObject {
        val w = req.integer("width",512,64..1280)
        val h = req.integer("height",512,64..1280)
        val transparent = req.bool("transparent")
        cachedFrame?.let {
            if (it.getValue("width").jsonPrimitive.int == w && it.getValue("height").jsonPrimitive.int == h &&
                it.bool("transparent") == transparent) return it
        }
        val png = stage.preview(bundle,w,h,transparent)
        return buildJsonObject {
            put("modelId",bundle.id); put("width",w); put("height",h); put("transparent",transparent)
            put("png",Base64.getEncoder().encodeToString(png))
        }.also { cachedFrame = it }
    }

    private fun replay(req: JsonObject): JsonObject {
        val frames = req.getValue("frames").jsonArray
        val hashes = req.bool("hashes")
        require(frames.size in 1..120) { "Expected 1..120 frames" }
        // Validate and solve every frame before touching the visible pose. A replay starts at
        // defaults and integrates in explicit time steps, independent of the host refresh rate.
        val next = bundle.newPlayback()
        val physics = bundle.playback.status().bool("physics")
        if (physics) next.command(buildJsonObject { put("op","playback"); put("physics",true) })
        val poses = frames.map { row ->
            val frame = row.jsonObject
            frame.only("values","dt")
            val patch = frame.getValue("values").jsonObject
            if (patch.isNotEmpty()) next.command(buildJsonObject { put("op","pose"); put("values",patch) })
            next.step(frame.number("dt",0f,0f..1f)).toMap()
        }
        val prior = bundle.values
        val results = try {
            buildJsonArray {
                for ((i,pose) in poses.withIndex()) {
                    bundle.apply(pose)
                    addJsonObject {
                        put("index",i)
                        put("values",valuesJson(pose))
                        if (hashes) put("sha256",digestHex(stage.capture(bundle))) else stage.model(bundle)
                    }
                }
            }
        } catch (e: Exception) {
            bundle.apply(prior)
            throw e
        }
        bundle.playback = next
        dirty = true
        return buildJsonObject {
            put("modelId",bundle.id); put("frames",results); put("physics",physics)
            put("width",stage.width); put("height",stage.height); put("view",stage.view.json())
        }
    }

    private fun execute(req: JsonObject): JsonObject {
        val op = req.str("op")
        val allowed = fields[op] ?: throw IllegalArgumentException("Unknown viewer action: $op")
        req.only("op","modelId",*allowed.split(" ").filter { it.isNotEmpty() }.toTypedArray())
        if ("modelId" in req) require(req.str("modelId") == bundle.id) { "Model changed. Inspect the active model." }
        when (op) {
            "status" -> return state()
            "inspect" -> return bundle.inspect(req)
            "capture" -> return capture(req)
            "frame" -> return frame(req)
            "window" -> {
                require("visible" in req) { "Specify visible for the optional window" }
                setWindow(req.bool("visible"))
            }
            "replay" -> return replay(req)
            "camera" -> {
                require("enabled" in req) { "Specify enabled for the virtual camera" }
                if (req.bool("enabled")) {
                    require("modelId" in req) { "Confirm the current modelId to start the camera" }
                    startCamera()
                } else stopCamera()
            }
            "close" -> {
                stopCamera()
                glfwSetWindowShouldClose(window,true)
            }
            "open" -> {
                val path = authorizedModel(req.str("path"),roots)
                val replacement = Bundle(path,stage.device)
                val view = stage.view
                try {
                    stage.view = View()
                    stage.model(replacement)
                } catch (e: Exception) {
                    stage.view = view
                    replacement.close()
                    throw e
                }
                stopCamera()
                bundle.close()
                bundle = replacement
                title()
            }
            "layers" -> bundle.layers(req)
            "view" -> stage.view = stage.view.edit(req)
            else -> {
                bundle.playback.command(req)
                bundle.apply(bundle.playback.step(0f))
            }
        }
        dirty = true
        banner = null
        return state()
    }
    private fun local(req: JsonObject) {
        try {
            if (req.str("op") == "save") {
                val png = stage.capture(bundle)
                val dir = Files.createDirectories(Path.of("lab","viewer","captures"))
                val filename = "viewer-${System.currentTimeMillis()}.png"
                Files.write(dir.resolve(filename),png,CREATE_NEW)
                banner = "Saved  ·  $filename"
            } else execute(req)
        } catch (e: Exception) {
            banner = e.message ?: "Action unavailable"
        }
        dirty = true
    }
    private fun play() {
        val p = bundle.playback.status()
        val first = bundle.info["motions"]?.jsonArray?.firstOrNull()
        local(buildJsonObject {
            if (p.bool("idle") || p["motion"]!!.jsonPrimitive.content.isNotEmpty()) {
                put("op","playback"); put("playing",!p.bool("playing"))
            } else if (first != null) {
                put("op","motion"); put("name",first); put("loop",true)
            } else {
                put("op","playback"); put("idle",true)
            }
        })
    }

    private fun point() {
        val x = (mouseX/stage.width*2-1).coerceIn(-1.0,1.0)
        val y = (1-mouseY/stage.height*2).coerceIn(-1.0,1.0)
        val values = buildJsonObject {
            for (p in bundle.model.parameters) {
                val direction = when(p.id.raw) {
                    "ParamAngleX", "ParamEyeBallX" -> if (stage.view.mirror) -x else x
                    "ParamAngleY", "ParamEyeBallY" -> y
                    else -> continue
                }
                val span = if (direction > 0) p.max-p.default else p.default-p.min
                put(p.id.raw,(p.default+span*direction.toFloat()).coerceIn(p.min,p.max))
            }
        }
        if (values.isNotEmpty()) local(buildJsonObject { put("op","pose"); put("values",values) })
    }

    private fun resize() {
        val w = IntArray(1); val h = IntArray(1)
        glfwGetFramebufferSize(window,w,h)
        if (w[0] > 340 && h[0] > 0) stage.resize(w[0],h[0])
        dirty = true
    }
    private fun bindControls() {
        glfwSetWindowFocusCallback(window) { _,focused ->
            if (!focused) {
                slider = false; pan = false; gaze = false
                controls.pointer(-1,-1,false)
                dirty = true
            }
        }
        glfwSetKeyCallback(window) { _,key,_,action,_ ->
            if (action == GLFW_PRESS) when (key) {
                GLFW_KEY_SPACE -> play()
                GLFW_KEY_F -> local(buildJsonObject { put("op","view"); put("fit",true) })
                GLFW_KEY_M -> local(buildJsonObject { put("op","view"); put("mirror",!stage.view.mirror) })
                GLFW_KEY_R -> local(buildJsonObject { put("op","reset") })
                GLFW_KEY_S -> local(buildJsonObject { put("op","save") })
            }
        }
        glfwSetCursorPosCallback(window) { _,x,y ->
            val dx = (x-mouseX).toFloat(); val dy = (y-mouseY).toFloat()
            val panelHover = x >= stage.width || mouseX >= stage.width
            mouseX = x; mouseY = y
            if (pan) {
                val v = stage.view
                stage.view = v.copy(x=(v.x+dx).coerceIn(-32768f,32768f),y=(v.y+dy).coerceIn(-32768f,32768f))
                dirty = true
            } else if (gaze) point()
            else if (slider || panelHover) {
                controls.pointer(x.toInt()-stage.width,y.toInt(),slider)
                dirty = true
            }
        }
        glfwSetMouseButtonCallback(window) { _,button,action,_ ->
            if (button == GLFW_MOUSE_BUTTON_LEFT) {
                pan = action == GLFW_PRESS && mouseX < stage.width
                slider = action == GLFW_PRESS && !pan
                controls.pointer(mouseX.toInt()-stage.width,mouseY.toInt(),slider)
            } else if (button == GLFW_MOUSE_BUTTON_RIGHT) {
                gaze = action == GLFW_PRESS && mouseX < stage.width
                if (gaze) point()
            }
            dirty = true
        }
        glfwSetScrollCallback(window) { _,_,d ->
            if (mouseX >= stage.width) controls.scroll(d)
            else {
                val v = stage.view
                val z = (v.zoom * 1.12.pow(d)).toFloat().coerceIn(.1f,12f)
                fun anchor(mouse: Double, size: Int, offset: Float): Float {
                    val distance = mouse.toFloat() - size*0.5f
                    return (distance-(distance-offset)*z/v.zoom).coerceIn(-32768f,32768f)
                }
                stage.view = v.copy(zoom=z,x=anchor(mouseX,stage.width,v.x),y=anchor(mouseY,stage.height,v.y))
            }
            dirty = true
        }
    }

    init {
        title()
        resize()
        glfwSetFramebufferSizeCallback(window) { _,_,_ -> resize() }
        glfwSetWindowRefreshCallback(window) { dirty = true }
        if (service) glfwSetWindowCloseCallback(window) {
            glfwSetWindowShouldClose(window,false)
            setWindow(false)
        }
        if (!observer) bindControls()
        if (!service) {
            paint(true)
            glfwShowWindow(window)
        }
        dirty = true
    }

    fun run() {
        var last = glfwGetTime()
        var lastPanel = last
        var sample = last
        var drawn = 0
        while (!glfwWindowShouldClose(window)) {
            val now = glfwGetTime()
            val dt = (now-last).toFloat().coerceIn(0f,.1f)
            last = now
            val animate = (service || camera != null || visible()) && bundle.playback.running
            if (animate) {
                bundle.apply(bundle.playback.step(dt))
                cachedFrame = null
            }
            api.drain(::execute)
            val active = visible()
            camera?.let { output ->
                try {
                    output.update(cameraDirty || animate) { stage.videoFrame(bundle,it) }
                    cameraDirty = false
                } catch (e: Exception) {
                    stopCamera(e.message ?: "Camera output stopped")
                }
            }
            if (active && (dirty || animate)) {
                val refresh = dirty || now-lastPanel > .065
                paint(refresh)
                if (refresh) lastPanel = now
                drawn++
            }
            if (now - sample >= 1.0) {
                val value = (drawn / (now-sample)).toFloat()
                if (fps.roundToInt() != value.roundToInt() && !animate && fps > 2f) dirty = true
                fps = value; sample = now; drawn = 0
            }
            val refresh = if ((active || service) && bundle.playback.running) {
                1.0/(if (active) 60 else 30) - (glfwGetTime()-now)
            } else .25
            val remaining = min(refresh,camera?.waitSeconds() ?: .25)
            if (remaining > .0005) glfwWaitEventsTimeout(remaining) else glfwPollEvents()
        }
    }
    override fun close() {
        try { stopCamera() } finally { bundle.close() }
    }
}

fun main(args: Array<String>) {
    val input = System.`in`.bufferedReader()
    val key = requireNotNull(input.readLine())
    val protected = requireNotNull(input.readLine())
    val file = Path.of(args[1])
    val session = args[6]
    val observer = args[7].toBooleanStrict()
    val service = args[8].toBooleanStrict()
    val roots = args.drop(9).map { Path.of(it).toRealPath() }
    val initial = authorizedModel(args[0],roots)
    FileChannel.open(file.resolveSibling(file.fileName.toString()+".lock"),CREATE,WRITE).use { lock ->
        check(lock.tryLock() != null) { "This viewer session already exists" }
        check(glfwInit()) { "GLFW could not start on this desktop" }
        try {
            glfwWindowHint(GLFW_VISIBLE,GLFW_FALSE)
            if (observer) {
                glfwWindowHint(GLFW_FOCUS_ON_SHOW,GLFW_FALSE)
                glfwWindowHint(GLFW_RESIZABLE,GLFW_FALSE)
            }
            glfwWindowHint(GLFW_CONTEXT_VERSION_MAJOR,4)
            glfwWindowHint(GLFW_CONTEXT_VERSION_MINOR,5)
            glfwWindowHint(GLFW_OPENGL_PROFILE,GLFW_OPENGL_CORE_PROFILE)
            val window = glfwCreateWindow(args[4].toInt(),args[5].toInt(),Brand.name,0L,0L)
            check(window != 0L) { "Requires OpenGL 4.5 on an interactive desktop" }
            try {
                Brand.setIcon(window)
                glfwSetWindowSizeLimits(window,740,540,3840,2160)
                glfwMakeContextCurrent(window)
                GL.createCapabilities()
                glfwSwapInterval(0)
                Stage(GlRenderDevice()).use { stage ->
                    LocalApi(args[3].toInt(),key).use { api ->
                        Viewer(window,api,stage,initial,roots,session,observer,service).use { viewer ->
                            api.publish(file,Path.of(args[2]),protected)
                            try { viewer.run() } finally { Files.deleteIfExists(file) }
                        }
                    }
                }
            } finally { glfwFreeCallbacks(window); glfwDestroyWindow(window) }
        } finally { glfwTerminate() }
    }
}
