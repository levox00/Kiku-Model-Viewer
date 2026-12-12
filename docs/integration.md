# Connecting the Kotlin edition

[Kiku Discord Studio](https://github.com/levox00/Kiku) · [Kiku Waifu](https://github.com/levox00/Kiku-Waifu) · [Kiku Model Viewer](https://github.com/levox00/Kiku-Model-Viewer)

This edition provides the Python API for clients that depend on the older viewer. Use the [Rust command line and MCP guide](https://github.com/levox00/Kiku-Model-Viewer/blob/main/docs/api.md) for the current executable.

~~~python
from lab.viewer import viewer

session = "preview"
state = viewer.start("models/Example.model3.json", session=session, service=True)

def call(op, **fields):
    return viewer.request({"op": op, "modelId": state["modelId"], **fields}, session=session)

try:
    controls = call("inspect", section="parameters")
    call("playback", idle=True)
    frame = call("frame", width=480, height=480, transparent=True)
    print(frame["width"], frame["height"])
finally:
    call("close")
~~~

Use a unique session. The optional service window responds to `window` with `visible=True` or `False`. Closing the service window leaves playback running. A model change stops video output. Confirm the new `modelId` after opening a different package.

The MCP stdio entry point is `python lab/viewer/viewer_mcp.py`. The JavaScript adapter lives in [viewer_session.mjs](../lab/viewer/viewer_session.mjs). Both communicate with the same local session. Keep session descriptors private.

Run `python lab/viewer/viewer.py test` from this branch with the build dependencies and Node.js installed. The checks cover controls, playback, the virtual camera queue, MCP framing and the JavaScript adapter. They do not open a Discord session.
