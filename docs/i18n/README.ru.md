<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <strong>Русский</strong> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**Kiku Model Viewer открывает аватары Live2D в Windows.** Настройте позу, сохраните прозрачный PNG или управляйте той же моделью через клиент MCP. Просмотрщик работает самостоятельно или как служба для [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ru.md).

**[Запуск в Windows](#запуск-в-windows)** · [Примеры API](../../docs/api.md#first-run) · [Настройка MCP](../../docs/api.md#mcp) · [Подключение Kiku Discord Studio](#подключение-kiku-discord-studio) · [OBS](#аватар-вместо-камеры)

> **Первый прозрачный PNG**
>
> Откройте `.model3.json` из своего экспорта Live2D. Нажмите **Fit**, затем **Save PNG**. На изображении должен остаться только аватар на прозрачном фоне. Настраивать Discord или OBS не нужно.

[![Экспорт Live2D и команды управления в одном сеансе с предпросмотром, прозрачными PNG и виртуальной камерой OBS.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

Окно называется [Kiku Waifu](../../brand.json). Ещё готовите рисунок? [Попробуйте движение в браузере](https://levox00.github.io/Kiku-Waifu/) или [познакомьтесь с Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.ru.md).

## Запуск в Windows

Нужны Windows x64, стабильный Rust, средства сборки MSVC для C++, Windows SDK и свежие видеодрайверы. При первой сборке Cargo скачает зависимости. Просмотрщик использует [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu и egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

Первая команда выводит `Kiku Model Viewer` и номер версии без загрузки модели. Вторая открывает окно просмотра.

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

Нажмите **Open model** и выберите локальный `.model3.json`, который имеете право использовать. Сохраните относительные пути к `.moc3`, текстурам, движениям и выражениям лица. Модель и SDK не входят в комплект. Для самостоятельного запуска не нужны Python и Java.

- Перетаскивайте мышью для перемещения, прокручивайте колесо для масштаба, тяните правой кнопкой для изменения взгляда. **Fit** восстанавливает кадрирование.
- Просматривайте параметры, меняйте позу, запускайте клип или анимацию покоя. Доступные настройки зависят от модели.
- **Save PNG** сохраняет изображение на прозрачном фоне. Через API можно получать прозрачные кадры без элементов интерфейса.

<details>
<summary>Модель не видна или поза не меняется?</summary>

Оставьте текстуры и `.moc3` по путям, указанным в экспорте. Перед сменой позы [проверьте идентификаторы и диапазоны значений параметров](../../docs/api.md#first-run).

</details>

## Подключение Kiku Discord Studio

1. Оставьте программу в `target/release`. В [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ru.md) откройте **Companion → Kiku Waifu → Link viewer** и выберите [viewer.py](../../viewer.py) из этого репозитория. Подключайте только проверенный код.
2. Выберите модель, нажмите **Start service**, затем **Test movement**. **Open window** показывает тот же сеанс. Закрытие окна лишь скрывает его. **Stop service** завершает сеанс и освобождает камеру.

Для адаптера Studio использует Python. За воспроизведение, API, кадры и камеру отвечает Rust. В начале каждого сеанса камера выключена.

## Аватар вместо камеры

Если в Windows установлена **OBS Virtual Camera**, доступен вывод 1280 × 720 при 30 кадрах в секунду. Остановите другие источники для этого устройства. Выберите фон, нажмите **Start OBS Virtual Camera** и укажите **OBS Virtual Camera** как видеоустройство в приложении Discord. После использования остановите вывод в просмотрщике или Studio.

Вы решаете, когда показывать локальное видео в Discord. У потока NV12 непрозрачный фон. Для хромакея выберите **Chroma green**, для монтажа используйте прозрачные PNG.

## Разработка

~~~powershell
cargo test --locked
~~~

<details>
<summary>Запустить фоновый сеанс</summary>

Замените путь в примере путём к своей модели. [Проверьте сеанс](../../docs/api.md) во втором терминале или клиенте MCP. API слушает локальный петлевой адрес. Перед передачей данных агенту сверьте идентификатор модели и права доступа.

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</details>

[Примеры API](../../docs/api.md#first-run) · [Настройка MCP](../../docs/api.md#mcp) · [Конфиденциальность и сеансы](../../docs/api.md#http-and-session-isolation)

В Windows проверили один экспорт, адаптер Studio, CLI, MCP, PNG и устройство OBS. Совместимость зависит от экспорта. Подсветка выбранных сеток и захват всего окна остаются в [версии на Kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin).

## Сообщество

[Задать вопрос](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Поделиться примером](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Идеи](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Ошибки и предложения](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

Укажите версию и где воспроизводится ошибка — в приложении, через API или в обоих случаях. Опишите свои действия. Перед публикацией удалите учётные данные, личную информацию и приватные файлы.

[Поддержка](../../SUPPORT.md) · [Участие в проекте](../../CONTRIBUTING.md) · [Правила поведения](../../CODE_OF_CONDUCT.md) · [Сообщить об уязвимости приватно](../../SECURITY.md)

*Подробные руководства написаны на английском. Названия элементов интерфейса приведены как в приложениях.*
