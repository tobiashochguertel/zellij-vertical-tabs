#!/bin/sh
# Provision the toolchain once: wasm target + lint components used by
# `mise run fmt`/`clippy` locally and by the CI jobs.
set -e
rustup target add wasm32-wasip1
rustup component add rustfmt clippy
