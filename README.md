<h1 align="center"><img src="docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <strong>English</strong> ·
  <a href="docs/i18n/README.de.md">Deutsch</a> ·
  <a href="docs/i18n/README.es.md">Español</a> ·
  <a href="docs/i18n/README.fr.md">Français</a> ·
  <a href="docs/i18n/README.pt-BR.md">Português (BR)</a> ·
  <a href="docs/i18n/README.ru.md">Русский</a> ·
  <a href="docs/i18n/README.ar.md">العربية</a> ·
  <a href="docs/i18n/README.zh-CN.md">简体中文</a> ·
  <a href="docs/i18n/README.zh-TW.md">繁體中文</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a> ·
  <a href="docs/i18n/README.ko.md">한국어</a>
</p>

**Kiku Model Viewer opens your Live2D avatar on Windows.** Adjust a pose, save a transparent PNG or drive the same model from an MCP client. The viewer runs independently or as a service for [Kiku Discord Studio](https://github.com/levox00/Kiku).

**[Try it on Windows](#try-it-on-windows)** · [API examples](docs/api.md#first-run) · [MCP setup](docs/api.md#mcp) · [Connect Kiku Discord Studio](#connect-kiku-discord-studio) · [OBS](#use-the-avatar-as-a-camera)

> **First transparent PNG**
>
> Bring your own Live2D export. Open the `.model3.json` file, click **Fit**, then **Save PNG**. The image should show just the avatar on a transparent background. No Discord or OBS setup is needed.

[![A Live2D export and control commands share one session. Outputs include a preview, transparent PNGs and OBS Virtual Camera.](docs/media/viewer-flow.svg)](docs/api.md)

The window title is [Kiku Waifu](brand.json). Still working on artwork? [Try a movement in the browser](https://levox00.github.io/Kiku-Waifu/) or [explore Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu).

## Try it on Windows

Use Windows x64, stable Rust, MSVC C++ build tools, a Windows SDK and current GPU drivers. Cargo fetches dependencies on the first build. The viewer uses [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu and egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

The first command below prints `Kiku Model Viewer` and its version without loading a model. The second opens the viewer.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

Select **Open model** and pick an authorized local `.model3.json` export. Keep the referenced `.moc3`, textures, motions and expressions in their original relative locations. No model or SDK is included. The standalone viewer needs neither Python nor Java.

- Drag to pan, scroll to zoom, right-drag to change gaze and use **Fit** to restore framing.
- Inspect parameters, apply a pose, play an authored clip or enable idle movement. Available controls depend on the model.
- Use **Save PNG** to export a transparent model image. API clients can request transparent frames without the desktop controls.

<details>
<summary>Model missing or pose unchanged?</summary>

Keep textures and the `.moc3` file at the paths listed in the export. For a pose, [inspect the model’s actual parameter IDs and ranges](docs/api.md#first-run) before applying values.

</details>

## Connect Kiku Discord Studio

1. Keep the executable in `target/release`. In [Studio](https://github.com/levox00/Kiku), go to **Companion → Kiku Waifu → Link viewer** and select the trusted [viewer.py](viewer.py) from this repository.
2. Choose a model, click **Start service** and use **Test movement**. **Open window** shows the same session. Closing the window hides it. **Stop service** ends the session and releases the camera.

Studio uses Python for the adapter. Rust handles playback, API requests, frames and camera output. Each Studio session starts with the camera off.

## Use the avatar as a camera

On Windows, the viewer can send 1280 × 720 video at 30 fps through an existing **OBS Virtual Camera** installation. Close any other producer for that device. Choose a background in the viewer, then press **Start OBS Virtual Camera**. In the Discord desktop client select **OBS Virtual Camera** as your video device. Stop the output in the viewer or Studio when finished.

You control when to share the local output in Discord. The NV12 feed is opaque. Choose **Chroma green** for color keying or use transparent PNG frames for compositing.

## Development

~~~powershell
cargo test --locked
~~~

<details>
<summary>Start a background session</summary>

Replace the example path with your export. Use a second terminal or an MCP client to [inspect the session](docs/api.md). The API listens on loopback. Check the model identity and permissions before sharing data with an agent.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API examples](docs/api.md#first-run) · [MCP setup](docs/api.md#mcp) · [Privacy and sessions](docs/api.md#http-and-session-isolation)

Windows tests covered one export, the Studio adapter, CLI, MCP, PNG frames and the OBS device. Compatibility depends on the export. Mesh selection overlays and full-window capture remain in the [Kotlin edition](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin).

## Community

[Questions](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Share an example](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Ideas](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Bugs and feature requests](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

When reporting a problem, include the version and whether it happens in the desktop app, through the API or both. Include the steps you tried. Remove credentials, private files and personal information before posting.

[Support](SUPPORT.md) · [Contribute](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Private security reports](SECURITY.md)
