# App Central listing

What ASUSTOR's developer portal asks for when submitting Phototek. The
package itself is the `.apk` attached to each release (job `asustor`, built
by `tools/build-asustor.sh` from `nas/asustor/CONTROL/`).

| Field | Value |
|---|---|
| Developer account | olivier@webcms.lu |
| Contact email (also in `CONTROL/config.json`) | phototek@webcms.lu |
| Privacy statement (`privacy-statement` in `config.json`) | https://phototek.webcms.lu/privacy/ |
| Website | https://phototek.webcms.lu |
| Icon, 256 × 256 | `../CONTROL/icon.png` |
| Screenshot, 600 × 300 | `screenshot-600x300.png` (and `screenshot-1200x600.png`) |
| Description | `../CONTROL/description.txt` |
| Architecture | x86-64 (the server image is amd64) |
| Needs | Docker Engine (App Central), ADM 4.1 or later |
| Port | 8642 |
| Licence | GPL v3 |

The screenshots are the demo's Collections page
(https://demo-phototek.webcms.lu), with the demo card closed.
