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
  <a href="README.ja.md">日本語</a> ·
  <strong>한국어</strong>
</p>

**Kiku Model Viewer로 Windows에서 Live2D 아바타를 여세요.** 포즈를 바꾸거나 투명 PNG를 저장하고 MCP 클라이언트로 같은 모델을 제어할 수 있습니다. 독립 실행과 [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ko.md)의 백그라운드 서비스를 모두 지원합니다.

**[Windows에서 실행](#windows에서-실행)** · [API 예제](../../docs/api.md#first-run) · [MCP 설정](../../docs/api.md#mcp) · [Kiku Discord Studio 연결](#kiku-discord-studio-연결) · [OBS](#아바타를-카메라로-사용)

> **첫 투명 PNG 저장**
>
> 직접 내보낸 Live2D `.model3.json` 파일을 여세요. **Fit**을 누른 뒤 **Save PNG**를 선택하세요. 투명한 배경에 아바타만 보이면 성공입니다. Discord나 OBS 설정은 필요 없습니다.

[![Live2D 모델과 제어 명령을 한 세션에서 처리해 미리보기, 투명 PNG 또는 OBS 가상 카메라로 출력합니다.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

창 제목은 [Kiku Waifu](../../brand.json)입니다. 아직 원화를 준비 중이라면 [브라우저에서 동작을 시험](https://levox00.github.io/Kiku-Waifu/)하거나 [Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.ko.md)를 살펴보세요.

## Windows에서 실행

Windows x64, 안정 버전의 Rust, MSVC C++ 빌드 도구, Windows SDK, 최신 GPU 드라이버가 필요합니다. 첫 빌드 시 Cargo가 의존성을 가져옵니다. 뷰어는 [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu, egui를 사용합니다.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

아래 첫 명령은 모델을 불러오지 않고 `Kiku Model Viewer`와 버전을 표시합니다. 두 번째 명령은 뷰어를 엽니다.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

**Open model**로 사용 권한이 있는 로컬 `.model3.json` 파일을 여세요. `.moc3`, 텍스처, 동작, 표정의 상대 경로를 유지하세요. 모델과 SDK는 제공되지 않습니다. 독립 실행 시 Python과 Java는 필요 없습니다.

- 화면을 드래그해 이동하고 휠로 확대하거나 축소하세요. 오른쪽 버튼으로 드래그하면 시선이 바뀌고 **Fit**을 누르면 구도가 복원됩니다.
- 파라미터를 확인하고 포즈를 적용하거나 저장된 클립과 대기 동작을 재생하세요. 지원하는 조작은 모델마다 다릅니다.
- **Save PNG**로 배경이 투명한 이미지를 저장하세요. API로는 조작 화면이 없는 투명 프레임을 받을 수 있습니다.

<details>
<summary>모델이 안 보이거나 포즈가 그대로인가요?</summary>

텍스처와 `.moc3`는 내보낸 파일에 지정된 경로에 두세요. 포즈를 적용하기 전에 [모델의 파라미터 ID와 값의 범위](../../docs/api.md#first-run)를 확인하세요.

</details>

## Kiku Discord Studio 연결

1. 실행 파일을 `target/release`에 두세요. [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ko.md)에서 **Companion → Kiku Waifu → Link viewer**를 열고 신뢰할 수 있는 이 저장소의 [viewer.py](../../viewer.py)를 선택하세요.
2. 모델을 고르고 **Start service**와 **Test movement**를 차례로 누르세요. **Open window**는 같은 세션을 표시하며 창을 닫으면 숨겨집니다. **Stop service**는 세션을 종료하고 카메라를 해제합니다.

Studio는 어댑터에 Python을 사용합니다. 재생, API, 프레임, 카메라 출력은 Rust가 처리합니다. 각 Studio 세션은 카메라가 꺼진 상태로 시작합니다.

## 아바타를 카메라로 사용

Windows에 **OBS Virtual Camera**가 설치되어 있다면 1280 × 720, 초당 30프레임으로 송출할 수 있습니다. 같은 장치로 보내는 다른 출력을 종료하세요. 배경을 고르고 **Start OBS Virtual Camera**를 누른 다음 Discord 데스크톱 앱의 영상 장치로 **OBS Virtual Camera**를 선택하세요. 사용 후 뷰어나 Studio에서 출력을 중지하세요.

Discord에서 로컬 영상을 공유하는 시점은 직접 정합니다. NV12 배경은 불투명합니다. 크로마 키 합성에는 **Chroma green**을, 투명 합성에는 PNG 프레임을 쓰세요.

## 개발

~~~powershell
cargo test --locked
~~~

<details>
<summary>백그라운드 세션 시작</summary>

예제 경로를 모델 경로로 바꾸세요. 다른 터미널이나 MCP 클라이언트에서 [세션을 확인](../../docs/api.md)하세요. API는 루프백 주소에서 수신합니다. 에이전트에게 데이터를 제공하기 전에 모델 식별자와 권한을 확인하세요.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[API 예제](../../docs/api.md#first-run) · [MCP 설정](../../docs/api.md#mcp) · [개인정보 및 세션](../../docs/api.md#http-and-session-isolation)

Windows 테스트에는 내보낸 모델 하나, Studio 어댑터, CLI, MCP, PNG 프레임과 OBS 장치가 포함되었습니다. 호환성은 모델마다 다릅니다. 메시 선택 표시와 전체 창 캡처는 [Kotlin 버전](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin)에서 사용할 수 있습니다.

## 커뮤니티

[질문하기](https://github.com/levox00/Kiku/discussions/categories/q-a) · [예제 공유](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [아이디어](https://github.com/levox00/Kiku/discussions/categories/ideas) · [버그 신고 및 기능 제안](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

버전과 함께 데스크톱 앱, API 또는 양쪽 모두에서 문제가 발생하는지 알려 주세요. 시도한 단계를 적어 주세요. 게시 전에 인증 정보, 비공개 파일, 개인 정보를 삭제하세요.

[도움말](../../SUPPORT.md) · [기여하기](../../CONTRIBUTING.md) · [행동 강령](../../CODE_OF_CONDUCT.md) · [보안 문제 비공개 신고](../../SECURITY.md)

*상세 안내서는 영어로 제공됩니다. 버튼과 메뉴 이름은 앱에 표시되는 표기를 따릅니다.*
