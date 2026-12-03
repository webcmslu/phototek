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
