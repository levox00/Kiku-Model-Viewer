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
  <a href="README.zh-TW.md">繁體中文</a> ·
  <strong>日本語</strong> ·
  <a href="README.ko.md">한국어</a>
</p>

**Kiku Model Viewer で Windows 上に Live2D アバターを表示できます。** ポーズを変えたり、透過 PNG を保存したり、同じモデルを MCP クライアントから操作したりできます。単体でも [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ja.md) のサービスとしても動作します。

**[Windows で試す](#windows-で試す)** · [API 使用例](../../docs/api.md#first-run) · [MCP 設定](../../docs/api.md#mcp) · [Kiku Discord Studio と連携](#kiku-discord-studio-と連携) · [OBS](#アバターをカメラとして使う)

> **最初の透過 PNG**
>
> 自分で書き出した Live2D の `.model3.json` を開き、**Fit**、**Save PNG** の順に押します。透明な背景にアバターだけが残れば成功です。Discord や OBS の設定は不要です。

[![Live2D データと操作コマンドが 1 つのセッションに集まり、プレビュー、透過 PNG、OBS 仮想カメラに出力されます。](../../docs/media/viewer-flow.svg)](../../docs/api.md)

ウィンドウ名は [Kiku Waifu](../../brand.json) です。原画を準備中なら、[ブラウザで動きを試す](https://levox00.github.io/Kiku-Waifu/)か、[Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.ja.md) をご覧ください。

## Windows で試す

Windows x64、安定版 Rust、MSVC C++ ビルドツール、Windows SDK、最新の GPU ドライバーが必要です。初回ビルド時に Cargo が依存関係を取得します。[Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3)、wgpu、egui を使用します。

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

下の最初のコマンドはモデルを読み込まずに `Kiku Model Viewer` とバージョンを表示します。次のコマンドでビューアーが開きます。

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

**Open model** から使用許可のあるローカルの `.model3.json` を選びます。`.moc3`、テクスチャ、モーション、表情の相対パスを維持してください。モデルや SDK は付属しません。単体起動に Python や Java は不要です。

- ドラッグで移動、ホイールで拡大縮小、右ドラッグで視線を変更します。**Fit** で表示範囲を戻せます。
- パラメーターの確認、ポーズの適用、モーションの再生、待機動作の切り替えができます。操作項目はモデルによって異なります。
- **Save PNG** で背景透過画像を保存します。API からは操作画面を含まない透過フレームを取得できます。

<details>
<summary>モデルが表示されない、またはポーズが変わらない場合</summary>

テクスチャと `.moc3` は書き出し時に指定された場所に置きます。ポーズを適用する前に[モデルのパラメーター ID と値の範囲を確認](../../docs/api.md#first-run)してください。

</details>

## Kiku Discord Studio と連携

1. 実行ファイルは `target/release` に残します。[Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ja.md) の **Companion → Kiku Waifu → Link viewer** から、このリポジトリの [viewer.py](../../viewer.py) を選びます。信頼できるコードだけを連携してください。
2. モデルを選んで **Start service**、次に **Test movement** を押します。**Open window** は同じセッションを表示します。ウィンドウを閉じても非表示になるだけです。**Stop service** でセッションを終了しカメラを解放します。

Studio のアダプターには Python を使い、再生、API、フレーム、カメラ出力は Rust が処理します。各セッション開始時のカメラはオフです。

## アバターをカメラとして使う

Windows に **OBS Virtual Camera** を導入済みなら 1280 × 720、毎秒 30 フレームで出力できます。同じデバイスへの他の出力を止め、背景を選び **Start OBS Virtual Camera** を押します。Discord デスクトップ版の映像デバイスに **OBS Virtual Camera** を指定し、終了時にビューアーか Studio で出力を止めます。

Discord で共有するタイミングは自分で決められます。NV12 映像の背景は不透明です。クロマキー合成には **Chroma green**、透過合成には PNG フレームを使ってください。

## 開発

~~~powershell
cargo test --locked
~~~

<details>
<summary>バックグラウンドでセッションを開始</summary>

例のパスを自分の書き出し先に置き換えます。別の端末または MCP クライアントから[セッションを確認](../../docs/api.md)します。API はループバックで待ち受けます。エージェントにデータを渡す前にモデルの識別情報と権限を確認してください。

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API 使用例](../../docs/api.md#first-run) · [MCP 設定](../../docs/api.md#mcp) · [プライバシーとセッション](../../docs/api.md#http-and-session-isolation)

Windows では 1 件の書き出しデータ、Studio アダプター、CLI、MCP、PNG、OBS デバイスをテスト済みです。互換性はモデルによります。メッシュの選択表示とウィンドウ全体のキャプチャは [Kotlin 版](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)で利用できます。

## コミュニティ

[質問する](https://github.com/levox00/Kiku/discussions/categories/q-a) · [作例を共有](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [アイデア](https://github.com/levox00/Kiku/discussions/categories/ideas) · [不具合報告と機能の提案](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

問題の報告にはバージョンと、アプリ、API、または両方で発生するかを記載してください。 試した手順を記載してください。投稿前に認証情報、非公開のファイル、個人情報を取り除いてください。

[サポート](../../SUPPORT.md) · [開発に参加](../../CONTRIBUTING.md) · [行動規範](../../CODE_OF_CONDUCT.md) · [セキュリティ問題の非公開報告](../../SECURITY.md)

*詳細ガイドは英語です。画面上の項目名はアプリの表記に合わせています。*
