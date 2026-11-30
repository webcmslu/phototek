# Shared by the App Central scripts: runs the Phototek server image in Docker.
IMAGE="ghcr.io/webcmslu/phototek-server:__VERSION__"
CONTAINER=phototek
PORT=8642
DOCKER="$(command -v docker 2>/dev/null || echo /usr/local/AppCentral/docker-ce/bin/docker)"

# The index and thumbnails: in the Docker shared folder (config.json), on
# whichever volume it is.
data_dir() {
  for share in /volume[1-9]*/Docker; do
    if [ -d "$share" ]; then
      echo "$share/phototek"
      return
    fi
  done
  echo /volume1/Docker/phototek
}

# Creates and starts the container. Every data volume is mounted under /nas,
# where the setup page lists the folders to choose from (volume0 is ADM's
# own). umask 000: the ".phototek" folder it creates stays writable for the
# desktop apps reaching the library over SMB.
create_container() {
  data="$(data_dir)"
  mkdir -p "$data"
  volumes=""
  for volume in /volume[1-9]*; do
    [ -d "$volume" ] && volumes="$volumes -v $volume:/nas/$(basename "$volume")"
  done
  # shellcheck disable=SC2086
  "$DOCKER" run -d --name "$CONTAINER" --restart unless-stopped \
    -p "$PORT:8080" $volumes -v "$data:/data" \
    -e PHOTOTEK_SETUP=/nas -e TZ="${AS_NAS_TIMEZONE:-UTC}" \
    "$IMAGE" sh -c 'umask 000 && exec phototek-server'
}

container_exists() {
  "$DOCKER" container inspect "$CONTAINER" >/dev/null 2>&1
}
