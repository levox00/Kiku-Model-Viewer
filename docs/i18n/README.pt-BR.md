<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <strong>Português (BR)</strong> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**O Kiku Model Viewer abre seu avatar Live2D no Windows.** Ajuste uma pose, salve um PNG transparente ou controle o mesmo modelo com um cliente MCP. O visualizador roda sozinho ou como serviço do [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.pt-BR.md).

**[Testar no Windows](#testar-no-windows)** · [Exemplos da API](../../docs/api.md#first-run) · [Configurar MCP](../../docs/api.md#mcp) · [Conectar o Kiku Discord Studio](#conectar-o-kiku-discord-studio) · [OBS](#usar-o-avatar-como-câmera)

> **Primeiro PNG transparente**
>
> Abra o arquivo `.model3.json` da sua exportação do Live2D. Clique em **Fit** e em **Save PNG**. A imagem deve mostrar apenas o avatar com fundo transparente. Você pode testar sem configurar Discord ou OBS.

[![O modelo Live2D e os comandos compartilham uma sessão com saídas para prévia, PNG transparente e câmera virtual do OBS.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

A janela se chama [Kiku Waifu](../../brand.json). Ainda está preparando o desenho? [Teste um movimento no navegador](https://levox00.github.io/Kiku-Waifu/) ou [conheça o Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.pt-BR.md).

## Testar no Windows

Use Windows x64, Rust estável, ferramentas de compilação C++ do MSVC, Windows SDK e drivers de vídeo atuais. O Cargo baixa as dependências na primeira compilação. O visualizador usa [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu e egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

O primeiro comando mostra `Kiku Model Viewer` e sua versão sem carregar um modelo. O segundo abre o visualizador.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

Clique em **Open model** e escolha um `.model3.json` local autorizado. Mantenha os caminhos relativos de `.moc3`, texturas, movimentos e expressões. O repositório não inclui modelo nem SDK. O visualizador independente dispensa Python e Java.

- Arraste para mover, use a roda do mouse para ajustar o zoom e arraste com o botão direito para mudar a direção do olhar. **Fit** restaura o enquadramento.
- Confira os parâmetros, aplique uma pose, reproduza um clipe ou ative a animação de repouso. Os controles dependem do modelo.
- **Save PNG** salva a imagem com fundo transparente. Clientes da API podem solicitar quadros transparentes sem os controles da interface.

<details>
<summary>O modelo não aparece ou a pose não muda?</summary>

Mantenha as texturas e o `.moc3` nos caminhos indicados na exportação. [Confira os IDs e os intervalos dos parâmetros](../../docs/api.md#first-run) antes de aplicar uma pose.

</details>

## Conectar o Kiku Discord Studio

1. Deixe o executável em `target/release`. No [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.pt-BR.md), abra **Companion → Kiku Waifu → Link viewer** e selecione o [viewer.py](../../viewer.py) deste repositório. Vincule apenas código confiável.
2. Escolha um modelo, clique em **Start service** e use **Test movement**. **Open window** mostra a mesma sessão. Fechar a janela apenas a oculta. **Stop service** encerra a sessão e libera a câmera.

O Studio usa Python no adaptador. O Rust cuida da reprodução, da API, dos quadros e da câmera. Cada sessão começa com a câmera desligada.

## Usar o avatar como câmera

Com a **OBS Virtual Camera** instalada no Windows, é possível transmitir em 1280 × 720 a 30 fps. Interrompa outras saídas para o mesmo dispositivo. Escolha um fundo, clique em **Start OBS Virtual Camera** e selecione **OBS Virtual Camera** como dispositivo de vídeo no Discord para desktop. Ao terminar, pare a saída no visualizador ou no Studio.

Você escolhe quando compartilhar a imagem local no Discord. O vídeo NV12 tem fundo opaco. Use **Chroma green** para remover o fundo por cor ou quadros PNG transparentes para composição.

## Desenvolvimento

~~~powershell
cargo test --locked
~~~

<details>
<summary>Iniciar uma sessão em segundo plano</summary>

Troque o caminho de exemplo pelo do modelo exportado. [Inspecione a sessão](../../docs/api.md) com outro terminal ou um cliente MCP. A API escuta no endereço de loopback. Confira a identidade do modelo e as permissões antes de compartilhar dados com um agente.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[Exemplos da API](../../docs/api.md#first-run) · [Configurar MCP](../../docs/api.md#mcp) · [Privacidade e sessões](../../docs/api.md#http-and-session-isolation)

No Windows, os testes cobriram uma exportação, o adaptador do Studio, a CLI, o MCP, os PNGs e o dispositivo OBS. A compatibilidade varia por modelo. A [versão em Kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin) mantém o destaque da malha selecionada e a captura da janela inteira.

## Comunidade

[Perguntas](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Compartilhe um exemplo](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Ideias](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Relatar erros e sugerir recursos](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

Informe a versão e se o problema ocorre no aplicativo, na API ou em ambos. Descreva os passos que você testou. Remova credenciais, arquivos privados e dados pessoais antes de publicar.

[Suporte](../../SUPPORT.md) · [Como contribuir](../../CONTRIBUTING.md) · [Código de conduta](../../CODE_OF_CONDUCT.md) · [Relato privado de segurança](../../SECURITY.md)

*Os guias detalhados estão em inglês. Os nomes dos controles seguem o que aparece nos aplicativos.*
