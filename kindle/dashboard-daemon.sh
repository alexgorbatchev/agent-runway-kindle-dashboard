#!/bin/sh
set -eu

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

BASE_DIR="/mnt/us/kindle-dashboard"
CONFIG_FILE="$BASE_DIR/config"
DISABLE_FLAG="$BASE_DIR/DISABLE"
REFRESH_SCRIPT="$BASE_DIR/dashboard-refresh.sh"
TOUCH_SCRIPT="$BASE_DIR/touch-listener.lua"
LOG_FILE="/tmp/kindle-dashboard.log"

log() {
    printf '%s [daemon] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" >> "$LOG_FILE"
}

if [ -f "$DISABLE_FLAG" ]; then
    log "DISABLE flag present; leaving stock UI untouched"
    exit 0
fi

if [ ! -f "$CONFIG_FILE" ]; then
    log "missing config: $CONFIG_FILE"
    exit 1
fi

# shellcheck disable=SC1090
. "$CONFIG_FILE"

REFRESH_INTERVAL="${REFRESH_INTERVAL:-600}"
DISABLE_USB_MOUNTING="${DISABLE_USB_MOUNTING:-1}"
TOUCH_DEVICE="${TOUCH_DEVICE:-/dev/input/event1}"

is_usb_plugged() {
    if [ -r /sys/class/power_supply/max77696-charger/online ]; then
        val=$(cat /sys/class/power_supply/max77696-charger/online 2>/dev/null || echo 0)
        [ "$val" = "1" ] && return 0
        return 1
    fi
    info=$(lipc-get-prop com.lab126.powerd battStateInfo 2>/dev/null || true)
    case "$info" in
        *'"usb":true'*) return 0 ;;
        *) return 1 ;;
    esac
}

# Wait briefly on boot for Wi-Fi and SSH to settle before stopping the stock UI stack.
sleep 5

log "stopping stock Kindle UI and X11 stack"
initctl stop lab126_gui >/dev/null 2>&1 || true
initctl stop x >/dev/null 2>&1 || true

if [ "$DISABLE_USB_MOUNTING" = "1" ]; then
    log "locking USB to charge-only mode"
    lipc-set-prop com.lab126.volumd disableMounting 1 >/dev/null 2>&1 || true
fi

TOUCH_PID=""
cleanup() {
    if [ -n "$TOUCH_PID" ]; then
        kill "$TOUCH_PID" 2>/dev/null || true
    fi
}
trap cleanup EXIT INT TERM

if [ -r "$TOUCH_DEVICE" ] && [ -f "$TOUCH_SCRIPT" ] && command -v lua >/dev/null 2>&1; then
    lua "$TOUCH_SCRIPT" "$TOUCH_DEVICE" "/bin/sh $REFRESH_SCRIPT" >>"$LOG_FILE" 2>&1 &
    TOUCH_PID=$!
    log "started double-tap listener (pid=$TOUCH_PID on $TOUCH_DEVICE)"
fi

# Initial refresh on startup.
lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true
/bin/sh "$REFRESH_SCRIPT" || true

while true; do
    if is_usb_plugged; then
        # Plugged in: stay awake, auto-refresh every REFRESH_INTERVAL, instant double-tap active.
        lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true
        ev=$(lipc-wait-event -s "$REFRESH_INTERVAL" com.lab126.powerd usbPlugOut 2>/dev/null || true)
        case "$ev" in
            *usbPlugOut*)
                log "USB unplugged; switching to battery deep-sleep mode"
                continue
                ;;
        esac
        if is_usb_plugged; then
            /bin/sh "$REFRESH_SCRIPT" || true
        fi
    else
        # Unplugged: allow deep sleep with last dashboard frozen on e-ink; wake on power button or USB plug-in.
        log "unplugged; allowing deep sleep until power button or USB plug-in"
        lipc-set-prop com.lab126.powerd preventScreenSaver 0 >/dev/null 2>&1 || true
        ev=$(lipc-wait-event com.lab126.powerd resuming,wakeupFromSuspend,usbPlugIn 2>/dev/null || true)
        log "woke on powerd event: ${ev:-none}"
        lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true
        sleep 2
        /bin/sh "$REFRESH_SCRIPT" || true
    fi
done
