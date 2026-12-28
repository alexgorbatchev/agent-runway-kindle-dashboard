#!/bin/sh
set -eu

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

BASE_DIR="/mnt/us/kindle-dashboard"
CONFIG_FILE="$BASE_DIR/config"
CURRENT_PNG="$BASE_DIR/current.png"
TMP_PNG="/tmp/kindle-dashboard-next.png"
LOCK_DIR="/tmp/kindle-dashboard-refresh.lock"
LOG_FILE="/tmp/kindle-dashboard.log"

log() {
    printf '%s [refresh] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" >> "$LOG_FILE"
}

if [ ! -f "$CONFIG_FILE" ]; then
    log "missing config: $CONFIG_FILE"
    exit 1
fi

# shellcheck disable=SC1090
. "$CONFIG_FILE"

FBINK_BIN="${FBINK_BIN:-/var/local/bin/fbink}"
TIMEZONE="${TIMEZONE:-UTC}"

if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    log "refresh already in progress; skipping"
    exit 0
fi
cleanup() {
    rm -f "$TMP_PNG"
    rmdir "$LOCK_DIR" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

# Ensure wireless is enabled and wait up to 30s for wlan0 IPv4 after wake/boot.
lipc-set-prop com.lab126.cmd wirelessEnable 1 >/dev/null 2>&1 || true
i=0
IP=""
while [ "$i" -lt 30 ]; do
    IP=$(ifconfig wlan0 2>/dev/null | sed -n 's/.*inet addr:\([0-9.]*\).*/\1/p' | head -n 1 || true)
    if [ -n "$IP" ]; then
        break
    fi
    sleep 1
    i=$((i + 1))
done

if [ -z "$IP" ]; then
    log "wifi not ready after 30s; keeping last image"
    exit 1
fi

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

mv "$TMP_PNG" "$CURRENT_PNG"
"$FBINK_BIN" -c -f -g "file=$CURRENT_PNG" >/dev/null 2>>"$LOG_FILE"
log "rendered $SIZE bytes from $DASHBOARD_URL"
