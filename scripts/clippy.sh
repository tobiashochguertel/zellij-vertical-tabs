#!/bin/sh
# Clippy with warnings denied (CI: Lint/Clippy job)
set -e
cargo clippy --target wasm32-wasip1 -- -D warnings
