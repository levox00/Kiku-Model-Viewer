<h1 align="center"><img src="../../docs/media/header.svg" width="100%" alt="Kiku Model Viewer"></h1>

<p align="center" dir="ltr">
  <a href="../../README.md">English</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <strong>Français</strong> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**Kiku Model Viewer ouvre votre avatar Live2D sous Windows.** Ajustez sa pose, enregistrez un PNG transparent ou pilotez le même modèle depuis un client MCP. La visionneuse fonctionne seule ou comme service pour [Kiku Discord Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.fr.md).

[![Windows x64](https://img.shields.io/badge/desktop-Windows_x64-555555)](#essayer-sous-windows) [![API + MCP](https://img.shields.io/badge/control-API_%2B_MCP-387661)](../../docs/api.md#mcp) [![OBS Virtual Camera](https://img.shields.io/badge/optional-OBS_Virtual_Camera-555555)](#utiliser-lavatar-comme-caméra)

**[Essayer sous Windows](#essayer-sous-windows)** · [Exemples pour l’API](../../docs/api.md#first-run) · [Configurer MCP](../../docs/api.md#mcp) · [Relier Kiku Discord Studio](#relier-kiku-discord-studio) · [Questions](https://github.com/levox00/Kiku/discussions/categories/q-a)

[![Le modèle Live2D et les commandes partagent une session pour l’aperçu, les PNG transparents et la caméra virtuelle OBS.](../../docs/media/viewer-flow.svg)](../../docs/api.md)

La fenêtre s’appelle [Kiku Waifu](../../brand.json). Votre dessin est encore en cours ? [Essayez un mouvement en ligne](https://levox00.github.io/Kiku-Waifu/) ou [découvrez Kiku Waifu Creator](https://github.com/levox00/Kiku-Waifu/blob/main/docs/i18n/README.fr.md).

## Essayer sous Windows

Utilisez Windows x64, Rust stable, les outils de compilation C++ de MSVC, le SDK Windows et des pilotes graphiques récents. Cargo télécharge les dépendances au premier lancement de la compilation. La visionneuse utilise [Mocari 0.4.3](https://crates.io/crates/mocari/0.4.3), wgpu et egui.

~~~powershell
git clone https://github.com/levox00/Kiku-Model-Viewer.git
cd Kiku-Model-Viewer
cargo build --locked --release
.\target\release\kiku-model-viewer.exe
~~~

Cliquez sur **Open model** et choisissez un fichier `.model3.json` local que vous avez le droit d’utiliser. Gardez les chemins relatifs du `.moc3`, des textures, des mouvements et des expressions. Aucun modèle ni SDK n’est fourni. Le mode autonome fonctionne sans Python ni Java.

- Faites glisser pour déplacer la vue, utilisez la molette pour zoomer et faites glisser avec le bouton droit pour orienter le regard. **Fit** rétablit le cadrage.
- Consultez les paramètres, appliquez une pose, lancez un clip ou activez l’animation au repos. Les commandes dépendent du modèle.
- **Save PNG** enregistre une image sur fond transparent. Les clients de l’API peuvent récupérer des images transparentes sans les commandes à l’écran.

## Relier Kiku Discord Studio

1. Laissez l’exécutable dans `target/release`. Dans [Studio](https://github.com/levox00/Kiku/blob/main/docs/i18n/README.fr.md), ouvrez **Companion → Kiku Waifu → Link viewer** et choisissez [viewer.py](../../viewer.py) à la racine de ce dépôt. Associez uniquement du code de confiance.
2. Choisissez un modèle, cliquez sur **Start service** puis sur **Test movement**. **Open window** affiche la même session. Fermer la fenêtre la masque. **Stop service** met fin à la session et libère la caméra.

Studio utilise Python pour l’adaptateur. Rust gère la lecture, les requêtes API, les images et la caméra. Chaque session démarre caméra éteinte.

## Utiliser l’avatar comme caméra

Sous Windows, si **OBS Virtual Camera** est installée, vous pouvez émettre en 1280 × 720 à 30 images par seconde. Arrêtez les autres sources qui utilisent ce périphérique. Choisissez un fond et cliquez sur **Start OBS Virtual Camera**. Dans l’application Discord, sélectionnez **OBS Virtual Camera** comme source vidéo. À la fin, arrêtez la sortie dans la visionneuse ou dans Studio.

Vous décidez quand partager l’image locale dans Discord. Le flux NV12 a un fond opaque. Utilisez **Chroma green** pour une incrustation sur fond vert ou des PNG transparents pour le montage.

## Développement

Remplacez le chemin de l’exemple par celui de votre export. [Inspectez la session](../../docs/api.md) depuis un second terminal ou un client MCP. L’API écoute sur l’adresse de bouclage. Vérifiez l’identité du modèle et les droits avant de transmettre des données à un agent.

~~~powershell
cargo test --locked
.\target\release\kiku-model-viewer.exe start .\models\Example.model3.json --session preview --service
~~~

[Exemples pour l’API](../../docs/api.md#first-run) · [Configurer MCP](../../docs/api.md#mcp) · [Confidentialité et sessions](../../docs/api.md#http-and-session-isolation)

Les tests Windows ont couvert un export, l’adaptateur Studio, la ligne de commande, MCP, les PNG et le périphérique OBS. La compatibilité varie selon l’export. La [version Kotlin](https://github.com/levox00/Kiku-Model-Viewer/tree/legacy/kotlin) conserve la surbrillance des maillages sélectionnés et la capture de toute la fenêtre.

## Communauté

[Questions](https://github.com/levox00/Kiku/discussions/categories/q-a) · [Partager un exemple](https://github.com/levox00/Kiku/discussions/categories/show-and-tell) · [Idées](https://github.com/levox00/Kiku/discussions/categories/ideas) · [Signaler un bug ou proposer une fonction](https://github.com/levox00/Kiku-Model-Viewer/issues/new/choose)

Indiquez la version et précisez si le problème se produit dans l’application, via l’API ou dans les deux cas. Indiquez les étapes suivies. Retirez les identifiants, fichiers privés et données personnelles avant de publier.

[Aide](../../SUPPORT.md) · [Contribuer](../../CONTRIBUTING.md) · [Code de conduite](../../CODE_OF_CONDUCT.md) · [Signalement privé de sécurité](../../SECURITY.md)

*Les guides détaillés sont en anglais. Les noms des commandes reprennent les libellés des applications.*
