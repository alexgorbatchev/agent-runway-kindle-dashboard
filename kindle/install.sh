#!/bin/sh
set -eu

# Deploy the Kindle e-ink dashboard appliance over SSH.
# Required env vars:
#   KINDLE_HOST    Target Kindle IP/hostname (e.g. 192.168.1.34)
#   DASHBOARD_URL  HTTPS URL serving /dashboard.png
# Optional env vars:
#   KINDLE_USER          SSH user (default: root)
#   SSH_KEY              SSH identity file path
#   AUTH_TOKEN           Bearer token for DASHBOARD_URL
#   TIMEZONE             IANA timezone (default: America/Los_Angeles)
#   REFRESH_INTERVAL     Seconds between refreshes when plugged in (default: 600)
#   DISABLE_USB_MOUNTING Set to 1 to lock USB to charge-only (default: 1)

if [ -z "${KINDLE_HOST:-}" ] || [ -z "${DASHBOARD_URL:-}" ]; then
    echo "KINDLE_HOST and DASHBOARD_URL are required" >&2
    exit 1
fi

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
KINDLE_USER="${KINDLE_USER:-root}"
TIMEZONE="${TIMEZONE:-America/Los_Angeles}"
REFRESH_INTERVAL="${REFRESH_INTERVAL:-600}"
DISABLE_USB_MOUNTING="${DISABLE_USB_MOUNTING:-1}"
AUTH_TOKEN="${AUTH_TOKEN:-}"

run_ssh() {
    if [ -n "${SSH_KEY:-}" ]; then
        ssh -o BatchMode=yes -o ConnectTimeout=10 -i "$SSH_KEY" "${KINDLE_USER}@${KINDLE_HOST}" "$@"
    else
        ssh -o BatchMode=yes -o ConnectTimeout=10 "${KINDLE_USER}@${KINDLE_HOST}" "$@"
    fi
}

echo "Uploading appliance scripts to ${KINDLE_USER}@${KINDLE_HOST}..."
run_ssh 'mkdir -p /mnt/us/kindle-dashboard'

for file in dashboard-refresh.sh dashboard-daemon.sh touch-listener.lua wifi-add.sh; do
    run_ssh "cat > /mnt/us/kindle-dashboard/$file" < "$SCRIPT_DIR/$file"
done

# Write device-local config without putting secrets on remote command lines.
TMP_CFG=$(mktemp)
trap 'rm -f "$TMP_CFG"' EXIT INT TERM
cat <<EOF > "$TMP_CFG"
DASHBOARD_URL='${DASHBOARD_URL}'
AUTH_TOKEN='${AUTH_TOKEN}'
REFRESH_INTERVAL='${REFRESH_INTERVAL}'
TIMEZONE='${TIMEZONE}'
DISABLE_USB_MOUNTING='${DISABLE_USB_MOUNTING}'
FBINK_BIN='/var/local/bin/fbink'
EOF
run_ssh 'cat > /mnt/us/kindle-dashboard/config' < "$TMP_CFG"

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
