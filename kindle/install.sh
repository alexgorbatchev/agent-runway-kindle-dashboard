#!/bin/sh
set -eu

# Deploy the Kindle e-ink dashboard appliance and fallback Wi-Fi setup hotspot over SSH.
# Required env vars:
#   KINDLE_HOST    Target Kindle IP/hostname (e.g. 192.0.2.10)
#   DASHBOARD_URL  HTTPS URL serving /dashboard.png
# Optional env vars:
#   KINDLE_USER          SSH user (default: root)
#   SSH_KEY              SSH identity file path
#   AUTH_TOKEN           Bearer token for DASHBOARD_URL
#   TIMEZONE             IANA timezone (default: America/Los_Angeles)
#   REFRESH_INTERVAL     Seconds between refreshes when plugged in (default: 600)
#   DISABLE_USB_MOUNTING Set to 1 to lock USB to charge-only (default: 1)
#   AUTO_SETUP_HOTSPOT   Set to 1 to launch setup hotspot when offline (default: 1)
#   HOTSPOT_SSID         Setup hotspot SSID (default: Kindle-Runway-Setup)
#   HOTSPOT_PSK          Setup hotspot WPA2 password (default: random 10-char password)
#   SETUP_TIMEOUT        Seconds before setup hotspot closes automatically (default: 300)

if [ -z "${KINDLE_HOST:-}" ] || [ -z "${DASHBOARD_URL:-}" ]; then
    echo "KINDLE_HOST and DASHBOARD_URL are required" >&2
    exit 1
fi

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH='' cd -- "$SCRIPT_DIR/.." && pwd)
BIN_DIR="$REPO_ROOT/bin/kindle"

KINDLE_USER="${KINDLE_USER:-root}"
TIMEZONE="${TIMEZONE:-America/Los_Angeles}"
REFRESH_INTERVAL="${REFRESH_INTERVAL:-600}"
DISABLE_USB_MOUNTING="${DISABLE_USB_MOUNTING:-1}"
AUTO_SETUP_HOTSPOT="${AUTO_SETUP_HOTSPOT:-1}"
HOTSPOT_SSID="${HOTSPOT_SSID:-Kindle-Runway-Setup}"
SETUP_TIMEOUT="${SETUP_TIMEOUT:-300}"
AUTH_TOKEN="${AUTH_TOKEN:-}"

if [ -z "${HOTSPOT_PSK:-}" ]; then
    if command -v openssl >/dev/null 2>&1; then
        HOTSPOT_PSK="runway-$(openssl rand -hex 3)"
    else
        HOTSPOT_PSK="runway-setup-1"
    fi
fi

run_ssh() {
    if [ -n "${SSH_KEY:-}" ]; then
        ssh -o BatchMode=yes -o ConnectTimeout=10 -i "$SSH_KEY" "${KINDLE_USER}@${KINDLE_HOST}" "$@"
    else
        ssh -o BatchMode=yes -o ConnectTimeout=10 "${KINDLE_USER}@${KINDLE_HOST}" "$@"
    fi
}

echo "Uploading appliance scripts to ${KINDLE_USER}@${KINDLE_HOST}..."
run_ssh 'mkdir -p /mnt/us/kindle-dashboard /mnt/us/kindle-dashboard/bin'

for file in dashboard-refresh.sh dashboard-daemon.sh dashboard-flip.sh setup-hotspot.sh touch-listener.lua wifi-add.sh; do
    run_ssh "cat > /mnt/us/kindle-dashboard/$file" < "$SCRIPT_DIR/$file"
done

if [ -x "$BIN_DIR/hostapd" ] && [ -x "$BIN_DIR/kindle-portal" ]; then
    echo "Uploading static ARM hotspot binaries..."
    for bin in hostapd kindle-portal; do
        run_ssh "cat > /mnt/us/kindle-dashboard/bin/$bin && chmod 0755 /mnt/us/kindle-dashboard/bin/$bin" < "$BIN_DIR/$bin"
    done
else
    echo "Warning: $BIN_DIR/hostapd or kindle-portal missing; run 'just build-kindle' to enable setup hotspot mode." >&2
fi

# Write device-local config without putting secrets on remote command lines.
TMP_CFG=$(mktemp)
trap 'rm -f "$TMP_CFG"' EXIT INT TERM
cat <<EOF > "$TMP_CFG"
DASHBOARD_URL='${DASHBOARD_URL}'
AUTH_TOKEN='${AUTH_TOKEN}'
REFRESH_INTERVAL='${REFRESH_INTERVAL}'
TIMEZONE='${TIMEZONE}'
DISABLE_USB_MOUNTING='${DISABLE_USB_MOUNTING}'
AUTO_SETUP_HOTSPOT='${AUTO_SETUP_HOTSPOT}'
HOTSPOT_SSID='${HOTSPOT_SSID}'
HOTSPOT_PSK='${HOTSPOT_PSK}'
SETUP_TIMEOUT='${SETUP_TIMEOUT}'
FBINK_BIN='/var/local/bin/fbink'
EOF
run_ssh 'cat > /mnt/us/kindle-dashboard/config && chmod 0600 /mnt/us/kindle-dashboard/config' < "$TMP_CFG"

echo "Installing Upstart service..."
run_ssh '
export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/var/local/bin"
set -e
initctl stop kindle-dashboard >/dev/null 2>&1 || true
/bin/mount -o remount,rw /
cat > /etc/upstart/kindle-dashboard.conf
chmod 0644 /etc/upstart/kindle-dashboard.conf
/bin/mount -o remount,ro /
initctl reload-configuration >/dev/null 2>&1 || true
initctl start kindle-dashboard
' < "$SCRIPT_DIR/kindle-dashboard.conf"

echo "Installed and started kindle-dashboard on ${KINDLE_HOST}."
echo "Setup hotspot credentials: SSID='${HOTSPOT_SSID}' PSK='${HOTSPOT_PSK}'"
