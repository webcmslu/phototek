# Contributing to Phototek

Thank you for helping. Phototek is a photo library that lives on your own
disk or NAS, with apps for computers, phones and TVs, and no cloud. One
person started it; it now needs people who own **other NAS brands** and
**other TVs** to bring it there.

This guide explains how the pieces fit, how to build and test them, and
where help is most wanted.

## How it fits together

```
          your photos (any folder, on a NAS or a disk)
                          │
        ┌─────────────────┴──────────────────┐
        │                                    │
  Desktop app (Tauri)              Phototek server (Docker, on the NAS)
  macOS · Windows · Linux          indexes, makes thumbnails, finds people,
  opens the folder itself          trips, memories; serves the interface
                                             │ HTTP (port 8642)
                     ┌───────────────────────┼─────────────────────┐
                     │                       │                     │
              any browser             phone apps (Tauri)      TV app (web)
                                      iOS · Android           LG webOS · Samsung
                                                              Tizen · Android TV
```

- **`src-tauri/core/`**: the library itself in Rust, with no interface:
  indexing, thumbnails, faces, search by content, trips and memories. Shared
  by the desktop app and the server.
- **`src-tauri/server/`**: the NAS server (axum), packaged as the Docker
  image `ghcr.io/webcmslu/phototek-server`. See [docs/server.md](docs/server.md).
- **`src-tauri/src/`**: the desktop app and the phone apps (Tauri 2).
- **`src/`**: the interface (Svelte 5, TypeScript), the same in the desktop
  app, the browser and the phone apps. `src/lib/api.ts` is the door to the
  backend: Tauri commands on the desktop, `POST /api/<command>` elsewhere.
- **`tv/` and `src/tv/`**: the TV app, its own page driven by the remote.
  See [docs/tv.md](docs/tv.md).
- **`nas/`**: NAS packages (ASUSTOR today).
- **`docs/`**: how each part works and why. Read the one for the part you
  touch: they are short.

## Build and run

You need Node 20+ and Rust 1.90+. For the desktop app, also the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) of your system.

```sh
npm install
npm run tauri dev        # the desktop app
npm run dev:tv           # the TV app in a browser, http://localhost:1430
                         # (arrows, Enter and Escape act as the remote)

# The server, on a folder of photos:
cd src-tauri
PHOTOTEK_LIBRARY=~/Pictures PHOTOTEK_DATA=/tmp/phototek PHOTOTEK_PORT=8642 \
  PHOTOTEK_WEB=../dist cargo run -p phototek-server
# (run `npm run build` first for ../dist)
```

No NAS or TV at hand? The demo server, https://demo-phototek.webcms.lu,
has 163 public-domain photos, trips and memories. The TV app's "Try the
demo" button uses it.

## Before you open a pull request

CI stops at the first failure, so run these first:

```sh
npm run check                                     # types, and every string translated
cd src-tauri
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings   # a warning fails CI
cargo test --workspace
```

- **Strings** the user sees go through `t("…")` and get a French and a German
  translation in `src/lib/locales/` (`npm run check` lists missing ones).
- **Comments and docs** say what the code does and why, in plain English. When
  you change how something works, update its file in `docs/`.
- **Small pull requests** are easier to review. For anything big, open an
  issue first to agree on the approach.

## Where help is wanted

### 1. NAS packages for other brands

The server is one Docker image; a NAS package only has to run it the right
way. Today there is a one-click package for **ASUSTOR** (`nas/asustor/`,
built by `tools/build-asustor.sh`, attached to every release). What any
package must do:

| | |
|---|---|
| Image | `ghcr.io/webcmslu/phototek-server:<version>` (amd64) |
| Photos | the NAS's data volumes mounted under `/nas/…` (read-write: Phototek writes only its own `.phototek` folder in a library) |
| Its data | index, thumbnails and models in a folder of the NAS, mounted on `/data` |
| Settings | `PHOTOTEK_SETUP=/nas`: the user picks folders, password, faces and search in the browser |
| Port | the container listens on 8080; the packages publish it as **8642** |
| Files | `umask 000`, so the desktop apps can still write `.phototek` over SMB |

See `nas/asustor/CONTROL/common.sh` for a complete example (40 lines).

Wanted, with someone who owns the NAS to test it:
- **Synology** (DSM 7, Package Center, Container Manager)
- **QNAP** (QPKG, Container Station)
- **TrueNAS SCALE** (app catalog)
- **Unraid** (Community Applications template)
- **UGREEN, TerraMaster** and others with Docker
- **An arm64 image**: many NAS and the Raspberry Pi are ARM, and the image is
  amd64 only. The `server` job of `.github/workflows/release.yml` builds it;
  under emulation an arm64 Rust build takes hours, so it would need GitHub's
  native ARM runners (`ubuntu-24.04-arm`).

Until then, any NAS with Docker can run the image by hand, with
`src-tauri/server/compose.yaml` (see [docs/server.md](docs/server.md)).

### 2. TVs

The TV app is a web page made for the remote (`tv/`, `src/tv/`), packaged
for each TV. It is tested on an **LG OLED65CX (2020, webOS 5)**: browsing,
the viewer, memories with music and slideshows all work there.

Wanted:
- **Samsung (Tizen)**: `tools/build-tv.sh tizen` prepares it
  (`tv/tizen/config.xml`), but it has never run on a real Samsung TV.
  Packaging needs Tizen Studio and a Samsung certificate.
- **Android TV / Google TV**: the Android app switches to the TV interface on
  a TV. It works in the emulator; it needs a real TV (and a Chromecast with
  Google TV, a Fire TV…).
- **Older LG TVs** (webOS 4 and before) and other brands' browsers.

TVs run old browsers: the LG CX has Chromium 68 (2018). The TV build turns
the code into what it understands, but some CSS has to stay simple: no flex
`gap`, `:where()`, `aspect-ratio`, `inset`, `min()`/`max()`/`clamp()`.
[docs/tv.md](docs/tv.md) lists what we learnt, and how to debug on a real
TV (`ares-inspect` for LG). A test report is already a great help: open an
issue with your TV's model and year, what works and what doesn't, and a
photo or video of the screen.

### 3. Translations

The interface is in English, French and German. A new language is one file
in `src/lib/locales/` (copy `fr.ts` and translate its values), added in
`src/lib/i18n.ts` next to `fr` and `de`.

### 4. Bugs and ideas

Open an issue: what you did, what you expected, what happened, and your
system (app version, OS or NAS model, TV model). Screenshots help.

## Licence

Phototek is free software under the GPL v3 (see `LICENSE`). By contributing,
you agree that your contribution is licensed under the GPL v3, and that
WebCMS Sàrl may also publish it in the App Store, Google Play and TV stores
under those stores' terms, as it does with the rest of the code
([docs/mobile.md](docs/mobile.md) explains why).
