import java.nio.ByteBuffer
import java.nio.file.Path
import java.security.MessageDigest
import kotlinx.serialization.json.*
import org.umamo.format.moc3.Moc3
import org.umamo.interop.moc3.`import`.Moc3Import
import org.umamo.interop.moc3.`import`.moc3AtlasPages
import org.umamo.render.buildPuppetTextures
import org.umamo.render.ContentBounds
import org.umamo.render.gl.GlRenderDevice
import org.umamo.render.puppet.PuppetRenderer
import org.umamo.runtime.model.visibleDrawableIds
import kotlin.io.path.*

/** Only files declared by the selected export may be opened. Cache JSON for consistent replay. */
private class Family(val path: Path) {
    private val hash = MessageDigest.getInstance("SHA-256")
    private val cache = mutableMapOf<String,String>()
    private var total = 0L
    private var pixels = 0L
    private var frozen = false
    val id by lazy { frozen = true; hash.digest().toHexString() }

    fun resource(name: String): Path {
        require(name.split('/').none {
            it.isBlank() || it == ".." || it == "." || ':' in it || '\\' in it || it.endsWith('.') || it.endsWith(' ')
        }) { "Unsafe model resource path" }
        val file = path.parent.resolve(name)
        if (!file.exists()) throw IllegalArgumentException("Missing model resource: $name")
        val actual = file.toRealPath()
        require(actual.startsWith(path.parent) && actual.isRegularFile()) { "Resource outside model directory" }
        return actual
    }
    fun bytes(name: String, kind: String): ByteArray {
        check(!frozen) { "Resource not loaded at model open" }
        require(name.endsWith(".$kind",ignoreCase=true)) { "Expected .$kind resource" }
        val file = resource(name)
        val cap = if (kind == "json") 8 shl 20 else 96 shl 20
        val size = file.fileSize()
        total += size
        require(size in 1..cap && total <= (256L shl 20)) { "Model resource limit exceeded" }
        val data = file.inputStream().use { it.readNBytes(cap+1) }
        require(data.size.toLong() == size) { "Resource changed during load" }
        if (kind == "png") {
            val head = ByteBuffer.wrap(data)
            require(data.size >= 24 && head.getInt(0) == 0x89504e47.toInt() && head.getInt(12) == 0x49484452) { "Invalid texture header" }
            val w = head.getInt(16)
            val h = head.getInt(20)
            pixels += w.toLong() * h
            require(w in 1..8192 && h in 1..8192 && pixels <= 50_331_648) { "Texture resolution exceeds viewer budget" }
        }
        hash.update(name.toByteArray())
        hash.update(0)
        hash.update(MessageDigest.getInstance("SHA-256").digest(data))
        return data
    }
    fun text(name: String): String = cache.getOrPut(name) {
        bytes(name,"json").decodeToString(throwOnInvalidSequence=true).removePrefix("\uFEFF")
    }
}

fun authorizedModel(name: String, roots: List<Path>): Path {
    require(!name.startsWith("\\") && !name.startsWith("//")) { "Network paths are not supported" }
    val raw = Path.of(name)
    require(raw.isAbsolute && raw.name.endsWith(".model3.json",true)) { "Expected an absolute .model3.json path" }
    require(roots.any { raw.normalize().startsWith(it) }) { "Model outside the session roots" }
    val path = raw.toRealPath()
    require(roots.any { path.startsWith(it) } && path.isRegularFile() && path.name.endsWith(".model3.json",true)) {
        "Model outside the session roots"
    }
    return path
}

class Bundle(val path: Path, device: GlRenderDevice) : AutoCloseable {
    private val family = Family(path)
    val name = path.name.dropLast(".model3.json".length)
    private val refs = Json.parseToJsonElement(family.text(path.name)).jsonObject.getValue("FileReferences").jsonObject
    private val vtubeName = "$name.vtube.json"
    private val vtube = if (path.parent.resolve(vtubeName).exists()) {
        Json.parseToJsonElement(family.text(vtubeName)).jsonObject.also {
            val target = it["FileReferences"]?.jsonObject?.get("Model")?.jsonPrimitive?.content
            require(target == null || target.equals(path.name,true)) { "Tracking profile belongs to a different model" }
        }
    } else null
    private val moc = Moc3.read(family.bytes(refs.str("Moc"),"moc3"))
    val model = Moc3Import.fromMocDocument(moc, null)
    val parameters = buildJsonArray {
        model.parameters.forEach {
            addJsonObject {
                put("id",it.id.raw); put("min",it.min); put("max",it.max); put("default",it.default)
            }
        }
    }
    private val ids = model.drawables.associate { it.id.raw to it.id }
    private val normal = model.visibleDrawableIds()
    private var hidden = emptySet<String>()
    private var selected = emptySet<String>()
    val renderer: PuppetRenderer
    val bounds: ContentBounds
    val id: String
    fun newPlayback() = Playback(model,refs,vtube,family::text)
    var playback = newPlayback()
    val info = playback.info()
    var values = playback.step(0f)
        private set

    init {
        require(ids.isNotEmpty() && ids.size == model.drawables.size) { "Empty or duplicate drawable IDs" }
        val names = refs.getValue("Textures").jsonArray
        require(names.size in 1..256)
        val pages = moc3AtlasPages(moc,names.map { family.bytes(it.jsonPrimitive.content,"png") })
        require(model.drawables.size == pages.atlasIndexByDrawableId.size) { "Texture assignment missing" }
        val textures = requireNotNull(buildPuppetTextures(pages.pageBytes,pages.atlasIndexByDrawableId))
        id = family.id
        renderer = PuppetRenderer(model,textures,device)
        try {
            renderer.initGl()
            renderer.setWorldAxesVisible(false)
            renderer.setSelectionHighlightColor(1f,0.36f,0.24f)
            apply(values)
            // Layer interventions must leave the neutral framing unchanged.
            bounds = renderer.contentBounds()
        } catch (e: Exception) {
            renderer.disposeGl()
            throw e
        }
    }

    fun apply(next: Map<String,Float>) {
        val pose = model.parameters.associate { p ->
            val value = next.getValue(p.id.raw)
            require(value.isFinite() && value in p.min..p.max) { "Parameter out of bounds: " + p.id.raw }
            p.id to value
        }
        renderer.setPose(pose)
        values = next
    }

    fun layers(req: JsonObject) {
        fun read(key: String, previous: Set<String>) = req[key]?.jsonArray?.map {
            require(it.jsonPrimitive.isString && it.jsonPrimitive.content in ids) { "Unknown $key drawable: $it" }
            it.jsonPrimitive.content
        }?.toSet() ?: previous
        val nextHidden = read("hidden",hidden)
        val nextSelected = read("selected",selected)
        renderer.setShownDrawables(normal.filterNot { it.raw in nextHidden }.toSet())
        renderer.setSelection(nextSelected.map { ids.getValue(it) }.toSet())
        hidden = nextHidden
        selected = nextSelected
        apply(values)
    }

    fun layerState() = buildJsonObject {
        putJsonArray("hidden") { hidden.forEach { add(it) } }
        putJsonArray("selected") { selected.forEach { add(it) } }
    }

    fun withoutHighlight(render: () -> Unit) {
        if (selected.isEmpty()) return render()
        renderer.setSelection(emptySet())
        try { render() } finally { renderer.setSelection(selected.map { ids.getValue(it) }.toSet()) }
    }

    fun inspect(req: JsonObject) = buildJsonObject {
        val section = req["section"]?.jsonPrimitive?.content ?: "all"
        require(section in setOf("all","parameters","drawables","actions")) { "Unknown section" }
        val offset = req.integer("offset",0,0..Int.MAX_VALUE)
        val limit = req.integer("limit",60,1..250)
        val filter = req["filter"]?.jsonPrimitive?.content.orEmpty()
        put("modelId",id)
        if (section == "all" || section == "actions") put("actions",info)
        if (section == "all" || section == "parameters") {
            val found = parameters.filter { it.jsonObject.str("id").contains(filter,true) }
            put("parametersTotal",found.size)
            putJsonArray("parameters") {
                for (p in found.drop(offset).take(limit)) {
                    val value = values.getValue(p.jsonObject.str("id"))
                    add(JsonObject(p.jsonObject + ("value" to JsonPrimitive(value))))
                }
            }
        }
        if (section == "all" || section == "drawables") {
            val found = model.drawables.filter { it.id.raw.contains(filter,true) || it.name.contains(filter,true) }
            val geometry = renderer.pickGeometry()
            put("drawablesTotal",found.size)
            putJsonArray("drawables") {
                for (d in found.drop(offset).take(limit)) addJsonObject {
                    put("id",d.id.raw); put("name",d.name)
                    put("visible",d.id in normal && d.id.raw !in hidden)
                    put("selected",d.id.raw in selected)
                    put("opacity",geometry?.opacity?.get(d.id) ?: d.opacity)
                    put("order",geometry?.drawOrder?.get(d.id) ?: d.drawOrder)
                    put("triangles",d.mesh?.triangleCount ?: 0)
                    put("vertices",d.mesh?.vertexCount ?: 0)
                    put("blend",d.blendMode.toString())
                    putJsonArray("masks") { d.maskedBy.forEach { add(it.raw) } }
                    geometry?.worldPositions?.get(d.id)?.let { xy ->
                        if (xy.size >= 2) {
                            var left = xy[0]; var right = left; var bottom = xy[1]; var top = bottom
                            for (i in xy.indices step 2) {
                                left = minOf(left,xy[i]); right = maxOf(right,xy[i])
                                bottom = minOf(bottom,xy[i+1]); top = maxOf(top,xy[i+1])
                            }
                            putJsonArray("worldBounds") { add(left); add(bottom); add(right); add(top) }
                        }
                    }
                }
            }
        }
    }

    override fun close() = renderer.disposeGl()
}
