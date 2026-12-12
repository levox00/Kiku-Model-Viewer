# Using the development viewer

Use the [local API](docs/api.md) or the Rust MCP server to preview and exercise an authorized runtime export. The viewer can start independently of Discord Studio.

1. Build `cargo build --locked --release`. Register the resulting executable with `mcp --session <name>` as documented in [MCP setup](docs/api.md#mcp).
2. Call `viewer_status`. Start a fresh named session with `viewer_start` and an absolute `path` when needed. Use `service: true` for a hidden renderer or `observer: true` for a visible inspection window.
3. Check `path` and `modelId` first. Include the same session and model ID in commands. Discover parameter ranges with `viewer_inspect` before applying a pose or tracking input.
4. Use `viewer_frame` or `viewer_capture` for visual checks. Use `image: false` to keep model pixels out of the MCP response when only a hash is needed. Keep user models, session data and captures out of commits.
5. Start camera output only on request. Stop it afterwards. Close only a session you started with `kiku-model-viewer close --session <name>`. Studio owns its own service and stops it from the Studio UI.

Run `cargo test --locked` for the local suite. The [GPU integration test](docs/api.md#optional-integration-test) requires a user-provided export.

[Kiku Discord Studio](https://github.com/levox00/Kiku) · [Kiku Waifu](https://github.com/levox00/Kiku-Waifu) · [Kiku Model Viewer](https://github.com/levox00/Kiku-Model-Viewer)
