#!/bin/sh
# Run tests on the host target (.cargo/config.toml pins wasm32-wasip1, which can't execute natively)
set -e
cargo test --workspace --target "$(rustc -vV | sed -n 's/^host: //p')"
