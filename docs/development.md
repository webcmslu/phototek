# Development

Start with [CONTRIBUTING.md](../CONTRIBUTING.md): how the pieces fit and
the checks to run before a pull request. This page has the details: system
libraries, packaging and where things are in the code.

## Build and test

Prerequisites: Node 20+, Rust 1.90+ and the
[Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS.

HEIC: macOS decodes it with its own ImageIO framework, so nothing extra is
needed there. Linux and Windows use libheif 1.17+ (`libheif-dev` on Debian);
to build without it, pass `--no-default-features` to cargo.

Video thumbnails are made by `ffmpeg` when it is installed (on the PATH or in
a Homebrew folder); on macOS the system's Quick Look is used when it is not.
Without either, videos show a placeholder tile but still play. Playback uses
the webview's own player: on Linux that needs `gstreamer1.0-libav`.

```sh
npm install
npm run tauri dev      # run the app with hot reload
npm run check          # type-check the UI
cd src-tauri && cargo test --workspace
cargo test --release benchmark -- --ignored --nocapture   # 10k-file indexing benchmark
# (`tools/photos-schema.sh` prints an Apple Photos database's structure)
# check RAW support against your own camera files:
PHOTOTEK_RAW_SAMPLES=/some/folder cargo test real_raw -- --ignored --nocapture
npm run tauri build    # release bundle
```

## Packaging

Two GitHub Actions workflows live in `.github/workflows/`:

- `ci.yml` runs on every push to `main` and on pull requests: UI type-check
  and build, `cargo fmt --check`, clippy and the Rust tests.
- `release.yml` builds the installers: dmg for macOS (Apple Silicon and
  Intel), msi and exe for Windows, deb and AppImage for Linux. Pushing a tag
  such as `v0.1.0` attaches them to a draft GitHub release; running the
  workflow by hand keeps them as workflow artifacts instead.

macOS builds are signed and notarized only if the `APPLE_*` repository
secrets listed at the top of `release.yml` are set.

HEIC in the installers: the macOS apps always have it (native decoding).
The deb has it too (it depends on `libheif1` and `libheif-plugin-libde265`).
The AppImage bundles libheif but not its HEVC decoder plugin, so HEIC works
there only if the host has `libheif-plugin-libde265` installed. The Windows
installers are currently built **without** HEIC.

The same workflow also builds the server's Docker image
(`ghcr.io/webcmslu/phototek-server`, amd64) and the ASUSTOR package
(`tools/build-asustor.sh`). The TV packages are built by
`tools/build-tv.sh` (see [tv.md](tv.md)); the phone apps as described in
[mobile.md](mobile.md).

To build installers locally: `npm run tauri build`.

## Layout

- `src/` is the Svelte UI. `src/lib/api.ts` wraps every Rust command.
  `LibraryView.svelte` is an open library, `PhotoGrid.svelte` the virtualized
  grid, `Viewer.svelte` the viewer, and `pages.svelte.ts` loads the photo
  listing page by page.
- `src-tauri/src/lib.rs` holds the Tauri commands and starts background scans.
  The rest of `src-tauri/src/` is desktop-only: imports from phones and
  cameras (`importer.rs`, `camera_*.rs`), Apple Photos (`apple.rs`), the
  recent libraries (`recents.rs`) and the Linux video server (`media_server.rs`).
- `src-tauri/core/` is the library itself, with no user interface, shared
  with the NAS server. In `src-tauri/core/src/`:
- `indexer.rs` walks the folder; `fingerprint.rs` and `metadata.rs` read each
  file; `db.rs` is the SQLite index; `thumbs.rs` makes and caches thumbnails.
- `raw.rs` finds the preview in RAW files; `video.rs` reads MP4/MOV
  metadata; `frames.rs` grabs a video frame for thumbnails.
- `edit.ts`, `EditedImage.svelte` and `CropBox.svelte` draw and make edits.
- `faces.rs` runs the face models; `people.rs` searches photos, groups faces
  and names people (`PeopleView.svelte`). Faces are stored in `faces.db`
  next to the index, so rebuilding the index keeps them.
- `search.rs` turns a search into SQL; `places.rs` names the nearest town.
- `geo.rs` clusters photo positions for the map (`MapView.svelte`, Leaflet).
- `org.rs` is the shared organization: the `.phototek` log format and the
  merge. Its header comment describes the format.
- Per-machine state (recents now; index and thumbnails later) lives in the OS
  app-data dir, never in the library folder.
