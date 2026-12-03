# The TV app

Phototek on the living-room TV: the library of a Phototek server (see
[server.md](server.md)), browsed with the remote. One app for LG (webOS),
Samsung (Tizen) and Android TV.

## What it does

- **Home:** rows of large cards, as on the TV's own apps: memories (today's
  first), recent days, trips, people, albums, and All Photos, Favourites,
  Videos.
- **A memory** plays full screen with its music (the same player as the
  other apps).
- **A grid** of photos, loaded as you move down; **OK** opens a photo full
  screen. **◀ ▶** move through the photos, **OK** shows or hides the date,
  **▶︎❙❙** starts or stops a slideshow, videos play.
- **Back** goes back one screen. From the home screen it goes to the server's folders (when it has several), then to its address, and only then leaves the app.
- **First start:** the server's address (e.g. `192.168.1.20:8642`) and its
  password, or **Try the demo**. The TV remembers the server.

## How it is made

- `tv/index.html` and `src/tv/`: its own page, with the Svelte code and the
  server calls of the other apps (`src/lib/api.ts`, `MemoryPlayer.svelte`).
- `src/tv/remote.ts`: the remote's keys (webOS Back is key code 461, Tizen's
  10009) and moving the focus with the arrows to the nearest item that way.
  Anything with `data-focus` can take the focus; `data-first` takes it first.
- `vite.tv.config.ts` builds it into `dist-tv/` with relative paths, for
  webOS 5 (2020 TVs, Chromium 68) and later. webOS loads the app from
  `file://`, where Chromium 68 refuses module scripts (a black screen), so
  the build is `@vitejs/plugin-legacy`'s only: plain scripts, loaded by
  SystemJS, with core-js polyfills. core-js doesn't cover `Intl`:
  `formatRange` goes through `formatRange()` in `src/lib/format.ts`, and
  date formats name their parts rather than `dateStyle`/`timeStyle`.
  CSS isn't polyfilled either: no flex `gap` (margins instead), no
  `:where()` (the build turns Svelte's `:where(.svelte-…)` scopes into
  plain classes), no `aspect-ratio`, `min()`/`max()`/`clamp()` or `env()`
  (a plain value first, or set in `tv.css`). Before using newer CSS in the
  TV screens or in the components they share (MemoryPlayer, FolderPicker,
  EditedImage), check caniuse for Chrome 68.
- `tv/public/appinfo.json`: the webOS app description (id
  `lu.webcms.phototek`, icons, `disableBackHistoryAPI` so the app handles
  Back itself, an empty `requiredACG` as it calls no webOS services).
  `tools/build-tv.sh` sets the version in it and in Tizen's `config.xml`
  from `package.json`. LG's Seller Lounge refuses versions below 1.0.0.

## Try it on a computer

```bash
npm run dev:tv      # http://localhost:1430, at 1920 × 1080
```

The arrows, Enter (OK) and Escape (Back) act as the remote.

## Install it on an LG TV (Developer Mode)

1. On the TV, install **Developer Mode** from the LG Content Store and sign in
   with an LG developer account (free, at webostv.developer.lge.com). Switch
   **Dev Mode Status** on and let the TV restart. Then open Developer Mode
   again: it shows the TV's IP address, and the passphrase (6 characters)
   once **Key Server** is switched on.
2. On the Mac, once:
   - `npm install -g @webos-tools/cli` (the warnings about deprecated
     packages and install scripts don't matter);
   - `ares-setup-device` → **add**: a name (e.g. `TV Salon`), the TV's IP
     address, port `9922`, user `prisoner`, set as default;
   - with **Key Server on** in the TV's Developer Mode app:
     `ares-novacom --device "TV Salon" --getkey` (quotes when the name has
     a space), and the passphrase. "Failed to get ssh private key" means
     the Key Server is off or the TV isn't reachable at that address.
   - `ares-device --device "TV Salon"` checks the connection.
3. `tools/build-tv.sh install` builds, packages, installs and starts it on
   the default device (another one: `WEBOS_DEVICE="name"`).

Developer Mode lasts 50 hours at a time; the app's settings page has the
button that extends it.

To debug on the TV: `ares-inspect --device "TV Salon" --app
lu.webcms.phototek` prints a DevTools address to open in Chrome (console,
errors, the page). It takes one client at a time: start it again for the
next one.

## Photos on the TV

The viewer shows a photo's preview (1024 px, from the server's thumbnail
cache) at once, preloads its neighbours' previews, and fades the full
size in once the remote has rested on it for 0.7 s. On the LG OLED65CX a
preview takes ~35 ms to decode, a camera's 20 MP original ~0.8 s (and as
long to fetch from the NAS): loading several originals at once made moves
wait. The 1024 px preview looks fine on a 65" 4K TV.

Idea, if ever needed: a third thumbnail size on the server, 1920 px, for
TVs: sharp at once and far lighter than the original, for some more disk
space on the NAS and a longer first scan.

Memories play `light` on a TV (`MemoryPlayer`): previews only, decoded
before they show; no blurred copy behind upright photos; and lighter music
(a 1.2 s echo instead of 3 s, one voice per pad note). With originals, the
blur and the full music, the CX stuttered, sound included.

The home page's memories, trips and people take a NAS 7 to 15 s to work
out on a large library (an Intel Celeron, 80,000 photos): the server keeps
them until the index changes, and works them out again after each scan
(`Library::collections`).

## Samsung TVs (Tizen)

The same files, with `tv/tizen/config.xml` instead of `appinfo.json`:
`tools/build-tv.sh tizen` puts them in `build/tizen/`. The app registers the
media keys (Tizen sends them only when asked) and leaves through Tizen's own
call on Back from the home screen.

To package and install: Tizen Studio with the **TV Extensions**, a Samsung
certificate profile made in its Certificate Manager (named `phototek`, or set
`TIZEN_PROFILE`), and the TV in Developer Mode (Apps → type 12345 on the
remote → Developer Mode on, with the Mac's IP address). Then
`tools/build-tv.sh tizen` makes the `.wgt`, and Tizen Studio's Device
Manager installs it. Publishing goes through the Samsung Apps TV Seller
Office.

## Android TV

The Android app itself: on a TV (Android detects it, `isTelevision` in
plugins/photos), it opens this interface instead of the phone's. The
Android build bundles it (`build.beforeBuildCommand` in
`tauri.android.conf.json` copies `dist-tv/` into `dist/tv/`). The app shows
in the TV's launcher with its banner (`res/drawable-xhdpi/banner.png`), and
the manifest says it needs no touch screen, which Google Play asks of TV
apps. The remote's Back button reaches the app through Tauri's
`onBackButtonPress`. Most Android TVs give web views 960 × 540: the layout
(made for 1920 × 1080) scales to fit.

A test build can act as a TV on a phone: `VITE_PHOTOTEK_TV=1`.

## LG Content Store

Publishing needs an LG Seller Lounge account (seller.lgappstv.com), the
`.ipk`, a 1920 × 1080 screenshot set, icons (80 × 80 and 130 × 130, in
`tv/public/`), and the descriptions (`store/` has them for the phone stores).
LG reviews the app with a remote: the demo server (`Try the demo`) is how
the reviewer sees photos.

## Tested

On 2026-11-28, against the demo server:

- in Chrome at 1920 × 1080 and 960 × 540, driven by its keys: connecting, the
  rows, a day's grid, the viewer, Back with the focus put back, a memory
  playing;
- in the Android app on the emulator (as a TV, `VITE_PHOTOTEK_TV=1`): the
  switch to this interface, the D-pad, OK, and the Back button.

On 2026-12-02, on an LG OLED65CX (2020, webOS 5, Chromium 68), against the
demo server, driven over `ares-inspect` and then with the Magic Remote: the
home rows, a day's grid, the viewer (◀ ▶ through the photos, OK, Back), a
memory with ◀ ▶. The remote sends the arrows and Enter as a keyboard does,
and Back as `GoBack` / 461.

The slideshow too: `appinfo.json` asks for LG's "still image" screen saver
(`screenSaverProperties.preferredType: 3`, `useGalleryMode`), meant for
gallery apps on OLED TVs from webOS 5: the screen saver waits 30 minutes
instead of a few, and the picture is in Gallery mode. No app can switch it
off (LG's guide, webostv.developer.lge.com/develop/guides/screensaver).

Not yet: videos on the LG; Tizen (it needs Tizen Studio).
