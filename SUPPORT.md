# Kiku Model Viewer support

| Symptom | First check |
| --- | --- |
| The viewer cannot open an export | Pick the runtime `.model3.json` and keep its referenced `.moc3`, textures and sidecars in place. [First run](README.md#try-it-on-windows) |
| The model opens but a pose has no effect | Inspect the actual IDs and ranges in this export. [Local API example](docs/api.md#first-run) |
| MCP or a client cannot find the model | Confirm the session name and current model ID. [MCP setup](docs/api.md#mcp) |
| Studio cannot start the viewer | Check the release build and the linked `viewer.py` from the same checkout. [Studio integration](docs/api.md#studio-integration) |
| The camera is unavailable | Check that OBS Virtual Camera is installed and that another producer is not using it. [Camera guide](README.md#use-the-avatar-as-a-camera) |

[Ask a setup question](https://github.com/levox00/Kiku/discussions/categories/q-a) and mention Kiku Model Viewer. If you have a reproducible problem, [search existing issues](https://github.com/levox00/Kiku-Model-Viewer/issues) or [file a report](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose). Share a redacted example and keep model files and session credentials private.

[Report a vulnerability privately](SECURITY.md) · [Report a conduct concern](CODE_OF_CONDUCT.md#report-a-concern)
