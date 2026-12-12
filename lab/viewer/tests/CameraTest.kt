import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Test the OBS wire layout without a registered filter, any device or a Windows session. */
fun main() {
    val memory = ByteBuffer.allocateDirect(ObsQueue.size).order(ByteOrder.LITTLE_ENDIAN)
    val pixels = ByteBuffer.allocateDirect(1280*720*3/2)
    ObsQueue(memory).use { writer ->
        check(memory.getInt(8) == 1 && memory.getInt(24) == 0)
        check(memory.getInt(28) == 1280 && memory.getInt(32) == 720)
        check(memory.getLong(40) == 333333L)
        val offsets = List(3) { memory.getInt(12+4*it) }
        check(offsets == listOf(96,1382528,2764960))
        check(offsets.last()+32+pixels.capacity() == memory.capacity())
        // A consumer cannot redirect the writer via the mapped header.
        memory.putInt(16,Int.MAX_VALUE)
        for (i in 1..7) {
            pixels.put(0, i.toByte())
            pixels.put(pixels.capacity()-1, (-i).toByte())
            writer.publish(pixels, 123L*i)
            val frame = offsets[i%3]
            check(memory.getInt(0) == i && memory.getInt(4) == i && memory.getInt(8) == 2)
            check(memory.getLong(frame) == 123L*i)
            check(memory.get(frame+32).toInt() == i)
            check(memory.get(frame+31+pixels.capacity()).toInt() == -i)
            check(pixels.position() == 0 && writer.frames == i.toLong())
        }
    }
    check(memory.getInt(8) == 3)
    println("OBS camera queue passed")
}
