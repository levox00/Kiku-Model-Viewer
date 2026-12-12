import java.nio.file.Path
import kotlin.io.path.*
import kotlin.math.abs
import kotlinx.serialization.json.*
import org.umamo.format.moc3.Moc3
import org.umamo.interop.moc3.`import`.Moc3Import
import org.umamo.runtime.model.Parameter
import org.umamo.runtime.model.ParameterId
import org.umamo.runtime.model.PuppetModel

private fun json(text: String) = Json.parseToJsonElement(text.removePrefix("\uFEFF")).jsonObject
private fun Playback.send(s: String) = command(json(s))
private fun Map<String, Float>.expect(id: String, expected: Float) {
    val actual = getValue(id)
    check(abs(actual - expected) < 0.00001f) { "$id: $actual, expected $expected" }
}

private fun synthetic() {
    val axes = listOf("ParamAngleX", "b", "c", "d").map { Parameter(ParameterId(it), it, -1f, 1f, 0f) }
    val model = PuppetModel(axes, emptyList(), emptyList(), emptyList(), emptyList(), null)
    val refs = json("""{"Motions":{"Motion":[{"File":"Test.motion3.json"}]},
        "Expressions":[{"Name":"Smile","File":"Smile.exp3.json"}],"Physics":"missing.physics3.json"}""")
    val vts = json("""{"Hotkeys":[{"Name":"Toggle","Action":"ToggleExpression","File":"Smile.exp3.json"}]}""")
    val p = Playback(model, refs, vts) { file ->
        when (file) {
            "Test.motion3.json" -> """{"Meta":{"Duration":1.0},"Curves":[
                {"Target":"Parameter","Id":"ParamAngleX","Segments":[0,0,0,1,1]},
                {"Target":"Parameter","Id":"b","Segments":[0,0,1,0.2,1,0.8,1,1,0]},
                {"Target":"Parameter","Id":"c","Segments":[0,0,2,1,1]},
                {"Target":"Parameter","Id":"d","Segments":[0,0,3,1,1]}
            ]}"""
            "Smile.exp3.json" -> """{"Parameters":[{"Id":"ParamAngleX","Value":0.4},
                {"Id":"b","Value":0,"Blend":"Multiply"},{"Id":"d","Value":0,"Blend":"Overwrite"}]}"""
            else -> error("Missing optional sidecar")
        }
    }
    check(!p.info().getValue("physicsAvailable").jsonPrimitive.boolean && p.info().getValue("warnings").jsonArray.size == 1)
    p.send("""{"op":"motion","name":"Test","loop":true}""")
    val half = p.step(0.5f)
    half.expect("ParamAngleX", 0.5f)
    half.expect("b", 0.75f)
    half.expect("c", 0f)
    half.expect("d", 1f)
    p.send("""{"op":"expression","name":"Smile","weight":0.5}""")
    val blend = p.step(0f)
    blend.expect("ParamAngleX", 0.7f)
    blend.expect("b", 0.375f)
    blend.expect("d", 0.5f)
    p.send("""{"op":"hotkey","name":"Toggle"}""")
    check(p.step(0f) == half)
    p.send("""{"op":"playback","speed":2}""")
    p.step(0.375f).expect("ParamAngleX", 0.25f)
    val snapshot = p.status()
    val rejected = listOf(
        """{"op":"pose","reset":true,"values":{"b":1,"d":2}}""",
        """{"op":"pose","values":{"b":"1"}}""",
        """{"op":"track","values":{"FaceAngleX":10,"bad":1}}""",
        """{"op":"playback","time":2,"speed":1}""",
        """{"op":"playback","idle":true,"physics":true}""",
        """{"op":"expression","name":"Smile","weight":2}""",
        """{"op":"motion","name":"Missing"}"""
    )
    for (bad in rejected) {
        check(runCatching { p.send(bad) }.isFailure)
        check(p.status() == snapshot)
        p.step(0f).expect("ParamAngleX", 0.25f)
    }
    p.send("""{"op":"track","values":{"FaceAngleX":-15}}""")
    p.step(0f).expect("ParamAngleX", -0.5f)
    p.send("""{"op":"pose","values":{"d":0.2}}""")
    check(!p.running)
    p.step(0.1f).expect("ParamAngleX", -0.5f)
    p.send("""{"op":"reset"}""")
    p.send("""{"op":"playback","idle":true}""")
    check(p.step(0.4f) != p.step(0.4f))
    p.send("""{"op":"stop"}""")
    check(!p.running && p.step(0f).values.all { it == 0f })
    val profile = json("""{"FileReferences":{"IdleAnimation":"Idle.motion3.json"},
        "Hotkeys":[{"Name":"Enable","Action":"ToggleExpression","File":"Smile.exp3.json"},
                   {"Name":"Unrelated","Action":"ToggleExpression","File":"other.json"}]}""")
    val standalone = Playback(model, json("{}"), profile) { file ->
        when (file) {
            "Idle.motion3.json" -> """{"Meta":{"Duration":1},"Curves":[{"Target":"Parameter","Id":"d","Segments":[0,0,0,1,1]}]}"""
            "Smile.exp3.json" -> """{"Parameters":[{"Id":"c","Value":0.4}]}"""
            else -> throw AssertionError("Unexpected action file $file")
        }
    }
    standalone.send("""{"op":"playback","idle":true}""")
    standalone.send("""{"op":"hotkey","name":"Enable"}""")
    standalone.step(0.4f).run { expect("d", 0.4f); expect("c", 0.4f) }
    check(standalone.info().getValue("warnings").jsonArray.size == 1)
    println("Playback controls, four segment types, three blends, idle, tracking and atomic rejection passed")
}

fun main() { synthetic() }
