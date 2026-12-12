<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <strong>繁體中文</strong> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**用 Kiku Model Viewer 在 Windows 上開啟 Live2D 虛擬角色**。調整姿勢、儲存透明 PNG，或透過 MCP 用戶端控制相同模型。檢視器可獨立執行，也能作為 [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.zh-TW.md) 的背景服務。

**[在 Windows 上試用](#在-windows-上試用)** · [API 範例](../../docs/api.md#first-run) · [設定 MCP](../../docs/api.md#mcp) · [連結 Kiku Discord Studio](#連結-kiku-discord-studio) · [OBS](#將虛擬角色當作攝影機)

> **匯出第一張透明 PNG**
>
> 開啟你從 Live2D 匯出的 `.model3.json` 檔案，按 **Fit**，再按 **Save PNG**。圖片中應該只有角色，背景透明。不必設定 Discord 或 OBS。

[![Live2D 資源與控制指令共用同一工作階段，可預覽、匯出透明 PNG 或輸出到 OBS 虛擬攝影機。](../../docs/media/viewer-flow.svg)](../../docs/api.md)

視窗標題為 [Kiku Waifu](../../brand.json)。還在準備原畫嗎？可以[在線上體驗動作](https://levox00.github.io/Kiku-Waifu/)或[探索 Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.zh-TW.md)。

## 在 Windows 上試用

需要 Windows x64、穩定版 Rust、MSVC C++ 建置工具、Windows SDK 和最新的顯示卡驅動程式。首次建置時 Cargo 會下載相依套件。檢視器使用 [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3)、wgpu 和 egui。

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

下方第一個指令會顯示 `Kiku Model Viewer` 和版本號，不會載入模型。第二個指令會開啟檢視器。

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

按一下 **Open model**，選擇你有權使用的本機 `.model3.json`。請保持 `.moc3`、貼圖、動作和表情的相對路徑不變。儲存庫不含模型或 SDK。獨立執行時不需要 Python 或 Java。

- 拖曳平移，滾動滑鼠滾輪縮放，按住右鍵拖曳調整視線。按 **Fit** 恢復取景。
- 查看參數、調整姿勢、播放預製動畫或啟用待機動作。可用控制項取決於模型。
- 按 **Save PNG** 儲存透明背景的模型圖片。API 用戶端可以取得不含介面控制項的透明影格。

<details>
<summary>看不到模型或姿勢沒有改變？</summary>

請保留匯出檔指定的貼圖和 `.moc3` 路徑。套用姿勢前，先[查看模型的參數 ID 和數值範圍](../../docs/api.md#first-run)。

</details>

## 連結 Kiku Discord Studio

1. 將執行檔保留在 `target/release` 中。開啟 [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.zh-TW.md) 的 **Companion → Kiku Waifu → Link viewer**，確認程式碼可信後選擇本儲存庫的 [viewer.py](../../viewer.py)。
2. 選擇模型，按 **Start service**，再用 **Test movement** 測試動作。**Open window** 顯示相同的工作階段，關閉視窗只會將它隱藏。**Stop service** 結束工作階段並釋放攝影機。

Studio 使用 Python 轉接程式。Rust 負責播放、API 請求、影格和攝影機輸出。每次啟動 Studio 工作階段時攝影機都會關閉。

## 將虛擬角色當作攝影機

Windows 上已安裝 **OBS Virtual Camera** 時，可輸出 1280 × 720、每秒 30 格的影片。請先停止其他程式對該裝置的輸出。選好背景後按 **Start OBS Virtual Camera**，在 Discord 桌面版將視訊裝置設為 **OBS Virtual Camera**。用完後在檢視器或 Studio 停止輸出。

何時在 Discord 分享本機畫面由你決定。NV12 影像背景不透明。可選 **Chroma green** 供後製去背，或使用透明 PNG 影格進行合成。

## 開發

~~~powershell
cargo test --locked
~~~

<details>
<summary>啟動背景工作階段</summary>

請把範例路徑換成你的匯出路徑。透過另一個終端機或 MCP 用戶端[檢查工作階段](../../docs/api.md)。API 監聽本機回送位址。向 AI 代理提供資料前，請核對模型識別碼和存取權限。

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API 範例](../../docs/api.md#first-run) · [設定 MCP](../../docs/api.md#mcp) · [隱私與工作階段](../../docs/api.md#http-and-session-isolation)

Windows 測試涵蓋一個匯出模型、Studio 轉接程式、CLI、MCP、PNG 影格和 OBS 裝置。相容性因模型而異。[Kotlin 版](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)仍能突顯選取的網格並擷取整個視窗。

## 社群

[提問](https://github.com/levox00/Kiku/discussions/categories/q-a) · [分享範例](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [討論想法](https://github.com/levox00/Kiku/discussions/categories/ideas) · [回報問題或建議功能](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

回報問題時，請說明版本以及問題出現在桌面版、API 或兩者。 請說明你試過的步驟。發佈前請移除登入憑證、私人檔案及個人資料。

[取得協助](../../SUPPORT.md) · [參與貢獻](../../CONTRIBUTING.md) · [行為準則](../../CODE_OF_CONDUCT.md) · [私下回報資安問題](../../SECURITY.md)

*詳細指南為英文，介面名稱與應用程式中的文字一致。*
