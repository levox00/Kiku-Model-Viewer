# Contributing to Kiku Model Viewer

Good first changes include clarifying the first-run commands, documenting a parameter mapping or adding a focused test for a CLI or API response.

## Reproduce the behavior

Start with the smallest interface that shows the problem. A useful report names the viewer commit, Windows version, GPU, driver and the step that produced the result.

| Area | Useful detail |
| --- | --- |
| Playback or pose | The parameter ID, range and motion you tried |
| [Local API or MCP](docs/api.md) | A minimal command with placeholder paths, the expected response and a redacted result |
| [Studio](docs/api.md#studio-integration) | Whether the same export opens in the standalone viewer |
| [Virtual camera](README.md#use-the-avatar-as-a-camera) | Whether the problem appears in the viewer, in local OBS output or only in the receiving app |

[Ask a question](https://github.com/levox00/Kiku/discussions/categories/q-a) or [open an issue](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose). Keep model files, access tokens, session records and private captures on your machine.

## Test a change

Fork the repo, create a focused branch and run the local checks from the repository root.

~~~powershell
cargo test --locked
~~~

For rendering changes, follow the [optional GPU test](docs/api.md#optional-integration-test) with an export you can use. Use a fresh named session and close only the one you started. Camera testing is separate and optional.

Explain the result in your pull request. State which checks you ran and where model or device access was unavailable. If a command or response changed, update the [API examples](docs/api.md) alongside it.

[Code of conduct](CODE_OF_CONDUCT.md) · [Security reports](SECURITY.md)
