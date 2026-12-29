#!/bin/sh
set -eu

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

BASE_DIR="/mnt/us/kindle-dashboard"
CONFIG_FILE="$BASE_DIR/config"
CURRENT_PNG="$BASE_DIR/current.png"
ROTATION_FILE="$BASE_DIR/rotation"
SETUP_LOCK_DIR="/tmp/kindle-setup-active"
LOCK_DIR="/tmp/kindle-dashboard-flip.lock"
LOG_FILE="/tmp/kindle-dashboard.log"

log() {
    printf '%s [flip] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" >> "$LOG_FILE"
}

if [ -d "$SETUP_LOCK_DIR" ]; then
    log "setup hotspot active; skipping flip"
    exit 0
fi

if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    exit 0
fi
trap 'rmdir "$LOCK_DIR" 2>/dev/null || true' EXIT INT TERM

if [ -f "$CONFIG_FILE" ]; then
    # shellcheck disable=SC1090
    . "$CONFIG_FILE"
fi

FBINK_BIN="${FBINK_BIN:-/var/local/bin/fbink}"

CURRENT_ROT="3"
if [ -r "$ROTATION_FILE" ]; then
    CURRENT_ROT=$(tr -d ' \r\n' < "$ROTATION_FILE" 2>/dev/null || echo 3)
elif [ -r /sys/class/graphics/fb0/rotate ]; then
    CURRENT_ROT=$(tr -d ' \r\n' < /sys/class/graphics/fb0/rotate 2>/dev/null || echo 3)
fi

if [ "$CURRENT_ROT" = "1" ]; then
    NEXT_ROT="3"
else
    NEXT_ROT="1"
fi

printf '%s\n' "$NEXT_ROT" > "$ROTATION_FILE"
if [ -w /sys/class/graphics/fb0/rotate ]; then
    echo "$NEXT_ROT" > /sys/class/graphics/fb0/rotate
fi

if [ -s "$CURRENT_PNG" ]; then
    "$FBINK_BIN" -c -f -g "file=$CURRENT_PNG" >/dev/null 2>>"$LOG_FILE" || true
fi

log "flipped framebuffer rotation $CURRENT_ROT -> $NEXT_ROT"
