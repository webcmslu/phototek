#!/bin/sh
# Removes the container and its image. Docker/phototek (settings, index,
# thumbnails) and the photos stay: reinstalling picks up where it was.
here="$(cd "$(dirname "$0")" && pwd)"
[ -f "$here/common.sh" ] || here="$APKG_PKG_DIR/CONTROL"
. "$here/common.sh"
container_exists && "$DOCKER" rm -f "$CONTAINER" >/dev/null
"$DOCKER" image rm "$IMAGE" >/dev/null 2>&1
exit 0
