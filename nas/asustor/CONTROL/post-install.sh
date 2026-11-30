#!/bin/sh
# After install or upgrade: the new image, in a new container. The settings,
# index and thumbnails stay in Docker/phototek.
here="$(cd "$(dirname "$0")" && pwd)"
[ -f "$here/common.sh" ] || here="$APKG_PKG_DIR/CONTROL"
. "$here/common.sh"
"$DOCKER" pull "$IMAGE" || exit 1
container_exists && "$DOCKER" rm -f "$CONTAINER" >/dev/null
create_container >/dev/null || exit 1
exit 0
