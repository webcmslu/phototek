#!/usr/bin/env bash
# Builds the TV app (dist-tv/) and packages it:
#   tools/build-tv.sh                 LG webOS: build/lu.webcms.phototek_<version>_all.ipk
#   tools/build-tv.sh install         … and installs it on the default LG TV of
#                                     ares-setup-device (or WEBOS_DEVICE="TV Salon")
#   tools/build-tv.sh tizen           Samsung: build/tizen/ (and a .wgt with Tizen Studio)
# Android TV is the Android app itself (tools/build-android.sh): on a TV it
# shows this interface.
#
# LG's tools, once:      npm install -g @webos-tools/cli
# Samsung's tools:       Tizen Studio with the TV extension, and a Samsung
#                        certificate profile (docs/tv.md)
set -euo pipefail
cd "$(dirname "$0")/.."

npm run build:tv
mkdir -p build
# The TV packages carry the app's version (package.json), set at each release.
version=$(node -p "require('./package.json').version")
# LG's Seller Lounge refuses versions below 1.0.0, so the webOS package is one
# major version ahead of the app: 0.1.35 is 1.1.35 on LG. It still grows with
# every release, as the store requires.
webos_version=$(node -p "const [a, ...r] = process.argv[1].split('.'); [Number(a) + 1, ...r].join('.')" "$version")
node -e '
  const f = "dist-tv/appinfo.json", fs = require("fs");
  const a = JSON.parse(fs.readFileSync(f)); a.version = process.argv[1];
  fs.writeFileSync(f, JSON.stringify(a, null, 2) + "\n");' "$webos_version"

if [ "${1:-}" = "tizen" ]; then
  rm -rf build/tizen
  cp -R dist-tv build/tizen
  rm -f build/tizen/appinfo.json build/tizen/icon.png
  sed "s/ version=\"[0-9.]*\" viewmodes/ version=\"$version\" viewmodes/" tv/tizen/config.xml > build/tizen/config.xml
  if command -v tizen >/dev/null; then
    tizen package -t wgt -s "${TIZEN_PROFILE:-phototek}" -- build/tizen
    echo "Packaged: $(ls -t build/tizen/*.wgt | head -1)"
  else
    echo "The Samsung app is in build/tizen/. To package it: Tizen Studio's tizen CLI (docs/tv.md)."
  fi
  exit 0
fi

if ! command -v ares-package >/dev/null; then
  echo "The TV app is built in dist-tv/. To package it, install LG's tools: npm install -g @webos-tools/cli"
  exit 0
fi
ares-package dist-tv -o build
ipk=$(ls -t build/lu.webcms.phototek_*.ipk | head -1)
echo "Packaged: $ipk"
if [ "${1:-}" = "install" ]; then
  device=()
  [ -n "${WEBOS_DEVICE:-}" ] && device=(--device "$WEBOS_DEVICE")
  ares-install ${device[@]+"${device[@]}"} "$ipk"
  ares-launch ${device[@]+"${device[@]}"} lu.webcms.phototek
fi
