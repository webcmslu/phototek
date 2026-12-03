# LG Content Store listing

What LG Seller Lounge asks for when submitting the TV app.

| Field | Value |
|---|---|
| App ID | `lu.webcms.phototek` (the `id` in `tv/public/appinfo.json`: they must match) |
| Platform | webOS (not NetCast) |
| Package | `build/lu.webcms.phototek_<version>_all.ipk`, from `tools/build-tv.sh` |
| Icons | In the package: `tv/public/icon.png` (80 × 80), `tv/public/largeIcon.png` (130 × 130). For the store: `tv/listing/icon-400x400.png` (square, solid background, as LG requires), tile colour `#16213A` |
| Screenshots, 1920 × 1080 | `screenshot-1-home.png`, `-2-grid.png`, `-3-viewer.png`, `-4-memory.png` |
| Splash screen (optional) | `splash-1920x1080.png` |
| Privacy policy | https://phototek.webcms.lu/privacy/ |
| Support email | phototek@webcms.lu |
| Test account | none: "Try the demo" on the first screen shows the demo server's photos |

The screenshots are the TV app on the demo server (`npm run dev:tv`, "Try
the demo"), captured at 1920 × 1080 in headless Chrome.

## Description (English, the default)

LG asks for 50 to 4,000 bytes, without emojis. It describes only what the TV
app does (no search, no map there).

```
Phototek shows the photos and videos of your own library on your TV, with no cloud and no account. Relive your memories and trips with music, browse recent days, people and pets, albums, favorites and videos, and start a slideshow with the play button of the remote.

Phototek on the TV connects to the Phototek server on your NAS or computer, at home: type its address once and the TV remembers it. Your photos stay at home: nothing is sent to anyone.

No server yet? Choose "Try the demo" to see Phototek with sample photos. Install the server from https://phototek.webcms.lu
```

## Description in French

```
Phototek affiche sur votre TV les photos et vidéos de votre propre photothèque, sans cloud et sans compte. Revivez vos souvenirs et vos voyages en musique, parcourez les jours récents, les personnes et les animaux, les albums, les favoris et les vidéos, et lancez un diaporama avec la touche lecture de la télécommande.

Sur la TV, Phototek se connecte au serveur Phototek de votre NAS ou de votre ordinateur, chez vous : saisissez son adresse une fois, la TV la retient. Vos photos restent chez vous : rien n'est envoyé à personne.

Pas encore de serveur ? Choisissez « Essayer la démo » pour découvrir Phototek avec des photos d'exemple. Installez le serveur depuis https://phototek.webcms.lu
```

## Description in German

Formal ("Sie"), like the TV app's connect screen.

```
Phototek zeigt die Fotos und Videos Ihrer eigenen Mediathek auf Ihrem Fernseher, ohne Cloud und ohne Konto. Erleben Sie Ihre Rückblicke und Reisen mit Musik noch einmal, stöbern Sie in den letzten Tagen, Personen und Haustieren, Alben, Favoriten und Videos, und starten Sie eine Diashow mit der Wiedergabetaste der Fernbedienung.

Auf dem Fernseher verbindet sich Phototek mit dem Phototek-Server auf Ihrem NAS oder Computer, bei Ihnen zu Hause: Geben Sie seine Adresse einmal ein, der Fernseher merkt sie sich. Ihre Fotos bleiben zu Hause: Nichts wird an irgendjemanden gesendet.

Noch kein Server? Wählen Sie „Demo ausprobieren“, um Phototek mit Beispielfotos kennenzulernen. Den Server installieren Sie über https://phototek.webcms.lu
```

## Test Info

- **UX scenario** (required): `ux-scenario-phototek.pdf`, made from
  `ux-scenario/ux.html` (Chrome: `--headless --print-to-pdf`). It walks the
  tester through "Try the demo", the remote's keys and each screen.
- Test account and voucher: not applicable. Geo IP block: no. Billing: free.
  In-app ads: not applicable.
