# agent-runway-kindle-dashboard

Rust e-ink PNG renderer service and Kindle Paperwhite 3 appliance client for Agent Runway.

## Commands

- Setup: `just setup`
- Run locally: `just run --allow-unauthenticated --runway-url http://127.0.0.1:7869`
- Offline PNG render: `just cli render --input <dashboard.json> --output <out.png> --timezone America/Los_Angeles`
- Format: `just fmt`; check formatting: `just fmt-check`
- Lint (Clippy + Kindle POSIX shell syntax / shellcheck): `just lint`
- Tests: `just test` or `just test-affected`
- Full read-only validation (includes 90% line & function coverage gate): `just check`
- README screenshots (synthetic fixture data; retake in the same change as any visual layout edit): `just screenshots`
- Release binary: `just build`

Requires Rust 1.89+, `just`, and `cargo-llvm-cov` with `llvm-tools-preview`.

## Contracts

- **Public repository:** Keep private hostnames, LAN IPs, Wi-Fi credentials, raw tokens, and real usage snapshots out of tracked files and commits. All runtime targets and auth hashes come from flags or environment variables.
- **Fail-closed authentication:** `serve` refuses to start without `AUTH_TOKEN_SHA256` unless `--allow-unauthenticated` is explicitly passed. Only `/health` is unauthenticated.
- **Pure in-process rendering:** Render the 1072×1448 8-bit grayscale PNG via `resvg` with the embedded Maple Mono Normal NL fonts in `assets/fonts/`. Do not add headless browser runtime dependencies.
- **Kindle POSIX compatibility:** Keep `kindle/*.sh` strictly POSIX `/bin/sh` (BusyBox ash on Kindle firmware 5.16.x) and `kindle/touch-listener.lua` compatible with stock Kindle `/usr/bin/lua` (Lua 5.1). Validate shell scripts with `just lint-kindle`.
- **Coverage:** Maintain at least 90% line and function coverage over `src/` via `just coverage`.
