#!/bin/sh
# Builds the ASUSTOR App Central package: dist-nas/phototek_<version>_x86-64.apk.
# It holds no program, only ADM's scripts (nas/asustor/CONTROL), which run the
# server image of the same version in Docker. Install it with App Central →
# Manual Install. See docs/server.md.
set -eu
cd "$(dirname "$0")/.."
version="${1:-$(node -p 'require("./package.json").version')}"
out=dist-nas
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/CONTROL" "$out"
cp nas/asustor/CONTROL/* "$work/CONTROL/"
for file in "$work"/CONTROL/*.sh "$work/CONTROL/config.json"; do
  sed "s/__VERSION__/$version/g" "$file" > "$file.new" && mv "$file.new" "$file"
done
chmod 755 "$work"/CONTROL/*.sh

python3 - "$work" "$out/phototek_${version}_x86-64.apk" <<'PY'
import io, os, sys, tarfile, zipfile
work, apk = sys.argv[1], sys.argv[2]

def tar(add):
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz", format=tarfile.GNU_FORMAT) as archive:
        add(archive)
    return buffer.getvalue()

def owned_by_root(info):
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    return info

# As ASUSTOR's apkg-tools: the CONTROL folder's files at the archive's
# root ("./config.json"…), owned by root.
def control(archive):
    archive.add(os.path.join(work, "CONTROL"), arcname=".", recursive=False, filter=owned_by_root)
    for name in sorted(os.listdir(os.path.join(work, "CONTROL"))):
        archive.add(os.path.join(work, "CONTROL", name), arcname="./" + name, filter=owned_by_root)

def data(archive):
    # No program files: the server is the Docker image.
    info = owned_by_root(tarfile.TarInfo("./README"))
    text = b"Phototek runs as the Docker container 'phototek'; see CONTROL/common.sh.\n"
    info.size = len(text)
    archive.addfile(info, io.BytesIO(text))

with zipfile.ZipFile(apk, "w", zipfile.ZIP_DEFLATED) as out:
    out.writestr("apkg-version", "2.0\n")
    out.writestr("control.tar.gz", tar(control))
    out.writestr("data.tar.gz", tar(data))
print(apk)
PY
