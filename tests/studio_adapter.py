"""Opt-in release test. Run with KIKU_TEST_MODEL set to a local export."""
import base64
import os
from pathlib import Path
import secrets
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import viewer


class StudioTest(unittest.TestCase):
    @unittest.skipUnless(os.environ.get("KIKU_TEST_MODEL"), "Set KIKU_TEST_MODEL first")
    def test_service(self):
        session = "bridge-" + secrets.token_hex(8)
        path = str(Path(os.environ["KIKU_TEST_MODEL"]).resolve(strict=True))
        state = viewer.start(path, session=session, service=True)
        try:
            self.assertFalse(state["visible"])
            self.assertFalse(state["camera"]["active"])
            self.assertEqual(state["runtime"], "rust")
            model = state["modelId"]

            def call(op, **fields):
                return viewer.request({"op": op, "modelId": model, **fields}, session=session)

            with self.assertRaises(RuntimeError):
                viewer.start(path, session=session, service=True)
            with self.assertRaises(ValueError):
                call("status", modelId="stale")
            self.assertIn("inputs", call("inspect", section="actions")["actions"])
            for side in [448, 896]:
                frame = call("frame", width=side, height=side, transparent=True)
                self.assertEqual(frame["modelId"], model)
                png = base64.b64decode(frame["png"], validate=True)
                self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
                self.assertEqual(struct.unpack(">II", png[16:24]), (side, side))
                self.assertEqual(png[25], 6)  # RGBA
            self.assertEqual(call("status")["pid"], state["pid"])
        finally:
            viewer.request({"op": "close"}, session=session)
        with self.assertRaises(RuntimeError):
            viewer.request({"op": "status"}, session=session)


if __name__ == "__main__":
    unittest.main()
