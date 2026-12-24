#!/bin/sh
# Build the plugin wasm (target pinned in .cargo/config.toml)
set -e
cargo build --release
