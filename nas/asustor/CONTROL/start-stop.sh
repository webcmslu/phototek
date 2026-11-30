#!/bin/sh
# ADM starts and stops the app (App Central, boot, shutdown).
here="$(cd "$(dirname "$0")" && pwd)"
[ -f "$here/common.sh" ] || here="$APKG_PKG_DIR/CONTROL"
. "$here/common.sh"
case "$1" in
  start)
    if container_exists; then
      "$DOCKER" start "$CONTAINER" >/dev/null
    else
      create_container >/dev/null
    fi
    ;;
  stop)
    container_exists && "$DOCKER" stop "$CONTAINER" >/dev/null
    ;;
  reload | restart)
    container_exists && "$DOCKER" restart "$CONTAINER" >/dev/null
    ;;
  *)
    echo "usage: $0 {start|stop|reload}"
    exit 1
    ;;
esac
exit 0
