set dotenv-load := false

mod web

default:
    @just --list

# Prepare development dependencies (Rust crates and embedded portal UI)
setup:
    cargo fetch --locked
    just web setup

# Run the renderer HTTP server locally
run *args:
    just web build
    cargo run --locked -- serve {{ args }}

# Run the CLI in human mode
cli *args:
    just web build
    cargo run --locked -- {{ args }}

# Run the test suite (web unit tests + Rust tests)
test:
    just web test
    just web build
    cargo test --locked

# Run tests when a file they depend on changed since the merge base
test-affected base="origin/main":
    #!/usr/bin/env bash
    set -euo pipefail
    candidate={{ quote(base) }}
    if git rev-parse --verify --quiet --end-of-options "$candidate^{commit}" >/dev/null; then
        base=$(git merge-base -- "$candidate" HEAD)
        files=$(git diff --name-only "$base" --; git ls-files --others --exclude-standard)
        files=$(grep -vE '^(README\.md|AGENTS\.md|LICENSE|\.gitignore|\.cleanup|docs/.*|)$' <<<"$files" || :)
        if [[ -z $files ]]; then
            echo 'No test inputs changed.'
            exit 0
        fi
        if ! grep -qvE '^kindle/' <<<"$files"; then
            echo 'Selected Kindle shell checks: only kindle/ files changed.'
            just lint-kindle
            exit 0
        fi
        if ! grep -qvE '^web/' <<<"$files"; then
            echo 'Selected web portal checks: only web/ files changed.'
            just web check
            just web build
            exit 0
        fi
    fi
    just test lint-kindle

# Run the Rust tests with line and function coverage gates
coverage:
    just web build
    cargo llvm-cov --locked --ignore-filename-regex '(^|/)tests/' --fail-under-lines 90 --fail-under-functions 90

# Format Rust and web sources
fmt:
    cargo fmt --all
    just web fmt

# Check Rust formatting without modifying files
fmt-check:
    cargo fmt --all -- --check

# Lint Kindle POSIX shell scripts and host build scripts
lint-kindle:
    #!/usr/bin/env bash
    set -euo pipefail
    for script in kindle/*.sh; do
        sh -n "$script"
    done
    bash -n scripts/screenshots scripts/build-kindle-bins
    if command -v shellcheck >/dev/null 2>&1; then
        shellcheck -s sh kindle/*.sh
    fi

# Run Clippy with warnings as errors
lint: lint-kindle
    just web build
    cargo clippy --all-targets --locked -- -D warnings

# Validate without modifying files
check:
    just web check
    just fmt-check lint coverage

# Build the release binary into bin/
build:
    just web build
    cargo build --release --locked
    mkdir -p bin
    rm -f bin/agent-runway-kindle-dashboard
    cp target/release/agent-runway-kindle-dashboard bin/

# Cross-compile static ARMv7 soft-float musl binaries for Kindle into bin/kindle/
build-kindle *args:
    scripts/build-kindle-bins {{ args }}

# Regenerate README screenshots from synthetic fixture data
screenshots out="docs/screenshots":
    just web build
    scripts/screenshots {{ quote(out) }}

# Remove ignored, reinstallable outputs and expired scratch files
clean:
    #!/bin/sh
    set -eu
    git config --no-includes --file .cleanup --list >/dev/null
    targets=$(git config --no-includes --file .cleanup --get-all clean.path) || test "$?" -eq 1
    printf '%s\n' "$targets" | while IFS= read -r target; do
        case "$target" in
            '') continue ;;
            /*|../*|*/../*|*/..|..|.|./*|*/./*) exit 1 ;;
            */) [ -d "$target" ] && [ ! -L "${target%/}" ] || continue ;;
            *) [ -f "$target" ] && [ ! -L "$target" ] || continue ;;
        esac
        git --literal-pathspecs clean -fdX -- "$target"
    done
    if [ -d .tmp ] && [ ! -L .tmp ] && git check-ignore -q -- .tmp/; then
        find .tmp -xdev -mindepth 1 -maxdepth 1 -type f -mtime +0 -ctime +0 \
            -exec git --literal-pathspecs clean -fX -- {} +
    fi
