FROM oven/bun:1.5.0-slim AS web-builder

WORKDIR /web
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web ./
RUN bun run scripts/build.ts

FROM rust:1.89-bookworm AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY assets ./assets
COPY --from=web-builder /web/dist ./web/dist
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /nonexistent --shell /usr/sbin/nologin app

COPY --from=builder /build/target/release/agent-runway-kindle-dashboard /usr/local/bin/agent-runway-kindle-dashboard

USER 10001:10001
EXPOSE 7888

ENTRYPOINT ["agent-runway-kindle-dashboard"]
CMD ["serve"]
