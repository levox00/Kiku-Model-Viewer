<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <strong>Español</strong> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**Kiku Model Viewer abre tu avatar Live2D en Windows.** Ajusta la pose, guarda un PNG transparente o controla el mismo modelo desde un cliente MCP. Funciona de forma independiente o como servicio para [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.es.md).

**[Probar en Windows](#probar-en-windows)** · [Ejemplos de API](../../docs/api.md#first-run) · [Configurar MCP](../../docs/api.md#mcp) · [Conectar Kiku Discord Studio](#conectar-kiku-discord-studio) · [OBS](#usar-el-avatar-como-cámara)

> **Primer PNG transparente**
>
> Abre el archivo `.model3.json` de tu exportación Live2D. Pulsa **Fit** y luego **Save PNG**. La imagen debería mostrar solo el avatar con fondo transparente. No hace falta configurar Discord ni OBS.

[![El modelo Live2D y los comandos comparten una sesión con salida a vista previa, PNG transparente o cámara virtual de OBS.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

La ventana se llama [Kiku Waifu](../../brand.json). Si aún preparas el dibujo, [prueba un movimiento en el navegador](https://levox00.github.io/Kiku-Waifu/) o [explora Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.es.md).

## Probar en Windows

Necesitas Windows x64, Rust estable, las herramientas de compilación de MSVC para C++, el SDK de Windows y controladores gráficos recientes. Cargo obtiene las dependencias al compilar por primera vez. El visor usa [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu y egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

El primer comando muestra `Kiku Model Viewer` y su versión sin cargar un modelo. El segundo abre el visor.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

Pulsa **Open model** y elige un `.model3.json` local autorizado. Conserva las rutas relativas de `.moc3`, texturas, movimientos y expresiones. No se incluye ningún modelo ni SDK. El visor independiente funciona sin Python ni Java.

- Arrastra para desplazar, gira la rueda para acercar o alejar y arrastra con el botón derecho para dirigir la mirada. **Fit** restablece el encuadre.
- Inspecciona parámetros, aplica poses, reproduce un clip o activa la animación en reposo. Los controles dependen del modelo.
- **Save PNG** guarda una imagen transparente del modelo. La API puede entregar fotogramas transparentes sin controles de escritorio.

<details>
<summary>¿Falta el modelo o no cambia la pose?</summary>

Conserva las texturas y el archivo `.moc3` en las rutas indicadas en la exportación. Antes de aplicar una pose, [comprueba los identificadores y rangos de los parámetros del modelo](../../docs/api.md#first-run).

</details>

## Conectar Kiku Discord Studio

1. Deja el ejecutable en `target/release`. En [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.es.md), abre **Companion → Kiku Waifu → Link viewer** y elige [viewer.py](../../viewer.py) de este repositorio. Vincula solo código de confianza.
2. Elige un modelo, pulsa **Start service** y después **Test movement**. **Open window** muestra la misma sesión. Cerrar la ventana solo la oculta. **Stop service** termina la sesión y libera la cámara.

Studio usa Python para el adaptador. Rust controla la reproducción, la API, los fotogramas y la cámara. Cada sesión comienza con la cámara apagada.

## Usar el avatar como cámara

Con **OBS Virtual Camera** instalada en Windows, puedes emitir a 1280 × 720 y 30 fps. Detén cualquier otra salida al mismo dispositivo. Elige un fondo, pulsa **Start OBS Virtual Camera** y selecciona **OBS Virtual Camera** como dispositivo de vídeo en Discord para escritorio. Al terminar, detén la emisión en el visor o en Studio.

Tú decides cuándo compartir la imagen local en Discord. El vídeo NV12 tiene fondo opaco. Elige **Chroma green** para recortar el fondo por color o usa PNG transparentes para composición.

## Desarrollo

~~~powershell
cargo test --locked
~~~

<details>
<summary>Iniciar una sesión en segundo plano</summary>

Sustituye la ruta de ejemplo por la del modelo exportado. [Inspecciona la sesión](../../docs/api.md) desde otra terminal o un cliente MCP. La API escucha en la dirección de bucle local. Verifica la identidad del modelo y los permisos antes de compartir datos con un agente.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[Ejemplos de API](../../docs/api.md#first-run) · [Configurar MCP](../../docs/api.md#mcp) · [Privacidad y sesiones](../../docs/api.md#http-and-session-isolation)

En Windows se probaron una exportación, el adaptador de Studio, la CLI, MCP, PNG y el dispositivo OBS. La compatibilidad depende de la exportación. La [versión en Kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin) conserva el resaltado de mallas y la captura de la ventana completa.

## Comunidad

[Preguntas](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Comparte un ejemplo](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Ideas](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Errores y propuestas](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

Indica la versión y si el problema aparece en la aplicación, en la API o en ambas. Indica los pasos que probaste. Elimina las credenciales, los archivos privados y los datos personales antes de publicar.

[Ayuda](../../SUPPORT.md) · [Cómo contribuir](../../CONTRIBUTING.md) · [Código de conducta](../../CODE_OF_CONDUCT.md) · [Informes privados de seguridad](../../SECURITY.md)

*Las guías detalladas están en inglés. Los nombres de los controles coinciden con los de las aplicaciones.*
