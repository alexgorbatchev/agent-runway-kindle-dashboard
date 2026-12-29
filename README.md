`agent-runway-kindle-dashboard` renders live [Agent Runway](https://github.com/alexgorbatchev/agent-runway) usage forecasts into crisp 1072×1448 8-bit grayscale PNG images for a Kindle e-ink display, and includes a power-aware Kindle appliance daemon with a built-in Wi-Fi setup hotspot and captive portal.

<p>
  <img alt="1072x1448 e-ink grayscale dashboard showing an inverted Codex run-out warning card above Claude and Antigravity status cards with a top-right 180-degree flip button" src="docs/screenshots/dashboard.png" width="400">
</p>

## Wi-Fi Setup Hotspot

When moved to a new location (or after pressing and holding the screen for 4 seconds), the Kindle broadcasts a temporary setup hotspot with scannable QR codes and serves a mobile captive portal to join any Wi-Fi network:

<p>
  <img alt="1072x1448 e-ink Wi-Fi setup hotspot screen with scannable Wi-Fi and portal QR codes" src="docs/screenshots/setup-screen.png" width="320">
  <img alt="Mobile captive portal Wi-Fi setup screen showing scanned nearby networks and credentials form" src="docs/screenshots/portal-setup.png" width="210">
  <img alt="Mobile captive portal confirmation screen after saving Wi-Fi credentials" src="docs/screenshots/portal-connected.png" width="210">
</p>

# What It Does

- **Server-side e-ink PNG rendering:** Fetches Agent Runway's `/dashboard.json` snapshot and rasterizes a 1072×1448 8-bit grayscale PNG using embedded Maple Mono fonts with no headless browser required.
- **High-contrast visual alerts:** Inverts provider cards that are projected to run out before reset to white-on-black so hot burn rates stand out across a room on reflective e-paper.
- **Bearer-token access control:** Verifies `Authorization: Bearer <token>` against a configured SHA-256 digest in constant time and refuses to start without authentication unless explicitly opted out for local development.
- **Power-aware Kindle daemon:** Refreshes every 10 minutes with instant double-tap refresh when plugged into USB power, and enters deep sleep when unplugged until the physical power button wakes Wi-Fi to fetch a fresh image.
- **One-tap 180° screen flip:** Tap the top-right flip icon button on the Kindle display to invert portrait orientation immediately (for stands where the USB cable exits the top); the orientation persists across refreshes, wakes, and reboots.
- **Fallback Wi-Fi setup hotspot:** When moved to a new location with no reachable saved Wi-Fi—or when you press and hold the screen for 4 seconds—switches into temporary Access Point mode, renders scannable QR codes on the e-ink display, serves a mobile captive portal to pick and save a new network, and switches back to normal Wi-Fi automatically.
- **Charge-only USB mode and offline resilience:** Optionally disables Kindle USB drive mounting so laptop USB ports only charge the device, and retains the last good image on screen whenever a fetch fails.

# How It Works

1. The renderer HTTP service listens on a configured address and serves `/dashboard.png` (and `/dashboard.svg` for inspection) plus an unauthenticated `/health` check.
2. On each authenticated request, the service fetches `/dashboard.json` from the configured Agent Runway instance, lays out all providers with their weekly pace bars, burn metrics, calendar-midnight burn-up charts, and active secondary limits, and rasterizes an 8-bit grayscale PNG.
3. On the Kindle, an Upstart-managed daemon stops the stock Kindle UI and X11 stack, locks USB to charge-only if enabled, and calls `fbink` to display each downloaded PNG full-screen.
4. When USB power is present, the daemon stays awake, refreshes on a fixed interval, and listens on the capacitive touchscreen for double-taps (refresh) and 4-second holds (Wi-Fi setup). When unplugged, it lets the Kindle enter deep sleep and refreshes on power-button wake.
5. In Wi-Fi setup mode, the Kindle scans nearby networks, displays a QR setup screen, broadcasts a temporary WPA2 hotspot using a static ARM `hostapd` binary with BusyBox `udhcpd` + `dnsd`, and serves an embedded captive portal on `http://192.168.4.1/`. Saving credentials writes the profile into Kindle's encrypted `wifid` store, tears down the hotspot and temporary firewall rules, and verifies that the Kindle joins the target network. If the connection fails (such as a wrong password), the Kindle removes the newly failed profile and immediately reopens the setup hotspot with an inverted error banner on the e-ink screen and a destructive error alert plus prefilled SSID in the portal (up to 3 attempts).

# How it Really Works

- **No browser or external font dependency at runtime:** Regular, SemiBold, and Bold weights of Maple Mono Normal NL (OFL-1.1) are compiled directly into the Rust binary, and SVG rasterization runs in-process to 8-bit Rec. 709 grayscale PNG.
- **Stateless per request:** The HTTP renderer holds no disk state and writes nothing to the filesystem; every `/dashboard.png` request fetches fresh data from Agent Runway with `Cache-Control: no-store`.
- **Fail-closed authentication:** `serve` exits on startup unless `AUTH_TOKEN_SHA256` is provided or `--allow-unauthenticated` is explicitly set. Only `/health` skips bearer verification.
- **Self-contained offline captive portal:** The mobile Wi-Fi setup UI (`web/`) is compiled with Bun + React into static assets embedded directly into the `kindle-portal` ARM binary, serving everything offline with `default-src 'self'` CSP and zero external requests.
- **Safe AP teardown and timeouts:** Setup hotspot mode closes automatically after `SETUP_TIMEOUT` (default 5 minutes), removes its temporary `iptables` rules (UDP 67/53, TCP 80 on `wlan0`), restores `wifis`/`wifid`, and restores the cached dashboard image if cancelled or timed out.
- **Kindle storage and escape hatch:** Device scripts, static ARM binaries, and `current.png` live under `/mnt/us/kindle-dashboard/`. Creating `/mnt/us/kindle-dashboard/DISABLE` prevents the daemon from stopping the stock UI on the next boot.
- **Atomic screen updates:** Downloads write to `/tmp/kindle-dashboard-next.png`, verify the PNG magic header and minimum size, and only then replace `current.png` and invoke `fbink`.

# Prerequisites

- A reachable [Agent Runway](https://github.com/alexgorbatchev/agent-runway) instance serving `/dashboard.json`.
- For building from source: Rust 1.89+ and [Bun](https://bun.sh) 1.5.0+. Cross-compiling the static ARM Kindle binaries (`just build-kindle`) also requires `zig`, `make`, and the `armv7-unknown-linux-musleabi` Rust target.
- For the Kindle appliance: a jailbroken Kindle Paperwhite 3 (or compatible 1072×1448 e-ink Kindle with `ath6kl_sdio` AP support) with key-only SSH, `jq`, and `fbink` installed under `/var/local/bin/`.

# Installation

Build the container image or compile locally:

```sh
docker build -t agent-runway-kindle-dashboard .
```

Cross-compile the static ARMv7 Kindle hotspot binaries (`bin/kindle/hostapd` and `bin/kindle/kindle-portal`):

```sh
just build-kindle
```

# Quick Start

Generate a bearer token and its SHA-256 hash, then start the server:

```sh
TOKEN=$(openssl rand -hex 32)
HASH="sha256:$(printf '%s' "$TOKEN" | shasum -a 256 | awk '{print $1}')"

docker run --rm -p 7888:7888 \
  -e LISTEN=0.0.0.0:7888 \
  -e RUNWAY_URL=http://host.docker.internal:7869 \
  -e AUTH_TOKEN_SHA256="$HASH" \
  -e TIMEZONE=America/Los_Angeles \
  agent-runway-kindle-dashboard
```

Verify a live PNG render:

```sh
curl -fsS -H "Authorization: Bearer $TOKEN" \
  "http://127.0.0.1:7888/dashboard.png" -o dashboard.png
```

Build the Kindle binaries and deploy the appliance onto a jailbroken Kindle over SSH:

```sh
just build-kindle

KINDLE_HOST=192.0.2.10 \
SSH_KEY=~/.ssh/id_rsa \
DASHBOARD_URL=https://your-host.example/dashboard.png \
AUTH_TOKEN="$TOKEN" \
TIMEZONE=America/Los_Angeles \
sh kindle/install.sh
```

Render a saved `/dashboard.json` offline without starting the server:

```sh
agent-runway-kindle-dashboard render \
  --input dashboard.json \
  --output dashboard.png \
  --timezone America/Los_Angeles
```

# Configuration

## Server (`serve`)

| Option / Variable | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `--listen` / `LISTEN` | socket addr | `127.0.0.1:7888` | Address and port to bind |
| `--runway-url` / `RUNWAY_URL` | URL | `http://127.0.0.1:7869` | Base URL of upstream Agent Runway |
| `--runway-host` / `RUNWAY_HOST` | string | none | Optional `Host` header sent to Agent Runway |
| `--runway-trusted-user-header` / `RUNWAY_TRUSTED_USER_HEADER` | header name | none | Optional forward-auth user header name sent upstream |
| `--runway-trusted-user` / `RUNWAY_TRUSTED_USER` | string | none | Optional forward-auth user header value sent upstream |
| `--auth-token-sha256` / `AUTH_TOKEN_SHA256` | `sha256:<hex>` | required | SHA-256 digest of the required `Authorization: Bearer` token |
| `--allow-unauthenticated` / `ALLOW_UNAUTHENTICATED` | bool | `false` | Disable bearer auth (loopback development only) |
| `--timezone` / `TIMEZONE` | IANA tz | `UTC` | Default timezone for formatted dates and chart day ticks (override per request with `?tz=`) |
| `--upstream-timeout-secs` / `UPSTREAM_TIMEOUT_SECS` | integer | `10` | Timeout in seconds when fetching upstream data |

## Kindle Installer (`kindle/install.sh`)

| Variable | Default | Description |
| :--- | :--- | :--- |
| `KINDLE_HOST` | required | Kindle IP address or SSH hostname |
| `DASHBOARD_URL` | required | Public or LAN URL serving `/dashboard.png` |
| `AUTH_TOKEN` | empty | Bearer token sent in `Authorization` header |
| `KINDLE_USER` | `root` | SSH login user on the Kindle |
| `SSH_KEY` | default SSH key | Path to SSH private key |
| `TIMEZONE` | `America/Los_Angeles` | IANA timezone passed via `?tz=` |
| `REFRESH_INTERVAL` | `600` | Seconds between automatic refreshes while plugged into USB power |
| `DISABLE_USB_MOUNTING` | `1` | Set to `1` to disable USB mass storage export so computer ports only charge |
| `AUTO_SETUP_HOTSPOT` | `1` | Set to `1` to launch the setup hotspot automatically when no saved Wi-Fi is reachable |
| `HOTSPOT_SSID` | `Kindle-Runway-Setup` | SSID broadcast by the Kindle in Wi-Fi setup mode |
| `HOTSPOT_PSK` | random per install | WPA2 passphrase for the setup hotspot (also printed and QR-encoded on the Kindle screen) |
| `SETUP_TIMEOUT` | `300` | Seconds before the setup hotspot closes automatically and returns to client Wi-Fi |

# License

MIT — see [LICENSE](LICENSE). Bundled Maple Mono Normal NL fonts are licensed under SIL OFL 1.1 (see `assets/fonts/OFL-LICENSE.txt`).
