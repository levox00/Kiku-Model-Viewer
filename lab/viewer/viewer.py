"""Build, launch and drive the local development viewer. Python standard library only."""
import argparse
import base64
import ctypes
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[1]
RUNTIME = PROJECT / "research/runtime"
COMPILER = Path(os.getenv("KIKU_KOTLIN_LIB", RUNTIME / "kotlin-2.4.10/kotlinc/lib"))
LIB = Path(os.getenv("KIKU_VIEWER_JARS", RUNTIME / "psd2live-3.9.0/jars"))
BUILD = HERE / ".build"
ROOT = HERE / ".run"
NAME = json.loads((HERE / "brand.json").read_bytes())["name"]
# Keep the Lab adapter separate from the desktop distribution. No Compose, editor or Ktor startup.
JARS = ("kotlin-stdlib-", "kotlinx-serialization-core-jvm-", "kotlinx-serialization-json-jvm-",
        "umamo-e", "psd2live-3.", "lwjgl-", "aircompressor-", "kotlinx-collections-immutable-jvm-",
        "okio-jvm-", "kotlinx-datetime-jvm-", "jdom-", "kotlin-reflect-", "motion-", "jna-")


def java():
    candidates = []
    if os.getenv("JAVA_HOME"):
        candidates.append(Path(os.environ["JAVA_HOME"]) / "bin/java.exe")
    if shutil.which("java"):
        candidates.append(Path(shutil.which("java")))
    for path in candidates:
        if path.is_file():
            return path
    raise RuntimeError("JDK 21 required. Set JAVA_HOME to the existing JDK.")


def build(*, tests=False):
    libs = sorted(p for p in LIB.glob("*.jar") if p.name.startswith(JARS))
    sources = sorted((HERE / "src").glob("*.kt"))
    if tests:
        sources.extend(sorted((HERE / "tests").glob("*.kt")))
    if not sources or not COMPILER.is_dir() or not libs:
        raise RuntimeError("Viewer sources, Kotlin 2.4.10 and local PSD2Live 3.9.0 jars are required.")
    digest = hashlib.sha256()
    for path in [Path(__file__), *sources, *libs]:
        digest.update(path.name.encode())
        if path.suffix == ".jar":
            digest.update(str(path.stat().st_mtime_ns).encode())
        else:
            digest.update(path.read_bytes())
    BUILD.mkdir(exist_ok=True)
    artifact = BUILD / ("viewer-" + digest.hexdigest()[:16] + ".jar")
    cp = os.pathsep.join(map(str, libs))
    if not artifact.is_file():
        with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
            args = Path(tmp) / "build.args"
            jar = Path(tmp) / "viewer.jar"
            lines = ["-no-stdlib", "-no-reflect", "-jvm-target", "21", "-classpath", cp, "-d", jar, *sources]
            args.write_text("".join('"' + str(s).replace("\\", "/") + '"\n' for s in lines), "utf-8")
            cmd = [java(), "-cp", str(COMPILER / "*"), "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler", "@" + str(args)]
            result = subprocess.run(cmd, cwd=PROJECT, stdout=sys.stderr, timeout=120)
            if result.returncode:
                raise RuntimeError("Viewer compilation failed.")
            if not artifact.exists():
                jar.replace(artifact)
    return str(artifact) + os.pathsep + cp


def _session_file(session):
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}", session):
        raise ValueError("Invalid session name")
    ROOT.mkdir(mode=0o700, exist_ok=True)
    return ROOT / ("session-" + session + ".json")


def _protect(data, decrypt=False):
    """Protect the temporary bearer with the signed-in Windows account (DPAPI)."""
    if os.name != "nt":
        return data  # stored inside a 0700 per-user directory on POSIX

    class Blob(ctypes.Structure):
        _fields_ = [("length", ctypes.c_uint32), ("data", ctypes.c_void_p)]

    source = Blob(len(data), ctypes.cast(ctypes.c_char_p(data), ctypes.c_void_p))
    dest = Blob()
    api = ctypes.windll.crypt32
    operation = api.CryptUnprotectData if decrypt else api.CryptProtectData
    if not operation(ctypes.byref(source), None, None, None, None, 1, ctypes.byref(dest)):
        raise OSError("Session token unavailable for this account")
    try:
        return ctypes.string_at(dest.data, dest.length)
    finally:
        ctypes.windll.kernel32.LocalFree(ctypes.c_void_p(dest.data))


def request(payload: dict, *, session: str = "default") -> dict:
    file = _session_file(session)
    if not file.is_file():
        raise RuntimeError(f"No viewer session '{session}'. Start a model first.")
    data = json.loads(file.read_bytes())
    token = _protect(base64.b64decode(data["key"], validate=True), True).decode("ascii")
    conn = http.client.HTTPConnection("127.0.0.1", int(data["port"]), timeout=3)
    try:
        conn.connect()
        conn.sock.settimeout(60)
        conn.request("POST", "/v1", json.dumps(payload, allow_nan=False).encode(), {
            "Content-Type": "application/json", "Authorization": "Bearer " + token})
        reply = json.loads(conn.getresponse().read())
    finally:
        conn.close()
    if not reply.get("ok"):
        raise ValueError(reply.get("error", "Viewer error"))
    return reply["result"]


def _local(path):
    if str(path).startswith(("\\\\", "//")):
        raise ValueError("Only local model paths are supported")
    p = Path(path).resolve(strict=True)
    if str(p).startswith(("\\\\", "//")):
        raise ValueError("Network shares are not allowed")
    return p


def start(path: str, *, session: str = "default", roots=(), port=0, size=(1180, 800),
          observer=False, service=False) -> dict:
    if not isinstance(service, bool):
        raise ValueError("service must be a boolean")
    file = _session_file(session)
    model = _local(path)
    if not model.is_file() or not model.name.lower().endswith(".model3.json"):
        raise ValueError("Select an exported .model3.json file")
    allowed = [_local(r) for r in roots] or [model.parent]
    if not any(model.is_relative_to(r) for r in allowed) or not all(r.is_dir() for r in allowed):
        raise ValueError("Model must be inside an allowed directory")
    if not 0 <= port <= 65535 or not 740 <= size[0] <= 3840 or not 540 <= size[1] <= 2160:
        raise ValueError("Invalid port or window size")
    if file.exists():
        try:
            current = request({"op": "status"}, session=session)
        except (ConnectionRefusedError, FileNotFoundError):
            pass
        else:
            if (Path(current["path"]) == model and (not observer or current.get("observer"))
                    and current.get("service", False) == service):
                return current
            raise ValueError("Session already running. Use open or another session.")
    cp = build()
    executable = java()
    if (executable.parent / "javaw.exe").is_file():
        executable = executable.parent / "javaw.exe"
    token = secrets.token_urlsafe(32)
    protected = base64.b64encode(_protect(token.encode())).decode()
    ready = ROOT / (uuid.uuid4().hex + ".ready")
    log = ROOT / (session + ".log")
    cmd = [executable, "-Xms24m", "-Xmx768m", "-XX:+UseG1GC", "-Djava.awt.headless=true",
           "-cp", cp, "ViewerKt", str(model), str(file), str(ready), str(port),
           str(size[0]), str(size[1]), session, str(observer).lower(), str(service).lower(), *map(str, allowed)]
    with log.open("ab") as out:
        proc = subprocess.Popen(cmd, cwd=PROJECT, stdin=subprocess.PIPE, stdout=out, stderr=out,
                                start_new_session=True, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        proc.stdin.write((token + "\n" + protected + "\n").encode())
        proc.stdin.close()
    for _ in range(600):
        if ready.exists():
            ready.unlink()
            return request({"op": "status"}, session=session)
        if proc.poll() is not None:
            tail = log.read_bytes()[-1400:].decode("utf-8", "replace")
            raise RuntimeError(f"Viewer exited ({proc.returncode}). {tail}")
        time.sleep(0.1)
    proc.terminate()
    raise RuntimeError(f"Viewer timed out. Check {log}")


def launch_file(path=None):
    """Explicit desktop launch. A different package always gets an independent window."""
    if not path:
        picker = """
        Add-Type -AssemblyName System.Windows.Forms
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
        $d = New-Object System.Windows.Forms.OpenFileDialog
        $d.Title = $env:VIEWER_PICKER_TITLE
        $d.Filter = 'Live2D Runtime (*.model3.json)|*.model3.json'
        if ($d.ShowDialog() -eq 'OK') { [Console]::Write($d.FileName) }
        $d.Dispose()
        """
        path = subprocess.check_output(["powershell.exe", "-NoProfile", "-STA", "-Command", picker],
                                       env={**os.environ, "VIEWER_PICKER_TITLE": NAME},
                                       creationflags=subprocess.CREATE_NO_WINDOW).decode("utf-8-sig")
        if not path:
            return
    session = "default"
    if _session_file(session).exists():
        session = "local-" + uuid.uuid4().hex[:8]
    state = start(path, session=session)
    print(f"{state['app']} / {session} / 127.0.0.1:{state['port']}")


def main():
    parser = argparse.ArgumentParser(description=f"{NAME} — {__doc__}")
    parser.add_argument("--session", default="default")
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("build")
    sub.add_parser("launch", help="Pick a model or drop a model file on the desktop launcher").add_argument("path", nargs="?")
    sub.add_parser("test", help="Run offline checks")
    sub.add_parser("mark", help="Render the formula to SVG and PNG assets")
    launch = sub.add_parser("start")
    launch.add_argument("path")
    launch.add_argument("--root", action="append", default=[])
    launch.add_argument("--port", type=int, default=0)
    launch.add_argument("--observer", action="store_true", help="Fixed-size window controlled by API only")
    launch.add_argument("--service", action="store_true", help="Start hidden. Closing the optional window hides it.")
    launch.add_argument("--size", type=int, nargs=2, default=[1180, 800], metavar=("WIDTH", "HEIGHT"))
    call = sub.add_parser("call", help="JSON object or - for stdin")
    call.add_argument("json")
    snap = sub.add_parser("capture")
    snap.add_argument("out", type=Path)
    snap.add_argument("--transparent", action="store_true")
    snap.add_argument("--window", action="store_true")
    for verb in ("status", "inspect", "reset", "stop", "close"):
        sub.add_parser(verb)
    args = parser.parse_args()
    if args.action == "launch":
        launch_file(args.path)
        return
    if args.action == "build":
        print(build().split(os.pathsep)[0])
        return
    if args.action in ("test", "mark"):
        runner = [java(), "-Djava.awt.headless=true", "-cp", build(tests=True)]
        if args.action == "mark":
            subprocess.run([*runner, "MarkKt"], cwd=PROJECT, check=True)
            return
        subprocess.run([*runner, "ControlsTestKt"], cwd=PROJECT, check=True)
        subprocess.run([*runner, "CameraTestKt"], cwd=PROJECT, check=True)
        subprocess.run([*runner, "PlaybackTestKt"], cwd=PROJECT, check=True)
        subprocess.run([sys.executable, "-m", "unittest", "-v", "lab.viewer.test_mcp"], cwd=PROJECT, check=True)
        subprocess.run(["node", "--test", HERE / "test_viewer_session.mjs"], cwd=PROJECT, check=True)
        return
    if args.action == "start":
        result = start(args.path, session=args.session, roots=args.root, port=args.port, size=args.size,
                       observer=args.observer, service=args.service)
    else:
        body = {"op": args.action}
        if args.action == "call":
            body = json.loads(args.json if args.json != "-" else sys.stdin.read())
        elif args.action == "capture":
            body.update(transparent=args.transparent, window=args.window)
        result = request(body, session=args.session)
        if args.action == "capture":
            png = base64.b64decode(result.pop("png"), validate=True)
            with args.out.open("xb") as target:
                target.write(png)
            result["out"] = str(args.out)
    print(json.dumps(result, indent=2, ensure_ascii=True))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
