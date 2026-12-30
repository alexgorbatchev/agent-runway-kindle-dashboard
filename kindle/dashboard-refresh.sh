#!/bin/sh
set -eu

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

BASE_DIR="/mnt/us/kindle-dashboard"
CONFIG_FILE="$BASE_DIR/config"
CURRENT_PNG="$BASE_DIR/current.png"
ROTATION_FILE="$BASE_DIR/rotation"
TMP_PNG="/tmp/kindle-dashboard-next.png"
LOCK_DIR="/tmp/kindle-dashboard-refresh.lock"
SETUP_LOCK_DIR="/tmp/kindle-setup-active"
WIFI_OK_FLAG="/tmp/kindle-dashboard-wifi-ok"
LOG_FILE="/tmp/kindle-dashboard.log"

log() {
    printf '%s [refresh] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" >> "$LOG_FILE"
}

if [ -d "$SETUP_LOCK_DIR" ]; then
    log "setup hotspot active; skipping refresh"
    exit 0
fi

if [ ! -f "$CONFIG_FILE" ]; then
    log "missing config: $CONFIG_FILE"
    exit 1
fi

# shellcheck disable=SC1090
. "$CONFIG_FILE"

FBINK_BIN="${FBINK_BIN:-/var/local/bin/fbink}"
TIMEZONE="${TIMEZONE:-UTC}"
WIFI_CONNECT_TIMEOUT="${WIFI_CONNECT_TIMEOUT:-35}"

if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    log "refresh already in progress; skipping"
    exit 0
fi
cleanup() {
    rm -f "$TMP_PNG"
    rmdir "$LOCK_DIR" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

# Ensure wireless is enabled and wait up to WIFI_CONNECT_TIMEOUT seconds for wlan0 IPv4.
lipc-set-prop com.lab126.cmd wirelessEnable 1 >/dev/null 2>&1 || true
i=0
IP=""
while [ "$i" -lt "$WIFI_CONNECT_TIMEOUT" ]; do
    if [ -d "$SETUP_LOCK_DIR" ]; then
        exit 0
    fi
    IP=$(ifconfig wlan0 2>/dev/null | sed -n 's/.*inet addr:\([0-9.]*\).*/\1/p' | head -n 1 || true)
    if [ -n "$IP" ]; then
        break
    fi
    sleep 1
    i=$((i + 1))
done

if [ -z "$IP" ]; then
    log "wifi not ready after ${WIFI_CONNECT_TIMEOUT}s; keeping last image"
    exit 2
fi

: > "$WIFI_OK_FLAG"

FETCH_URL="$DASHBOARD_URL"
case "$FETCH_URL" in
    *"tz="*) ;;
    *"?"*) FETCH_URL="${FETCH_URL}&tz=${TIMEZONE}" ;;
    *) FETCH_URL="${FETCH_URL}?tz=${TIMEZONE}" ;;
esac

if [ -n "${AUTH_TOKEN:-}" ]; then
    if ! curl -fsSL --max-time 25 -H "Authorization: Bearer ${AUTH_TOKEN}" -o "$TMP_PNG" "$FETCH_URL" 2>>"$LOG_FILE"; then
        log "fetch failed; keeping last image"
        exit 1
    fi
else
    if ! curl -fsSL --max-time 25 -o "$TMP_PNG" "$FETCH_URL" 2>>"$LOG_FILE"; then
        log "fetch failed; keeping last image"
        exit 1
    fi
fi

# Verify PNG magic header (89 50 4e 47) and reasonable size before replacing current image.
MAGIC=$(dd if="$TMP_PNG" bs=4 count=1 2>/dev/null | od -An -tx1 | tr -d ' \n' || true)
SIZE=$(wc -c < "$TMP_PNG" | tr -d ' ' || echo 0)
if [ "$MAGIC" != "89504e47" ] || [ "$SIZE" -lt 1000 ]; then
    log "invalid PNG response (magic=$MAGIC size=$SIZE); keeping last image"
    exit 1
fi

# The USB partition is FAT, where mv from /tmp warns about ownership; the exit trap removes TMP_PNG.
cp "$TMP_PNG" "$CURRENT_PNG"
if [ -r "$ROTATION_FILE" ] && [ -w /sys/class/graphics/fb0/rotate ]; then
    SAVED_ROT=$(tr -d ' \r\n' < "$ROTATION_FILE" 2>/dev/null || true)
    if [ "$SAVED_ROT" = "1" ] || [ "$SAVED_ROT" = "3" ]; then
        echo "$SAVED_ROT" > /sys/class/graphics/fb0/rotate
    fi
fi
"$FBINK_BIN" -c -f -g "file=$CURRENT_PNG" >/dev/null 2>>"$LOG_FILE"
log "rendered $SIZE bytes from $DASHBOARD_URL"
