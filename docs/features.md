# Features, in the order they came

How Phototek grew, milestone by milestone, with where each part lives in
the code. The README has the short version.

Phototek was first called Photolib. The shared folder in each library is
`.phototek` since 0.1.24; opening a library renames an older `.photolib`
folder.

- Milestone 1 (skeleton): open a library folder, recent libraries list.
- Milestone 2 (indexer): background scan into a local SQLite index with EXIF
  (date, camera, GPS, orientation) and content fingerprints; progress UI;
  incremental rescan on open, on demand and every 15 minutes.
- Milestone 3 (thumbnails): grid (~256 px) and preview (~1024 px) JPEGs made in
  parallel after each scan, cached by fingerprint in the app-data dir and served
  to the UI over `thumb://`. JPEG, PNG, WebP, GIF, TIFF and HEIC.
- Milestone 4 (browsing): virtualized timeline grid grouped by month and day,
  folder view, and a viewer with arrow keys, zoom, pan, full screen and an
  info panel (camera, lens, focal length, aperture, shutter speed, ISO).
- Camera filter: the grid narrowed to a camera, a lens, an aperture or a
  focal length (chips, to go from f/2.8 to f/8 in one click each). Lens and
  settings are read into the index after each scan (`fill_shooting`).
- Milestone 5 (shared organization): favorites, hidden photos and albums,
  stored as per-device append-only logs in `<library>/.phototek/` and merged
  on every computer that opens the folder. Works offline from the local cache
  (read-only).
- Milestone 6 (packaging): CI checks and release builds for macOS, Windows
  and Linux with GitHub Actions.
- Milestone 7 (RAW, video, Live Photos): camera RAW files shown through
  their embedded JPEG preview (CR2, CR3, NEF, ARW, DNG, RAF, ORF, RW2 and
  more); MP4/MOV videos with thumbnails, date, length and GPS, played in the
  viewer; an iPhone Live Photo's `.MOV` is attached to its photo instead of
  being listed twice. Likewise a RAW file saved next to a JPEG (or HEIC) of
  the same name is shown as one "JPEG + RAW" photo.
- Milestone 8 (map): a Map section shows the photos and videos that have a
  GPS position on an OpenStreetMap map, clustered by zoom level; clicking a
  marker lists its photos. The map tiles are fetched from
  `tile.openstreetmap.org`, the only thing the app loads from the internet.
- Milestone 9 (browsing polish): Years / Months / All Photos views, a
  larger "featured" card for days with many photos, a thumbnail size slider
  (also Ctrl/Cmd + and -), and a resizable sidebar.
- Milestone 10 (search): a search box that matches place, camera, folder
  and file names, years (`2024`), months (`2024-07`, `july`) and kinds
  (`video`, `live`, `raw`, `favorite`). Places are named offline from a
  bundled GeoNames city list (`src-tauri/core/data/`).
- Milestone 11 (basic editing): rotate, mirror, crop and brightness /
  contrast / color adjustments in the viewer. Edits are instructions stored
  in the shared organization log and applied when a photo is drawn; the
  original files are never changed.
- Milestone 12 (people): faces are found in the cached previews and grouped
  by person, entirely on this computer. The two models (YuNet and SFace from
  the OpenCV zoo, 39 MB) are downloaded on first use and run with `tract`,
  a pure-Rust runtime. Names are shared through the library's log; giving
  two groups the same name merges them.
- Search by content: "beach", "plage" or "Strand" finds the photos showing
  one. OpenAI's CLIP (MIT, 352 MB, downloaded when switched on in Settings)
  runs with `tract` on the thumbnails; about 220 concepts with words in
  English, French and German (see docs/search.md).
- Milestone 13 (Apple Photos import): "Import from Apple Photos…" reads a
  `.photoslibrary` (read-only) and brings its favorites, hidden photos and
  albums over, for the photos that are also in the library folder. Photos in
  its "Recently Deleted" are hidden, unless a copy is still in Photos.
- After the milestones, closer to Apple Photos: Months show each month's
  busiest days as cards, Years are square cards that zoom into their months,
  and All Photos has a filter menu (favorites, edited, photos, videos, not in
  an album), and the dates on screen under the title.
- Ideas from Windows Photos: a year scrubber beside the grid; folders as a
  collapsible tree where a folder lists its subfolders too; a slideshow (F5);
  sorting by date taken or name; a filmstrip in the viewer; and a "river"
  layout, rows of photos at their own shape filling the width.
- Settings window: slideshow duration and transition, the photo order
  (newest or oldest first, or by name), and face grouping on or off.
  Slideshows can also start from a month's title; a folder can be dropped
  on the welcome screen to open it.
- Scanning: reopening a library only checks for new and changed files
  ("Check for new"); "Rescan everything" reads every file again.
- People on large libraries: groups that are clearly the same person are
  merged; a named person's page suggests look-alike groups ("Is this also
  …?"); "Not …" takes photos out of a person and "Someone else" splits them
  into a new one; strangers can be hidden. Faces are searched in the cached
  previews, so this works while the library is offline.
- Automatic updates: the Info dialog installs a new version in one click
  (signed with the updater key; see `release.yml`).
- Export: the selected photos are copied into a folder, as the original
  files or as JPEGs with their edits, at full size or smaller.
- Duplicates: photos stored in several files are listed with all their
  copies and a suggested copy to keep. The other copies, each first compared
  byte for byte with the one kept, can be moved into a `Duplicates to
  delete` folder at the top of the library (skipped by the scan) for the
  user to delete in their file manager, or put back. This is the only
  feature that moves files, and only on request; nothing is ever deleted
  or changed.
- Ratings (1 to 5 stars, keys 1–5) and colour labels (keys 6–9), shared
  through the library like favorites, with filters for both.
- Similar shots: bursts and near-identical photos taken within a minute are
  grouped by a visual fingerprint of their thumbnails, with a suggested
  shot to keep; the others can be hidden (not moved or deleted).
- Magic wand (✨ in the viewer): levels, white balance, midtones, contrast
  and vibrance worked out from the preview (`enhance.rs`), stored as part of
  the edit. "Apply to original…" in the editing panel writes an edit into a
  JPEG file after a warning, keeping its metadata (`original.rs`).
- Import (`importer.rs`): copies the new photos and videos of a memory card,
  camera or folder into `<folder>/<year>/<year>-<month>/` in the library,
  checking each copy. A connected drive with a `DCIM` folder is offered in a
  banner. Imports are remembered in `.phototek/imports/<device>.log`, so a
  photo is imported only once.
  Phones: on a Mac through ImageCaptureCore (iPhone; Android in "Transfer
  photos"/PTP mode), on Windows through Windows Portable Devices (iPhone
  with Apple's driver; Android in "File transfer"/MTP or PTP mode), on Linux
  through the folders gvfs mounts (Android MTP, iPhone AFC, cameras PTP).
  "Free up space…" then deletes from the phone or card the photos whose copy
  is in the library and on its disk (with their video and RAW file), except
  those of the last days (30 by default); each file is checked by name and
  size just before it is deleted.
- English, French and German: Settings › Language (the system's language
  by default). The English text in the code is the key; `src/lib/locales/`
  holds the translations and `npm run check` lists any that are missing.
  Search understands French and German month, kind and colour words too.
- Right-click menus (the system's own) on photos, albums, folders and
  people, and "Show in Finder / Explorer / Files" for a photo.
