<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <strong>العربية</strong> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

<div dir="rtl">

**اعرض شخصية Live2D على Windows باستخدام Kiku Model Viewer.** عدّل وضعيتها أو احفظ صورة PNG بخلفية شفافة أو تحكّم في النموذج نفسه عبر عميل MCP. يعمل العارض مستقلًا أو كخدمة لتطبيق [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ar.md).

**[التجربة على Windows](#التجربة-على-windows)** · [أمثلة على الواجهة البرمجية](../../docs/api.md#first-run) · [إعداد MCP](../../docs/api.md#mcp) · [الربط مع Kiku Discord Studio](#الربط-مع-kiku-discord-studio) · [OBS](#استخدام-الشخصية-ككاميرا)

> **أول صورة شفافة بصيغة PNG**
>
> افتح ملف `.model3.json` من حزمة Live2D التي صدّرتها. اضغط **Fit** ثم **Save PNG**. ينبغي أن تظهر الشخصية وحدها على خلفية شفافة. لا تحتاج إلى إعداد Discord أو OBS.

</div>

<div dir="ltr">

[![يجتمع نموذج Live2D وأوامر التحكم في جلسة واحدة للمعاينة أو إخراج صور PNG شفافة أو البث عبر OBS Virtual Camera.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

</div>

<div dir="rtl">

تحمل النافذة اسم [Kiku Waifu](../../brand.json). إذا كنت ما زلت تجهّز الرسم، [جرّب حركة في المتصفح](https://levox00.github.io/Kiku-Waifu/) أو [استكشف Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.ar.md).

## التجربة على Windows

تحتاج إلى Windows x64 وإصدار مستقر من Rust وأدوات بناء C++ من MSVC وحزمة Windows SDK وتعريفات حديثة للرسوميات. يجلب Cargo الاعتماديات عند البناء الأول. يستخدم العارض [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3) وwgpu وegui.

</div>

<div dir="ltr">

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
~~~

</div>

<div dir="rtl">

يعرض الأمر الأول اسم `Kiku Model Viewer` ورقم الإصدار دون تحميل نموذج. يفتح الأمر الثاني نافذة العارض.

</div>

<div dir="ltr">

~~~powershell
.\target\release\kiku-model-viewer.exe --version
.\target\release\kiku-model-viewer.exe
~~~

</div>

<div dir="rtl">

اختر **Open model** وافتح ملف `.model3.json` محليًا يحق لك استخدامه. حافظ على المسارات النسبية لملف `.moc3` والخامات والحركات والتعابير. لا تتضمن الحزمة نموذجًا أو SDK. يعمل العارض المستقل دون Python أو Java.

- اسحب لتحريك العرض واستعمل عجلة الفأرة للتقريب أو الإبعاد. اسحب بالزر الأيمن لتغيير اتجاه النظر واضغط **Fit** لاستعادة التأطير.
- افحص المعاملات أو عدّل الوضعية أو شغّل حركة محفوظة أو فعّل حركة السكون. تختلف الخيارات باختلاف النموذج.
- اختر **Save PNG** لحفظ صورة شفافة. يمكن طلب إطارات شفافة دون عناصر التحكم عبر الواجهة البرمجية.

<details>
<summary>هل اختفى النموذج أو بقيت الوضعية كما هي؟</summary>

اترك الخامات وملف `.moc3` في المسارات المحددة في الحزمة. قبل تطبيق وضعية، [تحقّق من معرّفات المعاملات ونطاقات قيمها](../../docs/api.md#first-run).

</details>

## الربط مع Kiku Discord Studio

1. اترك الملف التنفيذي في `target/release`. في [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.ar.md) افتح **Companion → Kiku Waifu → Link viewer** واختر ملف [viewer.py](../../viewer.py) من هذا المستودع بعد التأكد من موثوقيته.
2. اختر نموذجًا واضغط **Start service** ثم **Test movement**. يعرض **Open window** الجلسة نفسها. إغلاق النافذة يخفيها فقط. ينهي **Stop service** الجلسة ويحرّر الكاميرا.

يستخدم Studio لغة Python للمحوّل. يتولى Rust التشغيل وطلبات الواجهة البرمجية والإطارات وإخراج الكاميرا. تبدأ كل جلسة في Studio والكاميرا متوقفة.

## استخدام الشخصية ككاميرا

إذا كانت **OBS Virtual Camera** مثبّتة على Windows فيمكن إرسال فيديو بدقة 1280 × 720 بمعدل 30 إطارًا في الثانية. أوقف أي مصدر آخر يرسل إليها. اختر خلفية واضغط **Start OBS Virtual Camera**. في تطبيق Discord لسطح المكتب اختر **OBS Virtual Camera** جهازًا للفيديو. أوقف الإخراج في العارض أو Studio عند الانتهاء.

تختار بنفسك متى تشارك الفيديو المحلي في Discord. خلفية بث NV12 معتمة. استخدم **Chroma green** لإزالة اللون الأخضر لاحقًا أو إطارات PNG شفافة لتركيب الصور.

## التطوير

</div>

<div dir="ltr">

~~~powershell
cargo test --locked
~~~

</div>

<div dir="rtl">

<details>
<summary>بدء جلسة في الخلفية</summary>

استبدل مسار المثال بمسار النموذج المصدّر. [افحص الجلسة](../../docs/api.md) من طرفية ثانية أو عميل MCP. تستمع الواجهة البرمجية عبر عنوان الاسترجاع المحلي. تحقّق من هوية النموذج وصلاحياتك قبل مشاركة البيانات مع وكيل.

<div dir="ltr">

~~~powershell
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

</div>

</details>

[أمثلة على الواجهة البرمجية](../../docs/api.md#first-run) · [إعداد MCP](../../docs/api.md#mcp) · [الخصوصية والجلسات](../../docs/api.md#http-and-session-isolation)

شملت اختبارات Windows نموذجًا مصدّرًا واحدًا ومحوّل Studio وسطر الأوامر وMCP وصور PNG وجهاز OBS. يختلف التوافق حسب النموذج. يظل تمييز الشبكات المحددة والتقاط النافذة كاملة متاحين في [إصدار Kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin).

## المجتمع

[أسئلة](https://github.com/levox00/Kiku/discussions/categories/q-a) · [شارك مثالًا](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [أفكار](https://github.com/levox00/Kiku/discussions/categories/ideas) · [الإبلاغ عن خلل أو طلب ميزة](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

عند الإبلاغ عن مشكلة، اذكر الإصدار وهل تظهر في التطبيق أم عبر الواجهة البرمجية أم في كليهما. اذكر الخطوات التي جرّبتها. احذف بيانات الدخول والملفات الخاصة والمعلومات الشخصية قبل النشر.

[الدعم](../../SUPPORT.md) · [المساهمة](../../CONTRIBUTING.md) · [قواعد السلوك](../../CODE_OF_CONDUCT.md) · [إبلاغ أمني خاص](../../SECURITY.md)

*الأدلة التفصيلية باللغة الإنجليزية. أبقينا أسماء الأزرار كما تظهر في التطبيقات.*

</div>
