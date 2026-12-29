#!/bin/sh
set -eu

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

BASE_DIR="/mnt/us/kindle-dashboard"
BIN_DIR="$BASE_DIR/bin"
CONFIG_FILE="$BASE_DIR/config"
CURRENT_PNG="$BASE_DIR/current.png"
REFRESH_SCRIPT="$BASE_DIR/dashboard-refresh.sh"
WIFI_ADD_SCRIPT="$BASE_DIR/wifi-add.sh"
HOSTAPD_BIN="$BIN_DIR/hostapd"
PORTAL_BIN="$BIN_DIR/kindle-portal"
LOCK_DIR="/tmp/kindle-setup-active"
LOG_FILE="/tmp/kindle-dashboard.log"

AP_IP="192.168.4.1"
AP_URL="http://${AP_IP}"
SCAN_FILE="/tmp/kindle-wifi-scan.txt"
PROFILES_FILE="/tmp/kindle-wifi-profiles.txt"
RESULT_FILE="/tmp/kindle-portal-result.json"
ERROR_FILE="/tmp/kindle-setup-error.json"
SETUP_PNG="/tmp/kindle-setup-screen.png"
STATUS_PNG="/tmp/kindle-setup-status.png"
HOSTAPD_CONF="/tmp/kindle-hostapd.conf"
UDHCPD_CONF="/tmp/kindle-udhcpd.conf"
UDHCPD_LEASES="/tmp/kindle-udhcpd.leases"
DNSD_CONF="/tmp/kindle-dnsd.conf"

log() {
    printf '%s [setup] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" >> "$LOG_FILE"
}

escape_lipc_str() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

current_connected_essid() {
    CUR_OUT=$(lipc-hash-prop -n com.lab126.wifid currentEssid 2>/dev/null || true)
    case "$CUR_OUT" in
        *'connected = "yes"'*)
            printf '%s\n' "$CUR_OUT" | sed -n 's/^[[:space:]]*essid = "\(.*\)"$/\1/p' | head -n 1
            ;;
        *)
            ;;
    esac
}

if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    log "setup hotspot already active; skipping"
    exit 0
fi

if [ -f "$CONFIG_FILE" ]; then
    # shellcheck disable=SC1090
    . "$CONFIG_FILE"
fi

FBINK_BIN="${FBINK_BIN:-/var/local/bin/fbink}"
HOTSPOT_SSID="${HOTSPOT_SSID:-Kindle-Runway-Setup}"
HOTSPOT_PSK="${HOTSPOT_PSK:-}"
SETUP_TIMEOUT="${SETUP_TIMEOUT:-300}"
AP_CHANNEL="${AP_CHANNEL:-6}"
WIFI_VERIFY_TIMEOUT="${WIFI_VERIFY_TIMEOUT:-25}"
MAX_SETUP_ATTEMPTS="${MAX_SETUP_ATTEMPTS:-3}"

if [ ! -x "$HOSTAPD_BIN" ] || [ ! -x "$PORTAL_BIN" ]; then
    log "missing setup binaries in $BIN_DIR; cannot start hotspot"
    rmdir "$LOCK_DIR" 2>/dev/null || true
    exit 1
fi

HOSTAPD_PID=""
UDHCPD_PID=""
DNSD_PID=""
FW_OPENED="0"
RADIO_STOPPED="0"
LOCK_HELD="1"

teardown_ap() {
    if [ -n "$DNSD_PID" ]; then
        kill "$DNSD_PID" 2>/dev/null || true
        DNSD_PID=""
    fi
    if [ -n "$UDHCPD_PID" ]; then
        kill "$UDHCPD_PID" 2>/dev/null || true
        UDHCPD_PID=""
    fi
    if [ -n "$HOSTAPD_PID" ]; then
        kill "$HOSTAPD_PID" 2>/dev/null || true
        sleep 1
        kill -9 "$HOSTAPD_PID" 2>/dev/null || true
        HOSTAPD_PID=""
    fi

    if [ "$FW_OPENED" = "1" ]; then
        iptables -D INPUT -i wlan0 -p tcp --dport 80 -j ACCEPT 2>/dev/null || true
        iptables -D INPUT -i wlan0 -p udp --dport 53 -j ACCEPT 2>/dev/null || true
        iptables -D INPUT -i wlan0 -p udp --dport 67 -j ACCEPT 2>/dev/null || true
        FW_OPENED="0"
    fi

    rm -f "$HOSTAPD_CONF" "$UDHCPD_CONF" "$UDHCPD_LEASES" "$DNSD_CONF" "$SCAN_FILE" "$PROFILES_FILE" "$SETUP_PNG"

    if [ "$RADIO_STOPPED" = "1" ]; then
        log "restoring managed Wi-Fi client stack"
        ifconfig wlan0 0.0.0.0 down 2>/dev/null || true
        iw dev wlan0 set type managed 2>/dev/null || true
        ifconfig wlan0 up 2>/dev/null || true
        initctl start wifis >/dev/null 2>&1 || true
        sleep 1
        initctl start wifid >/dev/null 2>&1 || true
        sleep 2
        lipc-set-prop com.lab126.cmd wirelessEnable 1 >/dev/null 2>&1 || true
        RADIO_STOPPED="0"
    fi
}

cleanup() {
    teardown_ap
    rm -f "$RESULT_FILE" "$ERROR_FILE" "$STATUS_PNG"
    if [ "$LOCK_HELD" = "1" ]; then
        rmdir "$LOCK_DIR" 2>/dev/null || true
        LOCK_HELD="0"
    fi
}
trap cleanup EXIT INT TERM

rm -f "$ERROR_FILE"
ERROR_BANNER=""
ATTEMPT=0

lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true

while [ "$ATTEMPT" -lt "$MAX_SETUP_ATTEMPTS" ]; do
    ATTEMPT=$((ATTEMPT + 1))
    log "starting Wi-Fi setup hotspot ($HOTSPOT_SSID, timeout=${SETUP_TIMEOUT}s, attempt=${ATTEMPT}/${MAX_SETUP_ATTEMPTS})"

    # Scan nearby networks and saved SSID names before taking over wlan0.
    lipc-set-prop com.lab126.cmd wirelessEnable 1 >/dev/null 2>&1 || true
    lipc-set-prop com.lab126.wifid scan 1 >/dev/null 2>&1 || true
    sleep 3
    lipc-hash-prop -n com.lab126.wifid scanList > "$SCAN_FILE" 2>/dev/null || : > "$SCAN_FILE"
    lipc-hash-prop -n com.lab126.wifid profileData 2>/dev/null | grep -v 'psk =' > "$PROFILES_FILE" || : > "$PROFILES_FILE"

    # Render and display the QR code setup screen on e-ink.
    if [ -n "$ERROR_BANNER" ]; then
        "$PORTAL_BIN" setup-screen \
            --output "$SETUP_PNG" \
            --ssid "$HOTSPOT_SSID" \
            --password "$HOTSPOT_PSK" \
            --portal-url "$AP_URL" \
            --timeout-secs "$SETUP_TIMEOUT" \
            --error-banner "$ERROR_BANNER" 2>>"$LOG_FILE" || true
    else
        "$PORTAL_BIN" setup-screen \
            --output "$SETUP_PNG" \
            --ssid "$HOTSPOT_SSID" \
            --password "$HOTSPOT_PSK" \
            --portal-url "$AP_URL" \
            --timeout-secs "$SETUP_TIMEOUT" 2>>"$LOG_FILE" || true
    fi
    if [ -s "$SETUP_PNG" ]; then
        "$FBINK_BIN" -c -f -g "file=$SETUP_PNG" >/dev/null 2>>"$LOG_FILE" || true
    fi

    # Stop Kindle client Wi-Fi stack and configure wlan0 in AP mode.
    RADIO_STOPPED="1"
    initctl stop wifid >/dev/null 2>&1 || true
    initctl stop wifis >/dev/null 2>&1 || true
    killall udhcpc 2>/dev/null || true
    sleep 1

    ifconfig wlan0 "$AP_IP" netmask 255.255.255.0 up 2>>"$LOG_FILE"

    cat > "$HOSTAPD_CONF" <<EOF
interface=wlan0
driver=nl80211
ssid=${HOTSPOT_SSID}
hw_mode=g
channel=${AP_CHANNEL}
auth_algs=1
EOF

    if [ -n "$HOTSPOT_PSK" ]; then
        cat >> "$HOSTAPD_CONF" <<EOF
wpa=2
wpa_passphrase=${HOTSPOT_PSK}
wpa_key_mgmt=WPA-PSK
rsn_pairwise=CCMP
EOF
    fi
    chmod 0600 "$HOSTAPD_CONF"

    cat > "$UDHCPD_CONF" <<EOF
start 192.168.4.10
end 192.168.4.50
interface wlan0
lease_file ${UDHCPD_LEASES}
opt subnet 255.255.255.0
opt router ${AP_IP}
opt dns ${AP_IP}
opt lease 3600
EOF
    : > "$UDHCPD_LEASES"

    cat > "$DNSD_CONF" <<EOF
* ${AP_IP}
EOF

    # Allow DHCP, DNS, and HTTP portal traffic on wlan0 while AP mode is active.
    iptables -I INPUT 1 -i wlan0 -p udp --dport 67 -j ACCEPT
    iptables -I INPUT 1 -i wlan0 -p udp --dport 53 -j ACCEPT
    iptables -I INPUT 1 -i wlan0 -p tcp --dport 80 -j ACCEPT
    FW_OPENED="1"

    "$HOSTAPD_BIN" "$HOSTAPD_CONF" >>"$LOG_FILE" 2>&1 &
    HOSTAPD_PID=$!
    sleep 2

    if ! kill -0 "$HOSTAPD_PID" 2>/dev/null; then
        log "hostapd exited early; aborting setup hotspot"
        exit 1
    fi

    busybox udhcpd -f "$UDHCPD_CONF" >>"$LOG_FILE" 2>&1 &
    UDHCPD_PID=$!

    busybox dnsd -i "$AP_IP" -c "$DNSD_CONF" >>"$LOG_FILE" 2>&1 &
    DNSD_PID=$!

    rm -f "$RESULT_FILE"
    log "captive portal listening on ${AP_URL}/"
    if [ -s "$ERROR_FILE" ]; then
        "$PORTAL_BIN" portal \
            --listen "0.0.0.0:80" \
            --hotspot-ssid "$HOTSPOT_SSID" \
            --portal-url "${AP_URL}/" \
            --scan-file "$SCAN_FILE" \
            --profiles-file "$PROFILES_FILE" \
            --error-file "$ERROR_FILE" \
            --result-file "$RESULT_FILE" \
            --timeout-secs "$SETUP_TIMEOUT" >>"$LOG_FILE" 2>&1 || true
    else
        "$PORTAL_BIN" portal \
            --listen "0.0.0.0:80" \
            --hotspot-ssid "$HOTSPOT_SSID" \
            --portal-url "${AP_URL}/" \
            --scan-file "$SCAN_FILE" \
            --profiles-file "$PROFILES_FILE" \
            --result-file "$RESULT_FILE" \
            --timeout-secs "$SETUP_TIMEOUT" >>"$LOG_FILE" 2>&1 || true
    fi

    # Read submitted action before tearing down and clear result file immediately.
    ACTION=""
    NEW_SSID=""
    NEW_PSK=""
    NEW_SECURED="1"
    if [ -s "$RESULT_FILE" ] && command -v jq >/dev/null 2>&1; then
        ACTION=$(jq -r '.action // ""' "$RESULT_FILE" 2>/dev/null || true)
        if [ "$ACTION" = "connect" ]; then
            NEW_SSID=$(jq -r '.ssid // ""' "$RESULT_FILE" 2>/dev/null || true)
            NEW_PSK=$(jq -r '.password // ""' "$RESULT_FILE" 2>/dev/null || true)
            SEC_BOOL=$(jq -r '.secured' "$RESULT_FILE" 2>/dev/null || echo "true")
            if [ "$SEC_BOOL" = "false" ]; then
                NEW_SECURED="0"
            fi
        fi
    fi
    rm -f "$RESULT_FILE"

    WAS_SAVED="0"
    ESC_NEW_SSID=""
    if [ -n "$NEW_SSID" ]; then
        ESC_NEW_SSID=$(escape_lipc_str "$NEW_SSID")
        if [ -f "$PROFILES_FILE" ] && grep -Fq "essid = \"${ESC_NEW_SSID}\"" "$PROFILES_FILE" 2>/dev/null; then
            WAS_SAVED="1"
        fi
    fi

    if [ "$ACTION" != "connect" ] || [ -z "$NEW_SSID" ]; then
        rm -f "$ERROR_FILE"
        teardown_ap
        log "setup exited without new network (action=${ACTION:-timeout}); restoring cached image"
        if [ -s "$CURRENT_PNG" ]; then
            "$FBINK_BIN" -c -f -g "file=$CURRENT_PNG" >/dev/null 2>>"$LOG_FILE" || true
        fi
        break
    fi

    "$PORTAL_BIN" setup-screen \
        --output "$STATUS_PNG" \
        --status-title "Connecting to Wi-Fi" \
        --status-highlight "$NEW_SSID" \
        --status-detail "Switching back to client mode and verifying connection" 2>>"$LOG_FILE" || true
    if [ -s "$STATUS_PNG" ]; then
        "$FBINK_BIN" -c -f -g "file=$STATUS_PNG" >/dev/null 2>>"$LOG_FILE" || true
    fi

    teardown_ap

    log "enrolling submitted Wi-Fi network: $NEW_SSID"
    WIFI_SSID="$NEW_SSID" WIFI_PSK="$NEW_PSK" WIFI_SECURED="$NEW_SECURED" /bin/sh "$WIFI_ADD_SCRIPT" >>"$LOG_FILE" 2>&1 || true

    # Wait up to WIFI_VERIFY_TIMEOUT seconds for wlan0 IPv4 on the target SSID.
    VERIFIED="0"
    WAIT_I=0
    while [ "$WAIT_I" -lt "$WIFI_VERIFY_TIMEOUT" ]; do
        if [ "$WAIT_I" -eq 6 ]; then
            lipc-set-prop com.lab126.cmd ensureConnection "wifi:${NEW_SSID}" >/dev/null 2>&1 || true
        fi
        IP=$(ifconfig wlan0 2>/dev/null | sed -n 's/.*inet addr:\([0-9.]*\).*/\1/p' | head -n 1 || true)
        if [ -n "$IP" ]; then
            CUR_ESSID=$(current_connected_essid)
            if [ "$CUR_ESSID" = "$ESC_NEW_SSID" ]; then
                VERIFIED="1"
                break
            fi
        fi
        sleep 1
        WAIT_I=$((WAIT_I + 1))
    done

    if [ "$VERIFIED" = "1" ]; then
        log "connected to $NEW_SSID ($IP); refreshing dashboard"
        rm -f "$ERROR_FILE"
        if [ "$LOCK_HELD" = "1" ]; then
            rmdir "$LOCK_DIR" 2>/dev/null || true
            LOCK_HELD="0"
        fi
        /bin/sh "$REFRESH_SCRIPT" || true
        break
    fi

    log "could not connect to $NEW_SSID within ${WIFI_VERIFY_TIMEOUT}s"
    if [ "$WAS_SAVED" = "0" ] && { [ -n "$NEW_PSK" ] || [ "$NEW_SECURED" = "0" ]; }; then
        log "removing failed newly added Wi-Fi profile: $NEW_SSID"
        lipc-set-prop com.lab126.wifid deleteProfile "$NEW_SSID" >/dev/null 2>&1 || true
    fi

    if [ "$NEW_SECURED" = "0" ]; then
        ERR_MSG="Could not join this open network. Check signal and try again."
        ERROR_BANNER="Could not connect to ${NEW_SSID} — try again"
    else
        ERR_MSG="Check the Wi-Fi password and try again."
        ERROR_BANNER="Could not connect to ${NEW_SSID} — check password"
    fi

    if command -v jq >/dev/null 2>&1; then
        jq -n \
            --arg ssid "$NEW_SSID" \
            --arg message "$ERR_MSG" \
            '{ssid: $ssid, message: $message}' > "$ERROR_FILE"
    fi

    if [ "$ATTEMPT" -ge "$MAX_SETUP_ATTEMPTS" ]; then
        log "reached max setup attempts ($MAX_SETUP_ATTEMPTS); stopping hotspot"
        "$PORTAL_BIN" setup-screen \
            --output "$STATUS_PNG" \
            --status-title "Could not connect to Wi-Fi" \
            --status-highlight "$NEW_SSID" \
            --status-detail "Check the password and hold the screen 4s to try again" 2>>"$LOG_FILE" || true
        if [ -s "$STATUS_PNG" ]; then
            "$FBINK_BIN" -c -f -g "file=$STATUS_PNG" >/dev/null 2>>"$LOG_FILE" || true
        fi
        break
    fi

    log "reopening setup hotspot immediately with failure banner"
done
