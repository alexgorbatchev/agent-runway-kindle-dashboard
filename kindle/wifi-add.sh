#!/bin/sh
set -eu

# Enroll a Wi-Fi network profile into Kindle's encrypted wifid store via LIPC.
# Usage:
#   WIFI_SSID="MyNet" WIFI_PSK="secret" sh wifi-add.sh
#   WIFI_SSID="OpenNet" WIFI_SECURED=0 sh wifi-add.sh

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"

if [ -z "${WIFI_SSID:-}" ]; then
    echo "WIFI_SSID is required" >&2
    exit 1
fi

WIFI_SECURED="${WIFI_SECURED:-1}"
WIFI_PSK="${WIFI_PSK:-}"

escape_lipc_str() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

ESC_SSID=$(escape_lipc_str "$WIFI_SSID")

if [ "$WIFI_SECURED" = "0" ]; then
    lipc-set-prop com.lab126.wifid deleteProfile "$WIFI_SSID" >/dev/null 2>&1 || true
    printf '{ essid = "%s", secured = "no", store_nw_user_pref = (0) }\n' \
        "$ESC_SSID" | lipc-hash-prop com.lab126.wifid createProfile >/dev/null
    echo "Saved open Wi-Fi profile for SSID: ${WIFI_SSID}"
elif [ -n "$WIFI_PSK" ]; then
    ESC_PSK=$(escape_lipc_str "$WIFI_PSK")
    lipc-set-prop com.lab126.wifid deleteProfile "$WIFI_SSID" >/dev/null 2>&1 || true
    printf '{ essid = "%s", secured = "yes", psk = "%s", store_nw_user_pref = (0) }\n' \
        "$ESC_SSID" "$ESC_PSK" | lipc-hash-prop com.lab126.wifid createProfile >/dev/null
    echo "Saved secured Wi-Fi profile for SSID: ${WIFI_SSID}"
else
    echo "Using existing saved Wi-Fi profile for SSID: ${WIFI_SSID}"
fi

lipc-set-prop com.lab126.cmd wirelessEnable 1 >/dev/null 2>&1 || true
sleep 1
lipc-set-prop com.lab126.cmd ensureConnection "wifi:${WIFI_SSID}" >/dev/null 2>&1 || true
