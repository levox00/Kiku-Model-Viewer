# <img src="assets/mark.svg" width="38" alt=""> Kiku Model Viewer

**Open a Live2D avatar on Windows, control its pose and capture transparent frames.**
The Rust viewer runs on its own or in the background for [Kiku Discord Studio](https://github.com/levox00/Kiku).
Use your existing Cubism runtime export. The window title is **Kiku Waifu**, as configured in [brand.json](brand.json).

[![Platform](https://img.shields.io/badge/desktop-Windows_x64-555555)](#try-it-on-windows)
[![Control](https://img.shields.io/badge/control-API_%2B_MCP-387661)](docs/api.md#mcp)
[![Optional output](https://img.shields.io/badge/optional-OBS_Virtual_Camera-555555)](#use-the-avatar-as-a-camera)

**[Run the viewer](#try-it-on-windows)** · [API examples](docs/api.md#first-run) · [MCP setup](docs/api.md#mcp) · [Connect to Discord Studio](#connect-kiku-discord-studio) · [Ask a question](https://github.com/levox00/Kiku/discussions/categories/q-a)

[![A Live2D export and control inputs feed one viewer session. Output options include a desktop preview, transparent PNGs and OBS Virtual Camera.](docs/media/viewer-flow.svg)](docs/api.md)

Still preparing artwork? [Try a movement in the browser](https://levox00.github.io/Kiku-Waifu/) or [explore Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu).

## Try it on Windows

Use a recent stable Rust toolchain for Windows x64, MSVC C++ build tools, a Windows SDK and a GPU with current drivers. The model renderer uses [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3) and wgpu. The desktop uses egui. Cargo downloads dependencies on the first build.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
.\target\release\kiku-model-viewer.exe
~~~

Select **Open model** and pick an authorized local `.model3.json` export. Keep the referenced `.moc3`, textures, motions and expressions in their original relative locations. No model or SDK is included. The standalone viewer needs neither Python nor Java.

- Drag to pan, scroll to zoom, right-drag to change gaze and use **Fit** to restore framing.
- Inspect parameters, apply a pose, play an authored clip or enable idle movement. Available controls depend on the model.
- Use **Save PNG** to export a transparent model image. API clients can request transparent frames without the desktop controls.

## Connect Kiku Discord Studio

1. Build the release executable above. Keep it in `target/release`.
2. In [Kiku](https://github.com/levox00/Kiku), open **Companion → Kiku Waifu → Link viewer** and choose [viewer.py](viewer.py) at the root of this checkout. Only link code you trust.
3. Choose a model, click **Start service** and use **Test movement**. **Open window** shows the same session. Closing that window hides it. **Stop service** closes the session and releases its camera.

Studio uses its existing Python environment for the small adapter. The Rust process owns the model, playback, API, preview frames and camera. Each Studio session starts with the camera off.

## Use the avatar as a camera

On Windows, the viewer can send 1280 × 720 video at 30 fps through an existing **OBS Virtual Camera** installation. Close any other producer for that device. Choose a background in the viewer, then press **Start OBS Virtual Camera**. In the Discord desktop client select **OBS Virtual Camera** as your video device. Stop the output in the viewer or Studio when finished.

This is local video output. You decide when to share it in Discord. The NV12 camera feed has an opaque background. Choose **Chroma green** for a downstream color key or use the transparent PNG frames for compositing.

## Development

~~~powershell
cargo test --locked
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

Use a second terminal or an MCP client to [inspect and control the session](docs/api.md). Motion playback, expressions, tracking, speech amplitude, physics, replay and capture share the same state. The API listens on loopback. Review the [privacy notes](docs/api.md#http-and-session-isolation) before exposing model data to an agent.

The Windows checks covered one local export, the Studio helper, CLI, MCP, transparent frames and the OBS device. Compatibility varies by export. Per-mesh selection overlays and whole-window captures remain in the [Kotlin edition](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin). For character creation and movement planning, start with [Kiku Waifu](https://github.com/levox00/Kiku-Waifu).

## Take part

[Share an integration](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Get help](SUPPORT.md) · [Report a bug or request a feature](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose) · [Contribute](CONTRIBUTING.md)

For compatibility reports, include the viewer version and whether the same behavior appears in the desktop app and the API. Keep private models, textures and session files local.

[Code of conduct](CODE_OF_CONDUCT.md) · [Security reports](SECURITY.md) · [Previous Kotlin edition](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)
