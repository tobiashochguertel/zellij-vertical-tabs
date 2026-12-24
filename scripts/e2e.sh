#!/bin/sh
# E2E: real zellij session in tmux driving the built wasm (serial)
set -e
cargo test --test e2e --target "$(rustc -vV | sed -n 's/^host: //p')" -- --ignored --test-threads=1
