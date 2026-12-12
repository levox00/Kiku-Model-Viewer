import java.awt.BasicStroke
import java.awt.Color
import java.awt.Font
import java.awt.Graphics2D
import java.awt.Rectangle
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.util.Locale
import kotlin.math.*
import kotlinx.serialization.json.*

/** Drawn on the viewer thread. Every action goes through the same command path as the local API. */
class Controls(private val send: (JsonObject) -> Unit) {
    private val ink = Color(0x18191C)
    private val panel = Color(0x27292E)
    private val stroke = Color(0x34363B)
    private val muted = Color(0xA9AAB2)
    private val text = Color(0xF5F3F1)
    private val accent = Color(0xFF8977)
    private val active = Color(0x492F2E)
    private val mono = Font("Consolas", Font.PLAIN, 13)
    private val body = Font("Segoe UI", Font.PLAIN, 13)
    private val bold = Font("Segoe UI Semibold", Font.PLAIN, 14)
    private val title = bold.deriveFont(22f)
    private val small = body.deriveFont(12f)
    private val number = DecimalFormat("0.00", DecimalFormatSymbols(Locale.ROOT))
    private val speeds = listOf(0.25f, 0.5f, 1f, 1.5f, 2f)
    private val backgrounds = listOf("#23252B", "#ECECEC", "#101010", "#00C75A")
    private val margin = 20
    private var image = BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB_PRE)
    private val w get() = image.width
    private val h get() = image.height
    private data class Hit(val bounds: Rectangle, val hint: String, val drag: Boolean, val apply: (Int, Int) -> Unit)
    private val hits = mutableListOf<Hit>()
    private var dragging: Hit? = null
    private var held = false
    private var px = -1
    private var py = -1
    private var identity = ""
    private var scroll = 0.0
    private var maxScroll = 0
    private var menu = ""
    private var menuTop = 0
    private var menuOffset = 0
    private var menuMax = 0

    fun pointer(x: Int, y: Int, down: Boolean) {
        px = x
        py = y
        val press = down && !held
        held = down
        if (!down) dragging = null
        if (press) {
            val hit = hits.lastOrNull { it.bounds.contains(x, y) }
            dragging = hit?.takeIf { it.drag }
            hit?.apply?.invoke(x, y)
        } else if (down) dragging?.apply?.invoke(x, y)
    }

    fun scroll(delta: Double) {
        if (menu.isNotEmpty()) menuOffset = (menuOffset - delta.sign.toInt()).coerceIn(0, menuMax)
        else scroll = (scroll - delta * 2).coerceIn(0.0, maxScroll.toDouble())
    }

    private fun command(op: String, args: JsonObjectBuilder.() -> Unit = {}) =
        send(buildJsonObject { put("op", op); args() })

    private fun JsonObject.str(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull.orEmpty()
    private fun JsonObject.num(key: String, fallback: Float = 0f) = str(key).toFloatOrNull() ?: fallback
    private fun JsonObject.on(key: String) = str(key) == "true"
    private fun JsonObject.list(key: String) = (this[key] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }

    fun draw(width: Int, height: Int, state: JsonObject, info: JsonObject, parameters: JsonArray, error: String?): BufferedImage {
        if (w != width || h != height) {
            image = BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB_PRE)
            dragging = null
        }
        val id = state.str("modelId").ifEmpty { state.str("name") }
        if (id != identity) {
            identity = id
            menu = ""
            scroll = 0.0
            dragging = null
        }
        hits.clear()
        val g = image.createGraphics()
        try {
            with(g) {
                setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
                setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON)
                stroke = BasicStroke(1.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND)
                color = ink
                fillRect(0, 0, w, h)
                color = this@Controls.stroke
                fillRect(0, 0, 1, h)
                val compact = h < 680
                val playback = (state["playback"] as? JsonObject) ?: JsonObject(emptyMap())
                val motions = info.list("motions")
                val expressions = info.list("expressions")
                val bottom = h - if (compact) 78 else 92
                val camera = state["camera"] as? JsonObject
                header(state, compact)
                val top = transport(playback, info.on("physicsAvailable"), motions, expressions, compact)
                sliders(top, if (camera == null) bottom else bottom-46, parameters, state["values"] as? JsonObject, compact)
                if (camera != null) cameraButton(bottom-40, id, camera.on("active"))
                val warning = info.list("warnings").firstOrNull()
                val issue = camera?.str("error")?.takeIf { it.isNotBlank() } ?: error
                footer(bottom, state["view"] as? JsonObject ?: JsonObject(emptyMap()), issue, warning)
                if (menu.isNotEmpty()) dropdown(playback, if (menu == "motion") motions else expressions)
            }
        } finally { g.dispose() }
        return image
    }

    private fun Graphics2D.label(s: String, x: Int, baseline: Int, face: Font = body, tint: Color = text,
                                 width: Int = w - x, right: Boolean = false) {
        color = tint
        font = face
        var line = s.take(256)
        if (fontMetrics.stringWidth(line) > width) {
            var start = 0
            var end = line.length
            while (start + 1 < end) {
                val n = (start + end)/2
                if (fontMetrics.stringWidth(line.take(n) + "…") > width) end = n else start = n
            }
            line = line.take(start) + "…"
        }
        drawString(line, if (right) x + width - fontMetrics.stringWidth(line) else x, baseline)
    }

    private fun Graphics2D.header(state: JsonObject, compact: Boolean) {
        val y = if (compact) 14 else 19
        Brand.paint(this,margin-4,y-10,36)
        label(Brand.name, margin+38, y+15, title, Brand.cream, w-170)
        val port = state.str("port")
        if (port.isNotEmpty()) {
            color = Color(0x83D9B3)
            fillOval(w-105, y+5, 7, 7)
            label("API $port", w-93, y+13, mono, muted, 85)
        }
        val name = state.str("name").removeSuffix(".model3.json")
        val baseline = if (compact) 56 else 72
        label("Model", margin, baseline, body, muted)
        label(name, margin+48, baseline, bold, text, w-2*margin-48)
        label("${state.str("drawables")} meshes", margin, baseline+20, small, muted)
        val fps = state.num("fps").roundToInt()
        val running = (state["camera"] as? JsonObject)?.on("active") == true
        val rate = if (fps > 0) "$fps FPS" else if (running) "Still pose" else "Paused"
        label(rate, w-110, baseline+20, mono, muted, 90, true)
    }

    private fun Graphics2D.button(x: Int, y: Int, width: Int, hint: String, icon: String = "",
                                  caption: String = "", selected: Boolean = false, primary: Boolean = false,
                                  select: Boolean = false, action: () -> Unit) {
        val bounds = Rectangle(x, y, width, 34)
        hits.add(Hit(bounds, hint, false) { _, _ -> action() })
        val over = bounds.contains(px, py) && menu.isEmpty()
        color = when {
            primary -> if (over) Color(0xFFA293) else accent
            selected -> active
            over -> this@Controls.stroke
            else -> panel
        }
        fillRoundRect(x, y, width, 34, 13, 13)
        val fg = if (primary) ink else if (selected) accent else text
        val cx = x + when {
            caption.isEmpty() -> width/2
            icon == "camera" -> (width - getFontMetrics(body).stringWidth(caption) - 16)/2
            else -> 17
        }
        val cy = y+17
        color = fg
        when (icon) {
            "play" -> fillPolygon(intArrayOf(cx-4, cx-4, cx+7), intArrayOf(cy-7, cy+7, cy), 3)
            "pause" -> for (offset in listOf(-5, 2)) fillRoundRect(cx+offset, cy-6, 4, 12, 2, 2)
            "stop" -> fillRoundRect(cx-5, cy-5, 11, 11, 3, 3)
            "video" -> {
                drawRoundRect(cx-8, cy-5, 11, 10, 3, 3)
                drawPolygon(intArrayOf(cx+3,cx+8,cx+8,cx+3), intArrayOf(cy-2,cy-5,cy+5,cy+2),4)
            }
            "camera" -> {
                drawRoundRect(cx-8, cy-5, 16, 11, 3, 3)
                drawOval(cx-3, cy-3, 6, 6)
                drawLine(cx-3, cy-8, cx+3, cy-8)
            }
            "fit" -> for (a in intArrayOf(-1, 1)) for (b in intArrayOf(-1, 1)) {
                drawLine(cx+7*a, cy+7*b, cx+3*a, cy+7*b)
                drawLine(cx+7*a, cy+7*b, cx+7*a, cy+3*b)
            }
            "mirror" -> {
                drawLine(cx, cy-8, cx, cy+8)
                for (a in intArrayOf(-1,1)) drawPolygon(intArrayOf(cx+3*a, cx+3*a, cx+8*a), intArrayOf(cy-5, cy+5, cy+5), 3)
            }
            "grid" -> for (a in intArrayOf(-1, 1)) {
                drawLine(cx-7, cy+a*3, cx+7, cy+a*3)
                drawLine(cx+a*3, cy-7, cx+a*3, cy+7)
            }
            "toggle" -> {
                color = if (selected) accent else Color(0x53555D)
                fillRoundRect(cx-8, cy-6, 21, 12, 12, 12)
                color = if (selected) active else text
                fillOval(cx+(if (selected) 3 else -6), cy-4, 8, 8)
            }
        }
        if (select) {
            color = muted
            val r = x+width-14
            drawLine(r-3, cy-1, r, cy+2)
            drawLine(r, cy+2, r+3, cy-1)
        }
        if (caption.isNotEmpty()) {
            val left = when {
                icon.isNotEmpty() -> if (icon == "toggle") 37 else cx-x+16
                select -> 11
                else -> max(3, (width - getFontMetrics(body).stringWidth(caption))/2)
            }
            label(caption, x+left, cy+5, body, fg, width-left-(if (select) 24 else 3))
        }
    }

    private fun Graphics2D.transport(p: JsonObject, physics: Boolean, motions: List<String>, expressions: List<String>, compact: Boolean): Int {
        var y = if (compact) 89 else 111
        val playing = p.on("playing")
        val motion = p.str("motion")
        val idle = p.on("idle")
        val speed = p.num("speed", 1f)
        val running = motion.isNotBlank() || idle
        val caption = motion.ifEmpty { if (idle) "Idle" else motions.firstOrNull() ?: "Idle" }
        button(margin, y, 37, if (playing) "Pause" else "Play", if (playing) "pause" else "play", primary = true) {
            when {
                running -> command("playback") { put("playing", !playing) }
                motions.isNotEmpty() -> command("motion") { put("name", caption); put("loop", true) }
                else -> command("playback") { put("idle", true) }
            }
        }
        val row = y
        if (motions.size > 1 || (idle && motions.isNotEmpty())) {
            button(63, y, w-183, caption, caption = caption, select = true) { openMenu("motion", row+37) }
        } else label(caption, 70, y+22, bold, text, w-192)
        button(w-114, y, 34, "Stop playback", "stop") { command("stop") }
        button(w-74, y, 54, "Cycle playback speed", caption = speed.toString().removeSuffix(".0") + "×") {
            command("playback") { put("speed", speeds.firstOrNull { it > speed } ?: speeds.first()) }
        }
        y += 42
        button(margin, y, 77, "Idle animation", "toggle", "Idle", idle) {
            command("playback") { put("idle", !idle) }
        }
        if (physics) button(103, y, 94, "Simulate physics", "toggle", "Physics", p.on("physics")) {
            command("playback") { put("physics", !p.on("physics")) }
        }
        label(number.format(p.num("time")) + " s", w-116, y+22, mono, muted, 96, true)
        y += 34
        if (expressions.isNotEmpty()) {
            y += 8
            val current = (p["expressions"] as? JsonObject).orEmpty().keys.joinToString(", ").ifEmpty { "Expressions" }
            val top = y+37
            button(margin, y, w-2*margin, "Toggle expressions", caption = current, select = true) { openMenu("expression", top) }
            y += 34
        }
        return y + if (compact) 13 else 20
    }

    private fun openMenu(kind: String, y: Int) {
        menu = kind
        menuTop = y
        menuOffset = 0
    }

    private fun Graphics2D.dropdown(p: JsonObject, names: List<String>) {
        hits.clear()
        hits.add(Hit(Rectangle(0, 0, w, h), "", false) { _, _ -> menu = "" })
        val visible = min(names.size, (h-menuTop-12)/32)
        menuMax = (names.size-visible).coerceAtLeast(0)
        menuOffset = menuOffset.coerceIn(0, menuMax)
        color = Color(0, 0, 0, 90)
        fillRect(0, 0, w, h)
        color = panel
        fillRoundRect(margin-2, menuTop-4, w-2*margin+4, visible*32+8, 14, 14)
        val activeExpressions = (p["expressions"] as? JsonObject).orEmpty()
        for (i in 0 until visible) {
            val name = names[menuOffset+i]
            val bounds = Rectangle(margin, menuTop+32*i, w-2*margin, 32)
            val selected = if (menu == "motion") p.str("motion") == name else name in activeExpressions
            if (bounds.contains(px, py)) {
                color = this@Controls.stroke
                fillRoundRect(bounds.x, bounds.y, bounds.width, bounds.height, 10, 10)
            }
            label(name, margin+10, bounds.y+21, body, if (selected) accent else text, bounds.width-24)
            hits.add(Hit(bounds, name, false) { _, _ ->
                val kind = menu
                menu = ""
                command(kind) {
                    put("name", name)
                    if (kind == "motion") put("loop", true) else put("active", !selected)
                }
            })
        }
        if (menuMax > 0) {
            val size = max(10, (visible*32*visible)/names.size)
            color = muted
            fillRoundRect(w-margin-5, menuTop+(visible*32-size)*menuOffset/menuMax, 3, size, 3, 3)
        }
    }

    private fun Graphics2D.sliders(top: Int, bottom: Int, parameters: JsonArray, values: JsonObject?, compact: Boolean) {
        color = this@Controls.stroke
        fillRect(margin, top, w-2*margin, 1)
        val baseline = top + if (compact) 26 else 32
        label("Parameters", margin, baseline, bold)
        label(parameters.size.toString(), 109, baseline, mono, muted)
        val reset = Rectangle(w-85, baseline-19, 72, 28)
        val c = if (reset.contains(px, py)) accent else muted
        color = c
        drawArc(w-71, baseline-10, 11, 11, -60, 275)
        drawLine(w-72, baseline-10, w-72, baseline-5)
        drawLine(w-72, baseline-5, w-68, baseline-5)
        label("Reset", w-67, baseline, body, c, 47, true)
        hits.add(Hit(reset, "Reset pose and playback", false) { _, _ -> command("reset") })
        val start = baseline + if (compact) 8 else 14
        val space = (bottom-start).coerceAtLeast(1)
        // Keep full rows in view on both compact and tall displays.
        val count = max(1, space / if (compact) 36 else 42)
        val pitch = space/count
        maxScroll = max(0, parameters.size-count)
        scroll = scroll.coerceIn(0.0, maxScroll.toDouble())
        val clip = clip
        clipRect(0, start, w, space)
        if (parameters.isEmpty()) label("No editable parameters", margin, start+22, body, muted)
        val end = w-26
        val span = end-margin
        val first = scroll.roundToInt()
        for (i in first until min(parameters.size, first+count)) {
            val row = parameters[i].jsonObject
            val id = row.str("id")
            val low = row.num("min")
            val high = row.num("max")
            val default = row.num("default")
            val value = values?.num(id, default) ?: default
            val y = start + pitch*(i-first)
            val track = y + if (compact) 27 else 30
            val hit = Rectangle(margin-5, track-10, span+10, 20)
            val hover = hit.contains(px, py) && menu.isEmpty()
            val changed = abs(value-default) > 0.0001f
            label(id, margin, y+15, body, if (hover) accent else text, span-72)
            label(number.format(value), end-70, y+15, mono, if (changed) accent else muted, 70, true)
            color = if (hover) Color(0x60626B) else Color(0x414349)
            fillRoundRect(margin, track-1, span, 3, 3, 3)
            if (high <= low) continue
            fun at(v: Float) = margin + (((v-low)/(high-low)).coerceIn(0f,1f)*span).roundToInt()
            val x = at(value)
            val origin = at(default)
            color = accent
            fillRect(min(origin,x), track-1, abs(origin-x), 3)
            color = muted
            fillRect(origin, track-3, 1, 7)
            val r = if (hover) 6 else 5
            color = if (changed || hover) accent else Color(0xD3D3DA)
            fillOval(x-r, track-r, r*2, r*2)
            val hint = "$id   ${number.format(low)} … ${number.format(high)}"
            hits.add(Hit(hit, hint, true) { mouse, _ ->
                val t = ((mouse-margin).toFloat()/span).coerceIn(0f, 1f)
                val target = when {
                    mouse <= margin -> low
                    mouse >= end -> high
                    abs(mouse-origin) <= 2 -> default
                    else -> (low + t*(high-low)).coerceIn(low,high)
                }
                command("pose") { putJsonObject("values") { put(id, target) } }
            })
        }
        setClip(clip)
        if (maxScroll > 0) {
            val thumb = max(18, space*count/parameters.size).coerceAtMost(space)
            val travel = max(1, space-thumb)
            val y = start + (travel*scroll/maxScroll).roundToInt()
            color = if (px > w-18) muted else Color(0x55575F)
            fillRoundRect(w-11, y, 4, thumb, 4, 4)
            val grab = if (py in y until y+thumb) py-y else thumb/2
            hits.add(Hit(Rectangle(w-18, start, 18, space), "Scroll through parameters", true) { _, mouse ->
                scroll = ((mouse-start-grab).toDouble()/travel).coerceIn(0.0,1.0)*maxScroll
            })
        }
    }

    private fun Graphics2D.cameraButton(y: Int, modelId: String, live: Boolean) {
        val hint = if (live) "Stop camera output  ·  720p / 30 FPS" else "Send model only to OBS Virtual Camera"
        button(margin, y, w-2*margin, hint, "video", "OBS Virtual Camera", selected = live) {
            command("camera") { put("modelId", modelId); put("enabled", !live) }
        }
        if (live) {
            color = accent
            fillOval(w-margin-104, y+14, 7, 7)
            label("LIVE", w-margin-91, y+22, mono, accent, 38)
        }
        label(if (live) "Stop" else "Start", w-margin-62, y+22, bold, accent, 49, true)
    }

    private fun Graphics2D.footer(top: Int, view: JsonObject, error: String?, warning: String?) {
        color = this@Controls.stroke
        fillRect(0, top, w, 1)
        val y = top + if (h < 680) 9 else 15
        button(margin, y, 36, "Fit model to viewport", "fit") { command("view") { put("fit", true) } }
        button(62, y, 36, "Mirror horizontally", "mirror", selected = view.on("mirror")) {
            command("view") { put("mirror", !view.on("mirror")) }
        }
        button(104, y, 36, "Toggle grid", "grid", selected = view.on("grid")) {
            command("view") { put("grid", !view.on("grid")) }
        }
        val bg = view.str("background").uppercase()
        button(146, y, 36, "Cycle background color") {
            command("view") { put("background", backgrounds[(backgrounds.indexOf(bg)+1)%backgrounds.size]) }
        }
        color = bg.takeIf { it.startsWith("#") }?.drop(1)?.toIntOrNull(16)?.let { Color(it) } ?: ink
        fillOval(156, y+9, 16, 16)
        color = muted
        drawOval(156, y+9, 16, 16)
        button(190, y, w-210, "Save viewport as PNG", "camera", "Capture") { command("save") }
        val hint = hits.lastOrNull { it.bounds.contains(px, py) }?.hint
        val status = error?.takeIf { it.isNotBlank() } ?: hint ?: warning
        val baseline = h - if (h < 680) 14 else 19
        if (status != null) label(status, margin, baseline, small, if (status == hint) muted else accent, w-2*margin)
        else {
            label("Drag to pan  ·  Wheel to zoom", margin, baseline, small, muted)
            label("${(100*view.num("zoom", 1f)).roundToInt()}%", w-96, baseline, mono, muted, 76, true)
        }
    }
}
