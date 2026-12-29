# agent-runway-kindle-dashboard

Rust e-ink PNG renderer service, embedded captive portal UI, and Kindle Paperwhite 3 appliance client for Agent Runway.

## Commands

- Setup: `just setup` (fetches Rust crates and installs `web/` dependencies)
- Run locally: `just run --allow-unauthenticated --runway-url http://127.0.0.1:7869`
- Offline PNG render: `just cli render --input <dashboard.json> --output <out.png> --timezone America/Los_Angeles`
- Setup screen render: `just cli setup-screen --output <out.png> --ssid Kindle-Runway-Setup --password <pass>`
- Format: `just fmt`; check formatting: `just fmt-check` and `just web fmt-check`
- Lint (Clippy + Kindle POSIX shell syntax + `web/` Oxlint): `just lint` and `just web lint`
- Tests: `just test` or `just test-affected`
- Full read-only validation (web checks + Rust format/lint + 90% line & function coverage gate): `just check`
- README screenshots (synthetic fixture data; retake in the same change as any visual layout edit): `just screenshots`
- Release binary: `just build`
- Static ARMv7 Kindle binaries (`bin/kindle/hostapd`, `bin/kindle/kindle-portal`): `just build-kindle`

Requires Rust 1.89+, Bun 1.5.0+, `just`, and `cargo-llvm-cov` with `llvm-tools-preview` (plus `zig` and `armv7-unknown-linux-musleabi` target for `just build-kindle`).

## Contracts

- **Public repository:** Keep private hostnames, LAN IPs, Wi-Fi credentials, raw tokens, and real usage snapshots out of tracked files and commits. All runtime targets and auth hashes come from flags or environment variables.
- **Fail-closed authentication:** `serve` refuses to start without `AUTH_TOKEN_SHA256` unless `--allow-unauthenticated` is explicitly passed. Only `/health` is unauthenticated.
- **Pure in-process rendering:** Render 1072×1448 8-bit grayscale PNGs via `resvg` with the embedded Maple Mono Normal NL fonts in `assets/fonts/`. Do not add headless browser runtime dependencies.
- **Embedded captive portal (`web/`):** Build `web/` into `web/dist/` (gitignored) before compiling the Rust binary, which embeds `index.html`, `app.js`, and `app.css` via `include_str!` with zero external asset requests. Keep `web/` on `@alexgorbatchev/shadcn`, `@alexgorbatchev/typescript-ai-policy`, and `ts-unused`.
- **Kindle POSIX compatibility:** Keep `kindle/*.sh` strictly POSIX `/bin/sh` (BusyBox ash on Kindle firmware 5.16.x) and `kindle/touch-listener.lua` compatible with stock Kindle `/usr/bin/lua` (Lua 5.1). Validate shell scripts with `just lint-kindle`.
- **Coverage:** Maintain at least 90% line and function coverage over `src/` via `just coverage`.
