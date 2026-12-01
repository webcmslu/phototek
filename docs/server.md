# Phototek server

The Phototek server runs on a NAS, next to the photos. It does the work the
desktop app does, but on the NAS itself:
- indexes the photo folder, which is fast because the disk is local,
- makes the thumbnails,
- finds the people and works out the memories and trips.

Then it serves the Phototek interface to any browser on the home network:
other computers, phones, tablets, and TV browsers such as LG's webOS or
Samsung's Tizen. Later the mobile and TV apps will use the same server.

The desktop apps (Mac, Windows, Linux) don't change and don't need it.

> **Changes:** favourites, albums, hidden photos and people's names can be
> changed in the browser. The server records them in the library's shared
> logs (`.phototek/devices/`), like every desktop app, so everyone sees them,
> and it reads the apps' changes at each scan. It never changes, moves or
> deletes a photo file. Imports, exports and edits applied to files stay in
> the desktop app.

## What's in it

| | |
|---|---|
| `src-tauri/core/` | The library code, shared with the desktop app |
| `src-tauri/server/src/main.rs` | Settings, routes and the password check |
| `src-tauri/server/src/library.rs` | The library and its background scans |
| `src-tauri/server/src/commands.rs` | `POST /api/<command>`: the desktop app's commands, same arguments and results |
| `src-tauri/server/src/access.rs` | Password, app tokens (`POST /api/login`) |
| `GET /api/events` | The app's events (scan progress, new photos, changes from other devices) as server-sent events |
| `src-tauri/server/src/media.rs` | `/thumb/<grid\|preview>/<fingerprint>` and `/photo/<fingerprint>` (with ranges, for videos) |
| `src/lib/platform.ts` | Browser mode: where the interface notices it isn't in Tauri |
| `src/lib/api.ts` | `invoke` goes to `/api/…` in a browser |

## Settings

| Variable | Meaning | Default |
|---|---|---|
| `PHOTOTEK_LIBRARY` | The photo folder | `/photos` |
| `PHOTOTEK_DATA` | Index, thumbnails, face models | `/data` |
| `PHOTOTEK_WEB` | The interface's files | `/web` |
| `PHOTOTEK_PORT` | The port | `8080` |
| `PHOTOTEK_PASSWORD` | Asked by the interface (in a browser or an app) | none |
| `PHOTOTEK_SCAN_EVERY` | Minutes between scans; `0` = at start only; `off` = only with "Check for new" | `30` |
| `PHOTOTEK_FACES` | `1` = find and group faces (downloads the models, 39 MB, once) | off |
| `PHOTOTEK_SETUP` | The folder where the NAS's volumes are mounted: the photo folders, their passwords, faces and search are then chosen in the browser and kept in `<data>/settings.json` (used by the App Central package) | off |
| `PHOTOTEK_CONTENT` | `1` = find what photos show, for search: "beach", "chien", "Geburtstag"… (downloads the model, 352 MB, once; see [search.md](search.md)) | off |

## Install on an ASUSTOR NAS

### The easy way: App Central

1. In **App Central**, install **Docker Engine** (once).
2. Download `phototek_<version>_x86-64.apk` from the
   [latest release](https://github.com/webcmslu/phototek/releases/latest).
3. In **App Central**, choose **Manual Install** (bottom left), pick the
   `.apk` and confirm. ADM warns that the app isn't from App Central: that's
   expected until Phototek is listed there. Leave **Enable port forwarding**
   unticked: it would open Phototek to the whole Internet (see "Outside the
   house" below).
4. Open **Phototek** from the ADM desktop (or go to `http://<NAS address>:8642`;
   ADM's own web server already has 8080).
   The first visit asks for the folder that holds your photos, an optional
   password, and whether to find people and search by content. Choose
   **Start Phototek**.

That's all. The first scan of a large library takes a while; after that,
only new photos are read. **Updates:** install the newer `.apk` the same
way; the settings, index and thumbnails stay. Settings → **Server
settings…** changes the folder or the password later, and adds more
folders (see "Several photo folders" below).

What the package does (`nas/asustor/CONTROL/`, built by
`tools/build-asustor.sh`, attached to each release): it runs the server
image of the same version as a Docker container named `phototek`, with
every volume (`/volume1`, `/volume2`…) mounted under `/nas` for the setup
page to choose from, and its data in the **Docker** shared folder
(`Docker/phototek`). Uninstalling removes the container and keeps that
folder.

### By hand: Portainer

For other NAS brands, an ARM model, or to set everything yourself.

1. **Docker.** In **App Central**, install **Docker Engine** and
   **Portainer CE**. The first time Portainer opens, it asks you to create
   its own administrator (a user name and password of your choice, kept on
   the NAS): no portainer.io account is needed. Then choose the **local**
   environment.
2. **Folders.** In **File Explorer**, create a folder for the server's data,
   e.g. `Docker/phototek`. Note the path of your photos share, e.g.
   `/volume1/Photos`.
3. **The container.** In Portainer, go to **Stacks → Add stack**, give it a
   name (`phototek`), paste `src-tauri/server/compose.yaml` in the editor,
   change the two folders and the password, then **Deploy the stack**.
   Portainer downloads the image (`ghcr.io/webcmslu/phototek-server`, for
   Intel and AMD processors) by itself.
4. **Updates.** In Portainer, open the stack and choose **Update the stack**
   with **Re-pull image** on, or pin a version (`:0.1.24`) in `image:`.
5. **Open it.** Go to `http://<NAS address>:8642` in a browser. On a phone,
   "Add to Home Screen" makes it look like an app.

For an ARM model, build the image yourself and import it in Portainer
(**Images → Import**), then write `image: phototek-server` in the stack:
```sh
docker buildx build --platform linux/arm64 -f src-tauri/server/Dockerfile \
  -t phototek-server --output type=docker,dest=phototek-server.tar .
```

### Outside the house

Don't open Phototek's port (8642) on the router. Use ASUSTOR's **EZ-Connect** or a VPN
(e.g. Tailscale, which has an ASUSTOR app), so that only your devices can
reach it.

## Several photo folders

With `PHOTOTEK_SETUP` (the App Central package), **Server settings…** can
list several photo folders, e.g. yours, your parents' and your children's.
Each one has a name, its own password (or none), its own index and its own
address on the server: `http://<NAS>:8642/l/<id>/`, where the id comes
from the name ("Parents" → `parents`) and never changes.

- **The home page** (`http://<NAS>:8642/`) lists the folders by name, with
  a lock on those with a password. `GET /api/folders` gives that list, with
  no password (names only, no paths).
- **The first folder** is also at the server's own address, as when there
  was only one: apps connected before keep working.
- **The settings** have their own password, the **admin password**. A
  server set up before there were several folders keeps its password as
  the admin password and on its folder; `settings.json` is converted the
  first time it is read.
- **Shared:** the thumbnails (named by content, so a photo in two folders
  has one), the face and search models, and the scans (one folder at a
  time). Each folder's index is in `<data>/libraries/<id>/`; the first
  folder of an older server keeps its index at the top of `<data>`.
- **In the apps**, after connecting, a server with several folders shows
  them; **‹ Folders** switches. A folder's login is remembered, so going
  back doesn't ask its password again.
- **Phone backups** go into the folder the phone is connected to.

## From the desktop app

On the welcome screen, **Connect to a Phototek server…** asks for the
address (e.g. `nas.local:8642`) and the password, if there is one. The app
then shows the server's library. It is remembered under **Phototek
servers**, and "‹ Libraries" goes back to the computer's own libraries.

This is also how several computers share one library: each one opens it
through the server instead of indexing it again. The mobile apps will
connect the same way.

**How access works** (`server/src/access.rs`), for each folder:
- **The interface** (in a browser or an app) calls `POST /api/login` (or
  `/l/<id>/api/login`) once and gets a token; in a browser it is kept in
  `localStorage`. Scripts can still use HTTP Basic (any user name), but no
  browser prompt is sent: the page asks for the password itself.
- **Apps** call `POST /api/login` once and get a token. They send it as
  `Authorization: Bearer …`, or as `?t=…` on photo URLs, since an `<img>`
  can't send headers.
- **Tokens** survive restarts. Only their hashes are stored, in
  `<data>/sessions.json`, and a new password cancels them all.
- **CORS** lets the apps (`tauri://localhost` and the like) call the
  server. WebKit allows these `http://` requests from the app's page once
  the server answers with CORS (tested in WKWebView).

## Running it on a computer (development)

```sh
npm run build                                   # the interface, in dist/
cd src-tauri
PHOTOTEK_LIBRARY=~/Pictures PHOTOTEK_DATA=/tmp/phototek PHOTOTEK_WEB=../dist \
  cargo run -p phototek-server
```

Then open http://localhost:8080.

## Photos from phones

The phone app backs up its photos to the server: they go into
`Phones/<phone name>/<year>/<month>/` in the photo folder, never over another
file, and a photo the library already has isn't stored twice. The photo
folder must be mounted writable for that (it is in `compose.yaml`; with
`:ro` the phone is told uploads can't be stored).

## Next

- **An ARM image** (`arm64`), for the few ARM NAS.
- The phone apps are in [mobile.md](mobile.md).
- **TV apps** (webOS,
  Tizen), on the same API.
