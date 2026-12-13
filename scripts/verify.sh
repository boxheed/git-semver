#!/usr/bin/env bash
set -euo pipefail

export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

if [[ ! -f Cargo.toml ]]; then
  echo "[verify] Cargo.toml not found; skipping Rust checks"
  exit 0
fi

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

echo "[verify] Rust checks passed"
