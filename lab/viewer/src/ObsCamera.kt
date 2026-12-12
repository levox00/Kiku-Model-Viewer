import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.WString
import com.sun.jna.win32.StdCallLibrary
import java.lang.invoke.VarHandle
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlinx.serialization.json.*

// Interoperate with the installed 64-bit OBS DirectShow filter. No camera device is opened
// for capture. Layout: obsproject/obs-studio/plugins/win-dshow/shared-memory-queue.{h,c}.
private interface MappingApi : StdCallLibrary {
    fun CreateFileMappingW(file: Pointer, security: Pointer?, protect: Int, high: Int, size: Int, name: WString): Pointer?
    fun MapViewOfFile(handle: Pointer, access: Int, high: Int, offset: Int, bytes: Long): Pointer?
    fun UnmapViewOfFile(address: Pointer): Int
    fun CloseHandle(handle: Pointer): Int
}

private interface RegistryApi : StdCallLibrary {
    fun RegGetValueW(root: Pointer, key: WString, value: WString, flags: Int,
                     type: Pointer?, data: Pointer?, size: IntArray): Int
}

object VideoFormat {
    const val device = "OBS Virtual Camera"
    const val width = 1280
    const val height = 720
    const val fps = 30
    const val bytes = width * height * 3 / 2
}

// Offsets and sizes are constants owned by the producer. Never trust values in shared memory
// as pointers, indices or buffer lengths. All writes happen on the viewer's rendering thread.
class ObsQueue(private val memory: ByteBuffer) : AutoCloseable {
    companion object {
        const val header = 96             // 80-byte C struct rounded up to 32 bytes
        const val slot = 32 + VideoFormat.bytes
        const val size = header + 3 * slot
    }

    var frames = 0L
        private set
    init {
        require(memory.capacity() == size)
        memory.order(ByteOrder.LITTLE_ENDIAN)
        repeat(3) { memory.putInt(12 + it*4, header + it*slot) }
        memory.putInt(28, VideoFormat.width)
        memory.putInt(32, VideoFormat.height)
        memory.putLong(40, 10_000_000L / VideoFormat.fps)
        memory.putInt(8, 1) // starting
    }

    fun publish(frame: ByteBuffer, timestamp: Long) {
        val next = ++frames
        val index = next.toInt()
        val at = header + Integer.remainderUnsigned(index, 3)*slot
        memory.putInt(0, index)
        memory.putLong(at, timestamp)
        memory.put(at + 32, frame, 0, VideoFormat.bytes)
        VarHandle.releaseFence()
        memory.putInt(4, index)
        memory.putInt(8, 2) // ready
    }

    override fun close() {
        memory.putInt(8, 3) // stopping
        VarHandle.fullFence()
    }
}

class ObsCamera private constructor(
    private val api: MappingApi, private val handle: Pointer, private val address: Pointer,
    private val queue: ObsQueue
) : AutoCloseable {
    companion object {
        private const val instance = "CLSID\\{860BB310-5D01-11D0-BD3B-00A0C911CE86}\\Instance\\{A3FCE0F5-3493-419F-958A-ABA1250EC20B}"
        private const val period = 1_000_000_000L / VideoFormat.fps

        fun open(): ObsCamera {
            try {
                check(Native.POINTER_SIZE == 8) { "Windows x64 required" }
                val registry = Native.load("advapi32", RegistryApi::class.java)
                val hkcr = Pointer.createConstant(0x80000000.toInt().toLong())
                check(registry.RegGetValueW(hkcr, WString(instance), WString("FriendlyName"), 2,
                    null, null, IntArray(1)) == 0) { "OBS Virtual Camera is not installed" }
                val api = Native.load("kernel32", MappingApi::class.java)
                // Create atomically. ERROR_ALREADY_EXISTS also returns a handle. Never map or
                // initialize that handle, even if the other writer appears to have stopped.
                val handle = api.CreateFileMappingW(Pointer.createConstant(-1L), null, 4, 0,
                    ObsQueue.size, WString("OBSVirtualCamVideo"))
                val error = Native.getLastError()
                check(handle != null) { "Cannot open OBS camera (Windows $error)" }
                try {
                    check(error != 183) { "OBS Virtual Camera is in use" }
                    val address = checkNotNull(api.MapViewOfFile(handle, 2, 0, 0, ObsQueue.size.toLong())) {
                        "Cannot map OBS camera buffer"
                    }
                    try {
                        return ObsCamera(api, handle, address, ObsQueue(address.getByteBuffer(0, ObsQueue.size.toLong())))
                    } catch (e: Throwable) {
                        api.UnmapViewOfFile(address)
                        throw e
                    }
                } catch (e: Throwable) {
                    api.CloseHandle(handle)
                    throw e
                }
            } catch (e: LinkageError) {
                throw IllegalStateException("Windows camera support unavailable", e)
            }
        }
    }

    private val pixels = ByteBuffer.allocateDirect(VideoFormat.bytes)
    private var deadline = System.nanoTime()
    private var pending = true
    val frames get() = queue.frames
    fun waitSeconds() = (deadline - System.nanoTime()) / 1e9

    fun update(changed: Boolean, render: (ByteBuffer) -> Unit) {
        pending = pending || changed
        val now = System.nanoTime()
        if (now < deadline) return
        if (pending) {
            render(pixels)
            pending = false
        }
        // Keep the filter alive for a stationary model without rendering or reading it again.
        queue.publish(pixels, now)
        deadline = if (now - deadline >= period) now + period else deadline + period
    }

    override fun close() {
        queue.close()
        api.UnmapViewOfFile(address)
        api.CloseHandle(handle)
    }
}

fun cameraStatus(camera: ObsCamera?, error: String?) = buildJsonObject {
    put("device", VideoFormat.device)
    put("active", camera != null)
    put("width", VideoFormat.width)
    put("height", VideoFormat.height)
    put("fps", VideoFormat.fps)
    put("frames", camera?.frames ?: 0L)
    if (error != null) put("error", error)
}
