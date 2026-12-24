#!/bin/sh
# Test coverage summary via cargo-llvm-cov (for HTML: cargo llvm-cov --html --open)
set -e
rustup component add llvm-tools-preview
cargo llvm-cov --workspace --target "$(rustc -vV | sed -n 's/^host: //p')" --summary-only
