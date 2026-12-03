<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="">
</p>

<h1 align="center">Phototek</h1>

<p align="center">
  <b>Your photos, like Apple Photos, on your own disk or NAS. No cloud.</b><br>
  On your computer, your phone, your TV and in any browser.
</p>

<p align="center">
  <a href="https://phototek.webcms.lu">Website</a> ·
  <a href="https://demo-phototek.webcms.lu">Try the demo</a> ·
  <a href="https://github.com/webcmslu/phototek/releases/latest">Download</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <img src="tv/listing/screenshot-1-home.png" width="820" alt="Phototek on a TV: memories, recent days and trips">
</p>

Phototek turns any folder of photos into a library you enjoy browsing: by
year and month, on a map, by person, with memories, trips and search by
content ("beach", "dog", "birthday"). The library is just your folder, on a
NAS, an external drive or your computer. Phototek never changes, moves or
deletes a photo, and nothing leaves your home: faces and search run on your
own machine.

It is free software (GPL-3.0), made in Luxembourg by
[WebCMS](https://webcms.lu).

## What it does

- **Browse** by years, months and days, in a fast grid or a "river" of photos
  at their own shape; folders; a map of where they were taken.
- **People and pets**: faces found and grouped on your machine; name someone
  once and every photo of them follows.
- **Memories and trips**: Phototek finds your trips and best days, picks the
  best photos of each (sharp, well exposed, no near-duplicates) and plays
  them with music. Back from a holiday? "Your last trip" is ready to show the
  family.
- **Search by content**, in English, French and German: "plage", "Strand",
  "beach" all work, with places, dates, cameras and kinds.
- **Organize**: favorites, albums, ratings, colour labels, hidden photos.
  Stored in a `.phototek` folder inside your library, so every computer
  that opens it sees the same albums.
- **Edit without touching the originals**: crop, rotate, light and colour,
  a magic wand. Edits are instructions, applied when a photo is drawn.
- **Clean up**: duplicates and bursts of similar shots, with a suggested one
  to keep. Nothing is ever deleted for you.
- **Import** from memory cards, cameras and phones, and free up their space
  once the copy is checked.
- **Everything else you expect**: RAW files, HEIC, videos, Live Photos,
  slideshows, export, Apple Photos import, English, French and German.

## Get it

| Where | How | |
|---|---|---|
| **Mac, Windows, Linux** | The desktop app opens any folder, local or on a NAS share | [Download](https://github.com/webcmslu/phototek/releases/latest) |
| **NAS** | The Phototek server indexes your photos once and serves every screen in the house | ASUSTOR: one-click package ([releases](https://github.com/webcmslu/phototek/releases/latest), App Central soon). Any NAS with Docker: [`compose.yaml`](src-tauri/server/compose.yaml), see [docs/server.md](docs/server.md) |
| **Browser** | Open `http://your-NAS:8642` | Nothing to install |
| **iPhone, iPad, Android** | Browse the NAS, back up the phone to it | App Store and Google Play: coming soon |
| **TV** | Memories and slideshows on the big screen, with the remote | LG webOS: in review at the LG Content Store. Samsung and Android TV: [help wanted](CONTRIBUTING.md#2-tvs) |

No NAS yet? The [demo](https://demo-phototek.webcms.lu) shows the server
with public-domain photos.

## Privacy

Phototek has no account, no cloud and no analytics. Your photos stay in
your folder; the index and thumbnails stay on your computer or NAS. Faces
and search by content run there too, with models downloaded once. The only
outside requests are the map tiles (OpenStreetMap) and update checks. See
the [privacy statement](https://phototek.webcms.lu/privacy/).

## Help wanted

Phototek started as one person's project and now runs on a NAS, a Mac, an
iPad and an LG TV. To reach more homes it needs people who own other
devices:

- **NAS packages**: Synology, QNAP, TrueNAS, Unraid, UGREEN, TerraMaster…
  The server is one Docker image; a package only has to run it the right way.
- **An arm64 server image**, for ARM NAS and the Raspberry Pi.
- **TVs**: Samsung (Tizen), Android TV and Google TV, older LG models.
- **Translations**: a new language is one file.
- **Testing and bug reports**, with your NAS or TV model.

[CONTRIBUTING.md](CONTRIBUTING.md) explains how the pieces fit, how to build
them and what each package must do.

## Build it

```sh
npm install
npm run tauri dev     # the desktop app
npm run dev:tv        # the TV app in a browser (arrows, Enter, Escape)
cd src-tauri && cargo test --workspace
```

You need Node 20+, Rust 1.90+ and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/).

More:
- [docs/development.md](docs/development.md): system libraries (HEIC,
  ffmpeg), packaging and where things are in the code
- [docs/server.md](docs/server.md): the NAS server
- [docs/tv.md](docs/tv.md): the TV app
- [docs/mobile.md](docs/mobile.md): the phone apps
- [docs/memories.md](docs/memories.md): how memories and trips are chosen
- [docs/search.md](docs/search.md): search by content
- [docs/features.md](docs/features.md): every feature, in the order it came

## Licence

GPL-3.0 (see [LICENSE](LICENSE)). The phone and TV apps in the stores are
published by WebCMS Sàrl, the copyright holder, under the stores' terms
(see [docs/mobile.md](docs/mobile.md)). Place names come from
[GeoNames](https://www.geonames.org/) (CC BY 4.0), and the aesthetic model
from [LAION](https://github.com/LAION-AI/aesthetic-predictor) (MIT).
