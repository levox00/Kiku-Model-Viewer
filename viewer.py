"""Optional Kiku Studio entry point. Rendering and control run in Rust."""
import atexit
import json
from pathlib import Path
import queue
import re
import subprocess
import sys
import threading

_lock = threading.RLock()
_children = {}


def _reader(stream, replies):
    try:
        while line := stream.readline(96 * 1024 * 1024 + 1):
            if not line.endswith(b"\n"):
                break
            replies.put(line)
    finally:
        replies.put(None)


def _dispose(session):
    process, _ = _children.pop(session)
    try:
        process.stdin.close()  # EOF stops this child, including its camera.
    except OSError:
        pass
    try:
        process.wait(timeout=4)
    except subprocess.TimeoutExpired:
        process.terminate()
        process.wait(timeout=4)
    finally:
        process.stdout.close()


def start(path, *, session, service=False):
    """Start a new service owned by this Studio instance."""
    if not service or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}", session):
        raise ValueError("A named Studio service session is required")
    model = Path(path)
    if not model.is_absolute() or str(model).startswith(("\\\\", "//")):
        raise ValueError("Expected a local absolute model path")
    name = "kiku-model-viewer.exe" if sys.platform == "win32" else "kiku-model-viewer"
    exe = Path(__file__).resolve().parent / "target" / "release" / name
    if not exe.is_file():
        raise FileNotFoundError("Run cargo build --locked --release in the viewer repository first")
    with _lock:
        if session in _children:
            raise RuntimeError("Studio session already running")
        process = subprocess.Popen(
            [exe, "start", model, "--session", session, "--service", "--studio-pipe"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        replies = queue.SimpleQueue()
        _children[session] = (process, replies)
        try:
            threading.Thread(target=_reader, args=(process.stdout, replies), daemon=True).start()
            state = request({"op": "status"}, session=session)
            if (state["pid"] != process.pid or state["session"] != session
                    or not state["modelId"] or not state["service"]):
                raise RuntimeError("Unexpected Studio service")
            return state
        except BaseException:
            if session in _children:
                _dispose(session)
            raise


def request(payload, *, session):
    """Exchange one JSON line with the child. Never adopt an unrelated session."""
    message = json.dumps(payload, allow_nan=False, separators=(",", ":")).encode() + b"\n"
    if len(message) > 1024 * 1024:
        raise ValueError("Viewer request too large")
    with _lock:
        if session not in _children:
            raise RuntimeError("Studio service is not running")
        process, replies = _children[session]
        try:
            process.stdin.write(message)
            process.stdin.flush()
            line = replies.get(timeout=45)
            if line is None:
                raise RuntimeError("Viewer exited without a reply")
            response = json.loads(line)
        except BaseException:
            _dispose(session)
            raise
        if not response["ok"]:
            raise ValueError(response["error"])
        if payload["op"] == "close":
            _dispose(session)
        return response["result"]


@atexit.register
def _shutdown():
    with _lock:
        for session in list(_children):
            _dispose(session)
