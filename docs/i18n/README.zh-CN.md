<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <strong>简体中文</strong> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**用 Kiku Model Viewer 在 Windows 上打开 Live2D 虚拟形象**。调整姿势、保存透明 PNG，或通过 MCP 客户端控制同一模型。查看器可以独立运行，也可以作为 [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.zh-CN.md) 的后台服务。

**[在 Windows 上试用](#在-windows-上试用)** · [API 示例](../../docs/api.md#first-run) · [配置 MCP](../../docs/api.md#mcp) · [连接 Kiku Discord Studio](#连接-kiku-discord-studio) · [OBS](#将虚拟形象用作摄像头)

> **导出第一张透明 PNG**
>
> 打开你从 Live2D 导出的 `.model3.json` 文件，点击 **Fit**，再点击 **Save PNG**。图片中应该只有角色，背景透明。无需配置 Discord 或 OBS。

[![Live2D 资源和控制命令共用一个会话，可在窗口中预览、导出透明 PNG 或输出到 OBS 虚拟摄像头。](../../docs/media/viewer-flow.svg)](../../docs/api.md)

窗口标题为 [Kiku Waifu](../../brand.json)。还在准备原画？可以[在线体验动作](https://levox00.github.io/Kiku-Waifu/)或[了解 Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.zh-CN.md)。

## 在 Windows 上试用

需要 Windows x64、稳定版 Rust、MSVC C++ 生成工具、Windows SDK 和最新显卡驱动。首次构建时 Cargo 会下载依赖。查看器使用 [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3)、wgpu 和 egui。

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

下方第一条命令会显示 `Kiku Model Viewer` 和版本号，不加载模型。第二条命令会打开查看器。

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

点击 **Open model**，选择你有权使用的本地 `.model3.json`。请保持 `.moc3`、纹理、动作和表情的相对路径不变。仓库不含模型或 SDK。独立运行时无需 Python 或 Java。

- 拖动平移，滚轮缩放，按住右键拖动调整视线。点击 **Fit** 恢复取景。
- 查看参数、调整姿势、播放预制动画或启用待机动作。可用控件取决于模型。
- 点击 **Save PNG** 保存透明背景的模型图片。API 客户端可以直接获取不含界面控件的透明帧。

<details>
<summary>看不到模型或姿势没有变化？</summary>

请保留导出文件中指定的纹理和 `.moc3` 路径。应用姿势前，先[查看模型的参数 ID 和取值范围](../../docs/api.md#first-run)。

</details>

## 连接 Kiku Discord Studio

1. 将可执行文件保留在 `target/release` 中。打开 [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.zh-CN.md) 的 **Companion → Kiku Waifu → Link viewer**，确认代码可信后选择本仓库中的 [viewer.py](../../viewer.py)。
2. 选择模型，点击 **Start service**，再用 **Test movement** 测试动作。**Open window** 显示同一会话，关闭窗口只会将它隐藏。**Stop service** 结束会话并释放摄像头。

Studio 使用 Python 适配器。Rust 负责播放、API 请求、图像帧和摄像头输出。每次启动 Studio 会话时摄像头都处于关闭状态。

## 将虚拟形象用作摄像头

Windows 上已安装 **OBS Virtual Camera** 时，可输出 1280 × 720、每秒 30 帧的视频。请先停止向该设备输出的其他程序。选择背景后点击 **Start OBS Virtual Camera**，在 Discord 桌面端将视频设备设为 **OBS Virtual Camera**。用完后在查看器或 Studio 中停止输出。

何时在 Discord 中分享本地画面由你决定。NV12 视频背景不透明。可选择 **Chroma green** 供后期绿幕抠像，或使用透明 PNG 帧进行合成。

## 开发

~~~powershell
cargo test --locked
~~~

<details>
<summary>启动后台会话</summary>

把示例路径替换为你的导出路径。通过另一个终端或 MCP 客户端[检查会话](../../docs/api.md)。API 监听本机回环地址。向智能体提供数据前，请核实模型标识和访问权限。

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API 示例](../../docs/api.md#first-run) · [配置 MCP](../../docs/api.md#mcp) · [隐私与会话](../../docs/api.md#http-and-session-isolation)

Windows 测试覆盖了一个导出模型、Studio 适配器、CLI、MCP、PNG 帧和 OBS 设备。兼容性因模型而异。[Kotlin 版](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)仍支持网格选中高亮和整个窗口截图。

## 社区

[提问](https://github.com/levox00/Kiku/discussions/categories/q-a) · [分享示例](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [讨论想法](https://github.com/levox00/Kiku/discussions/categories/ideas) · [报告问题或建议功能](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

反馈问题时，请说明版本以及问题出现在桌面应用、API 还是两者中。 请写明你尝试过的步骤。发布前请删除凭据、私人文件和个人信息。

[获取帮助](../../SUPPORT.md) · [参与贡献](../../CONTRIBUTING.md) · [行为准则](../../CODE_OF_CONDUCT.md) · [私下报告安全问题](../../SECURITY.md)

*详细指南为英文，界面名称与应用中的文字一致。*
