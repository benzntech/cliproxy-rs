#!/bin/sh
# Seed the image-local plugins into the persistent /data volume, then run cliproxy.
# A mounted volume masks anything the image writes to /data, so the locally built
# .so files (cpa-smart-router, jailbreaks) must be copied in at every boot. Store
# plugins auto-download to the same directory; never clobber a file the user placed.
set -eu

case "$(uname -m)" in
  x86_64)  ARCH=amd64 ;;
  aarch64) ARCH=arm64 ;;
  *) ARCH="$(uname -m)" ;;
esac

PLUGINS_DIR=/data/plugins
SEED_DIR=/usr/local/share/cliproxy/plugins
TARGET_DIR="$PLUGINS_DIR/linux/$ARCH"

mkdir -p "$TARGET_DIR"
if [ -d "$SEED_DIR" ]; then
  for so in "$SEED_DIR"/*.so; do
    [ -e "$so" ] || continue
    dest="$TARGET_DIR/$(basename "$so")"
    if [ ! -e "$dest" ]; then
      install -m 0755 "$so" "$dest"
      echo "seeded $(basename "$so") into $TARGET_DIR"
    fi
  done
fi

exec cliproxy --config /data/config.yaml "$@"
