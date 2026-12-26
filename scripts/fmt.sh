#!/bin/sh
# Check formatting (CI: Lint/Format job; fix locally with `cargo fmt`)
set -e
cargo fmt -- --check
