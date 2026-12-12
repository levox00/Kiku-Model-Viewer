"""Local MCP transport and API contract tests. No viewer window or model required."""

import io
import json
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import Mock, call, patch

if __package__:
    from . import viewer_mcp as mcp
else:
    import viewer_mcp as mcp


def rpc(method, params=None, rid=1):
    msg = {"jsonrpc": "2.0", "method": method, "params": {} if params is None else params}
    if rid is not None:
        msg["id"] = rid
    return msg


def tool(op, rid=1, **args):
    return rpc("tools/call", {"name": "viewer_" + op, "arguments": args}, rid)


class ViewerMcpTests(unittest.TestCase):
    def setUp(self):
        self.viewer = Mock(spec=["request", "start"])
        self.viewer.request.return_value = {"modelId": "id", "name": "Prüfung"}
        self.viewer.start.return_value = {"modelId": "id"}
        self.server = mcp.Server(self.viewer, "dev")
        self.hello = rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                         "clientInfo": {"name": "test", "version": "1"}})
        self.init = self.server.dispatch(self.hello)

    def exchange(self, *messages):
        source = b"".join((m if isinstance(m, bytes) else mcp.encode(m).encode()) + b"\n" for m in messages)
        output = io.BytesIO()
        self.server.serve(io.BytesIO(source), output)
        return [json.loads(line) for line in output.getvalue().splitlines()]

    def test_handshake_and_catalog(self):
        self.assertEqual(self.init["result"]["protocolVersion"], "2024-11-05")
        self.server = mcp.Server(self.viewer, "dev")
        self.hello["params"]["protocolVersion"] = "unknown"
        rejected, hello, listed, pong = self.exchange(
            tool("status"), self.hello, rpc("notifications/initialized", rid=None),
            tool("pose", rid=None, values={"X": 1}), rpc("tools/list", rid="all"), rpc("ping", rid=0))
        self.assertEqual(rejected["error"]["code"], -32002)
        self.assertEqual(hello["result"]["protocolVersion"], mcp.PROTOCOLS[0])
        self.assertIn("tools", hello["result"]["capabilities"])
        self.assertEqual(listed["id"], "all")
        self.assertEqual({t["name"] for t in listed["result"]["tools"]}, set(mcp.TOOLS))
        self.assertEqual(pong["result"], {})
        self.assertEqual(pong["id"], 0)
        self.viewer.request.assert_not_called()

    def test_stdio_entrypoint_has_clean_framing_without_opening_a_window(self):
        frames = [self.hello, rpc("notifications/initialized", rid=None), rpc("tools/list", rid=2), rpc("ping", rid=3)]
        process = subprocess.run([sys.executable, mcp.__file__, "--session", "transport-test"],
                                 input="".join(mcp.encode(row) + "\n" for row in frames),
                                 text=True, capture_output=True, check=True, timeout=10)
        replies = [json.loads(row) for row in process.stdout.splitlines()]
        self.assertEqual([row["id"] for row in replies], [1, 2, 3])
        self.assertEqual(replies[0]["result"]["serverInfo"]["name"], "model-viewer")
        self.assertEqual(replies[0]["result"]["serverInfo"]["title"], mcp.TITLE)
        self.assertEqual(replies[1]["result"]["tools"], list(mcp.TOOLS.values()))

    def test_each_tool_routes_only_its_declared_operation_to_fixed_session(self):
        path = str(Path.cwd() / "Kopf Ä.model3.json")
        probes = {"status": {}, "open": {"path": path}, "inspect": {"section": "actions", "limit": 1},
                  "pose": {"values": {"ParamAngleX": -15.5}, "reset": True}, "track": {"values": {"FaceAngleX": 0}},
                  "motion": {"name": "test", "loop": False}, "expression": {"name": "A", "weight": 0.4},
                  "hotkey": {"name": "B"}, "playback": {"speed": 0.1, "physics": True, "time": 0},
                  "reset": {}, "stop": {}, "view": {"grid": True, "background": "#012abC"},
                  "layers": {"selected": ["Mesh"], "hidden": []},
                  "replay": {"frames": [{"values": {"X": 1}, "dt": 0.1}], "hashes": True}}
        self.assertEqual({"viewer_" + op for op in [*probes, "capture", "start"]}, set(mcp.TOOLS))
        answers = self.exchange(tool("start", path=path), *(tool(op, modelId="id", **p) for op, p in probes.items()))
        self.viewer.start.assert_called_once_with(path, session="dev")
        self.assertEqual(self.viewer.request.call_args_list,
                         [call({"op": op, "modelId": "id", **p}, session="dev") for op, p in probes.items()])
        for answer in answers[1:]:
            self.assertEqual(json.loads(answer["result"]["content"][0]["text"])["name"], "Prüfung")

    def test_capture_png_is_separate_and_optional(self):
        self.viewer.request.return_value = {"png": "iVBORw0KGgo=", "sha256": "fixture"}
        image, metadata = self.exchange(tool("capture", transparent=True), tool("capture", image=False, window=True))
        self.assertEqual(self.viewer.request.call_args_list,
                         [call({"op": "capture", "transparent": True}, session="dev"),
                          call({"op": "capture", "window": True}, session="dev")])
        text, png = image["result"]["content"]
        self.assertEqual(png, {"type": "image", "mimeType": "image/png", "data": "iVBORw0KGgo="})
        self.assertEqual(json.loads(text["text"]), {"sha256": "fixture"})
        self.assertEqual(metadata["result"]["content"], [text])

    def test_reject_bad_inputs_before_dispatch(self):
        invalid = [tool("open", path="relative.model3.json"),
                   tool("start", path=r"\\host\share\a.model3.json"), tool("start", path=str(Path.cwd() / "bad.exe")),
                   tool("status", session="bad/name"), tool("pose"), tool("pose", values={"X": True}),
                   tool("pose", values={"X": "1"}), tool("pose", values={"X": 0}, modelId=""),
                   tool("replay", frames=[{"dt": 0}]), tool("replay", frames=[{"values": {}}] * 121),
                   tool("replay", frames=[{"values": {}, "dt": -1}]), tool("capture", path="bad.png"),
                   tool("view", background="red"), tool("layers", selected=[1]), tool("expression", name="E", weight=2),
                   tool("playback", speed=0), tool("inspect", section="unknown"), tool("inspect", limit=251)]
        invalid.append(rpc("tools/call", {"name": "viewer_status", "arguments": {"op": "shutdown"}}))
        for answer in self.exchange(*invalid):
            self.assertTrue(answer["result"]["isError"])
        self.viewer.request.assert_not_called()
        self.viewer.start.assert_not_called()

    def test_failure_is_a_tool_result_and_recovery_works(self):
        self.viewer.request.side_effect = [RuntimeError("Mismatched model"), {"modelId": "new"}]
        rejected, status = self.exchange(tool("pose", values={"X": 1}, modelId="old"), tool("status"))
        self.assertTrue(rejected["result"]["isError"])
        self.assertEqual(rejected["result"]["content"][0]["text"], "Mismatched model")
        self.assertEqual(json.loads(status["result"]["content"][0]["text"]), {"modelId": "new"})

    def test_explicit_session_is_routed_once(self):
        first, invalid, last = self.exchange(tool("status", session="second"),
                                             tool("status", session="../x"), tool("status"))
        self.assertTrue(invalid["result"]["isError"])
        self.assertEqual(self.viewer.request.call_args_list, [
            call({"op": "status"}, session="second"), call({"op": "status"}, session="dev")])

    def test_bad_frames_do_not_desynchronize_stream(self):
        with patch.object(mcp, "MAX_LINE", 256):
            replies = self.exchange(b"!", b"\xff", b"[]" * 500, [], rpc("ping", rid=True),
                                    rpc("x"), rpc("tools/call", []), tool("shell"),
                                    rpc("tools/call", {"name": "viewer_status", "arguments": []}),
                                    b'{"a":1,"a":2}', b'{"a":NaN}', rpc("ping", rid="after"))
        self.assertEqual([r["error"]["code"] for r in replies[:-1]],
                         [-32700, -32700, -32600, -32600, -32600, -32601, -32602, -32602, -32602, -32700, -32700])
        self.assertEqual(replies[-1], {"id": "after", "result": {}, "jsonrpc": "2.0"})


if __name__ == "__main__":
    unittest.main()
