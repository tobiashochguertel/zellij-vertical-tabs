#!/bin/sh
# Install the wasm32-wasip1 rust target (once per toolchain)
set -e
rustup target add wasm32-wasip1
