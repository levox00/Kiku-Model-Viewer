"""Local model viewer MCP server. Run with Python over stdio."""

import argparse
import json
import math
import re
import sys
from pathlib import Path


TITLE = json.loads(Path(__file__).with_name("brand.json").read_bytes())["name"]
PROTOCOLS = ("2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05")
MAX_LINE = 2 * 1024 * 1024
TYPES = {"object": (dict,), "array": (list,), "number": (int, float),
         "integer": (int,), "boolean": (bool,), "string": (str,)}
STRING = {"type": "string", "minLength": 1}
NUMBER = {"type": "number"}
BOOL = {"type": "boolean"}
IDS = {"type": "array", "items": STRING}
VALUES = {"type": "object", "additionalProperties": NUMBER}
PATH = {**STRING, "description": "Absolute local path to an authorized .model3.json export."}
FRAME = {"type": "object", "additionalProperties": False, "required": ["values"],
         "properties": {"values": VALUES, "dt": {**NUMBER, "minimum": 0, "maximum": 1, "default": 0}}}
OFFSET = {**NUMBER, "minimum": -32768, "maximum": 32768}


def tool(op, description, fields=None, required=()):
    properties = dict(fields or {})
    properties["session"] = {**STRING, "pattern": "^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$",
                             "description": "Optional separate viewer window, e.g. test1."}
    if op != "start":
        properties["modelId"] = {**STRING, "description": "Require this current model ID from viewer_status."}
    return {
        "name": "viewer_" + op,
        "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": list(required),
                        "additionalProperties": False},
        "annotations": {"readOnlyHint": op in ("status", "inspect", "capture"), "openWorldHint": False},
    }


TOOLS = {t["name"]: t for t in (
    tool("status", "Read the viewer session, model ID, playback and optional local virtual camera status."),
    tool("start", "Start a separate local viewer on an authorized export. Use a unique session for a test.",
         {"path": PATH, "observer": {**BOOL, "description": "Fixed-size visible API-only window."}}, ["path"]),
    tool("open", "Switch to an export inside this session's allowed root.", {"path": PATH}, ["path"]),
    tool("inspect", "Find parameter IDs, ranges, drawables, tracking inputs and playable actions.",
         {"section": {"type": "string", "enum": ["all", "parameters", "drawables", "actions"]},
          "filter": {"type": "string"}, "offset": {"type": "integer", "minimum": 0},
          "limit": {"type": "integer", "minimum": 1, "maximum": 250, "default": 60}}),
    tool("pose", "Set model parameters together, e.g. values={\"ParamAngleX\":15}. Use reset=true to start neutral.",
         {"values": VALUES, "reset": BOOL}, ["values"]),
    tool("track", "Inject tracking inputs, e.g. values={\"FaceAngleX\":15}.",
         {"values": VALUES}, ["values"]),
    tool("motion", "Play a named motion from viewer_inspect.", {"name": STRING, "loop": BOOL}, ["name"]),
    tool("expression", "Blend a named expression. Send active=false to remove it.",
         {"name": STRING, "active": BOOL, "weight": {**NUMBER, "minimum": 0, "maximum": 1}}, ["name"]),
    tool("hotkey", "Run a named TriggerAnimation or ToggleExpression action.", {"name": STRING}, ["name"]),
    tool("playback", "Pause, resume, seek in seconds, set speed or toggle idle and physics.",
         {"playing": BOOL, "time": {**NUMBER, "minimum": 0}, "speed": {**NUMBER, "minimum": 0.1, "maximum": 4},
          "physics": BOOL, "idle": BOOL}),
    tool("stop", "Clear motion and idle. Keep manual pose, expressions and physics."),
    tool("reset", "Restore neutral pose and clear motion, expressions and physics."),
    tool("view", "Frame the model. Fit resets transform. Zoom is relative to fit, x/y in pixels right/down, rotation in degrees.",
         {"zoom": {**NUMBER, "minimum": 0.1, "maximum": 12}, "x": OFFSET, "y": OFFSET,
          "rotation": {**NUMBER, "minimum": -360, "maximum": 360}, "mirror": BOOL, "fit": BOOL,
          "grid": BOOL, "background": {"type": "string", "pattern": "^#[a-fA-F0-9]{6}$"}}),
    tool("layers", "Hide or highlight drawable IDs. Use empty arrays to clear.",
         {"hidden": IDS, "selected": IDS}),
    tool("replay", "Apply ordered parameter frames with dt in seconds and read back each frame.",
         {"frames": {"type": "array", "items": FRAME, "minItems": 1, "maxItems": 120},
          "hashes": {**BOOL, "default": False}}, ["frames"]),
    tool("capture", "Read a PNG and hash. Choose transparent for a cutout or window to include viewer controls. "
         "Set image=false for metadata only.",
         {"image": {**BOOL, "default": True}, "transparent": {**BOOL, "default": False},
          "window": {**BOOL, "default": False}}),
)}


def validate(value, spec, key="arguments"):
    """Check the small JSON Schema subset used by the tools before dispatch."""
    kind = spec["type"]
    if type(value) not in TYPES[kind]:
        raise ValueError(f"{key} must be {kind}")
    if kind == "object":
        for name in spec.get("required", ()):
            if name not in value:
                raise ValueError(f"{key}.{name} is required")
        for name, child in value.items():
            field = spec.get("properties", {}).get(name, spec["additionalProperties"])
            if field is False:
                raise ValueError(f"Unknown field {key}.{name}")
            validate(child, field, f"{key}.{name}")
    elif kind == "array":
        if not spec.get("minItems", 0) <= len(value) <= spec.get("maxItems", math.inf):
            raise ValueError(f"{key} must contain {spec['minItems']} to {spec['maxItems']} entries")
        for i, child in enumerate(value):
            validate(child, spec["items"], f"{key}[{i}]")
    elif kind == "string":
        if len(value) < spec.get("minLength", 0) or ("pattern" in spec and not re.fullmatch(spec["pattern"], value)):
            raise ValueError(f"Invalid {key}")
        if "enum" in spec and value not in spec["enum"]:
            raise ValueError(f"{key} must be one of {spec['enum']}")
    elif kind in ("integer", "number"):
        if not math.isfinite(value) or not spec.get("minimum", -math.inf) <= value <= spec.get("maximum", math.inf):
            raise ValueError(f"{key} must be finite and in [{spec.get('minimum', '-inf')}, {spec.get('maximum', 'inf')}]")


def error(request_id, code, message):
    return {"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": message}}


def encode(value):
    return json.dumps(value, separators=(",", ":"), allow_nan=False)


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("Duplicate JSON field")
    return fields


def invalid_constant(_):
    raise ValueError("Non-JSON numeric constant")


def call(viewer, session, name, args):
    validate(args, TOOLS[name]["inputSchema"])
    op = name.removeprefix("viewer_")
    if op in ("start", "open"):
        path = args["path"]
        if not Path(path).is_absolute() or not path.lower().endswith(".model3.json") or path.replace("\\", "/").startswith("//"):
            raise ValueError("Expected an absolute local .model3.json path")
    payload = {"op": op, **args}
    session = payload.pop("session", session)
    include_image = payload.pop("image", True)
    if op == "start":
        opts = {"observer": True} if args.get("observer") else {}
        result = viewer.start(args["path"], session=session, **opts)
    else:
        result = viewer.request(payload, session=session)
    content = []
    if op == "capture":
        result = dict(result)
        png = result.pop("png", None)
        if include_image:
            if not isinstance(png, str) or not png:
                raise ValueError("No PNG returned by viewer")
            content.append({"type": "image", "data": png, "mimeType": "image/png"})
    return {"content": [{"type": "text", "text": encode(result)}, *content]}


class Server:
    def __init__(self, viewer, session):
        self.viewer = viewer
        self.session = session
        self.initialized = False

    def dispatch(self, msg):
        if not isinstance(msg, dict) or msg.get("jsonrpc") != "2.0" or not isinstance(msg.get("method"), str):
            return error(None, -32600, "Invalid Request")
        if "id" not in msg:  # Includes notifications/initialized. Never execute tool notifications.
            return None
        rid, method, params = msg["id"], msg["method"], msg.get("params", {})
        if type(rid) not in (str, int):
            return error(None, -32600, "Invalid request ID")
        if not isinstance(params, dict):
            return error(rid, -32602, "Expected object params")
        if method == "initialize":
            version = params.get("protocolVersion")
            if not isinstance(version, str):
                return error(rid, -32602, "Missing protocolVersion")
            self.initialized = True
            result = {
                "protocolVersion": version if version in PROTOCOLS else PROTOCOLS[0],
                "serverInfo": {"name": "model-viewer", "title": TITLE, "version": "1.0.0"},
                "capabilities": {"tools": {"listChanged": False}},
                "instructions": "Use viewer_status first. Inspect IDs before posing. Pass modelId to guard against model changes.",
            }
        elif method == "ping":
            result = {}
        elif not self.initialized:
            return error(rid, -32002, "Initialize this session first")
        elif method == "tools/list":
            result = {"tools": list(TOOLS.values())}
        elif method == "tools/call":
            name = params.get("name")
            if not isinstance(name, str) or name not in TOOLS:
                return error(rid, -32602, "Unknown viewer tool")
            args = params.get("arguments", {})
            if not isinstance(args, dict):
                return error(rid, -32602, "Expected object arguments")
            try:
                result = call(self.viewer, self.session, name, args)
            except (OSError, ValueError, OverflowError, RuntimeError) as exc:
                result = {"isError": True, "content": [{"type": "text", "text": str(exc)}]}
        else:
            return error(rid, -32601, "Method not found")
        return {"jsonrpc": "2.0", "id": rid, "result": result}

    def serve(self, source, sink):
        while raw := source.readline(MAX_LINE + 1):
            if len(raw) > MAX_LINE:
                while raw and not raw.endswith(b"\n"):
                    raw = source.readline(MAX_LINE + 1)
                reply = error(None, -32600, "Frame too large")
            else:
                try:
                    msg = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_fields, parse_constant=invalid_constant)
                except (ValueError, RecursionError):
                    reply = error(None, -32700, "Parse error")
                else:
                    try:
                        reply = self.dispatch(msg)
                    except Exception:
                        # Do not leak stack traces, environment or transport details to clients.
                        reply = error(msg.get("id") if isinstance(msg, dict) else None, -32603, "Internal error")
            if reply is not None:
                sink.write((encode(reply) + "\n").encode("utf-8"))
                sink.flush()


if __name__ == "__main__":
    if __package__:
        from . import viewer
    else:
        import viewer
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--session", default="default")
    try:
        Server(viewer, parser.parse_args().session).serve(sys.stdin.buffer, sys.stdout.buffer)
    except BrokenPipeError:
        pass
