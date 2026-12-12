<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <strong>Deutsch</strong> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**Kiku Model Viewer öffnet deinen Live2D-Avatar unter Windows.** Passe eine Pose an, speichere ein transparentes PNG oder steuere dasselbe Modell über einen MCP-Client. Der Viewer läuft eigenständig oder als Dienst für [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.de.md).

**[Unter Windows starten](#unter-windows-starten)** · [API-Beispiele](../../docs/api.md#first-run) · [MCP einrichten](../../docs/api.md#mcp) · [Kiku Discord Studio verbinden](#kiku-discord-studio-verbinden) · [OBS](#avatar-als-kamera-verwenden)

> **Erstes transparentes PNG**
>
> Öffne die `.model3.json` deines Live2D-Exports. Klicke auf **Fit** und dann auf **Save PNG**. Das Bild sollte nur den Avatar vor transparentem Hintergrund zeigen. Dafür brauchst du weder Discord noch OBS.

[![Live2D-Export und Steuerbefehle teilen sich eine Sitzung für Vorschau, transparente PNGs und OBS Virtual Camera.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

Das Fenster heißt [Kiku Waifu](../../brand.json). Du arbeitest noch an der Zeichnung? [Bewegung im Browser testen](https://levox00.github.io/Kiku-Waifu/) oder [Kiku Waifu Creator ansehen](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.de.md).

## Unter Windows starten

Du brauchst Windows x64, stabiles Rust, die MSVC-Buildtools für C++, ein Windows SDK und aktuelle Grafiktreiber. Cargo lädt beim ersten Build die Abhängigkeiten. Der Viewer nutzt [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu und egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

Der erste Befehl unten gibt `Kiku Model Viewer` und die Versionsnummer aus, ohne ein Modell zu laden. Der zweite öffnet den Viewer.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

Wähle **Open model** und eine lokale `.model3.json`, die du verwenden darfst. Belasse `.moc3`, Texturen, Bewegungen und Gesichtsausdrücke an den referenzierten Pfaden. Modelle und SDK sind nicht enthalten. Eigenständig braucht der Viewer weder Python noch Java.

- Ziehe zum Verschieben, scrolle zum Zoomen und ziehe mit der rechten Maustaste für die Blickrichtung. **Fit** setzt den Ausschnitt zurück.
- Prüfe Parameter, ändere die Pose, spiele einen Clip ab oder aktiviere die Ruheanimation. Die verfügbaren Optionen hängen vom Modell ab.
- **Save PNG** speichert das Modell mit transparentem Hintergrund. Über die API erhältst du transparente Einzelbilder ohne Bedienelemente.

<details>
<summary>Modell fehlt oder die Pose ändert sich nicht?</summary>

Belasse die Texturen und die `.moc3` an den im Export angegebenen Pfaden. [Prüfe die Parameter-IDs und Wertebereiche des Modells](../../docs/api.md#first-run), bevor du eine Pose setzt.

</details>

## Kiku Discord Studio verbinden

1. Lass die Programmdatei in `target/release`. Wähle in [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.de.md) unter **Companion → Kiku Waifu → Link viewer** die [viewer.py](../../viewer.py) aus diesem Repo. Verknüpfe nur vertrauenswürdigen Code.
2. Wähle ein Modell und klicke auf **Start service**, dann auf **Test movement**. **Open window** zeigt dieselbe Sitzung. Schließen blendet das Fenster aus. **Stop service** beendet die Sitzung und gibt die Kamera frei.

Studio nutzt Python für den Adapter. Rust übernimmt Wiedergabe, API, Bilder und Kamera. Die Kamera ist zu Beginn jeder Studio-Sitzung aus.

## Avatar als Kamera verwenden

Mit installierter **OBS Virtual Camera** sendet der Viewer unter Windows 1280 × 720 Pixel bei 30 Bildern pro Sekunde. Beende andere Ausgaben auf dasselbe Gerät. Wähle einen Hintergrund und klicke auf **Start OBS Virtual Camera**. Wähle in der Discord-Desktop-App **OBS Virtual Camera** als Videogerät. Stoppe die Ausgabe danach im Viewer oder in Studio.

Du bestimmst, wann du das lokale Bild in Discord teilst. Der NV12-Videostream hat einen undurchsichtigen Hintergrund. Nutze **Chroma green** zum Freistellen oder transparente PNGs für die Bildmontage.

## Entwicklung

~~~powershell
cargo test --locked
~~~

<details>
<summary>Sitzung im Hintergrund starten</summary>

Ersetze den Beispielpfad durch deinen Export. [Prüfe die Sitzung](../../docs/api.md) in einem zweiten Terminal oder MCP-Client. Die API lauscht auf der Loopback-Adresse. Prüfe Modellidentität und Berechtigungen, bevor du Daten an einen Agenten weitergibst.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API-Beispiele](../../docs/api.md#first-run) · [MCP einrichten](../../docs/api.md#mcp) · [Datenschutz und Sitzungen](../../docs/api.md#http-and-session-isolation)

Die Windows-Tests umfassten einen Export, den Studio-Adapter, CLI, MCP, PNGs und das OBS-Gerät. Die Kompatibilität hängt vom Export ab. Die [Kotlin-Version](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin) bietet weiterhin die Hervorhebung einzelner Meshes und die Aufnahme des gesamten Fensters.

## Community

[Fragen](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Beispiel teilen](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Ideen](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Fehler und Wünsche](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

Nenne bei Problemen die Version und gib an, ob sie in der Desktop-App, über die API oder in beiden Fällen auftreten. Beschreibe deine Schritte. Entferne vor dem Veröffentlichen Zugangsdaten, private Dateien und personenbezogene Angaben.

[Hilfe](../../SUPPORT.md) · [Mitmachen](../../CONTRIBUTING.md) · [Verhaltenskodex](../../CODE_OF_CONDUCT.md) · [Vertrauliche Sicherheitsmeldungen](../../SECURITY.md)

*Die ausführlichen Anleitungen sind auf Englisch. Die Namen der Bedienelemente entsprechen denen in der App.*
