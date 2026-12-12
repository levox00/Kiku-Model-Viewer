import java.nio.file.Path
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.io.ByteArrayOutputStream
import javax.imageio.ImageIO
import kotlin.io.path.*

fun main() {
    val dir = Path.of("lab/viewer/assets").createDirectories()
    dir.resolve("mark.svg").writeText(Brand.svg()+"\n")
    check(ImageIO.write(Brand.icon(768,false),"png",dir.resolve("mark.png").toFile()))
    check(ImageIO.write(Brand.icon(256,true),"png",dir.resolve("icon.png").toFile()))
    val sizes = listOf(16,24,32,48,64,128,256)
    val data = sizes.map { size ->
        ByteArrayOutputStream().use { out ->
            check(ImageIO.write(Brand.icon(size,true),"png",out))
            out.toByteArray()
        }
    }
    var offset = 6 + 16 * sizes.size
    val file = ByteBuffer.allocate(offset + data.sumOf { it.size }).order(ByteOrder.LITTLE_ENDIAN)
    file.putShort(0).putShort(1).putShort(sizes.size.toShort())
    for ((i,size) in sizes.withIndex()) {
        file.put(size.toByte()).put(size.toByte()).putShort(0).putShort(1).putShort(32)
        file.putInt(data[i].size).putInt(offset)
        offset += data[i].size
    }
    data.forEach { file.put(it) }
    dir.resolve("icon.ico").writeBytes(file.array())
}
