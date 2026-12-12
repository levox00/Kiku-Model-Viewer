import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardOpenOption.*
import java.security.MessageDigest
import java.util.concurrent.*
import kotlinx.serialization.json.*
import org.lwjgl.glfw.GLFW.glfwPostEmptyEvent

fun digestHex(data: ByteArray) = MessageDigest.getInstance("SHA-256").digest(data).toHexString()

fun JsonObject.str(key: String) = getValue(key).jsonPrimitive.also {
    require(it.isString && it.content.isNotBlank()) { "Expected a string for $key" }
}.content

fun JsonObject.bool(key: String, fallback: Boolean = false): Boolean =
    get(key)?.jsonPrimitive?.let {
        require(!it.isString && it.booleanOrNull != null) { "Expected a boolean for $key" }
        it.boolean
    } ?: fallback

fun JsonObject.number(key: String, fallback: Float, range: ClosedFloatingPointRange<Float>): Float =
    get(key)?.jsonPrimitive?.let {
        require(!it.isString && it.floatOrNull?.let { f -> f in range } == true) { "$key must be in $range" }
        it.float
    } ?: fallback

fun JsonObject.integer(key: String, fallback: Int, range: IntRange): Int =
    get(key)?.jsonPrimitive?.let {
        require(!it.isString && it.intOrNull?.let { n -> n in range } == true) { "$key must be in $range" }
        it.int
    } ?: fallback

fun JsonObject.only(vararg allowed: String) {
    val unknown = keys - allowed.toSet()
    require(unknown.isEmpty()) { "Unknown field: ${unknown.first()}" }
}

fun valuesJson(values: Map<String, Float>) = buildJsonObject { values.forEach { (k,v) -> put(k,v) } }

// Hand the command to the owner of the GL context. No state is read from the HTTP thread.
class LocalApi(portHint: Int, private val token: String) : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", portHint), 12)
    val port = http.address.port
    private val workers = Executors.newFixedThreadPool(3) { Thread(it, "Viewer HTTP").apply { isDaemon = true } }
    private data class Task(val input: JsonObject, val reply: CompletableFuture<JsonObject>)
    private val queue = ArrayBlockingQueue<Task>(8)
    init {
        require(token.length >= 32)
        http.createContext("/v1", ::handle)
        http.executor = workers
        http.start()
    }
    fun publish(file: Path, ready: Path, protectedKey: String) {
        val data = buildJsonObject {
            put("port",port)
            put("pid",ProcessHandle.current().pid())
            put("key",protectedKey)
        }
        val tmp = Files.createTempFile(file.parent, "viewer-", ".tmp")
        Files.writeString(tmp,data.toString(),TRUNCATE_EXISTING)
        Files.move(tmp,file,java.nio.file.StandardCopyOption.REPLACE_EXISTING,java.nio.file.StandardCopyOption.ATOMIC_MOVE)
        Files.createFile(ready)
    }
    private fun handle(ex: HttpExchange) {
        ex.use {
            fun reply(code: Int, data: JsonObject) {
                val out = data.toString().toByteArray()
                ex.responseHeaders.add("Content-Type","application/json; charset=utf-8")
                ex.responseHeaders.add("Cache-Control","no-store")
                ex.sendResponseHeaders(code,out.size.toLong())
                ex.responseBody.write(out)
            }
            fun error(code: Int, msg: String) = reply(code,buildJsonObject { put("ok",false); put("error",msg.take(350)) })
            val h = ex.requestHeaders
            if (ex.requestMethod != "POST" || ex.requestURI.toString() != "/v1") return error(405,"POST /v1 required")
            val auth = h.getFirst("Authorization").orEmpty()
            if (h.containsKey("Origin") || h.getFirst("Host") != "127.0.0.1:$port" ||
                !MessageDigest.isEqual(auth.toByteArray(), "Bearer $token".toByteArray())) return error(403,"Unauthorized")
            if (h.getFirst("Content-Type")?.substringBefore(';')?.trim() != "application/json")
                return error(415, "JSON required")
            val bytes = ex.requestBody.readNBytes(1_048_577)
            if (bytes.size > 1_048_576) return error(413,"Request too large")
            val input = try { Json.parseToJsonElement(bytes.decodeToString(throwOnInvalidSequence = true)).jsonObject }
            catch (_: Exception) { return error(400,"Invalid JSON object") }
            val task = Task(input, CompletableFuture())
            if (!queue.offer(task)) return error(429,"Viewer busy")
            glfwPostEmptyEvent()
            val out = try { task.reply.get(50,TimeUnit.SECONDS) }
            catch (_: TimeoutException) { task.reply.cancel(false); return error(504,"Viewer timeout") }
            catch (e: ExecutionException) { return error(400,e.cause?.message ?: "Invalid request") }
            reply(200,buildJsonObject { put("ok",true); put("result",out) })
        }
    }
    fun drain(execute: (JsonObject) -> JsonObject) {
        repeat(8) {
            val task = queue.poll() ?: return
            if (!task.reply.isCancelled) {
                try { task.reply.complete(execute(task.input)) }
                catch (e: Exception) { task.reply.completeExceptionally(e) }
            }
        }
    }
    override fun close() {
        http.stop(1)
        workers.shutdownNow()
    }
}
