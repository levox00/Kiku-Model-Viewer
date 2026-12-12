<img src="lab/viewer/assets/mark.svg" width="72" alt="Kiku Waifu symbol">

# Kiku Model Viewer · Kotlin edition

[Kiku Discord Studio](https://github.com/levox00/Kiku) · [Kiku Waifu](https://github.com/levox00/Kiku-Waifu) · [Kiku Model Viewer](https://github.com/levox00/Kiku-Model-Viewer)

This branch preserves the Windows desktop viewer, local service and Python bridge used before the [Rust edition](https://github.com/levox00/Kiku-Model-Viewer/tree/main). Check out `legacy/kotlin` when a project expects `lab/viewer/viewer.py`. The two editions use separate session stores. Run only one producer for OBS Virtual Camera.

## Run locally

Use a Windows x64 desktop with OpenGL 4.5, JDK 21, Python 3.11 or newer and an authorized local copy of the required JVM libraries. Set `JAVA_HOME` to the JDK folder. Set `KIKU_KOTLIN_LIB` to the `kotlinc/lib` folder of Kotlin 2.4.10 and `KIKU_VIEWER_JARS` to your local PSD2Live 3.9.0 `jars` folder. The launcher selects its dependencies by prefix in [viewer.py](lab/viewer/viewer.py). The camera uses JNA 5.18.0. No external runtime, SDK, model, key or license grant for third-party software is bundled here.

~~~powershell
python lab/viewer/viewer.py build
python lab/viewer/viewer.py start .\models\Example.model3.json
~~~

To pick a local export, open [Model Viewer.cmd](tools/Model%20Viewer.cmd). The viewer loads the matching MOC3 and textures. Drag to pan, scroll to zoom and press **R** to reset. **OBS Virtual Camera → Start** sends model video to the existing Windows filter. The camera starts off. Use **Stop** before closing a call.

## Development

[Local API, Studio integration and tests](docs/integration.md) · [Rust API](https://github.com/levox00/Kiku-Model-Viewer/blob/main/docs/api.md)

This source snapshot keeps the original playback, inspection, physics, frame capture and service logic. The public test suite uses synthetic inputs. Local lab-only model comparisons and their data were left out. Runtime paths can be set using the variables above.
