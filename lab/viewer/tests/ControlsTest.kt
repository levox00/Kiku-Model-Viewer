import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlinx.serialization.json.*

/** Offscreen interactions. An optional output directory enables visual inspection of the synthetic fixtures. */
fun main(args: Array<String>) {
    val sent = mutableListOf<JsonObject>()
    val ui = Controls { sent.add(it) }
    val names = listOf("ParamEyeLOpen", "ParamEyeROpen", "ParamEyeLSmile", "ParamEyeRSmile", "ParamMouthOpenY",
        "ParamMouthForm", "ParamCheek", "ParamAngleX", "ParamAngleY", "ParamAngleZ", "ParamEyeBallX")
    val params = buildJsonArray {
        repeat(33) { i ->
            addJsonObject {
                put("id", names.getOrElse(i) { "Parameter$i" })
                put("default", if (i < 2) 1 else 0)
                put("min", if (i >= 7) -30 else 0)
                put("max", if (i >= 7) 30 else 1)
            }
        }
    }
    val state = Json.parseToJsonElement("""{
        "name":"ApexRig.model3.json","drawables":32,"port":49721,"fps":60,
        "values":{"ParamEyeLOpen":0.8,"ParamAngleX":-12.6},
        "playback":{"playing":false,"time":0,"idle":false,"physics":true,"speed":1},
        "view":{"zoom":1,"mirror":false,"grid":true,"background":"#ECECEC"}
    }""").jsonObject
    val actions = Json.parseToJsonElement("""{"motions":["Motion:0"],"expressions":[],"physicsAvailable":true}""").jsonObject
    val many = Json.parseToJsonElement("""{"motions":["Look:0","Look:1"],"expressions":["Smile","Wink"]}""").jsonObject
    fun draw(width: Int = 340, height: Int = 800, info: JsonObject = actions, id: String? = null) {
        val result = ui.draw(width, height, state, info, params, null)
        check(result.type == BufferedImage.TYPE_INT_ARGB_PRE && result.width == width && result.height == height)
        if (id != null && args.isNotEmpty()) ImageIO.write(result, "png", File(args[0], "$id.png"))
    }
    fun click(x: Int, y: Int) {
        ui.pointer(x,y,true)
        ui.pointer(x,y,false)
    }
    fun expect(json: String) {
        check(sent.removeFirstOrNull() == Json.parseToJsonElement(json)) { "Expected $json" }
    }
    draw(id = "panel")
    click(38,128)
    expect("""{"op":"motion","name":"Motion:0","loop":true}""")
    click(140,173)
    expect("""{"op":"playback","physics":false}""")
    click(30,264) // Reading a parameter label must not change its value.
    check(sent.isEmpty())
    ui.pointer(20,283,true)
    ui.pointer(800,283,true)
    ui.pointer(-120,283,true)
    ui.pointer(-120,283,false)
    ui.pointer(220,283,false)
    for (v in listOf(0,1,0)) expect("""{"op":"pose","values":{"ParamEyeLOpen":$v.0}}""")
    ui.scroll(-300.0)
    draw()
    click(314,694)
    expect("""{"op":"pose","values":{"Parameter32":30.0}}""")
    click(272,730)
    expect("""{"op":"save"}""")
    click(76,730)
    expect("""{"op":"view","mirror":true}""")
    click(302,234)
    expect("""{"op":"reset"}""")
    ui.scroll(300.0)
    draw(324,540,many,"compact")
    click(112,105)
    draw(324,540,many,"dropdown")
    click(120,174)
    expect("""{"op":"motion","name":"Look:1","loop":true}""")
    draw(324,540,many)
    click(120,185)
    draw(324,540,many)
    click(120,232)
    expect("""{"op":"expression","name":"Smile","active":true}""")
    draw(324,540,JsonObject(emptyMap()))
    click(35,104)
    expect("""{"op":"playback","idle":true}""")
    ui.pointer(20,240,true)
    expect("""{"op":"pose","values":{"ParamEyeLOpen":0.0}}""")
    // A model switch must release a previously captured slider.
    val other = JsonObject(state + ("modelId" to JsonPrimitive("other")))
    ui.draw(324,540,other,actions,params,null)
    ui.pointer(180,240,true)
    ui.pointer(180,240,false)
    check(sent.isEmpty())
    for (height in listOf(540,800)) {
        val y = height - (if (height < 680) 78 else 92) - 23
        for (active in listOf(false,true)) {
            val status = JsonObject(other + ("camera" to buildJsonObject { put("active", active) }))
            ui.draw(340,height,status,actions,params,null)
            ui.pointer(285,y,true)
            ui.pointer(295,y,true) // holding the mouse must never toggle twice
            ui.pointer(295,y,false)
            expect("""{"op":"camera","modelId":"other","enabled":${!active}}""")
            check(sent.isEmpty())
        }
    }
    println("Controls passed")
}
