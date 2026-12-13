#!/usr/bin/env bash
set -euo pipefail
if [[ -f Cargo.toml ]]; then
  cargo check --all-targets
  cargo test
fi
echo "[verify] Rust checks passed"
