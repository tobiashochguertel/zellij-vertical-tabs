# Build from source

Use this when you want to track the fork's `main` branch, hack on the plugin, or build for an architecture without a published artifact.

## Prerequisites

- [Rust toolchain](https://rustup.rs/)
- The `wasm32-wasip1` target:

  ```bash
  rustup target add wasm32-wasip1
  ```

## Steps

```bash
git clone https://github.com/tobiashochguertel/zellij-vertical-tabs.git
cd zellij-vertical-tabs
cargo build --release --target wasm32-wasip1
```

The output is at:

```
target/wasm32-wasip1/release/zellij-vertical-tabs-and-panes.wasm
```

Install it into your zellij plugins directory:

```bash
mkdir -p ~/.config/zellij/plugins
cp target/wasm32-wasip1/release/zellij-vertical-tabs-and-panes.wasm ~/.config/zellij/plugins/
```

## Iterating during development

Zellij caches plugins by path. After rebuilding, replace the file in the plugins directory and either restart zellij or reload the layout pane.

## Why a git dependency on `zellij-tile`?

`Cargo.toml` pins `zellij-tile` to a specific `zellij-org/zellij` commit rather than tracking `main`. The pin keeps builds reproducible and avoids schema drift from zellij `main`; it was chosen to include `unbold_all()`, which was not available in the crates.io release when the dependency was introduced. See [Cargo.toml](../../Cargo.toml).
