#!/bin/sh
set -eu

# Enroll a WPA2 Wi-Fi network profile into Kindle's wifid over SSH so the device
# can connect automatically when moved to another location.
# Usage: WIFI_SSID="MyNet" WIFI_PSK="secret" sh wifi-add.sh

if [ -z "${WIFI_SSID:-}" ]; then
    echo "WIFI_SSID is required" >&2
    exit 1
fi

if [ -n "${WIFI_PSK:-}" ]; then
    lipc-set-prop -s com.lab126.wifid createProfile "essid=${WIFI_SSID};psk=${WIFI_PSK};secured=yes;store=yes"
else
    lipc-set-prop -s com.lab126.wifid createProfile "essid=${WIFI_SSID};secured=no;store=yes"
fi
echo "Saved Wi-Fi profile for SSID: ${WIFI_SSID}"
