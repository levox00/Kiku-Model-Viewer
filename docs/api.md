# Local viewer API

[Viewer](../README.md) · [Kiku Discord Studio](https://github.com/levox00/Kiku) · [Kiku-Waifu](https://github.com/levox00/Kiku-Waifu) · [Kotlin implementation](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)

The CLI, MCP tools and HTTP requests drive the same model in a named viewer session. Use a separate session for each model under test. Choose an authorized local `.model3.json` export, including its mesh data, textures and sidecars. The viewer reads the package locally.

## First run

These examples assume the built executable is on your PATH. In PowerShell, replace the example package with your own, then run the first command in a dedicated terminal.

~~~powershell
kiku-model-viewer start .\models\Example.model3.json --session preview
~~~

The process owns the session until it exits. Use `--observer` for a viewer controlled through the API or `--service` to start hidden. The default port is chosen automatically. To reserve a specific local port, add `--port N`. Names take 1–48 ASCII letters, digits, underscores or hyphens and must start with a letter or digit.

In another terminal, read the current identity and inspect its controls. The following example changes a parameter only when the package actually exposes it.

~~~powershell
function Invoke-KikuViewer([hashtable]$Body) {
    $result = $Body | ConvertTo-Json -Depth 10 -Compress | kiku-model-viewer call - --session preview
    if ($LASTEXITCODE -ne 0) { throw 'Viewer request failed' }
    $result | ConvertFrom-Json
}

$state = Invoke-KikuViewer @{ op = 'status' }
$id = $state.modelId
$axes = Invoke-KikuViewer @{ op = 'inspect'; section = 'parameters'; filter = 'ParamAngleX'; modelId = $id }
$axis = $axes.parameters | Where-Object id -eq 'ParamAngleX'
if ($axis) {
    Invoke-KikuViewer @{ op = 'pose'; values = @{ ParamAngleX = $axis.max }; modelId = $id }
    Invoke-KikuViewer @{ op = 'reset'; modelId = $id }
}
~~~

Check `path` and `modelId` before driving a session. Include `modelId` to reject a command after the active package changes. After an intentional model switch, inspect the new identity and controls. A second launch cannot take over a running session.

## MCP

Use the following MCP client configuration with the executable on PATH. It starts the stdio transport. The viewer itself starts only after an explicit launch.

~~~json
{
  "mcpServers": {
    "kiku-model-viewer": {
      "command": "kiku-model-viewer",
      "args": ["mcp", "--session", "preview"]
    }
  }
}
~~~

1. Call `viewer_status`. To start a new session, call `viewer_start` with an absolute `path`, a new `session` and optional `observer` or `service`. Startup checks the child process ID and active file.
2. Use `viewer_inspect` to discover actions and ranges. Each tool accepts an optional `session` override. Pass the session name and expected model ID on subsequent calls.
3. Use `viewer_pose`, `viewer_replay` or `viewer_motion` to exercise the model. Check `viewer_status` for the resulting values.
4. `viewer_capture` and `viewer_frame` send an image to the connected client by default. Set `image` to false for metadata only. Use the local CLI if the image must stay on the workstation.

The protocol uses UTF-8 JSON-RPC, one message per line. Initialize, send `notifications/initialized`, then use `tools/list` and `tools/call`. The server negotiates 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05. A tool execution error has `isError` set to true. Closing the stdio stream disconnects the client and leaves the viewer running.

## Command reference

For HTTP or the CLI, send one JSON object with `op` and its fields at the top level. For MCP, prefix the operation name with `viewer_` and put those fields in `arguments`. Read available IDs from the active model. An operation that depends on a missing sidecar can fail.

| Operation | Fields and behavior |
|---|---|
| status | Current path, model ID, pose, playback, view and camera state. |
| open | Absolute path under the original model directory. Use a different session for unrelated roots. |
| inspect | Set section to parameters, drawables, actions, parts or all. Use offset, limit (1–250) and filter to narrow parameter or drawable results. |
| pose | Map parameter IDs to numbers in values. Use reset=true to start from defaults. |
| track | Map tracking input IDs to numbers in values. Input names can differ from Live2D parameter IDs. |
| audio | Supply amplitude from 0 to 1. Send zero when speech ends. |
| motion | Supply a motion name and optional loop flag. |
| expression | Supply name, optional active and weight from 0 to 1. |
| hotkey | Trigger a supported action by name. |
| playback | Set playing, time in seconds, speed (0.1–4), idle or physics. |
| stop | Stop motion and idle playback. |
| reset | Restore the neutral pose and clear playback overrides. |
| view | Set zoom relative to fit, x and y in pixels, rotation in degrees, mirror, grid or a #RRGGBB background. Use fit=true to reframe. |
| layers | Set `hidden` to an array of part IDs from `inspect.parts`. Send an empty array to clear the list. Rust does not support `selected`. |
| replay | Send 1–120 frames, each with values and optional dt in seconds (0–1). Use hashes=true for per-frame hashes. |
| capture | Capture a PNG without UI. Width and height default to 768 × 768 and accept 64–1280 each. The optional `transparent` flag removes the background. Rust rejects `window: true`. |
| frame | Request a model PNG at width and height from 64 to 1280 pixels each. Defaults to 512 × 512. Optional transparent flag. |
| window | Set visible to show or hide a service session. |
| camera | Output stays off until explicitly enabled with `enabled: true` and the current `modelId`. Inspect `status.camera` for progress. Set `enabled: false` to stop. |
| close | End the named session via CLI or HTTP. This action is excluded from MCP. |

## Studio integration

[Kiku Waifu](https://github.com/levox00/Kiku-Waifu) provides the creator tools. After authoring and exporting in Cubism, select the runtime package in [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/control/docs/KIKU_WAIFU.md).

Build the release executable with `cargo build --locked --release`. Select the root [viewer.py](../viewer.py) in Studio's **Link viewer** dialog. The adapter needs only the Python standard library. The Studio helper calls `start(path, session=name, service=True)` and `request(payload, session=name)`. Each owned Rust child receives one JSON line per request over a private pipe. Closing the pipe stops that child. The adapter cannot attach to an existing session. Studio requests 448 or 896 pixel square transparent frames and sends mapped tracking values for speech and gestures.

Other clients can use the CLI from a trusted local process. This example reads a single frame from the `preview` session.

~~~js
import { execFileSync } from 'node:child_process';

function call(body) {
  const result = execFileSync('kiku-model-viewer', ['call', '-', '--session', 'preview'], {
    input: JSON.stringify(body), encoding: 'utf8', windowsHide: true, maxBuffer: 16 << 20,
  });
  return JSON.parse(result);
}

const { modelId } = call({ op: 'status' });
const frame = call({ op: 'frame', modelId, width: 512, height: 512, transparent: true });
const png = Buffer.from(frame.png, 'base64');
console.log(frame.width, frame.height, png.byteLength);
~~~

For continuous speech, use a persistent stdio connection. Send normalized TTS levels through `viewer_audio` and finish with zero. No audio file is needed. A service can use `viewer_window` to show the same session for inspection. Start camera output only after the user requests it. Confirm the reported device, active flag and increasing frame count before selecting that device in the receiving application. Disable output when finished. The older Python bridge remains on [legacy/kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin).

## HTTP and session isolation

The CLI `call` accepts a JSON string or `-` for stdin. It discovers the named session and submits `POST /v1` directly to IPv4 loopback. The server requires the exact numeric Host with port, JSON content type and a session-specific bearer. Requests with an Origin header are rejected. The maximum request body is 1 MiB.

HTTP replies use `{"ok":true,"result":...}` or `{"ok":false,"error":"..."}`. The CLI returns the result directly. PNGs are Base64 in the `png` field. After a timeout, check the state before repeating an action.

The viewer creates a fresh 256-bit bearer at startup. Session descriptors live under the current user's local application data. Windows protects the descriptor with user-scoped DPAPI. Unix uses a private directory and owner-only files. The client checks the publisher's file lock before use. Shutdown removes the descriptor. Empty lock files can remain for synchronization. Keep session files, model paths and image data out of public logs.

## Optional integration test

The [service test](../tests/service.rs) requires an authorized local export with at least one movable parameter and a supported graphics adapter. Set `KIKU_TEST_MODEL` to its manifest. Ordinary test runs skip this test.

~~~powershell
$env:KIKU_TEST_MODEL = (Resolve-Path .\models\Example.model3.json).Path
cargo test --test service -- --ignored
~~~

The test starts a hidden session under a unique name. It checks the CLI and MCP against the same process, reads a transparent PNG in memory, moves one parameter, rejects a stale model ID, resets and closes the session. It does not activate the camera or save model images.

With the same environment variable set, run `cargo build --locked --release` followed by `python tests/studio_adapter.py` to test the optional Studio adapter and both preview sizes.
