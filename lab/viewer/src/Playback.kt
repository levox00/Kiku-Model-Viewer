import io.github.psd2live.core.MotionClips
import io.github.psd2live.core.MotionCurve
import io.github.psd2live.core.MotionHandle
import io.github.psd2live.core.MotionInterpolation
import io.github.psd2live.core.MotionKey
import kotlinx.serialization.json.*
import org.umamo.format.moc3.Moc3
import org.umamo.format.moc3.json.PhysicsSetting
import org.umamo.runtime.model.Parameter
import org.umamo.runtime.model.PuppetModel
import kotlin.math.*

private fun JsonObject.string(key: String) = getValue(key).jsonPrimitive.let {
    require(it.isString && it.content.isNotBlank()) { "Expected a non-empty $key" }
    it.content
}

private fun JsonElement.number() = jsonPrimitive.let {
    require(!it.isString && it.floatOrNull?.isFinite() == true) { "Expected a finite number" }
    it.float
}

private fun JsonObject.flag(key: String) = get(key)?.jsonPrimitive?.let {
    require(!it.isString && it.booleanOrNull != null) { "Expected boolean $key" }
    it.boolean
}

private fun JsonObject.rows(key: String) = get(key)?.jsonArray.orEmpty().map { it.jsonObject }
private fun names(items: Collection<String>) = JsonArray(items.map(::JsonPrimitive))

// The package stores absolute control points. MotionClips uses fractions of the
// segment's duration measured from each adjacent key and signed value offsets.
private fun motionCurve(id: String, data: JsonArray): MotionCurve {
    require(data.size in 2..200_000)
    var cursor = 0
    fun next() = data[cursor++].number().also { require(abs(it) <= 1e7f) }
    val keys = mutableListOf(MotionKey(next(), next()))
    while (cursor < data.size) {
        val kind = when (next()) {
            0f -> MotionInterpolation.LINEAR
            1f -> MotionInterpolation.BEZIER
            2f -> MotionInterpolation.STEPPED
            3f -> MotionInterpolation.INVERSE_STEPPED
            else -> error("Unknown segment in $id")
        }
        val start = keys.last()
        val bezier = kind == MotionInterpolation.BEZIER
        val outX = if (bezier) next() else 0f
        val outY = if (bezier) next() else 0f
        val inX = if (bezier) next() else 0f
        val inY = if (bezier) next() else 0f
        val t = next()
        val v = next()
        require(t > start.time) { "Non-increasing keys in $id" }
        val span = t - start.time
        if (bezier) require(outX in start.time..t && inX in start.time..t) { "Non-monotone curve in $id" }
        val out = if (bezier) MotionHandle((outX - start.time) / span, outY - start.value) else MotionHandle()
        val incoming = if (bezier) MotionHandle((t - inX) / span, inY - v) else MotionHandle()
        keys[keys.lastIndex] = start.copy(interpolation = kind, outHandle = out)
        keys += MotionKey(t, v, inHandle = incoming)
    }
    return MotionCurve(id, keys)
}

private data class ViewerMotion(val name: String, val duration: Float, val loop: Boolean, val curves: List<MotionCurve>)
private data class ExpressionValue(val id: String, val blend: String, val value: Float)
private data class Binding(
    val input: String, val output: String, val low: Float, val high: Float,
    val from: Float, val to: Float, val clamp: Boolean
) {
    fun map(value: Float): Float {
        val t = (value.toDouble() - low) / (high.toDouble() - low)
        return (from + (to.toDouble() - from) * if (clamp) t.coerceIn(0.0, 1.0) else t).toFloat()
    }
}

/** Render-thread state. No file discovery or access to the editor, camera or microphone. */
class Playback(model: PuppetModel, refs: JsonObject, vtube: JsonObject?, read: (String) -> String) {
    private val axes = model.parameters.associateBy { it.id.raw }
    private val defaults = axes.mapValues { it.value.default }
    private val warnings = linkedSetOf<String>()
    private val motions = linkedMapOf<String, ViewerMotion>()
    private val expressions = linkedMapOf<String, List<ExpressionValue>>()
    private val hotkeys = linkedMapOf<String, Pair<String, String>>()
    private val hotkeyDetails = mutableListOf<JsonObject>()
    private val expressionDetails = mutableListOf<JsonObject>()
    private val bindings = mutableListOf<Binding>()
    private var solver: ViewerPhysics? = null
    private var idleMotion: ViewerMotion? = null

    private var base = defaults.toMutableMap()
    private val tracked = mutableMapOf<String, Float>()
    private val weights = linkedMapOf<String, Float>()
    private var motion: ViewerMotion? = null
    private var loop = false
    private var idle = false
    private var physics = false
    private var playing = false
    private var paused = false
    private var speed = 1f
    private var time = 0.0
    val running: Boolean get() = playing || (physics && !paused && solver?.moving == true)

    init {
        val files = mutableMapOf<String, String>()
        var budget = 32 * 1024 * 1024
        fun sidecar(file: String, kind: String): String {
            require(file.endsWith(".$kind.json", ignoreCase = true)) { "Expected .$kind.json" }
            require(budget > 0) { "Playback sidecar budget exceeded" }
            val data = read(file).removePrefix("\uFEFF")
            budget -= data.length
            require(budget >= 0) { "Playback sidecar budget exceeded" }
            return data
        }
        fun optional(label: String, load: () -> Unit) {
            try { load() } catch (e: Exception) {
                warnings += "$label unavailable: " + (e.message ?: "invalid sidecar").take(120)
            }
        }
        refs["Physics"]?.let { optional("Physics") {
            solver = ViewerPhysics(axes, sidecar(refs.string("Physics"), "physics3"))
        } }
        val idleFile = vtube?.get("FileReferences")?.jsonObject?.get("IdleAnimation")?.jsonPrimitive?.content
        fun loadMotion(file: String, name: String = file.removeSuffix(".motion3.json"), group: String = "") {
            if (file in files) return
            val doc = Json.parseToJsonElement(sidecar(file, "motion3")).jsonObject
            val meta = doc.getValue("Meta").jsonObject
            val duration = meta.getValue("Duration").number()
            require(duration in 0.001f..86400f && name !in motions)
            val curves = doc.rows("Curves").mapNotNull { row ->
                val id = row.string("Id")
                if (row.string("Target") != "Parameter" || id !in axes) {
                    warnings += "$name skips unsupported or missing channels"
                    null
                } else motionCurve(id, row.getValue("Segments").jsonArray)
            }
            require(curves.isNotEmpty()) { "No matching parameter curves" }
            val clip = ViewerMotion(name, duration, meta.flag("Loop") ?: false, curves)
            motions[name] = clip
            files[file] = name
            if (file == idleFile || (idleMotion == null && group.equals("Idle", true))) idleMotion = clip
        }
        fun loadExpression(file: String, name: String = file.removeSuffix(".exp3.json")) {
            if (file in files) return
            val doc = Json.parseToJsonElement(sidecar(file, "exp3")).jsonObject
            val rows = doc.rows("Parameters").mapNotNull {
                val id = it.string("Id")
                if (id !in axes) {
                    warnings += "$name skips missing parameters"
                    return@mapNotNull null
                }
                val blend = it["Blend"]?.jsonPrimitive?.content ?: "Add"
                require(blend in setOf("Add", "Multiply", "Overwrite")) { "Unsupported blend $blend" }
                val v = it.getValue("Value").number()
                require(abs(v) <= 1e7f)
                ExpressionValue(id, blend, v)
            }
            require(rows.isNotEmpty() && name !in expressions)
            expressions[name] = rows
            expressionDetails += buildJsonObject {
                put("name", name); put("file", file)
                put("parameters", buildJsonArray {
                    for (row in rows) add(buildJsonObject {
                        put("name", row.id); put("value", row.value); put("blend", row.blend)
                    })
                })
            }
            files[file] = name
        }
        for ((group, entries) in refs["Motions"]?.jsonObject.orEmpty()) {
            for (entry in entries.jsonArray) optional("Motion $group") {
                val file = entry.jsonObject.string("File")
                val name = entry.jsonObject["Name"]?.jsonPrimitive?.content?.takeIf { it.isNotBlank() }
                loadMotion(file, name ?: file.removeSuffix(".motion3.json"), group)
            }
        }
        for (entry in refs.rows("Expressions")) optional("Expression") {
            loadExpression(entry.string("File"), entry.string("Name"))
        }
        // Some VTS exports declare actions only in the matching .vtube.json.
        // The same package reader enforces the model root for these files too.
        if (!idleFile.isNullOrBlank()) optional("Idle") { loadMotion(idleFile) }
        for (row in vtube?.rows("Hotkeys").orEmpty()) optional("Hotkey") {
            if (row.flag("IsActive") == false) return@optional
            val name = row.string("Name")
            val action = row.string("Action")
            val file = row.string("File")
            require(name !in hotkeys) { "Ambiguous hotkey $name" }
            when (action) {
                "TriggerAnimation" -> loadMotion(file)
                "ToggleExpression" -> loadExpression(file)
                else -> error("Unsupported action $name")
            }
            val target = files.getValue(file)
            require(if (action == "TriggerAnimation") target in motions else target in expressions)
            val hotkeyId = row["HotkeyID"]?.jsonPrimitive?.content ?: name
            hotkeys[name] = action to target
            hotkeyDetails += buildJsonObject {
                put("name", name); put("hotkeyID", hotkeyId)
                put("type", action); put("file", file)
            }
        }
        for (row in vtube?.rows("ParameterSettings").orEmpty()) optional("Input") {
            if (row["Input"]?.jsonPrimitive?.content.isNullOrBlank()) return@optional
            val output = row.string("OutputLive2D")
            require(output in axes) { "No parameter $output" }
            val lo = row.getValue("InputRangeLower").number()
            val hi = row.getValue("InputRangeUpper").number()
            require(lo != hi)
            bindings += Binding(row.string("Input"), output, lo, hi,
                row.getValue("OutputRangeLower").number(), row.getValue("OutputRangeUpper").number(),
                row.flag("ClampInput") == true || row.flag("ClampOutput") == true)
        }
        if (bindings.isEmpty()) defaultBindings()
    }

    private fun defaultBindings() {
        fun bind(input: String, output: String, lo: Float = 0f, hi: Float = 1f) {
            val p = axes["Param$output"] ?: return
            bindings += Binding(input, p.id.raw, lo, hi, p.min, p.max, true)
        }
        for (axis in "XYZ") bind("FaceAngle$axis", "Angle$axis", -30f, 30f)
        for (side in listOf("Left", "Right")) {
            bind("EyeOpen$side", "Eye${side.first()}Open")
            bind("Brow${side}Y", "Brow${side.first()}Y")
            for (axis in "XY") bind("Eye$side$axis", "EyeBall${side.first()}$axis", -1f)
        }
        for (axis in "XY") bind("EyeRight$axis", "EyeBall$axis", -1f)
        bind("MouthOpen", "MouthOpenY")
        bind("MouthSmile", "MouthForm")
    }

    fun info() = buildJsonObject {
        put("motions", names(motions.keys))
        put("expressions", names(expressions.keys))
        put("hotkeys", names(hotkeys.keys))
        put("hotkeyDetails", JsonArray(hotkeyDetails))
        put("expressionDetails", JsonArray(expressionDetails))
        put("inputs", names(bindings.map { it.input }.distinct()))
        put("mappings", buildJsonArray {
            for (b in bindings) add(buildJsonObject {
                put("input", b.input); put("output", b.output)
                put("min", b.low); put("max", b.high); put("from", b.from); put("to", b.to)
                put("clamp", b.clamp)
            })
        })
        put("physicsAvailable", solver != null)
        put("physicsGroups", solver?.count ?: 0)
        put("physicsFps", solver?.fps ?: 0.0)
        put("warnings", names(warnings))
    }

    fun status() = buildJsonObject {
        put("playing", playing); put("time", time); put("speed", speed)
        put("motion", motion?.name.orEmpty()); put("duration", motion?.duration ?: 0f)
        put("loop", loop); put("idle", idle); put("physics", physics)
        put("expressions", buildJsonObject { weights.forEach { (name, weight) -> put(name, weight) } })
    }

    private fun select(clip: ViewerMotion?, repeat: Boolean = false, auto: Boolean = false) {
        motion = clip
        time = 0.0
        loop = repeat
        idle = auto
        playing = clip != null || idle
        paused = false
        tracked.clear()
        solver?.reset()
    }

    private fun reset() {
        select(null)
        weights.clear()
        base = defaults.toMutableMap()
        speed = 1f
        physics = false
    }

    private fun edit(req: JsonObject, track: Boolean) {
        val values = req.getValue("values").jsonObject
        require(values.isNotEmpty()) { "Expected at least one value" }
        val patch = mutableMapOf<String, Float>()
        for ((id, item) in values) {
            val value = item.number()
            if (track) {
                val matches = bindings.filter { it.input == id }
                require(matches.isNotEmpty()) { "Unknown input $id" }
                for (b in matches) patch[b.output] = limit(b.output, b.map(value))
            } else {
                val p = requireNotNull(axes[id]) { "Unknown parameter $id" }
                require(value in p.min..p.max) { "$id outside ${p.min}..${p.max}" }
                patch[id] = value
            }
        }
        // A bad value must never clear the current pose or interrupt the active clip.
        if (req.flag("reset") == true) reset()
        if (track) tracked.putAll(patch)
        else {
            if (motion != null || idle || tracked.isNotEmpty()) base = sampleBase()
            motion = null
            playing = false
            idle = false
            paused = false
            loop = false
            time = 0.0
            tracked.clear()
            base.putAll(patch)
        }
        solver?.wake()
    }

    private fun configure(req: JsonObject) {
        val nextIdle = req.flag("idle") ?: idle
        val source = if (nextIdle) idleMotion else if (idle) null else motion
        val t = req["time"]?.number()
        val rate = req["speed"]?.number() ?: speed
        val simulate = req.flag("physics") ?: physics
        val play = req.flag("playing")
        require(rate in 0.1f..4f) { "Speed must be in 0.1..4" }
        require(t == null || t in 0f..(source?.duration ?: 86400f)) { "Time outside clip" }
        require(!simulate || solver != null) { "No usable physics3 settings" }
        if (nextIdle != idle) select(source, nextIdle, nextIdle)
        if (simulate != physics || t != null) solver?.reset()
        physics = simulate
        speed = rate
        if (t != null) time = t.toDouble()
        if (play != null) {
            if (play && t == null && source != null && time >= source.duration) time = 0.0
            playing = play && (source != null || idle)
            paused = !play
        }
    }

    fun command(req: JsonObject) {
        when (val op = req.string("op")) {
            "pose", "track" -> edit(req, op == "track")
            "motion" -> {
                val clip = requireNotNull(motions[req.string("name")]) { "Unknown motion" }
                select(clip, req.flag("loop") ?: clip.loop)
            }
            "expression" -> {
                val name = req.string("name")
                require(name in expressions) { "Unknown expression" }
                val weight = req["weight"]?.number() ?: 1f
                require(weight in 0f..1f) { "Weight must be in 0..1" }
                if (req.flag("active") == false || weight == 0f) weights.remove(name) else weights[name] = weight
                solver?.wake()
            }
            "hotkey" -> {
                val (action, name) = requireNotNull(hotkeys[req.string("name")]) { "Unknown hotkey" }
                if (action == "TriggerAnimation") select(motions.getValue(name))
                else if (weights.remove(name) == null) weights[name] = 1f
                solver?.wake()
            }
            "playback" -> configure(req)
            "stop" -> select(null)
            "reset" -> reset()
            else -> error("Unknown playback action $op")
        }
    }

    private fun limit(id: String, value: Float): Float {
        val p = axes.getValue(id)
        require(value.isFinite()) { "Invalid value for $id" }
        return value.coerceIn(p.min, p.max)
    }

    private fun sampleBase(at: Double = time): MutableMap<String, Float> {
        val pose = base.toMutableMap()
        val clip = motion
        if (clip != null) {
            for (c in clip.curves) pose[c.parameterId] = limit(c.parameterId, MotionClips.sample(c, at.toFloat()))
        } else if (idle) {
            // A deterministic local idle for bundles with no authored idle motion.
            fun animate(id: String, ratio: Double) {
                val p = axes[id] ?: return
                pose[id] = (p.min + (p.max - p.min) * ratio).toFloat()
            }
            animate("ParamBreath", 0.5 - 0.5 * cos(at * 1.6))
            animate("ParamAngleX", 0.5 + 0.075 * sin(at * 1.1))
            val open = (abs(at % 3.8 - 3.5) / 0.1).coerceIn(0.0, 1.0)
            for (id in listOf("ParamEyeLOpen", "ParamEyeROpen")) {
                axes[id]?.let { pose[id] = (it.min + (it.default - it.min) * open).toFloat() }
            }
        }
        pose.putAll(tracked)
        return pose
    }

    private fun samplePose(at: Double): MutableMap<String, Float> {
        val pose = sampleBase(at)
        for ((name, weight) in weights) for ((id, blend, value) in expressions.getValue(name)) {
            val old = pose.getValue(id)
            val target = when (blend) {
                "Multiply" -> old * value
                "Overwrite" -> value
                else -> old + value
            }
            pose[id] = limit(id, old + (target - old) * weight)
        }
        return pose
    }

    fun step(dt: Float): Map<String, Float> {
        require(dt.isFinite() && dt in 0f..1f) { "Frame delta must be in 0..1 seconds" }
        val elapsed = if (paused) 0.0 else dt.toDouble() * speed
        val length = motion?.duration?.toDouble()
        fun position(delta: Double): Double {
            if (!playing || delta == 0.0) return time
            val next = time + delta
            return when {
                length == null -> next
                loop -> next % length
                else -> min(next, length)
            }
        }
        val next = position(elapsed)
        val pose = samplePose(next)
        // Evaluate the source curves at each simulation tick, even on a slow GPU.
        if (physics) solver!!.advance(pose, elapsed, playing) { samplePose(position(it)) }
        time = next
        if (!loop && length != null && time >= length) playing = false
        return pose
    }
}

private data class Vec2d(val x: Double, val y: Double) {
    operator fun plus(v: Vec2d) = Vec2d(x + v.x, y + v.y)
    operator fun minus(v: Vec2d) = Vec2d(x - v.x, y - v.y)
    operator fun times(k: Double) = Vec2d(x * k, y * k)
    fun rotated(angle: Double) = Vec2d(x * cos(angle) - y * sin(angle), y * cos(angle) + x * sin(angle))
    fun angleTo(v: Vec2d) = atan2(x * v.y - y * v.x, x * v.x + y * v.y)
}

/**
 * Port of packages/runtime/physics.py's fixed-rate PhysicsStepper, reading exported
 * groups directly. The installed Physics3Json.read maps vertical inputs to X.
 * The Umamo format reader preserves all three directions and vertex indices.
 */
private class ViewerPhysics(private val axes: Map<String, Parameter>, text: String) {
    private val spec = Moc3.readPhysics3(text)
    val count = spec.physicsSettings.size
    val fps = (spec.meta.fps?.double ?: 60.0).let { if (it == 0.0) 60.0 else it }
    private val forces = spec.meta.effectiveForces
    private val gravity = Vec2d(forces.gravity.x.double, -forces.gravity.y.double)
    private val wind = Vec2d(forces.wind.x.double, forces.wind.y.double)
    private val down = Vec2d(0.0, 1.0)
    private val zero = Vec2d(0.0, 0.0)
    private val output = mutableMapOf<String, Float>()
    private var fraction = 0.0
    private var settling = 0.0
    val moving: Boolean get() = settling < 0.5

    private inner class Strand(val group: PhysicsSetting) {
        private val vertices = group.vertices
        private val points = MutableList(vertices.size) { zero }
        private val velocity = MutableList(vertices.size) { zero }
        private var lastGravity = down

        init {
            require(vertices.size in 2..512 && group.output.isNotEmpty())
            val types = setOf("X", "Y", "Angle")
            for (v in vertices.drop(1)) {
                require(v.radius.double in 1e-8..1e7 && v.mobility.double in 0.0..1.0)
                require(v.delay.double in 0.0..100.0 && abs(v.acceleration.double) < 1e7)
            }
            for (i in group.input) require(i.source.id in axes && i.type in types && i.weight.double in 0.0..100.0)
            for (o in group.output) {
                require(o.destination.id in axes && o.type in types && o.vertexIndex in 1 until vertices.size)
                require(o.weight.double in 0.0..100.0 && abs(o.scale.double) < 1e9)
            }
            for (n in listOf(group.normalization.angle, group.normalization.position)) {
                require(n.minimum.double >= -1e7 && n.maximum.double <= 1e7)
                require(n.default.double in n.minimum.double..n.maximum.double)
            }
        }

        fun reset() {
            lastGravity = down
            points[0] = zero
            velocity.fill(zero)
            for (i in 1 until vertices.size) points[i] = points[i-1] + down * vertices[i].radius.double
        }

        fun simulate(pose: MutableMap<String, Float>) {
            var x = 0.0
            var y = 0.0
            var tilt = 0.0
            val position = group.normalization.position
            for (link in group.input) {
                val id = link.source.id
                val p = axes.getValue(id)
                val span = p.max.toDouble() - p.min
                val t = if (span == 0.0) 0.0 else (pose.getValue(id) - p.min) * 2.0 / span - 1
                val n = if (link.type == "Angle") group.normalization.angle else position
                val mid = n.default.double
                val scale = if (t >= 0.0) n.maximum.double - mid else mid - n.minimum.double
                val value = (mid + scale * t) * link.weight.double * if (link.reflect) 0.01 else -0.01
                when (link.type) {
                    "X" -> x += value
                    "Y" -> y += value
                    "Angle" -> tilt += value
                }
            }
            val rotation = -Math.toRadians(tilt)
            points[0] = Vec2d(x, y).rotated(rotation)
            val g = gravity.rotated(rotation)
            val turn = lastGravity.angleTo(g) / 5
            if (g != zero) lastGravity = g
            for (i in 1 until vertices.size) {
                val v = vertices[i]
                val old = points[i]
                val h = v.delay.double * 30 / fps
                val offset = (old - points[i-1]).rotated(turn) + velocity[i] * h + (g * v.acceleration.double + wind) * (h * h)
                val length = hypot(offset.x, offset.y)
                val point = points[i-1] + (if (length > 1e-12) offset * (1 / length) else down) * v.radius.double
                points[i] = if (abs(point.x) < 0.001 * position.maximum.double) point.copy(x = 0.0) else point
                velocity[i] = if (h > 1e-9) (points[i] - old) * (v.mobility.double / h) else zero
            }
            for (link in group.output) {
                val i = link.vertexIndex
                val delta = points[i] - points[i-1]
                val raw = when (link.type) {
                    "X" -> delta.x
                    "Y" -> delta.y
                    else -> (if (i > 1) points[i-1] - points[i-2] else down).angleTo(delta)
                }
                val id = link.destination.id
                val p = axes.getValue(id)
                val target = (raw * link.scale.double * if (link.reflect) -1 else 1).toFloat().coerceIn(p.min, p.max)
                val current = pose.getValue(id)
                pose[id] = current + (target - current) * (link.weight.float / 100f)
            }
        }
    }

    private val strands: List<Strand>
    init {
        require(count in 1..512 && fps in 1.0..240.0)
        require(listOf(gravity.x, gravity.y, wind.x, wind.y).all { abs(it) < 1e7 })
        strands = spec.physicsSettings.map { Strand(it) }
        reset()
    }

    fun wake() { settling = 0.0 }
    fun reset() {
        strands.forEach { it.reset() }
        fraction = 0.0
        output.clear()
        wake()
    }

    fun advance(pose: MutableMap<String, Float>, dt: Double, playing: Boolean,
                sample: (Double) -> MutableMap<String, Float>) {
        val start = fraction
        fraction += dt * fps
        val ticks = floor(fraction).toInt()
        fraction -= ticks
        repeat(ticks) { i ->
            val values = if (playing) sample((i + 1 - start) / fps) else pose.toMutableMap()
            strands.forEach { it.simulate(values) }
            var changed = false
            for (group in spec.physicsSettings) for (link in group.output) {
                val id = link.destination.id
                val next = values.getValue(id)
                if (abs((output[id] ?: next) - next) > 1e-5f) changed = true
                output[id] = next
            }
            settling = if (changed || playing) 0.0 else settling + 1 / fps
        }
        pose.putAll(output)
    }
}
